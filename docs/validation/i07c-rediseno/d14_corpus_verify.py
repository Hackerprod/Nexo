#!/usr/bin/env python3
"""Byte comparison of two binaries on a deterministic stride sample of the 20 corpus."""

import argparse
import concurrent.futures
import hashlib
import subprocess
import threading
from pathlib import Path

from c2_perf_identity import execute, sha, universe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--stride", type=int, default=5)
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    pairs = {}
    for row_id, profile, program in universe("corpus"):
        pairs.setdefault((profile, program), row_id)
    items = list(pairs.items())[::args.stride]
    failures = []

    def compare(item):
        (profile, program), row = item
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.n")
        left = execute(args.baseline_exe, profile, program, case)
        right = execute(args.candidate_exe, profile, program, case)
        return None if left == right else row

    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for row in pool.map(compare, items):
            if row:
                failures.append(row)
    print(f"stride {args.stride}: {len(items)} unique pairs of {len(pairs)}; differences {len(failures)}")
    print("exe", sha(args.candidate_exe.read_bytes()))
    raise SystemExit(1 if failures else 0)


if __name__ == "__main__":
    main()
