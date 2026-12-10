#!/usr/bin/env python3
"""Compare main and F5-H1b outputs on a deterministic, hand-built 20k source set."""

import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


PROFILE = "f0-0005-b-v1"


def sources():
    generated = []
    for number in range(10_000):
        generated.append((f"plain-{number}", f"fn Main(){{let n{number}={number % 17};let x{number}:I64=n{number};}}", None, None))
    for number in range(10_000):
        op = "and" if number % 2 == 0 else "or"
        logical = f"t{number} {op} t{number}"
        pad = f"let pad{number}={number % 13};"
        mode = number % 7
        if mode == 0:
            source = f"fn Main(){{let t{number}=true;let x{number}:I64={logical};{pad}}}"
            primary, expected = logical, "I64"
        elif mode == 1:
            source = f"fn Main(){{let t{number}=true;var x{number}:I64={logical};{pad}}}"
            primary, expected = logical, "I64"
        elif mode == 2:
            source = f"fn G{number}()->I64{{let t{number}=true;return {logical};}}fn Main(){{{pad}}}"
            primary, expected = logical, "I64"
        elif mode == 3:
            source = f"fn Main(){{let t{number}=true;let f{number}=fn [copy t{number}]()->I64{{return {logical};}};{pad}}}"
            primary, expected = logical, "I64"
        elif mode == 4:
            source = f"fn Main(){{let t{number}=true;let a{number}=[1];let x{number}=a{number}[{logical}];{pad}}}"
            primary, expected = logical, None
        elif mode == 5:
            source = f"fn Main(){{let t{number}=true;var a{number}=[1];a{number}[{logical}]=1;{pad}}}"
            primary, expected = logical, None
        else:
            source = (
                f"fn Main(){{let t{number}=true;match true{{true=>{{let y{number}:I64={logical};}},"
                f"false=>{{}}}}{pad}}}"
            )
            primary, expected = logical, "I64"
        generated.append((f"logical-{number}", source, primary, expected))
    assert len({source for _, source, _, _ in generated}) == 20_000
    return generated


def classify_diagnostic(output, source, primary, expected_type):
    try:
        payload = json.loads(output)
    except json.JSONDecodeError:
        return False, "invalid-json"
    if payload.get("outcome") != {"kind": "rejected"}:
        return False, f"outcome={payload.get('outcome')}"
    diagnostics = payload.get("diagnostics")
    if not isinstance(diagnostics, list) or len(diagnostics) != 1:
        return False, f"diagnostic-count={len(diagnostics) if isinstance(diagnostics, list) else 'invalid'}"
    diagnostic = diagnostics[0]
    start = source.find(primary)
    if start < 0:
        return False, "primary-source-not-found"
    expected_span = None if expected_type is None else source.find(expected_type)
    related = diagnostic.get("related_spans", [])
    roles = [item.get("role") for item in related]
    expected_roles = ["found_type"] if expected_span is None else ["expected_type", "found_type"]
    expected_related = [
        {"role": "found_type", "span": {"file": "case.n", "start": start, "end": start + len(primary)}}
    ]
    if expected_span is not None:
        expected_related.insert(
            0,
            {"role": "expected_type", "span": {"file": "case.n", "start": expected_span, "end": expected_span + len(expected_type)}},
        )
    checks = {
        "profile_id": PROFILE,
        "code": "NX-E0102",
        "subcause": "type_mismatch",
        "rule": "NX-E0102/type_mismatch",
        "explanation_id": "NX-E0102/type_mismatch",
        "stage": "types",
        "operation": "types.check",
        "primary_span": {"file": "case.n", "start": start, "end": start + len(primary)},
        "related_spans": expected_related,
        "data": {"expected_type": "I64", "found_type": "Bool"},
    }
    for key, value in checks.items():
        if diagnostic.get(key) != value:
            return False, f"{key}={diagnostic.get(key)!r}, expected {value!r}"
    if roles != expected_roles:
        return False, f"related_roles={roles!r}"
    return True, "NX-E0102"


def run_one(args):
    base, candidate, name, source, primary, expected_type = args
    with tempfile.TemporaryDirectory(prefix="f5h1b-") as directory:
        path = Path(directory) / "case.n"
        path.write_text(source, encoding="ascii")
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
        for verb, rows in outputs.items():
            (base_label, base_rc, base_out, base_err), (new_label, new_rc, new_out, new_err) = rows
            if (base_rc, base_out, base_err) == (new_rc, new_out, new_err):
                continue
            differences += 1
            if primary is None:
                return name, False, differences, "unexpected change outside logical context"
            try:
                base_payload = json.loads(base_out)
            except json.JSONDecodeError:
                return name, False, differences, f"{verb}: base output invalid JSON"
            if (
                base_rc != 2
                or base_payload.get("outcome") != {"kind": "driver_error", "reason": "internal_error"}
                or base_payload.get("diagnostics") != []
                or new_rc != 1
            ):
                return name, False, differences, f"{verb}: transition is not internal_error to rejection"
            ok, detail = classify_diagnostic(new_out, source, primary, expected_type)
            if not ok:
                return name, False, differences, f"{verb}: {detail}"
        return name, True, differences, "ok"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    base = str(args.base.resolve())
    candidate = str(args.candidate.resolve())
    cases = sources()
    work = [(base, candidate, name, source, primary, expected) for name, source, primary, expected in cases]
    failures = []
    equal_plain = 0
    changed_logical = 0
    with ProcessPoolExecutor(max_workers=args.jobs) as pool:
        for name, ok, differences, detail in pool.map(run_one, work, chunksize=16):
            if not ok:
                failures.append({"name": name, "detail": detail})
            if name.startswith("plain-"):
                equal_plain += 1 if differences == 0 else 0
            else:
                changed_logical += differences
    summary = {
        "sources": len(cases),
        "plain_sources": 10_000,
        "plain_exact_identity": equal_plain,
        "logical_sources": 10_000,
        "logical_expected_transitions_check_run": changed_logical,
        "failures": failures,
        "base_sha256": hashlib.sha256(Path(base).read_bytes()).hexdigest(),
        "candidate_sha256": hashlib.sha256(Path(candidate).read_bytes()).hexdigest(),
        "profile": PROFILE,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, ensure_ascii=False))
    raise SystemExit(1 if failures or equal_plain != 10_000 else 0)


if __name__ == "__main__":
    main()
