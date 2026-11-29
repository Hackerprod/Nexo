#!/usr/bin/env python3
"""Recheck every frozen corpus row changed by P2a against a new candidate.

This is an iteration subset; it cannot replace the complete 20-corpus gate.
"""

import argparse
import collections
import hashlib
import json
import threading
import concurrent.futures
from pathlib import Path

import candidate_gate as gate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("inventory", "main", "c2", "candidate", "case", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    if not 1 <= args.workers <= 4:
        parser.error("workers must be 1..4")
    inventory = json.loads(args.inventory.read_text(encoding="utf-8"))
    assert inventory["complete"] and inventory["corpora"] == 20
    assert inventory["rows"] == 151188
    assert inventory["binaries"]["main"] == gate.sha(args.main)
    assert inventory["binaries"]["c2"] == gate.sha(args.c2)

    def check(row):
        src = row["source"]
        assert hashlib.sha256(src.encode("ascii")).hexdigest() == row["source_sha256"]
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.nx")
        c2 = gate.execute(args.c2, src, row["profile"], case)
        candidate = gate.execute(args.candidate, src, row["profile"], case)
        main_out = gate.execute(args.main, src, row["profile"], case)
        derived = gate.oracle.derive(src)
        return {"rows": row["rows"], "source_sha256": row["source_sha256"],
                "class": gate.classify(main_out, candidate, derived),
                "c2_class": gate.classify(main_out, c2, derived),
                "equal_c2": candidate == c2,
                "candidate": gate.signature(candidate)}

    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        checked = list(pool.map(check, inventory["changed"]))
    counts = collections.Counter()
    failures = []
    for row in checked:
        counts[row["class"]] += len(row["rows"])
        if row["class"] in ("A", "D", "A-unmodeled", "H-divergent"):
            failures.extend(row["rows"])
        if row["c2_class"] == "B" and row["class"] == "C":
            failures.extend(row["rows"])
    report = {"schema": "i07c-c3-delta-subset-v1", "complete_inventory": True,
              "inventory_sha256": gate.sha(args.inventory),
              "candidate_sha256": gate.sha(args.candidate),
              "changed_unique": len(checked), "counts_by_row": dict(sorted(counts.items())),
              "failures": failures, "checked": checked}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"subset={len(checked)} failures={len(failures)} classes={dict(counts)}")
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
