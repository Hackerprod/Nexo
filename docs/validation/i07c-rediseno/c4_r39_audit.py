"""Read-only C4 contract/site audit. The oracle never takes candidate output as input."""
import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "docs/validation/i07c-rediseno"


def read(name):
    return json.loads((DATA / name).read_text(encoding="utf-8"))


def sites(ds):
    return sorted((x["code"], *x["primary"]) for x in ds)


def check(exe, src):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.n"
        path.write_text(src, encoding="ascii")
        proc = subprocess.run(
            [str(exe), "check", str(path), "--profile", "f0-0002-b-v2", "--format", "json"],
            capture_output=True, timeout=60,
        )
        value = json.loads(proc.stdout)
        if value.get("outcome") == "internal_error":
            raise RuntimeError((src, value))
        return sorted((x["code"], x["primary_span"]["start"], x["primary_span"]["end"])
                      for x in value["diagnostics"])


def oracle_batch(srcs):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "batch.json"
        path.write_text(json.dumps(srcs), encoding="utf-8")
        proc = subprocess.run(
            [sys.executable, "-B", str(ROOT / "scripts/i07c_rd_oracle.py"),
             "--batch", str(path)], capture_output=True, timeout=1200,
        )
        if proc.returncode:
            raise RuntimeError(proc.stderr.decode(errors="replace"))
        return json.loads(proc.stdout)


def contract(main_exe, c3_exe):
    gates = read("r9-commit-gates.json")
    directed = {x["id"]: x for x in read("r8-directed74.json")["rows"]}
    matrix = {x["id"]: x for x in read("r8-matrix45.json")["rows"]}
    rows = {}
    for kind, owners, table in (("D", gates["owner_directed"], directed),
                                ("M", gates["owner_matrix"], matrix)):
        for ident, owner in owners.items():
            if owner != "C4":
                continue
            item = table[ident]
            key = kind + ":" + ident
            expected = (item["expected_code_primary"] if kind == "D"
                        else sites(item["expected"]))
            rows[key] = dict(source=item["source"], source_sha256=item["source_sha256"],
                             expected=sorted(expected))
    oracle = oracle_batch({k: v["source"] for k, v in rows.items()})
    for key, row in rows.items():
        answer = oracle[key]
        row["oracle"] = (sites(answer["diagnostics"]) if not answer.get("unmodeled")
                         and not answer.get("no_fijado") else None)
        row["oracle_status"] = ("modeled" if row["oracle"] is not None else
                                "unmodeled/no_fijado")
        row["c3"] = check(c3_exe, row["source"])
        row["main"] = check(main_exe, row["source"])
        row["expected_equals_oracle"] = (row["oracle"] is not None and
                                         list(map(tuple, row["expected"])) == row["oracle"])
    return rows


def site_census():
    sources = {x["id"]: x for x in read("c4-constructor-cases.json")["rows"]}
    probed = read("c4-c3-reference-probe.json")["rows"]
    result = []
    for row in probed:
        expected = set(map(tuple, row["expected"]))
        observed = set(map(tuple, row["observed"]))
        e_non = {x for x in expected if x[0] != "NX-E0103"}
        o_non = {x for x in observed if x[0] != "NX-E0103"}
        if e_non == o_non:
            continue
        src = sources[row["id"]]["source"]
        projection = bool(re.search(r"\b[A-Za-z_]\w*\[\d+\]", src))
        missing = sorted(e_non - o_non)
        extra = sorted(o_non - e_non)
        if row["id"].startswith("RS1-") and not projection:
            cause = "RS1_STATUS"
        elif row["id"] == "M2-6":
            cause = "M2_STATUS"
        elif row["id"] == "W0-4":
            cause = "W0_CONSTRUCTOR_COMPLETION"
        else:
            cause = "BASE_SELECTOR_ELEMENT_CHAIN" if projection else "UNEXPLAINED"
        result.append(dict(id=row["id"], projection=projection, missing=missing,
                           extra=extra, cause=cause, source_sha256=hashlib.sha256(
                               src.encode("ascii")).hexdigest()))
    assert len(result) == 49, len(result)
    assert sum(x["projection"] for x in result) == 41
    assert [x["id"] for x in result if not x["projection"]] == [
        "M2-6", "RS1-0", "RS1-1", "RS1-2", "RS1-4", "RS1-5", "RS1-9", "W0-4"]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--main-exe", type=Path, required=True)
    parser.add_argument("--c3-exe", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = dict(schema="i07c-c4-r39-audit-v1", base_commit="4e6e2ba",
                main_sha256=hashlib.sha256(args.main_exe.read_bytes()).hexdigest(),
                c3_sha256=hashlib.sha256(args.c3_exe.read_bytes()).hexdigest(),
                contract=contract(args.main_exe, args.c3_exe), sites49=site_census())
    args.output.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("contract", len(data["contract"]), "sites", len(data["sites49"]))
