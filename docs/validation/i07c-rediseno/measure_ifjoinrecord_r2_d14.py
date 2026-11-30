#!/usr/bin/env python3
"""Interleave R1/R2 D14 runs and compare median wall time per source."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics

from c2_perf_probe import run, sources


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    report = {"schema": "i07c-c3-r2-d14-interleaved-v1", "rounds": 3,
              "baseline_sha256": hashlib.sha256(args.baseline_exe.read_bytes()).hexdigest(),
              "candidate_sha256": hashlib.sha256(args.candidate_exe.read_bytes()).hexdigest(),
              "cases": {}}
    for name, source in sources().items():
        case = args.case_dir / f"{name}.n"
        case.write_bytes(source)
        observations = {"baseline": [], "candidate": []}
        for round_index in range(3):
            order = ("baseline", "candidate") if round_index % 2 == 0 else ("candidate", "baseline")
            for label in order:
                exe = args.baseline_exe if label == "baseline" else args.candidate_exe
                observations[label].append(run(exe, case, 300))
        assert not any(entry.get("timeout") for entries in observations.values() for entry in entries)
        base_sig = {(entry["exit"], entry["stdout_sha256"], entry["stderr_sha256"])
                    for entry in observations["baseline"]}
        cand_sig = {(entry["exit"], entry["stdout_sha256"], entry["stderr_sha256"])
                    for entry in observations["candidate"]}
        assert len(base_sig) == len(cand_sig) == 1 and base_sig == cand_sig, name
        ratio = statistics.median(entry["seconds"] for entry in observations["candidate"]) / statistics.median(
            entry["seconds"] for entry in observations["baseline"])
        report["cases"][name] = {"source_bytes": len(source), "source_sha256": hashlib.sha256(source).hexdigest(),
                                 "observations": observations, "median_ratio": round(ratio, 4),
                                 "within_10_percent": ratio <= 1.1}
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(name, round(ratio, 4), flush=True)


if __name__ == "__main__":
    main()
