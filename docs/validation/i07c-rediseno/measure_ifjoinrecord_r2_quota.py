#!/usr/bin/env python3
"""Measure R2's two-function if join around the reduced TYPES boundary."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from build_r13_d6 import main_signature

PROFILE = "f0-0003-b-test-types-32-v1"
SOURCE = ("fn F(){}fn Main(){let p=true;let ar=[1];let aar=[[1]];"
          "let r3=[[[1]]];var q=[];var r=[];"
          "let a0=(if p then 1 else (if p then r else ar));")


def run(exe, source, path):
    path.write_text(source, encoding="ascii")
    result = subprocess.run([str(exe), "check", str(path), "--profile", PROFILE,
                             "--format", "json"], capture_output=True, timeout=30)
    return {"exit": result.returncode, "stdout": json.loads(result.stdout),
            "stderr": result.stderr.decode("utf-8")}


def quota(result):
    return [item for item in result["stdout"]["diagnostics"] if item["code"] == "NX-E0003"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--trace-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    frontier = None
    for n in range(33):
        source = SOURCE + "AssertEq(1,1);" * n + "}"
        candidate = run(args.candidate_exe, source, args.case)
        if quota(candidate):
            frontier = n
            break
    assert frontier is not None and frontier > 0
    rows = []
    for name, n in (("L_minus_1", frontier - 2), ("L", frontier - 1),
                    ("L_plus_1", frontier)):
        source = SOURCE + "AssertEq(1,1);" * n + "}"
        baseline = run(args.baseline_exe, source, args.case)
        candidate = run(args.candidate_exe, source, args.case)
        traced = run(args.trace_exe, source, args.case)
        assert main_signature(traced["stdout"]) == main_signature(candidate["stdout"])
        assert not baseline["stderr"] and not candidate["stderr"]
        assert len(quota(baseline)) == len(quota(candidate)) == (0 if n < frontier else 1)
        if n == frontier:
            assert all(item["data"]["limit"] == 32 and item["data"]["observed"] == 33
                       for item in quota(baseline) + quota(candidate))
        else:
            assert "R2TRACE" in traced["stderr"]
        baseline_codes = [(item["code"], item["primary_span"]["start"])
                          for item in baseline["stdout"]["diagnostics"]]
        candidate_codes = [(item["code"], item["primary_span"]["start"])
                           for item in candidate["stdout"]["diagnostics"]]
        expected_full_analysis = [("NX-E0103", 75), ("NX-E0103", 84)]
        assert candidate_codes == (expected_full_analysis if n < frontier else
                                   [("NX-E0003", candidate_codes[0][1])])
        assert baseline_codes == (expected_full_analysis + [("NX-E1303", 130)] if n < frontier else
                                  [("NX-E1303", 130), ("NX-E0003", candidate_codes[0][1])])
        rows.append({"name": name, "assert_eq_count": n, "source": source,
                     "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                     "baseline_code_spans": baseline_codes,
                     "candidate_code_spans": candidate_codes,
                     "expected_full_analysis_code_spans": expected_full_analysis,
                     "function_spans": {"F": [0, 8], "Main": [8, len(source)]},
                     "baseline": baseline, "candidate": candidate,
                     "trace_stderr": traced["stderr"]})
    document = {"schema": "i07c-c3-r2-quota-v2", "profile": PROFILE, "limit": 32,
                "baseline_sha256": hashlib.sha256(args.baseline_exe.read_bytes()).hexdigest(),
                "candidate_sha256": hashlib.sha256(args.candidate_exe.read_bytes()).hexdigest(),
                "trace_sha256": hashlib.sha256(args.trace_exe.read_bytes()).hexdigest(),
                "frontier_assert_eq_count": frontier, "rows": rows}
    args.output.write_text(json.dumps(document, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"quota L-1/L/L+1: frontier AssertEq count {frontier}; both binaries observed 33 at limit 32")


if __name__ == "__main__":
    main()
