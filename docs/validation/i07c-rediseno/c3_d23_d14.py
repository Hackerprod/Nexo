#!/usr/bin/env python3
"""Interleaved C2/D5 timing for the frozen 8,000-read D14 source."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics

from c2_perf_probe import run

SOURCE_SHA = "aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--c2-exe", type=Path, required=True)
    parser.add_argument("--d5-exe", type=Path, required=True)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    assert hashlib.sha256(args.source.read_bytes()).hexdigest() == SOURCE_SHA
    exes = {"c2": args.c2_exe, "d5": args.d5_exe}
    report = {"schema": "i07c-c3-d23-d14-v1", "source_sha256": SOURCE_SHA,
              "binary_sha256": {label: hashlib.sha256(exe.read_bytes()).hexdigest()
                                for label, exe in exes.items()},
              "rounds": [], "complete": False}
    for order in (("c2", "d5"), ("d5", "c2"), ("c2", "d5")):
        readings = {}
        for label in order:
            readings[label] = run(exes[label], args.source, 600)
            if readings[label].get("timeout") or readings[label].get("exit") not in (0, 1):
                raise SystemExit(f"{label}: timeout or abnormal exit: {readings[label]}")
            print(label, readings[label]["seconds"], flush=True)
        assert (readings["c2"]["exit"], readings["c2"]["stdout_sha256"], readings["c2"]["stderr_sha256"]) == (
            readings["d5"]["exit"], readings["d5"]["stdout_sha256"], readings["d5"]["stderr_sha256"])
        report["rounds"].append({"order": order, "results": readings})
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    medians = {label: statistics.median(round_["results"][label]["seconds"] for round_ in report["rounds"])
               for label in exes}
    report["medians_seconds"] = medians
    report["d5_over_c2"] = round(medians["d5"] / medians["c2"], 4)
    report["within_10_percent"] = medians["d5"] <= medians["c2"] * 1.10
    report["complete"] = True
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"medians_seconds": medians, "d5_over_c2": report["d5_over_c2"],
                      "within_10_percent": report["within_10_percent"]}))
    return 0 if report["within_10_percent"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
