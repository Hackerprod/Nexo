//! Uso después de mover, y efectos prometidos con `with`. Trabajan sobre la IR, aparte
//! de quien la genera.
use crate::check::Checker;
use crate::diag::{Diag, R};
use crate::ir::*;
use crate::types::Ty;
use std::collections::HashMap;

/// Rechaza leer una variable que por algún camino ya se entregó con `move`.
pub fn check(f: &Func) -> R<()> {
    let mut ids: HashMap<L, usize> = HashMap::new();
    for i in &f.code {
        if let Inst::Take(_, p) = i && p.proj.is_empty() && f.locals[p.base as usize].name.is_some() { let n = ids.len(); ids.entry(p.base).or_insert(n); }
    }
    if ids.is_empty() { return Ok(()); }
    let words = ids.len().div_ceil(64);
    // Estado a la entrada de cada instrucción a la que se salta.
    let mut at: HashMap<u32, Vec<u64>> = HashMap::from([(0, vec![0; words])]);
    let mut targets = vec![false; f.code.len() + 1];
    targets[0] = true;
    for i in &f.code { match i { Inst::Jump(t) => targets[*t as usize] = true, Inst::Br(_, a, b) => { targets[*a as usize] = true; targets[*b as usize] = true; } _ => {} } }
    let mut work = vec![0u32];
    let mut taken: HashMap<usize, u32> = HashMap::new();
    let mut bad: Option<(u32, L)> = None;
    while let Some(start) = work.pop() {
        let mut s = at[&start].clone();
        let mut pc = start;
        let mut flow = |to: u32, s: &[u64], work: &mut Vec<u32>| {
            let e = at.entry(to).or_insert_with(|| { work.push(to); s.to_vec() });
            let mut changed = false;
            for (a, b) in e.iter_mut().zip(s) { changed |= *b & !*a != 0; *a |= b; }
            if changed && !work.contains(&to) { work.push(to); }
        };
        loop {
            let Some(i) = f.code.get(pc as usize) else { break };
            i.reads(&mut |l| if let Some(k) = ids.get(&l) && s[k / 64] >> (k % 64) & 1 == 1 && bad.is_none_or(|b| pc < b.0) { bad = Some((pc, l)); });
            if let Inst::Take(_, p) = i && p.proj.is_empty() && let Some(k) = ids.get(&p.base) { s[k / 64] |= 1 << (k % 64); taken.entry(*k).or_insert(pc); }
            if let Some(k) = i.dst().and_then(|l| ids.get(&l)) { s[k / 64] &= !(1 << (k % 64)); }
            match i {
                Inst::Jump(t) => { flow(*t, &s, &mut work); break; }
                Inst::Br(_, a, b) => { flow(*a, &s, &mut work); flow(*b, &s, &mut work); break; }
                Inst::Ret(_) | Inst::Fault(_) => break,
                _ => {}
            }
            pc += 1;
            if targets[pc as usize] { flow(pc, &s, &mut work); break; }
        }
    }
    let Some((pc, l)) = bad else { return Ok(()) };
    let (loc, from) = (f.locs[pc as usize], f.locs[taken[&ids[&l]] as usize]);
    let name = f.locals[l as usize].name.as_deref().unwrap();
    let msg = if loc == from { format!("`{name}` se entrega con `move` dentro de un bucle: en la segunda vuelta ya no está") } else { format!("`{name}` ya se entregó con `move`") };
    Err(Diag::new(loc.file, loc.start, loc.end, "NX-E0202", msg))
}

const ALLOC: u8 = 1;
const IO: u8 = 2;
const BLOCK: u8 = 4;

pub fn check_effects(c: &Checker) -> Vec<Diag> {
    if c.with_checks.is_empty() { return vec![]; }
    let heap = |t: T| matches!(c.types.get(t), Ty::String | Ty::Array(_) | Ty::Adt(..) | Ty::Gen(..));
    let mut effects: Vec<u8> = vec![];
    let mut calls: Vec<Vec<F>> = vec![];
    for f in &c.funcs {
        let (mut e, mut to) = (0, vec![]);
        for i in f.iter().flat_map(|f| &f.code) {
            let ty = |l: &L| f.as_ref().unwrap().locals[*l as usize].ty;
            match i {
                Inst::Concat(..) | Inst::Format(..) | Inst::Push(..) => e |= ALLOC,
                Inst::MakeArray(_, v) if !v.is_empty() => e |= ALLOC,
                Inst::Copy(l, _) if matches!(c.types.get(ty(l)), Ty::Array(_)) || (matches!(c.types.get(ty(l)), Ty::Adt(..)) && deep(c, ty(l))) => e |= ALLOC,
                Inst::MakeGen(l, _) => { e |= ALLOC; if let Ty::Gen(g, _) = c.types.get(ty(l)) { to.push(*g); } }
                Inst::Print(_) => e |= IO,
                Inst::Drop(p) if p.proj.is_empty() => for r in resources(c, ty(&p.base)) { e |= if r == "MockBlockingResource" { IO | BLOCK } else { IO }; },
                Inst::Call(_, g, _) => to.push(*g),
                // De una librería de C no se sabe nada.
                Inst::CallC(..) => e |= ALLOC | IO | BLOCK,
                Inst::CallExt(l, n, _) => {
                    let host = ["console_", "fs_", "file_", "cli_", "time_", "mock_", "net_", "process_", "env_"].iter().any(|p| n.starts_with(p));
                    if host { e |= IO; }
                    if ["console_read", "fs_", "file_", "net_", "process_", "mock_blocking"].iter().any(|p| n.starts_with(p)) { e |= BLOCK; }
                    if heap(ty(l)) || n == "text_append" || n.contains("read") { e |= ALLOC; }
                }
                _ => {}
            }
        }
        effects.push(e);
        calls.push(to);
    }
    loop {
        let mut changed = false;
        for i in 0..effects.len() {
            let e = calls[i].iter().fold(effects[i], |e, g| e | effects.get(*g as usize).copied().unwrap_or(0));
            changed |= e != effects[i];
            effects[i] = e;
        }
        if !changed { break; }
    }
    let mut out = vec![];
    for (f, w, m) in &c.with_checks {
        for n in &w.items {
            let (bit, what) = match n.name.as_str() { "no_alloc" | "no_heap_alloc" => (ALLOC, "reserva memoria"), "no_io" => (IO, "hace entrada o salida"), "no_block" => (BLOCK, "puede bloquearse"), _ => continue };
            if effects[*f as usize] & bit != 0 { out.push(*c.diag(*m, n.span, "NX-E0301", format!("la función promete `{}` y {what}", n.name))); }
        }
    }
    out
}
/// Recursos que se cierran al soltarlo.
fn resources(c: &Checker, t: T) -> Vec<&'static str> {
    fn go(c: &Checker, t: T, seen: &mut Vec<T>, out: &mut Vec<&'static str>) {
        if seen.contains(&t) { return; }
        seen.push(t);
        match c.types.get(t) {
            Ty::Resource(n) => out.push(n),
            Ty::Array(e) => go(c, *e, seen, out),
            Ty::Closure(i) => for (_, _, t) in &c.closures[*i].caps { go(c, *t, seen, out); },
            Ty::Adt(a, args) => for t in args.iter().chain(c.adts[*a].parts.iter().flatten()) { go(c, *t, seen, out); },
            _ => {}
        }
    }
    let mut out = vec![];
    go(c, t, &mut vec![], &mut out);
    out
}
/// ¿Copiarlo reserva memoria? Un String comparte la suya.
fn deep(c: &Checker, t: T) -> bool {
    match c.types.get(t) {
        Ty::Array(_) => true,
        Ty::Adt(a, args) => args.iter().any(|x| deep(c, *x)) || c.adts[*a].parts.concat().iter().any(|p| deep(c, *p)),
        _ => false,
    }
}
