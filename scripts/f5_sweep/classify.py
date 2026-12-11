"""Clasificador de diferencias base vs candidato."""
from __future__ import annotations
import json, re
from collections import defaultdict

BAD = {"internal_error", "timeout", "non_json"}
CATS = ["internal_error nuevo", "perdida NETA (bloqueante)", "perdida de diagnostico de base", "correcto->distinto no explicado", "transicion esperada",
        "mejora", "divergencia debug/release", "divergencia check/run", "igual"]


def sig(r: dict):
    return (r.get("kind"), tuple((d["code"], d["sub"], d["span"]) for d in r.get("diags", [])),
            tuple(map(str, r.get("stdout", []))))


def short(r: dict) -> str:
    ds = ",".join(f"{d['code']}/{d['sub']}@{d['span']}" for d in r.get("diags", []))
    return f"{r.get('kind')}|x{r.get('exit')}|{ds}|{'/'.join(map(str, r.get('stdout', [])))}"


def _diags(r, drop_barrier=False):
    ds = r.get("diags", [])
    if drop_barrier:
        ds = [d for d in ds if d["code"] != "NX-E0006"]
    return tuple((d["code"], d["sub"], d["span"]) for d in ds)


def validate_rules(rules: list) -> None:
    for r in rules:
        bad = [k for k in r if k in ("allow_net_loss", "net_loss", "allow_net")]
        if bad:
            raise ValueError(f"regla {r.get('id')}: la perdida NETA es bloqueante y no admite reglas ({bad})")
    """Una regla con allow_loss=true debe justificarse con la clausula del ADR (campo adr) y un motivo (why)."""
    for r in rules:
        if r.get("allow_loss") is True and not (r.get("adr") and r.get("why")):
            raise ValueError(f"regla {r.get('id')}: allow_loss=true exige 'adr' (clausula) y 'why'")
        if r.get("reviewed_l06b") and (r.get("allow_loss") is not False or not r.get("adr")
                                      or not r.get("why") or not r.get("match", {}).get("role")):
            raise ValueError(f"regla {r.get('id')}: reviewed_l06b exige allow_loss=false, adr, why y role")


def diag_set(r: dict) -> set:
    """Diagnosticos del lenguaje (codigo, subcausa, inicio, fin del span primario).
    Se excluye NX-E0006 (capacidad pendiente de implementacion, andamiaje) en cualquier etapa: que un corte
    levante la barrera no es perdida de un diagnostico del lenguaje (la diferencia se revisa como transicion)."""
    return {(d["code"], d["sub"], d["span"], d.get("end")) for d in r.get("diags", [])
            if d["code"] != "NX-E0006"}


def _full(r: dict) -> set:
    """Como diag_set pero la barrera NX-E0006 (andamiaje) no cuenta: que se mueva o desaparezca no es un cambio del lenguaje."""
    return {(d["code"], d["sub"], d["span"], d.get("end")) for d in r.get("diags", []) if d["code"] != "NX-E0006"}


def _lost_added(b: dict, c: dict):
    """Codigos de los diagnosticos (con span) que la base tiene y el candidato no, y al reves."""
    fb, fc = _full(b), _full(c)
    return {x[0] for x in fb - fc}, {x[0] for x in fc - fb}


def _match(rule: dict, item: dict, b: dict, c: dict) -> bool:
    # lost_codes / added_codes (opcionales): codigos que la base tiene y el candidato no / al reves.
    # Si la regla los declara, la diferencia debe quedar contenida en ellos (una regla que permite perder E0103
    # no cubre que el candidato AÑADA E0103, y viceversa).
    src = item.get("src", "")
    for pat in rule.get("src_requires", []):      # la fuente DEBE casar con todos
        if not re.search(pat, src, re.DOTALL):
            return False
    for pat in rule.get("src_excludes", []):      # y NO casar con ninguno (p. ej. sintaxis diferida)
        if re.search(pat, src, re.DOTALL):
            return False
    base_codes = {d["code"] for d in b.get("diags", [])}
    if not set(rule.get("base_has_codes", [])) <= base_codes:    # p. ej. la base DEBE tener la barrera NX-E0006
        return False
    if set(rule.get("cand_lacks_codes", [])) & {d["code"] for d in c.get("diags", [])}:
        return False
    lost, added = _lost_added(b, c)
    if "lost_codes" in rule and not lost <= set(rule["lost_codes"]):
        return False
    if "added_codes" in rule and not added <= set(rule["added_codes"]):
        return False
    for k, v in rule.get("match", {}).items():
        have = item["axes"].get(k)
        if have not in (v if isinstance(v, list) else [v]):
            return False
    if "base_kind" in rule and b.get("kind") != rule["base_kind"]:
        return False
    if "cand_kind" in rule and c.get("kind") != rule["cand_kind"]:
        return False
    return True


def _reviewed_l06b(rule: dict, item: dict, b: dict, c: dict) -> bool:
    """Tres adjudicaciones con forma y spans comprobables; no cubren pérdidas generales."""
    kind = rule.get("reviewed_l06b")
    if not kind or not _match(rule, item, b, c):
        return False
    if b.get("kind") != "rejected" or c.get("kind") != "rejected":
        return False
    src = item.get("src", "")
    if kind == "moved_projection":
        shape = re.fullmatch(
            r"fn Main\(\)\{(?:let|var) a=\[\];(?:let b=move a;let c=b\[0\]\+1;|for x in move a\{let y=x;let c=y\+1;\})let t=(-a\[0\]|not a\[0\]);\}",
            src,
        )
        if not shape:
            return False
        at = src.rfind("a[0]")
        wanted = ("NX-E0102", "type_mismatch", at + 4) if shape.group(1).startswith("not") else ("NX-E0202", "definitely_consumed", at + 1)
        return (len(b.get("diags", [])) == 1 and len(c.get("diags", [])) == 1
                and b["diags"][0]["code"] == "NX-E0103"
                and b["diags"][0]["span"] == at
                and b["diags"][0]["end"] == at + 4
                and (c["diags"][0]["code"], c["diags"][0]["sub"], c["diags"][0]["end"]) == wanted
                and c["diags"][0]["span"] == at)
    for_match = re.search(r"\bfor x in \(*a\)*", src)
    if not for_match:
        return False
    before = b.get("diags", [])
    after = c.get("diags", [])
    if kind in ("deferred_to_l08", "capture_permission"):
        literal = re.search(r"\b(?:let|var) a=(?:\[\[\]\]|\[\]);", src)
        if not literal:
            return False
        empty = src.find("[]", literal.start(), literal.end())
        if not (len(before) == 1 and before[0]["code"] == "NX-E0103"
                and before[0]["span"] == empty and before[0]["end"] == empty + 2):
            return False
        if kind == "deferred_to_l08":
            at = for_match.start()
            return (len(after) == 1 and after[0]["code"] == "NX-E0006"
                    and after[0]["stage"] == "lower" and after[0]["span"] == at
                    and after[0]["end"] == at + 3)
        return (re.search(r"\[(?:edit|move) x\]", src) is not None and len(after) == 1
                and after[0]["code"] == "NX-E1105"
                and after[0]["sub"] == "permission_escalation")
    if kind == "nonscalar_unary":
        if not re.search(r"\b(?:let|var) a=(?:\[\[\]\]|\[None\]|\[Ok\(1\)\]);", src):
            return False
        operand = re.search(r"let c=(?:-|not )(?P<operand>x);", src)
        if not operand or len(before) != 1 or len(after) != 2:
            return False
        added = [d for d in after if d not in before]
        return (before[0]["code"] == "NX-E0103" and before[0] in after
                and len(added) == 1 and added[0]["code"] == "NX-E0103"
                and added[0]["span"] == operand.start("operand")
                and added[0]["end"] == operand.end("operand"))
    return False


def classify(item: dict, rules: list) -> list:
    """Devuelve lista de (categoria, detalle). Un programa puede dar varias."""
    R = item["results"]
    out = []
    for verb in ("check", "run"):
        for prof in ("debug", "release"):
            b, c = R[f"base-{prof}:{verb}"], R[f"cand-{prof}:{verb}"]
            if sig(b) == sig(c):
                continue
            tag = f"{prof}/{verb}"
            if c.get("kind") in BAD and b.get("kind") not in BAD:
                out.append(("internal_error nuevo", f"{tag}: base={short(b)} cand={short(c)}"))
            elif b.get("kind") in BAD and c.get("kind") not in BAD:
                out.append(("mejora", f"{tag}: base={short(b)} cand={short(c)}"))
            elif rule := next((r for r in rules if _reviewed_l06b(r, item, b, c)), None):
                out.append(("transicion esperada", f"{tag}: regla {rule['id']} (adjudicada con gemelo)"))
            elif len(diag_set(c)) < len(diag_set(b)):
                # PERDIDA NETA: el candidato da MENOS diagnosticos unicos que la base. Bloqueante y NO whitelisteable:
                # ninguna regla (ni allow_loss) se consulta; solo una PERMUTA (mismo numero) puede tener regla documentada.
                out.append(("perdida NETA (bloqueante)",
                            f"{tag}: base={len(diag_set(b))} cand={len(diag_set(c))} dx unicos; pierde="
                            f"{sorted(diag_set(b) - diag_set(c), key=str)} base={short(b)} cand={short(c)}"))
            elif diag_set(b) - diag_set(c):
                lost = sorted(diag_set(b) - diag_set(c), key=str)
                # Una perdida solo la whitelistea una regla que declare allow_loss=true (por defecto NO).
                rule = next((r for r in rules if r.get("allow_loss") is True and _match(r, item, b, c)), None)
                if rule:
                    out.append(("transicion esperada", f"{tag}: regla {rule['id']} (allow_loss)"))
                else:
                    out.append(("perdida de diagnostico de base",
                                f"{tag}: pierde={lost} base={short(b)} cand={short(c)}"))
            else:
                rule = next((r for r in rules if not r.get("reviewed_l06b") and _match(r, item, b, c)), None)
                if rule:
                    out.append(("transicion esperada", f"{tag}: regla {rule['id']}"))
                else:
                    out.append(("correcto->distinto no explicado",
                                f"{tag}: base={short(b)} cand={short(c)}"))
    for lab in ("base", "cand"):
        for verb in ("check", "run"):
            d, r = R[f"{lab}-debug:{verb}"], R[f"{lab}-release:{verb}"]
            if sig(d) != sig(r):
                out.append(("divergencia debug/release", f"{lab}:{verb} debug={short(d)} release={short(r)}"))
        ck, rn = R[f"{lab}-debug:check"], R[f"{lab}-debug:run"]
        if ck.get("kind") not in BAD and rn.get("kind") not in BAD and ck.get("diags"):
            if _diags(ck, drop_barrier=True) != _diags(rn, drop_barrier=True):
                out.append(("divergencia check/run", f"{lab} check={short(ck)} run={short(rn)}"))
    if not out:
        out.append(("igual", ""))
    return out


def report(items: list, rules: list) -> dict:
    counts = defaultdict(int)
    groups = defaultdict(list)
    rows = []
    for it in items:
        cl = classify(it, rules)
        for cat, det in cl:
            counts[cat] += 1
            if cat != "igual":
                groups[(cat, it["axes"]["role"] + " :: " + re.sub(r"@\d+", "", det.split(": ", 1)[-1]))].append((len(it["src"]), it, det))
        rows.append({"id": it["id"], "axes": it["axes"], "cls": cl})
    summary = []
    for (cat, role), lst in sorted(groups.items()):
        lst.sort(key=lambda x: (x[0], x[1]["id"]))
        n, it, det = lst[0]
        summary.append({"categoria": cat, "rol": role, "n": len(lst), "minimo": it["src"], "detalle": det})
    return {"total": len(items), "conteo": {k: counts.get(k, 0) for k in CATS},
            "grupos": summary, "filas": rows}


def to_md(rep: dict, meta: dict) -> str:
    L = ["# Barrido diferencial F5", "", "```json", json.dumps(meta, indent=1, sort_keys=True), "```", "",
         f"Programas: {rep['total']}", "", "| Categoria | n |", "|---|---|"]
    L += [f"| {k} | {v} |" for k, v in rep["conteo"].items()]
    L += ["", "## Grupos (rol x categoria) con programa minimo", ""]
    for g in rep["grupos"]:
        L += [f"### {g['categoria']} / {g['rol']} (n={g['n']})", "", "```", g["minimo"], "```", g["detalle"], ""]
    return "\n".join(L)
