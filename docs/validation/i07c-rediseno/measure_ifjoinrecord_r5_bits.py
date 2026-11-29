"""Collect D5 observations from a disposable, instrumented main/C2 binary.

The binary must print SOL71 lines at entry to Checker::branch_accept. This
script neither builds nor changes product. Run it under heavy-lock.
"""

import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROWS = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]


def compact(result):
    return {
        "outcome": result["outcome"]["kind"],
        "diagnosticos": [
            {
                "code": d["code"],
                "subcause": d["subcause"],
                "primary": [d["primary_span"]["start"], d["primary_span"]["end"]],
                "expected_type": d["data"].get("expected_type"),
                "found_type": d["data"].get("found_type"),
                "relations": [
                    {"role": rel["role"], "span": [rel["span"]["start"], rel["span"]["end"]]}
                    for rel in d["related_spans"]
                ],
            }
            for d in result["diagnostics"]
        ],
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    exe = args.exe.resolve()
    measured = []
    with tempfile.TemporaryDirectory(prefix="sol71-bits-", dir="C:/nexo-work/tmp") as tmp:
        for index, row in enumerate(ROWS):
            src = Path(tmp) / f"row-{index}.n"
            src.write_text(row["source"], encoding="ascii")
            result = subprocess.run(
                [str(exe), "check", str(src), "--profile", row["profile"], "--format", "json"],
                capture_output=True, text=True, timeout=30, check=False,
            )
            output = json.loads(result.stdout)
            assert compact(output) == row["expected_main"], index
            events = []
            for line in result.stderr.splitlines():
                if not line.startswith("SOL71|"):
                    continue
                parts = line.split("|", 13)
                assert len(parts) == 14, (index, line)
                events.append({
                    "start": int(parts[1]), "end": int(parts[2]),
                    "failed_join": int(parts[3]), "partial_normal": int(parts[4]),
                    "deferred": int(parts[5]), "divergent": int(parts[6]),
                    "pending_domain": int(parts[7]), "tainted": int(parts[8]),
                    "planning": int(parts[9]), "expected": int(parts[10]),
                    "prior_value_failed": int(parts[11]), "outcome_err": int(parts[12]),
                    "type_debug": parts[13],
                })
            assert events, index
            final = [e for e in events if e["planning"] == 0]
            assert final, index
            if "(if " in row["source"]:
                ifs = [e for e in final if "if " in row["source"][e["start"]:e["end"]]]
                assert ifs, index
                outer = max(ifs, key=lambda e: e["end"] - e["start"])
            else:
                outer = None
            measured.append({
                "index": index, "id": row["id"], "source_sha256": row["source_sha256"],
                "outer_if": outer, "final_events": final,
                "planning_events": len(events) - len(final),
            })
    data = {
        "schema": "ifjoinrecord-r5-main-bits-v1",
        "exe_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
        "rows": measured,
    }
    args.output.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(measured)} rows; {sum(r['outer_if'] is not None for r in measured)} if values; main JSON identical")


if __name__ == "__main__":
    main()
