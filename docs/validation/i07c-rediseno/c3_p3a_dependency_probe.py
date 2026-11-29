#!/usr/bin/env python3
"""Probe whether C3 if-operand rows depend on later completion."""

import argparse
import hashlib
import json
from pathlib import Path

import candidate_gate as gate


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("main", "p2a", "s4a", "s4b"):
        parser.add_argument(f"--{name}-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    inventory = json.loads(Path(__file__).with_name("r8-directed74.json").read_text(encoding="utf-8"))
    rows = {row["id"]: row for row in inventory["rows"]}
    variants = []
    for name, binding, assignment in (
        ("RC1_read_context_variable", "s", "s=[1];"),
        ("ST1_equivalent", "q", "q=[1];"),
    ):
        row = rows[name]
        source = row["source"]
        assert source.count(assignment) == 1
        variants.extend((
            (name, "original", source),
            (name, "without_later_assignment", source.replace(assignment, "")),
            (name, "assignment_before_read", source.replace(assignment, "").replace(
                f"var {binding}=[];", f"var {binding}=[];{assignment}", 1)),
        ))
    for name in ("M2_partial_witness_chain", "W1a_without_later_assignment"):
        variants.append((name, "original", rows[name]["source"]))

    exes = {name: getattr(args, f"{name}_exe") for name in ("main", "p2a", "s4a", "s4b")}
    report = {
        "schema": "i07c-c3-p3a-dependency-probe-v1",
        "scope": "targeted executable probe; not a complete C3 gate or PASS",
        "exe_sha256": {name: sha(path) for name, path in exes.items()},
        "runner_sha256": sha(Path(__file__)),
        "rows": [],
    }
    for ident, variant, source in variants:
        row = rows[ident]
        derived = gate.oracle.derive(source)
        complete = not any(derived.get(key) for key in ("error", "unmodeled", "no_fijado", "d_optional"))
        result = {
            "id": ident,
            "variant": variant,
            "profile": row["profile"],
            "source": source,
            "source_sha256": hashlib.sha256(source.encode("ascii")).hexdigest(),
            "oracle_complete": complete,
            "oracle": gate.oracle_signature(derived) if complete else None,
            "observed": {},
        }
        for name, exe in exes.items():
            output = gate.execute(exe, source, row["profile"], args.case)
            result["observed"][name] = gate.compact_match(output)
        report["rows"].append(result)
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"rows={len(report['rows'])} executables={len(exes)}")


if __name__ == "__main__":
    main()
