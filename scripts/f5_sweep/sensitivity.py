"""Exercise L08 accounting mutations in an isolated HEAD archive.

A failed directed regression kills a variant. Only variants surviving that
filter run the full default suite in both debug and release modes.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile


MUTATIONS = (
    ("slot_size_halved", "let bytes = capacity.saturating_mul(32);",
     "let bytes = capacity.saturating_mul(16);", "f5_q01_literal_and_growth_frontiers_are_independent"),
    ("storage_equal_fails", "let failed = if new_live > self.limits.array_storage {",
     "let failed = if new_live >= self.limits.array_storage {", "f5_q01_literal_and_growth_frontiers_are_independent"),
    ("storage_priority_reversed", "let failed = if new_live > self.limits.array_storage {",
     "let failed = if new_live > self.limits.array_storage && new_allocated <= self.limits.array_allocation {",
     "f5_array_buffer_reservations_keep_live_peak_and_cumulative_total"),
    ("allocation_equal_fails", "} else if new_allocated > self.limits.array_allocation {",
     "} else if new_allocated >= self.limits.array_allocation {", "f5_q01_literal_and_growth_frontiers_are_independent"),
    ("allocation_forgets_history", "budget.allocated = new_allocated;",
     "budget.allocated = new_live;", "f5_q03_allocation_normal_limit_counts_all_completed_loops"),
    ("work_equal_fails", "if proposed > self.limits.work {",
     "if proposed >= self.limits.work {", "f5_work_boundaries_keep_first_denied_tick_and_full_candidate"),
)


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tree", type=Path, required=True)
    parser.add_argument("--target", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    args.tree = args.tree.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    args.tree.mkdir(parents=True, exist_ok=True)
    archive = args.out / "head.tar"
    subprocess.run(["git", "archive", "HEAD", "-o", str(archive)], cwd=root, check=True)
    with tarfile.open(archive) as tar:
        tar.extractall(args.tree, filter="data")
    archive.unlink()
    machine = args.tree / "src/interp/machine.rs"
    original = machine.read_bytes()
    original_sha = sha(original)
    env = os.environ.copy()
    env.update({"CARGO_TARGET_DIR": str(args.target), "CARGO_BUILD_JOBS": "24",
                "NEXTEST_TEST_THREADS": "24", "TEMP": "D:/nexo-work",
                "TMP": "D:/nexo-work", "TMPDIR": "D:/nexo-work"})
    rows = []
    for name, old, new, test in MUTATIONS:
        source = original.decode("utf-8")
        if source.count(old) != 1:
            raise RuntimeError(f"{name}: mutation anchor count {source.count(old)}")
        machine.write_text(source.replace(old, new), encoding="utf-8", newline="\n")
        mutant_sha = sha(machine.read_bytes())
        log = args.out / f"{name}-directed.log"
        command = ["cargo", "nextest", "run", "--locked", "--offline", "--profile", "default",
                   "--retries", "0"]
        if name != "storage_priority_reversed":
            command += ["--test", "suite"]
        command += ["-E", f"test({test})"]
        with log.open("wb") as stream:
            directed = subprocess.run(command, cwd=args.tree, env=env,
                                      stdout=stream, stderr=subprocess.STDOUT)
        directed_output = log.read_bytes()
        if b"0 tests run" in directed_output or b"no tests to run" in directed_output:
            raise RuntimeError(f"{name}: directed selector ran no tests")
        if directed.returncode == 0 and b"1 test run: 1 passed" not in directed_output:
            raise RuntimeError(f"{name}: directed run did not confirm one passing test")
        if directed.returncode != 0 and b"1 test run: 0 passed, 1 failed" not in directed_output:
            raise RuntimeError(f"{name}: directed failure was not a failed test")
        full = {}
        if directed.returncode == 0:
            for mode in ("debug", "release"):
                log = args.out / f"{name}-{mode}-full.log"
                command = ["cargo", "nextest", "run", "--locked", "--offline", "--profile", "default",
                           "--retries", "0"]
                if mode == "release":
                    command.append("--release")
                with log.open("wb") as stream:
                    result = subprocess.run(command, cwd=args.tree, env=env,
                                            stdout=stream, stderr=subprocess.STDOUT)
                full[mode] = {"exit": result.returncode, "log_sha256": sha(log.read_bytes())}
        machine.write_bytes(original)
        restored_sha = sha(machine.read_bytes())
        if restored_sha != original_sha:
            raise RuntimeError(f"{name}: restoration SHA mismatch")
        rows.append({"id": name, "initial_sha256": original_sha, "mutant_sha256": mutant_sha,
                     "restored_sha256": restored_sha, "directed_exit": directed.returncode,
                     "directed_log_sha256": sha(directed_output),
                     "full": full, "verdict": "dead" if directed.returncode != 0 or
                     any(item["exit"] != 0 for item in full.values()) else "survived"})
    report = {"base_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root).decode().strip(),
              "variants": rows}
    (args.out / "sensitivity.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps({"variants": len(rows), "dead": sum(x["verdict"] == "dead" for x in rows),
                      "survived": sum(x["verdict"] == "survived" for x in rows)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
