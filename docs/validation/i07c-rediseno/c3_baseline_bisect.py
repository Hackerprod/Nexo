#!/usr/bin/env python3
"""Reproduce the C3 reduced witnesses at C2, P1a and P2a.

This is a directed D9/D12 audit. The complete corpus gate remains separate.
"""

import argparse
import hashlib
import json
import re
from pathlib import Path

import candidate_gate as gate

HERE = Path(__file__).resolve().parent
WITNESSES = (
    ("D-first", "751df13162a67f44386f61f03b84c35733265ee895f26a41921f021b5acc1027"),
    ("D-constructor", "5e4e780b731b307000058e02d89cbbbe91d5f4e5d4697e890f7e4fe1e097af5d"),
    ("A-unmodeled", "23bccf08e2a3d17d12183d899681edec9bd25bdf5a23c9622cefb14d09a6a53b"),
    ("W1-origin", "5423dca034efe78115c96c5aad3809c1d049bfc522e2f0d04dcc607d440478a8"),
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("main", "c2", "p1", "p2", "case", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    document = (HERE / "c3-c65-d12-blockers-v16.md").read_text(encoding="utf-8")
    sources = re.findall(r"```nexo\n([^\n]+)\n```", document)
    assert len(sources) == len(WITNESSES)
    binaries = {name: getattr(args, name) for name in ("main", "c2", "p1", "p2")}
    report = {"schema": "i07c-c3-baseline-bisect-v1", "binaries": {
        name: gate.sha(path) for name, path in binaries.items()}, "witnesses": []}
    for (ident, expected_sha), source in zip(WITNESSES, sources):
        assert hashlib.sha256(source.encode("ascii")).hexdigest() == expected_sha
        derived = gate.oracle.derive(source)
        outputs = {name: gate.execute(path, source, "f0-0002-b-v2", args.case)
                   for name, path in binaries.items()}
        classes = {name: gate.classify(outputs["main"], outputs[name], derived)
                   for name in ("c2", "p1", "p2")}
        report["witnesses"].append({
            "id": ident, "bytes": len(source), "source_sha256": expected_sha,
            "derived": {key: derived.get(key) for key in
                        ("error", "unmodeled", "no_fijado", "d_optional", "diagnostics")},
            "classes": classes,
            "first_difference": next((name for name in ("p1", "p2")
                                      if outputs[name] != outputs["c2"]), None),
            "projected": {name: gate.signature(output) for name, output in outputs.items()},
            "full_sha256": {name: hashlib.sha256(json.dumps(
                gate.canonical(output), sort_keys=True).encode("utf-8")).hexdigest()
                for name, output in outputs.items()},
        })
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")
    for row in report["witnesses"]:
        print(row["id"], row["classes"], row["first_difference"])


if __name__ == "__main__":
    main()
