#!/usr/bin/env python3
"""Compare every R2 corpus/fuzz program with R1, allowing P1/r7 deltas."""

import argparse
import concurrent.futures
import hashlib
import json
import subprocess
import threading
from pathlib import Path

from build_r13_d6 import main_signature
from c2_perf_identity import universe
from ifjoinrecord_commit_gate import exact_expected

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def execute(exe, profile, program, case):
    case.write_bytes(program.encode("utf-8"))
    result = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                             "--format", "json"], capture_output=True,
                            timeout=20, check=False)
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("corpus", "varied", "b"), required=True)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--limit-per-corpus", type=int)
    args = parser.parse_args()
    if not 1 <= args.workers <= 4:
        parser.error("workers must be 1..4")
    document = json.loads((HERE / "ifjoinrecord-d21-per-commit.json").read_text(encoding="utf-8"))
    allowed = {(row["profile"], row["source"]): row["R2"] for row in document["rows"]
               if row["delta_commit"] == "R2"}
    battery = json.loads((HERE / "ifjoinrecord-r7-battery.json").read_text(encoding="utf-8"))
    allowed.update({(row["profile"], row["source"]): row["expected_full"]
                    for row in battery["rows"] if row["stage"] == "R2"})
    assert len(allowed) == 3
    pairs = {}
    rows = 0
    for row_id, profile, program in universe(args.mode):
        if args.limit_per_corpus is not None:
            if args.mode == "corpus" and int(row_id.rsplit(":", 1)[1]) >= args.limit_per_corpus:
                continue
            if args.mode != "corpus" and rows >= args.limit_per_corpus:
                break
        pairs.setdefault((profile, program), []).append(row_id)
        rows += 1
    if args.limit_per_corpus is None:
        assert rows == {"corpus": 151188, "varied": 60100, "b": 18000}[args.mode]
    failures = []
    changes = []
    checked = 0

    def compare(item):
        (profile, program), ids = item
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.n")
        try:
            left = execute(args.baseline_exe, profile, program, case)
            right = execute(args.candidate_exe, profile, program, case)
            expected = allowed.get((profile, program))
            if expected is None:
                if left == right:
                    return None, None
                return {"rows": ids, "source_sha256": sha(program.encode("utf-8")),
                        "reason": "undeclared byte delta",
                        "baseline": [left[0], sha(left[1]), sha(left[2])],
                        "candidate": [right[0], sha(right[1]), sha(right[2])]}, None
            baseline_json = json.loads(left[1])
            candidate_json = json.loads(right[1])
            full = exact_expected(baseline_json, expected, profile)
            if candidate_json == full and right[0] == left[0] and right[2] == left[2]:
                return None, ids
            return {"rows": ids, "source_sha256": sha(program.encode("utf-8")),
                    "reason": "declared delta differs", "expected": expected,
                    "actual": main_signature(candidate_json)}, None
        except (subprocess.TimeoutExpired, ValueError, KeyError) as error:
            return {"rows": ids, "source_sha256": sha(program.encode("utf-8")),
                    "reason": str(error)}, None

    items = list(pairs.items())
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for start in range(0, len(items), 1000):
            for failure, change in pool.map(compare, items[start:start + 1000]):
                checked += 1
                if failure:
                    failures.append(failure)
                if change:
                    changes.extend(change)
            if failures:
                break
            if checked % 10000 == 0:
                print(args.mode, checked, "/", len(items), "pairs", flush=True)
    report = {"schema": "i07c-ifjoinrecord-r2-sweep-v1", "mode": args.mode,
              "complete": checked == len(items) and args.limit_per_corpus is None,
              "rows": rows, "unique_pairs": len(items), "checked_pairs": checked,
              "baseline_sha256": sha(args.baseline_exe.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "changes": changes, "failures": failures}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(args.mode, checked, "/", len(items), "pairs; changes", len(changes),
          "failures", len(failures), flush=True)
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
