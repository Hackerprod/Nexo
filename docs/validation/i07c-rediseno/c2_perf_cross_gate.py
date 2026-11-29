#!/usr/bin/env python3
"""D14 overlay: exact C2 outputs and D12 reports, preserving frozen v15f."""

import argparse
import gzip
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
FROZEN = {
    "cross": "c2-min-cross-c2-v15f.json",
    "iteration": "c2-min-iteration-v15f.json",
    "survey": "c2-min-survey-5000-v15f.json",
    "varied": "c2-min-varied-60100-v15f.json",
    "b": "c2-min-b-18000-v15f.json",
}


def sha(path):
    raw = path.read_bytes()
    # Windows core.autocrlf changes JSON worktree bytes, not Git blobs.
    if path.suffix == ".json":
        raw = raw.replace(b"\r\n", b"\n")
    return hashlib.sha256(raw).hexdigest()


def read(path):
    raw = path.read_bytes()
    if path.suffix == ".gz":
        raw = gzip.decompress(raw)
    return json.loads(raw)


def without_binary_hashes(value):
    return {key: item for key, item in value.items()
            if key not in ("candidate_sha256", "candidate_debug_sha256")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in FROZEN:
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("corpus", "varied", "b"):
        parser.add_argument(f"--identity-{name}", type=Path, required=True)
    parser.add_argument("--luna-exe", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    reports = {name: read(getattr(args, name)) for name in FROZEN}
    frozen = {name: read(HERE / filename) for name, filename in FROZEN.items()}
    identities = {name: read(getattr(args, f"identity_{name}"))
                  for name in ("corpus", "varied", "b")}
    failures = []
    luna_sha = sha(args.luna_exe)
    candidate_sha = reports["cross"]["candidate_sha256"]
    debug_sha = reports["survey"]["candidate_debug_sha256"]
    for name, report in reports.items():
        if not report.get("complete") or report.get("failures") or report.get("hard_failures"):
            failures.append(f"{name}: incomplete or failures")
        if without_binary_hashes(report) != without_binary_hashes(frozen[name]):
            failures.append(f"{name}: differs from frozen v15f beyond binary hashes")
        if report.get("candidate_sha256") != candidate_sha:
            failures.append(f"{name}: wrong candidate binary")
        if name in ("survey", "varied", "b") and report.get(
                "candidate_debug_sha256") != debug_sha:
            failures.append(f"{name}: wrong debug binary")
    if (len(reports["cross"].get("class_by_row", {})) != 151188 or
            len(reports["cross"].get("corpora", {})) != 20 or
            reports["cross"].get("failures")):
        failures.append("cross: incomplete 20-corpus/151188-row gate")
    if reports["iteration"].get("members") or len(reports["iteration"].get("rows", {})) != 120:
        failures.append("iteration: historical member changed")
    for name, expected_rows, minimum_unique in (("corpus", 151188, 145049),
                                                ("varied", 60100, 60000),
                                                ("b", 18000, 15000)):
        identity = identities[name]
        if (not identity.get("complete") or identity.get("mode") != name or
                identity.get("rows") != expected_rows or
                identity.get("unique_pairs", 0) < minimum_unique or
                identity.get("baseline_sha256") != luna_sha or
                identity.get("candidate_sha256") != candidate_sha or
                identity.get("failures")):
            failures.append(f"identity-{name}: incomplete or byte mismatch")
    report = {"schema": "i07c-c2-d14-cross-gate-v1", "complete": not failures,
              "frozen_sha256": frozen["cross"]["candidate_sha256"],
              "luna_sha256": luna_sha, "candidate_sha256": candidate_sha,
              "candidate_debug_sha256": debug_sha,
              "reports_sha256": {name: sha(getattr(args, name)) for name in FROZEN},
              "identity_sha256": {name: sha(getattr(args, f"identity_{name}"))
                                  for name in identities},
              "rows": 151188,
              "class_counts": {key: sum(label == key for label in reports["cross"]["class_by_row"].values())
                               for key in ("OK", "C", "U", "H", "A", "D", "A-unmodeled")},
              "historical_members": len(reports["iteration"].get("members", [])),
              "d12_counts": {name: reports[name].get("counts") for name in ("survey", "varied", "b")},
              "failures": failures}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n",
                           encoding="utf-8")
    print("D14 cross", report["rows"], "rows; failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
