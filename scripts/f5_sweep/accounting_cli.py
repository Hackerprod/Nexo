"""Run section 10 accounting frontiers against 7736e61 and the L08 candidate.

Every generated source is exercised with check/run in debug/release. Candidate
expectations come from accounting.py, and each base difference is classified.
No test limit or timeout is applied; --jobs may use all 24 authorized workers.
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import subprocess

from .accounting import Case, cases, selftest


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def invoke(binary: Path, verb: str, source: Path, profile: str) -> dict:
    result = subprocess.run(
        [str(binary), verb, source.name, "--profile", profile, "--format", "json"],
        cwd=source.parent,
        capture_output=True,
    )
    try:
        document = json.loads(result.stdout)
    except (ValueError, UnicodeDecodeError):
        document = None
    return {
        "exit": result.returncode,
        "stdout_sha256": digest(result.stdout),
        "stderr_sha256": digest(result.stderr),
        "stdout": result.stdout,
        "stderr": result.stderr,
        "document": document,
    }


def check_candidate(case: Case, verb: str, run: dict) -> list[str]:
    problems = []
    document = run["document"]
    if document is None:
        return ["candidate non-JSON output"]
    expected_outcome = "checked" if verb == "check" else ("simulator_fault" if case.fault else "unit")
    actual_outcome = document.get("outcome", {}).get("kind")
    if actual_outcome != expected_outcome:
        problems.append(f"outcome {actual_outcome!r} != {expected_outcome!r}")
    expected_exit = int(verb == "run" and case.fault is not None)
    if run["exit"] != expected_exit:
        problems.append(f"exit {run['exit']} != {expected_exit}")
    if document.get("profile_id") != case.profile:
        problems.append("profile mismatch")
    for field in ("stdout", "events", "observations"):
        if document.get(field) != []:
            problems.append(f"unexpected {field}")
    diagnostics = document.get("diagnostics")
    if verb == "check" or case.fault is None:
        if diagnostics != []:
            problems.append(f"unexpected diagnostics {diagnostics!r}")
    elif not isinstance(diagnostics, list) or len(diagnostics) != 1:
        problems.append(f"diagnostic count {diagnostics!r}")
    else:
        diagnostic = diagnostics[0]
        expected_data = {"limit": case.limit, "observed": case.observed}
        if case.fault == "R0002":
            expected_data["runtime_budget_kind"] = case.kind
        else:
            expected_data["work_consumed"] = case.work_consumed
        expected_fields = {
            "code": case.fault,
            "subcause": None,
            "stage": "runtime",
            "operation": "runtime.limit",
            "data": expected_data,
        }
        for name, value in expected_fields.items():
            if diagnostic.get(name) != value:
                problems.append(f"{name} {diagnostic.get(name)!r} != {value!r}")
        span = diagnostic.get("primary_span") or {}
        if (span.get("file"), span.get("start"), span.get("end")) != (
            f"{case.id}.n", *case.primary
        ):
            problems.append(f"primary {span!r} != {case.primary!r}")
    return problems


def classify(case: Case, base: dict, candidate: dict) -> str:
    if (base["exit"], base["stdout_sha256"], base["stderr_sha256"]) == (
        candidate["exit"], candidate["stdout_sha256"], candidate["stderr_sha256"]
    ):
        return "identical"
    if case.profile != "f0-0005-b-v1":
        return "new_profile"
    bdoc, cdoc = base["document"], candidate["document"]
    if bdoc is None or cdoc is None:
        return "unexplained_non_json"
    bkind = bdoc.get("outcome", {}).get("kind")
    ckind = cdoc.get("outcome", {}).get("kind")
    if bkind == "driver_error" or ckind == "driver_error":
        return "unexplained_driver_error"
    bdiag = bdoc.get("diagnostics", [])
    if any(d.get("code") == "NX-E0006" and d.get("data", {}).get("pending_scope") == "L08" for d in bdiag):
        return "L08_transition"
    if any(d.get("code") == "NX-E0006" and d.get("data", {}).get("pending_scope") == "L07" for d in bdiag):
        return "L07_already_integrated_transition"
    if bkind in ("checked", "unit") and ckind == "simulator_fault" and case.fault:
        return "quota_transition"
    if bkind == "simulator_fault" and any(d.get("code") == "R0001" and
                                           d.get("data", {}).get("limit") == 1_000_000 for d in bdiag):
        return "profile_quota_increase_transition"
    if bkind == "rejected" and ckind == "rejected":
        return "derived_rejection_C_2026-12-16"
    return "unexplained_difference"


def main() -> int:
    parser = argparse.ArgumentParser()
    for name in ("base-debug", "base-release", "cand-debug", "cand-release"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=24)
    args = parser.parse_args()
    if not 1 <= args.jobs <= 24:
        parser.error("jobs must be between 1 and 24")
    selftest()
    binaries = {name: getattr(args, name.replace("-", "_")) for name in
                ("base-debug", "base-release", "cand-debug", "cand-release")}
    for name, binary in binaries.items():
        if not binary.is_file():
            parser.error(f"{name} missing: {binary}")
    args.out.mkdir(parents=True, exist_ok=True)
    source_dir = args.out / "src"
    source_dir.mkdir(exist_ok=True)
    selected = cases()
    paths = {}
    for case in selected:
        path = source_dir / f"{case.id}.n"
        path.write_text(case.source, encoding="utf-8")
        paths[case.id] = path
    tasks = [(case, name, verb) for case in selected for name in binaries for verb in ("check", "run")]
    def one(task):
        case, name, verb = task
        return case.id, name, verb, invoke(binaries[name], verb, paths[case.id], case.profile)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        observed = {(case_id, name, verb): value for case_id, name, verb, value in pool.map(one, tasks)}
    rows = []
    issues = []
    for case in selected:
        for mode in ("debug", "release"):
            for verb in ("check", "run"):
                base = observed[(case.id, "base-" + mode, verb)]
                candidate = observed[(case.id, "cand-" + mode, verb)]
                problems = check_candidate(case, verb, candidate)
                category = classify(case, base, candidate)
                if category.startswith("unexplained"):
                    problems.append(category)
                row = {
                    "case": case.id,
                    "profile": case.profile,
                    "mode": mode,
                    "verb": verb,
                    "category": category,
                    "base": {k: v for k, v in base.items() if k not in ("stdout", "stderr")},
                    "candidate": {k: v for k, v in candidate.items() if k not in ("stdout", "stderr")},
                    "problems": problems,
                }
                rows.append(row)
                if problems:
                    issues.append({"case": case.id, "mode": mode, "verb": verb, "problems": problems})
        for verb in ("check", "run"):
            debug = observed[(case.id, "cand-debug", verb)]
            release = observed[(case.id, "cand-release", verb)]
            if (debug["exit"], debug["stdout"], debug["stderr"]) != (
                release["exit"], release["stdout"], release["stderr"]
            ):
                issues.append({"case": case.id, "verb": verb, "problems": ["candidate debug/release divergence"]})
    counts = {category: sum(row["category"] == category for row in rows)
              for category in sorted({row["category"] for row in rows})}
    report = {
        "base_commit": "7736e618b742e5db5b71a445684af23a5eaf6f57",
        "binaries": {name: digest(binary.read_bytes()) for name, binary in binaries.items()},
        "cases": [asdict(case) for case in selected],
        "pair_count": len(rows),
        "counts": counts,
        "rows": rows,
        "issues": issues,
    }
    (args.out / "accounting-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"cases": len(selected), "pairs": len(rows), "counts": counts, "issues": len(issues)}))
    return int(bool(issues))


if __name__ == "__main__":
    raise SystemExit(main())
