#!/usr/bin/env python3
"""Check final C3 R2 census classes by code, primary span and full output."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

from c3_r37_census import run, sites, records


HERE = Path(__file__).resolve().parent
G1 = "G1_SHARED_CONSTRUCTOR_RESERVATION"
H1 = "H1_C2_INHERITED_E0103_REMOVAL"


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--census", type=Path, required=True)
    for name in ("main", "r1", "candidate"):
        ap.add_argument(f"--{name}-exe", type=Path, required=True)
    ap.add_argument("--case", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    args = ap.parse_args()
    census = load(args.census)
    assert census["complete"] and census["unique_pairs"] == 214061
    assert not census["violations"]
    assert census["sha256"]["new"] == sha(args.candidate_exe.read_bytes())
    old = load(HERE / "c3-r2-members.json") + load(HERE / "c3-r2-extra-members.json")
    prior = {}
    for row in old:
        key = (row["profile"], row["source_sha256"])
        assert key not in prior or prior[key] == row["class"]
        prior[key] = row["class"]
    assert len(prior) == 1207
    survivors = dict(prior)
    failures = []
    changes = []
    for delta in census["deltas"]:
        key = (delta["profile"], delta["source_sha256"])
        if key not in prior:
            failures.append([key, "outside prior census"])
            continue
        source = delta["source"]
        assert sha(source.encode("utf-8")) == key[1]
        outputs = {name: run(exe, source, key[0], args.case)
                   for name, exe in (("main", args.main_exe),
                                     ("r1", args.r1_exe),
                                     ("candidate", args.candidate_exe))}
        try:
            decoded = {name: json.loads(out[1]) for name, out in outputs.items()}
        except ValueError:
            failures.append([key, "invalid JSON"])
            continue
        base = outputs["main"]
        final = outputs["candidate"]
        before = decoded["main"]
        after = decoded["candidate"]
        unchanged_fields = lambda item: {k: v for k, v in item.items() if k != "diagnostics"}
        if base[0] != final[0] or base[2] != final[2] or unchanged_fields(before) != unchanged_fields(after):
            failures.append([key, "non-diagnostic delta"])
        if records(after) - records(before):
            failures.append([key, "new diagnostic record"])
        removed = sites(before) - sites(after)
        added = sites(after) - sites(before)
        if added:
            failures.append([key, "new code/span", list(added.elements())])
        actual_class = prior[key]
        if base == final:
            survivors.pop(key)
            if removed:
                failures.append([key, "removed class has remaining site delta"])
        else:
            code = "NX-E1303" if actual_class == G1 else "NX-E0103"
            if any(item[0] != code for item in removed):
                failures.append([key, "wrong removed code", list(removed.elements())])
            if actual_class == G1 and outputs["r1"] != base:
                failures.append([key, "G1 R1/main divergence"])
            if actual_class == H1 and outputs["r1"] != final:
                failures.append([key, "H1 candidate/R1 divergence"])
        changes.append({"profile": key[0], "source_sha256": key[1],
                        "class": actual_class, "reverted_to_main": base == final,
                        "removed_code_spans": list(removed.elements())})
    counts = Counter(survivors.values())
    if dict(counts) != {G1: census["new_unique_classes"]["G1"],
                        H1: census["new_unique_classes"]["H1"]}:
        failures.append(["class counts mismatch", dict(counts), census["new_unique_classes"]])
    report = {"schema": "i07c-c3-r37-code-span-classifier-v1",
              "census_sha256": sha(args.census.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "old_classes": len(prior), "new_classes": dict(counts),
              "new_unique_changes": len(survivors), "deltas_replayed": len(changes),
              "failures": failures, "changes": changes}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("classes", dict(counts), "replayed", len(changes), "failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
