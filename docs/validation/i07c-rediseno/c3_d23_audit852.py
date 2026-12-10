#!/usr/bin/env python3
"""D23 hard site audit on the frozen 852 rows; stop at first failure."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess

from candidate_gate import execute

HERE = Path(__file__).resolve().parent


def sites(diagnostics):
    return Counter((item["code"], tuple(item["primary"])) for item in diagnostics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    args = parser.parse_args()
    rows = json.loads((HERE / "ifjoinrecord-r2-v2-adjudication.json").read_text(encoding="utf-8"))["rows"]
    # Frozen evidence from the rejected branch is read by commit, never merged
    # into the product tree or substituted with candidate output.
    extra = json.loads(subprocess.check_output([
        "git", "show",
        "e0d28ea:docs/validation/i07c-rediseno/c3-r2-extra-members.json",
    ]))
    rows += [row for row in extra
             if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION"]
    assert len(rows) == 852
    improvements = 0
    for index, row in enumerate(rows):
        result = execute(args.binary, row["source"], row["profile"], args.case)
        candidate = Counter((item["code"], (item["primary_span"]["start"],
                                           item["primary_span"]["end"]))
                            for item in result["diagnostics"])
        baseline = sites(row.get("before", row.get("r1"))["diagnosticos"])
        oracle = sites(row["oracle"]["diagnosticos"])
        loss = (oracle & baseline) - candidate
        false_add = (candidate - oracle) - baseline
        withdrawal = (oracle & baseline) - candidate
        improvement = (candidate & oracle) - baseline
        improvements += sum(improvement.values())
        if loss or false_add or withdrawal:
            print(json.dumps({"index": index, "rows": row["rows"], "loss": list(loss.elements()),
                              "false_add": list(false_add.elements()),
                              "withdrawal": list(withdrawal.elements()),
                              "improvement": list(improvement.elements())}, ensure_ascii=False))
            return 1
    print(json.dumps({"checked": len(rows), "loss": 0, "false_add": 0,
                      "withdrawal": 0, "improvement": improvements}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
