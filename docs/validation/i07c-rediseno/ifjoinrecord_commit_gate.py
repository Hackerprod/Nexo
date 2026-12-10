#!/usr/bin/env python3
"""Stop a C3 commit on any undeclared match or D17 output delta."""

import argparse
import copy
import hashlib
import json
import subprocess
from pathlib import Path

from build_r13_d6 import main_signature

HERE = Path(__file__).resolve().parent
STAGES = ("R2", "D5", "G3", "G4")
TEMPLATES = {}
for _row in json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]:
    for _diagnostic in _row["expected_main_full_json"]["diagnostics"]:
        TEMPLATES.setdefault((_diagnostic["code"], _diagnostic["subcause"]), _diagnostic)
assert set(TEMPLATES) >= {("NX-E0103", None), ("NX-E0102", "type_mismatch"),
                          ("NX-E1303", None)}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(exe, profile, source, case):
    case.write_bytes(source.encode("ascii"))
    result = subprocess.run(
        [str(exe), "check", str(case), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=20, check=False)
    return result.returncode, result.stdout, result.stderr


def exact_expected(baseline_json, signature, profile):
    """Replace only the diagnostics; every other JSON field remains R1 exact."""
    expected = copy.deepcopy(baseline_json)
    sample = expected["diagnostics"][0]["primary_span"]
    filename = sample["file"]
    diagnostics = []
    for item in signature["diagnosticos"]:
        diagnostic = copy.deepcopy(TEMPLATES[(item["code"], item["subcause"])])
        diagnostic["profile_id"] = profile
        diagnostic["primary_span"] = {"file": filename, "start": item["primary"][0],
                                      "end": item["primary"][1]}
        diagnostic["related_spans"] = [
            {"role": relation["role"], "span": {"file": filename,
                                                  "start": relation["span"][0],
                                                  "end": relation["span"][1]}}
            for relation in item["relations"]]
        diagnostic["data"] = ({"expected_type": item["expected_type"],
                               "found_type": item["found_type"]}
                              if item["expected_type"] is not None else {})
        diagnostics.append(diagnostic)
    expected["diagnostics"] = diagnostics
    return expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage", choices=STAGES, required=True)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    document = json.loads((HERE / "ifjoinrecord-d21-per-commit.json").read_text(encoding="utf-8"))
    assert document["schema"] == "i07c-ifjoinrecord-d21-per-commit-v1"
    assert len(document["rows"]) == 103
    differences = []
    failures = []
    for row in document["rows"]:
        ident = f"match:{row['index']}"
        assert sha(row["source"].encode("ascii")) == row["source_sha256"]
        baseline = run(args.baseline_exe, row["profile"], row["source"], args.case)
        candidate = run(args.candidate_exe, row["profile"], row["source"], args.case)
        if baseline[0] not in (0, 1) or candidate[0] not in (0, 1):
            failures.append({"id": ident, "reason": "driver/timeout", "baseline_exit": baseline[0],
                             "candidate_exit": candidate[0]})
            continue
        try:
            baseline_json = json.loads(baseline[1])
            candidate_json = json.loads(candidate[1])
            baseline_signature = main_signature(baseline_json)
            candidate_signature = main_signature(candidate_json)
        except (ValueError, KeyError) as exc:
            failures.append({"id": ident, "reason": f"invalid JSON: {exc}"})
            continue
        assert baseline_signature == row["R1"], ident
        expected = row[args.stage]
        if candidate_signature != expected:
            failures.append({"id": ident, "reason": "full diagnostic signature",
                             "expected": expected, "actual": candidate_signature})
        if expected != row["R1"]:
            full = exact_expected(baseline_json, expected, row["profile"])
            if candidate_json != full or candidate[0] != baseline[0] or candidate[2] != baseline[2]:
                failures.append({"id": ident, "reason": "complete JSON/exit/stderr differs",
                                 "expected_sha256": sha(json.dumps(full, sort_keys=True).encode("utf-8")),
                                 "actual_sha256": sha(json.dumps(candidate_json, sort_keys=True).encode("utf-8"))})
        changed = baseline != candidate
        if expected == row["R1"] and changed:
            failures.append({"id": ident, "reason": "undeclared byte delta",
                             "baseline": [baseline[0], sha(baseline[1]), sha(baseline[2])],
                             "candidate": [candidate[0], sha(candidate[1]), sha(candidate[2])]})
        if expected != row["R1"] and not changed:
            failures.append({"id": ident, "reason": "declared delta absent"})
        if changed:
            differences.append(ident)

    counterexamples = json.loads((HERE / "c3-c69-intermediate-contradiction.json").read_text(encoding="utf-8"))["counterexamples"]
    for ident in ("29", "46"):
        item = counterexamples[ident]
        source = item["source"]
        assert sha(source.encode("ascii")) == item["source_sha256"]
        baseline = run(args.baseline_exe, item["profile"], source, args.case)
        candidate = run(args.candidate_exe, item["profile"], source, args.case)
        if baseline != candidate:
            failures.append({"id": f"b-projections-2026112401:{ident}",
                             "reason": "undeclared byte delta",
                             "baseline": [baseline[0], sha(baseline[1]), sha(baseline[2])],
                             "candidate": [candidate[0], sha(candidate[1]), sha(candidate[2])]})
    extras = json.loads((HERE / "ifjoinrecord-p1-extras.json").read_text(encoding="utf-8"))
    assert extras["baseline_sha256"] == sha(args.baseline_exe.read_bytes())
    for row in extras["rows"]:
        ident = row["id"]
        assert sha(row["source"].encode("ascii")) == row["source_sha256"]
        baseline = run(args.baseline_exe, row["profile"], row["source"], args.case)
        candidate = run(args.candidate_exe, row["profile"], row["source"], args.case)
        baseline_json = json.loads(baseline[1])
        candidate_json = json.loads(candidate[1])
        assert main_signature(baseline_json) == row["R1"], ident
        changed = row["delta_commit"] == "G3" and args.stage in ("G3", "G4")
        if changed:
            full = exact_expected(baseline_json, row["expected"], row["profile"])
            if candidate_json != full or candidate[0] != baseline[0] or candidate[2] != baseline[2]:
                failures.append({"id": ident, "reason": "declared complete delta absent or wrong",
                                 "expected": row["expected"],
                                 "actual": main_signature(candidate_json)})
        elif baseline != candidate:
            failures.append({"id": ident, "reason": "undeclared byte delta",
                             "baseline": [baseline[0], sha(baseline[1]), sha(baseline[2])],
                             "candidate": [candidate[0], sha(candidate[1]), sha(candidate[2])]})
    battery = json.loads((HERE / "ifjoinrecord-r7-battery.json").read_text(encoding="utf-8"))
    assert battery["schema"] == "i07c-ifjoinrecord-r7-battery-v1" and len(battery["rows"]) == 7
    for row in battery["rows"]:
        assert sha(row["source"].encode("ascii")) == row["source_sha256"]
        baseline = run(args.baseline_exe, row["profile"], row["source"], args.case)
        candidate = run(args.candidate_exe, row["profile"], row["source"], args.case)
        changed = ((row["stage"] == "R2" and args.stage in STAGES)
                   or (row["stage"] == "G3" and args.stage in ("G3", "G4")))
        if changed:
            expected = exact_expected(json.loads(baseline[1]), row["expected_full"], row["profile"])
            if (candidate[0] != baseline[0] or json.loads(candidate[1]) != expected
                    or candidate[2] != baseline[2]):
                failures.append({"id": row["id"], "reason": "r7 battery declared delta wrong",
                                 "actual": main_signature(json.loads(candidate[1])),
                                 "expected": row["expected_full"]})
        elif baseline != candidate:
            failures.append({"id": row["id"], "reason": "r7 battery undeclared byte delta"})
    report = {"schema": "i07c-ifjoinrecord-commit-gate-v1", "stage": args.stage,
              "baseline_sha256": sha(args.baseline_exe.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "rows": 103, "counterexamples": 2,
              "named_controls": len(extras["rows"]) + len(battery["rows"]),
              "changed": differences,
              "failures": failures}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(args.stage, "changed", len(differences), "failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
