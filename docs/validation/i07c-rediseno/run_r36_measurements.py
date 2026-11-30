#!/usr/bin/env python3
"""Run the final r36 oracle, quota and D14 measurements under one lock."""

from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TMP = Path("D:/nexo-work/tmp")


def run(script, *args):
    command = [sys.executable, "-B", str(HERE / script), *map(str, args)]
    subprocess.run(command, cwd=ROOT, check=True)


def main():
    candidate = TMP / "i07c-r2-r36.exe"
    main_exe = TMP / "i07c-r2-main-origin.exe"
    r1 = TMP / "i07c-r2-r1-base.exe"
    trace = TMP / "i07c-r2-trace.exe"
    for exe in (candidate, main_exe, r1, trace):
        assert exe.is_file(), exe
    run("audit_ifjoinrecord_r2_r36.py",
        "--candidate-exe", candidate, "--main-exe", main_exe,
        "--r1-exe", r1, "--case", TMP / "i07c-r2-r36-case.nx",
        "--out", HERE / "c3-r2-r36-site-audit.json",
        "--sample", HERE / "c3-r2-sample3-for-b.json",
        "--discriminators", ROOT / "tests/fixtures/i07c/r2_g1_discriminators.tsv")
    run("measure_ifjoinrecord_r2_quota.py",
        "--baseline-exe", r1, "--candidate-exe", candidate,
        "--trace-exe", trace, "--case", TMP / "i07c-r2-r36-quota.nx",
        "--output", HERE / "c3-r2-quota-r36.json")
    run("measure_ifjoinrecord_r2_quota_r36.py",
        "--r1-exe", r1, "--r2-exe", candidate,
        "--case", TMP / "i07c-r2-r36-quota5.nx",
        "--output", HERE / "c3-r2-quota-five-r36.json")
    run("measure_ifjoinrecord_r2_d14_r36.py",
        "--r1-exe", r1, "--r2-exe", candidate,
        "--source", HERE / "c3-d14-reads8000.n",
        "--case", TMP / "i07c-r2-r36-d14.n",
        "--output", HERE / "c3-r2-d14-8000-r36.json",
        "--rounds", 3)


if __name__ == "__main__":
    main()
