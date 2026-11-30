#!/usr/bin/env python3
"""Replay the r35 code+span counterexamples against one executable."""

import argparse
import json
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--fixture", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    args = parser.parse_args()
    missing = []
    total = 0
    for line in args.fixture.read_text(encoding="utf-8").splitlines():
        ident, profile, source, code, start, end = line.split("\t")
        args.case.write_bytes(source.encode("utf-8"))
        result = subprocess.run([str(args.exe), "check", str(args.case),
                                 "--profile", profile, "--format", "json"],
                                capture_output=True, timeout=20, check=False)
        assert not result.stderr and result.returncode in (0, 1), ident
        actual = {(item["code"], item["primary_span"]["start"],
                   item["primary_span"]["end"])
                  for item in json.loads(result.stdout)["diagnostics"]}
        if (code, int(start), int(end)) not in actual:
            missing.append(ident)
        total += 1
    print(json.dumps({"total": total, "required_site_missing": len(missing),
                      "missing_ids": missing}))
    if missing:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
