//! Atajos del intérprete: para una función de quien sea que solo da siempre el mismo número o el mismo `Bool`, que se contesta sin entrar en
//! ella, y para las de texto más usadas de `std/prelude.n`. Lo que hacen lo dice su código en Nexo, que es
//! el que lleva un ejecutable: interpretarlo letra a letra cuesta cien veces más que hacerlo aquí. Un atajo que no sabe contestar
//! da `None` y se interpreta la función. `tests/biblioteca.rs` y `tests/comparar.rs` comprueban que los dos motores dicen lo mismo.
use super::V;
use crate::ir::{Const, Func, Inst, Opnd, Program, TyDef};
use crate::share::Rc;

#[derive(Clone, Copy)]
pub enum Quick { /** Da siempre esto. */ Same(i64), ScalarLen, IsAt, Find, FindLast, StartsWith, EndsWith, Replace, Upper, Lower, Trim, TrimStart, TrimEnd, Words, Split, Lines, ReadI64 }

/// Lo que da siempre, si no hace nada más. Sus argumentos son números o lugares prestados: lo que se le entrega hay que soltarlo.
fn same(p: &Program, f: &Func) -> Option<i64> {
    let [Inst::Ret(Opnd::Const(k)), ..] = f.code.as_slice() else { return None };
    let whole = f.generator.is_none() && f.task.is_none() && f.params <= 3;
    if !whole || !f.locals[..f.params as usize].iter().all(|l| l.is_ref || matches!(p.types[l.ty as usize], TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64)) { return None; }
    match k { Const::Int(x) if matches!(p.types[f.ret as usize], TyDef::Int(_)) => Some(*x as i64), Const::Bool(x) => Some(i64::from(*x)), _ => None }
}
/// Qué funciones de este programa lo tienen.
pub fn find(p: &Program) -> Vec<Option<Quick>> {
    use Quick::*;
    let library: Vec<bool> = p.files.iter().map(|(name, src)| name == "std/prelude.n" && crate::stdlib::MODULES.iter().any(|m| m.0 == "prelude" && src == m.1)).collect();
    p.funcs.iter().map(|f| {
        if let Some(x) = same(p, f) { return Some(Same(x)); }
        if !f.locs.first().is_some_and(|l| library.get(l.file as usize) == Some(&true)) { return None; }
        Some(match f.name.as_str() {
            "String.ScalarLen" => ScalarLen, "String.IsAt" => IsAt, "String.Find" => Find, "String.FindLast" => FindLast,
            "String.StartsWith" => StartsWith, "String.EndsWith" => EndsWith, "String.Replace" => Replace,
            "String.ToUpper" => Upper, "String.ToLower" => Lower,
            "String.Trim" => Trim, "String.TrimStart" => TrimStart, "String.TrimEnd" => TrimEnd,
            "String.Words" => Words, "String.Split" => Split, "String.Lines" => Lines, "ReadI64" => ReadI64,
            _ => return None,
        })
    }).collect()
}

fn text(v: Option<&V>) -> Option<&Rc<String>> { match v? { V::S(s) => Some(s), V::P(p) => text(unsafe { p.as_ref() }), _ => None } }
fn int(v: Option<&V>) -> Option<i64> { match v? { V::I(x) => Some(*x), V::P(p) => int(unsafe { p.as_ref() }), _ => None } }
fn new(s: &str) -> V { V::S(Rc::new(s.to_owned())) }
/// El mismo texto si no cambia nada: copiarlo no reserva.
fn part(whole: &Rc<String>, s: &str) -> V { if s.len() == whole.len() { V::S(whole.clone()) } else { new(s) } }
fn all<'a>(parts: impl Iterator<Item = &'a str>) -> V { V::A(Box::new(parts.map(new).collect())) }
fn place(at: Option<usize>) -> V { V::I(at.map_or(-1, |x| x as i64)) }

/// ASCII y Latin-1. Lo demás lo sabe `UpperOf`.
fn cased(s: &Rc<String>, upper: bool) -> Option<V> {
    if s.is_ascii() {
        let same = if upper { !s.bytes().any(|b| b.is_ascii_lowercase()) } else { !s.bytes().any(|b| b.is_ascii_uppercase()) };
        return Some(if same { V::S(s.clone()) } else { V::S(Rc::new(if upper { s.to_ascii_uppercase() } else { s.to_ascii_lowercase() })) });
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push(match (c, upper) {
            ('\0'..='\x7f', true) => c.to_ascii_uppercase(),
            ('\0'..='\x7f', false) => c.to_ascii_lowercase(),
            ('à'..='þ', true) if c != '÷' => char::from(c as u8 - 32),
            ('À'..='Þ', false) if c != '×' => char::from(c as u8 + 32),
            ('\u{80}'..='\u{fe}', _) => c,
            _ => return None,
        });
    }
    Some(V::S(Rc::new(out)))
}

/// `parse.I64`: la sintaxis se decide antes que el rango.
fn read(s: &str) -> V {
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (tag, v) = if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) { (1, -9101) } else { s.parse::<i64>().map_or((1, -9102), |v| (0, v)) };
    V::E(tag, Box::new([V::I(v)]))
}

pub fn call(q: Quick, a: Option<&V>, b: Option<&V>, c: Option<&V>) -> Option<V> {
    if let Quick::Same(x) = q { return Some(V::I(x)); }
    let s = text(a)?;
    let truth = |x: bool| V::I(i64::from(x));
    Some(match q {
        Quick::Same(_) => return None,
        Quick::ScalarLen => V::I(s.bytes().filter(|b| b & 0xC0 != 0x80).count() as i64),
        // Quien llama sabe que cabe.
        Quick::IsAt => truth(s.as_bytes().get(usize::try_from(int(c)?).ok()?..)?.starts_with(text(b)?.as_bytes())),
        Quick::Find => { let from = int(c)?; place(usize::try_from(from).ok().and_then(|f| s.get(f..)?.find(text(b)?.as_str()).map(|x| x + f))) }
        Quick::FindLast => place(s.rfind(text(b)?.as_str())),
        Quick::StartsWith => truth(s.starts_with(text(b)?.as_str())),
        Quick::EndsWith => truth(s.ends_with(text(b)?.as_str())),
        Quick::Replace => { let from = text(b)?; if from.is_empty() || !s.contains(from.as_str()) { V::S(s.clone()) } else { V::S(Rc::new(s.replace(from.as_str(), text(c)?))) } }
        Quick::Upper => cased(s, true)?,
        Quick::Lower => cased(s, false)?,
        Quick::Trim => part(s, s.trim()),
        Quick::TrimStart => part(s, s.trim_start()),
        Quick::TrimEnd => part(s, s.trim_end()),
        Quick::Words => all(s.split_whitespace()),
        Quick::Split => { let by = text(b)?; if by.is_empty() { all(std::iter::once(s.as_str())) } else { all(s.split(by.as_str())) } }
        Quick::Lines => all(s.split_inclusive('\n').map(|l| l.strip_suffix('\n').map_or(l, |l| l.strip_suffix('\r').unwrap_or(l)))),
        Quick::ReadI64 => read(s),
    })
}
