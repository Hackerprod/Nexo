#!/usr/bin/env python3
"""Classify every main→R2 difference outside the frozen corpus."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess

from build_r13_d6 import derived_match_signature, main_signature, oracle
from c2_perf_identity import universe

SEED = 29112026
RESOLVE = re.compile(r"R2TRACE cause=(\d+) span=Some\(\((\d+), (\d+)\)\) suppressed=(true|false)")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, ensure_ascii=True, sort_keys=True, separators=(",", ":"))


def counts(signature):
    return Counter(canonical(item) for item in signature["diagnosticos"])


def site_counts(signature):
    return Counter((item["code"], tuple(item["primary"]))
                   for item in signature["diagnosticos"])


def run(exe, profile, source, case):
    case.write_bytes(source.encode())
    process = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                              "--format", "json"], capture_output=True, timeout=20)
    return process.returncode, json.loads(process.stdout), process.stderr.decode()


def oracle_signature(derived):
    diagnostics = [derived_match_signature(item) for item in derived["diagnostics"]]
    return {"outcome": "rejected" if diagnostics else "checked", "diagnosticos": diagnostics}


def trace(stderr):
    events = []
    for line in stderr.splitlines():
        if match := RESOLVE.fullmatch(line):
            cause, start, end, suppressed = match.groups()
            events.append({"kind": "resolve", "cause": int(cause), "span": [int(start), int(end)],
                           "suppressed": suppressed == "true"})
        else:
            raise ValueError(f"unknown trace line: {line!r}")
    return sorted(events, key=lambda event: (event["span"], event["cause"],
                                             event["kind"], event.get("suppressed", False)))


def classify(before, c2, r1, after, expected, events):
    old, new, target = counts(before), counts(after), counts(expected)
    removed, added = old - new, new - old
    old_sites, new_sites, required_sites = (site_counts(value)
                                             for value in (before, after, expected))
    if added or before["outcome"] != after["outcome"]:
        return "DEFECT_ADDED_OR_OUTCOME", "new diagnostic or outcome change"
    if old_sites - new_sites - (old_sites - required_sites):
        return "DEFECT_REQUIRED_SITE_REMOVED", "oracle requires removed code and primary span"
    if not removed or (removed - (old - target)):
        return "DEFECT_REQUIRED_REMOVED", "required diagnostic removed"
    if sum((new - target).values()) + sum((target - new).values()) >= sum((old - target).values()) + sum((target - old).values()):
        return "DEFECT_NOT_CLOSER", "candidate is not strictly closer to oracle"
    codes = {json.loads(item)["code"] for item in removed}
    if codes == {"NX-E1303"}:
        if not (before == c2 == r1):
            return "DEFECT_G1_PROVENANCE", "G1 removal did not first appear in R2"
        sites = Counter(tuple(json.loads(item)["primary"]) for item, amount in removed.items()
                        for _ in range(amount))
        suppressed = Counter(tuple(event["span"]) for event in events
                             if event["kind"] == "resolve" and event["suppressed"])
        if sites != suppressed:
            return "DEFECT_G1_TRACE", "removed E1303 does not equal suppressed reservation sites"
        return "G1_SHARED_CONSTRUCTOR_RESERVATION", None
    if codes == {"NX-E0103"}:
        if not (c2 == r1 == after) or events:
            return "DEFECT_G2_PROVENANCE", "E0103 removal is not exclusively inherited from C2"
        return "H1_C2_INHERITED_E0103_REMOVAL", None
    return "DEFECT_MIXED_CODES", f"unclassified removed codes {sorted(codes)}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--diff", type=Path, action="append", required=True)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--c2-exe", type=Path, required=True)
    parser.add_argument("--r1-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--trace-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--members", type=Path, required=True)
    parser.add_argument("--sample", type=Path, required=True)
    args = parser.parse_args()
    members = []
    census = {}
    for path in args.diff:
        report = json.loads(path.read_text(encoding="utf-8"))
        mode = report["mode"]
        assert mode in ("b", "varied") and report["complete"]
        assert report["baseline_sha256"] == sha(args.main_exe.read_bytes())
        assert report["candidate_sha256"] == sha(args.candidate_exe.read_bytes())
        wanted = {ident for failure in report["failures"] for ident in failure["rows"]}
        sources = {ident: (profile, source) for ident, profile, source in universe(mode)
                   if ident in wanted}
        assert len(sources) == len(wanted)
        for failure in report["failures"]:
            ids = failure["rows"]
            profile, source = sources[ids[0]]
            assert all(sources[ident] == (profile, source) for ident in ids)
            assert sha(source.encode()) == failure["source_sha256"]
            main_exit, main_json, main_err = run(args.main_exe, profile, source, args.case)
            c2_exit, c2_json, c2_err = run(args.c2_exe, profile, source, args.case)
            r1_exit, r1_json, r1_err = run(args.r1_exe, profile, source, args.case)
            r2_exit, r2_json, r2_err = run(args.candidate_exe, profile, source, args.case)
            trace_exit, trace_json, trace_err = run(args.trace_exe, profile, source, args.case)
            assert main_exit == c2_exit == r1_exit == r2_exit == trace_exit
            assert not main_err and not c2_err and not r1_err and not r2_err
            assert main_signature(r2_json) == main_signature(trace_json)
            derived = oracle.derive(source)
            if any(derived.get(key) for key in ("error", "unmodeled", "no_fijado")):
                raise AssertionError(f"extra difference lacks complete oracle: {mode} {ids}")
            expected = oracle_signature(derived)
            before, after = main_signature(main_json), main_signature(r2_json)
            c2, r1 = main_signature(c2_json), main_signature(r1_json)
            mechanism, issue = classify(before, c2, r1, after, expected, trace(trace_err))
            a_case = before == expected and after != expected
            if a_case:
                mechanism, issue = "DEFECT_A", "main matches ADR oracle but R2 differs"
            members.append({"mode": mode, "rows": ids, "profile": profile,
                            "source": source, "source_sha256": sha(source.encode()),
                            "source_bytes": len(source.encode()), "class": mechanism,
                            "issue": issue, "A": a_case, "main": before, "c2": c2, "r1": r1,
                            "r2": after, "oracle": expected,
                            "trace": trace(trace_err), "main_output": main_json,
                            "c2_output": c2_json, "r1_output": r1_json, "r2_output": r2_json})
        census[mode] = {"rows": report["rows"], "unique_pairs": report["unique_pairs"],
                        "changed_pairs": len(report["failures"]),
                        "changed_rows": sum(len(item["rows"]) for item in report["failures"])}
    assert len({(m["profile"], m["source_sha256"]) for m in members}) == len(members)
    classes = Counter(m["class"] for m in members)
    by_class = defaultdict(list)
    for member in members:
        by_class[member["class"]].append(member)
    rng = random.Random(SEED)
    selected = []
    for name, group in sorted(by_class.items()):
        ordered = sorted(group, key=lambda m: (m["source_sha256"], m["profile"]))
        rare = defaultdict(list)

        def mark(label, member):
            rare[(member["mode"], tuple(member["rows"]))].append(label)

        mark("shortest", min(ordered, key=lambda m: (m["source_bytes"], m["source_sha256"])))
        mark("longest", max(ordered, key=lambda m: (m["source_bytes"], m["source_sha256"])))
        mark("fewest_main_diagnostics", min(ordered, key=lambda m: (
            len(m["main"]["diagnosticos"]), m["source_sha256"])))
        mark("most_main_diagnostics", max(ordered, key=lambda m: (
            len(m["main"]["diagnosticos"]), m["source_sha256"])))
        mark("most_nested_if", max(ordered, key=lambda m: (
            m["source"].count("if "), m["source_sha256"])))
        mark("most_reservations", max(ordered, key=lambda m: (
            sum(e.get("suppressed", False) for e in m["trace"]), m["source_sha256"])))
        mark("widest_removed_span", max(ordered, key=lambda m: (
            max((json.loads(item)["primary"][1] - json.loads(item)["primary"][0]
                 for item in (counts(m["main"]) - counts(m["r2"]))), default=0),
            m["source_sha256"])))
        for mode in sorted({m["mode"] for m in group}):
            sub = [m for m in ordered if m["mode"] == mode]
            mark(f"{mode}_first_sha", sub[0])
            mark(f"{mode}_last_sha", sub[-1])
        chosen = [m for m in ordered if (m["mode"], tuple(m["rows"])) in rare]
        remaining = [m for m in ordered if (m["mode"], tuple(m["rows"])) not in rare]
        chosen.extend(rng.sample(remaining, min(len(remaining), max(0, 20 - len(chosen)))))
        selected.extend({**m, "rare_reasons": rare.get((m["mode"], tuple(m["rows"])), [])}
                        for m in chosen)
    frozen_members = [{key: value for key, value in member.items()
                       if not key.endswith("_output")} for member in members]
    member_bytes = (canonical(frozen_members) + "\n").encode()
    args.members.write_bytes(member_bytes)
    sample = {"schema": "i07c-c3-r2-d22-sample2-v1", "seed": SEED,
              "main_exe_sha256": sha(args.main_exe.read_bytes()),
              "c2_exe_sha256": sha(args.c2_exe.read_bytes()),
              "r1_exe_sha256": sha(args.r1_exe.read_bytes()),
              "r2_exe_sha256": sha(args.candidate_exe.read_bytes()),
              "trace_exe_sha256": sha(args.trace_exe.read_bytes()),
              "members_sha256": sha(member_bytes), "census": census,
              "classes": dict(classes), "rows": selected}
    args.sample.write_text(json.dumps(sample, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print(json.dumps({"census": census, "classes": classes, "sample": len(selected)}), flush=True)
    if any(name.startswith("DEFECT") for name in classes):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
