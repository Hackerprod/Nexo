"""Byte-level comparison of all tracked Nexo sources against the L08 base."""
from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess


PROFILES = (None, "f0-0003-b-v1", "f0-0005-b-v1")


def invoke(binary: Path, source: Path, verb: str, profile: str | None) -> dict:
    command = [str(binary), verb, str(source), "--format", "json"]
    if profile:
        command += ["--profile", profile]
    result = subprocess.run(command, capture_output=True)
    try:
        doc = json.loads(result.stdout)
    except (ValueError, UnicodeDecodeError):
        doc = None
    return {"exit": result.returncode, "stdout": result.stdout,
            "stderr": result.stderr, "doc": doc}


def main() -> int:
    parser = argparse.ArgumentParser()
    for name in ("base-debug", "base-release", "cand-debug", "cand-release"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=24)
    args = parser.parse_args()
    if not 1 <= args.jobs <= 24:
        parser.error("jobs must be between 1 and 24")
    root = Path(__file__).resolve().parents[2]
    tracked = subprocess.check_output(["git", "ls-files", "*.n"], cwd=root).decode().splitlines()
    sources = [root / name for name in tracked]
    if len(sources) != 226:
        parser.error(f"expected 226 tracked sources, got {len(sources)}")
    binaries = {name: getattr(args, name.replace("-", "_")) for name in
                ("base-debug", "base-release", "cand-debug", "cand-release")}
    tasks = [(source, profile, verb, mode) for source in sources
             for profile in PROFILES for verb in ("check", "run")
             for mode in ("debug", "release")]

    def one(task):
        source, profile, verb, mode = task
        base = invoke(binaries["base-" + mode], source, verb, profile)
        candidate = invoke(binaries["cand-" + mode], source, verb, profile)
        same = all(base[key] == candidate[key] for key in ("exit", "stdout", "stderr"))
        base_kind = (base["doc"] or {}).get("outcome", {}).get("kind")
        cand_kind = (candidate["doc"] or {}).get("outcome", {}).get("kind")
        base_diag = (base["doc"] or {}).get("diagnostics", [])
        base_l08 = any(d.get("code") == "NX-E0006" and
                       d.get("data", {}).get("pending_scope") == "L08" for d in base_diag)
        base_l07 = any(d.get("code") == "NX-E0006" and
                       d.get("data", {}).get("pending_scope") == "L07" for d in base_diag)
        if same:
            category = "identical"
        elif profile == "f0-0005-b-v1" and base_l08 and cand_kind in ("checked", "unit", "simulator_fault", "rejected"):
            category = "L08_transition"
        elif profile == "f0-0005-b-v1" and base_l07 and cand_kind in ("checked", "unit", "simulator_fault", "rejected"):
            category = "L07_already_integrated_transition"
        elif profile == "f0-0005-b-v1" and base_kind == "rejected" and cand_kind == "rejected":
            category = "derived_rejection_C_2026-12-16"
        elif profile == "f0-0005-b-v1" and base_kind == "simulator_fault" and cand_kind == "unit":
            category = "profile_quota_increase_transition"
        else:
            category = "unexplained"
        return {"source": str(source.relative_to(root)).replace("\\", "/"),
                "profile": profile or "default", "verb": verb, "mode": mode,
                "category": category, "base_kind": base_kind, "candidate_kind": cand_kind,
                "base_first": [(d.get("code"), d.get("subcause"), d.get("primary_span")) for d in base_diag[:1]],
                "candidate_first": [(d.get("code"), d.get("subcause"), d.get("primary_span"))
                                    for d in (candidate["doc"] or {}).get("diagnostics", [])[:1]],
                "base": {"exit": base["exit"], "stdout_sha256": hashlib.sha256(base["stdout"]).hexdigest(),
                         "stderr_sha256": hashlib.sha256(base["stderr"]).hexdigest()},
                "candidate": {"exit": candidate["exit"], "stdout_sha256": hashlib.sha256(candidate["stdout"]).hexdigest(),
                              "stderr_sha256": hashlib.sha256(candidate["stderr"]).hexdigest()}}

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        rows = list(pool.map(one, tasks))
    counts = Counter(row["category"] for row in rows)
    report = {"source_count": len(sources), "pair_count": len(rows), "counts": dict(sorted(counts.items())),
              "rows": rows}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("source_count", "pair_count", "counts")}))
    return int(counts["unexplained"] > 0)


if __name__ == "__main__":
    raise SystemExit(main())
