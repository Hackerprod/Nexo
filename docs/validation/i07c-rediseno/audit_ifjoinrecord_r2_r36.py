#!/usr/bin/env python3
"""Recheck R2's G1 reservation against code+primary oracle sites."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import subprocess

from build_r13_d6 import main_signature


HERE = Path(__file__).resolve().parent
SEED = 30112026


def load(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sites(signature):
    return Counter((item["code"], tuple(item["primary"]))
                   for item in signature["diagnosticos"])


def records(signature):
    return Counter(json.dumps(item, sort_keys=True, separators=(",", ":"))
                   for item in signature["diagnosticos"])


def run(exe, profile, source, case):
    case.write_bytes(source.encode("utf-8"))
    result = subprocess.run(
        [str(exe), "check", str(case), "--profile", profile, "--format", "json"],
        capture_output=True, timeout=20, check=False,
    )
    if result.stderr or result.returncode not in (0, 1):
        raise RuntimeError((result.returncode, result.stderr.decode()))
    output = json.loads(result.stdout)
    return main_signature(output), output


def removed_required(before, after, oracle):
    return list(((sites(before) - sites(after)) - (sites(before) - sites(oracle))).elements())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--r1-exe", type=Path, required=True)
    parser.add_argument("--case", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--sample", type=Path, required=True)
    parser.add_argument("--discriminators", type=Path, required=True)
    args = parser.parse_args()
    adjudication = load("ifjoinrecord-r2-v2-adjudication.json")
    extra = load("c3-r2-extra-members.json")
    supported = [{"origin": "corpus", **row} for row in adjudication["rows"]]
    supported.extend({"origin": row["mode"], **row} for row in extra
                     if row["class"] == "G1_SHARED_CONSTRUCTOR_RESERVATION")
    assert len(supported) == 852
    verified = []
    for row in supported:
        assert digest(row["source"].encode("utf-8")) == row["source_sha256"]
        before = row.get("before", row.get("r1"))
        old = row.get("after", row.get("r2"))
        expected = row["oracle"]
        after, _ = run(args.candidate_exe, row["profile"], row["source"], args.case)
        if before != row.get("main", before):
            raise AssertionError(f"R1/main provenance changed: {row['rows']}")
        required_old = removed_required(before, old, expected)
        required_new = removed_required(before, after, expected)
        additions = list((sites(after) - sites(before)).elements())
        record_additions = list((records(after) - records(before)).elements())
        required_records = list(((records(before) - records(after))
                                 - (records(before) - records(expected))).elements())
        verified.append({
            "origin": row["origin"], "rows": row["rows"], "profile": row["profile"],
            "source_sha256": row["source_sha256"],
            "old_required_site_removed": required_old,
            "new_required_site_removed": required_new,
            "new_added_sites": additions,
            "new_added_records": record_additions,
            "new_required_records_removed": required_records,
            "r1_to_new_sites": list((sites(before) - sites(after)).elements()),
            "r1_to_new_records": sum((records(before) - records(after)).values()),
            "new_changed": after != before,
        })
    old_bad = [row for row in verified if row["old_required_site_removed"]]
    new_bad = [row for row in verified if row["new_required_site_removed"]]
    added = [row for row in verified if row["new_added_sites"]]
    record_bad = [row for row in verified if row["new_required_records_removed"]]
    record_added = [row for row in verified if row["new_added_records"]]
    repairs = [row for row in verified if row["r1_to_new_sites"]]
    supported_by_rows = {tuple(row["rows"]): row for row in supported}
    discriminators = []
    for row in old_bad:
        source = supported_by_rows[tuple(row["rows"])]["source"]
        for code, (start, end) in row["old_required_site_removed"]:
            discriminators.append((row["rows"][0], row["profile"], source,
                                   code, start, end))
    # B's two seeded draws are repeated sources from the extra pool.
    for fragment in ("2026112403.json:1866", "2026112401.json:1222:alpha"):
        repeated = next(item for item in discriminators if fragment in item[0])
        discriminators.append(("b35-sample:" + repeated[0], *repeated[1:]))
    assert len(discriminators) == 17
    args.discriminators.write_text("".join("\t".join(map(str, item)) + "\n"
                                           for item in discriminators), encoding="utf-8")

    # The new blind sample uses G1 cases without a complete oracle and H1
    # cases inherited from C2. The oracle columns are deliberately omitted.
    blind_g1 = []
    unmodeled = []
    for row in adjudication["problems"]:
        assert digest(row["source"].encode("utf-8")) == row["source_sha256"]
        after, _ = run(args.candidate_exe, row["profile"], row["source"], args.case)
        assert not (records(after) - records(row["before"])), row["rows"]
        unmodeled.append((row, after))
        if sites(row["before"]) - sites(after):
            blind_g1.append(row)
    h1 = [row for row in extra if row["class"] == "H1_C2_INHERITED_E0103_REMOVAL"]
    assert len(h1) == 95 and len(blind_g1) >= 30
    assert all(digest(row["source"].encode("utf-8")) == row["source_sha256"]
               for row in h1)
    h1_results = [(row, run(args.candidate_exe, row["profile"], row["source"],
                            args.case)[0]) for row in h1]
    assert all(after == row["r1"] for row, after in h1_results)
    old_unique = {(row["profile"], row["source_sha256"]) for row in supported}
    old_unique.update((row["profile"], row["source_sha256"])
                      for row in adjudication["problems"] + h1)
    new_g1_unique = {(row["profile"], row["source_sha256"])
                     for row in verified if row["new_changed"]}
    new_g1_unique.update((row["profile"], row["source_sha256"])
                         for row, after in unmodeled if after != row["before"])
    new_h1_unique = {(row["profile"], row["source_sha256"])
                     for row, after in h1_results if after != row["main"]}
    assert not new_g1_unique & new_h1_unique
    rng = random.Random(SEED)
    chosen = [("G1", row) for row in rng.sample(sorted(blind_g1,
                    key=lambda row: (row["source_sha256"], row["profile"])), 30)]
    chosen += [("H1_C2_HEREDADA", row) for row in rng.sample(sorted(h1,
                    key=lambda row: (row["source_sha256"], row["profile"])), 10)]
    sample_rows = []
    for classification, row in chosen:
        main_sig, main_output = run(args.main_exe, row["profile"], row["source"], args.case)
        r1_sig, r1_output = run(args.r1_exe, row["profile"], row["source"], args.case)
        candidate_sig, candidate_output = run(args.candidate_exe, row["profile"],
                                               row["source"], args.case)
        assert main_sig == row.get("before", row.get("main"))
        assert r1_sig == row.get("before", row.get("r1")) or classification.startswith("H1")
        sample_rows.append({
            "class": classification, "rows": row["rows"], "profile": row["profile"],
            "source": row["source"], "source_sha256": row["source_sha256"],
            "main_output": main_output, "r1_output": r1_output,
            "r2_output": candidate_output,
            "main_sites": list(sites(main_sig).elements()),
            "r1_sites": list(sites(r1_sig).elements()),
            "r2_sites": list(sites(candidate_sig).elements()),
        })
    sample = {"schema": "i07c-c3-r2-sample3-v1", "seed": SEED,
              "main_sha256": digest(args.main_exe.read_bytes()),
              "r1_sha256": digest(args.r1_exe.read_bytes()),
              "r2_sha256": digest(args.candidate_exe.read_bytes()),
              "rows": sample_rows}
    args.sample.write_text(json.dumps(sample, indent=2) + "\n", encoding="utf-8")
    report = {"schema": "i07c-c3-r2-r36-site-audit-v1",
              "candidate_sha256": digest(args.candidate_exe.read_bytes()),
              "supported": len(verified), "old_required_site_removed": len(old_bad),
              "new_required_site_removed": len(new_bad), "new_added_sites": len(added),
              "new_required_records_removed": len(record_bad),
              "new_added_records": len(record_added),
              "r1_to_new_site_repairs": len(repairs),
              "r1_to_new_site_repairs_unique": len({
                  (row["profile"], row["source_sha256"]) for row in repairs}),
              "r1_to_new_site_repairs_lost": len(verified) - len(repairs),
              "old_changed_pairs_unique": len(old_unique),
              "new_changed_pairs_unique": len(new_g1_unique | new_h1_unique),
              "new_g1_pairs_unique": len(new_g1_unique),
              "h1_inherited_pairs_unique": len(new_h1_unique),
              "old_bad_rows": old_bad, "new_bad_rows": new_bad,
              "added_rows": added, "record_bad_rows": record_bad,
              "record_added_rows": record_added, "verified": verified,
              "blind_g1_pool": len(blind_g1), "sample_rows": len(sample_rows)}
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("supported",
          "old_required_site_removed", "new_required_site_removed", "new_added_sites",
          "r1_to_new_site_repairs", "r1_to_new_site_repairs_lost",
          "old_changed_pairs_unique", "new_changed_pairs_unique",
          "blind_g1_pool", "sample_rows")}))
    if new_bad or added or record_bad or record_added:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
