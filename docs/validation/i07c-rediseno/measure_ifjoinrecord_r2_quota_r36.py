#!/usr/bin/env python3
"""Measure five R1/R2 TYPES quota boundaries after the G1 correction."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess

from measure_ifjoinrecord_r2_quota import PROFILE, SOURCE


PREFIXES = {
    "original_pending": SOURCE,
    "nested_pending": SOURCE.replace("if p then r else ar", "if p then r else (if p then ar else 1)"),
    "shared_pending": SOURCE.replace("let a0=", "let z=q;let a0="),
    "later_completed": SOURCE + "q=r;",
    "concrete_control": SOURCE.replace("var q=[];var r=[];", "let q=[1];let r=[1];"),
}


def run(exe, source, case):
    case.write_bytes(source.encode("utf-8"))
    process = subprocess.run([str(exe), "check", str(case), "--profile", PROFILE,
                              "--format", "json"], capture_output=True, timeout=30)
    assert process.returncode in (0, 1) and not process.stderr
    return json.loads(process.stdout)


def diagnostic_key(item):
    return json.dumps(item, sort_keys=True, ensure_ascii=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--r1-exe", type=Path, required=True)
    parser.add_argument("--r2-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = []
    for name, prefix in PREFIXES.items():
        full = run(args.r2_exe, prefix + "}", args.case)
        full_diagnostics = Counter(map(diagnostic_key, full["diagnostics"]))
        frontier = None
        for count in range(50):
            output = run(args.r2_exe, prefix + "AssertEq(1,1);" * count + "}", args.case)
            if any(item["code"] == "NX-E0003" for item in output["diagnostics"]):
                frontier = count
                break
        assert frontier is not None and frontier >= 2, name
        boundaries = []
        for label, count in (("L_minus_1", frontier - 2), ("L", frontier - 1),
                             ("L_plus_1", frontier)):
            source = prefix + "AssertEq(1,1);" * count + "}"
            r1 = run(args.r1_exe, source, args.case)
            r2 = run(args.r2_exe, source, args.case)
            quota = [item for item in r2["diagnostics"] if item["code"] == "NX-E0003"]
            assert len(quota) == (1 if count == frontier else 0), (name, label)
            assert len([item for item in r1["diagnostics"]
                        if item["code"] == "NX-E0003"]) == len(quota), (name, label)
            if quota:
                assert quota[0]["data"]["limit"] == 32
                assert quota[0]["data"]["observed"] == 33
            retained = Counter(diagnostic_key(item) for item in r2["diagnostics"]
                               if item["code"] != "NX-E0003")
            assert not (retained - full_diagnostics), (name, label)
            boundaries.append({"label": label, "assert_eq_count": count,
                               "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                               "r1": r1, "r2": r2})
        rows.append({"name": name, "source_prefix": prefix,
                     "full_without_quota": full, "frontier": frontier,
                     "boundaries": boundaries})
        print(name, frontier, flush=True)
    report = {"schema": "i07c-c3-r2-quota-r36-v1", "profile": PROFILE,
              "r1_sha256": hashlib.sha256(args.r1_exe.read_bytes()).hexdigest(),
              "r2_sha256": hashlib.sha256(args.r2_exe.read_bytes()).hexdigest(),
              "rows": rows}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
