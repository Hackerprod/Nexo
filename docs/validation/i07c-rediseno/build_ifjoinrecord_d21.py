#!/usr/bin/env python3
"""Freeze D21's complete 103-row, per-commit expected-output contract.

D6 comes from the previously reviewed r13 oracle derivation. D18 uses the
same isolated-if oracle and B r32/r33's explicit match-arm derivations.
This script never invokes the product binary.
"""

import argparse
import hashlib
import json
from pathlib import Path

import build_r13_d6 as d6_builder

HERE = Path(__file__).resolve().parent
MAIN = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
D6 = {row["index"]: row for row in json.loads(
    (HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]}
D18 = {58, 60, 66, 70, 73, 75, 80, 81}
R2 = {5, 37}
G3 = (set(D6) - {67}) | D18
G3 -= R2
assert len(G3) == 20


def extra(code, span, expected, found, expected_site, found_site,
          subcause=None):
    return {"code": code, "subcause": subcause, "primary": span,
            "expected_type": expected, "found_type": found,
            "relations": [{"role": "expected_type", "span": expected_site},
                          {"role": "found_type", "span": found_site}]}


def expected_d18(index, source):
    first_source = d6_builder.standalone_arm(source)
    first = d6_builder.oracle.derive(first_source)
    assert not any(first.get(key) for key in ("error", "unmodeled", "no_fijado", "d_optional")), (index, first)
    mapped = d6_builder.map_arm_diagnostics(source, first_source,
                                             first["diagnostics"])
    diagnostics = [d6_builder.derived_match_signature(item) for item in mapped]
    if index == 80:
        # B r32 §1: the Some arm has already constrained the shared r
        # component when the None arm's [q,r] is checked. An isolated
        # `let b0=[q,r]` lacks that constraint and cannot be used as oracle.
        diagnostics.append(extra("NX-E0102", [241, 242],
                                 "Array<Array<I64>>",
                                 "Array<Array<Array<I64>>>",
                                 [239, 240], [241, 242], "type_mismatch"))
    if index == 81:
        # B r32 §1: s is A² from [ar], q is A¹ from q=ar.
        diagnostics.append(extra("NX-E0102", [218, 219],
                                 "Array<Array<I64>>", "Array<I64>",
                                 [216, 217], [218, 219], "type_mismatch"))
    if index == 58:
        diagnostics.append(extra("NX-E1303", [222, 225], "I64",
                                 "Array<Array<Array<Array<I64>>>>",
                                 [164, 165], [222, 225]))
    if index == 70:
        diagnostics.append(extra("NX-E1303", [225, 227],
                                 "Array<Array<Array<Array<I64>>>>",
                                 "Array<I64>", [186, 191], [225, 227]))
    diagnostics.sort(key=lambda item: (item["primary"][0],
                                        item["primary"][1], item["code"]))
    compact = [(item["code"], item["primary"][0]) for item in diagnostics]
    target = {
        58: [("NX-E1303", 171), ("NX-E1303", 194), ("NX-E1303", 222)],
        60: [("NX-E1303", 196), ("NX-E0102", 239)],
        66: [("NX-E0102", 126), ("NX-E1303", 196), ("NX-E1303", 219)],
        70: [("NX-E1303", 197), ("NX-E1303", 206), ("NX-E1303", 225)],
        73: [("NX-E1303", 175)],
        75: [("NX-E1303", 171), ("NX-E1303", 183), ("NX-E0102", 224)],
        80: [("NX-E1303", 210), ("NX-E0102", 241), ("NX-E0102", 257)],
        81: [("NX-E0103", 102), ("NX-E1303", 195), ("NX-E0102", 218)],
    }[index]
    assert compact == target, (index, compact, target)
    return {"outcome": "rejected", "diagnosticos": diagnostics}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    assert len(MAIN) == 103 and len(D6) == 15 and 67 in D6
    rows = []
    for index, row in enumerate(MAIN):
        assert hashlib.sha256(row["source"].encode("ascii")).hexdigest() == row["source_sha256"]
        before = row["expected_main"]
        if index in D18:
            after = expected_d18(index, row["source"])
            decision = "D18-D21"
        elif index in D6 and index != 67:
            after = D6[index]["proposed_r6_full_match"]
            assert D6[index]["expected_main"] == before
            decision = "D6"
        else:
            after = before
            decision = "D9-main" if index == 67 else "main"
        stage = "R2" if index in R2 else "G3" if index in G3 else "none"
        assert (before != after) == (stage != "none"), index
        rows.append({"index": index, "id": row["id"], "source": row["source"],
                     "source_sha256": row["source_sha256"], "profile": row["profile"],
                     "decision": decision, "delta_commit": stage,
                     "R1": before, "R2": after if stage == "R2" else before,
                     "D5": after if stage == "R2" else before,
                     "G3": after, "G4": after})
    output = {"schema": "i07c-ifjoinrecord-d21-per-commit-v1",
              "base_commit": "b86feebbbe35c5f05d897880b112822feed68fdb",
              "authority": "D21; B r32 section 1; B r33 P1-P2; r13 D6",
              "counts": {"D6": 14, "D18-D21": 8, "D9-main": 1,
                         "main": 80, "R2_changes": 2, "G3_changes": 20},
              "rows": rows}
    path = HERE / "ifjoinrecord-d21-per-commit.json"
    rendered = json.dumps(output, ensure_ascii=True, indent=2) + "\n"
    if args.write:
        path.write_text(rendered, encoding="utf-8")
    else:
        assert path.read_text(encoding="utf-8") == rendered, path
    print("D21: 103 rows; R2=2 changes, D5=0, G3=20, G4=0; 81 exact main")


if __name__ == "__main__":
    main()
