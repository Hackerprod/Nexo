#!/usr/bin/env python3
"""Freeze reconstructed P1 named controls against R1 and the ADR oracle."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

import build_r13_d6 as d6

HERE = Path(__file__).resolve().parent
PREFIX = "fn Main(){let p=true;let ar=[1];let aar=[[1]];var q=[];var r=[];"
SOURCES = {
    "B1-reconstructed": PREFIX + "let a:I64=(if p then ar else 1);}",
    "B2-reconstructed": PREFIX + "let a:I64=(if p then (if p then ar else 1) else 2);}",
    "CE-c-reconstructed": PREFIX + "let a0=(if p then (if p then 1 else true) else [1]);}",
    "CE-h-reconstructed": PREFIX + "let a0=(if p then 1 else (if p then q else ar));q=ar;}",
    "CE-l-reconstructed": PREFIX + "let a:I64=(if p then ar else true);}",
    "M1-reconstructed": (
        "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];"
        "let a0=match move o{Some(n)=>{value: ar;},"
        "None=>{value: (if p then 1 else true);}};}"),
    "M6-reconstructed": (
        "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];"
        "let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];"
        "let a0=match move o{Some(n)=>{value: "
        "(if p then 1 else (if p then true else (if p then false else ar)));},"
        "None=>{value: ar;}};}"),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def oracle_signature(source):
    result = d6.oracle.derive(source)
    assert not any(result.get(key) for key in ("error", "unmodeled", "no_fijado", "d_optional")), result
    diagnostics = [d6.derived_match_signature(item) for item in result["diagnostics"]]
    return {"outcome": "rejected" if diagnostics else "checked",
            "diagnosticos": diagnostics}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    rows = []
    for ident, source in SOURCES.items():
        profile = "f0-0003-b-v1" if ident.startswith("M") else "f0-0002-b-v2"
        args.case.write_bytes(source.encode("ascii"))
        run = subprocess.run([str(args.baseline_exe), "check", str(args.case),
                              "--profile", profile, "--format", "json"],
                             capture_output=True, timeout=20, check=False)
        assert run.returncode in (0, 1) and not run.stderr, ident
        observed = d6.main_signature(json.loads(run.stdout))
        if ident.startswith("M6"):
            standalone = d6.standalone_arm(source)
            derived = d6.oracle.derive(standalone)
            assert not any(derived.get(key) for key in ("error", "unmodeled", "no_fijado", "d_optional")), ident
            mapped = [d6.derived_match_signature(item) for item in
                      d6.map_arm_diagnostics(source, standalone, derived["diagnostics"])]
            assert observed["diagnosticos"][:len(mapped)] == mapped, ident
            assert len(observed["diagnosticos"]) == len(mapped) + 1, ident
            assert observed["diagnosticos"][-1]["code"] == "NX-E1303", ident
            expected = {"outcome": "rejected", "diagnosticos": mapped}
            stage = "G3"
        elif ident.startswith("M1"):
            expected, stage = observed, "none"
        else:
            expected, stage = oracle_signature(source), "none"
            assert observed == expected, ident
        rows.append({"id": ident, "profile": profile, "source": source,
                     "source_sha256": sha(source.encode("ascii")),
                     "R1": observed, "expected": expected, "delta_commit": stage,
                     "provenance": ("isolated ADR if mapped to match; reconstructed M6 family"
                                    if stage == "G3" else "D9 main" if ident.startswith("M1")
                                    else "ADR oracle complete; reconstructed control")})
    output = {"schema": "i07c-ifjoinrecord-p1-extras-v1",
              "baseline_sha256": sha(args.baseline_exe.read_bytes()),
              "rows": rows}
    rendered = json.dumps(output, indent=2, ensure_ascii=True) + "\n"
    path = HERE / "ifjoinrecord-p1-extras.json"
    if args.write:
        path.write_text(rendered, encoding="utf-8")
    else:
        assert path.read_text(encoding="utf-8") == rendered
    print("P1 named controls:", len(rows), "G3 deltas:", sum(r["delta_commit"] == "G3" for r in rows))


if __name__ == "__main__":
    main()
