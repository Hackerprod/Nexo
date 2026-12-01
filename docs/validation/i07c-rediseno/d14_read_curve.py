#!/usr/bin/env python3
"""Measure the frozen D14 repeated-read family with identical source paths."""

import argparse
import hashlib
import json
import math
import statistics
import subprocess
import time
from pathlib import Path


def digest(data):
    return hashlib.sha256(data).hexdigest()


def source(n):
    prefix = "fn Main(){let p=true;var q=[];var r=[];"
    reads = "".join(f"let a{i}=[q[0],(if p then q else r)];" for i in range(n))
    return (prefix + reads + "q=[1];}").encode("ascii")


def run(exe, path, timeout):
    start = time.perf_counter()
    try:
        completed = subprocess.run(
            [str(exe), "check", str(path), "--profile", "f0-0003-b-v1",
             "--format", "json"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            timeout=timeout, check=False,
        )
    except subprocess.TimeoutExpired as exc:
        raise SystemExit(f"timeout: {exe} {path} after {timeout}s") from exc
    result = {
        "seconds": round(time.perf_counter() - start, 6),
        "exit": completed.returncode,
        "stdout_sha256": digest(completed.stdout),
        "stdout_bytes": len(completed.stdout),
        "stderr_sha256": digest(completed.stderr),
        "stderr_bytes": len(completed.stderr),
    }
    if completed.returncode not in (0, 1):
        raise SystemExit(f"abnormal exit: {exe} {path}: {result}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--c2-exe", type=Path, required=True)
    parser.add_argument("--c3-exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--sizes", type=int, nargs="+",
                        default=[500, 1000, 2000, 4000, 8000, 16000])
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--timeout", type=int, default=900)
    args = parser.parse_args()
    if min(args.sizes) <= 0 or args.rounds <= 0:
        parser.error("sizes and rounds must be positive")
    exes = {"main": args.main_exe.resolve(), "c2": args.c2_exe.resolve(),
            "c3": args.c3_exe.resolve()}
    for path in exes.values():
        if not path.is_file():
            parser.error(f"binary missing: {path}")
    args.case_dir.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    report = {
        "schema": "i07c-d14-read-curve-v1",
        "command": "check --profile f0-0003-b-v1 --format json",
        "binaries": {name: {"path": str(path), "sha256": digest(path.read_bytes())}
                     for name, path in exes.items()},
        "cases": {}, "complete": False,
    }
    for n in sorted(set(args.sizes)):
        path = args.case_dir / "d14_reads.n"
        data = source(n)
        path.write_bytes(data)
        case = {"source_sha256": digest(data), "bytes": len(data), "rounds": []}
        report["cases"][str(n)] = case
        for index in range(args.rounds):
            order = list(exes) if index % 2 == 0 else list(reversed(exes))
            readings = {}
            for label in order:
                readings[label] = run(exes[label], path, args.timeout)
                print(n, index, label, readings[label]["seconds"], flush=True)
                case["rounds"].append({"label": label, **readings[label]})
                args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            signatures = {(r["exit"], r["stdout_sha256"], r["stderr_sha256"])
                          for r in readings.values()}
            if len(signatures) != 1:
                raise SystemExit(f"byte mismatch at N={n}, round={index}")
    for case in report["cases"].values():
        case["medians_seconds"] = {
            label: statistics.median(row["seconds"] for row in case["rounds"]
                                     if row["label"] == label)
            for label in exes
        }
    lo, hi = str(min(args.sizes)), str(max(args.sizes))
    report["end_to_end_exponent"] = {
        label: math.log(report["cases"][hi]["medians_seconds"][label] /
                        report["cases"][lo]["medians_seconds"][label]) /
               math.log(int(hi) / int(lo))
        for label in exes
    }
    report["complete"] = True
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
