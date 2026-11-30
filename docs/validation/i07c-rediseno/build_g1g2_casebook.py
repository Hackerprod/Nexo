#!/usr/bin/env python3
"""Freeze the stratified G1/G2 derivation inputs without using trial output as oracle."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "scripts"))
from i07c_rd_oracle import derive  # noqa: E402


def sites(signature):
    diagnostics = signature.get("diagnosticos", signature.get("diagnostics"))
    return Counter((item["code"], tuple(item["primary"])) for item in diagnostics)


def packed(counter):
    return [[code, list(span)] for code, span in sorted(counter.elements())]


classified = json.loads((HERE / "c3-g1g2-oracle-reclassification.json").read_text())
rejected = classified["reports"]["rejected"]["cases"]
ablation = classified["reports"]["no-replay"]["cases"]
adjudication = json.loads((HERE / "ifjoinrecord-r2-v2-adjudication.json").read_text())
extra = json.loads((HERE / "c3-r2-extra-members.json").read_text())
universe = adjudication["rows"] + [row for row in extra
                                     if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION"]
by_key = {(tuple(row["rows"]), row["source_sha256"]): row for row in universe}


def source_row(entry):
    return by_key[(tuple(entry["rows"]), entry["source_sha256"])]


def unique_shortest(predicate, count):
    ordered = sorted((entry for entry in rejected if predicate(entry)),
                     key=lambda entry: (len(source_row(entry)["source"]), entry["rows"]))
    selected = []
    seen = set()
    for entry in ordered:
        if entry["source_sha256"] not in seen:
            seen.add(entry["source_sha256"])
            selected.append(entry)
            if len(selected) == count:
                break
    assert len(selected) == count
    return selected


selected = (
    [("both", entry) for entry in unique_shortest(
        lambda entry: entry.get("loss") and entry.get("false_add"), 18)]
    + [("loss_only", entry) for entry in unique_shortest(
        lambda entry: entry.get("loss") and not entry.get("false_add"), 6)]
    + [("false_only", entry) for entry in unique_shortest(
        lambda entry: entry.get("false_add") and not entry.get("loss"), 6)]
)
assert len({entry["source_sha256"] for _, entry in selected}) == 30


def card(entry, category):
    row = source_row(entry)
    source = row["source"]
    assert hashlib.sha256(source.encode()).hexdigest() == entry["source_sha256"]
    derived = derive(source)
    assert not derived.get("unmodeled") and not derived.get("error")
    expected = sites(row["oracle"])
    assert sites(derived) == expected
    return {"category": category, "rows": row["rows"], "source_sha256": entry["source_sha256"],
            "source": source, "profile": row["profile"], "oracle_sites": packed(expected),
            "oracle_diagnostics": derived["diagnostics"],
            "oracle_notes": derived["notes"],
            "main_r1_sites": packed(sites(row.get("before", row.get("r1")))),
            "trial_classification": {key: entry.get(key, []) for key in
                                     ("loss", "false_add", "improper_withdrawal", "improvement")}}


direct = json.loads((HERE / "c3-r2-r38-counterparts.json").read_text())
direct_cards = []
for case in direct["cases"]:
    expected = derive(case["source"])
    assert not expected.get("unmodeled") and not expected.get("error")
    direct_cards.append({"id": case["id"], "source": case["source"],
                         "source_sha256": hashlib.sha256(case["source"].encode()).hexdigest(),
                         "oracle_sites": packed(sites(expected)),
                         "oracle_diagnostics": expected["diagnostics"],
                         "oracle_notes": expected["notes"]})

output = {"schema": "i07c-g1g2-derivation-inputs-v1",
          "selection": "30 distinct source SHA: 18 loss+false, 6 loss-only, 6 false-only shortest",
          "hard_sample": [card(entry, category) for category, entry in selected],
          "ablation": [card(entry, "ablation") for entry in ablation],
          "direct": direct_cards}
(HERE / "c3-g1g2-derivation-inputs.json").write_text(
    json.dumps(output, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print({key: len(output[key]) for key in ("hard_sample", "ablation", "direct")})
