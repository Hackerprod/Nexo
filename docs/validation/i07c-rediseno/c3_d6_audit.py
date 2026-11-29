#!/usr/bin/env python3
"""Audit all match rows against the frozen main and D6 oracle outputs."""

import argparse
import hashlib
import json
from pathlib import Path

import candidate_gate as gate

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--case", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    matrix = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
    d6 = {row["index"]: row for row in json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]}
    exterior = json.loads((HERE / "r13-match-exterior.json").read_text(encoding="utf-8"))["rows"]
    assert len(matrix) == 103 and len(d6) == 15
    rows = []
    for index, row in enumerate(matrix):
        assert hashlib.sha256(row["source"].encode("ascii")).hexdigest() == row["source_sha256"]
        main_out = gate.execute(args.main, row["source"], row["profile"], args.case)
        candidate = gate.execute(args.candidate, row["source"], row["profile"], args.case)
        assert gate.compact_match(main_out) == row["expected_main"]
        expected = d6.get(index)
        if expected is not None:
            assert gate.canonical(main_out) == expected["expected_main_full_json"]
        rows.append({"index": index, "id": row["id"], "d6": expected is not None,
                     "main": gate.compact_match(main_out), "actual": gate.compact_match(candidate),
                     "equal_main_full": candidate == main_out,
                     "equal_adr": (gate.compact_match(candidate) == expected["proposed_r6_full_match"])
                     if expected is not None else None})
    exterior_equal = []
    for row in exterior:
        main_out = gate.execute(args.main, row["source"], row["profile"], args.case)
        candidate = gate.execute(args.candidate, row["source"], row["profile"], args.case)
        assert gate.canonical(main_out) == row["expected_main"]
        exterior_equal.append(candidate == main_out)
    report = {"schema": "i07c-c3-d6-audit-v1", "main_sha256": gate.sha(args.main),
              "candidate_sha256": gate.sha(args.candidate), "rows": rows,
              "d6_adr": sum(row["equal_adr"] for row in rows if row["d6"]),
              "other_match_equal": sum(row["equal_main_full"] for row in rows if not row["d6"]),
              "exterior_equal": sum(exterior_equal), "exterior_total": len(exterior_equal)}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"D6={report['d6_adr']}/15 other_match={report['other_match_equal']}/88 "
          f"exterior={report['exterior_equal']}/{report['exterior_total']}")


if __name__ == "__main__":
    main()
