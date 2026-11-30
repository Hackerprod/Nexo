#!/usr/bin/env python3
"""Adjudicate an exploratory R2 corpus diff against the independent ADR oracle."""

import argparse
from collections import Counter
import hashlib
import json
import subprocess
from pathlib import Path

from build_r13_d6 import derived_match_signature, main_signature, oracle
from c2_perf_identity import universe
from ifjoinrecord_commit_gate import exact_expected

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(exe, profile, source, case):
    case.write_bytes(source.encode("utf-8"))
    result = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                             "--format", "json"], capture_output=True,
                            timeout=20, check=False)
    return result.returncode, json.loads(result.stdout), result.stderr


def signature(derived):
    diagnostics = [derived_match_signature(item) for item in derived["diagnostics"]]
    return {"outcome": "rejected" if diagnostics else "checked",
            "diagnosticos": diagnostics}


def diagnostic_counts(result):
    return Counter(json.dumps(item, sort_keys=True) for item in result["diagnosticos"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--diff", type=Path, required=True)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    diff = json.loads(args.diff.read_text(encoding="utf-8"))
    assert diff["complete"] and diff["mode"] == "corpus"
    assert diff["rows"] == 151188 and diff["unique_pairs"] == 145049
    assert diff["baseline_sha256"] == sha(args.baseline_exe.read_bytes())
    assert diff["candidate_sha256"] == sha(args.candidate_exe.read_bytes())
    failed = {tuple(row["rows"]): row for row in diff["failures"]}
    ids = {ident for row_ids in failed for ident in row_ids}
    sources = {}
    for ident, profile, source in universe("corpus"):
        if ident in ids:
            sources[ident] = (profile, source)
    assert len(sources) == len(ids)
    rows = []
    problems = []
    for id_list, entry in failed.items():
        profile, source = sources[id_list[0]]
        assert all(sources[ident] == (profile, source) for ident in id_list)
        assert sha(source.encode("utf-8")) == entry["source_sha256"]
        baseline = run(args.baseline_exe, profile, source, args.case)
        candidate = run(args.candidate_exe, profile, source, args.case)
        before = main_signature(baseline[1])
        after = main_signature(candidate[1])
        derived = oracle.derive(source)
        if any(derived.get(key) for key in ("error", "unmodeled", "no_fijado", "d_optional")):
            removed = diagnostic_counts(before) - diagnostic_counts(after)
            added = diagnostic_counts(after) - diagnostic_counts(before)
            only_e1303_removed = (bool(removed) and not added
                                  and before["outcome"] == after["outcome"]
                                  and all(json.loads(item)["code"] == "NX-E1303"
                                          for item in removed))
            problems.append({"rows": id_list, "reason": "oracle not complete",
                             "source": source, "source_sha256": entry["source_sha256"],
                             "profile": profile, "before": before, "after": after,
                             "only_e1303_removed": only_e1303_removed,
                             "oracle": derived})
            continue
        expected = signature(derived)
        if before == after:
            problems.append({"rows": id_list, "reason": "not an ADR repair",
                             "before": before, "after": after, "expected": expected})
            continue
        if after == expected:
            kind = "exact"
        else:
            before_counts = diagnostic_counts(before)
            after_counts = diagnostic_counts(after)
            oracle_counts = diagnostic_counts(expected)
            removed = before_counts - after_counts
            extras = before_counts - oracle_counts
            if (after_counts - before_counts or removed - extras
                    or after["outcome"] != before["outcome"]):
                problems.append({"rows": id_list, "reason": "non-monotone or required diagnosis removed",
                                 "before": before, "after": after, "expected": expected})
                continue
            kind = "partial"
        full = exact_expected(baseline[1], after, profile)
        if (candidate[0] != baseline[0] or candidate[1] != full
                or candidate[2] != baseline[2]):
            problems.append({"rows": id_list, "reason": "metadata/exit/stderr delta",
                             "before": before, "after": after, "expected": expected})
            continue
        rows.append({"rows": list(id_list), "profile": profile, "source": source,
                     "source_sha256": entry["source_sha256"],
                     "before": before, "after": after, "delta_commit": "R2",
                     "oracle": expected, "oracle_relationship": kind})
    document = {"schema": "i07c-ifjoinrecord-r2-corpus-deltas-v1",
                "baseline_sha256": diff["baseline_sha256"],
                "candidate_sha256": diff["candidate_sha256"],
                "universe_rows": diff["rows"], "unique_pairs": diff["unique_pairs"],
                "declared_changes": len(rows),
                "exact_repairs": sum(row["oracle_relationship"] == "exact" for row in rows),
                "partial_repairs": sum(row["oracle_relationship"] == "partial" for row in rows),
                "rows": rows, "problems": problems}
    args.output.write_text(json.dumps(document, ensure_ascii=True, indent=2) + "\n",
                           encoding="utf-8")
    print("R2 corpus adjudication:", len(rows), "ADR repairs;", len(problems),
          "problems", flush=True)
    if problems:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
