#!/usr/bin/env python3
"""Record equality completion and consumer order with temporary instrumentation."""

import argparse
import hashlib
import json
import os
import subprocess
from pathlib import Path

import candidate_gate as gate


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-exe", type=Path, required=True)
    parser.add_argument("--trace-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    inventory = json.loads(Path(__file__).with_name("r8-directed74.json").read_text(encoding="utf-8"))
    by_id = {row["id"]: row for row in inventory["rows"]}
    report = {
        "schema": "i07c-c3-p3a-trace-probe-v1",
        "scope": "temporary instrumentation on P2a; no solver change or PASS",
        "base_sha256": sha(args.base_exe),
        "trace_sha256": sha(args.trace_exe),
        "runner_sha256": sha(Path(__file__)),
        "rows": [],
    }
    for ident, assignment in (
        ("RC1_read_context_variable", "s=[1];"),
        ("ST1_equivalent", "q=[1];"),
        ("M2_partial_witness_chain", ""),
        ("W1a_without_later_assignment", ""),
    ):
        row = by_id[ident]
        variants = [("original", row["source"])]
        if assignment:
            assert row["source"].count(assignment) == 1
            variants.append(("without_later_assignment", row["source"].replace(assignment, "")))
        for variant, source in variants:
            args.case.write_bytes(source.encode("ascii"))
            env = dict(os.environ, NEXO_C3_TRACE="1")
            process = subprocess.run(
                [str(args.trace_exe), "check", str(args.case), "--profile", row["profile"], "--format", "json"],
                env=env, capture_output=True, text=True, timeout=20, check=False,
            )
            traced = json.loads(process.stdout)
            base = gate.execute(args.base_exe, source, row["profile"], args.case)
            lines = process.stderr.splitlines()
            assert all(line.startswith("C3TRACE ") for line in lines), (ident, variant, lines)
            report["rows"].append({
                "id": ident,
                "variant": variant,
                "profile": row["profile"],
                "source": source,
                "source_sha256": hashlib.sha256(source.encode("ascii")).hexdigest(),
                "exit": process.returncode,
                "outcome": traced["outcome"],
                "output_identical_to_base": gate.canonical(traced) == gate.canonical(base),
                "events": lines,
                "completion_events": sum(line.startswith("C3TRACE completion ") for line in lines),
            })
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    assert all(row["output_identical_to_base"] for row in report["rows"])
    print(f"rows={len(report['rows'])} events={sum(len(row['events']) for row in report['rows'])} "
          f"completions={sum(row['completion_events'] for row in report['rows'])} "
          "output_equal_base=all")


if __name__ == "__main__":
    main()
