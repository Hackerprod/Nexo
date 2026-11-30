#!/usr/bin/env python3
"""Interleave R1/R2 on the frozen D14 N=8000 source after G1 correction."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics

from c2_perf_probe import run


SOURCE_SHA = "aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--r1-exe", type=Path, required=True)
    parser.add_argument("--r2-exe", type=Path, required=True)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    source = args.source.read_bytes()
    assert sha(source) == SOURCE_SHA
    args.case.write_bytes(source)
    exes = {"r1": args.r1_exe, "r2": args.r2_exe}
    report = {"schema": "i07c-c3-r2-d14-8000-r36-v1", "rounds": args.rounds,
              "source_sha256": sha(source), "source_bytes": len(source),
              "binary_sha256": {name: sha(exe.read_bytes()) for name, exe in exes.items()},
              "observations": {name: [] for name in exes}, "complete": False}
    for index in range(args.rounds):
        order = ("r1", "r2") if index % 2 == 0 else ("r2", "r1")
        for name in order:
            result = run(exes[name], args.case, 600)
            report["observations"][name].append(result)
            args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            print(index + 1, name, result["seconds"], flush=True)
    signatures = {name: {(item.get("exit"), item.get("stdout_sha256"),
                          item.get("stderr_sha256")) for item in observations}
                  for name, observations in report["observations"].items()}
    assert len(signatures["r1"]) == len(signatures["r2"]) == 1
    assert signatures["r1"] == signatures["r2"]
    medians = {name: statistics.median(item["seconds"] for item in observations)
               for name, observations in report["observations"].items()}
    report["complete"] = True
    report["medians_seconds"] = medians
    report["r2_r1"] = medians["r2"] / medians["r1"]
    report["within_10_percent"] = report["r2_r1"] <= 1.1
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("r2/r1", round(report["r2_r1"], 4), flush=True)
    if not report["within_10_percent"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
