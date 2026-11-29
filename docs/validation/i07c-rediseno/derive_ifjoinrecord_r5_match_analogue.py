"""Explore a two-arm match via an ADR if analogue; never run product."""

import json
from pathlib import Path

import build_r13_d6 as r13


HERE = Path(__file__).resolve().parent
MAIN = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
D6 = {r["index"]: r for r in json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]}
NEW = (58, 60, 66, 70, 73, 75, 80, 81)
OPTION = "let o:Option<I64>=Some(1);"
ARM1 = "let a0=match move o{Some(n)=>{value: "
ARM2 = ";},None=>{value: "
END = ";}};"


def analogue(source):
    prefix, rest = source.split(ARM1, 1)
    first, rest = rest.split(ARM2, 1)
    second, suffix = rest.split(END, 1)
    assert OPTION in prefix
    new_prefix = prefix.replace(OPTION, "")
    synth = new_prefix + "let a0=(if p then " + first + " else " + second + ");" + suffix
    old_first = source.index(ARM1) + len(ARM1)
    old_second = source.index(ARM2, old_first) + len(ARM2)
    old_suffix = source.index(END, old_second) + len(END)
    new_first = synth.index("let a0=(if p then ") + len("let a0=(if p then ")
    new_second = new_first + len(first) + len(" else ")
    new_suffix = new_second + len(second) + len(");")

    def mapped_span(span):
        if span is None:
            return None
        a, b = span
        if a < new_first:
            delta = len(OPTION)
        elif a < new_second:
            delta = old_first - new_first
        elif a < new_suffix:
            delta = old_second - new_second
        else:
            delta = old_suffix - new_suffix
        return [a + delta, b + delta]

    return synth, mapped_span


def derive(index):
    source = MAIN[index]["source"]
    synth, mapping = analogue(source)
    result = r13.oracle.derive(synth)
    assert not result.get("error") and not result.get("unmodeled") and not result.get("no_fijado"), (index, result)
    diagnostics = []
    for item in result["diagnostics"]:
        mapped = dict(item)
        for key in ("primary", "rel_expected", "rel_found"):
            mapped[key] = mapping(item.get(key))
        diagnostics.append(r13.derived_match_signature(mapped))
    diagnostics.sort(key=lambda x: (x["primary"][0], x["primary"][1], x["code"]))
    return {"outcome": "rejected" if diagnostics else "checked", "diagnosticos": diagnostics}


def main():
    matches = []
    for index in sorted(D6):
        if index == 67:
            continue
        predicted = derive(index)
        expected = D6[index]["proposed_r6_full_match"]
        if predicted == expected:
            matches.append(index)
        print("D6", index, "equal" if predicted == expected else "DIFF",
              [(d["code"], d["primary"]) for d in predicted["diagnosticos"]])
    for index in NEW:
        predicted = derive(index)
        print("D18", index, [(d["code"], d["primary"]) for d in predicted["diagnosticos"]])
    assert matches == [57, 62, 65, 69, 71, 72], matches
    print("analogue agreement: 6/14 D6, insufficient for a full-match oracle")


if __name__ == "__main__":
    main()
