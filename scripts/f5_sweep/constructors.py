"""Exhaustive constructor-context and Array API differential for B4/L08.

The Cartesian product is fixed and deterministic. Every generated source is
checked against main, the r1 candidate, and the current candidate; accepted
sources also run in debug and release with a source-derived result oracle.
The supplementary mode makes repeated source strings distinct with an
independent typed marker, without changing the exercised constructor or API.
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
    ("some", "{binding} s=Some({value});", True),
    ("some_typed", "{binding} s:Option<I64>=Some({value});", True),
    ("none_typed", "{binding} s:Option<I64>=None;", True),
    ("some_none_typed", "{binding} s:Option<Option<I64>>=Some(None);", True),
    ("ok_typed", "{binding} r:Result<I64,I64>=Ok({value});", True),
    ("err_typed", "{binding} r:Result<I64,I64>=Err({value});", True),
    ("some_empty_typed", "{binding} s:Option<Array<I64>>=Some([]);", True),
    ("array_none_typed", "{binding} s:Array<Option<I64>>=[None];", True),
    ("none_open", "{binding} s=None;", False),
    ("ok_open", "{binding} r=Ok({value});", False),
    ("err_open", "{binding} r=Err({value});", False),
    ("array_open", "{binding} s=[];", False),
    ("some_none_open", "{binding} s=Some(None);", False),
)
WRAPPERS = ("plain", "if", "while", "match", "for", "closure")
OPS = ("push", "pop", "join", "len", "option")


def source_for(kind: int, op: int, wrapper: int, order: int, binding: int,
               array_init: int, value: int, case_id: int = 0) -> str:
    statement = KINDS[kind][1].format(binding=("let", "var")[binding], value=value)
    wrapped = (
        statement,
        "if true{" + statement + "}",
        "while false{" + statement + "}",
        "match true{true=>{" + statement + "},false=>{}}",
        "for i in 0..<1{" + statement + "}",
        "var f=fn [](){" + statement + "};edit f();",
    )[wrapper]
    initial = (f"var a:Array<I64>=[{value}];", "var a:Array<I64>=[];")[array_init]
    action = (
        f"Push(edit a,{value});AssertEq(a,{('[%d,%d]' % (value, value), '[%d]' % value)[array_init]});",
        (f"let p=Pop(edit a);AssertEq(p,Some({value}));", "let p=Pop(edit a);AssertEq(p,None);")[array_init],
        f"let b=JoinArrays(a,[{value}]);AssertEq(b,{('[%d,%d]' % (value, value), '[%d]' % value)[array_init]});",
        ("AssertEq(Len(a),1);", "AssertEq(Len(a),0);")[array_init],
        (f"AssertEq(Pop(edit a),Some({value}));", "AssertEq(Pop(edit a),None);")[array_init],
    )[op]
    body = (wrapped + action, action + wrapped)[order]
    marker = f"let sweep_case:I64={case_id};" if case_id else ""
    return "fn Main(){" + initial + marker + body + "}"


def combinations(values: int):
    for kind in range(len(KINDS)):
        for op in range(len(OPS)):
            for wrapper in range(len(WRAPPERS)):
                for order in range(2):
                    for binding in range(2):
                        for array_init in range(2):
                            for value in range(1, values + 1):
                                yield (kind, op, wrapper, order, binding, array_init, value)


def invoke(binary: Path, verb: str, directory: Path) -> tuple[int, dict | None, bytes, bytes]:
    try:
        process = subprocess.run(
            [str(binary), verb, "case.n", "--profile", "f0-0005-b-v1", "--format", "json"],
            cwd=directory, capture_output=True, timeout=10,
        )
    except subprocess.TimeoutExpired:
        return (-999, None, b"", b"timeout")
    try:
        document = json.loads(process.stdout)
    except (ValueError, UnicodeDecodeError):
        document = None
    return (process.returncode, document, process.stdout, process.stderr)


def first(document: dict | None) -> tuple[str | None, str | None]:
    if document is None or not document.get("diagnostics"):
        return (None, None)
    diagnostic = document["diagnostics"][0]
    return (diagnostic.get("code"), diagnostic.get("data", {}).get("pending_scope"))


def scan_chunk(chunk: list[tuple[int, ...]], binaries: dict[str, Path]) -> dict:
    counts: Counter[str] = Counter()
    differences: Counter[str] = Counter()
    examples = []
    with tempfile.TemporaryDirectory(prefix="f5-constructors-", dir="D:/nexo-work/tmp") as temp:
        directory = Path(temp)
        path = directory / "case.n"
        for axes in chunk:
            source = source_for(*axes)
            path.write_text(source, encoding="utf-8")
            main = invoke(binaries["main"], "check", directory)
            previous = invoke(binaries["previous"], "check", directory)
            check = invoke(binaries["debug"], "check", directory)
            run_debug = invoke(binaries["debug"], "run", directory)
            run_release = invoke(binaries["release"], "run", directory)
            accepted = KINDS[axes[0]][2]
            documents = (main[1], previous[1], check[1], run_debug[1], run_release[1])
            if any(document is None for document in documents):
                category = "invalid_json_or_timeout"
            elif any(d.get("code") == "internal_error" for doc in documents[2:]
                     for d in doc["diagnostics"]):
                inherited = all(any(d.get("code") == "internal_error" for d in doc["diagnostics"])
                                for doc in documents[:2])
                category = "preexisting_internal_error" if inherited else "candidate_internal_error"
            elif accepted and (check[1]["outcome"]["kind"] != "checked"
                               or run_debug[1]["outcome"]["kind"] != "unit"
                               or run_release[1]["outcome"]["kind"] != "unit"
                               or any(result[0] != 0 for result in (check, run_debug, run_release))):
                category = "positive_not_accepted"
            elif not accepted and (any(result[1]["outcome"]["kind"] != "rejected"
                                       for result in (check, run_debug, run_release))
                                   or any(result[0] != 1 for result in (check, run_debug, run_release))):
                category = "negative_accepted"
            elif accepted and any(
                run[1][field] != [] for run in (run_debug, run_release)
                for field in ("stdout", "events", "observations", "diagnostics")
            ):
                category = "run_oracle_mismatch"
            elif run_debug[2] != run_release[2]:
                category = "debug_release_divergence"
            elif not accepted and (check[1]["diagnostics"] != run_debug[1]["diagnostics"]
                                   or check[2] != previous[2]):
                category = "negative_diagnostic_changed"
            elif main[1]["outcome"]["kind"] == "checked" and main[2] != check[2]:
                category = "main_acceptance_changed"
            elif previous[1]["outcome"]["kind"] == "checked" and previous[2] != check[2]:
                category = "previous_acceptance_changed"
            elif accepted and first(main[1])[1] not in ("L07", "L08") and main[2] != check[2]:
                category = "unadjudicated_main_transition"
            elif accepted and first(previous[1])[1] not in ("L07", "L08") and previous[2] != check[2]:
                category = "unadjudicated_previous_transition"
            else:
                category = "adjudicated"
            counts[category] += 1
            if category == "adjudicated":
                for baseline_name, baseline in (("main", main), ("previous", previous)):
                    if baseline[2] == check[2]:
                        differences[baseline_name + "_identical"] += 1
                    else:
                        differences[baseline_name + "_" + str(first(baseline[1])[1]) + "_transition"] += 1
            if category != "adjudicated" and len(examples) < 30:
                examples.append({
                    "axes": axes, "source": source, "category": category,
                    "main": first(main[1]), "previous": first(previous[1]),
                    "candidate": first(check[1]),
                    "run_debug": first(run_debug[1]), "run_release": first(run_release[1]),
                })
    return {"counts": counts, "differences": differences, "examples": examples}


def main() -> int:
    parser = argparse.ArgumentParser()
    for name in ("main", "previous", "debug", "release"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--values", type=int, default=97)
    parser.add_argument("--jobs", type=int, default=24)
    parser.add_argument("--only-duplicates", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.values < 1 or not 1 <= args.jobs <= 24:
        parser.error("values must be positive and jobs must be in 1..24")
    binaries = {name: getattr(args, name) for name in ("main", "previous", "debug", "release")}
    if any(not binary.is_file() for binary in binaries.values()):
        parser.error("all four binaries must exist")
    corpus_sha = hashlib.sha256()
    unique: set[bytes] = set()
    seen_original: set[bytes] = set()
    chunks = []
    chunk = []
    for axes in combinations(args.values):
        original = source_for(*axes)
        original_digest = hashlib.sha256(original.encode()).digest()
        repeated = original_digest in seen_original
        seen_original.add(original_digest)
        if args.only_duplicates and not repeated:
            continue
        if args.only_duplicates:
            axes = (*axes, len(chunks) * 500 + len(chunk) + 1)
        source = source_for(*axes)
        digest = hashlib.sha256(source.encode()).digest()
        unique.add(digest)
        corpus_sha.update(digest)
        chunk.append(axes)
        if len(chunk) == 500:
            chunks.append(chunk)
            chunk = []
    if chunk:
        chunks.append(chunk)
    counts: Counter[str] = Counter()
    differences: Counter[str] = Counter()
    examples = []
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = [pool.submit(scan_chunk, chunk, binaries) for chunk in chunks]
        for index, future in enumerate(as_completed(futures), 1):
            result = future.result()
            counts.update(result["counts"])
            differences.update(result["differences"])
            examples.extend(result["examples"][: max(0, 100 - len(examples))])
            if index % 5 == 0 or index == len(futures):
                print(f"chunks={index}/{len(futures)} rows={counts.total()} errors={counts.total() - counts['adjudicated']}", flush=True)
    report = {
        "program_count": counts.total(), "unique_count": len(unique),
        "only_duplicates": args.only_duplicates,
        "corpus_sha256": corpus_sha.hexdigest(), "axes": {
            "constructors": len(KINDS), "intrinsics": len(OPS), "wrappers": len(WRAPPERS),
            "order": 2, "bindings": 2, "array_initializers": 2, "values": args.values,
        }, "counts": dict(sorted(counts.items())),
        "differences": dict(sorted(differences.items())), "examples": examples,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("program_count", "unique_count", "counts")}), flush=True)
    return int(any(key not in ("adjudicated", "preexisting_internal_error") for key in counts))


if __name__ == "__main__":
    raise SystemExit(main())
