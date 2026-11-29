#!/usr/bin/env python3
"""Inventory every C2/P2a output difference in the 20 frozen corpora.

The inventory is an iteration subset, not the complete candidate gate.
"""

import argparse
import collections
import concurrent.futures
import hashlib
import json
import threading
from pathlib import Path

import candidate_gate as gate
from audit_families import source
from verify_corpora import FILE

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("main", "c2", "p2", "case", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    if not 1 <= args.workers <= 4:
        parser.error("workers must be 1..4")
    definitions = json.loads((HERE / "r7-frozen-batteries.json").read_text(
        encoding="utf-8"))["corpora"]
    unique = collections.defaultdict(list)
    rows = 0
    for entry in definitions:
        corpus = HERE / FILE[entry["id"].split("@")[0]]
        assert gate.sha(corpus) == entry["sha256"]
        data = json.loads(corpus.read_text(encoding="utf-8"))
        data = data["progs"] if isinstance(data, dict) else data
        assert len(data) == entry["rows"]
        for index, item in enumerate(data):
            unique[entry["profile"], source(item)].append(f"{entry['id']}:{index}")
        rows += len(data)

    def compare(task):
        (profile, src), locations = task
        case = args.case.with_name(f"{args.case.stem}-{threading.get_ident()}.nx")
        c2 = gate.execute(args.c2, src, profile, case)
        p2 = gate.execute(args.p2, src, profile, case)
        if c2 == p2:
            return None
        main_out = gate.execute(args.main, src, profile, case)
        derived = gate.oracle.derive(src)
        return {"profile": profile, "source": src, "source_sha256":
                hashlib.sha256(src.encode("ascii")).hexdigest(),
                "rows": locations, "c2_class": gate.classify(main_out, c2, derived),
                "p2_class": gate.classify(main_out, p2, derived),
                "c2": gate.signature(c2), "p2": gate.signature(p2)}

    changed = []
    tasks = list(unique.items())
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        for index, result in enumerate(pool.map(compare, tasks), 1):
            if result is not None:
                changed.append(result)
            if index % 10000 == 0:
                print(f"unique={index}/{len(tasks)} changed={len(changed)}", flush=True)
    report = {"schema": "i07c-c3-full-delta-v1", "complete": True,
              "corpora": len(definitions), "rows": rows, "unique_profile_sources": len(tasks),
              "binaries": {name: gate.sha(getattr(args, name)) for name in ("main", "c2", "p2")},
              "changed_unique": len(changed), "changed_rows": sum(len(item["rows"]) for item in changed),
              "changed": changed}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(f"complete rows={rows} changed_unique={len(changed)} changed_rows={report['changed_rows']}")


if __name__ == "__main__":
    main()
