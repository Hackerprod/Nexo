#!/usr/bin/env python3
"""Run a disposable counter build beside an unmodified C2 binary."""

import argparse
import hashlib
import json
import re
import subprocess
import time
from pathlib import Path

from d14_read_curve import source


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(exe, case, timeout):
    start = time.perf_counter()
    completed = subprocess.run(
        [str(exe), "check", str(case), "--profile", "f0-0003-b-v1",
         "--format", "json"],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout, check=False,
    )
    if completed.returncode not in (0, 1):
        raise SystemExit(f"abnormal exit: {exe}: {completed.returncode}")
    return {
        "seconds": round(time.perf_counter() - start, 6),
        "exit": completed.returncode,
        "stdout_sha256": sha(completed.stdout),
        "stderr_sha256": sha(completed.stderr),
        "stderr": completed.stderr.decode("utf-8", errors="replace"),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--instrumented-exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--sizes", type=int, nargs="+",
                        default=[500, 1000, 2000, 4000, 8000])
    parser.add_argument("--timeout", type=int, default=900)
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    report = {"schema": "i07c-d14-read-counters-v1", "cases": {},
              "binary_sha256": {"baseline": sha(args.baseline_exe.read_bytes()),
                                "instrumented": sha(args.instrumented_exe.read_bytes())},
              "complete": False}
    for n in args.sizes:
        case = args.case_dir / "d14_reads.n"
        data = source(n)
        case.write_bytes(data)
        baseline = run(args.baseline_exe, case, args.timeout)
        instrumented = run(args.instrumented_exe, case, args.timeout)
        if (baseline["exit"], baseline["stdout_sha256"]) != (
                instrumented["exit"], instrumented["stdout_sha256"]):
            raise SystemExit(f"instrumentation changed CLI output at N={n}")
        marks = re.findall(r"^D14 (.*)$", instrumented.pop("stderr"), re.MULTILINE)
        if not marks:
            raise SystemExit(f"no D14 counter marker at N={n}")
        counters = {key: int(value) for key, value in
                    re.findall(r"([a-z_]+)=(\d+)", marks[-1])}
        baseline.pop("stderr")
        report["cases"][str(n)] = {
            "source_sha256": sha(data), "bytes": len(data),
            "baseline": baseline, "instrumented": instrumented,
            "counter_markers": len(marks), "counters": counters,
        }
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(n, counters, flush=True)
    report["complete"] = True
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
