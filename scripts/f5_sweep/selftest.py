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
        (item(ok, e1, role="let_init"), [], "correcto->distinto no explicado"),
        (item(ok, e1), rule, "transicion esperada"),
        (item(e1, e1), [], "igual"),
    ]
    for it, rules, want in cases:
        got = {c for c, _ in classify.classify(it, rules)}
        assert want in got, (want, got)
    # base ⊄ candidato: el candidato pierde un diagnostico -> clase propia, nunca esperada por una regla de adicion
    two = R(diags=[("NX-E0102", "type_mismatch", "types", 5), ("NX-E0102", "type_mismatch", "types", 9)])
    for rules in ([], rule, [{"id": "addition", "match": {"role": "index_read"}, "allow_loss": False}]):
        got = {c for c, _ in classify.classify(item(two, e1), rules)}
        assert "perdida de diagnostico de base" in got and "transicion esperada" not in got, got
    # solo una regla con allow_loss=true lo permite
    got = {c for c, _ in classify.classify(item(two, e1), [{"id": "w", "match": {"role": "index_read"}, "allow_loss": True}])}
    assert got == {"transicion esperada"}, got
    # adicion pura (base ⊆ candidato) sigue siendo esperada con regla de adicion
    got = {c for c, _ in classify.classify(item(e1, two), rule)}
    assert got == {"transicion esperada"}, got
    # mismo codigo y subcausa pero otro span primario tambien es perdida
    got = {c for c, _ in classify.classify(item(e1, e2), [])}
    assert "perdida de diagnostico de base" in got, got
    # levantar una barrera NX-E0006 (capacidad pendiente) no es perdida de un diagnostico del lenguaje
    bar = R(diags=[("NX-E0006", None, "types", 3), ("NX-E0102", "type_mismatch", "types", 9)])
    got = {c for c, _ in classify.classify(item(bar, e2), [])}
    assert "perdida de diagnostico de base" not in got, got
    # las reglas reales no pueden ocultar una perdida: ninguna lleva allow_loss=true sin clausula del ADR
    import json, pathlib
    real = json.loads((pathlib.Path(__file__).parent / "transitions.json").read_text())
    classify.validate_rules(real)
    assert not any(r.get("allow_loss") is True for r in real)
    for r in real:   # una fuente que cumple la regla pero pierde un diagnostico de la base sigue siendo regresion
        m = {k: (v[0] if isinstance(v, list) else v) for k, v in r["match"].items()}
        got = {c for c, _ in classify.classify(item(two, e1, **{k: m[k] for k in ("role", "expr") if k in m}), real)}
        assert "perdida de diagnostico de base" in got and "transicion esperada" not in got, (r["id"], got)
    try:
        classify.validate_rules([{"id": "x", "allow_loss": True}]); raise SystemExit("validate_rules no rechazo")
    except ValueError:
        pass
    it = item(e1, e1)
    it["results"]["cand-release:check"] = e2
    assert "divergencia debug/release" in {c for c, _ in classify.classify(it, [])}
    it = item(e1, e1)
    it["results"]["cand-debug:run"] = e2
    assert "divergencia check/run" in {c for c, _ in classify.classify(it, [])}
    print("selftest ok")


if __name__ == "__main__":
    main()
