#!/usr/bin/env python3
"""Compare debug/release and check/run on oracle-backed R2 witnesses."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import threading

from sweep_ifjoinrecord_r37 import PROFILE, fixed


HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def signature(output):
    return [(d["code"], d["subcause"], d["primary_span"], d["related_spans"], d["data"])
            for d in output["diagnostics"]]


def run(exe, mode, profile, source, case):
    case.write_bytes(source.encode("utf-8"))
    result = subprocess.run([str(exe), mode, str(case), "--profile", profile,
                             "--format", "json"], capture_output=True,
                            timeout=20, check=False)
    return result.returncode, result.stdout, result.stderr


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--debug-exe", type=Path, required=True)
    ap.add_argument("--release-exe", type=Path, required=True)
    ap.add_argument("--case-dir", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--workers", type=int, default=4)
    args = ap.parse_args()
    assert 1 <= args.workers <= 4
    args.case_dir.mkdir(parents=True, exist_ok=True)
    adjudication = json.loads((HERE / "ifjoinrecord-r2-v2-adjudication.json").read_text(encoding="utf-8"))
    extra = json.loads((HERE / "c3-r2-extra-members.json").read_text(encoding="utf-8"))
    sample = json.loads((HERE / "c3-r2-sample4-for-b.json").read_text(encoding="utf-8"))
    pairs = {(row["profile"], row["source"]) for row in adjudication["rows"]}
    pairs.update((row["profile"], row["source"]) for row in extra
                 if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION")
    pairs.update((row["profile"], row["source"]) for row in sample["rows"])
    pairs.update((PROFILE, source) for _, source in fixed())
    failures = []

    def check(item):
        profile, source = item
        case = args.case_dir / f"modes-{threading.get_ident()}.n"
        observations = {(variant, mode): run(exe, mode, profile, source, case)
                        for variant, exe in (("debug", args.debug_exe),
                                             ("release", args.release_exe))
                        for mode in ("check", "run")}
        issues = []
        for mode in ("check", "run"):
            if observations[("debug", mode)] != observations[("release", mode)]:
                issues.append(f"{mode} debug/release")
        for variant in ("debug", "release"):
            check_result = observations[(variant, "check")]
            run_result = observations[(variant, "run")]
            try:
                check_json = json.loads(check_result[1])
                run_json = json.loads(run_result[1])
            except ValueError:
                issues.append(f"{variant} invalid JSON")
                continue
            if check_result[0] not in (0, 1) or run_result[0] not in (0, 1):
                issues.append(f"{variant} driver exit")
            if (signature(check_json) != signature(run_json)
                    or check_json["outcome"]["kind"] == "rejected"
                    and run_json["outcome"]["kind"] != "rejected"):
                issues.append(f"{variant} check/run diagnostics")
        return {"profile": profile, "source_sha256": sha(source.encode("utf-8")),
                "issues": issues} if issues else None

    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        for failure in pool.map(check, sorted(pairs)):
            if failure:
                failures.append(failure)
    report = {"schema": "i07c-c3-r37-modes-v1", "unique_pairs": len(pairs),
              "invocations": 4 * len(pairs),
              "sha256": {"debug": sha(args.debug_exe.read_bytes()),
                         "release": sha(args.release_exe.read_bytes())},
              "failures": failures}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("modes", len(pairs), "invocations", 4 * len(pairs), "failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
