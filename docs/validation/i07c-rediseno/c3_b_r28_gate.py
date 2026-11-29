#!/usr/bin/env python3
"""Check B r28's C3 counterexamples with fixed source-site expectations."""

import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
CASES = HERE / "c3-b-r28-cases.json"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cases = json.loads(CASES.read_text(encoding="utf-8"))
    report = {
        "schema": "i07c-c3-b-r28-v1",
        "candidate_sha256": hashlib.sha256(args.candidate_exe.read_bytes()).hexdigest(),
        "cases_sha256": hashlib.sha256(CASES.read_bytes()).hexdigest(),
        "results": [],
        "failures": [],
    }
    with tempfile.TemporaryDirectory() as directory:
        source_path = Path(directory) / "case.nx"
        for case in cases:
            source_path.write_bytes(case["source"].encode("ascii"))
            for profile in ("f0-0002-b-v2", "f0-0003-b-v1"):
                for verb in ("check", "run"):
                    result = subprocess.run(
                        [str(args.candidate_exe), verb, str(source_path), "--profile", profile,
                         "--format", "json"], capture_output=True, timeout=20, check=False)
                    key = f"{case['id']}:{profile}:{verb}"
                    try:
                        output = json.loads(result.stdout)
                        got = [[d["code"], [d["primary_span"]["start"],
                                              d["primary_span"]["end"]]]
                               for d in output["diagnostics"]]
                        subcauses = [d["subcause"] for d in output["diagnostics"]]
                        types = [[d["data"].get("expected_type"),
                                  d["data"].get("found_type")]
                                 for d in output["diagnostics"]]
                        origins = [next(([
                            rel["span"]["start"], rel["span"]["end"]]
                            for rel in d["related_spans"]
                            if rel["role"] == "expected_type"), None)
                                   for d in output["diagnostics"]]
                        expected_origins = case["expected_origins"]
                        expected_subcauses = [
                            "type_mismatch" if code == "NX-E0102" else None
                            for code, _ in case["expected_code_primary"]]
                        ok = (result.returncode == 1 and
                              output["outcome"]["kind"] == "rejected" and
                              got == case["expected_code_primary"] and
                              subcauses == expected_subcauses and
                              types == case["expected_types"] and
                              origins == expected_origins)
                        report["results"].append({"key": key, "got": got,
                                                  "subcauses": subcauses,
                                                  "types": types,
                                                  "origins": origins, "ok": ok})
                        if not ok:
                            report["failures"].append(key)
                    except (KeyError, ValueError, TypeError) as exc:
                        report["failures"].append(f"{key}: {exc}")
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"B r28: {len(report['results'])} invocations, "
          f"{len(report['failures'])} failures")
    if report["failures"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
