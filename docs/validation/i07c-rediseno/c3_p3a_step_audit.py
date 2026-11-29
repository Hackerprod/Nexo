#!/usr/bin/env python3
"""Summarize a measured P3a prefix against the frozen P3a failure sets."""

import argparse
import collections
import hashlib
import json
from pathlib import Path


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--short", type=Path, required=True)
    parser.add_argument("--rejected-short", type=Path, required=True)
    parser.add_argument("--owned", type=Path, required=True)
    parser.add_argument("--discriminators", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    short = read(args.short)
    owned = read(args.owned)
    discriminators = read(args.discriminators)
    rejected_short = read(args.rejected_short)
    # The original Windows report used CRLF. Git stores its portable LF blob.
    rejected_bytes = args.rejected_short.read_bytes()
    normalized = hashlib.sha256(rejected_bytes.replace(b"\r\n", b"\n")).hexdigest()
    assert normalized == "94236e97e75b3c6dd8ff697f409f20f569ebed3afb4f62b4757aeb39b0ce87ab"
    assert short["unique_sources"] == 1000
    assert short["invalid_conditions"] == 200
    assert short["candidate_sha256"] == owned["candidate_sha256"] == discriminators["candidate_sha256"]
    bad = {row["seed"] for row in rejected_short["changed"] if row["candidate"] == "complete_defect"}
    undecided = {row["seed"] for row in rejected_short["changed"] if row["candidate"] == "conserve_main"}
    rows = {row["seed"]: row for row in short["changed"]}
    counts = collections.Counter(row["candidate"] for row in rows.values())
    report = {
        "schema": "i07c-c3-p3a-step-audit-v1",
        "candidate_sha256": short["candidate_sha256"],
        "input_sha256": {"short": sha(args.short), "owned": sha(args.owned),
                         "discriminators": sha(args.discriminators)},
        "unique_sources": short["unique_sources"],
        "changed": len(rows),
        "classes": dict(sorted(counts.items())),
        "p3a_complete_defect_seeds": sorted(bad),
        "p3a_complete_defects_still_present": sorted(
            seed for seed in bad if seed in rows and rows[seed]["candidate"] == "complete_defect"
        ),
        "p3a_conserve_main_seeds": sorted(undecided),
        "p3a_conserve_main_differences_still_present": sorted(seed for seed in undecided if seed in rows),
        "owned_failures": owned["failures"],
        "discriminator_failures": discriminators["failures"],
    }
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"changed={len(rows)} classes={dict(counts)} "
          f"old_complete_defects={len(report['p3a_complete_defects_still_present'])} "
          f"old_conserve_main={len(report['p3a_conserve_main_differences_still_present'])}")
    print(f"owned_failures={len(owned['failures'])} discriminator_failures={len(discriminators['failures'])}")


if __name__ == "__main__":
    main()
