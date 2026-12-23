//! Qué variables y parámetros de tipo se ven en un punto, por cómo está escrito el archivo.
use crate::ast::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Let, Var, Param(Mode), Loop, Bound, /** Parámetro de tipo; hasta dónde llega lo que se le pide. */ Generic(u32) }

#[derive(Clone, Debug)]
pub struct Local { pub name: String, pub at: Span, pub kind: Kind }

/// De fuera adentro: el último con un nombre es el que vale.
pub fn locals(ast: &[(u32, Decl)], at: u32) -> Vec<Local> {
    let mut w = Walk { at, out: vec![] };
    let i = ast.iter().rposition(|d| d.0 <= at);
    if let Some(i) = i { w.decl(&ast[i].1); }
    w.out
}

struct Walk { at: u32, out: Vec<Local> }

impl Walk {
    fn on(&self, s: Span) -> bool { s.start <= self.at && self.at <= s.end }
    fn add(&mut self, n: &Ident, kind: Kind) { if !n.name.is_empty() { self.out.push(Local { name: n.name.clone(), at: n.span, kind }); } }

    fn generics(&mut self, gs: &[Generic]) {
        for g in gs {
            let end = g.bounds.iter().map(|b| match b { Bound::Trait(t) => t.span.end, Bound::Call { span, .. } => span.end }).max().unwrap_or(g.name.span.end);
            self.add(&g.name, Kind::Generic(end));
        }
    }
    fn decl(&mut self, d: &Decl) {
        match d {
            Decl::Fn(f) => self.func(f),
            Decl::Adt(a) => self.generics(&a.generics),
            Decl::Const { value, .. } => self.expr(value),
            Decl::Trait { generics, methods, .. } | Decl::Impl { generics, methods, .. } => { self.generics(generics); self.methods(methods); }
            Decl::Extend { ty, methods } => {
                // `extend Caja<T>`: ahí se declara `T`.
                if let TypeKind::Path(_, args) = &ty.kind { for a in args { if let TypeKind::Path(p, sub) = &a.kind && let [n] = p.as_slice() && sub.is_empty() { self.add(n, Kind::Generic(n.span.end)); } } }
                self.methods(methods);
            }
            _ => {}
        }
    }
    fn methods(&mut self, fs: &[FnDecl]) { if let Some(f) = fs.iter().rfind(|f| f.span.start <= self.at) { self.func(f); } }
    fn func(&mut self, f: &FnDecl) {
        self.generics(&f.generics);
        self.params(&f.params, f.body.as_ref());
        if let Some(b) = &f.body { self.block(b); }
    }
    fn params(&mut self, ps: &[Param], body: Option<&Block>) {
        for p in ps {
            if self.on(p.name.span) || body.is_some_and(|b| self.on(b.span)) { self.add(&p.name, Kind::Param(p.mode)); }
            if let Some(d) = &p.default { self.expr(d); }
        }
    }
    fn block(&mut self, b: &Block) {
        if !self.on(b.span) { return; }
        for s in &b.stmts {
            if s.span.start > self.at { break; }
            self.stmt(s);
        }
    }
    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { mutable, name, value, .. } => {
                if self.at > value.span.end || self.on(name.span) { self.add(name, if *mutable { Kind::Var } else { Kind::Let }); } else { self.expr(value); }
            }
            StmtKind::Assign(a, b) | StmtKind::Compound(_, a, b, _) => { self.expr(a); self.expr(b); }
            StmtKind::Return(Some(e)) | StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::If(c, y, n) => { self.expr(c); self.block(y); if let Some(n) = n { self.block(n); } }
            StmtKind::While(c, b) => { self.expr(c); self.block(b); }
            StmtKind::For { name, iter, body, .. } => {
                self.expr(iter);
                if self.on(name.span) || self.on(body.span) { self.add(name, Kind::Loop); }
                self.block(body);
            }
            StmtKind::Match(e, arms) => self.arms(e, arms),
            StmtKind::Block(b) => self.block(b),
        }
    }
    fn arms(&mut self, e: &Expr, arms: &[Arm]) {
        self.expr(e);
        for a in arms {
            if !self.on(a.span) { continue; }
            self.pattern(&a.pat);
            if let Some(g) = &a.guard { self.expr(g); }
            self.block(&a.body);
        }
    }
    fn pattern(&mut self, p: &Pattern) {
        match &p.kind { PatKind::Bind(_, n) => self.add(n, Kind::Bound), PatKind::Ctor(_, ps) => for p in ps { self.pattern(p); }, _ => {} }
    }
    fn expr(&mut self, e: &Expr) {
        if !self.on(e.span) { return; }
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit | ExprKind::Name(_) => {}
            ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { self.expr(e); } },
            ExprKind::Array(v) => for x in v { self.expr(x); },
            ExprKind::Generic(e, _) | ExprKind::Field(e, _) | ExprKind::Access(_, e) | ExprKind::Try(e) | ExprKind::Neg(e) | ExprKind::Not(e) => self.expr(e),
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) => { self.expr(a); self.expr(b); }
            ExprKind::Range { lo, hi, .. } => { self.expr(lo); self.expr(hi); }
            ExprKind::Call(f, args) => { self.expr(f); for a in args { self.expr(&a.value); } }
            ExprKind::If(c, y, n) => { self.expr(c); self.block(y); self.block(n); }
            ExprKind::Match(e, arms) => self.arms(e, arms),
            ExprKind::Closure(c) => {
                for p in &c.params { if let Some(d) = &p.default { self.expr(d); } }
                self.params(&c.params, Some(&c.body));
                self.block(&c.body);
            }
        }
    }
}
