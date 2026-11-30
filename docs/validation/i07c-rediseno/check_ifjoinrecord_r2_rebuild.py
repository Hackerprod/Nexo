#!/usr/bin/env python3
"""Check that a rebuilt R2 full sweep has exactly the frozen changed members."""

import argparse
import hashlib
import json
from pathlib import Path


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def members(document):
    return {(tuple(row["rows"]), row["source_sha256"])
            for row in document["failures"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frozen", type=Path, required=True)
    parser.add_argument("--rebuilt", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    frozen = json.loads(args.frozen.read_text(encoding="utf-8"))
    rebuilt = json.loads(args.rebuilt.read_text(encoding="utf-8"))
    assert frozen["complete"] and rebuilt["complete"]
    assert frozen["mode"] == rebuilt["mode"] == "corpus"
    assert frozen["rows"] == rebuilt["rows"] == 151188
    assert frozen["unique_pairs"] == rebuilt["unique_pairs"] == 145049
    old, new = members(frozen), members(rebuilt)
    missing, extra = old - new, new - old
    result = {"schema": "i07c-c3-r2-rebuild-members-v1",
              "frozen_sha256": sha(args.frozen), "rebuilt_sha256": sha(args.rebuilt),
              "frozen_binary_sha256": frozen["candidate_sha256"],
              "rebuilt_binary_sha256": rebuilt["candidate_sha256"],
              "groups": len(new), "changed_rows": sum(len(ids) for ids, _ in new),
              "missing": sorted(missing), "extra": sorted(extra)}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"full rebuilt sweep: {len(new)} groups, {len(missing)} missing, {len(extra)} extra")
    if missing or extra:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
