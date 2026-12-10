#!/usr/bin/env python3
"""Stop at the first D5 conservation mismatch against the frozen R1 table."""

import argparse
import json
from pathlib import Path

from candidate_gate import execute
from audit_families import project_main


def expected(row):
    diagnostics = []
    for item in row["expected_main"]["diagnosticos"]:
        roles = {relation["role"]: relation["span"] for relation in item["relations"]}
        diagnostics.append([
            item["code"], item["subcause"], item["primary"],
            item["expected_type"] or "", item["found_type"] or "",
            roles.get("expected_type"), roles.get("found_type"),
        ])
    return [row["expected_main"]["outcome"], diagnostics]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    args = parser.parse_args()
    rows = json.loads((Path(__file__).parent / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
    for index, row in enumerate(rows):
        data = execute(args.binary, row["source"], row["profile"], args.case)
        actual = [data["outcome"]["kind"], project_main(data)]
        target = expected(row)
        if actual != target:
            print(json.dumps({"index": index, "id": row["id"], "expected": target,
                              "actual": actual}, ensure_ascii=False))
            return 1
    print(json.dumps({"checked": len(rows), "failures": 0}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
