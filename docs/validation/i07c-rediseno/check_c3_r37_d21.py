#!/usr/bin/env python3
"""Check all 103 D21 rows against a live R1 and candidate binary."""

import argparse
import hashlib
import json
from pathlib import Path

from build_r13_d6 import main_signature
from ifjoinrecord_commit_gate import exact_expected, run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--r1-exe", type=Path, required=True)
    parser.add_argument("--r2-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    rows = json.loads((here / "ifjoinrecord-d21-per-commit.json").read_text(encoding="utf-8"))["rows"]
    assert len(rows) == 103
    failures = []
    changes = []
    for row in rows:
        index = row["index"]
        source = row["source"]
        assert hashlib.sha256(source.encode("ascii")).hexdigest() == row["source_sha256"]
        before = run(args.r1_exe, row["profile"], source, args.case)
        after = run(args.r2_exe, row["profile"], source, args.case)
        if before[0] not in (0, 1) or after[0] not in (0, 1):
            failures.append([index, "driver exit", before[0], after[0]])
            continue
        baseline = json.loads(before[1])
        candidate = json.loads(after[1])
        if main_signature(baseline) != row["R1"]:
            failures.append([index, "R1 signature"])
        if main_signature(candidate) != row["R2"]:
            failures.append([index, "R2 signature"])
        if row["R1"] == row["R2"]:
            if before != after:
                failures.append([index, "undeclared byte difference"])
        else:
            expected = exact_expected(baseline, row["R2"], row["profile"])
            if candidate != expected or before[0] != after[0] or before[2] != after[2]:
                failures.append([index, "complete output"])
            changes.append(index)
    report = {"schema": "i07c-c3-r37-d21-v1", "rows": len(rows),
              "r1_sha256": hashlib.sha256(args.r1_exe.read_bytes()).hexdigest(),
              "r2_sha256": hashlib.sha256(args.r2_exe.read_bytes()).hexdigest(),
              "declared_changes": changes, "failures": failures}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("D21", len(rows), "changes", changes, "failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
