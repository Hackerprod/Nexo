//! Un cambio en marcha, en texto, para comparar los dos compiladores: el mismo que `nexo/hot/tell.n`. Y cambios pequeños al azar.
use super::ir;
use nexo::cgen::hot::Session;
use nexo::hot::{Entry, Unit, entries, merge, refusals};
use nexo::ir::{Inst, Program};
use nexo::morph::{At, How, Plan, Way};
use std::fmt::Write;
use std::sync::Arc;

fn list<X: std::fmt::Display>(v: impl IntoIterator<Item = X>) -> String { format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")) }
fn told(e: &Entry) -> String {
    let mut pairs: Vec<_> = e.pairs.iter().map(|(o, n)| format!("{o}>{n}")).collect();
    pairs.sort();
    format!("{} {} {}", e.to, list(pairs), list(e.must.iter().map(|m| format!("{} {}", m.0, m.1))))
}

/// Lo que pasa al cambiar en marcha un programa por el siguiente, uno detrás de otro.
/// `past`: guardando a ratos el código de antes, como `nexo run`. Si no, con el C de cada cambio, como un ejecutable: `code` le quita lo que va siempre.
pub fn chain(mut all: impl Iterator<Item = Program>, past: bool, code: &dyn Fn(String) -> String) -> String {
    let mut unit = Unit::new(Arc::new(all.next().unwrap()));
    let mut session = (!past).then(|| Session::new(&unit.program));
    let mut files = unit.program.files.clone();
    let mut out = String::new();
    for (i, p) in all.enumerate() {
        let bad = refusals(&files, &p.files);
        for r in &bad { let _ = writeln!(out, "no {} {} {}: {}", r.cause, r.field, r.name, r.text); }
        if !bad.is_empty() { continue; }
        files.clone_from(&p.files);
        let next = merge(&unit, p, past && i % 2 == 0);
        let p = &next.unit.program;
        let _ = writeln!(out, "nombres {} {}\n{}", list(&next.names), next.changed, ir::program(p));
        for (f, to) in &next.unit.past {
            let _ = writeln!(out, "antes {f} {to}");
            let mut all: Vec<_> = entries(&p.funcs[*f as usize], &p.funcs[*to as usize]).into_iter().collect();
            all.sort_by_key(|x| x.0);
            for (h, x) in all { let _ = match x { Ok(e) => writeln!(out, "  {h}: {}", told(&e)), Err(e) => writeln!(out, "  {h}: {e}") }; }
        }
        if let Some(plan) = &next.plan { planned(plan, &mut out); }
        if let Some(s) = &mut session {
            match s.change(&next.unit.program, &next.unit.past, next.plan.as_ref(), &|n, w| nexo::hot::kept(i % 2 == 0, n, w)) {
                Ok(Some((text, part))) => { let _ = write!(out, "C:\n{}", code(text)); s.loaded(part); }
                Ok(None) => out += "C: nada\n",
                Err(e) => { let _ = writeln!(out, "C: {e}"); continue; }
            }
        }
        unit = next.unit;
    }
    out
}
fn planned(plan: &Plan, out: &mut String) {
    let _ = writeln!(out, "tipos {} {} {}", list(&plan.now), list(&plan.touched), list(&plan.names));
    let mut all: Vec<_> = plan.how.iter().collect();
    all.sort_by_key(|x| x.0);
    for (t, h) in all {
        let _ = match h {
            How::Same => writeln!(out, "  {t} igual"),
            How::Fields(a, b) => writeln!(out, "  {t} campos {} {}", list(a), list(b)),
            How::Tags(v) => writeln!(out, "  {t} variantes {}", list(v.iter().map(|x| match x { Ok(k) => k.to_string(), Err(e) => e.clone() }))),
            How::Upgrade(f) => writeln!(out, "  {t} con {f}"),
            How::No(e) => writeln!(out, "  {t} no: {e}"),
        };
    }
    let ways = |f, pc, at| match &*plan.way(f, pc, at) { Ok(Way::Same) => " igual".to_owned(), Ok(Way::To(e)) => format!(" {}", told(e)), Err(e) => format!(" no: {e}") };
    for f in plan.past.keys() {
        let _ = writeln!(out, "sigue {f}{}", ways(*f, 0, At::Start));
        for (pc, x) in plan.new.funcs[*f as usize].code.iter().enumerate() {
            let _ = match x {
                Inst::Jump(_) => writeln!(out, "  {pc}{}", ways(*f, pc, At::Here)),
                Inst::Call(..) | Inst::CallExt(..) | Inst::CallC(..) | Inst::Yield(_) | Inst::Next(..) | Inst::Poll(..) => writeln!(out, "  {pc}{}{}", ways(*f, pc, At::Here), ways(*f, pc + 1, At::After)),
                _ => Ok(()),
            };
        }
    }
}

/// Un cambio como los que se hacen al programar: un número, una línea de más o de menos o en otro sitio, un campo o una variante. Puede que no compile.
pub fn edit(r: &mut super::tipos::Rng, text: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.is_empty() { return text.into(); }
    let at = r.below(lines.len());
    match r.below(8) {
        // Un número por otro.
        0 | 1 => {
            let spots: Vec<(usize, usize)> = lines.iter().enumerate().flat_map(|(i, l)| l.char_indices().filter(|(k, c)| c.is_ascii_digit() && !l[..*k].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')).map(move |(k, _)| (i, k)).collect::<Vec<_>>()).collect();
            if !spots.is_empty() { let (i, k) = spots[r.below(spots.len())]; let new = (r.below(9) + 1).to_string(); lines[i].replace_range(k..=k, &new); }
        }
        // Una línea con sentencia, dos veces.
        2 => { let l = lines[at].clone(); if l.trim_end().ends_with(';') { lines.insert(at, l); } }
        3 => { if lines[at].trim_end().ends_with([';', '}']) { lines.remove(at); } }
        4 => { let to = (at + 1).min(lines.len() - 1); lines.swap(at, to); }
        5 => { let l = lines[at].clone(); let pad: String = l.chars().take_while(|c| *c == ' ').collect(); if pad.len() >= 4 { lines.insert(at, format!("{pad}var nueva{} = {};", r.below(100), r.below(100))); } }
        // Un campo o una variante más, menos o en otro orden.
        k => {
            let heads: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| (l.contains("struct ") || l.contains("enum ")) && l.contains('{')).map(|x| x.0).collect();
            if !heads.is_empty() {
                let i = heads[r.below(heads.len())];
                let l = lines[i].clone();
                let open = l.find('{').unwrap();
                let one = l.rfind('}').filter(|c| *c > open);
                let is_enum = l[..open].contains("enum ");
                if k == 6 {
                    let new = if is_enum { format!(" Otra{},", r.below(9)) } else { format!(" otro{}: I64;", r.below(9)) };
                    lines[i].insert_str(open + 1, &new);
                } else if let Some(close) = one {
                    let sep = if is_enum { ',' } else { ';' };
                    let mut parts: Vec<String> = l[open + 1..close].split(sep).map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect();
                    if parts.len() > 1 { let a = r.below(parts.len()); if r.chance(50) { parts.remove(a); } else { let b = r.below(parts.len()); parts.swap(a, b); } }
                    let body = if is_enum { parts.join(", ") } else { parts.iter().map(|x| format!("{x};")).collect::<Vec<_>>().join(" ") };
                    lines[i].replace_range(open + 1..close, &format!(" {body} "));
                }
            }
        }
    }
    lines.join("\n") + "\n"
}
