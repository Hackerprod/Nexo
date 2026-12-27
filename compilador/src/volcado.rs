//! Lo que da el comprobador antes de rematar las funciones, en texto: para compararlo con el que está escrito en Nexo (`nexo/`).
use crate::check::{Checker, Want};
use crate::ir::*;
use std::fmt::Write;

fn value(v: &Const) -> String {
    match v { Const::Unit => "()".into(), Const::Bool(b) => b.to_string(), Const::Int(n) => n.to_string(), Const::Float(x) => format!("f{}", x.to_bits()), Const::Str(s) => format!("\"{}\"", s.replace('\n', "\\n")) }
}
fn opnd(o: &Opnd) -> String { match o { Opnd::Local(l) => format!("%{l}"), Opnd::Const(c) => value(c) } }
fn place(p: &Place) -> String {
    let mut s = format!("%{}", p.base);
    for x in &p.proj { match x { Proj::Field(i) => { let _ = write!(s, ".{i}"); } Proj::Index(o) => { let _ = write!(s, "[{}]", opnd(o)); } Proj::At(o) => { let _ = write!(s, "[!{}]", opnd(o)); } Proj::Payload(v, i) => { let _ = write!(s, "#{v}.{i}"); } } }
    s
}
fn list<T>(v: &[T], f: impl Fn(&T) -> String) -> String { v.iter().map(f).collect::<Vec<_>>().join(", ") }
fn args(v: &[Arg]) -> String { list(v, |a| match a { Arg::Val(o) => opnd(o), Arg::Ref(p) => format!("&{}", place(p)) }) }

impl Checker {
    fn file_of(&self, f: u32) -> &str { &self.files[f as usize].0 }
    fn key_of(&self, f: usize) -> String {
        let Some(Some(x)) = self.funcs.get(f) else { return "?".into() };
        let at = x.locs.first().map_or(String::new(), |l| format!("{}:{}", self.file_of(l.file), l.start));
        if x.name.starts_with("closure#") { format!("closure @{at}") } else { format!("{} @{at}", x.name) }
    }
    fn inst(&self, i: &Inst) -> String {
        use Inst::*;
        let ty = |t: &u32| self.tname(*t);
        let call = |f: &u32| self.key_of(*f as usize);
        match i {
            Const(l, v) => format!("Const %{l} {}", value(v)), Copy(l, p) => format!("Copy %{l} {}", place(p)), Take(l, p) => format!("Take %{l} {}", place(p)), Store(p, o) => format!("Store {} {}", place(p), opnd(o)),
            Ref(l, p) => format!("Ref %{l} {}", place(p)), Peek(l, p) => format!("Peek %{l} {}", place(p)), Slice(l, p, a, b) => format!("Slice %{l} {} {} {}", place(p), opnd(a), opnd(b)), Drop(p) => format!("Drop {}", place(p)),
            Bin(l, op, a, b, t) => format!("Bin %{l} {op:?} {} {} {}", opnd(a), opnd(b), ty(t)), Un(l, op, o, t) => format!("Un %{l} {op:?} {} {}", opnd(o), ty(t)), Cast(l, o, t) => format!("Cast %{l} {} {}", opnd(o), ty(t)), Trunc(l, o, t) => format!("Trunc %{l} {} {}", opnd(o), ty(t)),
            Eq(l, p, q) => format!("Eq %{l} {} {}", place(p), place(q)), Cmp(l, p, q) => format!("Cmp %{l} {} {}", place(p), place(q)), Hash(l, p) => format!("Hash %{l} {}", place(p)), Format(l, p) => format!("Format %{l} {}", place(p)), Concat(l, v) => format!("Concat %{l} {}", list(v, place)),
            MakeStruct(l, v) => format!("MakeStruct %{l} {}", list(v, opnd)), MakeEnum(l, k, v) => format!("MakeEnum %{l} {k} {}", list(v, opnd)), MakeList(l, v) => format!("MakeList %{l} {}", list(v, opnd)), MakeClosure(l, a) => format!("MakeClosure %{l} {}", args(a)), MakeGen(l, a) => format!("MakeGen %{l} {}", args(a)),
            Tag(l, p) => format!("Tag %{l} {}", place(p)), Call(l, f, a) => format!("Call %{l} {} ({})", call(f), args(a)), Static(l, f) => format!("Static %{l} {}", call(f)), CallExt(l, n, a) => format!("CallExt %{l} {n} ({})", args(a)),
            Next(l, p) => format!("Next %{l} {}", place(p)), Len(l, p) => format!("Len %{l} {}", place(p)), Push(p, o) => format!("Push {} {}", place(p), opnd(o)), Extend(p, q) => format!("Extend {} {}", place(p), place(q)), Room(l, p, o) => format!("Room %{l} {} {}", place(p), opnd(o)),
            Alone(l, p) => format!("Alone %{l} {}", place(p)), Unique(p) => format!("Unique {}", place(p)), Pop(l, p) => format!("Pop %{l} {}", place(p)), Print(p) => format!("Print {}", place(p)),
            Jump(t) => format!("Jump {t}"), Br(o, a, b) => format!("Br {} {a} {b}", opnd(o)), Ret(o) => format!("Ret {}", opnd(o)), Yield(o) => format!("Yield {}", opnd(o)), Fault(o) => format!("Fault {}", opnd(o)),
            other => format!("FUERA {other:?}"),
        }
    }
    pub fn dump(&self) -> String {
        let mut out = String::new();
        for (i, f) in self.funcs.iter().enumerate() {
            let Some(f) = f else { continue };
            let _ = writeln!(out, "fn {} params={} ret={} item={}", self.key_of(i), f.params, self.tname(f.ret), if f.task.is_some() { "FUERA".into() } else { f.generator.map_or("-".into(), |t| self.tname(t)) });
            for (k, l) in f.locals.iter().enumerate() { let _ = writeln!(out, " %{k} {}{} {}", if l.is_ref { "&" } else { "" }, self.tname(l.ty), l.name.as_deref().unwrap_or("-")); }
            for (k, x) in f.code.iter().enumerate() { let l = f.locs[k]; let _ = writeln!(out, " {k} {}:{}-{} {}", self.file_of(l.file), l.start, l.end, self.inst(x)); }
        }
        out
    }
}
/// `nexo volcar programa.n`: las funciones y los errores. Con `quiet`, solo lo hace.
pub fn main(path: &str, src: &str, quiet: bool) {
    let mut c = Checker::new();
    c.stop = true;
    if let Err(e) = c.run(path, src, Want::Main) { c.errors.push(*e); }
    if quiet { return; }
    print!("{}", c.dump());
    for e in &c.errors { println!("error {}:{}-{} {} {} | {}", c.files[e.file as usize].0, e.start, e.end, e.code, e.msg, e.help.as_deref().unwrap_or("")); }
}
/// `nexo formato archivo.n`: lo que da el formateador, o el error.
pub fn format(src: &str, quiet: bool) {
    match crate::fmt::format(0, src.strip_prefix('\u{feff}').unwrap_or(src)) {
        Ok(f) => if !quiet { print!("{}", f.text); if f.text.is_empty() { println!(); } },
        Err(crate::fmt::Fail::Syntax(e)) => println!("error {}-{} {} {} | {}", e.start, e.end, e.code, e.msg, e.help.as_deref().unwrap_or("")),
        Err(crate::fmt::Fail::Changed) => println!("cambia"),
    }
}
/// `nexo contratos archivo.n`: los que faltan, y el texto con ellos.
pub fn contracts(src: &str) {
    match crate::contracts::add(0, src.strip_prefix('\u{feff}').unwrap_or(src)) {
        Ok(a) => { for (s, m) in &a.gaps { println!("{}-{} {m}", s.start, s.end); } println!("{}", a.text); }
        Err(e) => println!("error {}-{} {} {} | {}", e.start, e.end, e.code, e.msg, e.help.as_deref().unwrap_or("")),
    }
}
/// `nexo nombres archivo.n`: los que no siguen la convención.
pub fn names(src: &str) {
    match crate::lex::lex(0, src.strip_prefix('\u{feff}').unwrap_or(src)) {
        Ok(t) => for o in crate::naming::check(&crate::parse::parse_all(0, t).0) { println!("{}-{} {} {}", o.span.start, o.span.end, o.name, o.want); },
        Err(_) => println!("error"),
    }
}
