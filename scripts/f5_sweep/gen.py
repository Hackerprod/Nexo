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
# Contenedores CONTAMINADOS (el literal ya tiene un error de tipos): solo para los roles L07b.
CONTAINERS_TAINT = [
    ("tainted1", "var a=[1,true];", "contaminado"),
    ("tainted2", "var a=[1+true];", "contaminado"),
    ("taintq", "var a=[1,true];var q=[0];", "contaminado"),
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
# L07b (D/D' F5-L07b): Push/Pop/JoinArrays/Len con operandos arbitrarios y sobre arrays contaminados.
# X = operando; los roles se combinan con contenedores concretos, diferidos y contaminados.
L07B_X = {"none": "[None]", "emptyarr": "[[]]", "mixed": "[1,true]", "ok1": "[Ok(1)]", "a": "a",
          "join": "JoinArrays(a,a)", "pop": "Pop(edit a)", "lenarr": "[Len(a)]", "int": "[2]", "bool": "[true]"}
ROLES_L07B = {
    "jn_left": "let c=JoinArrays({X},a);",                       # ambas posiciones del operando
    "jn_right": "let c=JoinArrays(a,{X});",
    "jn_nested_l": "let c=JoinArrays(JoinArrays(a,a),{X});",      # otra intrinseca anidada como operando
    "jn_nested_r": "let c=JoinArrays({X},JoinArrays(a,a));",
    "jn_reuse": "let c=JoinArrays(a,a);let d=JoinArrays(c,{X});",    # resultado reutilizado
    "push_x": "Push(edit a,{X});",
    "push_pop_q": "Push(edit q,Pop(edit a));",                      # D': Push(edit q,Pop(edit a))
    "len_join": "let n=Len(JoinArrays(a,{X}));",
    "len_a": "let n=Len(a);",
    "pop_a": "let p=Pop(edit a);",
    "pop_then_push": "let p=Pop(edit a);Push(edit a,{X});",
    "push_join_len": "Push(edit a,Len(JoinArrays(a,a)));",
}
L07B_CONT = ("def", "int", "bool", "def2", "int2", "tainted1", "tainted2", "taintq")
# D49 (rondas 15-16 de F5-L07b): intrinsecas FALLIDAS y TAINTED usadas como operando/consumidor.
# D49_FAIL: nombre -> (declaraciones, expresion); D49_ROLES: consumidor con {F}; D49_OPS: operandos especiales (sin {F}).
D49_FAIL = {
    "len_pop_true": ("var a=[[1]];", "Len(Pop(edit a[true]))"),        # (2 NX-E0102 vs 1 en el gemelo)
    "len_pop_taint": ("var a=[[[1]]];var p=[[1]];", "Len(Pop(edit a[1+true]))"),
    "pop_true": ("var b=[[1]];", "Pop(edit b[true])"),
    "len_join_taint": ("var a=[1];", "Len(JoinArrays(a,[1+true]))"),
    "join_taint": ("var a=[1];", "JoinArrays(a,[1+true])"),
    "push_true": ("var a=[1];", "Push(edit a,true)"),
    "push_push_true": ("let t0=1+true;var a=[1];", "Push(edit a,Push(edit a,true))"),
    "len_ctor_taint": ("", "Len([1+true])"),                           # Len(<constructor>)
}
D49_ROLES = {
    "and_l": "let x=({F}) and t;", "and_r": "let x=t and ({F});", "or_l": "let x=({F}) or t;",
    "if_cond": "if ({F}){}", "while_cond": "while ({F}){break;}",
    "match_any": "match ({F}){_=>{let z=1;}}", "match_bool": "match ({F}){true=>{let z=1;},false=>{let z=2;}}",
    "match_int": "match ({F}){0=>{let z=1;},_=>{let z=2;}}", "match_opt": "match ({F}){Some(v)=>{let z=1;},None=>{let z=2;}}",
    "arith": "let x=({F})+1;", "cmp": "let x=({F})<1;", "cmp2": "let x=(({F})<1)<2;", "not": "let x=not ({F});",
    "neg": "let x=-({F});", "push_arg": "var q=[1];Push(edit q,{F});", "len_arg": "let x=Len({F});",
    "idx_operand": "var q=[1];let x=q[{F}];",
    # if/match como EXPRESION (sintaxis oficial con bloque de valor: `{value:X;}`)
    "ifx_cond": "let x=if ({F}) then {value:1;} else {value:2;};",
    "ifx_then": "let x=if t then {value:{F};} else {value:{F};};",
    "ifx_else": "let x=if t then {value:1;} else {value:{F};};",
    "matchx_scrut": "let m=match ({F}){1=>{value:1;},_=>{value:2;}};",
    "matchx_arm": "let m=match 1{1=>{value:{F};},_=>{value:2;}};",
    "matchx_arm_def": "let m=match 1{1=>{value:1;},_=>{value:{F};}};",
    "let_use_after": "let x={F};var u=1;u=u+1;",           # uso posterior sin arrays
    "match_bad_arm_after": "match (t){true=>{let z={F};},false=>{let z=2;}} let w=1;",
}
D49_OPS = {
    "len_ctor_arr": "let x=Len([1]);", "len_ctor_empty": "let x=Len([]);", "len_ctor_mixed": "let x=Len([1,true]);",
    "len_ctor_some": "let x=Len(Some(1));", "len_ctor_none": "let x=Len(None);", "len_ctor_ok": "let x=Len(Ok(1));",
    "len_ctor_nested": "let x=Len([[1+true]]);",
    "idx_operand": "var a=[1];Push(edit a,a[0]);", "idx_operand_bad": "var a=[1];Push(edit a,a[true]);",
    "idx_join": "var a=[1];let c=JoinArrays(a,[a[0]]);", "idx_join_bad": "var a=[1];let c=JoinArrays(a,[a[true]]);",
    "some_call": "let x=(Some)(1);", "some_call_tainted": "let x=(Some)(1+true);",
    "ok_call": "let x:Result<I64,I64>=(Ok)(1);", "err_call_tainted": "let x:Result<I64,I64>=(Err)(1+true);",
    "match_tainted_scrut": "var a=[1];match (Pop(edit a)){_=>{let z=1+t;}}",
    "ifx_some": "let x=if true then {value:Some(1);} else {value:Some(1);};",
    "ifx_tainted_then": "let x=if true then {value:1+true;} else {value:2;};",
    "ifx_mixed": "let x=if t then {value:1;} else {value:true;};",
    "ifx_operand_push": "var a=[1];Push(edit a,if t then {value:1;} else {value:2;});",
    "ifx_operand_push_taint": "var a=[1];Push(edit a,if t then {value:1+true;} else {value:2;});",
    "ifx_operand_push_mixed": "var a=[1];Push(edit a,if t then {value:1;} else {value:true;});",
    "ifx_operand_len": "var a=[1];let n=Len(if t then {value:a;} else {value:a;});",
    "ifx_cond_taint": "let x=if (1+true) then {value:1;} else {value:2;};",
    "matchx_value": "let m=match 1{1=>{value:1;},_=>{value:2;}};",
    "matchx_taint": "let m=match 1{1=>{value:1+true;},_=>{value:2;}};",
    "matchx_operand_push": "var a=[1];Push(edit a,match 1{1=>{value:1;},_=>{value:2;}});",
    "matchx_operand_push_taint": "var a=[1];Push(edit a,match 1{1=>{value:1+true;},_=>{value:2;}});",
    "matchx_taint_scrut": "let m=match (1+true){1=>{value:1;},_=>{value:2;}};",
    "match_bad_arm_no_arrays": "match (t){true=>{let z=1+true;},false=>{let z=2;}} let w=1;",
    "match_bad_arm_after": "var a=[1];match (t){true=>{Push(edit a,true);},false=>{let z=2;}} let w=Len(a);",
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
# Funciones de nivel superior para roles que las necesitan (la E se evalua dentro con su propio `t`/`b`).
TOP = {"ret_fn": "fn G()->I64{{let t=true;let b=false;return {E};}}"}
NEST = {0: "{E}", 1: "({E})", 2: "(({E}))", 3: "((({E})))"}

# D49 c / F5-L06b: direct Array iteration over deferred elements, including
# later element resolution and Array-valued iterator expressions.
FOR_ARRAY_CASES = [
    ("fn Main(){let a=[];for x in a{let c=x+1;}}", "empty_element"),
    ("fn Main(){var a=[];for x in a{let c=x;}a[0]=7;}", "late_write_after"),
    ("fn Main(){var a=[];for x in a{}a[0]=7;}", "late_write_empty_body"),
    ("fn Main(){let a=[];let before=a[0];for x in a{let c=x+1;}let after=a[0];}", "resolved_before_after"),
    ("fn Main(){let a=[];for x in (a){let c=x+1;}}", "grouped_iterand"),
    ("fn Main(){let a=[[]];for x in a[0]{let c=x+1;}}", "indexed_nested_iterand"),
    ("fn Main(){let a=[];let b=JoinArrays(a,a);for x in b{let c=x+1;}}", "join_iterand"),
    ("fn Make()->Array<I64>{return [1];}fn Main(){for x in Make(){let c=x+1;}}", "call_iterand"),
    ("fn Main(){let a=[None];for x in a{let y=x;}}", "none_element"),
    ("fn Main(){let a=[Some(None)];for x in a{let y=x;}}", "some_none_element"),
    ("fn Main(){let a=[Ok(None)];for x in a{let y=x;}}", "ok_none_element"),
    ("fn Main(){let a=[Err(None)];for x in a{let y=x;}}", "err_none_element"),
    ("fn Main(){var a=[];for x in a{if x==1{}}a[0]=1;}", "late_bool_constraint"),
    ("fn Main(){var a=[];for x in a{let c=-x;}a[0]=1;}", "late_neg_constraint"),
    ("fn Main(){var a=[];for x in [a]{let y=x;}a[0]=1;}", "nested_array_alias"),
    ("fn Main(){var a=[];for x in a{for y in x{Print(y);}}a[0]=[1];}", "nested_for_alias"),
    ("fn Main(){var a=[];for x in a{Print(x);}a[0]=1;}", "late_print_then_write"),
]

CAPTURE_MODES = ("view", "edit", "move")
CAPTURE_BODIES = (
    "let c=x+1;", "H(x);", "Bb(x);", "let c=x==1;", "let c=-x;",
    "let c=not x;", "let c=x+x;", "let c=x<2;", "let c=1+x;",
    "let c=x[0]+1;", "for y in x{}",
)
CALL_ITERANDS = (
    "f()", "(f())", "f2([2])", "f4()", "f5(Mk())",
)

MOVED_DEFERRED_USES = ("-a[0]", "not a[0]", "a[0]+1", "a[0]==1")

MOVED_DEFERRED_NO_FOR = (
    ("let", "let t=b[0];let u=t+1;"),
    ("binary", "let t=b[0]+1;"),
    ("nested_binary", "let t=(b[0]+1)*2;"),
    ("unary", "let t=-b[0];"),
    ("not", "let t=not b[0];"),
    ("call", "H(b[0]);"),
    ("if", "if b[0]==1{}"),
    ("while", "while b[0]==1{break;}"),
    ("closure", "let f=fn [view b](){let t=b[0]+1;};Drop(f);"),
)

MOVED_CHAIN_CONSUMERS = (
    ("neg", "let t=-a[0];"),
    ("not", "let t=not a[0];"),
    ("binary", "let t=a[0]+1;"),
    ("index", "let t=a[0];"),
    ("argument", "H(a[0]);"),
    ("closure", "let f=fn [view a](){let t=a[0]+1;};Drop(f);"),
    ("for_source", "for x in a{let t=x+1;}"),
    ("last_index", "let t={last}[0]==1;"),
    ("for_last", "for x in {last}{let t=x==1;}"),
)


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
    cm = dict(cmap); cm.update({c[0]: c for c in CONTAINERS_TAINT})
    for r, tpl in sorted(ROLES_L07B.items()):
        xs = sorted(L07B_X) if "{X}" in tpl else [None]
        for cn in L07B_CONT:
            if "q" in tpl.split("edit q")[0:1] or "edit q" in tpl:
                if cn != "taintq":
                    continue
            elif cn == "taintq":
                continue
            for x in xs:
                combos.append((r, ("-", "", "-"), cm[cn], "none", 0, x))
    for r in sorted(D49_ROLES):
        r = "d49_" + r
        for fn_ in sorted(D49_FAIL):
            combos.append((r, (fn_, D49_FAIL[fn_][1], "-"), ("d49", D49_FAIL[fn_][0], "-"), "none", 0, None))
    for r in sorted(D49_OPS):
        r = "d49o_" + r
        combos.append((r, ("-", "", "-"), ("d49", "", "-"), "none", 0, None))
    if roles is not None:
        combos = [c for c in combos if c[0] in roles]
    if apis is not None:
        combos = [c for c in combos if c[3] in apis]
    key = lambda c: (c[0], c[1][0], c[2][0], c[3], c[4], c[5] or "")
    combos.sort(key=key)
    if limit is not None and limit < len(combos):
        combos = rnd.sample(combos, limit)
        combos.sort(key=key)
    seen_l07b = set()
    for role, (en, et, ty), (cn, cpre, cel), api, nest, rhs in combos:
        if role in ROLES_L07B:
            body = ROLES_L07B[role].replace("{X}", L07B_X.get(rhs, ""))
            src = "fn Main(){" + "let t=true;" + cpre + body + "}"
            axes = {"role": role, "expr": "-", "expr_type": "-", "container": cn, "elem": cel, "api": "none", "nest": 0, "rhs": None, "x": rhs}
            if src in seen_l07b:      # p. ej. jn_left y jn_right con X=a dan la misma fuente
                continue
            seen_l07b.add(src)
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src, "axes": axes}
            continue
        if role.startswith(("d49_", "d49o_")):
            tpl = D49_ROLES[role[4:]].replace("{F}", et) if role.startswith("d49_") else D49_OPS[role[5:]]
            src = "fn Main(){let t=true;let b=false;" + cpre + tpl + "}"
            axes = {"role": role, "expr": en, "expr_type": "-", "container": cn, "elem": cel, "api": "none", "nest": 0, "rhs": None}
            if src in seen_l07b:
                continue
            seen_l07b.add(src)
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src, "axes": axes}
            continue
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
                "elem": cel, "api": api, "nest": nest, "rhs": rhs}
        pid = hashlib.sha256(src.encode()).hexdigest()[:12]
        yield {"id": pid, "src": src, "axes": axes}

    if roles is None or "for_array_alias" in roles:
        for src, case in FOR_ARRAY_CASES:
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "for_array_alias", "case": case}}
    if roles is None or "for_array_capture" in roles:
        for container in ("var a=[];", "let a=[];", "var a=[[]];"):
            for mode, body in itertools.product(CAPTURE_MODES, CAPTURE_BODIES):
                src = ("fn H(i:view I64){}fn Bb(i:view Bool){}"
                       f"fn Main(){{{container}for x in a{{let f=fn [{mode} x](){{{body}}};Drop(f);}}}}")
                yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                       "axes": {"role": "for_array_capture", "container": container,
                                "mode": mode, "body": body}}
    if roles is None or "for_array_closure_call" in roles:
        prefix = ("fn Mk()->Array<I64>{return [1];}"
                  "fn Main(){let f=fn ()->Array<I64>{return [1];};"
                  "let f2=fn (a:view Array<I64>)->Array<I64>{return a;};"
                  "let f4=fn ()->Array<I64>{return [1];};"
                  "let f5=fn (a:view Array<I64>)->Array<I64>{return a;};")
        for call in CALL_ITERANDS:
            src = prefix + f"for x in {call}{{}}}}"
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "for_array_closure_call", "call": call}}
    if roles is None or "moved_deferred_projection" in roles:
        for use, concrete, path in itertools.product(MOVED_DEFERRED_USES, (False, True), ("binding", "closure", "for")):
            element = "[1]" if concrete else "[]"
            before_move = "let c=a[0]+1;" if path == "closure" else ""
            move = {"binding": "let b=move a;let c=b[0]+1;",
                    "closure": "let f=fn [move a](){};",
                    "for": "for x in move a{let y=x;let c=y+1;}"}[path]
            src = f"fn Main(){{let a={element};{before_move}{move}let t={use};}}"
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "moved_deferred_projection", "use": use,
                            "concrete": concrete, "path": path}}
    if roles is None or "moved_deferred_no_for" in roles:
        for concrete, (context, body) in itertools.product((False, True), MOVED_DEFERRED_NO_FOR):
            element = "[1]" if concrete else "[]"
            helper = "fn H(x:view I64){}" if context == "call" else ""
            src = f"{helper}fn Main(){{let a={element};let b=move a;{body}}}"
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "moved_deferred_no_for", "context": context,
                            "concrete": concrete}}
    if roles is None or "moved_array_chain" in roles:
        for length, (consumer, body), interposed_for, concrete in itertools.product(
            range(5), MOVED_CHAIN_CONSUMERS, (False, True), (False, True)
        ):
            names = ["a"] + [f"b{n}" for n in range(1, length + 1)]
            last = names[-1]
            moves = "".join(f"let {target}=move {source};"
                            for source, target in zip(names, names[1:]))
            interposed = f"for q in {last}{{}}" if interposed_for else ""
            helper = "fn H(x:view I64){}" if consumer == "argument" else ""
            element = "[1]" if concrete else "[]"
            src = (f"{helper}fn Main(){{let a={element};{moves}{interposed}"
                   + body.replace("{last}", last) + "}")
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "moved_array_chain", "length": length,
                            "consumer": consumer, "interposed_for": interposed_for,
                            "concrete": concrete}}


    if roles is None or "moved_array_interleave" in roles:
        # Transfer edges and observations are interleaved, rather than placing
        # every observation after the entire move chain. The terminal alias
        # can own a projection even when it has no later move or for edge.
        early_ops = {
            "index": "let v={name}[0];",
            "for": "for q in {name}{{}}",
            "binary": "let v={name}[0]+1;",
        }
        final_ops = {
            "unary": "let t=-{name}[0];",
            "binary": "let t={name}[0]+1;",
            "index": "let t={name}[0];",
            "element_index": "let t={name}[0][0];",
        }
        contexts = ("top", "if", "while", "match", "generator", "closure")
        elements = ("[]", "[[]]", "[Some(1)]", "[1]")
        for length in range(1, 5):
            names = ["a"] + [f"b{n}" for n in range(1, length + 1)]
            for depth in range(1, length + 1):
                for early, final, final_alias, element, mutable, context in itertools.product(
                    early_ops, final_ops, (0, length), elements, (False, True), contexts
                ):
                    prefix = ("var" if mutable else "let") + f" a={element};"
                    moves = [f"let {names[n]}=move {names[n-1]};" for n in range(1, length + 1)]
                    body = (prefix + "".join(moves[:depth])
                            + early_ops[early].format(name=names[depth])
                            + "".join(moves[depth:])
                            + final_ops[final].format(name=names[final_alias]))
                    wrapped = {
                        "top": body,
                        "if": f"if true{{{body}}}",
                        "while": f"while true{{{body}break;}}",
                        "match": f"match 1{{1=>{{{body}}},_=>{{}}}}",
                        "closure": f"let f=fn [](){{{body}}};Drop(f);",
                    }
                    src = (f"gen fn G()->I64{{{body}yield 1;}}fn Main(){{}}"
                           if context == "generator" else f"fn Main(){{{wrapped[context]}}}")
                    yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                           "axes": {"role": "moved_array_interleave", "length": length,
                                    "depth": depth, "early": early, "final": final,
                                    "final_alias": final_alias, "element": element,
                                    "mutable": mutable, "context": context}}

    if roles is None or "moved_array_close_order" in roles:
        consumed_uses = {
            "index": "let u=a[0];",
            "for": "for u in a{}",
            "binary": "let u=a[0]+1;",
            "unary": "let u=-a[0];",
            "closure": "let f=fn [view a](){let u=a[0]+1;};Drop(f);",
        }
        for pattern, use, element, mutable, context in itertools.product(
            ("consumed_then_move", "two_terminals"),
            consumed_uses,
            ("[]", "[1]"),
            (False, True),
            ("top", "if", "while", "match", "generator", "closure"),
        ):
            if pattern == "two_terminals" and use != "index":
                continue
            prefix = ("var" if mutable else "let") + f" a={element};let b=move a;"
            body = (prefix + consumed_uses[use] + "let c=move b;"
                    if pattern == "consumed_then_move" else
                    prefix + "let x=a[0]+1;let y=b[0][0];let z=b[1][0];")
            wrapped = {
                "top": body,
                "if": f"if true{{{body}}}",
                "while": f"while true{{{body}break;}}",
                "match": f"match 1{{1=>{{{body}}},_=>{{}}}}",
                "closure": f"let f=fn [](){{{body}}};Drop(f);",
            }
            src = (f"gen fn G()->I64{{{body}yield 1;}}fn Main(){{}}"
                   if context == "generator" else f"fn Main(){{{wrapped[context]}}}")
            yield {"id": hashlib.sha256(src.encode()).hexdigest()[:12], "src": src,
                   "axes": {"role": "moved_array_close_order", "pattern": pattern,
                            "use": use, "element": element, "mutable": mutable,
                            "context": context}}


def corpus_sha(items) -> str:
    h = hashlib.sha256()
    for it in items:
        h.update(it["src"].encode() + b"\n")
    return h.hexdigest()


if __name__ == "__main__":
    import sys
    seed = int(sys.argv[1]); limit = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2] != "-" else None
    roles = sys.argv[3].split(",") if len(sys.argv) > 3 else None
    items = list(programs(seed, limit, roles))
    print(json.dumps({"seed": seed, "count": len(items), "sha256": corpus_sha(items)}))
