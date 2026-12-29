//! Cambiar los valores vivos cuando cambia su tipo (F0-D17 §7, H3), en `nexo run`. Lo hace el hilo que mira los archivos, con todos los del programa
//! parados: cada uno se para en una llamada, en una vuelta de un bucle o en algo que espera (`Gate`).
//!
//! Va en dos partes. La primera solo mira: recorre lo que está vivo por sus tipos, comprueba que cada función a medias tiene dónde seguir y que nadie mira
//! por dentro lo que va a cambiar, y calcula aparte los valores nuevos. Si algo no va, se tira lo calculado y el programa sigue como estaba. La segunda ya no
//! puede fallar: pone los valores nuevos en el sitio de los viejos, pasa cada función a la nueva y deja lo viejo para que lo suelte el programa.
use super::*;
use crate::morph::{At, How, Plan, Way};
use std::collections::HashSet;
use std::sync::Condvar;
use std::time::{Duration, Instant};

/// Dónde está un hilo del programa. Los punteros valen mientras esté quieto.
struct Seat { still: bool, machine: *mut (), frame: *mut Frame, stack: *mut Vec<Frame>, backs: *mut Vec<(usize, *mut V, T)>, here: bool }
// SAFETY: solo los usa quien ha parado a todos, y el cerrojo ordena lo que ve.
unsafe impl Send for Seat {}
#[derive(Default)]
struct Seats { all: Vec<Option<Seat>>, /** Los que se están creando: ya cuentan. */ coming: usize, stop: bool }
/// Lo que para a los hilos de un programa.
#[derive(Default)]
pub(crate) struct Gate { seats: Mutex<Seats>, bell: Condvar, /** Lo que hay que soltar, con su tipo. */ trash: Mutex<Vec<(T, Moved<V>)>> }

impl Gate {
    fn lock(&self) -> std::sync::MutexGuard<'_, Seats> { self.seats.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    fn trash(&self) -> std::sync::MutexGuard<'_, Vec<(T, Moved<V>)>> { self.trash.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    pub fn coming(&self) { self.lock().coming += 1; }
    pub fn gone(&self) { self.lock().coming -= 1; }
    fn sit(&self, came: bool) -> usize {
        let mut s = self.lock();
        while s.stop { s = self.bell.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner); }
        if came { s.coming -= 1; }
        let n = std::ptr::null_mut();
        let seat = Some(Seat { still: false, machine: n, frame: std::ptr::null_mut(), stack: std::ptr::null_mut(), backs: std::ptr::null_mut(), here: false });
        match s.all.iter().position(Option::is_none) { Some(i) => { s.all[i] = seat; i } None => { s.all.push(seat); s.all.len() - 1 } }
    }
    pub fn leave(&self, seat: usize) {
        let mut s = self.lock();
        while s.stop { s = self.bell.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner); }
        s.all[seat] = None;
    }
    /// Este hilo va a esperar a algo de fuera: mientras, no toca nada del programa.
    pub fn rest(&self, seat: usize) {
        let mut s = self.lock();
        if let Some(x) = &mut s.all[seat] { x.still = true; }
        if s.stop { self.bell.notify_all(); }
    }
    /// Y vuelve. Si se están cambiando valores, cuando acabe.
    pub fn back(&self, seat: usize) {
        let mut s = self.lock();
        while s.stop { s = self.bell.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner); }
        if let Some(x) = &mut s.all[seat] { x.still = false; }
    }
    pub fn stopping(&self) -> bool { self.lock().stop }
}

impl Machine<'_, '_> {
    /// Deja dicho dónde está este hilo.
    pub(super) fn show(&mut self, hot: &Hot, f: *mut Frame, stack: *mut Vec<Frame>, backs: *mut Vec<(usize, *mut V, T)>, here: bool) {
        let me = (self as *mut Self).cast();
        if let Some(x) = &mut hot.gate.lock().all[self.seat] { (x.machine, x.frame, x.stack, x.backs, x.here) = (me, f, stack, backs, here); }
    }
    pub(super) fn sit(&mut self, hot: &Hot, came: bool) { self.seat = hot.gate.sit(came); }
    /// Lo que dejó un cambio y ya no es de nadie.
    pub(super) fn clean(&mut self, hot: &Hot) {
        let all = std::mem::take(&mut *hot.gate.trash());
        for (t, v) in all { if crate::hot::closes(&self.p.types, t) { self.drop(v.open(), t); } }
    }
}
/// Las externas que pueden esperar mucho. Las de tareas se paran ellas mismas, porque al volver tocan lo suyo.
pub(super) fn waits(name: &str) -> bool { matches!(name, "console_fill" | "net_find" | "net_open" | "net_accept" | "net_wait" | "net_any" | "net_receive" | "net_send" | "net_send_text" | "net_agree" | "process_wait" | "process_read") }
pub(crate) fn shows(name: &str) -> bool { waits(name) || matches!(name, "task_next" | "task_settle") }

/// Por qué no ha entrado un cambio.
pub(crate) enum No {
    /// Todavía no: algo a medias lo impide.
    Yet(String),
    /// No va a poder ser: de qué tipo es el valor, si es que falló su `Upgrade`, y qué pasa.
    Never(String, bool, String),
}

/// Lo que hay que hacer con un valor cuando ya se sabe que todo va bien.
enum Job { Put(*mut V, V, T), Fields(*mut V, Vec<usize>, Vec<(usize, T)>), Tag(*mut V, u32) }

struct Walk<'a> {
    plan: &'a Plan,
    seen: HashSet<*mut V>,
    /// Los tipos en los que hay que entrar.
    deep: Vec<bool>,
    jobs: Vec<Job>,
    /// Quién apunta a qué: el sitio del puntero y lo apuntado.
    loans: Vec<(*mut V, *mut V)>,
    /// Los marcos a medias, y por dónde siguen.
    frames: Vec<(*mut GenFrame, Way)>,
    ups: Vec<(*mut V, T, F)>,
    /// Alguien mira por dentro lo que tienen estos.
    stirred: Vec<*mut V>,
}
type W<X> = Result<X, No>;
fn yet<X>(s: impl Into<String>) -> W<X> { Err(No::Yet(s.into())) }

impl<'a> Walk<'a> {
    fn new(plan: &'a Plan) -> Self {
        let p = &plan.old;
        let seeds = p.types.iter().enumerate().filter(|(i, d)| plan.touched[*i] || matches!(d, TyDef::Gen { .. } | TyDef::Future(_) | TyDef::Slice(_)) || matches!(d, TyDef::Closure { caps, .. } if caps.iter().any(|c| c.1 == CapMode::Ref))).map(|x| x.0 as T).collect();
        Walk { plan, seen: HashSet::new(), deep: crate::morph::spread(p, seeds), jobs: vec![], loans: vec![], frames: vec![], ups: vec![], stirred: vec![] }
    }
    fn def(&self, t: T) -> &'a TyDef { &self.plan.old.types[t as usize] }
    fn name(&self, t: T) -> String { crate::morph::short(&self.plan.old.names[t as usize]).to_owned() }
    /// Un valor de tipo `t` y todo lo que lleva dentro. SAFETY: `at` es un sitio vivo, y nadie más lo toca.
    unsafe fn value(&mut self, t: T, at: *mut V) -> W<()> {
        if !self.deep[t as usize] { return Ok(()); }
        if !self.seen.insert(at) { return Ok(()); }
        let touched = self.plan.touched[t as usize];
        match (unsafe { &mut *at }, self.def(t)) {
            (V::Nil, _) => {}
            (V::P(to), _) => { let to = *to; unsafe { self.value(t, to)? } }
            (V::A(items), TyDef::List(e) | TyDef::Array(e, _)) => for v in items.iter_mut() { unsafe { self.value(*e, v)? } },
            (V::W(p, n), TyDef::Slice(e)) => {
                let (p, n) = (*p, *n);
                if n > 0 { self.loans.push((at, p)); }
                for i in 0..n { unsafe { self.value(*e, p.add(i))? } }
            }
            (V::A(items), TyDef::Slice(e)) => for v in items.iter_mut() { unsafe { self.value(*e, v)? } },
            (V::M(_), _) | (_, TyDef::Regional(_)) if touched => return yet("hay valores suyos en un bloque de `std.mem` o en una región, que tienen el sitio contado"),
            (V::M(b), TyDef::Raw(e)) => for v in b.each() { unsafe { self.value(*e, v)? } },
            (V::C(x), TyDef::Shared(e)) => { let x = x.get(); unsafe { self.value(*e, x)? } }
            (V::C(x), TyDef::Common(e) | TyDef::Held(e)) => { let x = child(unsafe { &mut *x.get() }, 0); unsafe { self.value(*e, x)? } }
            (V::Gen(g), _) => { let g: *mut GenFrame = &mut **g; unsafe { self.frame(g)? } }
            (V::G(items), TyDef::Regional(a)) => { let v: *mut V = &mut items[0]; unsafe { self.value(*a, v)? } }
            (V::G(items), TyDef::Closure { caps, .. }) => for (v, c) in items.iter_mut().zip(caps) {
                if c.1 == CapMode::Ref { unsafe { self.loan(c.2, v)? } } else { unsafe { self.value(c.2, v)? } }
            },
            (V::G(items), TyDef::Struct { fields, .. }) => match self.plan.how.get(&t) {
                Some(How::No(why)) => return Err(No::Never(self.name(t), false, why.clone())),
                Some(How::Upgrade(f)) => self.ups.push((at, t, *f)),
                how => {
                    // Lo que sobra se queda como estaba, salvo que también lo tenga otro.
                    let gone: &[usize] = if let Some(How::Fields(_, gone)) = how { gone } else { &[] };
                    for (i, (v, f)) in items.iter_mut().zip(fields).enumerate() { if !gone.contains(&i) || self.plan.shares(f.1) { unsafe { self.value(f.1, v)? } } }
                    if let Some(How::Fields(from, gone)) = how { self.stirred.push(at); self.jobs.push(Job::Fields(at, from.clone(), gone.iter().map(|i| (*i, fields[*i].1)).collect())); }
                }
            },
            (V::E(tag, items), TyDef::Enum { variants, .. }) => match self.plan.how.get(&t) {
                Some(How::No(why)) => return Err(No::Never(self.name(t), false, why.clone())),
                Some(How::Upgrade(f)) => self.ups.push((at, t, *f)),
                how => {
                    // Un `dyn` prestado guarda dónde está el valor.
                    for (v, x) in items.iter_mut().zip(&variants[*tag as usize].1) { if matches!(v, V::P(_)) { unsafe { self.loan(*x, v)? } } else { unsafe { self.value(*x, v)? } } }
                    if let Some(How::Tags(to)) = how { match &to[*tag as usize] {
                        Ok(k) if k == tag => {}
                        Ok(k) => self.jobs.push(Job::Tag(at, *k)),
                        Err(why) => return Err(No::Never(self.name(t), false, why.clone())),
                    } }
                }
            },
            _ if touched => return yet("hay un valor suyo en un sitio que no se sabe cambiar"),
            _ => {}
        }
        Ok(())
    }
    /// Un puntero a un valor de otro.
    unsafe fn loan(&mut self, t: T, slot: *mut V) -> W<()> {
        match unsafe { &mut *slot } {
            V::P(to) => { let to = *to; self.loans.push((slot, to)); unsafe { self.value(t, to) } }
            // Montado para un momento con partes de otro (`Gather`, `Wrap`).
            V::G(_) | V::E(..) if self.plan.touched[t as usize] => yet("hay a medias una cuenta con uno de sus valores"),
            V::G(items) | V::E(_, items) => { for v in items.iter_mut() { if let V::P(to) = v { let to = *to; self.loans.push((v, to)); } } Ok(()) }
            _ => Ok(()),
        }
    }
    /// Los locales vivos de una función parada en `pc`. `into`: el que va a recibir lo que está haciendo.
    unsafe fn locals(&mut self, f: F, pc: usize, at: At, locals: *mut V) -> W<()> {
        let func = &self.plan.old.funcs[f as usize];
        let alive = self.plan.alive(f, pc);
        let into = if at == At::After { func.code[pc - 1].dst() } else { None };
        for (l, d) in func.locals.iter().enumerate() {
            if Some(l as L) == into { continue; }
            let slot = unsafe { locals.add(l) };
            if d.is_ref { if alive.has(l as L) { unsafe { self.loan(d.ty, slot)? } } } else if alive.has(l as L) { unsafe { self.value(d.ty, slot)? } }
        }
        Ok(())
    }
    /// Por dónde sigue una función que usa algo de lo que cambia.
    fn way(&self, f: F, pc: usize, at: At) -> W<Option<Way>> {
        if !self.plan.uses(f) { return Ok(None); }
        match &*self.plan.way(f, pc, at) {
            Ok(w) => Ok(Some(w.clone())),
            Err(e) => { let n = short_name(&self.plan.old.funcs[f as usize].name); yet(format!("{} está en marcha y no puede seguir en la nueva: {e}", if n.starts_with("closure#") { "una closure".into() } else { format!("`{n}`") })) }
        }
    }
    /// Un generador o una llamada `async` que no se está ejecutando.
    unsafe fn frame(&mut self, g: *mut GenFrame) -> W<()> {
        let x = unsafe { &mut *g };
        if x.busy { return Ok(()); }
        let func = &self.plan.old.funcs[x.func as usize];
        let locals = x.locals.as_mut_ptr();
        if x.done {
            let Some(k) = func.task else { return Ok(()) };
            let slot = unsafe { locals.add(k.result as usize) };
            unsafe { self.value(func.locals[k.result as usize].ty, slot)? }
            if self.plan.uses(x.func) {
                let Some(to) = self.plan.past.get(&x.func) else { return yet("hay una llamada `async` acabada de una función que ya no está") };
                let new = self.plan.new.funcs[*to as usize].task.expect("async").result;
                self.frames.push((g, Way::To(crate::hot::Entry { to: 0, pairs: vec![(k.result, new)], must: vec![] })));
            }
            return Ok(());
        }
        let at = if x.pc == 0 { At::Start } else { At::After };
        if let Some(w) = self.way(x.func, x.pc, at)? { unsafe { self.fits(x.func, &w, locals)? } self.frames.push((g, w)); }
        unsafe { self.locals(x.func, x.pc, at, locals) }
    }
    /// Como `Machine::empty`: ¿ya no queda dentro nada que soltar?
    fn vacant(&self, t: T, v: &V) -> bool {
        let part = |t: T, v: &V| !needs_drop(&self.plan.old.types, t) || self.vacant(t, v);
        match (v, self.def(t)) {
            (V::Nil, _) => true,
            (V::G(all), TyDef::Struct { close: false, fields, .. }) => all.iter().zip(fields).all(|(v, f)| part(f.1, v)),
            (V::G(all), TyDef::Closure { caps, .. }) => all.iter().zip(caps).all(|(v, c)| matches!(v, V::P(_)) || part(c.2, v)),
            (V::E(k, all), TyDef::Enum { close: false, variants, .. }) => all.iter().zip(&variants[*k as usize].1).all(|(v, t)| part(*t, v)),
            _ => false,
        }
    }
    /// ¿Tiene ya valor lo que la nueva va a leer, y sabe cerrar lo que hay abierto?
    unsafe fn fits(&self, f: F, w: &Way, locals: *mut V) -> W<()> {
        let Way::To(x) = w else { return Ok(()) };
        let func = &self.plan.old.funcs[f as usize];
        let at = |l: L| unsafe { &*deref(locals.add(l as usize)) };
        if let Some(m) = x.must.iter().find(|m| matches!(at(m.0), V::Nil)) { return yet(format!("`{}` usa ahora `{}`, que se crea antes de donde está", short_name(&func.name), m.1)); }
        for (l, d) in func.locals.iter().enumerate() {
            let l = l as L;
            if d.is_ref || x.pairs.iter().any(|p| p.0 == l) || self.vacant(d.ty, at(l)) || !crate::hot::closes(&self.plan.old.types, d.ty) { continue; }
            return yet(format!("`{}` tiene a medias algo que hay que cerrar, y la nueva no lo conoce", short_name(&func.name)));
        }
        Ok(())
    }
}

/// Los sitios que hay dentro de un valor, por trozos seguidos de memoria.
fn inner(v: &V, out: &mut Vec<(usize, usize)>) {
    let size = size_of::<V>();
    match v {
        V::A(items) => { out.push((items.as_ptr() as usize, items.len() * size)); for v in items.iter() { inner(v, out); } }
        V::G(items) | V::E(_, items) => { out.push((items.as_ptr() as usize, items.len() * size)); for v in items { inner(v, out); } }
        _ => {}
    }
}

/// Los locales de una función nueva, que son otro nombre de los de la vieja. SAFETY: son los de una llamada parada.
unsafe fn renamed(new: &Func, x: &crate::hot::Entry, locals: *mut V) -> Box<[V]> {
    let mut all: Vec<V> = new.locals.iter().map(|_| V::Nil).collect();
    for (a, b) in &x.pairs { all[*b as usize] = unsafe { let from = locals.add(*a as usize); if new.locals[*b as usize].is_ref { clone_ref(&*from) } else { V::P(deref(from)) } }; }
    all.into()
}

/// Para el programa y lo cambia, o lo deja como estaba. Da cuántos valores ha convertido.
pub(crate) fn change(hot: &Hot, plan: &Plan, enter: &mut dyn FnMut()) -> Result<usize, No> {
    let start = Instant::now();
    let mut seats = hot.gate.lock();
    seats.stop = true;
    // Los que están en marcha miran esto en su próxima llamada o vuelta.
    hot.nudge();
    let quiet = loop {
        if seats.coming == 0 && seats.all.iter().flatten().all(|x| x.still) { break true; }
        let Some(left) = Duration::from_millis(30).checked_sub(start.elapsed()) else { break false };
        seats = hot.gate.bell.wait_timeout(seats, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    };
    let r = if !quiet { yet("está ocupado en algo de fuera que no acaba, como leer un archivo") }
        else if seats.all.iter().flatten().any(|x| x.machine.is_null()) { yet("está empezando") }
        // SAFETY: están todos quietos, con sus punteros puestos, y hasta que se suelte `stop` no se mueven.
        else { unsafe { convert(hot, plan, &mut seats, enter) } };
    seats.stop = false;
    drop(seats);
    hot.gate.bell.notify_all();
    r
}

unsafe fn convert(hot: &Hot, plan: &Plan, seats: &mut Seats, enter: &mut dyn FnMut()) -> Result<usize, No> {
    let mut w = Walk::new(plan);
    // Lo que está a medias en cada hilo, de dentro afuera.
    let mut calls: Vec<(*mut Frame, Option<Way>, *mut Machine<'static, 'static>)> = vec![];
    let mut places = vec![];
    for s in seats.all.iter().flatten() {
        let machine: *mut Machine<'static, 'static> = s.machine.cast();
        let stack = unsafe { &mut *s.stack };
        let top = unsafe { &mut *s.frame };
        let at = if s.here { At::Here } else { At::After };
        for (f, at) in [(top as *mut Frame, at)].into_iter().chain(stack.iter_mut().rev().map(|f| (f as *mut Frame, At::After))) {
            let x = unsafe { &*f };
            let at = if x.pc == 0 { At::Start } else { at };
            let way = w.way(x.func, x.pc, at)?;
            if let Some(y) = &way { unsafe { w.fits(x.func, y, x.locals)? } }
            calls.push((f, way, machine));
        }
        if !s.backs.is_null() { for b in unsafe { &mut *s.backs } { if plan.touched[b.2 as usize] { return yet("se está usando en algo de fuera"); } places.push(b as *mut (usize, *mut V, T)); } }
    }
    for (i, (f, ..)) in calls.iter().enumerate() {
        let x = unsafe { &**f };
        let first = i == 0 || calls[i - 1].2 != calls[i].2;
        let here = first && seats.all.iter().flatten().any(|s| s.frame == *f && s.here);
        let at = if x.pc == 0 { At::Start } else if here { At::Here } else { At::After };
        unsafe { w.locals(x.func, x.pc, at, x.locals)? }
    }
    let mut works: Vec<*mut V> = vec![];
    for s in seats.all.iter().flatten() { let m: *mut Machine<'static, 'static> = s.machine.cast(); unsafe { (*m).host.tasks.works(&mut |v| works.push(v)) } }
    for v in works { if let V::Gen(g) = unsafe { &mut *v } { let g: *mut GenFrame = &mut **g; unsafe { w.frame(g)? } } }

    // Nadie puede estar mirando dentro de lo que se va a hacer de nuevo.
    let mut busy = vec![];
    for (at, ..) in &w.ups { inner(unsafe { &**at }, &mut busy); }
    for j in &w.jobs { if let Job::Fields(at, _, gone) = j && let V::G(items) = unsafe { &**at } { for g in gone { inner(&items[g.0], &mut busy); } } }
    busy.sort_unstable();
    let within = |list: &[(usize, usize)], p: usize| { let i = list.partition_point(|r| r.0 <= p); i > 0 && p < list[i - 1].0 + list[i - 1].1 };
    if w.loans.iter().map(|l| l.1).chain(places.iter().map(|b| unsafe { (**b).1 })).any(|p| within(&busy, p as usize)) { return yet("algo a medias está mirando dentro de uno de sus valores"); }
    let mut old = HashMap::new();
    for at in &w.stirred { if let V::G(items) = unsafe { &**at } { for (i, v) in items.iter().enumerate() { old.insert(v as *const V as usize, (*at, i)); } } }
    let gone: HashSet<(*mut V, usize)> = w.jobs.iter().filter_map(|j| if let Job::Fields(at, _, gone) = j { Some(gone.iter().map(move |g| (*at, g.0))) } else { None }).flatten().collect();
    if w.loans.iter().map(|l| l.1).chain(places.iter().map(|b| unsafe { (**b).1 })).any(|p| old.get(&(p as usize)).is_some_and(|x| gone.contains(x))) { return yet("algo a medias está usando un campo que ya no está"); }

    // Los valores nuevos, aparte.
    let ups = std::mem::take(&mut w.ups);
    // Lo que alguien mira de una constante pasa también, pero no es un valor del programa.
    let mut fixed = vec![];
    for s in seats.all.iter().flatten() { let m: *mut Machine<'static, 'static> = s.machine.cast(); for v in unsafe { (*m).fixed.values() } { fixed.push((&**v as *const V as usize, size_of::<V>())); inner(v, &mut fixed); } }
    fixed.sort_unstable();
    let count = ups.iter().map(|u| u.0).chain(w.jobs.iter().map(|j| match j { Job::Put(at, ..) | Job::Fields(at, ..) | Job::Tag(at, _) => *at })).filter(|at| !within(&fixed, *at as usize)).count();
    // Van antes que lo demás: uno de estos puede estar dentro de uno que cambia de orden, y entonces se mueve.
    let mut jobs = vec![];
    if !ups.is_empty() {
        let mut host = Host::with_streams(Box::new(std::io::empty()), Box::new(std::io::sink()), Box::new(std::io::sink()), vec![]);
        let p = &*plan.new;
        let mut m = Machine::new(p, &mut host, Limits { fuel: u64::MAX, frames: MAX_FRAMES, alone: false }, Arc::default());
        for (at, t, f) in ups {
            let (mut result, mut loc, mut stack) = (V::Nil, Loc::default(), vec![]);
            let frame = m.frame(f, &mut result);
            for i in 0..p.funcs[f as usize].locals.len() { unsafe { *frame.locals.add(i) = if i == 0 { V::P(at) } else { V::Nil } } }
            if let Err(e) = m.go(frame, &mut loc, &mut stack) {
                let text = said(p, &Failure { msg: e.msg, at: blamed(p, loc, &stack) });
                std::mem::forget(std::mem::take(&mut m.chunks));
                return Err(No::Never(w.name(t), true, format!("no se pudo convertir un valor: {text}")));
            }
            match result {
                V::E(0, mut items) => jobs.push(Job::Put(at, std::mem::take(&mut items[0]), t)),
                V::E(_, items) => return Err(No::Never(w.name(t), true, format!("no se pudo convertir un valor: {}", text(&items[0])))),
                _ => unreachable!("resultado de `Upgrade`"),
            }
        }
    }

    // Desde aquí nada falla.
    let mut trash = vec![];
    let mut moved: HashMap<usize, *mut V> = HashMap::new();
    for j in jobs.into_iter().chain(w.jobs) { match j {
        Job::Put(at, v, t) => trash.push((t, Moved(std::mem::replace(unsafe { &mut *at }, v)))),
        Job::Tag(at, k) => if let V::E(tag, _) = unsafe { &mut *at } { *tag = k; },
        Job::Fields(at, from, gone) => {
            let V::G(items) = (unsafe { &mut *at }) else { unreachable!("struct") };
            let was: Vec<usize> = items.iter().map(|v| v as *const V as usize).collect();
            let mut next: Box<[V]> = from.iter().map(|i| std::mem::take(&mut items[*i])).collect();
            for (k, i) in from.iter().enumerate() { moved.insert(was[*i], &mut next[k]); }
            for (i, t) in gone.into_iter().rev() { trash.push((t, Moved(std::mem::take(&mut items[i])))); }
            *items = next;
        }
    } }
    for (slot, to) in w.loans { if let Some(n) = moved.get(&(to as usize)) { match unsafe { &mut *slot } { V::P(p) | V::W(p, _) => *p = *n, _ => {} } } }
    for b in places { if let Some(n) = moved.get(&unsafe { (*b).1 as usize }) { unsafe { (*b).1 = *n } } }
    let new = &plan.new.funcs;
    for (g, way) in w.frames {
        let g = unsafe { &mut *g };
        g.func = plan.past[&g.func];
        if let Way::To(x) = way {
            let fresh = unsafe { renamed(&new[g.func as usize], &x, g.locals.as_mut_ptr()) };
            let old = std::mem::replace(&mut g.locals, fresh);
            g.before.push(old);
            g.pc = x.to;
        }
    }
    for (f, way, m) in calls {
        let Some(way) = way else { continue };
        let f = unsafe { &mut *f };
        f.func = plan.past[&f.func];
        let Way::To(x) = way else { if !f.gen_.is_null() { unsafe { (*f.gen_).func = f.func } } continue };
        let mut fresh = unsafe { renamed(&new[f.func as usize], &x, f.locals) };
        f.pc = x.to;
        if f.gen_.is_null() { f.locals = fresh.as_mut_ptr(); unsafe { (*m).aside.push(fresh) } } else {
            let g = unsafe { &mut *f.gen_ };
            g.func = f.func;
            let old = std::mem::replace(&mut g.locals, fresh);
            g.before.push(old);
            f.locals = g.locals.as_mut_ptr();
        }
    }
    hot.gate.trash().extend(trash);
    enter();
    Ok(count)
}
