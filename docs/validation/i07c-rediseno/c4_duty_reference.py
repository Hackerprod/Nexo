"""Minimal executable ConstructorDuty model over explicitly supplied semantic facts.

This is deliberately not a Nexo parser or product implementation. It handles
only constructor closure; caller must supply compatible equalities, published
element heads and rejected recursive assignment events. Unknown facts cannot
be guessed from source text. The oracle is used only after facts are frozen.
"""
import json
from pathlib import Path

from c4_r39_audit import oracle_batch


def derive(facts):
    duties = facts["duties"]  # occurrence ID -> [primary start, primary end]
    parent = {ident: ident for ident in duties}

    def root(ident):
        while parent[ident] != ident:
            ident = parent[ident]
        return ident

    for left, right in facts.get("compatible_equalities", []):
        a, b = root(left), root(right)
        if a != b:
            parent[b] = a
    heads = {root(ident) for ident in facts.get("published_heads", [])}
    exempt = set()
    for event in facts.get("rejected_recursive_assignments", []):
        target = event["target"]
        component = {ident for ident in duties if root(ident) == root(target)}
        # The rejected self-edge cannot discharge itself. A different,
        # unresolved duty must still be open at this event. A second rejected
        # assignment cannot reuse a duty already exempted by the first.
        open_other = component - exempt - {target}
        open_other = {x for x in open_other if root(x) not in heads}
        if target in event["rhs_self_occurrences"] and open_other:
            exempt.add(target)
    return sorted(("NX-E0103", *span) for ident, span in duties.items()
                  if root(ident) not in heads and ident not in exempt)


# Semantic facts are supplied explicitly from each program and the ADR.
# A full C4 implementation must extract these facts from IR and can be
# validated only after B approves the design.
CASES = {
    "single_empty": dict(source="fn Main(){var q=[];}",
                         duties={"q0": [16, 18]}),
    "late_head": dict(source="fn Main(){var q=[];q=[1];}",
                      duties={"q0": [16, 18], "q1": [21, 24]},
                      compatible_equalities=[["q0", "q1"]],
                      published_heads=["q1"]),
    "nested_head": dict(source="fn Main(){var q=[];var r=[q];}",
                        duties={"q0": [16, 18], "r0": [25, 28]},
                        published_heads=["r0"]),
    "two_empty": dict(source="fn Main(){let a=[[],[]];}",
                      duties={"left": [17, 19], "right": [20, 22]}),
    "recursive_dest_r_1": dict(source="fn Main(){var r=[];var s=[];r=[s,r];}",
                               duties={"r0": [16, 18], "s0": [25, 27]},
                               compatible_equalities=[["r0", "s0"]],
                               rejected_recursive_assignments=[
                                   dict(target="r0", rhs_self_occurrences=["r0"])]),
    "recursive_dest_r_2": dict(source="fn Main(){var r=[];var s=[];r=[r,s];}",
                               duties={"r0": [16, 18], "s0": [25, 27]},
                               compatible_equalities=[["r0", "s0"]],
                               rejected_recursive_assignments=[
                                   dict(target="r0", rhs_self_occurrences=["r0"])]),
    "recursive_dest_s": dict(source="fn Main(){var r=[];var s=[];s=[r,s];}",
                             duties={"r0": [16, 18], "s0": [25, 27]},
                             compatible_equalities=[["r0", "s0"]],
                             rejected_recursive_assignments=[
                                 dict(target="s0", rhs_self_occurrences=["s0"])]),
    "single_recursive": dict(source="fn Main(){var r=[];r=[r];}",
                             duties={"r0": [16, 18]},
                             rejected_recursive_assignments=[
                                 dict(target="r0", rhs_self_occurrences=["r0"])]),
    "other_not_recursive": dict(source="fn Main(){var r=[];var s=[];r=[s,s];}",
                                duties={"r0": [16, 18], "s0": [25, 27]},
                                published_heads=["r0"]),
}


if __name__ == "__main__":
    oracle = oracle_batch({key: value["source"] for key, value in CASES.items()})
    rows = {}
    for ident, facts in CASES.items():
        answer = oracle[ident]
        if answer.get("unmodeled") or answer.get("no_fijado"):
            raise SystemExit(f"oracle has no answer: {ident}")
        expected = sorted((d["code"], *d["primary"]) for d in answer["diagnostics"]
                          if d["code"] == "NX-E0103")
        got = derive(facts)
        rows[ident] = dict(source=facts["source"], facts={k: v for k, v in facts.items()
                                if k != "source"}, reference=got, oracle_e0103=expected,
                           exact=got == expected)
    output = Path(__file__).with_name("c4-r39-duty-reference.json")
    output.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n",
                      encoding="utf-8")
    print(f"{sum(v['exact'] for v in rows.values())}/{len(rows)} E0103 projections exact")
    if not all(v["exact"] for v in rows.values()):
        raise SystemExit(1)
