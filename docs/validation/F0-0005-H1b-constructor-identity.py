#!/usr/bin/env python3
"""Compare F5-H1b with f2d8873 across 20k value and constructor roles."""

from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

PROFILE = "f0-0005-b-v1"


def sources():
    rows = []
    for n in range(10_000):
        rows.append((f"plain-{n}", f"fn Main(){{let n{n}={n % 97};let x{n}:I64=n{n};}}", "identity"))
    for n in range(10_000):
        op = "and" if n % 2 == 0 else "or"
        logical = f"t{n} {op} t{n}"
        pad = f"let pad{n}={n % 31};"
        mode = n % 22
        if mode == 0:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:I64={logical};{pad}}}", "let_value"
        elif mode == 1:
            source, role = f"fn Main(){{let t{n}=true;var x{n}:I64={logical};{pad}}}", "var_value"
        elif mode == 2:
            source, role = f"fn G{n}()->I64{{let t{n}=true;return {logical};}}fn Main(){{{pad}}}", "fn_return"
        elif mode == 3:
            source, role = f"fn Main(){{let t{n}=true;let f{n}=fn [copy t{n}]()->I64{{return {logical};}};{pad}}}", "closure_return"
        elif mode == 4:
            source, role = f"fn Main(){{let t{n}=true;let a{n}=[1];let x{n}=a{n}[{logical}];{pad}}}", "index_read"
        elif mode == 5:
            source, role = f"fn Main(){{let t{n}=true;var a{n}=[1];a{n}[{logical}]=1;{pad}}}", "index_write"
        elif mode == 6:
            source, role = (f"fn Main(){{let t{n}=true;match true{{true=>{{let y{n}:I64={logical};}},false=>{{}}}}{pad}}}", "match_arm_let")
        elif mode == 7:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Array<I64>=[{logical}];{pad}}}", "array_literal"
        elif mode == 8:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Array<I64>=[[{logical}]];{pad}}}", "nested_array"
        elif mode == 9:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Option<Array<I64>>=Some([{logical}]);{pad}}}", "some_array"
        elif mode == 10:
            source, role = f"fn Main(){{let t{n}=true;var x{n}:Array<I64>=[1];x{n}=[{logical}];{pad}}}", "array_assignment"
        elif mode == 11:
            source, role = f"fn G{n}()->Array<I64>{{let t{n}=true;return [{logical}];}}fn Main(){{{pad}}}", "array_fn_return"
        elif mode == 12:
            source, role = f"fn Main(){{let t{n}=true;let f{n}=fn [copy t{n}]()->Array<I64>{{return [{logical}];}};{pad}}}", "array_closure_return"
        elif mode == 13:
            source, role = f"fn G{n}(x:view Array<I64>){{}}fn Main(){{let t{n}=true;G{n}([{logical}]);{pad}}}", "array_argument"
        elif mode == 14:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Array<I64>=if t{n} then{{value:[{logical}];}}else{{value:[1];}};{pad}}}", "if_array_value"
        elif mode == 15:
            source, role = f"fn Main(){{let t{n}=true;match ({logical}){{true=>{{}},false=>{{}}}}{pad}}}", "match_logical_value"
        elif mode == 16:
            source, role = f"fn Main(){{let t{n}=true;match ([[]] and t{n}){{true=>{{}},false=>{{}}}}{pad}}}", "match_constructor_scrutinee"
        elif mode == 17:
            source, role = f"fn Main(){{let t{n}=true;match ([[]] + t{n}){{true=>{{}},false=>{{}}}}{pad}}}", "match_plus_control"
        elif mode == 18:
            source, role = f"fn Main(){{let t{n}=true;match ([[]] < t{n}){{true=>{{}},false=>{{}}}}{pad}}}", "match_less_control"
        elif mode == 19:
            source, role = f"fn Main(){{match (not [[]]){{true=>{{}},false=>{{}}}}{pad}}}", "match_not_control"
        elif mode == 20:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Result<Array<I64>,I64>=Ok([{logical}]);{pad}}}", "ok_array"
        else:
            source, role = f"fn Main(){{let t{n}=true;let x{n}:Result<I64,Array<I64>>=Err([{logical}]);{pad}}}", "err_array"
        rows.append((f"logical-{n}", source, role))
    assert len({source for _, source, _ in rows}) == 20_000
    return rows


def is_expected_transition(output, code, source, role):
    try:
        payload = json.loads(output)
    except json.JSONDecodeError:
        return False
    if payload.get("outcome") != {"kind": "rejected"}:
        return False
    diagnostics = payload.get("diagnostics")
    if not isinstance(diagnostics, list) or len(diagnostics) != 1:
        return False
    diagnostic = diagnostics[0]
    if diagnostic.get("code") != "NX-E0102" or diagnostic.get("subcause") != "type_mismatch":
        return False
    if diagnostic.get("rule") != "NX-E0102/type_mismatch" or diagnostic.get("operation") != "types.check":
        return False
    if diagnostic.get("cause_chain") != [] or diagnostic.get("feature_id") is not None:
        return False
    if diagnostic.get("data") != {"expected_type": "I64", "found_type": "Bool"}:
        return False
    primary = diagnostic.get("primary_span", {})
    start, end = primary.get("start"), primary.get("end")
    if not isinstance(start, int) or not isinstance(end, int) or not any(op in source[start:end] for op in ("and", "or")):
        return False
    found = [item for item in diagnostic.get("related_spans", []) if item.get("role") == "found_type"]
    return len(found) == 1 and found[0].get("span", {}).get("start") == start and found[0].get("span", {}).get("end") == end


def run_one(args):
    base, candidate, name, source, role = args
    with tempfile.TemporaryDirectory(prefix="f5h1b-role-") as directory:
        Path(directory, "case.n").write_text(source, encoding="ascii")
        outputs = {}
        for verb in ("check", "run"):
            outputs[verb] = []
            for label, executable in (("base", base), ("candidate", candidate)):
                result = subprocess.run(
                    [executable, verb, "case.n", "--profile", PROFILE, "--format", "json"],
                    cwd=directory,
                    capture_output=True,
                    text=True,
                    timeout=30,
                )
                outputs[verb].append((label, result.returncode, result.stdout.strip(), result.stderr))
        differences = 0
        for verb, values in outputs.items():
            (_, base_rc, base_out, base_err), (_, new_rc, new_out, new_err) = values
            if (base_rc, base_out, base_err) == (new_rc, new_out, new_err):
                continue
            differences += 1
            try:
                base_payload = json.loads(base_out)
            except json.JSONDecodeError:
                return name, role, False, differences, f"{verb}: base invalid JSON"
            if base_rc != 2 or base_payload.get("outcome") != {"kind": "driver_error", "reason": "internal_error"}:
                return name, role, False, differences, f"{verb}: unexpected base transition ({base_rc}, {base_payload.get('outcome')})"
            if new_rc != 1 or not is_expected_transition(new_out, "NX-E0102", source, role):
                return name, role, False, differences, f"{verb}: candidate did not emit the ADR type mismatch"
        return name, role, True, differences, "ok"


def main():
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--base", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    base, candidate = str(args.base.resolve()), str(args.candidate.resolve())
    cases = sources()
    work = [(base, candidate, name, source, role) for name, source, role in cases]
    failures, role_counts, role_differences = [], {}, {}
    plain_equal = logical_equal = logical_differences = 0
    with ProcessPoolExecutor(max_workers=args.jobs) as pool:
        for name, role, ok, differences, detail in pool.map(run_one, work, chunksize=8):
            role_counts[role] = role_counts.get(role, 0) + 1
            role_differences[role] = role_differences.get(role, 0) + differences
            if not ok:
                failures.append({"name": name, "role": role, "detail": detail})
            if name.startswith("plain-"):
                plain_equal += differences == 0
            else:
                logical_equal += differences == 0
                logical_differences += differences
    summary = {
        "source_count": len(cases),
        "plain_sources": 10_000,
        "plain_exact_identity": plain_equal,
        "logical_sources": 10_000,
        "logical_exact_identity": logical_equal,
        "logical_internal_error_to_adr_transitions_check_run": logical_differences,
        "role_counts": role_counts,
        "role_difference_counts": role_differences,
        "failures": failures,
        "base_sha256": hashlib.sha256(Path(base).read_bytes()).hexdigest(),
        "candidate_sha256": hashlib.sha256(Path(candidate).read_bytes()).hexdigest(),
        "profile": PROFILE,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, ensure_ascii=False), flush=True)
    raise SystemExit(1 if failures or plain_equal != 10_000 else 0)


if __name__ == "__main__":
    main()
