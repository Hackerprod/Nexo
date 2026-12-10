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
        assert "perdida NETA (bloqueante)" in got and "transicion esperada" not in got, got
    # solo una regla con allow_loss=true lo permite
    got = {c for c, _ in classify.classify(item(two, e1), [{"id": "w", "match": {"role": "index_read"}, "allow_loss": True}])}
    assert got == {"perdida NETA (bloqueante)"}, got   # la neta NUNCA se whitelistea
    got = {c for c, _ in classify.classify(item(e1, e2), [{"id": "w", "match": {"role": "index_read"}, "allow_loss": True}])}
    assert got == {"transicion esperada"}, got         # una PERMUTA si, con allow_loss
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
    real = json.loads((pathlib.Path(__file__).parent / "transitions.json").read_text(encoding="utf-8"))
    classify.validate_rules(real)
    for r in real:
        if r.get("allow_loss") is True:   # permitir perdidas exige acotar QUE codigos se pierden y que no se anade nada
            assert r.get("lost_codes") and r.get("added_codes") == [], r["id"]
    for r in real:   # una fuente que cumple la regla pero pierde un diagnostico NO listado sigue siendo regresion
        m = {k: (v[0] if isinstance(v, list) else v) for k, v in r["match"].items()}
        probe = item(two, e1, **{k: m[k] for k in ("role", "expr") if k in m})
        probe["axes"].update({k: v for k, v in m.items() if k not in ("role", "expr")})
        got = {c for c, _ in classify.classify(probe, real)}
        assert got & {"perdida NETA (bloqueante)", "perdida de diagnostico de base"} and "transicion esperada" not in got, (r["id"], got)
    # allow_loss acotado: perder E0103 se permite; perder otro codigo, o AÑADIR E0103, no
    w = [{"id": "w", "allow_loss": True, "match": {}, "lost_codes": ["NX-E0103"], "added_codes": ["NX-E0103"]}]
    l103 = R(diags=[("NX-E0103", None, "types", 5)])
    l103b = R(diags=[("NX-E0103", None, "types", 9)])
    assert {c for c, _ in classify.classify(item(l103, l103b), w)} == {"transicion esperada"}       # PERMUTA documentada
    assert {c for c, _ in classify.classify(item(l103, ok), w)} == {"perdida NETA (bloqueante)"}     # neta: nunca
    assert "perdida de diagnostico de base" in {c for c, _ in classify.classify(item(e1, e2), w)}    # otro codigo: sin regla
    assert "perdida de diagnostico de base" not in {c for c, _ in classify.classify(item(ok, l103), w)}   # anadir no es perder
    assert {c for c, _ in classify.classify(item(ok, l103), w)} == {"transicion esperada"}   # anadir E0103 esta permitido por added_codes de ESTA regla
    assert {c for c, _ in classify.classify(item(ok, e1), w)} == {"correcto->distinto no explicado"}   # anadir otro codigo: sin regla
    try:
        classify.validate_rules([{"id": "x", "allow_loss": True}]); raise SystemExit("validate_rules no rechazo")
    except ValueError:
        pass
    # PERDIDA NETA: MENOS diagnosticos unicos que la base -> bloqueante, ninguna regla la cubre (ni allow_loss)
    wide = [{"id": "w", "allow_loss": True, "match": {}, "adr": "x", "why": "y"},
            {"id": "w2", "match": {}}, {"id": "w3", "allow_loss": True, "match": {}, "lost_codes": ["NX-E0102"], "added_codes": []}]
    got = {c for c, _ in classify.classify(item(two, e1), wide)}
    assert "perdida NETA (bloqueante)" in got and "transicion esperada" not in got, got
    # PERMUTA (mismo numero, otro diagnostico): sigue siendo perdida normal y SI admite regla allow_loss documentada
    got = {c for c, _ in classify.classify(item(e1, e2), [])}
    assert got == {"perdida de diagnostico de base"}, got
    got = {c for c, _ in classify.classify(item(e1, e2), [{"id": "p", "allow_loss": True, "match": {}, "adr": "x", "why": "y"}])}
    assert got == {"transicion esperada"}, got
    # una regla no puede declarar que permite la perdida neta
    try:
        classify.validate_rules([{"id": "n", "allow_net_loss": True, "match": {}}]); raise SystemExit("allow_net_loss aceptado")
    except ValueError:
        pass
    # L07b-barrera acotada: añadir NX-E0102 solo vale en fuentes CONCRETAS (contenedor y sintaxis)
    real = json.loads((pathlib.Path(__file__).parent / "transitions.json").read_text(encoding="utf-8"))
    barr = R(diags=[("NX-E0006", None, "types", 3)])
    plus = R(diags=[("NX-E0102", "type_mismatch", "types", 9)])
    def lb(src, cont, base, cand):
        it = item(base, cand, role="push_x", expr="-")
        it["src"] = src; it["axes"]["container"] = cont
        return {c for c, _ in classify.classify(it, real)}
    assert lb("fn Main(){var a=[0];Push(edit a,true);}", "int", barr, plus) == {"transicion esperada"}
    assert lb("fn Main(){var a=[0];Push(edit a,true);}", "int", barr, R(diags=[("NX-E0103", None, "types", 9)])) == {"correcto->distinto no explicado"}
    assert lb("fn Main(){var a=[];Push(edit a,true);}", "def", barr, plus) == {"correcto->distinto no explicado"}      # diferida: `[]`
    assert lb("fn Main(){var a=[[0]];let c=JoinArrays(a[0],None);}", "int2", barr, plus) == {"correcto->distinto no explicado"}   # None
    assert lb("fn Main(){var a=[0];let y=Ok(1);Push(edit a,2);}", "int", barr, plus) == {"correcto->distinto no explicado"}   # Ok sin contexto
    assert lb("fn Main(){var a=[0];let y:Result<I64,I64>=Ok(1);Push(edit a,2);}", "int", barr, plus) == {"transicion esperada"}
    assert lb("fn Main(){var a=[0];let x=1+true;}", "int", barr, plus) == {"correcto->distinto no explicado"}   # sin Push/Pop/JoinArrays/Len
    # L07b-barrera-tainted: solo AÑADIR NX-E0102 en contenedores contaminados y fuente concreta
    t = "fn Main(){var a=[1,true];let p=Pop(edit a);}"
    assert lb(t, "tainted1", barr, plus) == {"transicion esperada"}
    assert lb(t.replace("[1,true]", "[1+true]"), "tainted2", barr, plus) == {"transicion esperada"}
    assert lb(t, "tainted1", barr, R(diags=[("NX-E0103", None, "types", 9)])) == {"correcto->distinto no explicado"}
    assert lb(t, "tainted1", barr, R(diags=[("NX-E0113", None, "types", 9)])) == {"correcto->distinto no explicado"}
    assert "transicion esperada" not in lb(t, "tainted1", plus, barr)   # perder E0102: no se whitelistea
    assert lb(t.replace("Pop(edit a)", "Pop(edit a);let z=[]"), "tainted1", barr, plus) == {"correcto->distinto no explicado"}   # diferida
    assert lb("fn Main(){var a=[1,true];let y=Ok(1);let p=Pop(edit a);}", "tainted1", barr, plus) == {"correcto->distinto no explicado"}
    # D49-barrera-*: solo si la base TIENE NX-E0006 y el candidato NO; añadidos acotados por rol
    def d49(src, role, base, cand):
        it = item(base, cand, role=role, expr="x"); it["src"] = src; it["axes"]["container"] = "d49"
        return {c for c, _ in classify.classify(it, real)}
    s1 = "fn Main(){var a=[1];let x=(Push(edit a,true)) and t;}"
    e1105 = R(diags=[("NX-E1105", "active_borrow_conflict", "types", 9)])
    e1304 = R(diags=[("NX-E1304", "non_exhaustive", "types", 9)])
    assert d49(s1, "d49_and_l", barr, plus) == {"transicion esperada"}
    assert d49(s1, "d49_and_l", barr, R(diags=[("NX-E0103", None, "types", 9)])) == {"correcto->distinto no explicado"}
    assert d49(s1, "d49_and_l", barr, R(diags=[("NX-E0113", None, "types", 9)])) == {"correcto->distinto no explicado"}
    assert d49(s1, "d49_and_l", barr, e1304) == {"correcto->distinto no explicado"}      # E1304 solo en match
    assert d49(s1, "d49_match_bool", barr, e1304) == {"transicion esperada"}
    assert d49(s1, "d49_and_l", ok, plus) == {"correcto->distinto no explicado"}       # sin barrera en la base: no vale
    assert d49(s1, "d49_and_l", barr, R(diags=[("NX-E0102", "type_mismatch", "types", 9), ("NX-E0006", None, "types", 3)])) == {"correcto->distinto no explicado"}   # el candidato conserva la barrera
    assert d49(s1, "d49_and_l", barr, e1105) == {"correcto->distinto no explicado"}     # E1105 solo para d49o_idx_operand
    assert d49("fn Main(){var a=[1];Push(edit a,a[0]);}", "d49o_idx_operand", barr, e1105) == {"transicion esperada"}
    assert d49("fn Main(){var a=[1];Push(edit q,a[0]);}", "d49o_idx_operand", barr, e1105) == {"correcto->distinto no explicado"}   # fuente distinta
    assert d49("fn Main(){var a=[];let x=(Push(edit a,true)) and t;}", "d49_and_l", barr, plus) == {"correcto->distinto no explicado"}   # diferida
    it = item(e1, e1)
    it["results"]["cand-release:check"] = e2
    assert "divergencia debug/release" in {c for c, _ in classify.classify(it, [])}
    it = item(e1, e1)
    it["results"]["cand-debug:run"] = e2
    assert "divergencia check/run" in {c for c, _ in classify.classify(it, [])}
    print("selftest ok")


if __name__ == "__main__":
    main()
