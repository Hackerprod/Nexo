"""Analisis por programa de las diferencias base vs candidato: neta / permuta / mixta / mejora y derivadas.

Uso: python -B -m scripts.f5_sweep.analyze_f4 OUT_DIR [OUT_DIR...] > report.md
Toma results.jsonl de cada directorio (salida de cli.py). Un programa se etiqueta con `check` debug (se cuentan aparte las
invocaciones donde el etiquetado difiere). NX-E0006 (barrera) no cuenta.
  igual         conjuntos iguales
  mejora        el candidato da MAS diagnosticos y conserva todos los de la base
  perdida neta  el candidato da MENOS diagnosticos y no conserva todos los de la base
  permuta       mismo numero, la base omitia X y el candidato omite Y (conjuntos distintos)
  mixta+        MAS diagnosticos pero pierde alguno de la base
  mixta-        MENOS diagnosticos pero conserva todos... (base ⊆ cand imposible) -> se llama perdida neta
Derivadas: en roles de consumidor exterior (ridx_outer_*/widx_outer_*) un diagnostico perdido cuyo span cae FUERA del selector.
"""
from __future__ import annotations
import collections, json, sys
from pathlib import Path
from . import gen, classify

EX = {e[0]: e[1] for e in gen.EXPRS}


def dset(r):
    return {(d["code"], d["sub"], d["span"], d.get("end")) for d in r.get("diags", []) if d["code"] != "NX-E0006"}


def label(b, c):
    B, C = dset(b), dset(c)
    if B == C:
        return "igual"
    lost, added = B - C, C - B
    if not lost:
        return "mejora"
    if len(C) > len(B):
        return "mixta+ (mas diagnosticos pero pierde alguno)"
    if len(C) == len(B):
        return "permuta"
    return "perdida neta"


def selector_span(it):
    ax = it["axes"]
    e = gen.NEST[ax["nest"]].replace("{E}", EX[ax["expr"]])
    k = it["src"].find("[" + e + "]")
    return (k + 1, k + 1 + len(e)) if k >= 0 else None


def main(dirs):
    out = ["# Analisis F4/B1 (base vs candidato)", ""]
    for d in dirs:
        meta = json.loads((Path(d) / "meta.json").read_text())
        items = [json.loads(l) for l in (Path(d) / "results.jsonl").read_text(encoding="utf-8").splitlines()]
        out += [f"## {d}", "", "```json", json.dumps({k: meta[k] for k in ("seed", "limit", "roles", "exprs", "apis", "count", "corpus_sha256")
                                                      if k in meta}, indent=1), "```", ""]
        by = collections.Counter(); grp = collections.defaultdict(list); inconsistent = 0
        derived = collections.Counter(); dgrp = collections.defaultdict(list)
        std = collections.Counter()
        for it in items:
            R = it["results"]
            lab = label(R["base-debug:check"], R["cand-debug:check"])
            labs = {label(R[f"base-{p}:{v}"], R[f"cand-{p}:{v}"]) for p in ("debug", "release") for v in ("check", "run")}
            if len(labs) > 1:
                inconsistent += 1
            by[lab] += 1
            for c, _ in classify.classify(it, json.loads(Path("scripts/f5_sweep/transitions.json").read_text(encoding="utf-8"))):
                std[c] += 1
            if lab != "igual":
                grp[(it["axes"]["role"], lab)].append(it)
            if it["axes"]["role"].startswith(("ridx_outer", "widx_outer")) and lab != "igual":
                sp = selector_span(it)
                B, C = dset(R["base-debug:check"]), dset(R["cand-debug:check"])
                for x in sorted(B - C, key=str):
                    inside = sp is not None and sp[0] <= x[2] and (x[3] or x[2]) <= sp[1]
                    kind = "en el selector" if inside else "DERIVADA (fuera del selector)"
                    derived[(it["axes"]["role"], kind, x[0] + "/" + str(x[1]))] += 1
                    dgrp[(it["axes"]["role"], kind, x[0] + "/" + str(x[1]))].append(it)
        out += [f"Programas: {len(items)}. Etiquetado distinto entre las 4 invocaciones (debug/release x check/run): {inconsistent}.", "",
                "| Clase por programa | n |", "|---|---|"] + [f"| {k} | {v} |" for k, v in sorted(by.items())]
        out += ["", "Clases del clasificador estandar (por invocacion):", "", "| Clase | n |", "|---|---|"] + [f"| {k} | {v} |" for k, v in sorted(std.items())]
        out += ["", "### Minimos por (rol, clase)", ""]
        for (role, lab), lst in sorted(grp.items()):
            lst.sort(key=lambda i: (len(i["src"]), i["id"]))
            m = lst[0]; R = m["results"]
            def sh(r): return "; ".join(f"{c}@{s}-{e}" for c, _, s, e in sorted(dset(r), key=lambda x: x[2]))
            out += [f"- **{role} / {lab}** (n={len(lst)}): `{m['src']}`  base[{sh(R['base-debug:check'])}] cand[{sh(R['cand-debug:check'])}]"]
        if derived:
            out += ["", "### Diagnosticos perdidos por consumidor exterior del selector (derivados)", "", "| Rol | Donde | Codigo | n | Minimo |", "|---|---|---|---|---|"]
            for k, n in sorted(derived.items()):
                m = min(dgrp[k], key=lambda i: (len(i["src"]), i["id"]))
                out.append(f"| {k[0]} | {k[1]} | {k[2]} | {n} | `{m['src']}` |")
        out.append("")
    print("\n".join(out))


if __name__ == "__main__":
    main(sys.argv[1:])
