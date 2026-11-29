#!/usr/bin/env python3
"""Reproduce D14 performance cases; compare complete CLI bytes and exit codes."""

import argparse
import hashlib
import json
import subprocess
import time
from pathlib import Path


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sources():
    worst = ("fn Main(){let k=1;let pp=true;var a=[];var b=[];var c=[];"
             "let a0=[b[0],(if pp then [b[0]] else (if pp then [c] else "
             "(if true then true else a)))];let a1=[b[k],(if pp then b[1] else 1)];"
             "c=[a];let a2=[[],(if false then (if pp then false else true) else []),b[0]];"
             "c=Some(b);for it in c {(if pp then [b] else [[b[1]],c[0],c]);}a=a;}")
    reduced = ("fn Main(){let pp=true;var a=[];var b=[];var c=[];"
               "let a0=[b[0],(if pp then [b[0]] else (if pp then [c] else "
               "(if true then true else a)))];c=[a];a=a;}")
    mock = ("fn Main(){var q=[];q[0]=MockOpen(1);" +
            "".join(f"let a{i}=[1];let b{i}=a{i};" for i in range(4000)) + "}")
    cases = {
        "worst_327": worst.encode("ascii"),
        "reduced_148": reduced.encode("ascii"),
        "mock_4000": mock.encode("ascii"),
    }
    for n in (800, 1600, 3200):
        cases[f"qr_{n}"] = (
            "fn Main(){var q=[];var r=[];" + "q=[r];r=[q];" * n + "}"
        ).encode("ascii")
    for n in (500, 1000, 2000, 4000):
        cases[f"some_empty_{n}"] = (
            "fn Main(){var q=[];q[0]=MockOpen(1);" + "q=Some(q);q=[];" * n + "}"
        ).encode("ascii")
    return cases


def run(exe, case, timeout):
    start = time.perf_counter()
    try:
        result = subprocess.run(
            [str(exe), "check", str(case), "--profile", "f0-0003-b-v1", "--format", "json"],
            capture_output=True,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return {"seconds": round(time.perf_counter() - start, 3), "timeout": True}
    return {
        "seconds": round(time.perf_counter() - start, 3),
        "exit": result.returncode,
        "stdout_sha256": sha(result.stdout),
        "stderr_sha256": sha(result.stderr),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--cases", nargs="*", help="Run only the named generated cases")
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    report = {"schema": "i07c-c2-d14-perf-v1", "binaries": {}, "cases": {}}
    for name, exe in (("main", args.main_exe), ("candidate", args.candidate_exe)):
        report["binaries"][name] = sha(exe.read_bytes())
    selected = sources()
    if args.cases:
        unknown = set(args.cases) - selected.keys()
        if unknown:
            parser.error(f"unknown cases: {', '.join(sorted(unknown))}")
        selected = {name: selected[name] for name in args.cases}
    for name, source in selected.items():
        case = args.case_dir / f"{name}.n"
        case.write_bytes(source)
        runs = {label: run(exe, case, args.timeout) for label, exe in
                (("main", args.main_exe), ("candidate", args.candidate_exe))}
        equal = (runs["main"].get("exit") == runs["candidate"].get("exit") and
                 runs["main"].get("stdout_sha256") == runs["candidate"].get("stdout_sha256") and
                 runs["main"].get("stderr_sha256") == runs["candidate"].get("stderr_sha256"))
        report["cases"][name] = {"bytes": len(source), "source_sha256": sha(source),
                                 "runs": runs, "equal_bytes": equal}
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(name, runs, "equal_bytes", equal, flush=True)


if __name__ == "__main__":
    main()
