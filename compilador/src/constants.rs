//! Constantes y valores por defecto: se calculan una vez, al compilar, con el intérprete.
//! Cada uno es una función sin parámetros; al terminar, su cuerpo pasa a ser el resultado.
use crate::ast::Span;
use crate::diag::Diag;
use crate::interp::{self, Lit};
use crate::ir::*;
use std::collections::HashSet;

/// Una constante ya bajada a IR.
pub struct Pending { pub func: F, pub name: String, pub file: u32, pub at: Span, pub value: Span }

pub fn evaluate(p: &mut Program, list: &[Pending]) -> Vec<Diag> {
    let mut errors = vec![];
    let mut state = vec![0u8; list.len()];
    for i in 0..list.len() { visit(p, list, i, &mut state, &mut errors); }
    if !errors.is_empty() { return errors; }
    // Un número o un texto va directo donde se usa.
    let small: Vec<(F, Const)> = list.iter().filter_map(|c| match p.funcs[c.func as usize].code.as_slice() { [Inst::Ret(Opnd::Const(k))] => Some((c.func, k.clone())), _ => None }).collect();
    if small.is_empty() { return errors; }
    for f in &mut p.funcs {
        for i in &mut f.code {
            if let Inst::Call(l, g, a) = i && a.is_empty() && let Some((_, k)) = small.iter().find(|x| x.0 == *g) { *i = Inst::Const(*l, k.clone()); }
        }
    }
    errors
}

fn visit(p: &mut Program, list: &[Pending], i: usize, state: &mut [u8], errors: &mut Vec<Diag>) {
    if state[i] != 0 { return; }
    state[i] = 1;
    // Otras constantes que hacen falta, directamente o por medio de funciones.
    let (mut stack, mut seen, mut need) = (vec![list[i].func], HashSet::new(), vec![]);
    while let Some(f) = stack.pop() {
        for x in &p.funcs[f as usize].code {
            let g = match x {
                Inst::Call(_, g, _) | Inst::Static(_, g) => *g,
                Inst::MakeGen(l, _) => match p.types[p.funcs[f as usize].locals[*l as usize].ty as usize] { TyDef::Gen { func, .. } => func, _ => continue },
                _ => continue,
            };
            if !seen.insert(g) { continue; }
            match list.iter().position(|c| c.func == g) { Some(j) => need.push(j), None => stack.push(g) }
        }
    }
    let c = &list[i];
    for j in need {
        if state[j] == 1 {
            let o = &list[j];
            errors.push(*Diag::new(o.file, o.at.start, o.at.end, "NX-E1323", if i == j { format!("`{}` se define con ella misma", o.name) } else { format!("`{}` se define con ella misma, a través de `{}`", o.name, c.name) }));
            state[i] = 2;
            return;
        }
        visit(p, list, j, state, errors);
    }
    state[i] = 2;
    if !errors.is_empty() { return; }
    match interp::evaluate(p, c.func) {
        Ok(v) => p.funcs[c.func as usize] = literal(p, c.func, &v),
        Err(e) if e.limit => errors.push(*Diag::new(c.file, c.value.start, c.value.end, "NX-E0003", format!("este valor cuesta demasiado de calcular al compilar: {}", e.msg)).help("calcúlalo al ejecutar, dentro de una función, o simplifícalo")),
        Err(e) => {
            let (file, text) = &p.files[e.at.file as usize];
            let place = if e.at.end > 0 && !file.starts_with("std/") { format!(" en {file}:{}", crate::diag::position(text, e.at.start).0) } else { String::new() };
            errors.push(*Diag::new(c.file, c.value.start, c.value.end, "NX-E1327", format!("este valor falla al calcularlo: {}{place}", e.msg)));
        }
    }
}

/// Función que solo escribe el valor.
fn literal(p: &Program, f: F, v: &Lit) -> Func {
    let old = &p.funcs[f as usize];
    let mut b = Build { p, locals: vec![], code: vec![], spare: vec![] };
    let o = b.put(v, old.ret);
    b.code.push(Inst::Ret(o));
    let at = old.locs.first().copied().unwrap_or_default();
    Func { name: old.name.clone(), params: 0, ret: old.ret, locs: vec![at; b.code.len()], locals: b.locals, code: b.code, generator: None, task: None }
}
struct Build<'p> { p: &'p Program, locals: Vec<Local>, code: Vec<Inst>, /** Locales ya vacíos, para no gastar uno por elemento. */ spare: Vec<L> }
impl Build<'_> {
    fn local(&mut self, ty: T) -> L {
        if let Some(i) = self.spare.iter().position(|l| self.locals[*l as usize].ty == ty) { return self.spare.swap_remove(i); }
        self.locals.push(Local { ty, is_ref: false, name: None });
        self.locals.len() as L - 1
    }
    fn free(&mut self, o: &Opnd) { if let Opnd::Local(l) = o { self.spare.push(*l); } }
    fn put(&mut self, v: &Lit, t: T) -> Opnd {
        let (tag, parts) = match v {
            Lit::Const(c) => return Opnd::Const(c.clone()),
            Lit::List(items) if let TyDef::Array(e, _) = self.p.types[t as usize] => {
                let ops: Vec<_> = items.iter().map(|x| self.put(x, e)).collect();
                for o in &ops { self.free(o); }
                let l = self.local(t);
                self.code.push(Inst::MakeStruct(l, ops));
                return Opnd::Local(l);
            }
            Lit::List(items) => {
                let TyDef::List(e) = self.p.types[t as usize] else { unreachable!() };
                let l = self.local(t);
                if items.iter().all(|x| matches!(x, Lit::Const(_))) {
                    let ops = items.iter().map(|x| self.put(x, e)).collect();
                    self.code.push(Inst::MakeList(l, ops));
                } else {
                    self.code.push(Inst::MakeList(l, vec![]));
                    for x in items { let o = self.put(x, e); self.free(&o); self.code.push(Inst::Push(Place::local(l), o)); }
                }
                return Opnd::Local(l);
            }
            Lit::Struct(parts) => (None, parts),
            Lit::Enum(tag, parts) => (Some(*tag), parts),
        };
        let tys: Vec<T> = match (&self.p.types[t as usize], tag) {
            (TyDef::Struct { fields, .. }, _) => fields.iter().map(|f| f.1).collect(),
            (TyDef::Shared(e), _) => vec![*e],
            (TyDef::Enum { variants, .. }, Some(v)) => variants[v as usize].1.clone(),
            _ => unreachable!(),
        };
        let ops: Vec<_> = parts.iter().zip(tys).map(|(x, t)| self.put(x, t)).collect();
        for o in &ops { self.free(o); }
        let l = self.local(t);
        self.code.push(match tag { Some(v) => Inst::MakeEnum(l, v, ops), None => Inst::MakeStruct(l, ops) });
        Opnd::Local(l)
    }
}
