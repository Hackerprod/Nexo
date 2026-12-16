"""Adjudicate every generated F5 program after the broad differential run."""
from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess


ACCEPTED = {"checked", "unit", "simulator_fault"}


def first(result: dict) -> tuple | None:
    diagnostics = result.get("diags", [])
    if not diagnostics:
        return None
    diagnostic = diagnostics[0]
    return tuple(diagnostic.get(k) for k in ("code", "sub", "stage", "span", "end"))


def category(row: dict) -> str:
    result = row["results"]
    base = result["base-debug:run"]
    candidate = result["cand-debug:run"]
    bk, ck = base["kind"], candidate["kind"]
    if any(result[f"cand-debug:{verb}"] != result[f"cand-release:{verb}"]
           for verb in ("check", "run")):
        return "BLOCK_debug_release_divergence"
    if (result["cand-debug:check"]["kind"] == "rejected") != (ck == "rejected"):
        return "BLOCK_check_run_divergence"
    if ck in ("internal_error", "timeout", "non_json") and bk != ck:
        return "BLOCK_new_internal_or_hang"
    if bk in ACCEPTED and ck == "rejected":
        return "BLOCK_lost_acceptance"
    if bk == "rejected" and ck in ACCEPTED:
        diagnostics = base.get("diags", [])
        if diagnostics and all(d.get("code") == "NX-E0006" and d.get("stage") == "lower"
                               for d in diagnostics):
            return "L08_transition"
        return "BLOCK_unexplained_acceptance"
    if bk == "rejected" and ck == "rejected":
        if first(base) != first(candidate):
            return "derived_rejection_C_2026-12-19"
        return "same_first_rejection"
    if bk == "internal_error":
        return "preexisting_internal" if ck == bk else "base_internal_improved"
    if bk == "simulator_fault" and ck == "unit":
        if first(base) and first(base)[0] == "R0001":
            return "profile_quota_increase_transition"
        return "BLOCK_unexplained_fault_change"
    if bk in ACCEPTED and ck in ACCEPTED:
        if base == candidate and result["base-debug:check"] == result["cand-debug:check"]:
            return "identical"
        return "BLOCK_accepted_output_change"
    if base == candidate:
        return "identical"
    return "BLOCK_unexplained_difference"


def selftest() -> None:
    barrier = {"kind": "rejected", "diags": [{"code": "NX-E0006", "stage": "lower", "span": 1, "end": 2}]}
    semantic = {"kind": "rejected", "diags": [{"code": "NX-E0102", "stage": "types", "span": 3, "end": 4}]}
    accepted = {"kind": "unit", "diags": []}
    checked = {"kind": "checked", "diags": []}
    result = {"base-debug:check": barrier, "base-release:check": barrier,
              "base-debug:run": barrier, "base-release:run": barrier,
              "cand-debug:check": checked, "cand-release:check": checked,
              "cand-debug:run": accepted, "cand-release:run": accepted}
    assert category({"results": result}) == "L08_transition"
    mixed = dict(barrier, diags=[*barrier["diags"], *semantic["diags"]])
    result["base-debug:run"] = mixed
    assert category({"results": result}) == "BLOCK_unexplained_acceptance"
    result["base-debug:run"] = semantic
    result["cand-debug:run"] = semantic
    result["cand-release:run"] = semantic
    result["cand-debug:check"] = semantic
    result["cand-release:check"] = semantic
    assert category({"results": result}) == "same_first_rejection"


def main() -> int:
    selftest()
    parser = argparse.ArgumentParser()
    parser.add_argument("--results", type=Path, required=True)
    parser.add_argument("--base-debug", type=Path, required=True)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=24)
    args = parser.parse_args()
    if not 1 <= args.jobs <= 24:
        parser.error("jobs must be between 1 and 24")
    rows = [json.loads(line) for line in args.results.read_text(encoding="utf-8").splitlines()]
    classified = [{"id": row["id"], "source": row["src"], "axes": row["axes"],
                   "category": category(row),
                   "base_first": first(row["results"]["base-debug:run"]),
                   "candidate_first": first(row["results"]["cand-debug:run"])} for row in rows]
    transitions = [row for row in classified if row["category"] == "L08_transition"]

    def verify_barrier(row: dict) -> bool:
        source = args.source_dir / f"{row['id']}.n"
        process = subprocess.run([str(args.base_debug), "check", str(source),
                                  "--profile", "f0-0005-b-v1", "--format", "json"],
                                 capture_output=True)
        try:
            document = json.loads(process.stdout)
        except (ValueError, UnicodeDecodeError):
            return False
        diagnostics = document.get("diagnostics", [])
        return (document.get("outcome", {}).get("kind") == "rejected" and bool(diagnostics)
                and all(d.get("code") == "NX-E0006" and d.get("stage") == "lower"
                        and d.get("data", {}).get("pending_scope") == "L08" for d in diagnostics))

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for row, verified in zip(transitions, pool.map(verify_barrier, transitions)):
            row["barrier_scope_verified"] = verified
            if not verified:
                row["category"] = "BLOCK_unverified_L08_scope"
    counts = Counter(row["category"] for row in classified)
    report = {"count": len(rows), "counts": dict(sorted(counts.items())), "rows": classified}
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"count": len(rows), "counts": report["counts"]}))
    return int(any(name.startswith("BLOCK") for name in counts))


if __name__ == "__main__":
    raise SystemExit(main())
