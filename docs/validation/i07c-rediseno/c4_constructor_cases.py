"""Frozen, source-level discriminators for the nine C4 ConstructorDuty rows."""

import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
DIRECTED = {row["id"]: row for row in json.loads((HERE / "r8-directed74.json").read_text(encoding="utf-8"))["rows"]}
MATRIX = {row["id"]: row for row in json.loads((HERE / "r8-matrix45.json").read_text(encoding="utf-8"))["rows"]}
FAMILIES = {
    "M2": ("M2_partial_witness_chain", DIRECTED, [
        ("condition_bool", "if 1 then true", "if p then true"),
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("q_bool", "var q=[]", "var q=[true]"),
        ("no_projection", "q[0] else q", "q else q"),
        ("shape_i64", "[[true]]", "[[1]]"),
        ("outer_false", "let p=true", "let p=false"),
        ("late_q", ");}", ");q=[1];}"),
    ]),
    "RS1": ("RS1_condition_contaminated", DIRECTED, [
        ("condition_bool", "if 1 then true", "if true then true"),
        ("condition_other_int", "if 1 then true", "if 2 then true"),
        ("outer_false", "if true then (if", "if false then (if"),
        ("outer_bool", "else 2", "else false"),
        ("inner_int", "then true else false", "then 1 else false"),
        ("both_inner_int", "then true else false", "then 1 else 2"),
        ("outer_int", "else 2", "else 3"),
    ]),
    "W1": ("W1_atomic_compound", DIRECTED, [
        ("condition_bool", "if 1 then aar", "if p then aar"),
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("s_concrete", "var s=[]", "var s=[1]"),
        ("aar_bool", "let aar=[[1]]", "let aar=[[true]]"),
        ("no_late_q", ";q=aar;}", ";}"),
        ("outer_false", "let p=true", "let p=false"),
    ]),
    "W1a": ("W1a_without_later_assignment", DIRECTED, [
        ("condition_bool", "if 1 then aar", "if p then aar"),
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("s_concrete", "var s=[]", "var s=[1]"),
        ("aar_bool", "let aar=[[1]]", "let aar=[[true]]"),
        ("late_q", ");}", ");q=aar;}"),
        ("outer_false", "let p=true", "let p=false"),
    ]),
    "SB": ("SB_equivalent", DIRECTED, [
        ("condition_bool", "if ar then r", "if p then r"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("s_concrete", "var s=[]", "var s=[1]"),
        ("ar_bool", "let ar=[1]", "let ar=[true]"),
        ("outer_false", "let p=true", "let p=false"),
        ("late_s", ");}", ");s=[1];}"),
        ("swap_inner", "then r else ar", "then ar else r"),
    ]),
    "W2": ("W2_no_retroactive_context", DIRECTED, [
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("no_first_projection", "[r[0],", "[r,"),
        ("no_second_projection", "q[0] else", "q else"),
        ("outer_false", "let p=true", "let p=false"),
        ("aar_bool", "let aar=[[1]]", "let aar=[[true]]"),
        ("late_r", "];}", "];r=[1];}"),
    ]),
    "atomic_78": ("atomic_78", DIRECTED, [
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("q_i64", "q=[[true]]", "q=[[1]]"),
        ("no_late_r", ";r=[];}", ";}"),
        ("no_pair", "[r,q];", ""),
        ("inner_false", "if true then true", "if false then true"),
        ("late_r_concrete", "r=[];}", "r=[1];}"),
    ]),
    "W0": ("W0", MATRIX, [
        ("q_concrete", "var q=[]", "var q=[1]"),
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("q_i64", "q=[[1<2]]", "q=[[1]]"),
        ("no_print", "Print([r,q]);", ""),
        ("no_late_r", ";r=[];}", ";}"),
        ("inner_false", "if true then true", "if false then true"),
        ("late_r_concrete", "r=[];}", "r=[1];}"),
    ]),
    "F06": ("F06", MATRIX, [
        ("r_concrete", "var r=[]", "var r=[1]"),
        ("ar_bool", "let ar=[1]", "let ar=[true]"),
        ("no_projection", "r[1] else", "r else"),
        ("index_zero", "r[1] else", "r[0] else"),
        ("inner_true", "if false then r", "if true then r"),
        ("no_late_r", ";r=[3];}", ";}"),
        ("late_bool", "r=[3];}", "r=[true];}"),
    ]),
}


def cases():
    rows = []
    for family, (identifier, table, variants) in FAMILIES.items():
        base = table[identifier]
        source = base["source"]
        changes = [("base", None, None),
                   ("pad_i64", "fn Main(){", "fn Main(){let pad=0;"),
                   ("pad_bool", "fn Main(){", "fn Main(){let pad=true;")] + variants
        assert len(changes) == 10, family
        for index, (label, old, new) in enumerate(changes):
            if old is None:
                changed = source
            else:
                assert source.count(old) >= 1, (family, label, old)
                changed = source.replace(old, new, 1)
            assert changed not in [row["source"] for row in rows if row["family"] == family]
            rows.append({"id": f"{family}-{index}", "family": family, "variant": label,
                         "profile": base["profile"], "source": changed,
                         "source_sha256": hashlib.sha256(changed.encode("ascii")).hexdigest()})
    assert len(rows) == 90
    return rows


if __name__ == "__main__":
    target = HERE / "c4-constructor-cases.json"
    target.write_text(json.dumps({"schema": "i07c-c4-90-v1", "rows": cases()}, indent=2) + "\n",
                      encoding="utf-8")
    print(f"wrote {target} with 90 sources")
