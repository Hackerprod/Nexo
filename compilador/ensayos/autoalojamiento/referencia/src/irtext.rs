//! La IR en palabras separadas por espacios, para que la lea `ir.n`.
use nexo::ir::*;
use std::fmt::Write;
pub fn num(o: &mut String, n: i64) { let _ = write!(o, " {n}"); }
pub fn text(o: &mut String, s: &str) {
    o.push(' ');
    if s.is_empty() { o.push('%'); return; }
    for c in s.chars() { match c { ' ' => o.push_str("%20"), '%' => o.push_str("%25"), '\n' => o.push_str("%0a"), '\r' => o.push_str("%0d"), '\t' => o.push_str("%09"), c => o.push(c) } }
}
pub fn konst(o: &mut String, c: &Const) {
    match c {
        Const::Unit => o.push_str(" u"),
        Const::Bool(b) => { let _ = write!(o, " b {}", *b as u8); }
        Const::Int(n) => { let _ = write!(o, " i {n}"); }
        Const::Float(x) => { let _ = write!(o, " f {x}"); }
        Const::Str(s) => { o.push_str(" s"); text(o, s); }
    }
}
pub fn opnd(o: &mut String, x: &Opnd) { match x { Opnd::Local(l) => { let _ = write!(o, " L {l}"); } Opnd::Const(c) => { o.push_str(" C"); konst(o, c); } } }
pub fn place(o: &mut String, p: &Place) {
    let _ = write!(o, " {} {}", p.base, p.proj.len());
    for x in &p.proj { match x { Proj::Field(i) => { let _ = write!(o, " F {i}"); } Proj::Index(x) => { o.push_str(" I"); opnd(o, x); } Proj::At(x) => { o.push_str(" A"); opnd(o, x); } Proj::Payload(a, b) => { let _ = write!(o, " P {a} {b}"); } } }
}
pub fn many<X>(o: &mut String, v: &[X], f: fn(&mut String, &X)) { num(o, v.len() as i64); for x in v { f(o, x); } }
pub fn arg(o: &mut String, a: &Arg) { match a { Arg::Val(x) => { o.push_str(" v"); opnd(o, x); } Arg::Ref(p) => { o.push_str(" r"); place(o, p); } } }

fn tydef(o: &mut String, t: &TyDef) {
    let (mut close, mut parts): (bool, Vec<Vec<i64>>) = (false, vec![]);
    let kind = match t {
        TyDef::Unit => "Unit".into(), TyDef::Bool => "Bool".into(), TyDef::Int(k) => k.name().to_owned(), TyDef::F32 => "F32".into(), TyDef::F64 => "F64".into(), TyDef::String => "String".into(),
        TyDef::List(t) => { parts.push(vec![*t as i64]); "List".into() }
        TyDef::Array(t, n) => { parts.push(vec![*t as i64, *n as i64]); "Array".into() }
        TyDef::Slice(t) => { parts.push(vec![*t as i64]); "Slice".into() }
        TyDef::Struct { fields, close: c, .. } => { close = *c; parts.push(fields.iter().map(|f| f.1 as i64).collect()); "Struct".into() }
        TyDef::Enum { variants, close: c, .. } => { close = *c; parts = variants.iter().map(|v| v.1.iter().map(|t| *t as i64).collect()).collect(); "Enum".into() }
        _ => "Other".to_owned(),
    };
    let _ = write!(o, "{kind} {} {}", close as u8, parts.len());
    for p in parts { num(o, p.len() as i64); for x in p { num(o, x); } }
    o.push('\n');
}
pub fn program(p: &Program) -> String {
    let mut o = format!("{} {} {}\n", p.types.len(), p.funcs.len(), p.main);
    for t in &p.types { tydef(&mut o, t); }
    for f in &p.funcs { func(&mut o, f); }
    o
}
pub fn func(o: &mut String, f: &Func) {
    text(o, &f.name);
    o.remove(o.len() - o.lines().last().unwrap().len());
    let _ = writeln!(o, " {} {} {} {} {}", f.params, f.ret, f.generator.is_some() as u8, f.locals.len(), f.code.len());
    for l in &f.locals { let _ = write!(o, "{} {}", l.ty, l.is_ref as u8); text(o, l.name.as_deref().unwrap_or("")); o.push('\n'); }
    for (i, at) in f.code.iter().zip(&f.locs) { let _ = write!(o, "{} ", pack(at.file, at.start, at.end)); crate::inst::inst(o, i); o.push('\n'); }
}
/// Un sitio del texto en un número.
pub fn pack(file: u32, start: u32, end: u32) -> i64 { ((file as i64) << 48) | ((end as i64) << 24) | start as i64 }
