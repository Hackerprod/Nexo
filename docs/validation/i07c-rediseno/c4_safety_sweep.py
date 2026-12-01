"""Deterministic C4 safety gate: main rejection must survive unless oracle accepts.

Run through scripts/heavy-lock.py. This never edits the product or derives
expected diagnostics from the candidate. A candidate is mandatory for C4 PASS.
"""
import argparse
import hashlib
import json
import random
from pathlib import Path

from c4_r39_audit import check, oracle_batch

VALUES = ("q", "r", "s", "q[0]", "r[0]", "[]", "[1]", "[true]",
          "[[1]]", "[q]", "[r]", "[q,r]", "ar", "true", "1")
CONDS = ("true", "false", "p", "1", "q", "r")


def source(rng, index):
    # A unique independent binding keeps the source corpus reproducible while
    # the suffix varies constructor, alias, join, projection and assignment.
    pre = f"fn Main(){{let pad{index}={index};let p=true;let ar=[1];var q=[];var r=[];var s=[];"
    value = lambda: rng.choice(VALUES)
    cond = lambda: rng.choice(CONDS)
    statements = []
    for j in range(1 + index % 4):
        mode = rng.randrange(7)
        if mode == 0:
            statements.append(f"let a{j}=[{value()},{value()}];")
        elif mode == 1:
            statements.append(f"let a{j}=(if {cond()} then {value()} else {value()});")
        elif mode == 2:
            statements.append(f"{rng.choice(('q','r','s'))}={value()};")
        elif mode == 3:
            statements.append(f"(if {cond()} then {value()} else (if {cond()} then {value()} else {value()}));")
        elif mode == 4:
            statements.append(f"let a{j}={value()};")
        elif mode == 5:
            statements.append(f"Print([{value()},{value()}]);")
        else:
            statements.append(f"{rng.choice(('q','r','s'))}=[{value()}];")
    return pre + "".join(statements) + "}"


def sha(exe):
    return hashlib.sha256(exe.read_bytes()).hexdigest()


def b39_sources(directory):
    risk = ("fn Main(){let p=true;let ar=[1];var q=[];var r=[];var s=[];"
            "q=r;let a1=[[1]];r=r;s=(if true then q[0] else "
            "(if p then [q] else [[1]]));}")
    sources = [risk]
    if directory and directory.is_dir():
        result = directory / "results.json"
        if result.is_file():
            sources.extend(row["src"] for row in json.loads(result.read_text(encoding="utf-8")).values()
                           if isinstance(row, dict) and "src" in row)
        for path in sorted(directory.glob("fuzz-ex-*.json")):
            groups = json.loads(path.read_text(encoding="utf-8"))
            for rows in groups.values():
                sources.extend(row[0] for row in rows if isinstance(row, list) and row
                               and isinstance(row[0], str) and row[0].startswith("fn Main()"))
    return list(dict.fromkeys(sources))


def run(main, candidate, n, seed, b39_dir):
    rng = random.Random(seed)
    counts = dict(generated=0, oracle_modeled=0, oracle_unmodeled=0,
                  main_rejected=0, main_rejected_candidate_accepted=0,
                  main_rejected_candidate_accepted_oracle_rejected=0,
                  main_rejected_candidate_accepted_oracle_unmodeled=0,
                  main_rejected_candidate_accepted_oracle_accepted=0,
                  candidate_hard_error=0)
    examples = []
    source_hash = hashlib.sha256()
    generated = [source(rng, i) for i in range(n)]
    extras = [s for s in b39_sources(b39_dir) if s not in set(generated)]
    all_sources = generated + extras
    for start in range(0, len(all_sources), 500):
        srcs = {str(i): all_sources[i] for i in range(start, min(start + 500, len(all_sources)))}
        for src in srcs.values():
            source_hash.update(src.encode("ascii") + b"\n")
        answers = oracle_batch(srcs)
        for key, src in srcs.items():
            counts["generated"] += 1
            answer = answers[key]
            modeled = not answer.get("unmodeled") and not answer.get("no_fijado")
            counts["oracle_modeled" if modeled else "oracle_unmodeled"] += 1
            main_sites = check(main, src)
            cand_sites = check(candidate, src)
            if main_sites:
                counts["main_rejected"] += 1
                if not cand_sites:
                    counts["main_rejected_candidate_accepted"] += 1
                    if not modeled:
                        label = "oracle_unmodeled"
                    elif answer["diagnostics"]:
                        label = "oracle_rejected"
                    else:
                        label = "oracle_accepted"
                    counts["main_rejected_candidate_accepted_" + label] += 1
                    if len(examples) < 40:
                        examples.append(dict(source=src, main=main_sites,
                                             candidate=cand_sites, oracle=answer,
                                             classification=label))
    return dict(schema="i07c-c4-safety-v1", seed=seed, requested=n,
                b39_extra_sources=len(extras),
                source_set_sha256=source_hash.hexdigest(),
                main_sha256=sha(main), candidate_sha256=sha(candidate),
                counts=counts, examples=examples)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--count", type=int, default=30000)
    parser.add_argument("--seed", type=int, default=391188)
    parser.add_argument("--b39-dir", type=Path, default=Path("C:/nexo-work/val/b39-h"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.count < 30000:
        parser.error("C4 gate requires at least 30,000 sources")
    result = run(args.main_exe, args.candidate_exe, args.count, args.seed, args.b39_dir)
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n",
                           encoding="utf-8")
    print(json.dumps(result["counts"]))
    if result["counts"]["main_rejected_candidate_accepted_oracle_rejected"] or result["counts"]["main_rejected_candidate_accepted_oracle_unmodeled"]:
        raise SystemExit(1)
