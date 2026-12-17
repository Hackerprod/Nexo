"""Finite Push witness sweep across order, consumers, nesting and control.

Each program has an independent numeric marker; no compiler output is used
to construct its expected acceptance, conflict, or runtime result.
"""
from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

PROFILE = "f0-0005-b-v1"
CONSUMERS = ("Push", "Pop", "JoinArrays")
WRAPPERS = ("plain", "if", "while", "match", "for", "closure", "function")


def program(axes):
    consumer, order, wrapper, nested, conflict, binding, marker = axes
    place = "a[0]" if nested else "a"
    declaration = "var a=[[]];" if nested else "var a=[];"
    reference = "m" if binding else str(marker)
    prelude = f"let m:I64={marker};" if binding else ""
    first = f"Push(edit {place},{reference});"
    consume = (
        f"Push(edit {place},{marker + 1});",
        f"let x=Pop(edit {place});",
        f"let x=JoinArrays({place},{place});",
    )[consumer]
    second = f"Push(edit {place},{'true' if conflict else marker + 2});"
    parts = (
        ((first, second, consume), (first, consume, second),
         (consume, first, second), (consume, first, f"let y=Len({place});", second))[order]
        if conflict else
        ((first, consume), (consume, first), (first, consume, second),
         (consume, first, second))[order]
    )
    length = (1 if consumer == 0 else 0) + 1 + (1 if len(parts) == 3 else 0)
    if consumer == 1 and order in (0, 2):
        length -= 1
    body = declaration + prelude + "".join(parts)
    if not conflict:
        body += f"AssertEq(Len({place}),{length});"
    wrapped = (
        body,
        "if true{" + body + "}",
        "while false{" + body + "}",
        "match true{true=>{" + body + "},false=>{}}",
        "for i in 0..<1{" + body + "}",
        "var f=fn [](){" + body + "};edit f();",
        None,
    )[wrapper]
    if wrapper == 6:
        return "fn F(){" + body + "}fn Main(){F();}"
    return "fn Main(){" + wrapped + "}"


def axes_all(values):
    for consumer in range(3):
        for order in range(4):
            for wrapper in range(7):
                for nested in range(2):
                    for conflict in range(2):
                        for binding in range(2):
                            for marker in range(1, values + 1):
                                yield consumer, order, wrapper, nested, conflict, binding, marker


def invoke(binary, verb, directory):
    try:
        run = subprocess.run([str(binary), verb, "case.n", "--profile", PROFILE,
                              "--format", "json"], cwd=directory, capture_output=True,
                             timeout=120)
        return run.returncode, json.loads(run.stdout), run.stdout, run.stderr
    except (subprocess.TimeoutExpired, ValueError, UnicodeDecodeError):
        return -1, None, b"", b""


def diagnosis(result):
    if result[1] is None:
        return "invalid_output"
    diagnostics = result[1].get("diagnostics") or []
    if diagnostics:
        first = diagnostics[0]
        return first.get("code", "missing_code") + "/" + str(first.get("data", {}).get("pending_scope", ""))
    return result[1].get("outcome", {}).get("kind", "missing_outcome")


def scan(chunk, bins, temp_root):
    counts = Counter()
    examples = []
    with tempfile.TemporaryDirectory(prefix="f5-push-", dir=temp_root) as temp:
        directory = Path(temp)
        path = directory / "case.n"
        for axes in chunk:
            source = program(axes)
            path.write_text(source, encoding="utf-8")
            main = invoke(bins["main"], "check", directory)
            previous = invoke(bins["previous"], "check", directory)
            debug = invoke(bins["debug"], "check", directory)
            release = invoke(bins["release"], "check", directory)
            debug_run = invoke(bins["debug"], "run", directory)
            release_run = invoke(bins["release"], "run", directory)
            current = (debug, release, debug_run, release_run)
            conflict = axes[4]
            if any(item[1] is None for item in (main, previous, *current)):
                category = "invalid_output"
            elif any(item[1].get("outcome", {}).get("kind") == "driver_error" for item in current):
                category = "internal_error"
            elif debug[2] != release[2] or debug_run[2] != release_run[2]:
                category = "debug_release_divergence"
            elif debug[2] != debug_run[2] and debug[1]["diagnostics"]:
                category = "check_run_diagnostic_divergence"
            elif conflict:
                first = (debug[1].get("diagnostics") or [{}])[0]
                where = source.index("true);", source.index("Push(edit"))
                valid = (debug[0] == 1 and debug_run[0] == 1
                         and first.get("code") == "NX-E0102"
                         and first.get("subcause") == "type_mismatch"
                         and first.get("primary_span", {}).get("start") == where
                         and first.get("primary_span", {}).get("end") == where + 4
                         and first.get("data") == {"expected_type": "I64", "found_type": "Bool"})
                category = "expected_conflict:" + diagnosis(main) + ":" + diagnosis(previous) if valid else "wrong_conflict"
            elif (debug[0], debug_run[0]) != (0, 0) or [debug[1]["outcome"]["kind"], debug_run[1]["outcome"]["kind"]] != ["checked", "unit"]:
                category = "valid_program_rejected"
            elif any(debug_run[1].get(key) for key in ("stdout", "events", "observations", "diagnostics")):
                category = "wrong_execution"
            elif any(item[0] == 0 and item[2] != debug[2] for item in (main, previous)):
                category = "prior_acceptance_changed"
            else:
                category = "accepted:" + diagnosis(main) + ":" + diagnosis(previous)
            counts[category] += 1
            if category.split(":", 1)[0] not in ("expected_conflict", "accepted") and len(examples) < 12:
                examples.append({"axes": axes, "source": source, "category": category,
                                 "main": diagnosis(main), "previous": diagnosis(previous),
                                 "debug": diagnosis(debug), "release": diagnosis(release)})
    return counts, examples


def main():
    parser = argparse.ArgumentParser()
    for name in ("main", "previous", "debug", "release"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--values", type=int, default=450)
    parser.add_argument("--jobs", type=int, default=24)
    parser.add_argument("--temp", type=Path, default=Path("C:/nexo-work/tmp"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.values < 1 or args.jobs != 24:
        parser.error("this campaign uses 24 workers and a positive marker count")
    bins = {name: getattr(args, name).resolve() for name in ("main", "previous", "debug", "release")}
    if any(not binary.is_file() for binary in bins.values()) or not args.temp.is_dir():
        parser.error("all four binaries and the temporary directory must exist")
    seen = set()
    chunks = []
    chunk = []
    corpus_hash = hashlib.sha256()
    for axes in axes_all(args.values):
        digest = hashlib.sha256(program(axes).encode()).digest()
        if digest in seen:
            raise AssertionError("duplicate source")
        seen.add(digest)
        corpus_hash.update(digest)
        chunk.append(axes)
        if len(chunk) == 100:
            chunks.append(chunk)
            chunk = []
    if chunk:
        chunks.append(chunk)
    counts = Counter()
    examples = []
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = [pool.submit(scan, part, bins, args.temp) for part in chunks]
        for index, future in enumerate(as_completed(futures), 1):
            partial, failures = future.result()
            counts.update(partial)
            examples.extend(failures[:max(0, 100 - len(examples))])
            if index % 20 == 0 or index == len(futures):
                print(f"chunks={index}/{len(futures)} programs={counts.total()} unexpected={sum(v for k,v in counts.items() if k.split(':',1)[0] not in ('accepted','expected_conflict'))}", flush=True)
    report = {"programs": counts.total(), "unique": len(seen), "sha256": corpus_hash.hexdigest(),
              "workers": args.jobs, "counts": dict(counts), "examples": examples}
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("programs", "unique", "workers", "counts")}, ensure_ascii=False))
    return int(bool(examples))


if __name__ == "__main__":
    raise SystemExit(main())
