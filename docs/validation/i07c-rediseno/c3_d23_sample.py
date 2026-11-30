#!/usr/bin/env python3
"""Build the D23 review sample from actual main CLI runs."""

import argparse
import hashlib
import json
from pathlib import Path

from candidate_gate import execute
from build_r13_d6 import main_signature

HERE = Path(__file__).resolve().parent
MAIN_SHA = "28f25c2e5762722afec07bf63f1497a1bfa8dc6d5d5b10a7e93dfeffa7f27cbd"
D5 = [0, 1, 20, 46, 55, 56, 67, 76, 85, 97]
G3 = [7, 57, 58, 59, 60, 62, 65, 66, 68, 69, 70, 71, 72, 73, 75, 78, 79, 80, 81, 102]


def g4_sources():
    stem = ("fn Main(){let p=true;let ar=[1];var r=[];"
            "let a=(if p then (if p then r else (if p then ar else 1)) else r[0]);")
    result = {f"G4-{index}": stem + tail + "}" for index, tail in enumerate(
        ("", "r=[true];", "r=[1];", "r=[[1]];"))}
    result["G4-4"] = stem.replace("let p=true", "let p=false") + "}"
    result["G4-5"] = stem.replace("else 1))", "else 2))") + "}"
    result["G4-6"] = stem.replace("let ar=[1]", "let ar=[true]") + "}"
    result["G4-7"] = stem.replace("else r[0])", "else 1)") + "}"
    result["G4-8"] = stem.replace("then r else", "then [r] else") + "}"
    result["G4-9"] = stem.replace("else 1))", "else true))") + "}"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    assert hashlib.sha256(args.main_exe.read_bytes()).hexdigest() == MAIN_SHA
    rows = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
    cases = []
    for group, indices in (("D5", D5), ("G3", G3)):
        for index in indices:
            row = rows[index]
            actual = main_signature(execute(args.main_exe, row["source"], row["profile"], args.case))
            assert actual == row["expected_main"], (group, index)
            cases.append({"class": group, "id": f"match:{index}", "profile": row["profile"],
                          "source": row["source"], "source_sha256": row["source_sha256"],
                          "main": actual})
    for ident, source in g4_sources().items():
        actual = main_signature(execute(args.main_exe, source, "f0-0002-b-v2", args.case))
        cases.append({"class": "G4", "id": ident, "profile": "f0-0002-b-v2",
                      "source": source, "source_sha256": hashlib.sha256(source.encode()).hexdigest(),
                      "main": actual})
    assert len(cases) == 40 and len({item["source_sha256"] for item in cases}) == 40
    output = {"schema": "i07c-c3-d23-sample-for-b-v1", "main_commit": "31d91db",
              "main_binary_sha256": MAIN_SHA, "counts": {"D5": 10, "G3": 20, "G4": 10},
              "cases": cases}
    args.output.write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"cases": len(cases), "main_binary_sha256": MAIN_SHA,
                      "output_sha256": hashlib.sha256(args.output.read_bytes()).hexdigest()}))


if __name__ == "__main__":
    main()
