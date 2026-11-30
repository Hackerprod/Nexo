#!/usr/bin/env python3
"""Reproduce the frozen r37 G1 losses with the ADR oracle and a Nexo binary."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from i07c_rd_oracle import derive  # noqa: E402


def sites(items, field):
    return Counter((item["code"], *field(item)) for item in items)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    fixture = json.loads((HERE / "c3-r2-r38-counterparts.json").read_text(encoding="utf-8"))
    args.case_dir.mkdir(parents=True, exist_ok=True)
    rows = []
    for case in fixture["cases"]:
        source = case["source"]
        expected = derive(source)
        if expected.get("unmodeled") or expected.get("error"):
            raise RuntimeError(f"{case['id']}: oracle did not model source: {expected}")
        oracle_sites = sites(expected["diagnostics"], lambda d: d["primary"])
        declared = Counter(map(tuple, case["oracle_required"]))
        if declared - oracle_sites:
            raise AssertionError(f"{case['id']}: fixture disagrees with oracle")
        path = args.case_dir / f"c3-r38-{case['id']}.n"
        path.write_bytes(source.encode("utf-8"))
        result = subprocess.run(
            [str(args.exe), "check", str(path), "--profile", fixture["profile"], "--format", "json"],
            capture_output=True, timeout=20, check=False,
        )
        if result.stderr or result.returncode not in (0, 1):
            raise RuntimeError(f"{case['id']}: invalid process result: {result.returncode} {result.stderr!r}")
        output = json.loads(result.stdout)
        actual = sites(output["diagnostics"], lambda d: (d["primary_span"]["start"], d["primary_span"]["end"]))
        missing = list((declared - actual).elements())
        rows.append({"id": case["id"], "source_bytes": len(source.encode("utf-8")),
                     "oracle_required": case["oracle_required"], "actual": list(actual.elements()),
                     "missing": missing, "exit": result.returncode})
    report = {"schema": "i07c-c3-r38-counterparts-result-v1", "rows": rows,
              "missing_count": sum(len(row["missing"]) for row in rows)}
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))
    if report["missing_count"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
