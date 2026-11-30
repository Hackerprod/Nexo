#!/usr/bin/env python3
"""Close main→R2 difference counts across frozen corpus, b and varied."""

from collections import Counter
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    corpus = load("c3-r2-full-diff-d22.json")
    main_corpus = load("c3-r2-corpus-main-diff.json")
    original = load("c3-r2-members.json")
    extra = load("c3-r2-extra-members.json")
    reports = {mode: load(f"c3-r2-{mode}-main-diff.json") for mode in ("b", "varied")}
    assert corpus["complete"] and len(corpus["failures"]) == len(original) == 1022
    assert main_corpus["complete"] and main_corpus["rows"] == corpus["rows"]
    assert main_corpus["unique_pairs"] == corpus["unique_pairs"]
    assert {tuple(row["rows"]): row["source_sha256"] for row in main_corpus["failures"]} == {
        tuple(row["rows"]): row["source_sha256"] for row in corpus["failures"]}
    assert {tuple(row["rows"]) for row in corpus["failures"]} == {tuple(row["rows"]) for row in original}
    assert all(row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION" for row in original)
    assert all(report["complete"] for report in reports.values())
    assert len({report["baseline_sha256"] for report in reports.values()}) == 1
    assert len({report["candidate_sha256"] for report in reports.values()}) == 1
    assert main_corpus["baseline_sha256"] == reports["b"]["baseline_sha256"]
    assert main_corpus["candidate_sha256"] == reports["b"]["candidate_sha256"]
    assert corpus["candidate_sha256"] == reports["b"]["candidate_sha256"]
    assert all(row["main"] == row["before"] for row in original)
    assert len(extra) == sum(len(report["failures"]) for report in reports.values())
    for mode, report in reports.items():
        assert {tuple(row["rows"]) for row in report["failures"]} == {
            tuple(row["rows"]) for row in extra if row["mode"] == mode}
    assert all(not row["class"].startswith("DEFECT") and not row["issue"]
               and not row["A"] for row in extra)
    frozen = load("r7-frozen-batteries.json")["corpora"]
    subcorpora = {}
    for entry in frozen:
        name = entry["id"]
        changed = [row for row in original if any(ident.startswith(name + ":")
                   for ident in row["rows"])]
        subcorpora[name] = {"rows": entry["rows"], "profile": entry["profile"],
                            "changed_pairs": len(changed),
                            "changed_rows": sum(sum(ident.startswith(name + ":")
                                                    for ident in row["rows"]) for row in changed)}
    assert sum(item["rows"] for item in subcorpora.values()) == corpus["rows"] == 151188
    assert sum(item["changed_rows"] for item in subcorpora.values()) == sum(
        len(row["rows"]) for row in original) == 1025
    classes = Counter(row["class"] for row in original + extra)
    unique = {(row["profile"], row["source_sha256"]) for row in original + extra}
    overlap = len(original) + len(extra) - len(unique)
    unique_classes = Counter({(row["profile"], row["source_sha256"]): row["class"]
                              for row in original + extra}.values())
    report = {"schema": "i07c-c3-r2-main-census-v2",
              "main_sha256": main_corpus["baseline_sha256"],
              "corpus_r1_sha256": corpus["baseline_sha256"],
              "r2_sha256": corpus["candidate_sha256"],
              "mode_counts": {
                  "corpus": {"rows": main_corpus["rows"], "unique_pairs": main_corpus["unique_pairs"],
                             "changed_pairs": len(main_corpus["failures"]),
                             "changed_rows": sum(len(row["rows"]) for row in main_corpus["failures"])},
                  **{mode: {"rows": item["rows"], "unique_pairs": item["unique_pairs"],
                            "changed_pairs": len(item["failures"]),
                            "changed_rows": sum(len(row["rows"]) for row in item["failures"])}
                     for mode, item in reports.items()},
              },
              "frozen_subcorpora": subcorpora,
              "class_counts_by_mode_entry": dict(classes),
              "unique_class_counts": dict(unique_classes),
              "changed_pairs": len(unique),
              "cross_mode_duplicate_pairs": overlap,
              "changed_row_entries": 1025 + sum(len(row["rows"]) for row in extra),
              "unclassified": 0,
              "evidence_sha256": {
                  name: sha(HERE / name) for name in (
                      "c3-r2-full-diff-d22.json", "c3-r2-corpus-main-diff.json",
                      "c3-r2-members.json",
                      "c3-r2-b-main-diff.json", "c3-r2-varied-main-diff.json",
                      "c3-r2-extra-members.json")}}
    (HERE / "c3-r2-main-census.json").write_text(json.dumps(report, indent=2) + "\n",
                                                    encoding="utf-8")
    print(json.dumps({"changed_pairs": report["changed_pairs"],
                      "unique_class_counts": report["unique_class_counts"],
                      "unclassified": report["unclassified"]}))


if __name__ == "__main__":
    main()
