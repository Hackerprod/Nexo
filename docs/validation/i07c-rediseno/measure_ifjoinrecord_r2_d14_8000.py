#!/usr/bin/env python3
"""Interleave main, C2, R1 and R2 at D14's N=8000 boundary."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics

from c2_perf_probe import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("main", "c2", "r1", "r2"):
        parser.add_argument(f"--{label}-exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source", type=Path, required=True,
                        help="Versioned D14 reads8000.n source")
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    labels = ("main", "c2", "r1", "r2")
    exes = {label: getattr(args, f"{label}_exe") for label in labels}
    report = {"schema": "i07c-c3-r2-d14-8000-v1", "rounds": 3,
              "round_orders": [list(labels[index:] + labels[:index]) for index in range(3)],
              "binary_sha256": {label: hashlib.sha256(exe.read_bytes()).hexdigest()
                                for label, exe in exes.items()}, "cases": {}}
    selected = {"reads_8000": args.source.read_bytes()}
    assert hashlib.sha256(selected["reads_8000"]).hexdigest() == (
        "aea15a19ba2dac6b2bccf1892a741285ea07b377d68d23bf8e2bc037d6c64870"
    ), "D14 source differs from R1's frozen N=8000 reads case"
    for name, source in selected.items():
        case = args.case_dir / f"{name}.n"
        case.write_bytes(source)
        observations = {label: [] for label in labels}
        report["cases"][name] = {"source_bytes": len(source),
                                 "source_sha256": hashlib.sha256(source).hexdigest(),
                                 "observations": observations, "complete": False}
        for round_index in range(3):
            order = labels[round_index:] + labels[:round_index]
            for label in order:
                observations[label].append(run(exes[label], case, 600))
                args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
                print(name, "round", round_index + 1, label,
                      observations[label][-1]["seconds"], flush=True)
        signatures = {
            label: {(entry.get("exit"), entry.get("stdout_sha256"), entry.get("stderr_sha256"))
                    for entry in entries}
            for label, entries in observations.items()
        }
        assert all(len(values) == 1 and next(iter(values))[0] is not None
                   for values in signatures.values()), (name, signatures)
        assert len({next(iter(values)) for values in signatures.values()}) == 1, name
        medians = {label: statistics.median(entry["seconds"] for entry in entries)
                   for label, entries in observations.items()}
        raw_ratios = {label: medians["r2"] / medians[label]
                      for label in ("main", "c2", "r1")}
        ratios = {label: round(value, 4) for label, value in raw_ratios.items()}
        report["cases"][name] = {
            "source_bytes": len(source),
            "source_sha256": hashlib.sha256(source).hexdigest(),
            "observations": observations,
            "complete": True,
            "signatures": {label: list(values) for label, values in signatures.items()},
            "medians_seconds": medians, "r2_ratios": ratios,
            "r2_within_r1_10_percent": raw_ratios["r1"] <= 1.10,
        }
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(name, ratios, flush=True)
        if not report["cases"][name]["r2_within_r1_10_percent"]:
            raise SystemExit(f"{name}: R2 exceeds R1 by more than 10 percent")


if __name__ == "__main__":
    main()
