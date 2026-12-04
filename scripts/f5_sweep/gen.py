"""Generador determinista por ejes de fuentes F5.

Ejes: rol (donde cae la expresion) x expresion x contenedor/elemento x API x anidamiento.
Cada programa lleva sus ejes; el orden y la muestra dependen solo de la semilla.
"""
from __future__ import annotations
import hashlib, itertools, json, random

# Expresiones: (nombre, texto, tipo) -- t es Bool, a/b arrays se declaran en el prefijo.
EXPRS = [
    ("and", "t and t", "Bool"), ("or", "t or t", "Bool"), ("not", "not t", "Bool"),
    ("and3", "t and t and t", "Bool"), ("mix", "(t and t) or t", "Bool"),
    ("cmp", "1<2", "Bool"), ("cmp_and", "(1<2) and (2<3)", "Bool"),
    ("arith", "1+2", "I64"), ("arith_mul", "2*3-1", "I64"),
    ("bad_arith_l", "(t and t)/(1<t+1)", "I64"),     # F4: error izquierdo omitido
    ("bad_or_l", "(t or t)-(t<t+t)", "I64"),
    ("bad_add", "1+t", "I64"), ("bad_not", "not 1", "Bool"), ("bad_and", "1 and t", "Bool"),
    ("neg", "-3", "I64"), ("lit_bool", "true", "Bool"), ("lit_int", "7", "I64"),
]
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
    "assign": "var z=0;z={E};",
    "compound": "var z=0;z+={E};",
}
APIS = {
    "none": "", "len": "let n=Len(a);", "pop": "let p=Pop(edit a);",
    "push1": "Push(edit a,1);", "join": "let j=JoinArrays(a,a);",
}
NEST = {0: "{E}", 1: "({E})", 2: "(({E}))", 3: "((({E})))"}


def programs(seed: int, limit: int | None = None):
    rnd = random.Random(seed)
    combos = list(itertools.product(sorted(ROLES), EXPRS, CONTAINERS, sorted(APIS), sorted(NEST)))
    combos.sort(key=lambda c: (c[0], c[1][0], c[2][0], c[3], c[4]))
    if limit is not None and limit < len(combos):
        combos = rnd.sample(combos, limit)
        combos.sort(key=lambda c: (c[0], c[1][0], c[2][0], c[3], c[4]))
    for role, (en, et, ty), (cn, cpre, cel), api, nest in combos:
        e = NEST[nest].replace("{E}", et)
        body = ROLES[role].replace("{E}", e).replace("{{", "{").replace("}}", "}")
        pre = "let t=true;" + cpre
        src = "fn Main(){" + pre + APIS[api] + body + "}"
        axes = {"role": role, "expr": en, "expr_type": ty, "container": cn,
                "elem": cel, "api": api, "nest": nest}
        pid = hashlib.sha256(src.encode()).hexdigest()[:12]
        yield {"id": pid, "src": src, "axes": axes}


def corpus_sha(items) -> str:
    h = hashlib.sha256()
    for it in items:
        h.update(it["src"].encode() + b"\n")
    return h.hexdigest()


if __name__ == "__main__":
    import sys
    seed = int(sys.argv[1]); limit = int(sys.argv[2]) if len(sys.argv) > 2 else None
    items = list(programs(seed, limit))
    print(json.dumps({"seed": seed, "count": len(items), "sha256": corpus_sha(items)}))
