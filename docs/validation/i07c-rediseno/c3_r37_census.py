#!/usr/bin/env python3
"""Recount R2 after r36 against every unique pair in the three frozen modes.

The old candidate's complete main/R1 census is committed.  This program
compares old and new R2 on every pair, then replays main/R1 for every delta.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import threading

from c2_perf_identity import universe

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def sites(output):
    return Counter((d["code"], (d["primary_span"]["start"], d["primary_span"]["end"]))
                   for d in output["diagnostics"])


def records(output):
    return Counter(json.dumps({"code": d["code"], "subcause": d["subcause"],
                                "primary": (d["primary_span"]["start"], d["primary_span"]["end"]),
                                "data": d["data"],
                                "related": [(r["role"], r["span"]["start"], r["span"]["end"])
                                            for r in d["related_spans"]]}, sort_keys=True)
                   for d in output["diagnostics"])


def run(exe, source, profile, case):
    case.write_bytes(source.encode("utf-8"))
    process = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                              "--format", "json"], capture_output=True, timeout=20,
                             check=False)
    return (process.returncode, process.stdout, process.stderr)


def decode(result):
    return json.loads(result[1])


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ("main", "r1", "old", "new"):
        ap.add_argument(f"--{name}-exe", type=Path, required=True)
    ap.add_argument("--case-dir", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--limit", type=int, help="smoke test only; full census omits this option")
    args = ap.parse_args()
    assert 1 <= args.workers <= 4
    args.case_dir.mkdir(parents=True, exist_ok=True)
    old_rows = load("c3-r2-members.json") + load("c3-r2-extra-members.json")
    old_classes = {(r["profile"], r["source_sha256"]): r["class"] for r in old_rows}
    assert len(old_classes) == 1207
    all_pairs = {}
    mode_rows = Counter()
    for mode in ("corpus", "b", "varied"):
        for row_id, profile, source in universe(mode):
            all_pairs.setdefault((profile, source), []).append((mode, row_id))
            mode_rows[mode] += 1
    assert dict(mode_rows) == {"corpus": 151188, "b": 18000, "varied": 60100}
    counters = Counter()
    changed = []
    violations = []

    def compare(item):
        (profile, source), ids = item
        key = (profile, sha(source.encode("utf-8")))
        case = args.case_dir / f"census-{threading.get_ident()}.n"
        old = run(args.old_exe, source, profile, case)
        new = run(args.new_exe, source, profile, case)
        if old == new:
            return key, ids, None
        main_result = run(args.main_exe, source, profile, case)
        r1 = run(args.r1_exe, source, profile, case)
        try:
            old_json, new_json, main_json, r1_json = map(decode, (old, new, main_result, r1))
        except ValueError:
            return key, ids, {"source": source, "issue": "invalid json",
                              "exits": [x[0] for x in (old, new, main_result, r1)]}
        old_sites, new_sites, main_sites = map(sites, (old_json, new_json, main_json))
        old_records, new_records, main_records = map(records, (old_json, new_json, main_json))
        return key, ids, {"source": source, "old_class": old_classes.get(key),
                          "old_exit": old[0], "new_exit": new[0], "main_exit": main_result[0],
                          "old_to_new_removed": list((old_sites - new_sites).elements()),
                          "old_to_new_added": list((new_sites - old_sites).elements()),
                          "main_to_new_removed": list((main_sites - new_sites).elements()),
                          "main_to_new_added": list((new_sites - main_sites).elements()),
                          "main_to_new_record_added": list((new_records - main_records).elements()),
                          "main_to_new_record_removed": list((main_records - new_records).elements()),
                          "main_equals_r1": main_result == r1,
                          "new_equals_main": new == main_result,
                          "new_equals_r1": new == r1,
                          "old_equals_main": old == main_result,
                          "old_equals_r1": old == r1,
                          "outcome_unchanged": old_json["outcome"] == new_json["outcome"]}

    items = list(all_pairs.items())
    if args.limit is not None:
        items = items[:args.limit]
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        for start in range(0, len(items), 1000):
            for key, ids, delta in pool.map(compare, items[start:start + 1000]):
                counters["checked_unique_pairs"] += 1
                if delta is None:
                    if key in old_classes:
                        counters[old_classes[key]] += 1
                    continue
                counters["old_to_new_deltas"] += 1
                delta.update(profile=key[0], source_sha256=key[1], ids=ids)
                changed.append(delta)
                if delta.get("issue"):
                    violations.append(delta)
                    continue
                if not delta["new_equals_main"]:
                    if key not in old_classes:
                        violations.append({"key": key, "issue": "new change outside old census", "delta": delta})
                    else:
                        counters[old_classes[key]] += 1
                if delta["main_to_new_added"] or delta["main_to_new_record_added"]:
                    violations.append({"key": key, "issue": "new diagnosis", "delta": delta})
                if delta["main_to_new_removed"] and key not in old_classes:
                    violations.append({"key": key, "issue": "unclassified removal", "delta": delta})
            if counters["checked_unique_pairs"] % 10_000 < 1000:
                print(counters["checked_unique_pairs"], "/", len(items), dict(counters), flush=True)
    counts = {"G1": counters["G1_SHARED_CONSTRUCTOR_RESERVATION"],
              "H1": counters["H1_C2_INHERITED_E0103_REMOVAL"]}
    report = {"schema": "i07c-c3-r2-r37-census-v1", "complete": args.limit is None,
              "unique_pairs": len(items),
              "mode_rows": dict(mode_rows), "sha256": {name: sha(getattr(args, f"{name}_exe").read_bytes())
                                                for name in ("main", "r1", "old", "new")},
              "counts": dict(counters), "new_unique_changes": sum(counts.values()),
              "new_unique_classes": counts, "violations": violations,
              "deltas": changed}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("unique", len(items), "new", sum(counts.values()), counts,
          "violations", len(violations), flush=True)
    if violations:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
