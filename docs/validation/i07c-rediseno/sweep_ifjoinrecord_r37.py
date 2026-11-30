#!/usr/bin/env python3
"""Seeded adversarial sweep of failed if conditions and pending constructors.

The oracle is the independent ADR model in scripts/i07c_rd_oracle.py.  A row
is never treated as validated merely because the candidate agrees with main.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import random
import subprocess
import sys
import threading

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from i07c_rd_oracle import derive  # noqa: E402

SEED = 30112037
PROFILE = "f0-0002-b-v2"
PREFIX = "fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];var s=[];"
CONDITIONS = {
    "bool": ("p", "true", "false"),
    "not_bool": ("ar", "aar", "1"),
    "pending": ("q", "r", "s"),
}
LEAVES = ("1", "2", "true", "ar", "aar", "r3", "q", "r", "s", "[q]", "[r]", "[ar]", "[aar]", "q[0]", "r[0]")
ASSIGNMENTS = ("", "q=r;", "r=q;", "q=[1];", "r=[1];", "s=r;q=s;", "q=r;r=q;", "q=[1];r=q;")
SETUPS = ("", "let b=[q,aar];", "let b=[r,ar];", "let b=(if p then q else ar);")


def fixed():
    """Exact B minima plus ten published, semantically adjacent discriminators.

    B's ten original battery files were deleted after r36.  The latter ten
    are independently generated controls until those sources are supplied.
    """
    short = "fn Main(){let ar=[1];let aar=[[1]];var q=[];var r=[];let a0=[q,aar];let a1=(if true then ar else (if ar then [r] else 1));q=r;}"
    reduced = "fn Main(){let ar=[1];var q=[];var r=[];var s=[];let b=[q,ar];let a0=(if ar then 1 else (if ar then (if ar then [r] else (if true then s else true)) else r));q=r;}"
    bodies = [
        "let a0=(if p then 2 else (if ar then ar else (if p then q else [ar])));",
        "let a2=(if p then true else (if 1 then (if p then s else 1) else r3));",
        "let a0=(if p then 2 else (if ar then ar else (if p then q else [aar])));",
        "let a0=(if p then 2 else (if ar then ar else (if p then q else true)));",
        "let a0=(if p then 2 else (if 1 then ar else (if p then q else [ar])));",
        "let a0=(if p then 2 else (if aar then ar else (if p then q else [ar])));",
        "let a0=(if p then 2 else (if ar then ar else (if p then r else [ar])));",
        "let a0=(if p then 2 else (if ar then ar else (if p then s else [ar])));",
        "let a2=(if p then true else (if ar then (if p then s else 1) else r3));",
        "let a2=(if p then true else (if 1 then (if p then q else 1) else r3));",
        "let a2=(if p then true else (if 1 then (if p then r else 1) else r3));",
        "let a2=(if p then true else (if 1 then (if p then s else 2) else r3));",
    ]
    return [("B-r35-127", short), ("r37-min-162", reduced)] + [("B-r36-M1" if i == 0 else "B-r36-M2" if i == 1 else f"r37-control-{i-1}", PREFIX + body + "}") for i, body in enumerate(bodies)]


def source(rng, index):
    condition_class = ("bool", "not_bool", "pending")[index % 3]
    depth = 1 + (index // 3) % 4
    continuation = ("leaf", "if", "array", "pending")[(index // 12) % 4]
    assignment = ASSIGNMENTS[(index // 48) % len(ASSIGNMENTS)]
    setup = SETUPS[(index // (48 * len(ASSIGNMENTS))) % len(SETUPS)]
    leaf_position = (index // (48 * len(ASSIGNMENTS) * len(SETUPS))) % 4
    inner = rng.choice(LEAVES)
    if continuation == "if":
        inner = f"(if p then {rng.choice(LEAVES)} else {rng.choice(LEAVES)})"
    elif continuation == "array":
        inner = f"[{rng.choice(('q', 'r', 's', 'ar', 'aar'))}]"
    elif continuation == "pending":
        inner = rng.choice(("q", "r", "s"))
    for level in range(depth):
        cond = rng.choice(CONDITIONS[condition_class if level == depth - 1 else rng.choice(tuple(CONDITIONS))])
        other = rng.choice(LEAVES)
        if (leaf_position + level) % 2:
            inner = f"(if {cond} then {inner} else {other})"
        else:
            inner = f"(if {cond} then {other} else {inner})"
    return PREFIX + setup + "let a0=" + inner + ";" + assignment + "}"


def generated(count):
    rng = random.Random(SEED)
    rows = fixed()
    seen = {s for _, s in rows}
    index = 0
    while len(rows) < count:
        s = source(rng, index)
        index += 1
        if s not in seen:
            seen.add(s)
            rows.append((f"generated-{index}", s))
    return rows, index


def site_counter(items):
    return Counter((d["code"], tuple(d["primary"])) for d in items)


def actual_sites(output):
    return Counter((d["code"], (d["primary_span"]["start"], d["primary_span"]["end"]))
                   for d in output["diagnostics"])


def run(exe, case, source):
    case.write_bytes(source.encode("utf-8"))
    result = subprocess.run([str(exe), "check", str(case), "--profile", PROFILE, "--format", "json"],
                            capture_output=True, timeout=20, check=False)
    try:
        output = json.loads(result.stdout)
    except (ValueError, UnicodeDecodeError):
        output = None
    return {"exit": result.returncode, "stderr": result.stderr.decode("utf-8", "replace"), "json": output}


def distance(left, right):
    return sum((left - right).values()) + sum((right - left).values())


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--count", type=int, default=100_000)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--main-exe", type=Path, required=True)
    ap.add_argument("--r1-exe", type=Path, required=True)
    ap.add_argument("--candidate-exe", type=Path, required=True)
    ap.add_argument("--case-dir", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--sample", type=Path)
    args = ap.parse_args()
    assert 1 <= args.workers <= 4 and args.count >= 14
    args.case_dir.mkdir(parents=True, exist_ok=True)
    rows, attempts = generated(args.count)
    assert len({s for _, s in rows}) == args.count
    counters = Counter()
    bad = []
    samples = []
    hashes = {name: hashlib.sha256(exe.read_bytes()).hexdigest() for name, exe in
              (("main", args.main_exe), ("r1", args.r1_exe), ("candidate", args.candidate_exe))}

    def evaluate(row):
        ident, src = row
        oracle = derive(src)
        case = args.case_dir / f"r37-{threading.get_ident()}.n"
        r1 = run(args.r1_exe, case, src)
        candidate = run(args.candidate_exe, case, src)
        if r1["json"] is None or candidate["json"] is None:
            return {"id": ident, "source": src, "oracle": oracle, "r1": r1, "candidate": candidate,
                    "failure": "invalid output"}
        r1s = actual_sites(r1["json"])
        cs = actual_sites(candidate["json"])
        main = run(args.main_exe, case, src)
        ms = actual_sites(main["json"])
        os = site_counter(oracle["diagnostics"])
        required_removed = list(((ms & os) - cs).elements())
        missing = list(((os & r1s) - cs).elements())
        added = list((cs - (ms | os)).elements())
        distances = {"main": distance(ms, os), "r1": distance(r1s, os), "candidate": distance(cs, os)}
        worse = distances["candidate"] > min(distances["main"], distances["r1"])
        failure = bool(required_removed or missing or added or worse)
        return {"id": ident, "source": src, "oracle": oracle, "main": main, "r1": r1,
                "candidate": candidate, "required_removed": required_removed, "missing": missing,
                "added": added, "distances": distances, "changed": cs != r1s, "failure": failure}

    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        for i, row in enumerate(pool.map(evaluate, rows), 1):
            counters["checked"] += 1
            if row["oracle"].get("unmodeled") or row["oracle"].get("error"):
                counters["oracle_unmodeled"] += 1
            if row.get("changed"):
                counters["changed"] += 1
                if row["distances"]["candidate"] < min(row["distances"]["main"], row["distances"]["r1"]):
                    counters["closer"] += 1
            for key in ("required_removed", "missing", "added"):
                counters[key] += len(row.get(key, []))
            if row.get("failure"):
                bad.append(row)
                counters["failures"] += 1
            if row["id"].startswith("B-") or len(samples) < 50 and row.get("changed"):
                samples.append(row)
            if i % 10_000 == 0:
                print(i, "/", args.count, dict(counters), flush=True)
    report = {"schema": "i07c-ifjoinrecord-r37-adversarial-v1", "seed": SEED,
              "requested": args.count, "unique_sources": len(rows), "attempts": attempts,
              "b_r36_original_ten_available": False,
              "profile": PROFILE, "sha256": hashes, "counts": dict(counters),
              "failures": bad[:100], "failure_count": len(bad)}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.sample:
        args.sample.write_text(json.dumps({"seed": SEED, "rows": samples[:50]}, indent=2) + "\n", encoding="utf-8")
    print(dict(counters), flush=True)
    if bad:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
