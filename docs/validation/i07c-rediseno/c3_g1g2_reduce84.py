#!/usr/bin/env python3
"""Greedy source reducer preserving both hard loss and false addition."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "scripts"))
from check_g1g2_reference import run, site_counter  # noqa: E402
from i07c_rd_oracle import derive  # noqa: E402


def candidates(source):
    removals = (
        "let aar=[[1]];", "var r=[];", "q=ar;",
        "(if p then (if p then 1 else s) else (if p then ar else s[0]));",
        "let a1=", "let p=true;", "let ar=[1];",
    )
    for part in removals:
        if part in source:
            if part == "let p=true;":
                yield source.replace(part, "").replace("if p", "if true"), part
            elif part == "let ar=[1];":
                yield source.replace(part, "").replace("ar", "[1]"), part
            else:
                yield source.replace(part, "", 1), part
    substitutions = (
        ("(if p then 1 else s)", "s"),
        ("(if p then ar else s[0])", "s[0]"),
        ("(if p then s else [q])", "[q]"),
        ("(if p then s else [q])", "s"),
        ("(if p then q[0] else (if p then s else [q]))",
         "(if p then q[0] else [q])"),
    )
    for old, new in substitutions:
        if old in source:
            yield source.replace(old, new, 1), old


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    original = json.loads((HERE / "c3-g1g2-c84-first-failure.json").read_text(
        encoding="utf-8"))["source"]
    cache = {}

    def evaluate(source):
        if source in cache:
            return cache[source]
        oracle = derive(source)
        if oracle.get("unmodeled") or oracle.get("error"):
            cache[source] = None
            return None
        expected = Counter((item["code"], tuple(item["primary"]))
                           for item in oracle["diagnostics"])
        baseline = site_counter(run(args.baseline, source, "f0-0002-b-v2", args.case_dir))
        actual = site_counter(run(args.candidate, source, "f0-0002-b-v2", args.case_dir))
        loss = list(((expected & baseline) - actual).elements())
        false_add = list(((actual - baseline) - expected).elements())
        cache[source] = {"loss": loss, "false_add": false_add,
                         "oracle_sites": list(expected.elements()),
                         "baseline_sites": list(baseline.elements()),
                         "candidate_sites": list(actual.elements())}
        return cache[source]

    current = original
    steps = []
    assert (initial := evaluate(current)) and initial["loss"] and initial["false_add"]
    while True:
        options = sorted(candidates(current), key=lambda pair: len(pair[0].encode("utf-8")))
        accepted = next(((source, label) for source, label in options
                         if len(source) < len(current)
                         and (result := evaluate(source))
                         and result["loss"] and result["false_add"]), None)
        if accepted is None:
            break
        current, label = accepted
        steps.append(label)
    result = {"schema": "i07c-g1g2-c84-reduction-v1",
              "baseline_binary_sha256": hashlib.sha256(args.baseline.read_bytes()).hexdigest(),
              "candidate_binary_sha256": hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
              "original_source_sha256": hashlib.sha256(original.encode()).hexdigest(),
              "source": current, "source_sha256": hashlib.sha256(current.encode()).hexdigest(),
              "bytes": len(current.encode()), "steps": steps, "hard": evaluate(current),
              "trials": len(cache)}
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n",
                           encoding="utf-8")
    print(json.dumps({"bytes": result["bytes"], "steps": steps,
                      "hard": result["hard"], "trials": len(cache)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
