#!/usr/bin/env python3
"""Publish a new blind sample with actual main/R1/R2 outputs and fixed seed."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import subprocess

from sweep_ifjoinrecord_r37 import CONDITIONS, SEED, fixed, generated
from c2_perf_identity import universe

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sites(output):
    return list(Counter((d["code"], d["primary_span"]["start"],
                         d["primary_span"]["end"]) for d in output["diagnostics"]).elements())


def run(exe, profile, source, case):
    case.write_bytes(source.encode("utf-8"))
    result = subprocess.run([str(exe), "check", str(case), "--profile", profile,
                              "--format", "json"], capture_output=True, timeout=20)
    assert result.returncode in (0, 1) and not result.stderr, (result.returncode, result.stderr)
    return json.loads(result.stdout)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ("main", "r1", "r2"):
        ap.add_argument(f"--{name}-exe", type=Path, required=True)
    ap.add_argument("--case", type=Path, required=True)
    ap.add_argument("--output", type=Path, required=True)
    args = ap.parse_args()
    rng = random.Random(SEED)
    old = json.loads((HERE / "c3-r2-members.json").read_text(encoding="utf-8"))
    prior = json.loads((HERE / "c3-r2-sample3-for-b.json").read_text(encoding="utf-8"))
    excluded = {row["source_sha256"] for row in prior["rows"]}
    pool = [r for r in old if r["source_sha256"] not in excluded]
    rng.shuffle(pool)
    wanted = {row["rows"][0] for row in pool}
    sources = {ident: (profile, source) for ident, profile, source in universe("corpus")
               if ident in wanted}
    assert len(sources) == len(wanted)
    rows = []

    def add(classification, ident, profile, source):
        outputs = {name: run(getattr(args, f"{name}_exe"), profile, source, args.case)
                   for name in ("main", "r1", "r2")}
        rows.append({"class": classification, "id": ident, "profile": profile,
                     "source": source, "source_sha256": sha(source.encode("utf-8")),
                     **{f"{name}_output": output for name, output in outputs.items()},
                     **{f"{name}_sites": sites(output) for name, output in outputs.items()}})
        return outputs

    for row in pool:
        ident = row["rows"][0]
        profile, source = sources[ident]
        assert profile == row["profile"] and sha(source.encode("utf-8")) == row["source_sha256"]
        outputs = add("G1_NEW", ident, profile, source)
        if outputs["r1"] == outputs["r2"]:
            rows.pop()
        if len(rows) == 40:
            break
    assert len(rows) == 40
    chosen = [(name, source) for name, source in fixed()
              if name in ("B-r36-M1", "B-r36-M2")]
    all_rows, _ = generated(100_000)
    for name, source in all_rows:
        if not name.startswith("generated-"):
            continue
        index = int(name.split("-")[1]) - 1
        if index % 3 != 1 or 1 + (index // 3) % 4 < 2:
            continue
        if "else (if" not in source:
            continue
        start = source.index("let a0=") + len("let a0=")
        end = source.index(";", start)
        later = source[:start] + "(if p then 2 else " + source[start:end] + ")" + source[end:]
        chosen.append((name + "-later", later))
        if len(chosen) == 10:
            break
    assert len(chosen) == 10
    for name, source in chosen:
        add("FAILED_CONDITION_LATER", name, "f0-0002-b-v2", source)
    assert len(rows) == 50 and len({row["source_sha256"] for row in rows}) == 50
    report = {"schema": "i07c-c3-r2-sample4-v1", "seed": SEED,
              "profile_notes": {"condition_classes": list(CONDITIONS),
                                "oracle_column": "withheld for B's independent derivation"},
              "sha256": {name: sha(getattr(args, f"{name}_exe").read_bytes())
                         for name in ("main", "r1", "r2")},
              "rows": rows}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("sample", len(rows), "G1", 40, "failed condition later", 10, flush=True)


if __name__ == "__main__":
    main()
