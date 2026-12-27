//! El mismo texto que `nexo/dump.n`, hecho con el compilador de Rust, que es la referencia.
use nexo::{ast::*, diag::Diag, lex::{Part, Tok, Token}};
use std::fmt::Write;

pub struct Out(pub String);
fn num(x: f64) -> String { format!("{x:?}") }
macro_rules! put { ($o:expr, $($a:tt)*) => { { let _ = write!($o.0, $($a)*); } } }

impl Out {
    fn quote(&mut self, s: &str) { put!(self, "\"{}\"", s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('"', "\\\"")); }
    fn sp(&mut self, s: Span) { put!(self, "@{}-{}", s.start, s.end); }
    fn id(&mut self, i: &Ident) { put!(self, " "); self.quote(&i.name); self.sp(i.span); }
    fn ids(&mut self, v: &[Ident]) { put!(self, " ["); for i in v { self.id(i); } put!(self, "]"); }
    fn opt<X>(&mut self, v: Option<&X>, f: impl FnOnce(&mut Self, &X)) { match v { Some(x) => f(self, x), None => put!(self, " -") } }
    fn text(&mut self, v: Option<&String>) { put!(self, " "); match v { Some(s) => self.quote(s), None => put!(self, "-") } }
    pub fn token(&mut self, t: &Token) {
        match &t.tok {
            Tok::Name(n) => { put!(self, "n "); self.quote(n); }
            Tok::Kw(n) => put!(self, "k {n}"),
            Tok::Int(n) => put!(self, "i {n}"),
            Tok::Float(n) => put!(self, "f {}", num(*n)),
            Tok::Sym(n) => put!(self, "s {n}"),
            Tok::Eof => put!(self, "eof"),
            Tok::Str(p) => {
                put!(self, "t(");
                for x in p { match x { Part::Text(s) => self.quote(s), Part::Hole(h) => { put!(self, "("); for y in h { self.token(y); put!(self, ","); } put!(self, ")"); } } }
                put!(self, ")");
            }
        }
        put!(self, " {} {} {}", t.start, t.end, t.nl);
    }
    pub fn diag(&mut self, d: &Diag) { put!(self, "! {} {} {} {}", d.code, d.start, d.end, d.msg); if let Some(h) = &d.help { put!(self, " = {h}"); } put!(self, "\n"); }
    fn ty(&mut self, t: &Type) {
        put!(self, " (");
        match &t.kind {
            TypeKind::Unit => put!(self, "Unit"),
            TypeKind::Path(p, a) => { put!(self, "Path"); self.ids(p); self.tys(a); }
            TypeKind::Named(n, x) => { put!(self, "Named"); self.id(n); self.tys(std::slice::from_ref(x)); }
            TypeKind::Int(n) => put!(self, "Int {n}"),
            TypeKind::Bool(b) => put!(self, "Bool {b}"),
            TypeKind::Dyn(b) => { put!(self, "Dyn"); for x in b { self.bound(x); } }
            TypeKind::Work(x, w) => { put!(self, "Work"); self.tys(std::slice::from_ref(x)); self.with(w); }
        }
        put!(self, ")");
        self.sp(t.span);
    }
    fn tys(&mut self, v: &[Type]) { put!(self, " ["); for t in v { self.ty(t); } put!(self, "]"); }
    fn bound(&mut self, b: &Bound) {
        match b {
            Bound::Trait(t) => self.ty(t),
            Bound::Call { calls, params, names, ret, origins, with, span } => {
                put!(self, " (Call Calls.{calls:?}");
                for (i, (m, t)) in params.iter().enumerate() { self.opt(names[i].as_ref(), Self::id); put!(self, " Mode.{m:?}"); self.ty(t); }
                self.ty(ret);
                self.prov(origins);
                self.opt(with.as_ref(), Self::with);
                put!(self, ")");
                self.sp(*span);
            }
        }
    }
    fn with(&mut self, w: &With) { put!(self, " (With"); self.ids(&w.items); for o in &w.ops { self.id(&o.0); self.ids(&o.1); } put!(self, ")"); self.sp(w.span); }
    fn prov(&mut self, p: &Provenance) {
        self.opt(p.from.as_ref(), |s, v| s.ids(v));
        self.opt(p.later.as_ref(), |s, v| s.ids(v));
        put!(self, " [");
        for r in &p.retains { self.id(&r.0); self.id(&r.1); }
        put!(self, "]");
    }
    fn generics(&mut self, v: &[Generic]) { put!(self, " <"); for g in v { self.id(&g.name); for b in &g.bounds { self.bound(b); } } put!(self, ">"); }
    fn params(&mut self, v: &[Param]) { put!(self, " ["); for p in v { self.id(&p.name); put!(self, " Mode.{:?}", p.mode); self.opt(p.ty.as_ref(), Self::ty); self.opt(p.default.as_ref(), Self::ex); } put!(self, "]"); }
    fn func(&mut self, f: &FnDecl) {
        put!(self, " (Fn");
        self.id(&f.name);
        put!(self, " {} {} {}", f.public, f.is_gen, f.is_async);
        self.generics(&f.generics);
        self.params(&f.params);
        self.opt(f.ret.as_ref(), Self::ty);
        self.prov(&f.origins);
        self.opt(f.with.as_ref(), Self::with);
        self.opt(f.body.as_ref(), Self::block);
        self.generics(&f.wheres);
        self.text(f.external.as_ref());
        self.text(f.free.as_ref());
        self.opt(f.test.as_ref(), |s, t| {
            s.text(t.fails.as_ref());
            s.opt(t.timeout.as_ref(), |s, x| put!(s, " {}", num(*x)));
            s.opt(t.memory.as_ref(), |s, x| put!(s, " {x}"));
            s.sp(t.span);
        });
        put!(self, ")");
        self.sp(f.span);
    }
    fn members(&mut self, a: &[Assoc], m: &[FnDecl]) {
        for a in a { self.id(&a.name); for b in &a.bounds { self.bound(b); } self.opt(a.ty.as_ref(), Self::ty); }
        for f in m { self.func(f); }
    }
    fn adt(&mut self, a: &AdtDecl) {
        put!(self, "(Adt");
        self.id(&a.name);
        put!(self, " {}", a.public);
        self.generics(&a.generics);
        self.ids(&a.derives);
        self.opt(a.storage.as_ref(), |s, x| { s.ty(&x.element); s.ids(&x.copy); s.ids(&x.drop); s.sp(x.at); });
        match &a.body {
            AdtBody::Struct(fs) => { put!(self, " Struct"); for f in fs { self.id(&f.name); put!(self, " {}", f.public); self.ty(&f.ty); self.opt(f.json.as_ref(), |s, j| { s.opt(j.name.as_ref(), Self::id); s.sp(j.span); }); } }
            AdtBody::Enum(vs) => { put!(self, " Enum"); for v in vs { self.id(&v.name); self.tys(&v.payload); self.ids(&v.labels); } }
            AdtBody::Handle(c) => { put!(self, " Handle"); self.text(c.as_ref()); }
        }
        put!(self, ")");
    }
    pub fn decl(&mut self, d: &Decl) {
        match d {
            Decl::Fn(f) => return self.func(f),
            Decl::Adt(a) => return self.adt(a),
            Decl::Const { name, public, ty, value } => { put!(self, "(Const"); self.id(name); put!(self, " {public}"); self.ty(ty); self.ex(value); }
            Decl::Alias { name, public, ty } => { put!(self, "(Alias"); self.id(name); put!(self, " {public}"); self.ty(ty); }
            Decl::Trait { name, public, generics, assoc, methods } => { put!(self, "(Trait"); self.id(name); put!(self, " {public}"); self.generics(generics); self.members(assoc, methods); }
            Decl::Impl { generics, tr, ty, assoc, methods } => { put!(self, "(Impl"); self.generics(generics); self.ty(tr); self.ty(ty); self.members(assoc, methods); }
            Decl::Extend { ty, methods } => { put!(self, "(Extend"); self.ty(ty); self.members(&[], methods); }
            Decl::Mod { name, public, foreign, links } => { put!(self, "(Mod"); self.id(name); put!(self, " {public} {foreign}"); for x in links { self.quote(x); } }
            Decl::Use { public, items } => { put!(self, "(Use {public}"); for i in items { self.ids(&i.path); self.id(&i.alias); } }
            Decl::UseExtension(p) => { put!(self, "(UseExt"); self.ids(p); }
        }
        put!(self, ")");
    }
    fn block(&mut self, b: &Block) { put!(self, " {{"); for s in &b.stmts { self.st(s); } put!(self, "}}"); self.sp(b.span); }
    fn ex(&mut self, e: &Expr) {
        put!(self, " (");
        match &e.kind {
            ExprKind::Int(n) => put!(self, "Int {n}"),
            ExprKind::Float(n) => put!(self, "Float {}", num(*n)),
            ExprKind::Bool(b) => put!(self, "Bool {b}"),
            ExprKind::Unit => put!(self, "Unit"),
            ExprKind::Str(p) => { put!(self, "Str"); for x in p { match x { StrPart::Text(s) => self.quote(s), StrPart::Hole(h) => self.ex(h) } } }
            ExprKind::Name(n) => put!(self, "Name {n}"),
            ExprKind::Generic(x, t) => { put!(self, "Generic"); self.ex(x); self.tys(t); }
            ExprKind::List(v) => { put!(self, "List"); for x in v { self.ex(x); } }
            ExprKind::Field(x, n) => { put!(self, "Field"); self.ex(x); self.id(n); }
            ExprKind::Index(x, i) => { put!(self, "Index"); self.ex(x); self.ex(i); }
            ExprKind::Call(x, a) => { put!(self, "Call"); self.ex(x); for y in a { self.opt(y.label.as_ref(), Self::id); self.ex(&y.value); } }
            ExprKind::Access(m, x) => { put!(self, "Access Mode.{m:?}"); self.ex(x); }
            ExprKind::Try(x) => { put!(self, "Try"); self.ex(x); }
            ExprKind::Await(x) => { put!(self, "Await"); self.ex(x); }
            ExprKind::Neg(x) => { put!(self, "Neg"); self.ex(x); }
            ExprKind::Not(x) => { put!(self, "Not"); self.ex(x); }
            ExprKind::Bin(o, a, b, s) => { put!(self, "Bin BinOp.{o:?}"); self.ex(a); self.ex(b); self.sp(*s); }
            ExprKind::Range { lo, hi, inclusive } => { put!(self, "Range {inclusive}"); self.ex(lo); self.ex(hi); }
            ExprKind::If(c, a, b) => { put!(self, "If"); self.ex(c); self.block(a); self.block(b); }
            ExprKind::Match(x, a) => { put!(self, "Match"); self.ex(x); self.arms(a); }
            ExprKind::Closure(c) => {
                put!(self, "Closure {}", c.is_async);
                match &c.captures { Some(k) => { put!(self, " ["); for x in k { put!(self, " CapKind.{:?}", x.0); self.id(&x.1); } put!(self, "]"); } None => put!(self, " -") }
                self.params(&c.params);
                self.opt(c.ret.as_ref(), Self::ty);
                self.prov(&c.origins);
                self.opt(c.with.as_ref(), Self::with);
                self.block(&c.body);
            }
        }
        put!(self, ")");
        self.sp(e.span);
    }
    fn arms(&mut self, v: &[Arm]) { for a in v { self.pat(&a.pat); self.opt(a.guard.as_ref(), Self::ex); self.block(&a.body); self.sp(a.span); } }
    fn pat(&mut self, p: &Pattern) {
        put!(self, " (");
        match &p.kind {
            PatKind::Str(s) => { put!(self, "Str"); self.quote(s); }
            PatKind::Any => put!(self, "Any"),
            PatKind::Int(n) => put!(self, "Int {n}"),
            PatKind::Bool(b) => put!(self, "Bool {b}"),
            PatKind::Bind(m, i) => { put!(self, "Bind Mode.{m:?}"); self.id(i); }
            PatKind::Ctor(c, a) => { put!(self, "Ctor"); self.ids(c); for x in a { self.pat(x); } }
            PatKind::Unit => put!(self, "Unit"),
            PatKind::Or(v) => { put!(self, "Or"); for x in v { self.pat(x); } }
        }
        put!(self, ")");
        self.sp(p.span);
    }
    fn st(&mut self, s: &Stmt) {
        put!(self, " (");
        match &s.kind {
            StmtKind::Let { mutable, name, ty, value } => { put!(self, "Let {mutable}"); self.id(name); self.opt(ty.as_ref(), Self::ty); self.ex(value); }
            StmtKind::Assign(a, b) => { put!(self, "Assign"); self.ex(a); self.ex(b); }
            StmtKind::Compound(o, a, b, at) => { put!(self, "Compound BinOp.{o:?}"); self.ex(a); self.ex(b); self.sp(*at); }
            StmtKind::Return(v) => { put!(self, "Return"); self.opt(v.as_ref(), Self::ex); }
            StmtKind::Value(v) => { put!(self, "Value"); self.ex(v); }
            StmtKind::Yield(v) => { put!(self, "Yield"); self.ex(v); }
            StmtKind::If(c, a, b) => { put!(self, "If"); self.ex(c); self.block(a); self.opt(b.as_ref(), Self::block); }
            StmtKind::While(c, b) => { put!(self, "While"); self.ex(c); self.block(b); }
            StmtKind::For { edit, name, iter, body } => { put!(self, "For {edit}"); self.id(name); self.ex(iter); self.block(body); }
            StmtKind::Break => put!(self, "Break"),
            StmtKind::Continue => put!(self, "Continue"),
            StmtKind::Match(e, a) => { put!(self, "Match"); self.ex(e); self.arms(a); }
            StmtKind::Region { name, capacity, executor, body } => { put!(self, "Region"); self.id(name); self.ex(capacity); self.opt(executor.as_ref(), Self::id); self.block(body); }
            StmtKind::Guard { value, name, body } => { put!(self, "Guard"); self.ex(value); self.id(name); self.block(body); }
            StmtKind::Block(b) => { put!(self, "Block"); self.block(b); }
            StmtKind::Expr(e) => { put!(self, "Expr"); self.ex(e); }
        }
        put!(self, ")");
        self.sp(s.span);
    }
}
