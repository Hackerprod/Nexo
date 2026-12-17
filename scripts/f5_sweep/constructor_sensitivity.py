"""Directed B4 constructor variants in a restored SHA-checked clean clone.

A directed test failure is enough to mark a variant dead. A survivor runs the
complete default debug and release suites, with no selector or retry.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


VARIANTS = (
    ("push_element_witness_disabled", "src/check/types.rs",
     'if let Type::Deferred(child) = first_element {',
     'if false && let Type::Deferred(child) = first_element {',
     "push_value_fixes_open_array_element_and_reports_later_conflict"),
    ("push_element_origin_replaced", "src/check/types.rs",
     'child,\n                            value_type.clone(),\n                            witness.clone(),',
     'child,\n                            value_type.clone(),\n                            expected_origin.clone(),',
     "push_value_fixes_open_array_element_and_reports_later_conflict"),
    ("partial_result_retention_disabled", "src/check/types.rs",
     'if internal_state(result).is_none() {',
     'if true || internal_state(result).is_none() {',
     "push_witness_flows_through_control_and_array_consumers"),
    ("projected_array_element_fallback_disabled", "src/check/types.rs",
     'if self.expression_variable(value).is_none()\n            && let Some((_, indexes))',
     'if false && self.expression_variable(value).is_none()\n            && let Some((_, indexes))',
     "push_witness_flows_through_control_and_array_consumers"),
    ("partial_push_equality_disabled", "src/check/types.rs",
     '} else {\n                        // A partially known value is still an equality:',
     '} else if false {\n                        // A partially known value is still an equality:',
     "push_witness_flows_through_control_and_array_consumers"),
    ("resolved_constructor_diverts_intrinsic", "src/check/types.rs",
     'for (child, _, _) in self.pending_constructors() {\n            if self.concrete(child).is_none() {',
     'for (child, _, _) in self.pending_constructors() {\n            if self.concrete(child).is_some() {',
     "determined_constructors_do_not_contaminate_array_intrinsics"),
    ("unresolved_array_not_counted", "src/check/types.rs",
     'for (child, _, _) in self.pending_constructors() {\n            if self.concrete(child).is_none() {',
     'for (child, _, _) in self.pending_constructors() {\n            if false && self.concrete(child).is_none() {',
     "untyped_constructors_keep_their_inference_errors"),
    ("unresolved_variant_not_counted", "src/check/types.rs",
     'for (union, _) in self.pending_variant_constructors() {\n            if self.concrete(union).is_none() {',
     'for (union, _) in self.pending_variant_constructors() {\n            if false && self.concrete(union).is_none() {',
     "untyped_constructors_keep_their_inference_errors"),
    ("typed_array_intrinsic_disabled", "src/check/types.rs",
     'if !checker.f5 || checker.unresolved_constructor {',
     'if true || !checker.f5 || checker.unresolved_constructor {',
     "determined_constructors_do_not_contaminate_array_intrinsics"),
    ("array_element_comparison_binds", "src/check/types.rs",
     'nonbinding: true,', 'nonbinding: false,',
     "untyped_constructors_keep_their_inference_errors"),
    ("open_array_selector_taint_ignored", "src/check/types.rs",
     'if internal_state(&selector).is_none() && selector != Type::I64 {',
     'if false && internal_state(&selector).is_none() && selector != Type::I64 {',
     "untyped_constructors_keep_their_inference_errors"),
    ("early_ir_verification_omitted", "src/ir/lower.rs",
     'super::verify::verify_function(&function).map_err(CompileError::InvalidIr)?;',
     'let _ = &function;',
     "normative_array_api_and_sort_program_execute"),
)


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def run(command: list[str], tree: Path, env: dict[str, str], log: Path) -> tuple[int, bytes]:
    with log.open("wb") as stream:
        result = subprocess.run(command, cwd=tree, env=env,
                                stdout=stream, stderr=subprocess.STDOUT)
    return result.returncode, log.read_bytes()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tree", type=Path, required=True)
    parser.add_argument("--target", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    tree = args.tree.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    if tree.exists():
        parser.error(f"isolated tree must be new: {tree}")
    subprocess.run(["git", "clone", "--no-hardlinks", "--local", "--quiet",
                    str(root), str(tree)], check=True, capture_output=True)
    if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=tree) != subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root
    ):
        raise RuntimeError("isolated clone does not match HEAD")
    clone_commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=tree).decode().strip()
    env = os.environ.copy()
    env.update({"CARGO_TARGET_DIR": str(args.target), "CARGO_BUILD_JOBS": "24",
                "NEXTEST_TEST_THREADS": "24", "TEMP": "D:/nexo-work/tmp",
                "TMP": "D:/nexo-work/tmp", "TMPDIR": "D:/nexo-work/tmp"})
    rows = []
    for name, relative, old, new, test in VARIANTS:
        path = tree / relative
        original = path.read_bytes()
        initial = sha(original)
        source = original.decode("utf-8")
        if source.count(old) != 1:
            raise RuntimeError(f"{name}: anchor count {source.count(old)}")
        path.write_text(source.replace(old, new), encoding="utf-8", newline="\n")
        changed = sha(path.read_bytes())
        directed_log = args.out / f"{name}-directed.log"
        directed_command = ["cargo", "nextest", "run", "--locked", "--offline",
                            "--profile", "default", "--retries", "0", "-E", f"test({test})"]
        directed_exit, directed_output = run(directed_command, tree, env, directed_log)
        if b"0 tests run" in directed_output or b"no tests to run" in directed_output:
            raise RuntimeError(f"{name}: no directed test executed")
        if directed_exit != 0 and b"failed" not in directed_output:
            raise RuntimeError(f"{name}: non-test failure in directed filter")
        full = {}
        if directed_exit == 0:
            for mode in ("debug", "release"):
                command = ["cargo", "nextest", "run", "--locked", "--offline",
                           "--profile", "default", "--retries", "0"]
                if mode == "release":
                    command.append("--release")
                exit_code, output = run(command, tree, env, args.out / f"{name}-{mode}-full.log")
                full[mode] = {"exit": exit_code, "log_sha256": sha(output)}
        path.write_bytes(original)
        restored = sha(path.read_bytes())
        if restored != initial:
            raise RuntimeError(f"{name}: restoration SHA mismatch")
        verdict = "dead" if directed_exit != 0 or any(x["exit"] != 0 for x in full.values()) else "survived"
        rows.append({"name": name, "file": relative, "initial_sha256": initial,
                     "mutant_sha256": changed, "restored_sha256": restored,
                     "directed_exit": directed_exit, "directed_log_sha256": sha(directed_output),
                     "full": full, "verdict": verdict})
        print(f"{name}: {verdict}", flush=True)
    report = {"commit": clone_commit, "variants": rows}
    (args.out / "constructor_sensitivity.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
