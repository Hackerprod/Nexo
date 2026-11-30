"""Check the 103-row r6 decision table against frozen main/D6 evidence.

D18 complete expectations here are the B r32 transcriptions, not product output.
"""

import argparse
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAIN = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
D6 = {row["index"]: row for row in json.loads(
    (HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]}
BITS = json.loads((HERE / "ifjoinrecord-r5-main-bits.json").read_text(encoding="utf-8"))["rows"]
DECLARED_D18 = {66, 75, 80, 81}
D9 = {58, 60, 67, 70, 73}
F_ZERO = {62, 69, 71, 72}
# Transcribed from B r32, section (1), with offsets in the complete match source.
D18_EXPECTED = {
    66: "0102@126, 1303@196, 1303@219",
    75: "1303@171, 1303@183, 0102@224",
    80: "1303@210, 0102@241, 0102@257",
    81: "0103@102, 1303@195, 0102@218",
}


def compact(output):
    return ", ".join(f"{d['code'].removeprefix('NX-E')}@{d['primary'][0]}"
                     for d in output["diagnosticos"]) or output["outcome"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    assert len(MAIN) == len(BITS) == 103 and len(D6) == 15
    assert set(D18_EXPECTED) == DECLARED_D18 and D9.intersection(D6) == {67}
    assert D9.isdisjoint(DECLARED_D18) and F_ZERO <= D6.keys()
    lines = [
        "# I07c C3 r6 — tabla de 103 filas y vista D5",
        "",
        "Fuentes, SHA y salida main: `r8-match-main.json`; D6 completo: `r13-match-d6.json`; "
        "bits medidos C2: `ifjoinrecord-r5-main-bits.json`. Los cuatro esperados D18 "
        "son la transcripción de B r32 §1; no proceden del binario candidato. "
        "La columna D5 requerida solo cambia F en cuatro filas D6. "
        "En D9 se conserva la salida completa main. `—` = sin if.",
        "",
        "| Fila | ID | main completo | esperado r6 | decisión | D5 main | D5 requerido |",
        "|---:|---|---|---|---|---|---|",
    ]
    counts = {"D6": 0, "D18": 0, "D9": 0, "main": 0}
    for index, row in enumerate(MAIN):
        assert hashlib.sha256(row["source"].encode("ascii")).hexdigest() == row["source_sha256"]
        bitrow = BITS[index]
        assert bitrow["index"] == index and bitrow["source_sha256"] == row["source_sha256"]
        event = bitrow["outer_if"]
        bitnames = ("failed_join", "partial_normal", "deferred", "divergent",
                    "pending_domain", "tainted", "expected", "outcome_err")
        measured = "".join(str(event[key]) for key in bitnames) if event else "—"
        required = ("0" + measured[1:]) if index in F_ZERO else measured
        if index in D6 and index != 67:
            assert D6[index]["expected_main"] == row["expected_main"]
            expectation, decision = compact(D6[index]["proposed_r6_full_match"]), "D6"
        elif index in DECLARED_D18:
            expectation, decision = D18_EXPECTED[index], "D18"
        elif index in D9:
            expectation, decision = compact(row["expected_main"]), "D9=main"
        else:
            expectation, decision = compact(row["expected_main"]), "main"
        counts["D9" if decision == "D9=main" else decision] += 1
        lines.append(f"| {index} | `{row['id']}` | {compact(row['expected_main'])} | "
                     f"{expectation} | {decision} | `{measured}` | `{required}` |")
    assert counts == {"D6": 14, "D18": 4, "D9": 5, "main": 80}, counts
    rendered = "\n".join(lines) + "\n"
    table = HERE / "ifjoinrecord-r6-table.md"
    if args.write:
        table.write_text(rendered, encoding="utf-8")
    else:
        assert table.read_text(encoding="utf-8") == rendered, "r6 table differs"
    print("r6: 103 rows; 14 D6, 4 D18, 5 D9, 80 main; F=0 at 62/69/71/72")


if __name__ == "__main__":
    main()
