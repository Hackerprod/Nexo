//! Lo mismo que `nombres.n`, con la forma de `check.rs` y `lower.rs`.
use nexo::ast::*;
use std::collections::HashMap;
use std::rc::Rc;
#[derive(Clone, PartialEq, Eq, Hash)]
enum Ty { Unknown, Unit, Path(String, Vec<i64>), Named(String, i64), Number(i128), Flag(bool), Dyn(Vec<i64>) }
struct FnInfo { decl: Rc<FnDecl>, owner: i64 }
#[derive(Default)]
pub struct Checker { types: Vec<Ty>, ids: HashMap<Ty, i64>, fns: Vec<FnInfo>, by_name: HashMap<String, i64>, calls: HashMap<String, i64>, lines: i64, known: i64, free: i64, closures: i64 }
#[derive(Clone)]
struct Var { name: String, #[allow(dead_code)] ty: i64, slot: i64 }
struct Lower<'c> { c: &'c mut Checker, vars: Vec<Var>, code: Vec<i64>, next: i64 }
impl Checker {
    fn add(&mut self, t: Ty) -> i64 { if let Some(i) = self.ids.get(&t) { return *i; } let i = self.types.len() as i64; self.types.push(t.clone()); self.ids.insert(t, i); i }
    fn ty(&mut self, t: &Type) -> i64 {
        match &t.kind {
            TypeKind::Unit => self.add(Ty::Unit),
            TypeKind::Path(p, a) => { let mut name = p[0].name.clone(); for i in &p[1..] { name.push('.'); name.push_str(&i.name); } let args = a.iter().map(|x| self.ty(x)).collect(); self.add(Ty::Path(name, args)) }
            TypeKind::Named(n, x) => { let i = self.ty(x); self.add(Ty::Named(n.name.clone(), i)) }
            TypeKind::Int(n) => self.add(Ty::Number(*n)),
            TypeKind::Bool(b) => self.add(Ty::Flag(*b)),
            TypeKind::Dyn(bs) => { let ids = bs.iter().map(|b| match b { Bound::Trait(x) => self.ty(x), Bound::Call { ret, .. } => self.ty(ret) }).collect(); self.add(Ty::Dyn(ids)) }
            TypeKind::Work(x, _) => self.ty(x),
        }
    }
    fn declare(&mut self, f: FnDecl, owner: i64) { self.by_name.insert(f.name.name.clone(), self.fns.len() as i64); self.fns.push(FnInfo { decl: Rc::new(f), owner }); }
    pub fn program(&mut self, decls: Vec<Decl>) {
        for d in decls { match d { Decl::Fn(f) => self.declare(f, 0), Decl::Extend { ty, methods } => { let owner = self.ty(&ty); for m in methods { self.declare(m, owner); } } _ => {} } }
    }
    pub fn bodies(&mut self) {
        for i in 0..self.fns.len() {
            let f = self.fns[i].decl.clone();
            let owner = self.fns[i].owner;
            let mut low = Lower { c: self, vars: vec![], code: vec![], next: 0 };
            for p in &f.params { let t = match &p.ty { Some(x) => low.c.ty(x), None => owner }; low.bind(&p.name.name, t); }
            if let Some(b) = &f.body { low.block(b); }
            let n = low.code.len() as i64;
            self.lines += n;
        }
    }
    pub fn report(&self) -> String { format!("{} tipos, {} funciones, {} instrucciones, {} conocidos, {} sueltos, {} closures, {} llamadas distintas", self.types.len(), self.fns.len(), self.lines, self.known, self.free, self.closures, self.calls.len()) }
}
impl Lower<'_> {
    fn bind(&mut self, name: &str, ty: i64) { self.vars.push(Var { name: name.to_owned(), ty, slot: self.next }); self.next += 1; }
    fn find(&self, name: &str) -> i64 { self.vars.iter().rev().find(|v| v.name == name).map_or(-1, |v| v.slot) }
    fn block(&mut self, b: &Block) { let mark = self.vars.len(); for s in &b.stmts { self.stmt(s); } self.vars.truncate(mark); }
    fn arms(&mut self, arms: &[Arm]) { for a in arms { let mark = self.vars.len(); self.pattern(&a.pat); if let Some(g) = &a.guard { self.expr(g); } self.block(&a.body); self.vars.truncate(mark); } }
    fn pattern(&mut self, p: &Pattern) { match &p.kind { PatKind::Bind(_, n) => self.bind(&n.name, 0), PatKind::Ctor(_, args) => for a in args { self.pattern(a); }, _ => {} } self.code.push(1); }
    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => { self.expr(value); let t = ty.as_ref().map_or(0, |x| self.c.ty(x)); self.bind(&name.name, t); }
            StmtKind::Assign(a, b) => { self.expr(b); self.expr(a); }
            StmtKind::Compound(_, a, b, _) => { self.expr(a); self.expr(b); }
            StmtKind::Return(v) => if let Some(e) = v { self.expr(e); },
            StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::If(e, a, b) => { self.expr(e); self.block(a); if let Some(x) = b { self.block(x); } }
            StmtKind::While(e, b) => { self.expr(e); self.block(b); }
            StmtKind::For { name, iter, body, .. } => { self.expr(iter); self.bind(&name.name, 0); self.block(body); self.vars.pop(); }
            StmtKind::Match(e, a) => { self.expr(e); self.arms(a); }
            StmtKind::Region { name, capacity: e, body, .. } | StmtKind::Guard { value: e, name, body } => { self.expr(e); self.bind(&name.name, 0); self.block(body); self.vars.pop(); }
            StmtKind::Block(b) => self.block(b),
            _ => {}
        }
        self.code.push(2);
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Name(n) => { let at = self.find(n); if at >= 0 { self.c.known += 1; self.code.push(at); } else if self.c.by_name.contains_key(n) { self.c.known += 1; } else { self.c.free += 1; } }
            ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(x) = p { self.expr(x); } },
            ExprKind::Generic(x, ts) => { self.expr(x); for t in ts { self.c.ty(t); } }
            ExprKind::List(v) => for x in v { self.expr(x); },
            ExprKind::Field(x, n) => { self.expr(x); *self.c.calls.entry(n.name.clone()).or_default() += 1; }
            ExprKind::Index(x, i) => { self.expr(x); self.expr(i); }
            ExprKind::Call(x, a) => { self.expr(x); for y in a { self.expr(&y.value); } }
            ExprKind::Access(_, x) | ExprKind::Try(x) | ExprKind::Await(x) | ExprKind::Neg(x) | ExprKind::Not(x) => self.expr(x),
            ExprKind::Bin(_, a, b, _) => { self.expr(a); self.expr(b); }
            ExprKind::Range { lo, hi, .. } => { self.expr(lo); self.expr(hi); }
            ExprKind::If(x, a, b) => { self.expr(x); self.block(a); self.block(b); }
            ExprKind::Match(x, a) => { self.expr(x); self.arms(a); }
            ExprKind::Closure(x) => {
                self.c.closures += 1;
                let mut inner = Lower { vars: self.vars.clone(), code: vec![], next: self.next, c: self.c };
                for p in &x.params { let t = match &p.ty { Some(y) => inner.c.ty(y), None => 0 }; inner.bind(&p.name.name, t); }
                inner.block(&x.body);
                let n = inner.code.len() as i64;
                self.c.lines += n;
            }
            _ => {}
        }
        self.code.push(3);
    }
}
