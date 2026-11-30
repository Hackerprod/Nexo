#!/usr/bin/env python3
"""Reclassify the two frozen G1/G2 trials against the frozen ADR oracle."""

from collections import Counter
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def sites(signature):
    return Counter((diagnostic["code"], tuple(diagnostic["primary"]))
                   for diagnostic in signature["diagnosticos"])


def unpack(values):
    return Counter((code, tuple(span)) for code, span in values)


def packed(values):
    return [[code, list(span)] for (code, span) in sorted(values.elements())]


adjudication = json.loads((HERE / "ifjoinrecord-r2-v2-adjudication.json").read_text())
extra = json.loads((HERE / "c3-r2-extra-members.json").read_text())
universe = adjudication["rows"] + [row for row in extra
                                     if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION"]
assert len(universe) == 852
assert all(sites(row["main"]) == sites(row["r1"]) for row in universe if "main" in row)
by_key = {(tuple(row["rows"]), row["source_sha256"]): row for row in universe}
assert len(by_key) == 852

reports = {}
for name in ("rejected", "no-replay"):
    trial = json.loads((HERE / f"c3-g1g2-{name}-audit.json").read_text())
    counts = Counter()
    cases = []
    for failure in trial["audit"]["failures"]:
        key = (tuple(failure["rows"]), failure["source_sha256"])
        row = by_key[key]
        before = sites(row.get("before", row.get("r1")))
        oracle = sites(row["oracle"])
        main = sites(row.get("main", row.get("before", row.get("r1"))))
        removed = unpack(failure["removed_required_sites"])
        added = unpack(failure["added_sites"])
        loss = removed & before & oracle
        withdrawal = removed & main & oracle
        false_add = added - oracle
        improvement = added & oracle
        residual = (oracle - before) - improvement
        assert loss == removed
        assert false_add + improvement == added
        assert not (improvement & before)
        classified = {"loss": loss, "false_add": false_add,
                      "improper_withdrawal": withdrawal,
                      "improvement": improvement, "residual_inconsistency": residual}
        for label, value in classified.items():
            counts[label] += sum(value.values())
            if value:
                counts[f"rows_{label}"] += 1
        cases.append({"rows": failure["rows"], "source_sha256": failure["source_sha256"],
                      **{label: packed(value) for label, value in classified.items() if value}})
    reports[name] = {"binary_sha256": trial["binary_sha256"],
                     "old_difference_rows": len(cases), "counts": dict(counts),
                     "hard_rows": sum(bool(case.get("loss") or case.get("false_add") or
                                           case.get("improper_withdrawal")) for case in cases),
                     "improvement_only_rows": sum(bool(case.get("improvement")) and
                                                   not (case.get("loss") or case.get("false_add"))
                                                   for case in cases),
                     "cases": cases}

output = {"schema": "i07c-g1g2-oracle-reclassification-v1",
          "basis": "852 frozen sources; sites are (code, primary span) multisets",
          "reports": reports}
(HERE / "c3-g1g2-oracle-reclassification.json").write_text(
    json.dumps(output, ensure_ascii=False, indent=2) + "\n")
for name, report in reports.items():
    print(name, report["old_difference_rows"], report["counts"])
