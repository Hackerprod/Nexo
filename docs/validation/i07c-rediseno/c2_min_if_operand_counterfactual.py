#!/usr/bin/env python3
"""Execute D13's literal-operand controls after removing the operand `if`."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

import candidate_gate as gate

HERE = Path(__file__).resolve().parent
SUBSTITUTIONS = {
    "RC1_read_context_variable": ("(if true then 1 else true)", "1"),
    "ST1_equivalent": ("(if true then [q] else (if true then [1] else q))", "[q]"),
    "deferred_operand_origin_before_assignment": ("(if true then s else s)", "s"),
    "failed_nested_if_no_retroactive_index": (
        "(if true then q[x][0] else (if r then [1] else q))", "q[x][0]"),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def execute(binary, verb, program, profile, case):
    case.write_bytes(program.encode("ascii"))
    result = subprocess.run(
        [str(binary), verb, str(case), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=20, check=False,
    )
    if result.returncode not in (0, 1, 2):
        raise RuntimeError(f"{verb}: exit {result.returncode}: {result.stderr[:200]!r}")
    return {"exit": result.returncode, "json": gate.canonical(json.loads(result.stdout))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    scope = json.loads((HERE / "c2-min-scope-v15f.json").read_text(encoding="utf-8"))
    rows = {}
    failures = []
    for section in ("owned", "discriminators"):
        for ident, original in scope[section].items():
            rule = ident.split(":")[-1] if section == "discriminators" else ident.split(":")[0]
            old, new = SUBSTITUTIONS[rule]
            src = original["source"]
            assert src.count(old) == 1, ident
            control = src.replace(old, new)
            assert "if " not in control, ident
            observed = {}
            for verb in ("check", "run"):
                baseline = execute(args.main_exe, verb, control, original["profile"], args.case)
                candidate = execute(args.candidate_exe, verb, control, original["profile"], args.case)
                equal = baseline == candidate
                observed[verb] = {"main": baseline, "candidate": candidate,
                                  "same_as_main": equal}
                if not equal:
                    failures.append(f"{section}:{ident}:{verb}: control differs from main")
            rows[f"{section}:{ident}"] = {
                "source_sha256": sha(src.encode("ascii")),
                "control": control,
                "control_sha256": sha(control.encode("ascii")),
                "profile": original["profile"],
                "replaced_operand_if": old,
                "replacement_then_branch": new,
                "observed": observed,
            }
    report = {"schema": "i07c-c2-min-if-operand-counterfactual-v1",
              "complete": True, "scope_sha256": sha((HERE / "c2-min-scope-v15f.json").read_bytes().replace(b"\r\n", b"\n")),
              "main_sha256": sha(args.main_exe.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "runner_sha256": sha(Path(__file__).read_bytes()),
              "rows": rows, "failures": failures}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n",
                           encoding="utf-8")
    print("operand-if counterfactuals", len(rows), "source/profile rows; failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
