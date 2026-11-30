#!/usr/bin/env python3
"""Ordered, independent source/diagnostic checks for the G1+G2 reference."""

import argparse
from collections import Counter
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "scripts"))
from check_g1g2_reference import run  # noqa: E402
from i07c_rd_oracle import derive  # noqa: E402

PROFILE = "f0-0002-b-v2"
MINIMA = [
    ("127", "fn Main(){let ar=[1];let aar=[[1]];var q=[];var r=[];let a0=[q,aar];let a1=(if true then ar else (if ar then [r] else 1));q=r;}"),
    ("160", "fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];var s=[];let a0=(if p then 2 else (if ar then ar else (if p then q else [ar])));}"),
    ("159", "fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];var s=[];let a2=(if p then true else (if 1 then (if p then s else 1) else r3));}"),
    ("162", "fn Main(){let ar=[1];var q=[];var r=[];var s=[];let b=[q,ar];let a0=(if ar then 1 else (if ar then (if ar then [r] else (if true then s else true)) else r));q=r;}"),
]


def expected_record(item):
    return (item["code"], item["subcause"], tuple(item["primary"]),
            item["expected_type"] or None, item["found_type"] or None,
            None if item["rel_expected"] is None else tuple(item["rel_expected"]),
            None if item["rel_found"] is None else tuple(item["rel_found"]))


def actual_record(item):
    relations = {relation["role"]: tuple(relation["span"])
                 for relation in item["relations"]}
    return (item["code"], item["subcause"], tuple(item["primary"]),
            item["expected_type"], item["found_type"],
            relations.get("expected_type"), relations.get("found_type"))


def exact(exe, case_dir, ident, source):
    oracle = derive(source)
    if oracle.get("unmodeled") or oracle.get("error"):
        raise RuntimeError(f"{ident}: oracle did not model source: {oracle}")
    expected = Counter(map(expected_record, oracle["diagnostics"]))
    actual = Counter(map(actual_record, run(exe, source, PROFILE, case_dir)["diagnosticos"]))
    if expected != actual:
        raise AssertionError(f"{ident}: missing={list((expected-actual).elements())} "
                             f"extra={list((actual-expected).elements())}")


def required(exe, case_dir, ident, source, required_sites):
    oracle = derive(source)
    if oracle.get("unmodeled") or oracle.get("error"):
        raise RuntimeError(f"{ident}: oracle did not model source")
    expected = Counter((item["code"], tuple(item["primary"]))
                       for item in oracle["diagnostics"])
    demanded = Counter((code, tuple(span)) for code, span in required_sites)
    if demanded - expected:
        raise AssertionError(f"{ident}: fixture conflicts with oracle")
    actual = Counter((item["code"], tuple(item["primary"]))
                     for item in run(exe, source, PROFILE, case_dir)["diagnosticos"])
    if demanded - actual:
        raise AssertionError(f"{ident}: missing={list((demanded-actual).elements())}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--case-dir", type=Path, required=True)
    parser.add_argument("--stage", choices=("direct", "minima", "counterexamples"),
                        default="counterexamples")
    args = parser.parse_args()
    args.case_dir.mkdir(parents=True, exist_ok=True)
    inputs = json.loads((HERE / "c3-g1g2-derivation-inputs.json").read_text(encoding="utf-8"))
    count = 0
    for item in inputs["direct"]:
        exact(args.exe, args.case_dir, item["id"], item["source"])
        count += 1
    if args.stage == "direct":
        print(json.dumps({"checked": count, "stage": args.stage}))
        return
    for ident, source in MINIMA:
        assert len(source.encode("utf-8")) == int(ident)
        exact(args.exe, args.case_dir, ident, source)
        count += 1
    if args.stage == "minima":
        print(json.dumps({"checked": count, "stage": args.stage}))
        return
    for line in (ROOT / "tests/fixtures/i07c/r2_g1_discriminators.tsv").read_text(
            encoding="utf-8").splitlines():
        ident, profile, source, code, start, end = line.split("\t")
        assert profile == PROFILE
        required(args.exe, args.case_dir, ident, source,
                 [(code, (int(start), int(end)))])
        count += 1
    assert count == 24
    for index, item in enumerate(inputs["ablation"], 1):
        required(args.exe, args.case_dir, f"ablation-{index}", item["source"],
                 item["trial_classification"]["loss"])
        count += 1
    print(json.dumps({"checked": count, "stage": args.stage}))


if __name__ == "__main__":
    main()
