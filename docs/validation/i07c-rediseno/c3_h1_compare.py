"""Reproduce the ten frozen H1 sources against C2 and reduced C3."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

HISTORICAL = "d563086:docs/validation/i07c-rediseno/c3-r2-sample3-for-b.json"


def sites(output):
    return Counter((d["code"], d["primary_span"]["start"], d["primary_span"]["end"])
                   for d in output["diagnostics"])


def without_file(value):
    if isinstance(value, dict):
        return {key: without_file(item) for key, item in value.items() if key != "file"}
    if isinstance(value, list):
        return [without_file(item) for item in value]
    return value


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--c2", type=Path, required=True)
    parser.add_argument("--c3", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    blob = subprocess.check_output(["git", "show", HISTORICAL])
    sample = json.loads(blob)
    rows = [r for r in sample["rows"] if r["class"] == "H1_C2_HEREDADA"]
    assert len(rows) == 10
    output_rows = []
    with tempfile.TemporaryDirectory() as directory:
        source_file = Path(directory) / "case.n"
        for row in rows:
            assert hashlib.sha256(row["source"].encode()).hexdigest() == row["source_sha256"]
            source_file.write_text(row["source"], encoding="ascii")
            observed = []
            for binary in (args.c2, args.c3):
                proc = subprocess.run([str(binary), "check", str(source_file), "--profile", row["profile"],
                                       "--format", "json"], capture_output=True, timeout=30)
                assert not proc.stderr, proc.stderr
                observed.append({"exit": proc.returncode, "output": json.loads(proc.stdout)})
            assert observed[0] == observed[1], row["rows"]
            assert without_file(observed[0]["output"]) == without_file(row["r1_output"]), row["rows"]
            main_sites = sites(row["main_output"])
            c3_sites = sites(observed[1]["output"])
            removed = list((main_sites - c3_sites).elements())
            assert removed and all(code == "NX-E0103" for code, _, _ in removed), row["rows"]
            output_rows.append({"rows": row["rows"], "profile": row["profile"],
                                "source_sha256": row["source_sha256"], "main_minus_c3": removed,
                                "c2_equals_c3": True, "output_sha256": hashlib.sha256(
                                    json.dumps(observed[1], sort_keys=True).encode()).hexdigest()})
    result = {"historical_blob_sha256": hashlib.sha256(blob).hexdigest(),
              "c2_exe_sha256": hashlib.sha256(args.c2.read_bytes()).hexdigest(),
              "c3_exe_sha256": hashlib.sha256(args.c3.read_bytes()).hexdigest(),
              "rows": output_rows}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"H1 {len(rows)}/{len(rows)}: C2 == C3 == R1; main-minus-C3 only E0103")


if __name__ == "__main__":
    main()
