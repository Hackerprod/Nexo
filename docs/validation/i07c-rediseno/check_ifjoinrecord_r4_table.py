"""Audit the r4 desktop table against frozen evidence; never run product."""

import json
import re
from pathlib import Path


HERE = Path(__file__).resolve().parent
DOC = (HERE / "../../correcciones/I07c-C3-ifjoinrecord-r4.md").resolve()


def short(diagnostics):
    return ",".join(
        d["code"].removeprefix("NX-E") + "@" + str(d["primary"][0])
        for d in diagnostics
    )


def main_short(row):
    return short(row["expected_main"]["diagnosticos"])


def expected_short(row):
    return short(row["proposed_r6_full_match"]["diagnosticos"])


def expanded_short(cell):
    out = []
    last_code = None
    for item in re.split(r"[,;]", cell):
        item = item.strip()
        if "@" in item:
            last_code, span = item.split("@")
        else:
            span = item
        assert last_code is not None and span.isdigit(), cell
        out.append(f"{last_code}@{span}")
    return ",".join(out)


def audit():
    doc = DOC.read_text(encoding="utf-8")
    rows = json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]
    checked = set()
    for row in rows:
        index = row["index"]
        line = next(line for line in doc.splitlines() if line.startswith(f"| {index} |"))
        columns = [part.strip() for part in line.strip("|").split("|")]
        assert main_short(row) == expanded_short(columns[2]), index
        assert expected_short(row) == expanded_short(columns[3]), index
        checked.add(index)
    assert len(checked) == 15

    isolated = json.loads((HERE / "c3-c67-d6-isolated.json").read_text(encoding="utf-8"))["rows"]
    for row in isolated:
        index = row["index"]
        line = next(line for line in doc.splitlines() if line.startswith(f"| {index} |") and
                    "aislada" not in line.lower() and
                    len(line.strip("|").split("|")) == 4)
        columns = [part.strip() for part in line.strip("|").split("|")]
        observed = ",".join(d[0].removeprefix("NX-E") + "@" + str(d[2][0]) for d in row["actual"])
        expected = ",".join(d[0].removeprefix("NX-E") + "@" + str(d[2][0]) for d in row["expected"])
        assert observed == expanded_short(columns[1]), index
        assert expected == expanded_short(columns[2]), index

    match = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
    for index in (58, 66, 75, 76):
        line = next(line for line in doc.splitlines() if line.startswith(f"| D5 {index} |"))
        doc_spans = re.findall(r"E(\d{4}) `\[(\d+),(\d+)\)`", line)
        actual = [
            (d["code"].removeprefix("NX-E"), str(d["primary"][0]), str(d["primary"][1]))
            for d in match[index]["expected_main"]["diagnosticos"]
        ]
        assert doc_spans == actual, index

    counter = json.loads(
        (HERE / "c3-c69-intermediate-contradiction.json").read_text(encoding="utf-8")
    )["counterexamples"]
    for index in ("29", "46"):
        assert counter[index]["main"] == counter[index]["oracle"], index
    print("15 D6 match + 15 isolated + 4 D5 transcriptions; 2 oracle identities: OK")
    print("13 D6 transitions and 4 D5 bit traces: NOT DEMONSTRATED")


if __name__ == "__main__":
    audit()
