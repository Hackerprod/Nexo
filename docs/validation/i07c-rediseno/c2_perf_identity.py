#!/usr/bin/env python3
"""Compare complete CLI bytes between D13 C2 and an optimized C2 on all rows."""

import argparse
import concurrent.futures
import hashlib
import json
import subprocess
import threading
from pathlib import Path

from audit_families import source
from verify_corpora import FILE

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def universe(mode):
    if mode == "corpus":
        definitions = json.loads((HERE / "r7-frozen-batteries.json").read_text(
            encoding="utf-8"))["corpora"]
        for entry in definitions:
            corpus = HERE / FILE[entry["id"].split("@")[0]]
            raw = corpus.read_bytes()
            assert sha(raw) == entry["sha256"]
            data = json.loads(raw)
            rows = data["progs"] if isinstance(data, dict) else data
            assert len(rows) == entry["rows"]
            for index, row in enumerate(rows):
                yield f"{entry['id']}:{index}", entry["profile"], source(row)
    elif mode == "varied":
        from c2_literal_origin_fuzz import varied_source
        for seed in range(60100):
            yield str(seed), "f0-0003-b-v1", varied_source(seed)
    else:
        from c2_min_b_fuzz import FILES, PROFILE, alpha_renamed
        for filename in FILES:
            rows = json.loads((HERE / filename).read_text(encoding="utf-8"))
            assert len(rows) == 3000
            for index, row in enumerate(rows):
                program = source(row)
                yield f"{filename}:{index}", PROFILE, program
                yield f"{filename}:{index}:alpha", PROFILE, alpha_renamed(program)


def execute(exe, profile, text, case):
    case.write_bytes(text.encode("utf-8"))
    result = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                             "--format", "json"], capture_output=True, timeout=20,
                            check=False)
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("corpus", "varied", "b"), required=True)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--quiet", action="store_true", help="Do not print each mismatched pair")
    args = parser.parse_args()
    if not 1 <= args.workers <= 4:
        parser.error("1–4 workers required")
    pairs = {}
    rows = 0
    for row_id, profile, program in universe(args.mode):
        pairs.setdefault((profile, program), []).append(row_id)
        rows += 1
    expected = {"corpus": 151188, "varied": 60100, "b": 18000}[args.mode]
    assert rows == expected
    failures = []
    checked = 0
    transcript = hashlib.sha256()

    def compare(item):
        (profile, program), ids = item
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.n")
        try:
            left = execute(args.baseline_exe, profile, program, case)
            right = execute(args.candidate_exe, profile, program, case)
            if left == right:
                digest = sha(str(left[0]).encode("ascii") + b"\0" + left[1] + b"\0" + left[2])
                return None, digest
            return {"rows": ids, "source_sha256": sha(program.encode("utf-8")),
                    "baseline": [left[0], sha(left[1]), sha(left[2])],
                    "candidate": [right[0], sha(right[1]), sha(right[2])]}, None
        except subprocess.TimeoutExpired as error:
            return {"rows": ids, "source_sha256": sha(program.encode("utf-8")),
                    "timeout": str(error)}, None

    items = list(pairs.items())
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for start in range(0, len(items), 1000):
            for failure, digest in pool.map(compare, items[start:start + 1000]):
                checked += 1
                if failure:
                    failures.append(failure)
                    if not args.quiet:
                        print(args.mode, "failure", json.dumps(failure, ensure_ascii=True),
                              flush=True)
                else:
                    transcript.update(bytes.fromhex(digest))
                if checked % 10000 == 0:
                    print(args.mode, checked, "/", len(pairs), "pairs; mismatches", len(failures),
                          flush=True)
    report = {"schema": "i07c-c2-d14-byte-identity-v1", "mode": args.mode,
              "complete": True, "rows": rows, "unique_pairs": len(pairs),
              "baseline_sha256": sha(args.baseline_exe.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "equal_transcript_sha256": transcript.hexdigest(),
              "failures": failures}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n",
                           encoding="utf-8")
    print(args.mode, rows, "rows;", len(pairs), "unique; mismatches", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
