"""Finite product of later constructor constraints and F5 array operations.

Sources are unique by construction through an independent typed marker. The
accepted result is checked in both execution modes; baseline differences are
classified by their first published diagnostic.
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

KINDS = (
    ("some_array", "Some([])", "Option<Array<I64>>"),
    ("none", "None", "Option<I64>"),
    ("ok", "Ok(1)", "Result<I64,I64>"),
    ("err", "Err(1)", "Result<I64,I64>"),
    ("array", "[]", "Array<I64>"),
    ("nested_some", "Some(Some(1))", "Option<Option<I64>>"),
)
ACTIONS = ("Push(edit a,1);", "Pop(edit a);", "JoinArrays(a,[1]);")
WRAPPERS = ("plain", "if", "while", "match", "for", "closure", "gen")
MODES = ("annotation", "argument", "assert_eq", "assignment", "return")


def source_for(axes: tuple[int, ...]) -> str:
    kind, mode, action, order, wrapper, binding, marker = axes
    _, expression, ty = KINDS[kind]
    expression = expression.replace("1", str(marker))
    declare = f"{('let', 'var')[binding]} s={expression};"
    witness = f"let t:{ty}={expression};"
    determine = (
        f"let t:{ty}=s;",
        "Accept(s);",
        witness + "AssertEq(s,t);",
        f"var t:{ty}={expression};t=s;",
        "",
    )[mode]
    operation = ACTIONS[action].replace("1", str(marker))
    body = (
        declare + determine + operation,
        declare + operation + determine,
        operation + declare + determine,
    )[order]
    body = f"var a:Array<I64>=[{marker}];" + body
    wrapped = (
        body,
        "if true{" + body + "}",
        "while false{" + body + "}",
        "match true{true=>{" + body + "},false=>{}}",
        "for i in 0..<1{" + body + "}",
        "var f=fn [](){" + body + "};edit f();",
        body,
    )[wrapper]
    prefix = f"fn Accept(x:view {ty}){{}}" if mode == 1 else ""
    if mode == 4:
        lead = f"var a:Array<I64>=[{marker}];"
        wrapped_operation = (
            operation,
            "if true{" + operation + "}",
            "while false{" + operation + "}",
            "match true{true=>{" + operation + "},false=>{}}",
            "for i in 0..<1{" + operation + "}",
            "var f=fn [edit a](){" + operation + "};edit f();",
        )[wrapper]
        return_body = (
            declare + wrapped_operation + "return s;",
            wrapped_operation + declare + "return s;",
            declare + "let u=s;" + wrapped_operation + "return u;",
        )[order]
        return prefix + f"fn F()->{ty}{{{lead}{return_body}}}fn Main(){{let sweep_case:I64={marker};F();}}"
    if wrapper == 6:
        return prefix + f"gen fn G()->I64{{{body}yield {marker};}}fn Main(){{let sweep_case:I64={marker};for x in G(){{AssertEq(x,{marker});}}}}"
    return prefix + f"fn Main(){{let sweep_case:I64={marker};{wrapped}}}"


def combinations(values: int):
    for kind in range(len(KINDS)):
        for mode in range(len(MODES)):
            for action in range(len(ACTIONS)):
                for order in range(3):
                    for wrapper in range(len(WRAPPERS)):
                        if mode == 4 and wrapper == 6:
                            continue
                        for binding in range(2):
                            for marker in range(1, values + 1):
                                yield (kind, mode, action, order, wrapper, binding, marker)


def invoke(binary: Path, verb: str, directory: Path):
    try:
        result = subprocess.run(
            [str(binary), verb, "case.n", "--profile", "f0-0005-b-v1", "--format", "json"],
            cwd=directory, capture_output=True, timeout=60,
        )
        return result.returncode, json.loads(result.stdout), result.stdout
    except (subprocess.TimeoutExpired, ValueError, UnicodeDecodeError):
        return -1, None, b""


def diagnostic(result):
    if result[1] is None:
        return "invalid_output"
    diagnostics = result[1]["diagnostics"]
    if diagnostics:
        first = diagnostics[0]
        return first["code"] + "/" + str(first.get("data", {}).get("pending_scope", ""))
    return result[1]["outcome"]["kind"]


def scan(chunk, binaries, temp_root):
    counts = Counter()
    examples = []
    with tempfile.TemporaryDirectory(prefix="f5-late-", dir=temp_root) as temp:
        directory = Path(temp)
        path = directory / "case.n"
        for axes in chunk:
            source = source_for(axes)
            path.write_text(source, encoding="utf-8")
            main = invoke(binaries["main"], "check", directory)
            previous = invoke(binaries["previous"], "check", directory)
            main_run = invoke(binaries["main"], "run", directory) if main[0] == 0 else None
            previous_run = invoke(binaries["previous"], "run", directory) if previous[0] == 0 else None
            check_debug = invoke(binaries["debug"], "check", directory)
            run_debug = invoke(binaries["debug"], "run", directory)
            check_release = invoke(binaries["release"], "check", directory)
            run_release = invoke(binaries["release"], "run", directory)
            current = (check_debug, run_debug, check_release, run_release)
            valid = all(result[1] is not None for result in (main, previous, *current))
            valid &= all(result[1] is not None for result in (main_run, previous_run) if result is not None)
            if not valid:
                category = "invalid_output"
            elif any(result[1]["outcome"]["kind"] == "driver_error" for result in current):
                category = "candidate_internal_error"
            elif [result[1]["outcome"]["kind"] for result in current] != ["checked", "unit", "checked", "unit"]:
                category = "candidate_rejected_or_runtime_error"
            elif any(result[0] != 0 for result in current):
                category = "candidate_exit_error"
            elif any(result[1][field] != [] for result in current for field in ("stdout", "events", "observations", "diagnostics")):
                category = "candidate_oracle_error"
            elif check_debug[2] != check_release[2] or run_debug[2] != run_release[2]:
                category = "mode_divergence"
            elif any(result[0] == 0 and result[2] != check_debug[2] for result in (main, previous)):
                category = "prior_acceptance_changed"
            elif any(result[2] != run_debug[2] for result in (main_run, previous_run) if result is not None):
                category = "prior_execution_changed"
            elif any(result[0] == 1 and diagnostic(result) not in ("NX-E0006/L07", "NX-E0006/L08") for result in (main, previous)):
                category = "unadjudicated_acceptance"
            else:
                category = "adjudicated:" + diagnostic(main) + ":" + diagnostic(previous)
            counts[category] += 1
            if not category.startswith("adjudicated") and len(examples) < 20:
                examples.append({"axes": axes, "source": source, "category": category,
                                 "main": diagnostic(main), "previous": diagnostic(previous),
                                 "debug": diagnostic(check_debug), "release": diagnostic(check_release)})
    return counts, examples


def main() -> int:
    parser = argparse.ArgumentParser()
    for name in ("main", "previous", "debug", "release"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--values", type=int, default=140)
    parser.add_argument("--jobs", type=int, default=24)
    parser.add_argument("--temp", type=Path, default=Path("C:/nexo-work/tmp"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.values < 1 or not 1 <= args.jobs <= 24:
        parser.error("values must be positive and jobs must be within 1..24")
    binaries = {name: getattr(args, name).resolve() for name in ("main", "previous", "debug", "release")}
    if any(not binary.is_file() for binary in binaries.values()):
        parser.error("all binaries must exist")
    if not args.temp.is_dir():
        parser.error("temporary directory must exist")
    corpus_sha = hashlib.sha256()
    chunks = []
    chunk = []
    seen = set()
    for axes in combinations(args.values):
        digest = hashlib.sha256(source_for(axes).encode()).digest()
        if digest in seen:
            raise AssertionError("duplicate source")
        seen.add(digest)
        corpus_sha.update(digest)
        chunk.append(axes)
        if len(chunk) == 200:
            chunks.append(chunk)
            chunk = []
    if chunk:
        chunks.append(chunk)
    counts = Counter()
    examples = []
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = [pool.submit(scan, chunk, binaries, args.temp) for chunk in chunks]
        for index, future in enumerate(as_completed(futures), 1):
            part, failures = future.result()
            counts.update(part)
            examples.extend(failures[: max(0, 100 - len(examples))])
            if index % 10 == 0 or index == len(futures):
                print(f"chunks={index}/{len(futures)} programs={counts.total()} unexpected={sum(v for k,v in counts.items() if not k.startswith('adjudicated'))}", flush=True)
    report = {"programs": counts.total(), "unique": len(seen), "corpus_sha256": corpus_sha.hexdigest(),
              "counts": dict(counts), "examples": examples}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False)[:2500])
    return 0 if not examples else 1


if __name__ == "__main__":
    raise SystemExit(main())
