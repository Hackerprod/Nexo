#!/usr/bin/env python3
"""Compare C2 and passive IfJoinRecord R1 on frozen match boundary cases."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path


HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(executable, profile, source, case):
    case.write_bytes(source.encode("ascii"))
    result = subprocess.run(
        [str(executable), "check", str(case), "--profile", profile, "--format", "json"],
        capture_output=True,
        timeout=20,
        check=False,
    )
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    match = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
    exterior = json.loads((HERE / "r13-match-exterior.json").read_text(encoding="utf-8"))["rows"]
    cases = [(f"match:{index}", row["profile"], row["source"], row["source_sha256"])
             for index, row in enumerate(match)]
    cases.extend((f"exterior:{row['id']}", row["profile"], row["source"],
                  row["source_sha256"]) for row in exterior)
    failures = []
    transcript = hashlib.sha256()
    for ident, profile, source, source_sha in cases:
        assert sha(source.encode("ascii")) == source_sha, ident
        baseline = run(args.baseline_exe, profile, source, args.case)
        candidate = run(args.candidate_exe, profile, source, args.case)
        if baseline != candidate:
            failures.append({"id": ident, "source_sha256": source_sha,
                             "baseline": [baseline[0], sha(baseline[1]), sha(baseline[2])],
                             "candidate": [candidate[0], sha(candidate[1]), sha(candidate[2])]})
        else:
            transcript.update(str(baseline[0]).encode("ascii") + b"\0" + baseline[1] +
                              b"\0" + baseline[2])
    report = {"schema": "i07c-ifjoinrecord-r1-identity-v1", "match_rows": len(match),
              "exterior_rows": len(exterior), "baseline_sha256": sha(args.baseline_exe.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "equal_transcript_sha256": transcript.hexdigest(), "failures": failures}
    args.output.write_text(json.dumps(report, ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
    print(len(cases), "match/exterior cases; differences", len(failures), flush=True)
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
