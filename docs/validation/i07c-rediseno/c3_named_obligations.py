#!/usr/bin/env python3
"""Measure the frozen M1 and T5 rows left after the C3 base rollback."""

import argparse
import hashlib
import json
from pathlib import Path

import candidate_gate as gate

HERE = Path(__file__).resolve().parent


def projected_t5(output):
    result = []
    for row in gate.project_main(output):
        code, subcause, span, expected, found, rel_expected, _ = row
        result.append([code, subcause, *span, expected or None, found or None, rel_expected])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--case", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    rows = []
    for fixture, family in (("r8-m1.json", "M1"), ("r8-t5-array5.json", "T5")):
        for item in json.loads((HERE / fixture).read_text(encoding="utf-8"))["rows"]:
            source = item["source"]
            assert hashlib.sha256(source.encode("ascii")).hexdigest() == item["source_sha256"]
            output = gate.execute(args.candidate, source, item["profile"], args.case)
            actual = gate.compact_match(output) if family == "M1" else projected_t5(output)
            expected = item["expected_main"] if family == "M1" else item["expected_full_compact"]
            rows.append({"family": family, "id": item["id"], "profile": item["profile"],
                         "source_sha256": item["source_sha256"], "pass": actual == expected,
                         "expected": expected, "actual": actual})
    report = {"schema": "i07c-c3-named-obligations-v1", "candidate_sha256": gate.sha(args.candidate),
              "rows": rows, "passes": sum(row["pass"] for row in rows)}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"M1={sum(row['pass'] for row in rows if row['family'] == 'M1')}/2 "
          f"T5={sum(row['pass'] for row in rows if row['family'] == 'T5')}/5")


if __name__ == "__main__":
    main()
