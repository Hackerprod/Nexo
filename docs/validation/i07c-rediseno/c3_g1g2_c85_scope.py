#!/usr/bin/env python3
"""Reproduce the historical 852-row reduced-scope inventory for c85."""

import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
PROJECTED_READ = re.compile(r"\b[A-Za-z_][A-Za-z_0-9]*\s*\[")


def read(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def main():
    rows = read("ifjoinrecord-r2-v2-adjudication.json")["rows"]
    rows += [row for row in read("c3-r2-extra-members.json")
             if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION"]
    assert len(rows) == 852
    audit = read("c3-g1g2-no-replay-audit.json")["audit"]
    failures = {row["source_sha256"] for row in audit["failures"]}
    no_projection = [row for row in rows if not PROJECTED_READ.search(row["source"])]
    candidate = [row for row in no_projection if row["source"].count("=[]") == 2]
    result = {
        "schema": "i07c-g1g2-c85-scope-inventory-v1",
        "universe": len(rows),
        "historical_variant": "c3-g1g2-no-replay-audit.json",
        "historical_hard_failures": len(audit["failures"]),
        "no_projected_read_rows": len(no_projection),
        "no_projected_read_failures": sum(row["source_sha256"] in failures
                                          for row in no_projection),
        "two_pending_arrays_no_projected_read_rows": len(candidate),
        "two_pending_arrays_no_projected_read_failures": sum(
            row["source_sha256"] in failures for row in candidate),
        "candidate_source_sha256": [row["source_sha256"] for row in candidate],
        "historical_residuals": [row["rows"] for row in audit["failures"]],
    }
    assert result["two_pending_arrays_no_projected_read_failures"] == 0
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
