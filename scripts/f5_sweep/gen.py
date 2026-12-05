"""Generador determinista por ejes de fuentes F5.

Ejes: rol (donde cae la expresion) x expresion x contenedor/elemento x API x anidamiento.
Cada programa lleva sus ejes; el orden y la muestra dependen solo de la semilla.
"""
from __future__ import annotations
import hashlib, itertools, json, random, re

# Expresiones: (nombre, texto, tipo) -- t es Bool, a/b arrays se declaran en el prefijo.
EXPRS = [
    ("and", "t and t", "Bool"), ("or", "t or t", "Bool"), ("not", "not t", "Bool"),
    ("and3", "t and t and t", "Bool"), ("mix", "(t and t) or t", "Bool"),
    ("cmp", "1<2", "Bool"), ("cmp_and", "(1<2) and (2<3)", "Bool"),
    ("arith", "1+2", "I64"), ("arith_mul", "2*3-1", "I64"),
    ("bad_arith_l", "(t and t)/(1<t+1)", "I64"),     # F4: error izquierdo omitido
    ("bad_or_l", "(t or t)-(t<t+t)", "I64"),
    ("bad_add", "1+t", "I64"), ("bad_not", "not 1", "Bool"), ("bad_and", "1 and t", "Bool"),
    ("bad_add_r", "(t and t)+(1<t)", "I64"), ("bad_mul_r", "(t and t)*(1<t+1)", "I64"),
    ("bad_mod_or", "(t or t)%(1<t+1)", "I64"),
    ("q7", "(t and t)/((true==1)+((t and t)>=true))", "I64"),
    ("ctl_both", "(t<t)/(t<t+t)", "I64"),
    ("or_b_plus1", "(t or b)+1", "I64"), ("and_b_plus1", "(t and b)+1", "I64"),   # N2: usan `b` (let b=false;)
    ("neg", "-3", "I64"), ("lit_bool", "true", "Bool"), ("lit_int", "7", "I64"),
]

# B1 (D/D' de F5-F4): `and`/`or` como PADRE de una subexpresion F4 con el operando izquierdo defectuoso;
# el derecho (not 1, 1==true, t>false, 1+t) tiene su propio error. Ej.: ((t and t)-(1<t+1)) or (not 1).
_B1_LEFT = {"sub": "((t and t)-(1<t+1))", "orsub": "((t or t)-(t<t+t))", "div": "((t and t)/(1<t+1))"}
_B1_RIGHT = {"not1": "(not 1)", "eqbool": "(1==true)", "gtbool": "(t>false)", "add": "(1+t)"}
for _op in ("and", "or"):
    for _ln, _l in _B1_LEFT.items():
        for _rn, _r in _B1_RIGHT.items():
            EXPRS.append((f"b1_{_op}_{_ln}_{_rn}", f"{_l} {_op} {_r}", "Bool"))
# Contenedores (prefijo; nombre de variable a; tipo de elemento concreto/diferido)
CONTAINERS = [
    ("def", "var a=[];", "diferido"),
    ("int", "var a=[0];", "I64"),
    ("bool", "var a=[true];", "Bool"),
    ("def2", "var a=[[]];", "diferido-anidado"),
    ("int2", "var a=[[0]];", "I64-anidado"),
]
# Roles: plantilla con {E} (expresion), {T} tipo, usa a si el contenedor es 1-nivel
ROLES = {
    "let_init": "let x={E};",
    "let_typed_i64": "let x:I64={E};",
    "let_typed_bool": "let x:Bool={E};",
    "index_read": "let x=a[{E}];",
    "index_assign": "a[{E}]=1;",
    "index_nested": "let x=a[a[{E}]];",
    "if_cond": "if ({E}){{}}",
    "while_cond": "while ({E}){{break;}}",
    "push_arg": "Push(edit a,{E});",
    "print_arg": "Print({E});",
    "array_elem": "let y=[{E}];",
    "some": "let y:Option<I64>=Some({E});",
    "ok": "let y:Result<I64,I64>=Ok({E});",
    "err": "let y:Result<I64,I64>=Err({E});",
    "closure_ret": "let f=fn ()->I64{{return {E};}};",
    "closure_bool": "let f=fn ()->Bool{{return {E};}};",
    "match_scrut1": "match ({E}){{_=>{{let z=1+t;}}}}",
    "match_scrut2": "match ({E}){{{P1}=>{{let z=1+t;}},{P2}=>{{let z=2+t;}}}}",
    "for_iter": "for i in {E}..<3{{let z=1+t;}}",
    "call_arg": "AssertEq({E},1);",
    "ret_fn": "let y=G();",
    "neg_paren": "let x=-({E});",
    "not_paren": "let x=not ({E});",
    "assign": "var z=0;z={E};",
    "compound": "var z=0;z+={E};",
}
APIS = {
    "none": "", "len": "let n=Len(a);", "pop": "let p=Pop(edit a);",
    "push1": "Push(edit a,1);", "join": "let j=JoinArrays(a,a);",
}
# Roles de escritura/lectura indexada con selector (E) y valor (R): (plantilla, contenedores permitidos).
# Cubren z[E]=r, z[E]+=r, z[a[E]]=r, q[0][SEL]=v, q[SEL][0]=v y las lecturas equivalentes.
IDX1, IDX2 = ("def", "int", "bool"), ("def2", "int2")
ROLES_RHS = {
    "widx_assign": ("a[{E}]={R};", IDX1),
    "widx_compound": ("a[{E}]+={R};", IDX1),
    "widx_nested_sel": ("a[a[{E}]]={R};", IDX1),
    "widx_2d_outer": ("a[0][{E}]={R};", IDX2),
    "widx_2d_first": ("a[{E}][0]={R};", IDX2),
    "ridx_2d_outer": ("let x=a[0][{E}];", IDX2),
    # consumidores EXTERIORES del selector (D/D' F5-F4): z[E][0], Len(z[E]), -z[E], not z[E], z[E][0]+=z[0]
    "ridx_outer_neg": ("let x=-a[{E}];", ("int",)),
    "ridx_outer_not": ("let x=not a[{E}];", ("bool",)),
    "ridx_outer_not_par": ("let x=not (a[{E}] and t);", ("bool",)),
    "ridx_outer_len": ("let x=Len(a[{E}]);", IDX2),
    "ridx_outer_2d0": ("let x=a[{E}][0];", IDX2),
    "widx_outer_comp_arr": ("a[{E}][0]+=a[0];", IDX2),
    "widx_outer_comp_elem": ("a[{E}][0]+=a[0][0];", IDX2),
    "widx_outer_comp_1d": ("a[{E}]+=a[0];", IDX1),
    "ridx_2d_first": ("let x=a[{E}][0];", IDX2),
}
RHS = {"i64": "1", "bool": "true"}
# APIS con orden: (antes, despues, contenedores permitidos o None). Cubren las formas que los validadores
# usan para cazar regresiones de L07b: Push DESPUES del uso (R1), Pop y luego Push (D2), JoinArrays con
# literal `[]` (D5) y con elementos internos `a[0]` (D4).
APIS_EXTRA = {
    "push_after": ("", "Push(edit a,1);", ("def", "int", "bool")),
    "pop_push": ("let p=Pop(edit a);", "Push(edit a,1);", ("def", "int", "bool")),
    "join_lit": ("let c=JoinArrays(a,[]);", "", ("def", "int", "bool")),
    "join_lit2": ("let c=JoinArrays([],a);", "", ("def", "int", "bool")),
    "push_inner": ("Push(edit a[0],1);", "", ("def2", "int2")),
    "join_inner": ("Push(edit a[0],1);let c=JoinArrays(a[0],a[0]);", "", ("def2", "int2")),
    "join_inner_lit": ("Push(edit a[0],1);let c=JoinArrays(a[0],[2]);", "", ("def2", "int2")),
}

# Directed F1/F2 axes. Keep these in every generated corpus even when the
# broad Cartesian sample is limited, so tainted-root APIs and both deferred
# JoinArrays operand positions cannot disappear from a reproducible sweep.
EDGE_PROGRAMS = [
    ("f5_a01_empty", "fn Main(){let a=[];}"),
    ("f5_a03_empty_push_mismatch", "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}"),
    ("f5_push_none_concrete", "fn Main(){var a=[1];Push(edit a,None);}"),
    ("f5_push_none_deferred", "fn Main(){var q=[];var a=[1];Push(edit a,None);}"),
    ("f1_push_mixed", "fn Main(){var a=[1,true];Push(edit a,1);}"),
    ("f1_pop_mixed", "fn Main(){var a=[1,true];let p=Pop(edit a);}"),
    ("f1_join_mixed", "fn Main(){var a=[1,true];let c=JoinArrays(a,a);}"),
    ("f1_len_mixed", "fn Main(){var a=[1,true];let n=Len(a);}"),
    ("f1_push_bad_arithmetic", "fn Main(){var a=[1+true];Push(edit a,1);}"),
    ("f1_pop_bad_arithmetic", "fn Main(){var a=[1+true];let p=Pop(edit a);}"),
    ("f1_join_bad_arithmetic", "fn Main(){var a=[1+true];let c=JoinArrays(a,a);}"),
    ("f1_len_bad_arithmetic", "fn Main(){var a=[1+true];let n=Len(a);}"),
    ("f1_join_reuse", "fn Main(){let a=[1];let b=[true];let c=JoinArrays(a,b);let d=JoinArrays(c,a);}"),
    ("f1_push_reuse", "fn Main(){let a=[1];let b=[true];let c=JoinArrays(a,b);Push(edit c,1);}"),
    ("f1_pop_reuse", "fn Main(){let a=[1];let b=[true];let c=JoinArrays(a,b);let d=Pop(edit c);}"),
    ("f1_len_reuse", "fn Main(){let a=[1];let b=[true];let c=JoinArrays(a,b);let n=Len(c);}"),
    ("f2_join_empty_second", "fn Main(){var a=[1];var b=[];let c=JoinArrays(a,b);}"),
    ("f2_join_empty_first", "fn Main(){var a=[1];var b=[];let c=JoinArrays(b,a);}"),
    ("f2_join_nested_second", "fn Main(){let a=[true];let b=[[1]];let c=JoinArrays(a,b);var e:Array<I64>=[];}"),
    ("f2_join_nested_empty_second", "fn Main(){var v1=[[]];var v4=[[1],[2]];let v5=JoinArrays(v4,v1);}"),
    ("f2_push_none_concrete", "fn Main(){var a=[1];Push(edit a,None);}"),
    ("f2_push_none_deferred", "fn Main(){var a=[];Push(edit a,None);}"),
    ("f2_join_none_then_api", "fn Main(){var a=[];let c=JoinArrays(a,[None]);Push(edit a,1);}"),
    ("f2_join_empty_then_api", "fn Main(){var a=[1];let c=JoinArrays(a,[]);Push(edit a,true);}"),
    ("f2_deferred_in_other_function", "fn F(){let q=[];}fn Main(){var a=[1];let b=[];let c=JoinArrays(a,b);}"),
]
# Funciones de nivel superior para roles que las necesitan (la E se evalua dentro con su propio `t`/`b`).
TOP = {"ret_fn": "fn G()->I64{{let t=true;let b=false;return {E};}}"}
NEST = {0: "{E}", 1: "({E})", 2: "(({E}))", 3: "((({E})))"}


def programs(seed: int, limit: int | None = None, roles=None, exprs=None, apis=None):
    """roles/exprs: listas de nombres para restringir el espacio (el corpus es el del filtro)."""
    rnd = random.Random(seed)
    ex = [e for e in EXPRS if exprs is None or e[0] in exprs]
    combos = [(r, e, c, a, n, None) for r, e, c, a, n in
              itertools.product(sorted(ROLES), ex, CONTAINERS, sorted(APIS), sorted(NEST))]
    cmap = {c[0]: c for c in CONTAINERS}
    # Roles que no usan `a`: tambien sin contenedor (forma minima exacta de los repros F4/B1, sin ruido de NX-E0103)
    NOA = ("let_init", "let_typed_i64", "let_typed_bool", "if_cond", "while_cond", "print_arg", "assign", "compound",
           "array_elem", "some", "ok", "err", "closure_ret", "closure_bool", "match_scrut1", "match_scrut2", "for_iter",
           "call_arg", "ret_fn", "neg_paren", "not_paren")
    combos += [(r, e, ("none", "", "-"), "none", n, None) for r in NOA for e in ex for n in sorted(NEST)]
    for r, (tpl, allowed) in sorted(ROLES_RHS.items()):
        rhs_axis = sorted(RHS) if "{R}" in tpl else [None]   # las lecturas no tienen valor
        combos += [(r, e, cmap[cn], a, n, rh) for e, cn, a, n, rh in
                   itertools.product(ex, allowed, sorted(APIS), sorted(NEST), rhs_axis)]
    # APIS extra: solo con los contenedores para los que tienen sentido (sin ruido de tipos)
    base_roles = [r for r in sorted(ROLES)] + [r for r in sorted(ROLES_RHS) if "{R}" in ROLES_RHS[r][0]]
    for r in base_roles:
        for en_, ex_ in [(e[0], e) for e in ex]:
            for an, (pre_, post_, allowed) in sorted(APIS_EXTRA.items()):
                for cn in allowed:
                    if r in ROLES_RHS and cn not in ROLES_RHS[r][1]:
                        continue
                    for n in sorted(NEST):
                        for rh in (sorted(RHS) if r in ROLES_RHS else [None]):
                            combos.append((r, ex_, cmap[cn], an, n, rh))
    if roles is not None:
        combos = [c for c in combos if c[0] in roles]
    if apis is not None:
        combos = [c for c in combos if c[3] in apis]
    edges = [
        {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
         "axes": {"role": "directed_F1_F2", "family": "F1/F2", "expr": name, "case": name,
                  "deferred": has_deferred_constructor_syntax(src)}}
        for name, src in EDGE_PROGRAMS
    ]
    key = lambda c: (c[0], c[1][0], c[2][0], c[3], c[4], c[5] or "")
    combos.sort(key=key)
    if limit is not None and limit < len(combos):
        combos = rnd.sample(combos, limit)
        combos.sort(key=key)
    for role, (en, et, ty), (cn, cpre, cel), api, nest, rhs in combos:
        e = NEST[nest].replace("{E}", et)
        if role in ROLES:
            tpl = ROLES[role]
        else:
            tpl = ROLES_RHS[role][0].replace("{R}", RHS.get(rhs, ""))
        p1, p2 = ("true", "false") if ty == "Bool" else ("0", "_")
        body = tpl.replace("{P1}", p1).replace("{P2}", p2).replace("{E}", e).replace("{{", "{").replace("}}", "}")
        top = TOP.get(role, "").replace("{E}", e).replace("{{", "{").replace("}}", "}")
        pre = "let t=true;" + ("let b=false;" if re.search(r"\bb\b", et) else "") + cpre
        if api in APIS:
            src = top + "fn Main(){" + pre + APIS[api] + body + "}"
        else:
            a_pre, a_post, _ = APIS_EXTRA[api]
            src = top + "fn Main(){" + pre + a_pre + body + a_post + "}"
        axes = {"role": role, "expr": en, "expr_type": ty, "container": cn,
                "elem": cel, "api": api, "nest": nest, "rhs": rhs,
                "deferred": has_deferred_constructor_syntax(src)}
        pid = hashlib.sha256(src.encode()).hexdigest()[:12]
        yield {"id": pid, "src": src, "axes": axes}
    yield from edges


def corpus_sha(items) -> str:
    h = hashlib.sha256()
    for it in items:
        h.update(it["src"].encode() + b"\n")
    return h.hexdigest()


def has_deferred_constructor_syntax(source: str) -> bool:
    # Source-level selector for the D47 byte-identity requirement. Empty
    # arrays and None are direct triggers. Ok/Err are triggers only when the
    # generated source does not provide a syntactic Result context.
    if "[]" in source or "None" in source:
        return True
    calls = list(re.finditer(r"\b(?:Ok|Err)\s*\(", source))
    if not calls:
        return False
    for call in calls:
        prefix = source[:call.start()]
        if re.search(r":\s*Result\s*<[^;]*>\s*=\s*$", prefix):
            continue
        return True
    return False


if __name__ == "__main__":
    import sys
    seed = int(sys.argv[1]); limit = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2] != "-" else None
    roles = sys.argv[3].split(",") if len(sys.argv) > 3 else None
    items = list(programs(seed, limit, roles))
    print(json.dumps({"seed": seed, "count": len(items), "sha256": corpus_sha(items)}))
