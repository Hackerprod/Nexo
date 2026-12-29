//! La convención de nombres (F0-D15 §2.3). `nexo fmt` avisa, `--check` falla y `--fix-names` los cambia (`rename.rs`).
//! Solo mira declaraciones: quien usa un nombre lo escribe como esté declarado.
use crate::ast::*;

/// El nombre tal como está y el que pide la convención.
pub struct Odd { pub span: Span, pub name: String, pub want: String }

pub fn check(ast: &[Decl]) -> Vec<Odd> {
    let mut c = Check { out: vec![] };
    for d in ast { c.decl(d); }
    c.out.sort_by_key(|o| o.span.start);
    c.out
}

#[derive(Clone, Copy, PartialEq)]
enum Style { Pascal, Camel, Module }
use Style::*;

/// Separa en palabras por `_`, por minúscula→mayúscula y antes de la última mayúscula de una serie.
fn convert(name: &str, style: Style) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut words = vec![String::new()];
    for (i, &x) in c.iter().enumerate() {
        let lower = |i: usize| c.get(i).is_some_and(char::is_ascii_lowercase);
        let cut = x == '_' || x.is_ascii_uppercase() && i > 0 && (lower(i - 1) || c[i - 1].is_ascii_uppercase() && lower(i + 1));
        if cut { words.push(String::new()); }
        if x != '_' { words.last_mut().unwrap().push(x.to_ascii_lowercase()); }
    }
    words.retain(|w| !w.is_empty());
    if style == Module { return words.join("_"); }
    let mut o = String::new();
    for (i, w) in words.iter().enumerate() {
        if i == 0 && style == Camel { o.push_str(w); } else { o.push_str(&w[..1].to_ascii_uppercase()); o.push_str(&w[1..]); }
    }
    o
}

/// Cómo se llamaría una función.
pub fn function(name: &str) -> String { convert(name, Pascal) }
/// Un nombre suelto de un patrón que se sabe que es una variable.
pub fn bound(n: &Ident) -> Option<Odd> { let mut c = Check { out: vec![] }; c.name(n, Camel); c.out.pop() }

struct Check { out: Vec<Odd> }
impl Check {
    fn name(&mut self, n: &Ident, style: Style) {
        // Un `_` delante dice «no se usa»; `self` es del lenguaje.
        let (lead, word) = if style == Camel { n.name.split_at(n.name.len() - n.name.trim_start_matches('_').len()) } else { ("", n.name.as_str()) };
        if word.is_empty() || word == "self" { return; }
        let want = convert(word, style);
        // `_1`, o un nombre que empezaría por cifra: no hay a qué cambiarlo.
        if want == word || !want.starts_with(|c: char| c.is_ascii_alphabetic()) { return; }
        // `type_`: el `_` lo aparta de una palabra reservada.
        if lead.is_empty() && crate::lex::KEYWORDS.contains(&want.as_str()) { return; }
        self.out.push(Odd { span: n.span, name: n.name.clone(), want: format!("{lead}{want}") });
    }
    fn either(&mut self, n: &Ident, public: Vis) { self.name(n, if public.shared() { Pascal } else { Camel }); }

    fn decl(&mut self, d: &Decl) {
        match d {
            Decl::Fn(f) => self.func(f),
            Decl::Adt(a) => {
                self.name(&a.name, Pascal);
                self.generics(&a.generics);
                match &a.body {
                    AdtBody::Struct(fs) => for f in fs { self.either(&f.name, f.public); },
                    AdtBody::Enum(vs) => for v in vs { self.name(&v.name, Pascal); for n in &v.labels { self.name(n, Camel); } },
                    AdtBody::Handle(_) => {}
                }
            }
            Decl::Const { name, public, value, .. } => { self.either(name, *public); self.expr(value); }
            Decl::Alias { name, .. } => self.name(name, Pascal),
            Decl::Trait { name, generics, assoc, methods, .. } => {
                self.name(name, Pascal);
                self.generics(generics);
                for a in assoc { self.name(&a.name, Pascal); }
                for m in methods { self.func(m); }
            }
            // Los nombres de un `impl` los pone el trait, pero sus parámetros son suyos.
            Decl::Impl { generics, methods, .. } => { self.generics(generics); for m in methods { self.func(m); } }
            Decl::Extend { methods, .. } => for m in methods { self.func(m); },
            Decl::Mod { name, .. } => self.name(name, Module),
            Decl::Use { .. } | Decl::UseExtension(_) => {}
        }
    }
    fn generics(&mut self, gs: &[Generic]) {
        for g in gs {
            // `n: I64` es un valor constante, no un tipo.
            let value = matches!(g.bounds.as_slice(), [Bound::Trait(Type { kind: TypeKind::Path(p, a), .. })]
                if a.is_empty() && p.len() == 1 && matches!(p[0].name.as_str(), "Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64"));
            // La disposición de una tabla se escribe de las dos formas: `L` y `layout`.
            if matches!(g.bounds.as_slice(), [Bound::Trait(Type { kind: TypeKind::Path(p, _), .. })] if p.last().unwrap().name == "TableLayout") { continue; }
            self.name(&g.name, if value { Camel } else { Pascal });
        }
    }
    fn func(&mut self, f: &FnDecl) {
        // Una función externa privada suele tener al lado la pública, con el nombre bueno.
        if f.external.is_none() || f.public.shared() { self.name(&f.name, Pascal); }
        self.generics(&f.generics);
        self.params(&f.params);
        if let Some(b) = &f.body { self.block(b); }
    }
    fn params(&mut self, ps: &[Param]) {
        for p in ps { self.name(&p.name, Camel); if let Some(e) = &p.default { self.expr(e); } }
    }
    fn block(&mut self, b: &Block) { for s in &b.stmts { self.stmt(s); } }
    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { name, value, .. } => { self.name(name, Camel); self.expr(value); }
            StmtKind::Assign(a, b) | StmtKind::Compound(_, a, b, _) => { self.expr(a); self.expr(b); }
            StmtKind::Return(e) => if let Some(e) = e { self.expr(e); },
            StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::If(c, a, b) => { self.expr(c); self.block(a); if let Some(b) = b { self.block(b); } }
            StmtKind::While(c, b) => { self.expr(c); self.block(b); }
            StmtKind::For { name, iter, body, .. } => { self.name(name, Camel); self.expr(iter); self.block(body); }
            StmtKind::Region { name, capacity: e, body, .. } | StmtKind::Guard { name, value: e, body } => { self.name(name, Camel); self.expr(e); self.block(body); }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Match(e, arms) => { self.expr(e); self.arms(arms); }
            StmtKind::Block(b) => self.block(b),
        }
    }
    fn arms(&mut self, arms: &[Arm]) {
        for a in arms { self.pattern(&a.pat); if let Some(g) = &a.guard { self.expr(g); } self.block(&a.body); }
    }
    fn pattern(&mut self, p: &Pattern) {
        match &p.kind {
            // Con mayúscula puede ser una variante sin datos: aquí no se sabe.
            PatKind::Bind(m, n) => if *m != Mode::View || !n.name.starts_with(|c: char| c.is_ascii_uppercase()) { self.name(n, Camel); },
            PatKind::Ctor(_, ps) | PatKind::Or(ps) => for p in ps { self.pattern(p); },
            _ => {}
        }
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { self.expr(e); } },
            ExprKind::Generic(e, _) | ExprKind::Field(e, _) | ExprKind::Access(_, e) | ExprKind::Try(e) | ExprKind::Await(e) | ExprKind::Neg(e) | ExprKind::Not(e) => self.expr(e),
            ExprKind::List(v) => for e in v { self.expr(e); },
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) | ExprKind::Range { lo: a, hi: b, .. } => { self.expr(a); self.expr(b); }
            ExprKind::Call(f, args) => { self.expr(f); for a in args { self.expr(&a.value); } }
            ExprKind::If(c, a, b) => { self.expr(c); self.block(a); self.block(b); }
            ExprKind::Match(e, arms) => { self.expr(e); self.arms(arms); }
            ExprKind::Closure(c) => { self.params(&c.params); self.block(&c.body); }
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit | ExprKind::Name(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversion() {
        for (from, pascal, camel) in [
            ("HTTPServer", "HttpServer", "httpServer"), ("read_text", "ReadText", "readText"), ("max_connections", "MaxConnections", "maxConnections"),
            ("I64", "I64", "i64"), ("x", "X", "x"), ("GET", "Get", "get"), ("vx2", "Vx2", "vx2"),
        ] {
            assert_eq!((convert(from, Pascal).as_str(), convert(from, Camel).as_str()), (pascal, camel));
            assert_eq!(convert(pascal, Pascal), pascal);
            assert_eq!(convert(camel, Camel), camel);
        }
        assert_eq!(convert("redLocal", Module), "red_local");
        // Un `_` detrás aparta el nombre de una palabra reservada; en los demás, sobra.
        for (name, want) in [("type_", None), ("with_", None), ("edit_", Some("edit")), ("largo_", Some("largo"))] {
            assert_eq!(bound(&Ident { name: name.into(), span: Span::default() }).map(|o| o.want).as_deref(), want, "{name}");
        }
    }
}
