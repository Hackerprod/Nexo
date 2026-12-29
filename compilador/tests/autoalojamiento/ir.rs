//! El programa ya comprobado, escrito para que lo lea `nexo/ir_read.n`. Es de paso: sobra cuando el comprobador en Nexo dé la IR entera.
//! Números separados por espacios, y los textos como `largo:texto`. Las variantes van por su número, en el orden de `src/ir.rs`.
use nexo::ast::Mode;
use nexo::ir::*;
use std::fmt::Write;

pub struct Ir(String);
macro_rules! n { ($s:expr, $($x:expr),*) => { { $( let _ = write!($s.0, "{} ", $x); )* } } }

pub fn program(p: &Program) -> String {
    let mut o = Ir(String::new());
    let library = nexo::stdlib::library(p);
    n!(o, p.files.len());
    for ((name, text), lib) in p.files.iter().zip(library) { o.text(name); o.text(text); n!(o, u8::from(lib)); }
    n!(o, p.types.len());
    for t in &p.types { o.ty(t); }
    n!(o, p.funcs.len());
    for f in &p.funcs { o.func(f); }
    n!(o, p.main, p.report, p.foreign.len());
    for f in &p.foreign {
        o.text(&f.symbol);
        n!(o, f.params.len());
        for (m, t) in &f.params { n!(o, match m { Mode::View => 0, Mode::Edit => 1, Mode::Move => 2 }, t); }
        n!(o, f.ret);
        o.maybe(f.free.as_deref());
        n!(o, f.mask);
    }
    n!(o, p.names.len());
    for x in &p.names { o.text(x); }
    n!(o, p.upgrades.len());
    for (a, b, f) in &p.upgrades { n!(o, a, b, f); }
    o.0
}

impl Ir {
    fn text(&mut self, s: &str) { let _ = write!(self.0, "{}:{s} ", s.len()); }
    fn maybe(&mut self, s: Option<&str>) { match s { Some(s) => { n!(self, 1); self.text(s); } None => n!(self, 0) } }
    fn ty(&mut self, t: &TyDef) {
        match t {
            TyDef::Unit => n!(self, 0), TyDef::Bool => n!(self, 1), TyDef::Int(k) => n!(self, 2, *k as u8), TyDef::F32 => n!(self, 3), TyDef::F64 => n!(self, 4), TyDef::String => n!(self, 5),
            TyDef::List(e) => n!(self, 6, e), TyDef::Array(e, k) => n!(self, 7, e, k), TyDef::Slice(e) => n!(self, 8, e),
            TyDef::Struct { name, fields, close } => { n!(self, 9); self.text(name); n!(self, u8::from(*close), fields.len()); for (f, t) in fields { self.text(f); n!(self, t); } }
            TyDef::Enum { name, variants, close, labels } => { n!(self, 10); self.text(name); n!(self, u8::from(*close), variants.len()); for (i, (v, ts)) in variants.iter().enumerate() { self.text(v); n!(self, ts.len()); for t in ts { n!(self, t); } let l = labels.get(i).map_or(&[][..], |x| x); n!(self, l.len()); for x in l { self.text(x); } } }
            TyDef::Closure { func, caps } => { n!(self, 11, func, caps.len()); for (c, m, t) in caps { self.text(c); n!(self, u8::from(*m == CapMode::Ref), t); } }
            TyDef::Gen { func, item } => n!(self, 12, func, item),
            TyDef::Future(e) => n!(self, 13, e), TyDef::Common(e) => n!(self, 14, e), TyDef::Held(e) => n!(self, 15, e),
            TyDef::Resource(name) => { n!(self, 16); self.text(name); }
            TyDef::Region => n!(self, 17), TyDef::Regional(e) => n!(self, 18, e), TyDef::Raw(e) => n!(self, 19, e), TyDef::Shared(e) => n!(self, 20, e),
            TyDef::Handle { name, close } => { n!(self, 21); self.text(name); self.maybe(close.as_deref()); }
        }
    }
    fn func(&mut self, f: &Func) {
        self.text(&f.name);
        n!(self, f.params, f.ret, f.generator.map_or(-1, i64::from), f.task.map_or(-1, |t| i64::from(t.result)), f.task.and_then(|t| t.closer).map_or(-1, i64::from), f.locals.len());
        for l in &f.locals { n!(self, l.ty, u8::from(l.is_ref)); self.maybe(l.name.as_deref()); }
        n!(self, f.code.len());
        for (x, l) in f.code.iter().zip(&f.locs) { n!(self, l.file, l.start, l.end); self.inst(x); }
    }
    fn value(&mut self, c: &Const) {
        match c {
            Const::Unit => n!(self, 0), Const::Bool(b) => n!(self, 1, u8::from(*b)),
            Const::Int(v) => n!(self, 2, u8::from(*v < 0), v.unsigned_abs()),
            Const::Float(v) => n!(self, 3, v.to_bits()),
            Const::Str(s) => { n!(self, 4); self.text(s); }
        }
    }
    fn opnd(&mut self, o: &Opnd) { match o { Opnd::Local(l) => n!(self, 0, l), Opnd::Const(c) => { n!(self, 1); self.value(c); } } }
    fn place(&mut self, p: &Place) {
        n!(self, p.base, p.proj.len());
        for x in &p.proj { match x { Proj::Field(i) => n!(self, 0, i), Proj::Index(o) => { n!(self, 1); self.opnd(o); } Proj::At(o) => { n!(self, 2); self.opnd(o); } Proj::Payload(v, i) => n!(self, 3, v, i) } }
    }
    fn opnds(&mut self, v: &[Opnd]) { n!(self, v.len()); for o in v { self.opnd(o); } }
    fn places(&mut self, v: &[Place]) { n!(self, v.len()); for p in v { self.place(p); } }
    fn args(&mut self, v: &[Arg]) { n!(self, v.len()); for a in v { match a { Arg::Val(o) => { n!(self, 0); self.opnd(o); } Arg::Ref(p) => { n!(self, 1); self.place(p); } } } }
    fn inst(&mut self, x: &Inst) {
        use Inst::*;
        match x {
            Const(l, c) => { n!(self, 0, l); self.value(c); }
            Copy(l, p) => { n!(self, 1, l); self.place(p); }
            Take(l, p) => { n!(self, 2, l); self.place(p); }
            Store(p, o) => { n!(self, 3); self.place(p); self.opnd(o); }
            Ref(l, p) => { n!(self, 4, l); self.place(p); }
            Peek(l, p) => { n!(self, 5, l); self.place(p); }
            Slice(l, p, a, b) => { n!(self, 6, l); self.place(p); self.opnd(a); self.opnd(b); }
            Gather(l, v) => { n!(self, 7, l); self.places(v); }
            Wrap(l, k, p) => { n!(self, 8, l, k); self.place(p); }
            Scatter(v, l) => { n!(self, 9, l); self.places(v); }
            Drop(p) => { n!(self, 10); self.place(p); }
            Bin(l, op, a, b, t) => { n!(self, 11, l, *op as u8, t); self.opnd(a); self.opnd(b); }
            Un(l, op, o, t) => { n!(self, 12, l, u8::from(*op == nexo::ir::Un::Neg), t); self.opnd(o); }
            Cast(l, o, t) => { n!(self, 13, l, t); self.opnd(o); }
            Trunc(l, o, t) => { n!(self, 14, l, t); self.opnd(o); }
            Eq(l, p, q) => { n!(self, 15, l); self.place(p); self.place(q); }
            Cmp(l, p, q) => { n!(self, 16, l); self.place(p); self.place(q); }
            Hash(l, p) => { n!(self, 17, l); self.place(p); }
            Format(l, p) => { n!(self, 18, l); self.place(p); }
            Concat(l, v) => { n!(self, 19, l); self.places(v); }
            MakeStruct(l, v) => { n!(self, 20, l); self.opnds(v); }
            MakeEnum(l, k, v) => { n!(self, 21, l, k); self.opnds(v); }
            MakeList(l, v) => { n!(self, 22, l); self.opnds(v); }
            MakeClosure(l, a) => { n!(self, 23, l); self.args(a); }
            MakeGen(l, a) => { n!(self, 24, l); self.args(a); }
            MakeFuture(l, f, a, k) => { n!(self, 25, l, f, k.map_or(-1, i64::from)); self.args(a); }
            Poll(l, p) => { n!(self, 26, l); self.place(p); }
            Finish(l, p) => { n!(self, 27, l); self.place(p); }
            Keep(a, b) => { n!(self, 28); self.opnd(a); self.opnd(b); }
            Fetch(l, o) => { n!(self, 29, l); self.opnd(o); }
            Runs(..) => n!(self, 30),
            Lock(l, p) => { n!(self, 31, l); self.place(p); }
            Last(l, p) => { n!(self, 32, l); self.place(p); }
            Live(l, p) => { n!(self, 33, l); self.place(p); }
            Tag(l, p) => { n!(self, 34, l); self.place(p); }
            Call(l, f, a) => { n!(self, 35, l, f); self.args(a); }
            Static(l, f) => n!(self, 36, l, f),
            CallExt(l, name, a) => { n!(self, 37, l); self.text(name); self.args(a); }
            CallC(l, i, a) => { n!(self, 38, l, i); self.args(a); }
            Next(l, p) => { n!(self, 39, l); self.place(p); }
            Len(l, p) => { n!(self, 40, l); self.place(p); }
            Push(p, o) => { n!(self, 41); self.place(p); self.opnd(o); }
            Extend(p, q) => { n!(self, 42); self.place(p); self.place(q); }
            OpenRegion(l, o) => { n!(self, 43, l); self.opnd(o); }
            MakeRegional(l, p) => { n!(self, 44, l); self.place(p); }
            Room(l, p, o) => { n!(self, 45, l); self.place(p); self.opnd(o); }
            Raw(l, op, p, v) => { let (k, x) = raw(*op); n!(self, 46, l, k, x); self.places(p.as_slice()); self.opnds(v); }
            Unique(p) => { n!(self, 47); self.place(p); }
            Alone(l, p) => { n!(self, 48, l); self.place(p); }
            Left(l, p) => { n!(self, 49, l); self.place(p); }
            Pop(l, p) => { n!(self, 50, l); self.place(p); }
            Print(p) => { n!(self, 51); self.place(p); }
            Jump(t) => n!(self, 52, t),
            Br(o, a, b) => { n!(self, 53, a, b); self.opnd(o); }
            Ret(o) => { n!(self, 54); self.opnd(o); }
            Yield(o) => { n!(self, 55); self.opnd(o); }
            Fault(o) => { n!(self, 56); self.opnd(o); }
        }
    }
}
/// El número de la operación y su dato, si lo lleva.
fn raw(op: RawOp) -> (u8, u32) {
    use RawOp::*;
    match op {
        Empty => (0, 0), Reserve => (1, 0), Resize => (2, 0), Release => (3, 0), Capacity => (4, 0), IsLive => (5, 0), Filled => (6, 0), Init => (7, 0), Take => (8, 0), Span => (9, 0), Source => (10, 0), Mark => (11, 0),
        Size => (12, 0), Align => (13, 0), Offset(i) => (14, i), Disown => (15, 0), Age => (16, 0), Adopt => (17, 0), Lend(e) => (18, e.into()), Return(e) => (19, e.into()),
        AtomLoad => (20, 0), AtomStore => (21, 0), AtomCas => (22, 0), AtomAdd => (23, 0), AtomSub => (24, 0), TryRoom => (25, 0), Fence => (26, 0),
    }
}
