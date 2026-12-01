"""Compare all 90 frozen C4 sources with the independent ADR oracle."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def sites(diagnostics, primary):
    return Counter((d["code"], d[primary]["start"], d[primary]["end"])
                   if isinstance(d[primary], dict)
                   else (d["code"], d[primary][0], d[primary][1])
                   for d in diagnostics)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cases = json.loads((HERE / "c4-constructor-cases.json").read_text(encoding="utf-8"))["rows"]
    oracle = json.loads((HERE / "c4-constructor-oracle.json").read_text(encoding="utf-8"))
    rows = []
    totals = {"missing": 0, "extra": 0, "exact": 0}
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "case.n"
        for case in cases:
            path.write_text(case["source"], encoding="ascii")
            proc = subprocess.run([str(args.binary), "check", str(path), "--profile", case["profile"],
                                   "--format", "json"], capture_output=True, timeout=30)
            assert not proc.stderr, (case["id"], proc.stderr)
            actual = json.loads(proc.stdout)
            expected = oracle[case["id"]]
            assert not expected["unmodeled"] and not expected["no_fijado"]
            a = sites(actual["diagnostics"], "primary_span")
            e = sites(expected["diagnostics"], "primary")
            missing, extra = list((e - a).elements()), list((a - e).elements())
            totals["missing"] += len(missing)
            totals["extra"] += len(extra)
            totals["exact"] += not missing and not extra
            rows.append({"id": case["id"], "family": case["family"], "source_sha256": case["source_sha256"],
                         "expected": list(e.elements()), "observed": list(a.elements()),
                         "missing": missing, "extra": extra})
    report = {"binary_sha256": hashlib.sha256(args.binary.read_bytes()).hexdigest(),
              "case_blob_sha256": hashlib.sha256((HERE / "c4-constructor-cases.json").read_bytes()).hexdigest(),
              "oracle_blob_sha256": hashlib.sha256((HERE / "c4-constructor-oracle.json").read_bytes()).hexdigest(),
              "totals": totals, "rows": rows}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(totals))


if __name__ == "__main__":
    main()
