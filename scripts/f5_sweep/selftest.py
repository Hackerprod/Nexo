"""Autoprueba del clasificador con resultados sinteticos (sin binarios)."""
from . import classify


def R(kind="rejected", diags=(), stdout=(), exit=1):
    return {"kind": kind, "exit": exit, "stdout": list(stdout),
            "diags": [{"code": c, "sub": s, "stage": st, "span": sp, "end": sp + 1} for c, s, st, sp in diags]}


def item(base, cand, role="index_read", expr="and"):
    res = {}
    for prof in ("debug", "release"):
        for verb in ("check", "run"):
            res[f"base-{prof}:{verb}"] = base
            res[f"cand-{prof}:{verb}"] = cand
    return {"id": "x", "src": "fn Main(){}", "axes": {"role": role, "expr": expr}, "results": res}


def main():
    ok = R("checked", exit=0)
    ie = R("internal_error", exit=2)
    e1 = R(diags=[("NX-E0102", "type_mismatch", "types", 5)])
    e2 = R(diags=[("NX-E0102", "type_mismatch", "types", 9)])
    rule = [{"id": "r1", "match": {"role": "index_read"}}]
    cases = [
        (item(ok, ie), [], "internal_error nuevo"),
        (item(ie, ok), [], "mejora"),
        (item(e1, e2, role="let_init"), [], "correcto->distinto no explicado"),
        (item(e1, e2), rule, "transicion esperada"),
        (item(e1, e1), [], "igual"),
    ]
    for it, rules, want in cases:
        got = {c for c, _ in classify.classify(it, rules)}
        assert want in got, (want, got)
    it = item(e1, e1)
    it["results"]["cand-release:check"] = e2
    assert "divergencia debug/release" in {c for c, _ in classify.classify(it, [])}
    it = item(e1, e1)
    it["results"]["cand-debug:run"] = e2
    assert "divergencia check/run" in {c for c, _ in classify.classify(it, [])}
    print("selftest ok")


if __name__ == "__main__":
    main()
