#!/usr/bin/env python3
"""Small D12 comparison for each C3 construction step; never a final gate."""

import argparse
import collections
import concurrent.futures
import hashlib
import json
import threading
from pathlib import Path

import candidate_gate as gate
import c2_literal_origin_fuzz as generator
from c2_min_fuzz import classify


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main-exe", required=True, type=Path)
    parser.add_argument("--previous-exe", required=True, type=Path)
    parser.add_argument("--candidate-exe", required=True, type=Path)
    parser.add_argument("--case", required=True, type=Path)
    parser.add_argument("--count", type=int, default=1000)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.count < 1:
        parser.error("count must be positive")
    profile = "f0-0003-b-v1"

    def evaluate(seed):
        source = generator.varied_source(seed)
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.n")
        main_out = gate.execute(args.main_exe, source, profile, case)
        previous_out = gate.execute(args.previous_exe, source, profile, case)
        candidate_out = gate.execute(args.candidate_exe, source, profile, case)
        previous, _ = classify(main_out, previous_out, source)
        candidate, detail = classify(main_out, candidate_out, source)
        return source, previous, candidate, detail, (
            gate.signature(previous_out) == gate.signature(candidate_out)
        )

    counts = collections.Counter()
    changed = []
    sources = set()
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        for seed, (source, previous, candidate, detail, equal) in enumerate(
            pool.map(evaluate, range(args.count))
        ):
            sources.add(source)
            counts[(previous, candidate)] += 1
            if not equal:
                changed.append({
                    "seed": seed,
                    "source": source,
                    "source_sha256": hashlib.sha256(source.encode("ascii")).hexdigest(),
                    "previous": previous,
                    "candidate": candidate,
                    "detail": detail,
                })
    report = {
        "schema": "i07c-c3-short-d12-v1",
        "scope": "iteration only; not a complete D12 census or PASS",
        "programs": args.count,
        "unique_sources": len(sources),
        "profile": profile,
        "main_sha256": sha(args.main_exe),
        "previous_sha256": sha(args.previous_exe),
        "candidate_sha256": sha(args.candidate_exe),
        "generator_sha256": sha(Path(generator.__file__)),
        "runner_sha256": sha(Path(__file__)),
        "transitions": [
            {"previous": prev, "candidate": cand, "count": count}
            for (prev, cand), count in sorted(counts.items())
        ],
        "changed": changed,
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"unique={len(sources)} changed={len(changed)} transitions={report['transitions']}")
    if any(row["candidate"] not in ("same", "improvement") for row in changed):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
