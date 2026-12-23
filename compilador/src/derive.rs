//! `@derive(JsonEncode)`: escribe el `impl` que se escribiría a mano. Lo que falle
//! señala al campo cuyo tipo no se puede convertir.
use crate::ast::*;

/// Nombre de `std.json` dentro del módulo del tipo; no se puede escribir en un programa.
const JSON: &str = "std.json";

pub fn expand(decls: &mut Vec<(usize, Decl)>) {
    let mut new = vec![];
    let mut ready = std::collections::HashSet::new();
    for (m, d) in decls.iter_mut() {
        let Decl::Adt(a) = d else { continue };
        // Un puntero de C no tiene nada que escribir: el comprobador dirá que no se puede.
        if matches!(a.body, AdtBody::Handle(_)) { continue; }
        let Some(at) = a.derives.iter().position(|x| x.name == "JsonEncode") else { continue };
        let span = a.derives.remove(at).span;
        let path = |n: &str| vec![id(n, span)];
        if ready.insert(*m) { new.push((*m, Decl::Use { public: false, items: vec![UseItem { path: ["std", "json"].map(|n| id(n, span)).to_vec(), alias: id(JSON, span) }] })); }
        let ty = |p: Vec<Ident>, args| Type { kind: TypeKind::Path(p, args), span };
        let json = |n: &str| ty(vec![id(JSON, span), id(n, span)], vec![]);
        let mut generics = a.generics.clone();
        for g in &mut generics { g.bounds.push(Bound::Trait(json("JsonEncode"))); }
        let args = generics.iter().map(|g| ty(vec![g.name.clone()], vec![])).collect();
        let body = match &a.body {
            AdtBody::Struct(fs) => object(fs.iter().map(|f| field(&f.name.name, ex(ExprKind::Field(Box::new(name("self", f.ty.span)), f.name.clone()), f.ty.span))).collect(), span),
            AdtBody::Enum(vs) => ex(ExprKind::Match(Box::new(name("self", span)), vs.iter().map(|v| arm(&a.name, v, span)).collect()), span),
            AdtBody::Handle(_) => unreachable!(),
        };
        let method = FnDecl {
            name: id("ToJson", span), public: false, is_gen: false, generics: vec![],
            params: vec![Param { name: id("self", span), mode: Mode::View, ty: None, default: None }],
            ret: Some(json("Json")), with: None,
            body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Return(Some(body)), span }], span }),
            wheres: vec![], external: None, free: None, test: None, span,
        };
        new.push((*m, Decl::Impl { generics, tr: json("JsonEncode"), ty: ty(path(&a.name.name), args), assoc: vec![], methods: vec![method] }));
    }
    decls.extend(new);
}

fn id(n: &str, span: Span) -> Ident { Ident { name: n.to_owned(), span } }
fn ex(kind: ExprKind, span: Span) -> Expr { Expr { kind, span } }
fn name(n: &str, span: Span) -> Expr { ex(ExprKind::Name(n.to_owned()), span) }
fn text(n: &str, span: Span) -> Expr { ex(ExprKind::Str(vec![StrPart::Text(n.to_owned())]), span) }
/// `json.f(args)`, o `json.Json.f(args)` si es una variante.
fn call(path: &[&str], args: Vec<Expr>, span: Span) -> Expr {
    let f = path.iter().fold(name(JSON, span), |e, n| ex(ExprKind::Field(Box::new(e), id(n, span)), span));
    ex(ExprKind::Call(Box::new(f), args.into_iter().map(|value| Arg { label: None, value }).collect()), span)
}
fn field(n: &str, value: Expr) -> Expr {
    let span = value.span;
    call(&["Field"], vec![text(n, span), value], span)
}
fn object(fields: Vec<Expr>, span: Span) -> Expr { call(&["Json", "Object"], vec![ex(ExprKind::Array(fields), span)], span) }

/// `Punto` → "Punto"; `Radio(5)` → {"Radio":5}; `Lado(2, 3)` → {"Lado":[2,3]}.
fn arm(adt: &Ident, v: &Variant, span: Span) -> Arm {
    let names: Vec<_> = (0..v.payload.len()).map(|i| format!("x{i}")).collect();
    let pats = names.iter().zip(&v.payload).map(|(n, t)| Pattern { kind: PatKind::Bind(Mode::View, id(n, t.span)), span: t.span }).collect();
    let values: Vec<_> = names.iter().zip(&v.payload).map(|(n, t)| name(n, t.span)).collect();
    let value = match values.len() {
        0 => call(&["Json", "Text"], vec![text(&v.name.name, span)], span),
        1 => object(vec![field(&v.name.name, values.into_iter().next().unwrap())], span),
        _ => {
            let items = values.into_iter().map(|x| { let s = x.span; let f = ex(ExprKind::Field(Box::new(x), id("ToJson", s)), s); ex(ExprKind::Call(Box::new(f), vec![]), s) }).collect();
            object(vec![field(&v.name.name, call(&["Json", "List"], vec![ex(ExprKind::Array(items), span)], span))], span)
        }
    };
    Arm { pat: Pattern { kind: PatKind::Ctor(vec![adt.clone(), v.name.clone()], pats), span }, guard: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Value(value), span }], span }, span }
}
