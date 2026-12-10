#!/usr/bin/env python3
"""D14 identity fuzz: own generator + byte comparison of two nexo binaries.

The generator mixes the families that stress the pending-reader index:
unions of components through reads, `if` joins (also failing ones that roll
back), later assignments, cycles q/r, `Some(q)`, projections, chains of
unions and low solver quotas (L-1/L/L+1 -> NX-E0003). Rows are deterministic
by seed. The comparison covers exit code, stdout and stderr of
`check --format json`.
"""

import argparse
import concurrent.futures
import hashlib
import json
import random
import subprocess
from pathlib import Path

PROFILES = ("f0-0003-b-v1", "f0-0002-b-v2")
QUOTA_PROFILE = "f0-0002-b-test-types-32-v2"

READS = (
    "q[0]", "r[0]", "s[0]", "q[k]", "r[k]", "q", "r", "s", "[q]", "[r]",
    "(if p then q else r)", "(if p then q[0] else r[0])", "(if p then q else s)",
    "(if p then [q] else r)", "(if p then q[k] else 1)", "(if p then r else [])",
    "(if false then s[0] else q)", "(if p then (if p then q else r) else s)",
)
ASSIGNS = (
    "q=[1];", "q=[true];", "r=[1];", "r=[true];", "s=[1];", "s=[q];", "q=[r];",
    "r=[q];", "q=r;", "s=q;", "r=s;", "q=Some(q);", "r=Some(r);", "q=[];", "r=[];",
    "s=[];", "q[0]=MockOpen(1);", "q[0]=1;", "r[0]=true;", "q=[q[0]];",
)
FAILING = (
    "let b{i}=[{x},(if p then 1 else true)];",
    "let b{i}=(if p then q[0] else true);",
    "let b{i}=[(if p then 1 else true),{x}];",
    "let b{i}=[{x},{y},(if p then q else 1)];",
)
LOOPS = (
    "for it in q {{(if p then [r] else [[r[1]],q[0],q]);}}",
    "for it in s {{let c{i}=[{x},it];}}",
)


def statement(rng, index):
    kind = rng.randrange(100)
    x, y, z = rng.choice(READS), rng.choice(READS), rng.choice(READS)
    if kind < 52:
        return f"let a{index}=[{x},{y}];"
    if kind < 62:
        return f"let a{index}=[{x},{y},{z}];"
    if kind < 82:
        return rng.choice(ASSIGNS)
    if kind < 92:
        return rng.choice(FAILING).format(i=index, x=x, y=y)
    if kind < 96:
        return rng.choice(LOOPS).format(i=index, x=x, y=y)
    return f"let a{index}=[{x}];let c{index}=a{index};"


def program(seed):
    rng = random.Random(seed * 7919 + 17)
    kind = seed % 10
    head = "fn Main(){let p=true;let k=1;var q=[];var r=[];var s=[];"
    count = rng.randrange(3, 14)
    body = "".join(statement(rng, i) for i in range(count))
    if kind in (0, 1, 2):
        # witness arrives late: the readers stay pending until then
        body += rng.choice(("q=[1];", "r=[true];", "s=[1];", "q=[1];r=[1];"))
    elif kind in (3, 4):
        # repeated reads of one shape (the D14 pattern at small scale)
        n = rng.randrange(2, 9)
        body = "".join(f"let a{i}=[q[0],(if p then q else r)];" for i in range(n)) + body + "q=[1];"
    elif kind == 5:
        n = rng.randrange(2, 7)
        body = "q=[r];r=[q];" * n + body + rng.choice(("q=[1];", "r=[true];", ""))
    elif kind == 6:
        body = body + "".join(rng.choice(ASSIGNS) for _ in range(rng.randrange(1, 6)))
    elif kind == 7:
        body = "q[0]=MockOpen(1);" + "".join(
            rng.choice(("q=Some(q);q=[];", "r=Some(q);", "s=[r];")) for _ in range(rng.randrange(1, 7))
        ) + body
    elif kind == 8:
        # nested Option/Result binds clone the Checker (AtomicSnapshot::Checker)
        # while readers are pending
        n = rng.randrange(1, 5)
        reads = "".join(f"let a{i}=[q[0],(if p then q else r)];" for i in range(n))
        tail = rng.choice((
            "let z=Some(Some(q[0]));", "var o=Some(q[0]);let w=Some(o);",
            "var z=Some(Some(q[0]));z=Some(Some(true));",
            "let z=(if p then Some(Some(q[0])) else Some(Some(true)));",
            "var z=Some(Some(q[0]));var y=Some(Some(true));z=y;",
            "let z=[Some(Some(1)),Some(Some(true)),Some(Some(q[0]))];",
            "let z=Some(Some(q[0]));let y:Option<Option<Bool>>=z;",
        ))
        body = reads + tail + rng.choice((reads, "")) + body + rng.choice(("q=[1];", "q=[true];", ""))
    # kind 9: plain mix
    profile = PROFILES[(seed // 10) % 2]
    return profile, head + body + "}"


def quota_program(seed):
    rng = random.Random(seed * 104729 + 3)
    # value declarations consume the 32-step TYPES budget around the frontier
    n = rng.randrange(10, 20)
    head = "fn Main(){let p=true;var q=[];var r=[];"
    decls = "".join(f"let v{i}:I64=0;" for i in range(n))
    reads = "".join(
        f"let a{i}=[{rng.choice(READS[:2])},(if p then q else r)];" for i in range(rng.randrange(1, 4))
    )
    order = rng.randrange(3)
    if order == 0:
        body = decls + reads
    elif order == 1:
        body = reads + decls
    else:
        body = reads[: len(reads) // 2] + decls + reads[len(reads) // 2:]
    return QUOTA_PROFILE, head + body + rng.choice(("q=[1];", "r=[true];", "")) + "}"


def rows(count):
    seen = set()
    seed = 0
    produced = 0
    while produced < count:
        item = quota_program(seed) if seed % 7 == 6 else program(seed)
        seed += 1
        if item in seen:
            continue
        seen.add(item)
        produced += 1
        yield item


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(exe, profile, text, case):
    case.write_bytes(text.encode("utf-8"))
    result = subprocess.run(
        [str(exe), "check", str(case), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=60, check=False,
    )
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path)
    parser.add_argument("--candidate-exe", type=Path)
    parser.add_argument("--case-dir", type=Path)
    parser.add_argument("--count", type=int, default=62000)
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--gen-only", action="store_true")
    args = parser.parse_args()
    items = list(rows(args.count))
    digest = hashlib.sha256()
    for profile, text in items:
        digest.update(profile.encode() + b"\0" + text.encode() + b"\0")
    print(f"generated {len(items)} unique rows, sha256 {digest.hexdigest()}")
    if args.gen_only:
        return
    if not 1 <= args.workers <= 4:
        parser.error("1-4 workers")
    args.case_dir.mkdir(parents=True, exist_ok=True)
    failures = []
    codes = {}

    # one case file pair per worker slot; rows are dealt by index modulo workers
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for lo in range(0, len(items), 4096):
            chunk = range(lo, min(lo + 4096, len(items)))
            def worker(slot):
                out = []
                for index in chunk:
                    if index % args.workers != slot:
                        continue
                    profile, text = items[index]
                    base_case = args.case_dir / f"s{slot}.n"
                    cand_case = args.case_dir / f"s{slot}.n"
                    out.append((index, run(args.baseline_exe, profile, text, base_case),
                                run(args.candidate_exe, profile, text, cand_case)))
                return out
            for result in pool.map(worker, range(args.workers)):
                for index, base, cand in result:
                    codes[base[0]] = codes.get(base[0], 0) + 1
                    if base != cand:
                        failures.append({
                            "index": index, "profile": items[index][0], "source": items[index][1],
                            "base": [base[0], sha(base[1]), sha(base[2])],
                            "cand": [cand[0], sha(cand[1]), sha(cand[2]), cand[2][:300].decode("utf-8", "replace")],
                        })
            print(f"{chunk.stop}/{len(items)} failures={len(failures)}", flush=True)
    report = {
        "schema": "i07c-d14-fuzz-v1",
        "rows": len(items),
        "rows_sha256": digest.hexdigest(),
        "exit_codes": {str(k): v for k, v in sorted(codes.items())},
        "baseline_sha256": sha(args.baseline_exe.read_bytes()),
        "candidate_sha256": sha(args.candidate_exe.read_bytes()),
        "differences": len(failures),
        "examples": failures[:20],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in report.items() if k != "examples"}))
    raise SystemExit(1 if failures else 0)


if __name__ == "__main__":
    main()
