//! Dónde vive el marco de cada función `async` que se llama (D12 §5): prepararla no reserva.
//!
//! El marco va dentro de quien la llama, en un hueco de su propio marco o de su pila, si el trabajo no sale de ahí: se espera, se
//! suelta o cambia de variable. Reserva quien se lo lleva a un sitio que no sabe cuánto mide (devolverlo, guardarlo, `Spawn`, dárselo
//! a otra función que lo retiene), y quien se llama a sí mismo, porque un marco no cabe dentro de sí. Lo decide la IR, una vez: los
//! contratos (`own.rs`) y el C (`cgen.rs`) miran lo mismo, que es el último dato de `MakeFuture`.
use crate::check::Checker;
use crate::ir::*;
use std::collections::{BTreeSet, HashMap};

/// Un marco más grande que esto no se mete en otro: acabaría en la pila.
const MOST: u64 = 64 << 10;

/// Qué preparaciones puede tener ahora cada variable, por su sitio en el código. `PARAM`: la que trajo un parámetro.
type State = HashMap<L, BTreeSet<usize>>;
const PARAM: usize = usize::MAX;

#[derive(Default)]
struct Look {
    /// Las que salen de la función.
    out: BTreeSet<usize>,
    /// Las que están vivas a la vez: no pueden compartir hueco.
    both: BTreeSet<(usize, usize)>,
}

/// Recorre la función desde `start` siguiendo a los trabajos. `stays`: ¿se queda esa función el parámetro que se le da?
fn look(f: &Func, start: State, stays: &mut dyn FnMut(F, usize) -> bool) -> Look {
    let mut look = Look::default();
    let mut target = vec![false; f.code.len() + 1];
    for i in &f.code { match i { Inst::Jump(t) => target[*t as usize] = true, Inst::Br(_, a, b) => { target[*a as usize] = true; target[*b as usize] = true; } _ => {} } }
    let mut at: HashMap<usize, State> = HashMap::from([(0, start)]);
    let mut work = vec![0];
    while let Some(from) = work.pop() {
        let mut s = at[&from].clone();
        let mut pc = from;
        let mut flow = |to: usize, s: &State, work: &mut Vec<usize>| {
            let mut new = !at.contains_key(&to);
            let e = at.entry(to).or_default();
            for (l, all) in s { let have = e.entry(*l).or_default(); for x in all { new |= have.insert(*x); } }
            if new && !work.contains(&to) { work.push(to); }
        };
        while let Some(i) = f.code.get(pc) {
            step(i, pc, &mut s, &mut look, stays);
            match i {
                Inst::Jump(t) => { flow(*t as usize, &s, &mut work); break; }
                Inst::Br(_, a, b) => { flow(*a as usize, &s, &mut work); flow(*b as usize, &s, &mut work); break; }
                Inst::Ret(_) | Inst::Fault(_) => break,
                _ => {}
            }
            pc += 1;
            if target[pc] { flow(pc, &s, &mut work); break; }
        }
    }
    look
}
/// De qué variable a cuál pasa un valor entero.
fn moved(i: &Inst) -> Option<(L, L)> {
    match i {
        Inst::Take(to, p) if p.proj.is_empty() => Some((p.base, *to)),
        Inst::Store(p, Opnd::Local(from)) if p.proj.is_empty() => Some((*from, p.base)),
        _ => None,
    }
}
fn step(i: &Inst, pc: usize, s: &mut State, look: &mut Look, stays: &mut dyn FnMut(F, usize) -> bool) {
    // Cambia de variable: el marco sigue donde estaba.
    if let Some((from, to)) = moved(i) && let Some(all) = s.remove(&from) {
        if let Some(old) = s.insert(to, all) { look.out.extend(old); }
        return;
    }
    match i {
        Inst::Poll(_, p) | Inst::Live(_, p) if p.proj.is_empty() => return,
        Inst::Drop(p) => { if p.proj.is_empty() { s.remove(&p.base); } return; }
        Inst::Finish(_, p) if p.proj.is_empty() => { s.remove(&p.base); return; }
        Inst::Call(_, g, args) => for (k, a) in args.iter().enumerate() {
            if let Arg::Val(Opnd::Local(l)) = a && s.contains_key(l) && stays(*g, k) { s.remove(l); }
        },
        _ => {}
    }
    // Cualquier otro uso se lo lleva.
    i.places(&mut |p, _| if let Some(all) = s.remove(&p.base) { look.out.extend(all); });
    if let Some(old) = i.dst().and_then(|l| s.remove(&l)) { look.out.extend(old); }
    if let Inst::MakeFuture(l, ..) = i {
        for other in s.values().flatten() { if *other == pc { look.out.insert(pc); } else if *other != PARAM { look.both.insert((pc.min(*other), pc.max(*other))); } }
        s.insert(*l, BTreeSet::from([pc]));
    }
}

/// Qué funciones no se llevan un trabajo que reciben. Una `async` sí: su marco puede durar más que el de quien la llama.
#[derive(Default)]
struct Stays(HashMap<(F, usize), bool>);
impl Stays {
    fn ask(&mut self, funcs: &[Option<Func>], g: F, k: usize) -> bool {
        if let Some(known) = self.0.get(&(g, k)) { return *known; }
        // Si para saberlo hay que preguntar por ella misma, no se sabe.
        self.0.insert((g, k), false);
        let Some(Some(f)) = funcs.get(g as usize) else { return false };
        if f.generator.is_some() { return false; }
        let out = look(f, State::from([(k as L, BTreeSet::from([PARAM]))]), &mut |g, k| self.ask(funcs, g, k)).out;
        let stays = !out.contains(&PARAM);
        self.0.insert((g, k), stays);
        stays
    }
}

/// Le da un hueco a cada preparación que se queda en `f`. Dos que no están vivas a la vez comparten el suyo.
fn place(f: &mut Func, funcs: &[Option<Func>], stays: &mut Stays) {
    if !f.code.iter().any(|i| matches!(i, Inst::MakeFuture(..))) { return; }
    let seen = look(f, State::new(), &mut |g, k| stays.ask(funcs, g, k));
    let mut cells: Vec<Vec<usize>> = vec![];
    for (pc, i) in f.code.iter_mut().enumerate() {
        let Inst::MakeFuture(_, _, _, cell) = i else { continue };
        *cell = None;
        if seen.out.contains(&pc) { continue; }
        let free = cells.iter().position(|c| c.iter().all(|x| !seen.both.contains(&(*x, pc))));
        let k = free.unwrap_or_else(|| { cells.push(vec![]); cells.len() - 1 });
        cells[k].push(pc);
        *cell = Some(k as u32);
    }
}
/// Una genérica: de las que llama aún no se sabe todo, y entonces se supone que se lo llevan.
pub fn draft(c: &Checker, f: &mut Func) { place(f, &c.funcs, &mut Stays::default()); }

/// Lo que se guarda dentro de otro, por función.
fn kept(f: &Func) -> impl Iterator<Item = F> { f.code.iter().filter_map(|i| if let Inst::MakeFuture(_, g, _, Some(_)) = i { Some(*g) } else { None }) }

/// Con el programa entero: además, ninguno dentro de sí mismo ni demasiado grande.
pub fn settle(c: &mut Checker, types: &[TyDef]) {
    let mut stays = Stays::default();
    for k in 0..c.funcs.len() {
        let Some(mut f) = c.funcs[k].take() else { continue };
        // Mientras tanto no está: no hace falta, porque lo que se pregunta es de las que llama con un trabajo ya hecho.
        place(&mut f, &c.funcs, &mut stays);
        c.funcs[k] = Some(f);
    }
    // En orden: primero las que van dentro de las demás. Quien sigue abierto al llegar a él forma un ciclo.
    let n = c.funcs.len();
    let (mut state, mut size) = (vec![0u8; n], vec![0u64; n]);
    for start in 0..n {
        let mut todo = vec![(start, false)];
        while let Some((k, done)) = todo.pop() {
            let Some(f) = &c.funcs[k] else { continue };
            if !done {
                if state[k] != 0 { continue; }
                state[k] = 1;
                todo.push((k, true));
                todo.extend(kept(f).filter(|g| state[*g as usize] == 0).map(|g| (g as usize, false)));
                continue;
            }
            let own: u64 = f.locals.iter().map(|l| if l.is_ref { 8 } else { layout(types, l.ty).0.next_multiple_of(8) }).sum::<u64>() + 40;
            let mut cells: HashMap<u32, u64> = HashMap::new();
            for i in &mut c.funcs[k].as_mut().unwrap().code {
                let Inst::MakeFuture(_, g, _, cell) = i else { continue };
                let Some(at) = *cell else { continue };
                if state[*g as usize] != 2 || size[*g as usize] > MOST { *cell = None; continue; }
                let e = cells.entry(at).or_default();
                *e = (*e).max(size[*g as usize]);
            }
            size[k] = own + cells.values().sum::<u64>();
            state[k] = 2;
        }
    }
}
