#!/usr/bin/env python3
"""Compare each D6 if in isolation with the frozen ADR expectation."""

import argparse
import json
from pathlib import Path

import audit_families as audit
import candidate_gate as gate

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--case", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    d6 = json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]
    rows = []
    for row in d6:
        source = row["standalone_if_source"]
        main_out = gate.execute(args.main, source, row["profile"], args.case)
        candidate = gate.execute(args.candidate, source, row["profile"], args.case)
        expected = audit.project_oracle({"diagnostics": row["standalone_if_adr"]})
        actual = audit.project_main(candidate)
        rows.append({"index": row["index"], "id": row["id"],
                     "main_equals_candidate": main_out == candidate,
                     "family": audit.family(expected, actual),
                     "expected": expected, "actual": actual})
    result = {"schema": "i07c-c3-d6-isolated-v1", "main_sha256": gate.sha(args.main),
              "candidate_sha256": gate.sha(args.candidate), "rows": rows,
              "main_equals_candidate": sum(row["main_equals_candidate"] for row in rows),
              "candidate_equals_adr": sum(row["family"] == "equal" for row in rows)}
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"standalone main=C2 {result['main_equals_candidate']}/15; "
          f"C2=ADR {result['candidate_equals_adr']}/15")


if __name__ == "__main__":
    main()
