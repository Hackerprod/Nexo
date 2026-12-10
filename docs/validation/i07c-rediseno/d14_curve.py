#!/usr/bin/env python3
"""Interleaved release timing of the D14 repeated-read pattern for N binaries.

Patterns: `reads` (let aI=[q[0],(if p then q else r)]; ... q=[1]), and the C2
patterns (327 B, 148 B, q/r cycle, MockOpen + Some(q) pairs). Every round runs
each binary once per case in rotated order; exit code, stdout and stderr
hashes must agree across binaries (reported, not asserted here).
"""

import argparse
import hashlib
import json
import math
import statistics
import subprocess
import time
from pathlib import Path


def reads(n):
    return ("fn Main(){let p=true;var q=[];var r=[];"
            + "".join(f"let a{i}=[q[0],(if p then q else r)];" for i in range(n))
            + "q=[1];}")


def cases(names, sizes):
    worst = ("fn Main(){let k=1;let pp=true;var a=[];var b=[];var c=[];"
             "let a0=[b[0],(if pp then [b[0]] else (if pp then [c] else "
             "(if true then true else a)))];let a1=[b[k],(if pp then b[1] else 1)];"
             "c=[a];let a2=[[],(if false then (if pp then false else true) else []),b[0]];"
             "c=Some(b);for it in c {(if pp then [b] else [[b[1]],c[0],c]);}a=a;}")
    reduced = ("fn Main(){let pp=true;var a=[];var b=[];var c=[];"
               "let a0=[b[0],(if pp then [b[0]] else (if pp then [c] else "
               "(if true then true else a)))];c=[a];a=a;}")
    out = {}
    for name in names:
        if name == "reads":
            for n in sizes:
                out[f"reads_{n}"] = reads(n)
        elif name == "worst":
            out["worst_327"] = worst
        elif name == "reduced":
            out["reduced_148"] = reduced
        elif name == "qr":
            for n in sizes:
                out[f"qr_{n}"] = "fn Main(){var q=[];var r=[];" + "q=[r];r=[q];" * n + "}"
        elif name == "some":
            for n in sizes:
                out[f"some_{n}"] = ("fn Main(){var q=[];q[0]=MockOpen(1);"
                                    + "q=Some(q);q=[];" * n + "}")
    return out


def run(exe, case, timeout, profile):
    start = time.perf_counter()
    try:
        done = subprocess.run(
            [str(exe), "check", str(case), "--profile", profile, "--format", "json"],
            capture_output=True, timeout=timeout, check=False)
    except subprocess.TimeoutExpired:
        return {"seconds": round(time.perf_counter() - start, 3), "timeout": True}
    return {
        "seconds": round(time.perf_counter() - start, 3),
        "exit": done.returncode,
        "stdout_sha256": hashlib.sha256(done.stdout).hexdigest(),
        "stderr_sha256": hashlib.sha256(done.stderr).hexdigest(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", action="append", required=True, help="label=path")
    parser.add_argument("--patterns", nargs="+", default=["reads"])
    parser.add_argument("--sizes", type=int, nargs="+", default=[500, 4000, 8000])
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--profile", default="f0-0003-b-v1")
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    exes = {}
    for item in args.exe:
        label, path = item.split("=", 1)
        exes[label] = Path(path).resolve()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    report = {"profile": args.profile, "binaries": {
        label: hashlib.sha256(path.read_bytes()).hexdigest() for label, path in exes.items()},
        "cases": {}}
    labels = list(exes)
    for name, text in cases(args.patterns, args.sizes).items():
        path = args.case_dir / f"{name}.n"
        path.write_bytes(text.encode("ascii"))
        rows = {label: [] for label in labels}
        identical = True
        for index in range(args.rounds):
            order = labels[index % len(labels):] + labels[:index % len(labels)]
            results = {}
            for label in order:
                results[label] = run(exes[label], path, args.timeout, args.profile)
                rows[label].append(results[label])
            keys = {tuple(results[l].get(k) for k in ("exit", "stdout_sha256", "stderr_sha256"))
                    for l in labels if not results[l].get("timeout")}
            identical &= len(keys) <= 1
        medians = {label: statistics.median(r["seconds"] for r in rows[label]) for label in labels}
        report["cases"][name] = {
            "bytes": len(text), "sha256": hashlib.sha256(text.encode()).hexdigest(),
            "seconds": {label: [r["seconds"] for r in rows[label]] for label in labels},
            "timeouts": {label: sum(1 for r in rows[label] if r.get("timeout")) for label in labels},
            "median": medians, "output_identical_all_rounds": identical,
        }
        line = " ".join(f"{label}={medians[label]:.3f}" for label in labels)
        print(f"{name}: {line} identical={identical}", flush=True)
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    # exponents per label for the reads family
    sizes = sorted(args.sizes)
    if "reads" in args.patterns and len(sizes) > 1:
        report["exponents"] = {}
        for label in labels:
            pts = [(n, report["cases"][f"reads_{n}"]["median"][label]) for n in sizes]
            report["exponents"][label] = [
                round(math.log(b[1] / a[1]) / math.log(b[0] / a[0]), 3)
                for a, b in zip(pts, pts[1:]) if a[1] > 0 and b[1] > 0]
        print("exponents", report["exponents"])
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
