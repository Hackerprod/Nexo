#!/usr/bin/env python3
"""Freeze R2 causal classes and a deterministic D22 sample from independent runs."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess

from build_r13_d6 import main_signature

TRACE = re.compile(r"^R2TRACE cause=(\d+) span=Some\(\((\d+), (\d+)\)\) suppressed=(true|false)$")
SEED = 22112026


def digest(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":"))


def counts(signature):
    return Counter(canonical(item) for item in signature["diagnosticos"])


def site_counts(signature):
    return Counter((item["code"], tuple(item["primary"]))
                   for item in signature["diagnosticos"])


def run(exe, profile, source, case):
    case.write_bytes(source.encode("utf-8"))
    process = subprocess.run(
        [str(exe), "check", str(case), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=20, check=False,
    )
    return process.returncode, json.loads(process.stdout), process.stderr.decode("utf-8")


def trace_events(stderr):
    events = []
    for line in stderr.splitlines():
        match = TRACE.fullmatch(line)
        if not match:
            raise ValueError(f"unknown trace line: {line!r}")
        cause, start, end, suppressed = match.groups()
        events.append({"cause": int(cause), "span": [int(start), int(end)],
                       "suppressed": suppressed == "true"})
    return sorted(events, key=lambda event: (event["span"], event["cause"], event["suppressed"]))


def oracle_relation(row):
    if "oracle_relationship" in row:
        return row["oracle_relationship"]
    if row.get("reason") == "oracle not complete":
        return "unmodeled"
    return "defect"


def oracle_conforming(row):
    relation = oracle_relation(row)
    if relation not in ("exact", "partial"):
        return relation == "unmodeled"
    expected = row["oracle"]
    before, after, target = counts(row["before"]), counts(row["after"]), counts(expected)
    before_distance = sum((before - target).values()) + sum((target - before).values())
    after_distance = sum((after - target).values()) + sum((target - after).values())
    return (after_distance < before_distance
            and not (after - before)
            and not ((before - after) - (before - target))
            and not ((site_counts(row["before"]) - site_counts(row["after"]))
                     - (site_counts(row["before"]) - site_counts(expected)))
            and (relation != "exact" or row["after"] == expected)
            and (relation != "partial" or row["after"] != expected))


def classify(row, events):
    before, after = counts(row["before"]), counts(row["after"])
    removed, added = before - after, after - before
    suppressed = Counter(tuple(event["span"]) for event in events if event["suppressed"])
    removal_sites = Counter()
    for encoded, quantity in removed.items():
        diagnostic = json.loads(encoded)
        if diagnostic["code"] != "NX-E1303":
            return "DEFECT_OTHER_DIAGNOSTIC", "changed diagnostic is not E1303"
        removal_sites[tuple(diagnostic["primary"])] += quantity
    if added or row["before"]["outcome"] != row["after"]["outcome"]:
        return "DEFECT_ADDED_OR_OUTCOME", "new diagnostic or outcome change"
    if not removed or removal_sites != suppressed:
        return "DEFECT_TRACE_MISMATCH", "removed E1303 sites differ from suppressed reservations"
    return "G1_SHARED_CONSTRUCTOR_RESERVATION", None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adjudication", type=Path, required=True)
    parser.add_argument("--diff", type=Path, required=True)
    parser.add_argument("--baseline-exe", type=Path, required=True)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--trace-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--members", type=Path, required=True)
    parser.add_argument("--sample", type=Path, required=True)
    args = parser.parse_args()
    adj = json.loads(args.adjudication.read_text(encoding="utf-8"))
    diff = json.loads(args.diff.read_text(encoding="utf-8"))
    assert diff["complete"] and len(diff["failures"]) == len(adj["rows"]) + len(adj["problems"]) == 1022
    rows = adj["rows"] + adj["problems"]
    assert {tuple(r["rows"]) for r in rows} == {tuple(r["rows"]) for r in diff["failures"]}
    assert all(r.get("only_e1303_removed", True) for r in adj["problems"])
    members = []
    failures = []
    for index, row in enumerate(rows):
        _, observed, stderr = run(args.trace_exe, row["profile"], row["source"], args.case)
        if main_signature(observed) != row["after"]:
            raise AssertionError(f"traced candidate output differs: {row['rows']}")
        _, main_output, main_stderr = run(args.main_exe, row["profile"], row["source"], args.case)
        if main_stderr:
            raise AssertionError(f"main stderr differs: {row['rows']}")
        main_result = main_signature(main_output)
        events = trace_events(stderr)
        mechanism, issue = classify(row, events)
        relation = oracle_relation(row)
        if not oracle_conforming(row):
            issue = "candidate does not strictly approach oracle without new false positives"
            mechanism = "DEFECT_ORACLE"
        a_case = relation in ("exact", "partial") and main_result == row["oracle"] and row["after"] != row["oracle"]
        if a_case:
            issue = "A: main equals complete ADR oracle but R2 differs"
            mechanism = "DEFECT_A"
        member = {"rows": row["rows"], "source_sha256": row["source_sha256"],
                  "source_bytes": len(row["source"].encode("utf-8")),
                  "profile": row["profile"], "class": mechanism,
                  "oracle_relation": relation, "trace": events,
                  "main": main_result, "before": row["before"], "after": row["after"],
                  "A": a_case}
        members.append(member)
        if issue or relation == "defect":
            failures.append({"rows": row["rows"], "reason": issue or relation,
                             "source": row["source"], "before": row["before"], "after": row["after"]})
        if (index + 1) % 100 == 0:
            print(f"classified {index + 1}/{len(rows)}", flush=True)
    by_class = {}
    for name in sorted({member["class"] for member in members}):
        group = [member for member in members if member["class"] == name]
        backed = [member for member in group if member["oracle_relation"] in ("exact", "partial")]
        smallest = min(group, key=lambda item: (item["source_bytes"], item["source_sha256"]))
        by_class[name] = {"backed": len(backed),
                          "exact": sum(m["oracle_relation"] == "exact" for m in group),
                          "partial": sum(m["oracle_relation"] == "partial" for m in group),
                          "unmodeled": sum(m["oracle_relation"] == "unmodeled" for m in group),
                          "A": sum(m["A"] for m in group),
                          "conforming": len(backed) > 0 and not any(m["class"].startswith("DEFECT") for m in group),
                          "smallest_source_bytes": smallest["source_bytes"],
                          "smallest_rows": smallest["rows"]}
    assert sum(c["unmodeled"] for c in by_class.values()) == 341
    assert sum(c["backed"] for c in by_class.values()) == 681
    unmodeled = [m for m in members if m["oracle_relation"] == "unmodeled"]
    by_id = {tuple(row["rows"]): row for row in rows}
    # All multiply suppressed sites are rare. Also cover both profiles and
    # both oracle blind spots before seeded sampling fills each class to >=40.
    rare = {tuple(m["rows"]) for m in unmodeled if sum(e["suppressed"] for e in m["trace"]) > 1}
    type_pair_counts = Counter(
        (item["expected_type"], item["found_type"])
        for row in adj["problems"] for item in row["before"]["diagnosticos"]
        if item["code"] == "NX-E1303"
    )
    for row in adj["problems"]:
        if any(type_pair_counts[(item["expected_type"], item["found_type"])] <= 4
               for item in row["before"]["diagnosticos"] if item["code"] == "NX-E1303"):
            rare.add(tuple(row["rows"]))
    rare.add(tuple(max(unmodeled, key=lambda m: (m["source_bytes"], m["source_sha256"]))["rows"]))
    for name in sorted({m["class"] for m in unmodeled}):
        group = [m for m in unmodeled if m["class"] == name]
        for profile in sorted({m["profile"] for m in group}):
            rare.add(tuple(min((m for m in group if m["profile"] == profile),
                               key=lambda m: (m["source_bytes"], m["source_sha256"]))["rows"]))
        for kind in ("parser", "helper"):
            gap_name = {"parser": "parser", "helper": "llamada Helper"}[kind]
            relevant = [m for m in group
                        if gap_name in by_id[tuple(m["rows"])]["oracle"].get("unmodeled", [])]
            if relevant:
                rare.add(tuple(min(relevant, key=lambda m: (m["source_bytes"], m["source_sha256"]))["rows"]))
    selected = [m for m in unmodeled if tuple(m["rows"]) in rare]
    rng = random.Random(SEED)
    for name in sorted({m["class"] for m in unmodeled}):
        current = [m for m in selected if m["class"] == name]
        available = sorted((m for m in unmodeled if m["class"] == name and m not in selected),
                           key=lambda m: (m["source_sha256"], m["profile"]))
        selected.extend(rng.sample(available, min(len(available), max(5, 40 - len(current)))))
    sample = []
    for member in sorted(selected, key=lambda m: (m["class"], m["source_sha256"])):
        row = by_id[tuple(member["rows"])]
        _, baseline, _ = run(args.baseline_exe, row["profile"], row["source"], args.case)
        _, main_output, main_stderr = run(args.main_exe, row["profile"], row["source"], args.case)
        _, candidate, stderr = run(args.candidate_exe, row["profile"], row["source"], args.case)
        assert not stderr and not main_stderr and main_signature(baseline) == row["before"]
        assert main_signature(main_output) == member["main"]
        assert main_signature(candidate) == row["after"]
        sample.append({"rows": row["rows"], "class": member["class"],
                       "profile": row["profile"], "source": row["source"],
                       "source_sha256": row["source_sha256"], "source_bytes": member["source_bytes"],
                       "main_output": main_output, "r1_output": baseline,
                       "r2_output": candidate,
                       "trace": member["trace"], "seed": SEED,
                       "rare": tuple(member["rows"]) in rare})
    member_bytes = (json.dumps(members, ensure_ascii=True, sort_keys=True,
                               separators=(",", ":")) + "\n").encode()
    args.members.write_bytes(member_bytes)
    args.sample.write_text(json.dumps({"schema": "i07c-c3-r2-d22-sample-v1",
                                      "seed": SEED, "member_sha256": digest(member_bytes),
                                      "main_exe_sha256": digest(args.main_exe.read_bytes()),
                                      "classes": by_class, "failures": failures,
                                      "sample_size": len(sample), "rows": sample},
                                     ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"classes": by_class, "failures": len(failures),
                      "sample": len(sample), "member_sha256": digest(member_bytes)}))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
