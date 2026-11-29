#!/usr/bin/env python3
"""Transfer frozen C2 cross/iteration reports through full byte identity."""

import argparse
import gzip
import hashlib
import json
from pathlib import Path

from c2_perf_identity import universe

HERE = Path(__file__).resolve().parent
EXPECTED_ROWS = 151188
EXPECTED_PAIRS = 145049


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    raw = path.read_bytes()
    return json.loads(gzip.decompress(raw) if path.suffix == ".gz" else raw)


def write(path, data):
    path.write_bytes(gzip.compress((json.dumps(data, indent=2, ensure_ascii=True)
                                    + "\n").encode("utf-8"), mtime=0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--new-identity", type=Path, required=True)
    parser.add_argument("--candidate-exe", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    old_identity_path = HERE / "c2-perf-d14-identity-corpus.json"
    old_identity = read(old_identity_path)
    new_identity = read(args.new_identity)
    old_sha = old_identity["candidate_sha256"]
    new_sha = sha(args.candidate_exe)
    for label, identity in (("old", old_identity), ("new", new_identity)):
        if (not identity.get("complete") or identity.get("mode") != "corpus"
                or identity.get("rows") != EXPECTED_ROWS
                or identity.get("unique_pairs") != EXPECTED_PAIRS
                or identity.get("failures")):
            parser.error(f"{label} corpus identity incomplete")
    if (old_identity["baseline_sha256"] != new_identity["baseline_sha256"]
            or new_identity["candidate_sha256"] != new_sha):
        parser.error("identities do not use the same Luna binary or new candidate")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    sources = {}
    outputs = {}
    for kind in ("cross", "iteration"):
        previous = HERE / f"c2-perf-d14-{kind}.json.gz"
        report = read(previous)
        if not report.get("complete") or report.get("candidate_sha256") != old_sha:
            parser.error(f"{kind} report is not the proven old candidate")
        if kind == "cross" and (len(report.get("class_by_row", {})) != EXPECTED_ROWS
                                or len(report.get("corpora", {})) != 20
                                or report.get("failures")):
            parser.error("cross report incomplete")
        if kind == "iteration" and (len(report.get("rows", {})) != 120
                                    or report.get("members")):
            parser.error("iteration report incomplete")
        if kind == "iteration":
            corpus_sources = {
                (profile, hashlib.sha256(program.encode("utf-8")).hexdigest())
                for _, profile, program in universe("corpus")
            }
            if any((row["profile"], row["source_sha256"]) not in corpus_sources
                   for row in report["rows"].values()):
                parser.error("historical iteration is not covered by corpus identity")
        report["candidate_sha256"] = new_sha
        destination = args.output_dir / f"derived-{kind}.json.gz"
        write(destination, report)
        sources[kind] = {"path": previous.name, "sha256": sha(previous)}
        outputs[kind] = {"path": destination.name, "sha256": sha(destination)}
    provenance = {
        "schema": "i07c-c2-d14-transitive-report-v1",
        "method": "each candidate has full CLI byte identity to the same Luna binary on the same frozen corpus; frozen reports transferred without rerunning cross/iteration",
        "transcript_note": "transcript hashes include per-thread temporary filenames in diagnostic spans and are not comparable across independent runs",
        "old_identity_sha256": sha(old_identity_path),
        "new_identity_sha256": sha(args.new_identity),
        "luna_sha256": new_identity["baseline_sha256"],
        "old_candidate_sha256": old_sha,
        "new_candidate_sha256": new_sha,
        "old_equal_transcript_sha256": old_identity["equal_transcript_sha256"],
        "new_equal_transcript_sha256": new_identity["equal_transcript_sha256"],
        "rows": EXPECTED_ROWS,
        "unique_pairs": EXPECTED_PAIRS,
        "sources": sources,
        "outputs": outputs,
    }
    (args.output_dir / "derivation.json").write_text(
        json.dumps(provenance, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    print("transferred cross and iteration by full byte identity", EXPECTED_ROWS,
          "rows", EXPECTED_PAIRS, "pairs")


if __name__ == "__main__":
    main()
