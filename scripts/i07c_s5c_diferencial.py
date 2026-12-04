#!/usr/bin/env python3
"""Diferencial sin muestreo de I07c-S5c (familia de uniones `if` con ancla pendiente).

NO clasifica por criterio propio: compara cada binario con el oraculo independiente
`scripts/i07c_s5c_oraculo.py` (derivado solo del ADR) y lista las diferencias entre binarios con el resultado del
oraculo al lado; la clasificacion (MEJORA DERIVADA / IGUAL AL ORACULO / DEFECTO) la fijan estas reglas mecanicas,
nunca el candidato:
  MEJORA DERIVADA   el candidato coincide con el oraculo (N: codigo, subcausa, primario, tipos, relacion,
                    cardinalidad y ORDEN ESTRICTO §13.9) y la base no.
  IGUAL AL ORACULO  base y candidato difieren solo en un campo que el oraculo tambien fija y el candidato lo cumple
                    sin que la base lo hiciera en N (reservado: no aparece si no hay diferencia de relacion sola).
  DEFECTO           el candidato no coincide con el oraculo (haya o no diferencia con la base); fallo del proceso
                    (panico, internal_error, InvalidIr, cuelgue); `check` y `run` divergentes.
  SIN-CLASIFICAR    cualquier diferencia que no encaje en lo anterior (debe ser 0).
Los diagnosticos D/V (`d_optional` del oraculo) no cuentan como «no previstos». Si el oraculo devuelve `unmodeled`
no vacio en un programa de la familia, el diferencial FALLA.

Subcomandos (solo biblioteca estandar):
  freeze  [--seed S] [--out DIR]      escribe el manifiesto del corpus (semilla, recuento, SHA-256)
  verify  [--seed S] [--out DIR]      regenera el corpus y comprueba el manifiesto
  run --base EXE --cand EXE [--v6 EXE] [--profile P] [--verbs check,run] [--subset NOMBRE] [--jobs N]
      [--shard I/N] [--limit N] --out RESULTADO.json
  report RESULTADO.json [--table N]   tabla de diferencias clasificadas
El corpus se regenera de forma determinista (semilla); el manifiesto fija SHA-256 de `id\\0fuente\\0` en orden.
"""
import argparse
import hashlib
import itertools
import json
import os
import random
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import i07c_s5c_oraculo as ORA  # noqa: E402

SEED = 7391045882
OUT_DIR = os.path.join(HERE, "..", "docs", "validation", "i07c-s5c")
PRE = "fn Main(){let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];"
LEAVES = ["q", "r", "1", "2", "ar", "aar", "r3", "[q,r]", "r[0]"]
PROFILES = ["f0-0002-b-v2", "f0-0003-b-v1", "f0-0005-b-v1"]
# asignacion posterior/previa sobre `q` o `r`: (texto, posicion) posicion en {"after", "before"}
ASSIGN = [None, ("[[ar]]", "after"), ("[true]", "after"), ("[[ar]]", "before")]
DECL = {"q": ["var q=[];", "var q=[1];"], "r": ["var r=[];", "var r=[[1]];"]}
# guardas de la aclaracion T5 (ADR lagunas): fuera de la familia, deben ser identicas entre base y candidato
T5_GUARDS = [
    "fn Main(){let a=[true+1,true];}",
    "fn Main(){let a=[true+1,true,1];}",
    "fn Main(){let x=1;let a=[x+1,true,1];}",
    "fn Main(){var r=[];r=[true+1];}",
    "fn Main(){let a=[(if 0 then 1 else 2),true,1];}",
]


def shapes(n):
    """Todos los arboles binarios de `if` con n hojas; `#` marca una hoja, en orden fuente."""
    if n == 1:
        return ["#"]
    out = []
    for k in range(1, n):
        for a in shapes(k):
            for b in shapes(n - k):
                out.append("(if p then %s else %s)" % (a, b))
    return out


def fill(shape, leaves):
    it = iter(leaves)
    return "".join(next(it) if ch == "#" else ch for ch in shape)


def uses(leaves):
    u = set()
    for leaf in leaves:
        if leaf in ("q", "r"):
            u.add(leaf)
        elif leaf == "[q,r]":
            u |= {"q", "r"}
        elif leaf == "r[0]":
            u.add("r")
    return sorted(u)


def program(leaves, shape, decl, assign, var):
    s = PRE + "".join(decl)
    union = "let a0=%s;" % fill(shape, leaves)
    asg = "%s=%s;" % (var, assign[0]) if assign else ""
    if assign and assign[1] == "before":
        s += asg + union
    else:
        s += union + asg
    return s + "}"


LEAVES4 = ["q", "r", "1", "ar", "[q,r]"]


def family():
    """Generador determinista. 2 y 3 hojas: completo (9 hojas, declaracion pendiente y concreta, las cuatro
    opciones de asignacion sobre cada variable usada). 4 hojas (profundidad 3): las dos cadenas (derecha e izquierda)
    con las 9 hojas, declaracion pendiente y asignacion {ninguna, compatible, incompatible} tras la union; las otras
    formas con las hojas {q, r, 1, ar, [q,r]} y todas las opciones (recorte de coste declarado en el informe)."""
    four = shapes(4)
    chains = (four[0], four[-1])
    for n in (2, 3, 4):
        for shape in shapes(n):
            reduced = n == 4 and shape not in chains
            alphabet = LEAVES4 if reduced else LEAVES
            for leaves in itertools.product(alphabet, repeat=n):
                u = uses(leaves)
                if not u:
                    continue
                decls = [DECL[v] if n < 4 or reduced else DECL[v][:1] for v in u]
                for dsel in itertools.product(*decls):
                    for var in u:
                        for assign in ASSIGN:
                            if assign is None and var != u[0]:
                                continue
                            if n == 4 and not reduced and (var != u[0] or (assign and assign[1] == "before")):
                                continue
                            yield "f%d" % n, program(leaves, shape, dsel, assign, var)


def permutations_family():
    """Barrido de permutaciones de 2 y 3 asignaciones (antes y despues de la union, compatibles e incompatibles)."""
    rhs = ["[[ar]]", "[true]", "[3]", "ar", "[]"]
    unions = ["(if p then q else (if p then r else 1))", "(if p then q else (if p then 1 else r))",
              "(if p then r else (if p then 1 else (if p then 2 else q)))", "(if p then (if p then q else r) else 1)",
              "(if p then [q,r] else (if p then r[0] else 1))"]
    names = ["q", "r"]
    for union in unions:
        for k in (2, 3):
            items = [(n, x) for n in names for x in rhs]
            for combo in itertools.permutations(items, k):
                for at in range(k + 1):
                    asg = ["%s=%s;" % c for c in combo]
                    body = "".join(asg[:at]) + "let a0=%s;" % union + "".join(asg[at:])
                    yield "perm%d" % k, PRE + "var q=[];var r=[];" + body + "}"


def fuzz_family(seed, count=4000):
    """Corpus de humo con semilla (sin oraculo fiable): uniones aleatorias de profundidad 1-3 con hojas, condiciones,
    asignaciones y ruido de tokens; solo exige que no haya panicos y que base y candidato coincidan o se adjudiquen."""
    rng = random.Random(seed)
    leaves = LEAVES + ["true", "[]", "[1,2]", "x", "ar[0]", "Len(r)", "[true]", "(1<2)", "q[0]", "r[1]"]
    conds = ["p", "true", "x", "(x<1)", "[r][0]", "false[x]"]

    def tree(depth):
        if depth == 0 or rng.random() < 0.25:
            return rng.choice(leaves)
        return "(if %s then %s else %s)" % (rng.choice(conds), tree(depth - 1), tree(depth - 1))

    out = []
    seen = set()
    while len(out) < count:
        src = "fn Main(){let x=1;let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];"
        names = [n for n in ("q", "r") if rng.random() < 0.8] or ["r"]
        src += "".join(rng.choice(DECL[n]) for n in names)
        stmts = ["let a%d=%s;" % (i, tree(rng.randint(1, 3))) for i in range(rng.randint(1, 2))]
        for n in names:
            if rng.random() < 0.7:
                stmts.insert(rng.randint(0, len(stmts)), "%s=%s;" % (n, rng.choice(["[[ar]]", "[true]", "[3]", "ar", "[]", "[r]", "aar"])))
        src += "".join(stmts) + "}"
        if rng.random() < 0.1:
            k = rng.randrange(len(src))
            src = src[:k] + src[k + 1:]
        if src not in seen:
            seen.add(src)
            out.append(src)
    return out


def build(seed):
    rng = random.Random(seed)
    items = [(c, s) for c, s in family()]
    perms = [(c, s) for c, s in permutations_family()]
    rng.shuffle(items)
    rng.shuffle(perms)
    out = [("g%d" % i, s, "t5") for i, s in enumerate(T5_GUARDS)]
    out += [("%s-%d" % (c, i), s, c) for i, (c, s) in enumerate(items)]
    out += [("%s-%d" % (c, i), s, c) for i, (c, s) in enumerate(perms)]
    out += [("fuzz-%d" % i, s, "fuzz") for i, s in enumerate(fuzz_family(seed))]
    return out


def sha(items):
    h = hashlib.sha256()
    for name, src, _ in items:
        h.update(name.encode() + b"\0" + src.encode("ascii") + b"\0")
    return h.hexdigest()


def manifest_path(seed, out):
    return os.path.join(out, "corpus-%d.json" % seed)


def cmd_freeze(args, verify):
    items = build(args.seed)
    m = {"seed": args.seed, "count": len(items), "sha256": sha(items),
         "subsets": {k: sum(1 for i in items if i[2] == k) for k in sorted({i[2] for i in items})},
         "encoding": "SHA-256 de id NUL fuente NUL en el orden de build(); regenerar con `freeze`/`verify`"}
    path = manifest_path(args.seed, args.out)
    if verify:
        old = json.load(open(path))
        ok = old["sha256"] == m["sha256"] and old["count"] == m["count"]
        print("verify", "OK" if ok else "FALLA", m["count"], m["sha256"])
        return 0 if ok else 1
    json.dump(m, open(path, "w"), indent=1)
    print(json.dumps(m, indent=1))
    return 0


# ----------------------------------------------------------------------------------------------------------------
def norm_diag(d):
    rel = [(r["span"]["start"], r["span"]["end"]) for r in d.get("related_spans", []) if r.get("role") == "expected_type"]
    data = d.get("data") or {}
    ps = d["primary_span"]
    return (ps["start"], ps["end"], d["code"], d.get("subcause") or "", data.get("expected_type") or "",
            data.get("found_type") or "", rel[0] if rel else None)


def run_one(exe, source, profile, verb, tmp):
    fd, path = tempfile.mkstemp(suffix=".n", dir=tmp)
    os.write(fd, source.encode("ascii"))
    os.close(fd)
    try:
        p = subprocess.run([exe, verb, path, "--profile", profile, "--format", "json"], capture_output=True, timeout=120)
    except subprocess.TimeoutExpired:
        return {"fail": "timeout"}
    finally:
        os.remove(path)
    try:
        j = json.loads(p.stdout.decode("utf-8"))
    except Exception:
        return {"fail": "no-json exit=%s %s" % (p.returncode, p.stderr[-200:].decode("utf-8", "replace"))}
    if p.returncode not in (0, 1):
        return {"fail": "exit=%s" % p.returncode}
    ds = j.get("diagnostics") or []
    for d in ds:
        if d["code"] in ("NX-E9999",) or "internal" in (d.get("rule") or "") or "InvalidIr" in json.dumps(d):
            return {"fail": "internal: %s" % d["code"]}
    return {"kind": j["outcome"]["kind"], "diags": [norm_diag(d) for d in ds], "rc": p.returncode}


def oracle_expect(source):
    r = ORA.derive(source)
    exp = [(d["primary"][0], d["primary"][1], d["code"], d["subcause"] or "", d["expected_type"] or "",
            d["found_type"] or "", tuple(d["rel_expected"]) if d.get("rel_expected") else None)
           for d in r["diagnostics"]]
    exp.sort(key=lambda x: x[:4])
    opt = {(d["primary"][0], d["primary"][1], d["code"], d["subcause"] or "") for d in r.get("d_optional", [])}
    return exp, opt, r["unmodeled"], r.get("error")


def as_tuple(x):
    return (x[0], x[1], x[2], x[3], x[4], x[5], tuple(x[6]) if x[6] else None)


def n_level(diags):
    """N: primario, codigo, subcausa, tipos; cardinalidad y orden estricto (13.9) por la lista misma."""
    return [as_tuple(d)[:6] for d in diags]


def split_oracle(res, exp, opt):
    """Devuelve (n_ok, rel_ok). Los D/V del oraculo (`d_optional`) no cuentan como no previstos."""
    if "fail" in res:
        return False, False
    got = [as_tuple(d) for d in res["diags"]]
    core = [g for g in got if not (g[:4] in opt and g not in exp)]
    return n_level(core) == n_level(exp), [g[6] for g in core] == [e[6] for e in exp]


def _bag(items):
    bag = {}
    for it in items:
        bag[it] = bag.get(it, 0) + 1
    return bag


def _minus(a, b):
    """Multiconjunto a - b."""
    out = dict(a)
    for k, v in b.items():
        if k in out:
            out[k] -= v
            if out[k] <= 0:
                del out[k]
    return out


def _subset(a, b):
    return all(b.get(k, 0) >= v for k, v in a.items())


def partial_improvement(base_diags, cand_diags, exp, opt):
    """El candidato no introduce ningun diagnostico erroneo (extra) ni pierde ninguno que la base acertara, y esta
    estrictamente mas cerca del oraculo en N (multiconjunto: sobrantes y faltantes), sin contar D/V."""
    want = _bag(n_level(exp))
    def side(diags):
        got = [as_tuple(d) for d in diags]
        got = [g for g in got if not (g[:4] in opt and g not in exp)]
        bag = _bag(n_level(got))
        return _minus(bag, want), _minus(want, bag)
    b_extra, b_missing = side(base_diags)
    c_extra, c_missing = side(cand_diags)
    return (_subset(c_extra, b_extra) and _subset(c_missing, b_missing)
            and (sum(c_extra.values()) + sum(c_missing.values()) < sum(b_extra.values()) + sum(b_missing.values())))


def cmd_run(args):
    items = build(args.seed)
    if args.subset:
        items = [i for i in items if i[2] in args.subset.split(",")]
    if args.shard:
        k, n = map(int, args.shard.split("/"))
        items = items[k::n]
    if args.limit:
        items = items[: args.limit]
    verbs = args.verbs.split(",")
    extra = [v for v in args.cand_verbs.split(",") if v and v not in verbs]
    exes = {"base": os.path.abspath(args.base), "cand": os.path.abspath(args.cand)}
    if args.v6:
        exes["v6"] = os.path.abspath(args.v6)
    tmp = os.environ.get("TEMP") or tempfile.gettempdir()
    t0 = time.time()

    def work(it):
        name, src, subset = it
        row = {"id": name, "subset": subset, "source": src}
        for label, exe in exes.items():
            for verb in verbs + (extra if label == "cand" else []):
                row["%s.%s" % (label, verb)] = run_one(exe, src, args.profile, verb, tmp)
        return row

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(work, items))
    json.dump({"profile": args.profile, "verbs": verbs + extra, "exes": exes,
               "corpus_sha256": sha(build(args.seed)), "seed": args.seed, "n": len(rows),
               "seconds": round(time.time() - t0, 1), "rows": rows}, open(args.out, "w"))
    print("programas", len(rows), "segundos", round(time.time() - t0, 1))
    return 0


def classify(row, verbs):
    """(clase, detalle). None = igual entre base y candidato y conforme al oraculo; PREVIO = igual en ambos pero
    distinto del oraculo (defecto previo de `main`, no introducido por el candidato)."""
    src = row["source"]
    cand = [row["cand.%s" % v] for v in verbs if "cand.%s" % v in row]
    if any("fail" in c for c in cand):
        return "DEFECTO", "fallo del candidato: %s" % [c.get("fail") for c in cand if "fail" in c]
    if len({json.dumps(c["diags"]) + c["kind"] for c in cand}) > 1:
        return "DEFECTO", "check y run divergen en el candidato"
    base = row["base.%s" % verbs[0]]
    cand0 = cand[0]
    same = json.dumps(base, sort_keys=True) == json.dumps(cand0, sort_keys=True)
    if row["subset"] == "t5":
        return (None, "") if same else ("DEFECTO", "guarda T5 cambia respecto de la base")
    if row["subset"] == "fuzz" and same:
        return None, ""
    exp, opt, unmodeled, err = oracle_expect(src)
    if (unmodeled or err) and row["subset"] == "fuzz":
        return "FUZZ-NO-MODELADO", "difiere y el oraculo no lo modela: %s %s" % (unmodeled, err)
    if unmodeled or err:
        return "UNMODELED", "oraculo: %s %s" % (unmodeled, err)
    c_n, c_rel = split_oracle(cand0, exp, opt)
    b_n, b_rel = split_oracle(base, exp, opt) if "fail" not in base else (False, False)
    if same:
        return (None, "") if c_n and c_rel else ("PREVIO", "n=%s rel=%s" % (c_n, c_rel))
    if not c_n:
        if "fail" not in base and n_level(cand0["diags"]) == n_level(base["diags"]):
            return "PREVIO-N", "N igual a la base y distinto del oraculo (defecto previo); cambia solo la relacion"
        if "fail" not in base and partial_improvement(base["diags"], cand0["diags"], exp, opt):
            return "MEJORA PARCIAL", "N mas cerca del oraculo; el residuo ya estaba en la base (defecto previo)"
        return "DEFECTO", "candidato N != oraculo (base N %s oraculo)" % ("=" if b_n else "!=")
    if not b_n:
        return "MEJORA DERIVADA", "candidato N = oraculo; base N != oraculo"
    if c_rel and not b_rel:
        return "IGUAL AL ORACULO", "solo relacion: candidato = oraculo, base !="
    if b_rel and not c_rel:
        return "NIVEL-I REGRESION", "solo relacion: base = oraculo, candidato != (no bloquea: T1-T4)"
    return "SIN-CLASIFICAR", "N igual al oraculo en ambos; difieren en D/V o relacion distinta"


def cmd_report(args):
    data = json.load(open(args.file))
    verbs = data["verbs"]
    counts, rows = {}, []
    for row in data["rows"]:
        cls, detail = classify(row, verbs)
        if cls is None:
            continue
        counts[cls] = counts.get(cls, 0) + 1
        if cls not in ("PREVIO", "PREVIO-N"):
            rows.append((cls, detail, row))
    print("programas %d; perfil %s; clases %s" % (data["n"], data["profile"], counts or "ninguna"))
    for cls, detail, row in rows[: args.table or len(rows)]:
        print("%s | %s | %s | %s | base=%s | cand=%s" % (
            cls, row["id"], row["source"][len(PRE):], detail, json.dumps(row["base.%s" % verbs[0]].get("diags")),
            json.dumps(row["cand.%s" % verbs[0]].get("diags"))))
    bad = counts.get("DEFECTO") or counts.get("SIN-CLASIFICAR") or counts.get("UNMODELED")
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("freeze", "verify"):
        p = sub.add_parser(name)
        p.add_argument("--seed", type=int, default=SEED)
        p.add_argument("--out", default=OUT_DIR)
    p = sub.add_parser("run")
    p.add_argument("--base", required=True)
    p.add_argument("--cand", required=True)
    p.add_argument("--v6")
    p.add_argument("--profile", default="f0-0002-b-v2")
    p.add_argument("--verbs", default="check")
    p.add_argument("--cand-verbs", default="")
    p.add_argument("--subset")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--shard")
    p.add_argument("--limit", type=int)
    p.add_argument("--seed", type=int, default=SEED)
    p.add_argument("--out", required=True)
    p = sub.add_parser("report")
    p.add_argument("file")
    p.add_argument("--table", type=int)
    args = ap.parse_args()
    if args.cmd in ("freeze", "verify"):
        return cmd_freeze(args, args.cmd == "verify")
    if args.cmd == "run":
        return cmd_run(args)
    return cmd_report(args)


if __name__ == "__main__":
    sys.exit(main())
