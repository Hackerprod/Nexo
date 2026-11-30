#!/usr/bin/env python3
"""Check the C3 G1+G2 reference against frozen sources and the ADR oracle."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import threading

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from i07c_rd_oracle import derive  # noqa: E402
from build_r13_d6 import main_signature  # noqa: E402


def site_counter(signature):
    return Counter((item["code"], tuple(item["primary"]))
                   for item in signature["diagnosticos"])


def record_counter(signature):
    return Counter(json.dumps(item, sort_keys=True, separators=(",", ":"))
                   for item in signature["diagnosticos"])


def run(exe, source, profile, case_dir):
    path = case_dir / f"g1g2-{threading.get_ident()}.n"
    path.write_bytes(source.encode("utf-8"))
    result = subprocess.run(
        [str(exe), "check", str(path), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=20, check=False,
    )
    if result.returncode not in (0, 1) or result.stderr:
        raise RuntimeError(f"exit={result.returncode} stderr={result.stderr!r}")
    return main_signature(json.loads(result.stdout))


def direct(exe, case_dir):
    fixture = json.loads((HERE / "c3-r2-r38-counterparts.json").read_text(encoding="utf-8"))
    rows = []
    for case in fixture["cases"]:
        oracle = derive(case["source"])
        assert not oracle.get("unmodeled") and not oracle.get("error"), case["id"]
        expected = Counter((item["code"], tuple(item["primary"]))
                           for item in oracle["diagnostics"])
        actual = site_counter(run(exe, case["source"], fixture["profile"], case_dir))
        rows.append({"id": case["id"], "source_sha256": hashlib.sha256(
            case["source"].encode("utf-8")).hexdigest(),
            "missing": list((expected - actual).elements()),
            "added": list((actual - expected).elements())})
    return {"rows": rows, "missing": sum(len(row["missing"]) for row in rows),
            "added": sum(len(row["added"]) for row in rows)}


def audit(exe, case_dir, workers):
    adjudication = json.loads((HERE / "ifjoinrecord-r2-v2-adjudication.json").read_text(encoding="utf-8"))
    extra = json.loads((HERE / "c3-r2-extra-members.json").read_text(encoding="utf-8"))
    supported = adjudication["rows"] + [row for row in extra
                                         if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION"]
    assert len(supported) == 852

    def evaluate(row):
        source = row["source"]
        digest = hashlib.sha256(source.encode("utf-8")).hexdigest()
        assert digest == row["source_sha256"]
        expected = row["oracle"]
        before = row.get("before", row.get("r1"))
        assert before is not None
        derived = derive(source)
        assert not derived.get("unmodeled") and not derived.get("error"), row["rows"]
        derived_sites = Counter((item["code"], tuple(item["primary"]))
                                for item in derived["diagnostics"])
        assert derived_sites == site_counter(expected), row["rows"]
        after = run(exe, source, row["profile"], case_dir)
        before_sites, after_sites = site_counter(before), site_counter(after)
        before_records, after_records = record_counter(before), record_counter(after)
        return {"rows": row["rows"], "source_sha256": digest,
                "removed_required_sites": list(((before_sites & derived_sites) - after_sites).elements()),
                "added_sites": list((after_sites - before_sites).elements()),
                "removed_required_records": list(((before_records & record_counter(expected))
                                                  - after_records).elements()),
                "added_records": list((after_records - before_records).elements())}

    with ThreadPoolExecutor(max_workers=workers) as pool:
        rows = list(pool.map(evaluate, supported))
    counts = {key: sum(len(row[key]) for row in rows) for key in
              ("removed_required_sites", "added_sites", "removed_required_records", "added_records")}
    return {"supported": len(rows), **counts,
            "failures": [row for row in rows if any(row[key] for key in counts)]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    assert 1 <= args.workers <= 4
    args.case_dir.mkdir(parents=True, exist_ok=True)
    report = {"schema": "i07c-g1g2-reference-v1", "binary_sha256": hashlib.sha256(
        args.exe.read_bytes()).hexdigest(),
        "direct": direct(args.exe, args.case_dir),
        "audit": audit(args.exe, args.case_dir, args.workers)}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"direct": {key: value for key, value in report["direct"].items() if key != "rows"},
                      "audit": {key: value for key, value in report["audit"].items() if key != "failures"}}))
    if report["direct"]["missing"] or report["direct"]["added"] or report["audit"]["failures"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
