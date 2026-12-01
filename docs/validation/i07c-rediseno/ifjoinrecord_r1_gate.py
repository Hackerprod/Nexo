#!/usr/bin/env python3
"""Verify the complete passive-R1 identity reports against a frozen C2 gate."""

import argparse
import hashlib
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "identity-corpus", "identity-varied", "identity-b",
                 "boundary", "owned", "discriminators", "baseline-exe",
                 "candidate-exe", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    previous = load(args.previous)
    baseline = sha(args.baseline_exe)
    candidate = sha(args.candidate_exe)
    assert previous["commit"] == "C2" and previous["complete"] and not previous["failures"]
    assert len(previous["corpora"]) == 20
    assert sum(item["rows"] for item in previous["corpora"].values()) == 151188
    assert previous["candidate_sha256"] == baseline
    modes = {}
    for mode, minimum_unique, rows in (("corpus", 145049, 151188),
                                       ("varied", 60000, 60100),
                                       ("b", 15000, 18000)):
        report = load(getattr(args, "identity_" + mode))
        assert report["complete"] and report["mode"] == mode and not report["failures"]
        assert report["rows"] == rows and report["unique_pairs"] >= minimum_unique
        assert report["baseline_sha256"] == baseline
        assert report["candidate_sha256"] == candidate
        modes[mode] = {"rows": rows, "unique_pairs": report["unique_pairs"],
                       "transcript_sha256": report["equal_transcript_sha256"]}
    boundary = load(args.boundary)
    assert boundary["match_rows"] == 103 and boundary["exterior_rows"] == 7
    assert not boundary["failures"]
    assert boundary["baseline_sha256"] == baseline
    assert boundary["candidate_sha256"] == candidate
    owned = load(args.owned)
    assert owned["complete"] and owned["commit"] == "C2" and not owned["failures"]
    assert owned["candidate_sha256"] == candidate
    assert owned["counts"] == {"directed74_normative_ids": 8,
                                "matrix45_normative_ids": 0,
                                "frozen13_normative_ids": 2}
    discriminators = load(args.discriminators)
    assert discriminators["complete"] and discriminators["commit"] == "C2"
    assert len(discriminators["cases"]) == 34 and not discriminators["failures"]
    assert discriminators["candidate_sha256"] == candidate
    verdict = {"schema": "i07c-ifjoinrecord-r1-gate-v1", "previous_c2_sha256": sha(args.previous),
               "baseline_sha256": baseline, "candidate_sha256": candidate,
               "modes": modes, "match_rows": 103, "exterior_rows": 7,
               "owned_counts": owned["counts"], "discriminator_pairs": 34,
               "output_differences": 0}
    args.output.write_text(json.dumps(verdict, indent=2, ensure_ascii=True) + "\n",
                           encoding="utf-8")
    print("R1 identity gate: 151188 corpus rows, 60100 varied, 18000 B; 0 differences")


if __name__ == "__main__":
    main()
