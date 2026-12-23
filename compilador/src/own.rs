//! Uso después de mover, y efectos prometidos con `with`. Trabajan sobre la IR, aparte
//! de quien la genera.
use crate::ast::{Span, With};
use crate::check::Checker;
use crate::diag::{Diag, R};
use crate::ir::*;
use crate::types::Ty;
use std::collections::HashMap;

/// Un sitio que se puede entregar: una variable o un campo suyo.
type Spot = (L, Vec<u32>);
/// El sitio más concreto que nombra un lugar sin entrar en listas ni variantes.
fn spot(p: &Place) -> Spot { (p.base, p.proj.iter().map_while(|x| if let Proj::Field(i) = x { Some(*i) } else { None }).collect()) }
fn touches(a: &Spot, b: &Spot) -> bool { a.0 == b.0 && a.1.iter().zip(&b.1).all(|(x, y)| x == y) }

/// Rechaza leer una variable que por algún camino ya se entregó con `move`, entera o en parte.
/// `names`: dónde se escribe cada variable.
pub fn check(f: &Func, names: &[(L, Span)]) -> R<()> {
    let mut ids: Vec<Spot> = vec![];
    for i in &f.code {
        if let Inst::Take(_, p) = i && p.proj.iter().all(|x| matches!(x, Proj::Field(_))) && f.locals[p.base as usize].name.is_some() && !f.locals[p.base as usize].is_ref {
            let s = spot(p);
            if !ids.contains(&s) { ids.push(s); }
        }
    }
    if ids.is_empty() { return Ok(()); }
    let mut by_local: HashMap<L, Vec<usize>> = HashMap::new();
    for (k, s) in ids.iter().enumerate() { by_local.entry(s.0).or_default().push(k); }
    let of = |s: &Spot| -> Vec<usize> { by_local.get(&s.0).map_or(vec![], |v| v.iter().copied().filter(|k| touches(&ids[*k], s)).collect()) };
    let words = ids.len().div_ceil(64);
    // Estado a la entrada de cada instrucción a la que se salta.
    let mut at: HashMap<u32, Vec<u64>> = HashMap::from([(0, vec![0; words])]);
    let mut targets = vec![false; f.code.len() + 1];
    targets[0] = true;
    for i in &f.code { match i { Inst::Jump(t) => targets[*t as usize] = true, Inst::Br(_, a, b) => { targets[*a as usize] = true; targets[*b as usize] = true; } _ => {} } }
    let mut work = vec![0u32];
    let mut taken: HashMap<usize, u32> = HashMap::new();
    let mut bad: Option<(u32, usize)> = None;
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
            let set = |s: &[u64], k: usize| s[k / 64] >> (k % 64) & 1 == 1;
            i.places(&mut |p, write| {
                let to = spot(p);
                for k in of(&to) {
                    // Escribir en un campo solo pide que siga estando lo que lo contiene.
                    if set(&s, k) && (!write || ids[k].1.len() < to.1.len() || p.proj.len() > to.1.len()) && bad.is_none_or(|b| pc < b.0) { bad = Some((pc, k)); }
                }
            });
            if let Inst::Take(_, p) = i && let Some(k) = ids.iter().position(|x| *x == spot(p)).filter(|_| p.proj.len() == spot(p).1.len()) { s[k / 64] |= 1 << (k % 64); taken.entry(k).or_insert(pc); }
            let whole = match i { Inst::Store(p, _) if p.proj.len() == spot(p).1.len() => Some(spot(p)), _ => i.dst().map(|l| (l, vec![])) };
            if let Some(w) = whole { for k in of(&w) { if ids[k].1.len() >= w.1.len() { s[k / 64] &= !(1 << (k % 64)); } } }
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
    let Some((pc, k)) = bad else { return Ok(()) };
    let l = ids[k].0;
    let (loc, from) = (f.locs[pc as usize], f.locs[taken[&k] as usize]);
    let name = f.locals[l as usize].name.as_deref().unwrap();
    let name = if ids[k].1.is_empty() { format!("`{name}`") } else { format!("una parte de `{name}`") };
    let msg = if loc == from { format!("{name} se entrega con `move` dentro de un bucle: en la segunda vuelta ya no está") } else { format!("{name} ya se entregó con `move`") };
    // La instrucción abarca toda la llamada: dentro de ella, la variable.
    let at = names.iter().map(|x| (x.0, x.1)).find(|(n, s)| *n == l && loc != from && s.start >= loc.start && s.end <= loc.end).map_or(Span { start: loc.start, end: loc.end }, |x| x.1);
    Err(Diag::new(loc.file, at.start, at.end, "NX-E0202", msg).help("entrega una copia, o úsala antes de moverla"))
}

/// Efectos que un contrato puede excluir.
pub const ALLOC: u8 = 1;
pub const IO: u8 = 2;
pub const BLOCK: u8 = 4;
pub const SUSPEND: u8 = 8;

fn bit(name: &str) -> u8 {
    match name { "no_alloc" | "no_heap_alloc" => ALLOC, "no_io" => IO, "no_block" => BLOCK, "no_suspend" => SUSPEND, _ => 0 }
}
pub fn mask(w: Option<&With>) -> u8 { w.map_or(0, |w| w.items.iter().fold(0, |m, n| m | bit(&n.name))) }
pub fn does(b: u8) -> &'static str {
    match b { b if b & IO != 0 => "hace entrada o salida", ALLOC => "reserva memoria", IO => "hace entrada o salida", BLOCK => "puede bloquearse", _ => "puede suspenderse" }
}

/// De quién se pregunta qué hace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// La definición de una función: genérica, o la única versión que tiene.
    Fn(usize),
    Closure(usize),
    /// Una función ya concreta.
    Made(F),
    Bits(u8),
}
/// Lo que hace un cuerpo genérico, sin saber sus tipos.
#[derive(Default, Clone, Debug)]
pub struct Draft { pub bits: u8, pub calls: Vec<(Node, Span)>, pub why: Vec<(u8, String)> }
impl Draft {
    /// Algo que podría hacer cualquiera de estos efectos.
    pub fn unknown(&mut self, bits: u8, _at: Span, why: String) {
        let bits = bits & (ALLOC | IO | BLOCK | SUSPEND);
        if bits != 0 { self.bits |= bits; self.why.push((bits, why)); }
    }
}
/// Dónde se señala una promesa rota.
#[derive(Clone, Debug)]
pub enum At {
    /// En la restricción escrita.
    With(usize, With),
    Span(u32, Span),
    /// Una constante o un valor por defecto.
    Const(u32, Span),
    Guard(Loc),
}
#[derive(Clone, Debug)]
pub struct Promise { pub who: Node, pub mask: u8, pub at: At }

/// Efectos de una instrucción por sí misma, y a quién llama.
fn effects_of(c: &Checker, locals: &[Local], i: &Inst, to: &mut Vec<F>) -> u8 {
    let ty = |l: &L| locals[*l as usize].ty;
    match i {
        Inst::Concat(..) | Inst::Format(..) | Inst::Push(..) => ALLOC,
        Inst::MakeArray(_, v) if !v.is_empty() => ALLOC,
        Inst::Copy(l, _) if matches!(c.types.get(ty(l)), Ty::Array(_)) || (matches!(c.types.get(ty(l)), Ty::Adt(..)) && deep(c, ty(l))) => ALLOC,
        Inst::MakeGen(l, _) => { if let Ty::Gen(g, _) = c.types.get(ty(l)) { to.push(*g); } ALLOC }
        Inst::Next(..) | Inst::Yield(_) => SUSPEND,
        Inst::Print(_) => IO,
        Inst::Drop(p) if p.proj.is_empty() => resources(c, ty(&p.base)).iter().fold(0, |e, r| e | if *r == "MockBlockingResource" { IO | BLOCK } else { IO }),
        Inst::Call(_, g, _) => { to.push(*g); 0 }
        // De una librería de C no se sabe nada.
        Inst::CallC(..) => ALLOC | IO | BLOCK,
        Inst::CallExt(l, n, _) => {
            let any = |ps: &[&str]| ps.iter().any(|p| n.starts_with(p));
            let mut e = 0;
            if any(&["console_", "fs_", "file_", "cli_", "time_", "mock_", "net_", "process_", "env_", "app_"]) { e |= IO; }
            if any(&["console_read", "fs_", "file_", "net_", "process_", "mock_blocking"]) { e |= BLOCK; }
            if matches!(c.types.get(ty(l)), Ty::String | Ty::Array(_) | Ty::Adt(..) | Ty::Gen(..)) || n == "text_append" || n.contains("read") { e |= ALLOC; }
            e
        }
        _ => 0,
    }
}
/// Instrucciones que solo preparan un fallo: ahí ya no se promete nada.
fn doomed(f: &Func) -> Vec<bool> {
    let mut target = vec![false; f.code.len() + 1];
    for i in &f.code { match i { Inst::Jump(t) => target[*t as usize] = true, Inst::Br(_, a, b) => { target[*a as usize] = true; target[*b as usize] = true; } _ => {} } }
    let mut out = vec![false; f.code.len()];
    for (n, i) in f.code.iter().enumerate() {
        if !matches!(i, Inst::Fault(_)) { continue; }
        let mut k = n;
        loop {
            out[k] = true;
            if k == 0 || target[k] || matches!(f.code[k - 1], Inst::Jump(_) | Inst::Br(..) | Inst::Ret(_) | Inst::Yield(_) | Inst::Call(..) | Inst::CallExt(..) | Inst::CallC(..)) { break; }
            k -= 1;
        }
    }
    out
}
/// Los efectos que el cuerpo tiene por sí mismo, sin contar lo que llama.
pub fn own_effects(c: &Checker, f: &Func) -> u8 {
    let dead = doomed(f);
    f.code.iter().zip(dead).filter(|x| !x.1).fold(0, |e, (i, _)| e | effects_of(c, &f.locals, i, &mut vec![]))
}
/// Lo que hacen las instrucciones desde `from`, dentro de una guarda.
pub fn guard(c: &Checker, locals: &[Local], code: &[Inst], locs: &[Loc], from: usize) -> (Option<(u8, Loc)>, Vec<(F, Loc)>) {
    let (mut own, mut calls) = (None, vec![]);
    for (i, at) in code.iter().zip(locs).skip(from) {
        let mut to = vec![];
        let e = effects_of(c, locals, i, &mut to);
        if e != 0 && own.is_none() { own = Some((e, *at)); }
        calls.extend(to.into_iter().map(|g| (g, *at)));
    }
    (own, calls)
}

struct Effects<'c> { c: &'c Checker, own: Vec<u8>, calls: Vec<Vec<F>>, all: Vec<u8>, drafts: HashMap<Node, u8> }

impl Effects<'_> {
    fn node(&self, n: Node) -> u8 {
        match n {
            Node::Bits(b) => b,
            Node::Made(f) => self.all.get(f as usize).copied().unwrap_or(0),
            Node::Closure(i) if (self.c.closures[i].func as usize) < self.all.len() => self.all[self.c.closures[i].func as usize],
            Node::Fn(f) if !self.drafts.contains_key(&n) => self.c.instances.get(&(f, vec![])).map_or(0, |i| self.all[*i as usize]),
            _ => self.drafts.get(&n).copied().unwrap_or(0),
        }
    }
    fn name(&self, n: Node) -> String {
        let quote = |s: &str| if s.starts_with("closure#") { "una closure".to_owned() } else { format!("`{s}`") };
        match n {
            Node::Made(f) => self.c.funcs[f as usize].as_ref().map_or(String::new(), |f| quote(&f.name)),
            Node::Fn(f) => format!("`{}{}`", self.c.fns[f].prefix, self.c.fns[f].decl.name.name),
            Node::Closure(_) => "una closure".into(),
            Node::Bits(_) => "lo que recibe".into(),
        }
    }
    /// El camino hasta quien tiene el efecto: «llama a `B`, que llama a `C`, que reserva memoria en x.n:3».
    fn why(&self, from: Node, b: u8) -> String {
        let concrete = |n: Node| match n {
            Node::Made(f) => Some(f),
            Node::Closure(i) if (self.c.closures[i].func as usize) < self.all.len() => Some(self.c.closures[i].func),
            Node::Fn(f) if !self.drafts.contains_key(&n) => self.c.instances.get(&(f, vec![])).copied(),
            _ => None,
        };
        let mut queue = std::collections::VecDeque::from([(from, String::new())]);
        let mut seen = std::collections::HashSet::new();
        while let Some((n, path)) = queue.pop_front() {
            if !seen.insert(n) { continue; }
            let link = |x: &str| if path.is_empty() { x.to_owned() } else { format!("{path}, que {x}") };
            if let Some(f) = concrete(n) {
                if self.own[f as usize] & b != 0 {
                    let func = self.c.funcs[f as usize].as_ref().unwrap();
                    let dead = doomed(func);
                    let k = func.code.iter().enumerate().position(|(k, i)| !dead[k] && effects_of(self.c, &func.locals, i, &mut vec![]) & b != 0).unwrap();
                    let at = func.locs[k];
                    let (file, text) = &self.c.files[at.file as usize];
                    let place = if at.end > 0 && !file.starts_with("std/") { format!(" en {file}:{}", crate::diag::position(text, at.start).0) } else { String::new() };
                    return link(&format!("{}{place}", does(b)));
                }
                for g in &self.calls[f as usize] { if self.all[*g as usize] & b != 0 { queue.push_back((Node::Made(*g), link(&format!("llama a {}", self.name(Node::Made(*g)))))); } }
            } else if let Some(d) = self.c.drafts.get(&n) {
                if let Some(w) = d.why.iter().find(|w| w.0 & b != 0) { return link(&w.1); }
                if d.bits & b != 0 { return link(does(b)); }
                for (g, _) in &d.calls { if self.node(*g) & b != 0 { queue.push_back((*g, link(&format!("llama a {}", self.name(*g))))); } }
            }
        }
        does(b).into()
    }
}

pub fn check_effects(c: &Checker) -> Vec<Diag> {
    if c.promises.is_empty() { return vec![]; }
    let (mut own, mut calls) = (vec![], vec![]);
    for f in &c.funcs {
        let (mut e, mut to) = (0, vec![]);
        if let Some(f) = f {
            let dead = doomed(f);
            for (i, _) in f.code.iter().zip(dead).filter(|x| !x.1) { e |= effects_of(c, &f.locals, i, &mut to); }
        }
        own.push(e);
        calls.push(to);
    }
    let mut all = own.clone();
    loop {
        let mut changed = false;
        for i in 0..all.len() {
            let e = calls[i].iter().fold(all[i], |e, g| e | all.get(*g as usize).copied().unwrap_or(0));
            changed |= e != all[i];
            all[i] = e;
        }
        if !changed { break; }
    }
    let mut fx = Effects { c, own, calls, all, drafts: c.drafts.iter().map(|(n, d)| (*n, d.bits)).collect() };
    loop {
        let next: HashMap<Node, u8> = c.drafts.iter().map(|(n, d)| (*n, d.calls.iter().fold(fx.drafts[n], |e, g| e | fx.node(g.0)))).collect();
        if next == fx.drafts { break; }
        fx.drafts = next;
    }
    let mut out: Vec<Diag> = vec![];
    for p in &c.promises {
        let bad = fx.node(p.who) & p.mask;
        if bad == 0 { continue; }
        let first = [IO, BLOCK, SUSPEND, ALLOC].into_iter().find(|b| bad & b != 0).unwrap();
        let code = |b: u8| match b { ALLOC => "NX-E0412", BLOCK => "NX-E0413", SUSPEND => "NX-E0414", _ => "NX-E0415" };
        let word = |b: u8| match b { ALLOC => "no_alloc", BLOCK => "no_block", SUSPEND => "no_suspend", _ => "no_io" };
        match &p.at {
            At::With(m, w) => for n in &w.items {
                let b = bit(&n.name);
                if bad & b == 0 { continue; }
                let code = if n.name == "no_heap_alloc" { "NX-E0416" } else { code(b) };
                out.push(*c.diag(*m, n.span, code, format!("se promete `{}` y {}", n.name, fx.why(p.who, b))).help(format!("quita `{}`, o evita esa parte", n.name)));
            },
            At::Span(file, s) => out.push(*Diag::new(*file, s.start, s.end, code(first), format!("aquí se exige `{}` y {}", word(first), fx.why(p.who, first))).help(format!("evita esa parte, o quita `{}` de donde se exige", word(first)))),
            At::Const(file, s) => out.push(*Diag::new(*file, s.start, s.end, "NX-E1316", format!("esto se calcula al compilar y {}", fx.why(p.who, first))).help("una constante solo puede calcular: ni escribe, ni lee, ni abre nada")),
            At::Guard(at) => out.push(*Diag::new(at.file, at.start, at.end, "NX-E1305", format!("la condición de un caso solo mira, y {}", fx.why(p.who, first))).help("calcula el valor antes del `match`, o hazlo dentro del caso")),
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| seen.insert((d.file, d.start, d.end, d.code)));
    out.sort_by_key(|d| (d.file, d.start));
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
