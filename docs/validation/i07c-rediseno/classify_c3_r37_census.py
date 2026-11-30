#!/usr/bin/env python3
"""Check final C3 R2 census classes by code, primary span and full output."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

from c3_r37_census import run, sites, records
from c2_perf_identity import universe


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
    for name in ("main", "r1", "old", "candidate"):
        ap.add_argument(f"--{name}-exe", type=Path, required=True)
    ap.add_argument("--case", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    args = ap.parse_args()
    census = load(args.census)
    assert census["complete"] and census["unique_pairs"] == 214061
    assert not census["violations"]
    assert census["sha256"]["old"] == sha(args.old_exe.read_bytes())
    assert census["sha256"]["new"] == sha(args.candidate_exe.read_bytes())
    old = load(HERE / "c3-r2-members.json") + load(HERE / "c3-r2-extra-members.json")
    prior = {}
    for row in old:
        key = (row["profile"], row["source_sha256"])
        assert key not in prior or prior[key] == row["class"]
        prior[key] = row["class"]
    assert len(prior) == 1207
    # The committed 1,207-member table predates r36. Its binary had already
    # reverted 66 G1 members to main. Recover the live r36 universe by running
    # those members; counting every old table row would inflate final G1.
    sources = {}
    for mode in ("corpus", "b", "varied"):
        for _, profile, source in universe(mode):
            key = (profile, sha(source.encode("utf-8")))
            if key in prior:
                sources[key] = source
    assert len(sources) == len(prior)
    baseline_classes = Counter()
    final_classes = Counter()
    failures = []
    changes = []
    observed_deltas = set()
    for key, source in sources.items():
        outputs = {name: run(exe, source, key[0], args.case)
                   for name, exe in (("main", args.main_exe),
                                     ("r1", args.r1_exe),
                                     ("old", args.old_exe),
                                     ("candidate", args.candidate_exe))}
        try:
            decoded = {name: json.loads(out[1]) for name, out in outputs.items()}
        except ValueError:
            failures.append([key, "invalid JSON"])
            continue
        base = outputs["main"]
        prior_binary = outputs["old"]
        final = outputs["candidate"]
        before = decoded["main"]
        after = decoded["candidate"]
        if prior_binary != base:
            baseline_classes[prior[key]] += 1
        if final != base:
            final_classes[prior[key]] += 1
        if prior_binary != final:
            observed_deltas.add(key)
        before_fields = {k: v for k, v in before.items() if k != "diagnostics"}
        after_fields = {k: v for k, v in after.items() if k != "diagnostics"}
        if base[0] != final[0] or base[2] != final[2] or before_fields != after_fields:
            failures.append([key, "non-diagnostic delta"])
        if records(after) - records(before):
            failures.append([key, "new diagnostic record"])
        removed = sites(before) - sites(after)
        added = sites(after) - sites(before)
        if added:
            failures.append([key, "new code/span", list(added.elements())])
        actual_class = prior[key]
        if final != base:
            code = "NX-E1303" if actual_class == G1 else "NX-E0103"
            if not removed or any(item[0] != code for item in removed):
                failures.append([key, "wrong removed code", list(removed.elements())])
            if actual_class == G1 and outputs["r1"] != base:
                failures.append([key, "G1 R1/main divergence"])
            if actual_class == H1 and outputs["r1"] != final:
                failures.append([key, "H1 candidate/R1 divergence"])
        if prior_binary != final:
            changes.append({"profile": key[0], "source_sha256": key[1],
                            "class": actual_class, "reverted_to_main": base == final,
                            "removed_code_spans": list(removed.elements())})
    reported_deltas = {(row["profile"], row["source_sha256"]) for row in census["deltas"]}
    if observed_deltas != reported_deltas:
        failures.append(["census delta set mismatch", len(observed_deltas), len(reported_deltas)])
    if dict(baseline_classes) != {G1: 1046, H1: 95}:
        failures.append(["r36 baseline count", dict(baseline_classes)])
    if final_classes[H1] != 95:
        failures.append(["H1 changed", final_classes[H1]])
    report = {"schema": "i07c-c3-r37-code-span-classifier-v1",
              "census_sha256": sha(args.census.read_bytes()),
              "candidate_sha256": sha(args.candidate_exe.read_bytes()),
              "prior_table_classes": len(prior), "r36_classes": dict(baseline_classes),
              "new_classes": dict(final_classes),
              "new_unique_changes": sum(final_classes.values()),
              "deltas_replayed": len(changes),
              "raw_provisional_classes": census["new_unique_classes"],
              "failures": failures, "changes": changes}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("r36", dict(baseline_classes), "R2", dict(final_classes),
          "replayed", len(changes), "failures", len(failures))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
