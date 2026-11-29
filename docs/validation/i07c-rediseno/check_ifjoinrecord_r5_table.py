"""Generate and verify r5's documentary partition without running product."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
MAIN = json.loads((HERE / "r8-match-main.json").read_text(encoding="utf-8"))["rows"]
D6 = {r["index"]: r for r in json.loads((HERE / "r13-match-d6.json").read_text(encoding="utf-8"))["rows"]}
BITS = json.loads((HERE / "ifjoinrecord-r5-main-bits.json").read_text(encoding="utf-8"))["rows"]
NEW = {58, 60, 66, 70, 73, 75, 80, 81}
AMBIGUOUS = 67
spec = importlib.util.spec_from_file_location("r13_builder", HERE / "build_r13_d6.py")
r13 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r13)


def compact(output):
    return ", ".join(f"{d['code'].removeprefix('NX-E')}@{d['primary'][0]}"
                     for d in output["diagnosticos"]) or output["outcome"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="regenerate the checked table")
    args = parser.parse_args()
    assert len(MAIN) == len(BITS) == 103 and len(D6) == 15
    assert {r["index"] for r in BITS} == set(range(103))
    assert len(NEW - D6.keys()) == 8
    table = [
        "# I07c C3 r5 — reparto D18 y bits D5 medidos",
        "",
        "Las fuentes, SHA-256 y salidas completas de `main` están en `r8-match-main.json`. "
        "Los quince esperados completos D6 están en `r13-match-d6.json`. "
        "En las ocho filas nuevas, `ADR if aislado` es la derivación del oráculo "
        "sobre el `if` extraído, trasladada a offsets de `match`; el oráculo no modela "
        "el empalme `match` completo. La salida completa sigue siendo una obligación "
        "de diseño y validación, no una igualdad acreditada por esta tabla.",
        "",
        "Bits: F=FailedJoin, P=PartialNormal, D=Deferred, V=Divergent, "
        "Q=PendingDomain, T=tainted, E=expected, X=Err; `—` indica valor sin `if`. "
        "La traza íntegra por pasada y tipo está en `ifjoinrecord-r5-main-bits.json`.",
        "",
        "| Fila | ID | main completo (código@inicio) | Esperado ADR / contrato | Estado D18 | D5 main FPDVQTEX |",
        "|---:|---|---|---|---|---|",
    ]
    records = []
    for index, row in enumerate(MAIN):
        assert hashlib.sha256(row["source"].encode("ascii")).hexdigest() == row["source_sha256"]
        assert BITS[index]["source_sha256"] == row["source_sha256"]
        if index == AMBIGUOUS:
            status = "ambigua→main"
            expected = row["expected_main"]
            text = "main exacto (D9; C5)"
        elif index in D6:
            status = "declarada D6"
            expected = D6[index]["proposed_r6_full_match"]
            assert D6[index]["expected_main"] == row["expected_main"]
            text = compact(expected)
        elif index in NEW:
            status = "declarada D18"
            isolated = r13.standalone_arm(row["source"])
            derived = r13.oracle.derive(isolated)
            assert not derived.get("error") and not derived.get("unmodeled") and not derived.get("no_fijado"), index
            mapped = r13.map_arm_diagnostics(row["source"], isolated, derived["diagnostics"])
            expected = {"if_isolated_mapped": [r13.derived_match_signature(d) for d in mapped]}
            text = "if aislado: " + compact({"diagnosticos": expected["if_isolated_mapped"], "outcome": "checked"})
        else:
            status = "main exacto"
            expected = row["expected_main"]
            text = "=main"
        event = BITS[index]["outer_if"]
        flags = ("".join(str(event[k]) for k in ("failed_join", "partial_normal", "deferred",
                                              "divergent", "pending_domain", "tainted",
                                              "expected", "outcome_err")) if event else "—")
        table.append(f"| {index} | `{row['id']}` | {compact(row['expected_main'])} | {text} | {status} | `{flags}` |")
        records.append({"index": index, "id": row["id"], "source_sha256": row["source_sha256"],
                        "status": status, "main": row["expected_main"], "expected": expected,
                        "bits": event})
    assert sum(r["status"].startswith("declarada") for r in records) == 22
    assert sum(r["status"] == "main exacto" for r in records) == 80
    assert sum(r["status"] == "ambigua→main" for r in records) == 1
    rendered = "\n".join(table) + "\n"
    target = HERE / "ifjoinrecord-r5-table.md"
    if args.write:
        target.write_text(rendered, encoding="utf-8")
    else:
        assert target.read_text(encoding="utf-8") == rendered, "r5 table differs from evidence; use --write to regenerate"
    print("103 rows: 14 D6 + 8 D18 declared, 80 main exact, 1 ambiguous to main; 88 legacy D5 rows")


if __name__ == "__main__":
    main()
