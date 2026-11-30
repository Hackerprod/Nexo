"""Interleaved 65 KiB result_match126 comparison of R1 and C3 test binaries."""

import argparse
import ctypes
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts"))
from i07c_stack_probe.probe import sources  # noqa: E402

CHILD = "check::types::j16_probe_types::s3_types_or_checker_child"


class FileTime(ctypes.Structure):
    _fields_ = [("low", ctypes.c_uint32), ("high", ctypes.c_uint32)]


def cpu_times():
    idle, kernel, user = FileTime(), FileTime(), FileTime()
    if not ctypes.windll.kernel32.GetSystemTimes(
        ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user)
    ):
        raise OSError("GetSystemTimes failed")
    def integer(value):
        return (value.high << 32) + value.low
    return integer(idle), integer(kernel), integer(user)


def wilson(failures, total):
    z = 1.96
    p = failures / total
    den = 1 + z * z / total
    center = (p + z * z / (2 * total)) / den
    radius = z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total)) / den
    return [center - radius, center + radius]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--r1", type=Path, required=True)
    parser.add_argument("--c3", type=Path, required=True)
    parser.add_argument("--repetitions", type=int, default=105)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    assert platform.system() == "Windows" and args.repetitions >= 100
    assert args.r1.is_file() and args.c3.is_file()
    source = sources()["result_match126"]
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "result_match126.n"
        path.write_text(source, encoding="ascii")
        env = os.environ.copy()
        env.update(I07C_S3_SOURCE=str(path), I07C_S3_MODE="TYPES", I07C_S3_STACK_KIB="65")
        rows = []
        before = cpu_times()
        started = time.time()
        for index in range(args.repetitions):
            for label, exe in (("R1", args.r1), ("C3", args.c3)) if index % 2 == 0 else (("C3", args.c3), ("R1", args.r1)):
                one = cpu_times()
                result = subprocess.run([str(exe), "--exact", CHILD, "--nocapture"],
                                        env=env, capture_output=True, timeout=120, check=False)
                two = cpu_times()
                total = (two[1] + two[2]) - (one[1] + one[2])
                busy = 1 - (two[0] - one[0]) / total if total else None
                rows.append({"index": index, "binary": label, "exit": result.returncode,
                             "overflow": result.returncode & 0xffffffff == 0xC00000FD,
                             "cpu_busy": busy})
            if index % 20 == 19:
                print(f"completed {index + 1}/{args.repetitions} pairs", flush=True)
        after = cpu_times()
    total = (after[1] + after[2]) - (before[1] + before[2])
    summary = {}
    for label in ("R1", "C3"):
        selected = [row for row in rows if row["binary"] == label]
        failures = sum(row["exit"] != 0 for row in selected)
        summary[label] = {"failures": failures, "total": len(selected),
                          "rate": failures / len(selected), "wilson_95": wilson(failures, len(selected)),
                          "exe_sha256": hashlib.sha256((args.r1 if label == "R1" else args.c3).read_bytes()).hexdigest()}
    result = {"case": "result_match126", "stack_kib": 65, "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
              "started_unix": started, "elapsed_seconds": time.time() - started,
              "overall_cpu_busy": 1 - (after[0] - before[0]) / total if total else None,
              "summary": summary, "rows": rows}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"summary": summary, "overall_cpu_busy": result["overall_cpu_busy"],
                      "elapsed_seconds": result["elapsed_seconds"]}), flush=True)


if __name__ == "__main__":
    main()
