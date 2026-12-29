//! Uso después de mover, y efectos prometidos con `with`. Trabajan sobre la IR, aparte
//! de quien la genera.
use crate::ast::{Ident, Span, With};
use crate::check::Checker;
use crate::diag::{Diag, R};
use crate::ir::*;
use crate::types::*;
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
/// Ocupar sitio en una región ya abierta: `no_alloc` lo prohíbe y `no_heap_alloc` no.
pub const REGION: u8 = 16;
pub const ALL: u8 = ALLOC | IO | BLOCK | SUSPEND | REGION;
const EACH: [u8; 5] = [ALLOC, IO, BLOCK, SUSPEND, REGION];

fn bit(name: &str) -> u8 {
    match name { "no_alloc" => ALLOC | REGION, "no_heap_alloc" => ALLOC, "no_io" => IO, "no_block" => BLOCK, "no_suspend" => SUSPEND, _ => 0 }
}
pub fn bits(items: &[Ident]) -> u8 { items.iter().fold(0, |m, n| m | bit(&n.name)) }
pub fn mask(w: Option<&With>) -> u8 { w.map_or(0, |w| bits(&w.items)) }
pub fn does(b: u8) -> &'static str {
    match b { b if b & IO != 0 => "hace entrada o salida", ALLOC => "reserva memoria", REGION => "ocupa sitio en una región", IO => "hace entrada o salida", BLOCK => "puede bloquearse", _ => "puede suspenderse" }
}

/// De quién se pregunta qué hace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// La definición de una función: genérica, o la única versión que tiene.
    Fn(usize),
    Closure(usize),
    /// Una función ya concreta.
    Made(F),
    /// Una genérica llamada con tipos ya sabidos desde un cuerpo que aún no sabe los suyos: su sitio en
    /// `Checker::needs`. Al acabar de comprobar las definiciones pasa a ser `Made`.
    Needs(usize),
    /// Una genérica llamada con closures que se conocen desde un cuerpo que no sabe los demás tipos: su sitio en `Checker::given`. De ella
    /// no se cuenta lo que haría cualquier función que le dieran, sino lo que hacen esas.
    Given(usize),
    Bits(u8),
    /// Un método de un trait, sin saber de qué tipo: lo que no promete.
    Asked(usize),
    /// Preparar el trabajo `async` de este sitio: archivo, principio y final. Reserva si su marco sale de la función.
    Frame(u32, u32, u32),
}
/// Lo que hace un cuerpo genérico, sin saber sus tipos.
#[derive(Default, Clone, Debug)]
pub struct Draft {
    pub bits: u8,
    /// De `bits`, lo que pasa sean cuales sean los tipos.
    pub sure: u8,
    pub calls: Vec<(Node, Span)>,
    pub why: Vec<(u8, String, Span)>,
    /// De `why`, lo que depende de un parámetro de tipo que puede ser una función: cuál, y si es por llamarla; si no, por copiarla o soltarla.
    pub open: std::collections::BTreeMap<usize, (T, bool)>,
    /// Los sitios que reservan sea cual sea el tipo, y lo que está dentro de un bucle: para `cost.rs`.
    pub points: Vec<(Span, crate::cost::Cause)>,
    pub again: std::collections::HashSet<(u32, u32)>,
    /// Dónde prepara un trabajo `async` cuyo marco se reserva.
    pub frames: Vec<(u32, u32, u32)>,
    /// Escribe en la consola.
    pub writes: bool,
}
impl Draft {
    /// Algo que podría hacer cualquiera de estos efectos.
    pub fn unknown(&mut self, bits: u8, at: Span, why: String) {
        let bits = bits & (ALLOC | IO | BLOCK | SUSPEND | REGION);
        if bits != 0 { self.bits |= bits; self.why.push((bits, why, at)); }
    }
    /// Lo mismo, por lo que se hace con un valor de tipo `t`.
    pub fn by(&mut self, t: T, call: bool, bits: u8, at: Span, why: String) {
        let n = self.why.len();
        self.unknown(bits, at, why);
        if self.why.len() > n { self.open.insert(n, (t, call)); }
    }
}
/// Dónde se señala una promesa rota.
#[derive(Clone, Debug)]
pub enum At {
    /// En la restricción escrita.
    With(usize, With),
    Span(u32, Span),
    /// Una función que se entrega, y la operación de la que su cota pide algo: `create`, `copy` o `drop`.
    Op(u32, Span, &'static str),
    /// Un trabajo `async` que se da donde se espera uno con contrato, y la operación que promete algo. `why`: si no se sabe cuál
    /// es, por qué no vale. `inner`: en una versión de una función genérica, que solo falla por lo que le dieron.
    Work { file: u32, at: Span, op: &'static str, why: Option<String>, inner: bool },
    /// Una constante o un valor por defecto.
    Const(u32, Span),
    Guard(Loc),
    /// Una función de `@storage`, y por qué no puede.
    Storage(u32, Span, &'static str),
}
#[derive(Clone, Debug)]
pub struct Promise { pub who: Node, pub mask: u8, pub at: At }

pub const ANY: u8 = ALLOC | IO | BLOCK;

/// Efectos de una instrucción por sí misma, y a quién llama.
pub fn effects_of(c: &mut Checker, locals: &[Local], i: &Inst, to: &mut Vec<Node>) -> u8 {
    let ty = |l: &L| locals[*l as usize].ty;
    match i {
        Inst::Push(p, _) | Inst::Extend(p, _) if let Ty::Adt(a, _) = { let t = c.place_ty(locals, p); c.types.get(t).clone() } && Some(a) == c.special.regional => REGION,
        Inst::Room(_, p, _) if { let t = c.place_ty(locals, p); matches!(c.types.get(t), Ty::List(_)) } => ALLOC,
        Inst::MakeRegional(..) | Inst::Room(..) => REGION,
        Inst::Unique(_) => ALLOC,
        Inst::MakeStruct(l, _) if matches!(*c.types.get(ty(l)), Ty::Adt(a, _) if [c.special.shared, c.special.common].contains(&Some(a))) => ALLOC,
        Inst::Concat(..) | Inst::Push(..) | Inst::Extend(..) | Inst::OpenRegion(..) | Inst::Raw(_, RawOp::Reserve | RawOp::Resize | RawOp::TryRoom | RawOp::Disown, ..) => ALLOC,
        // El texto de un String es él mismo.
        Inst::Format(_, p) => { let t = c.place_ty(locals, p); if c.types.has_param(t) || c.is_dyn(t) { ANY } else if t == STRING { 0 } else { ALLOC } }
        Inst::Print(p) => { let t = c.place_ty(locals, p); if c.types.has_param(t) { ANY } else { IO | BLOCK } }
        // Comparar llama al código del tipo, que puede reservar; lo demás lo prohíbe el trait.
        Inst::Eq(_, p, _) | Inst::Cmp(_, p, _) | Inst::Hash(_, p) => { let t = c.place_ty(locals, p); if c.types.has_param(t) { ALLOC } else { 0 } }
        Inst::MakeList(_, v) if !v.is_empty() => ALLOC,
        Inst::Static(..) => 0,
        Inst::Copy(l, _) if deep(c, ty(l)) => ALLOC,
        Inst::MakeGen(..) => ALLOC,
        // Avanzar un generador ejecuta su cuerpo.
        Inst::Next(_, p) => { let t = c.place_ty(locals, p); if let Ty::Gen(g, _) = *c.types.get(t) { to.push(Node::Made(g)); } SUSPEND }
        Inst::Yield(_) => SUSPEND,
        Inst::MakeFuture(_, _, _, cell) => if cell.is_some() { 0 } else { ALLOC },
        Inst::Runs(f, waits, may) => { if let Some(f) = f { to.push(Node::Made(*f)); } (if f.is_some() { 0 } else { *may }) | if *waits { SUSPEND } else { 0 } }
        Inst::Lock(..) => BLOCK,
        Inst::Drop(p) if let Some(f) = left_open(c, locals, p) => { to.push(Node::Made(f)); 0 }
        // El marco: lo que tenía se suelta antes, parte por parte.
        Inst::Drop(p) if let Ty::Gen(f, _) = { let t = c.place_ty(locals, p); c.types.get(t).clone() } && c.funcs.get(f as usize).is_some_and(|f| f.as_ref().is_some_and(|f| f.task.is_some())) => 0,
        // En un marco que se suelta a medias puede haber empezado: es cancelarlo. En lo demás, nadie lo ha avanzado todavía.
        Inst::Drop(p) if let Ty::Future(_, _, Some(x)) = { let t = c.place_ty(locals, p); c.types.get(t).clone() } && matches!(c.types.get(locals[p.base as usize].ty), Ty::Gen(..)) => ANY & !(x.cancel & x.drop),
        Inst::Drop(p) => { let t = c.place_ty(locals, p); closing(c, t, &mut vec![], to) }
        Inst::Call(_, g, _) => { to.push(Node::Made(*g)); 0 }
        // Lo que diga su contrato: en un `unsafe mod` se cree lo que está escrito.
        Inst::CallC(_, f, _) => ANY & !c.foreign.get(*f as usize).map_or(0, |f| f.mask),
        Inst::CallExt(l, n, _) => outside(c, n, ty(l)),
        _ => 0,
    }
}
/// Lo que hace una función de la biblioteca escrita fuera de Nexo, que devuelve un `ret`.
pub fn outside(c: &Checker, n: &str, ret: T) -> u8 {
    if let Some(op) = crate::raw::op(n) { return if matches!(op, RawOp::Reserve | RawOp::Resize | RawOp::TryRoom | RawOp::Disown) { ALLOC } else { 0 }; }
    let any = |ps: &[&str]| ps.iter().any(|p| n.starts_with(p));
    let mut e = 0;
    // Lo que se pide al sistema se prepara aparte; lo que se escribe en un `edit String` es nuevo.
    if any(&["fs_", "file_", "dir_", "net_", "env_", "process_"]) && !matches!(n, "process_id" | "process_own") || matches!(n, "task_open" | "task_new" | "task_send" | "task_hire" | "task_alarm" | "text_append" | "list_append" | "list_room" | "text_room" | "text_add_bytes" | "bytes_append" | "console_take" | "console_take_bytes" | "cli_arg") { e |= ALLOC; }
    if c.threads && matches!(n, "task_next" | "task_wake" | "task_stop" | "task_end" | "task_settle" | "task_close") { e |= ALLOC; }
    if any(&["console_", "fs_", "file_", "dir_", "cli_", "time_", "mock_", "net_", "process_", "env_", "app_"]) { e |= IO; }
    if any(&["console_fill", "console_write", "console_flush", "fs_", "file_", "dir_", "net_", "process_", "mock_blocking", "task_send", "task_next", "task_settle"]) && !matches!(n, "process_id" | "process_own") { e |= BLOCK; }
    if matches!(c.types.get(ret), Ty::String | Ty::List(_) | Ty::Adt(..) | Ty::Gen(..)) || n.contains("read") { e |= ALLOC; }
    e
}
/// Al soltar el marco de una función `async`: lo que suelta el trabajo al que esperaba, si se sabe cuál es.
pub fn left_open(c: &mut Checker, locals: &[Local], p: &Place) -> Option<crate::ir::F> {
    let ([Proj::Field(i)], Ty::Gen(f, _)) = (p.proj.as_slice(), c.types.get(locals[p.base as usize].ty)) else { return None };
    let func = c.funcs[*f as usize].as_ref()?;
    let mut made = func.code.iter().filter_map(|x| match x { Inst::MakeFuture(l, g, ..) if *l == *i => Some(*g), _ if x.dst() == Some(*i) => Some(crate::ir::F::MAX), _ => None });
    let g = made.next()?;
    if made.any(|x| x != g) { return None; }
    c.funcs.get(g as usize)?.as_ref()?.task?.closer
}
/// Lo que puede pasar al cerrar un valor de tipo `t`.
pub fn closing(c: &mut Checker, t: T, seen: &mut Vec<T>, to: &mut Vec<Node>) -> u8 {
    if seen.contains(&t) { return 0; }
    seen.push(t);
    let inner = match c.types.get(t).clone() {
        // Lo escrito en un archivo puede no llegar al disco, o al otro lado de la red, hasta que se cierra.
        Ty::Resource("MockBlockingResource" | "RawFile") => return IO | BLOCK,
        Ty::Resource(_) => return IO,
        // Lo cierra una función de C.
        Ty::Adt(a, _) if let crate::ast::AdtBody::Handle(close) = &c.adts[a].decl.body => return if close.is_some() { ANY } else { 0 },
        // Cuando el programa ya está entero, cerrarlo es una llamada, y se cuenta allí.
        Ty::Dyn(_) if c.physical => return 0,
        Ty::Param(..) | Ty::Assoc { .. } | Ty::Dyn(_) => return if c.copyable(t) { 0 } else { ANY & !c.call_rest(t).drop },
        Ty::Future(_, _, Some(x)) => return ANY & !x.drop,
        // No se sabe hasta dónde llegó ni qué tiene abierto.
        Ty::Future(..) => return ANY,
        Ty::List(e) => vec![e],
        Ty::Adt(..) if c.is_slice(t) => return 0,
        Ty::Closure(i) => c.closures[i].caps.iter().filter(|x| x.1 == CapMode::Own).map(|x| x.2).collect(),
        Ty::Gen(g, _) => c.funcs.get(g as usize).and_then(Option::as_ref).map_or(vec![], |f| f.locals.iter().filter(|l| !l.is_ref).map(|l| l.ty).collect()),
        Ty::Adt(a, args) => {
            if let Some(f) = c.closer(t) { to.push(f); }
            (0..c.adts[a].parts.len()).flat_map(|v| c.parts(a, &args, v)).collect()
        }
        _ => return 0,
    };
    inner.into_iter().fold(0, |e, t| e | closing(c, t, seen, to))
}
/// Instrucciones que solo preparan el mensaje de un fallo: ahí ya no se promete nada.
pub fn doomed(c: &mut Checker, f: &Func) -> Vec<bool> {
    let mut target = vec![false; f.code.len() + 1];
    for i in &f.code { match i { Inst::Jump(t) => target[*t as usize] = true, Inst::Br(_, a, b) => { target[*a as usize] = true; target[*b as usize] = true; } _ => {} } }
    let mut quiet = |i: &Inst| match i {
        Inst::Const(..) | Inst::Concat(..) | Inst::Format(..) | Inst::Bin(..) | Inst::Cast(..) | Inst::Trunc(..) | Inst::Len(..) | Inst::Tag(..) | Inst::Ref(..) => true,
        Inst::Copy(l, _) => !deep(c, f.locals[*l as usize].ty),
        Inst::Drop(p) => p.proj.is_empty() && matches!(c.types.get(f.locals[p.base as usize].ty), Ty::String),
        _ => false,
    };
    let mut out = vec![false; f.code.len()];
    for (n, i) in f.code.iter().enumerate() {
        if !matches!(i, Inst::Fault(_)) { continue; }
        let mut k = n;
        out[k] = true;
        while k > 0 && !target[k] && quiet(&f.code[k - 1]) { k -= 1; out[k] = true; }
    }
    out
}
/// Los efectos que un cuerpo genérico tiene por sí mismo, sin contar lo que llama.
pub fn own_effects(c: &mut Checker, f: &Func, draft: &mut Draft) {
    let mut f = f.clone();
    crate::hooks::prune(c, &mut f);
    crate::frames::draft(c, &mut f);
    let dead = doomed(c, &f);
    for (k, i) in f.code.iter().enumerate() {
        if dead[k] { continue; }
        let mut to = vec![];
        let e = effects_of(c, &f.locals, i, &mut to);
        let at = Span { start: f.locs[k].start, end: f.locs[k].end };
        draft.writes |= writes(i);
        if let Inst::MakeFuture(_, _, _, None) = i { draft.frames.push((f.locs[k].file, at.start, at.end)); }
        draft.calls.extend(to.into_iter().filter(|n| !matches!(n, Node::Made(_))).map(|n| (n, at)));
        match subject(c, &f.locals, i) {
            Some(t) if e != 0 && (c.types.has_param(t) || c.has_dyn(t)) => {
                let n = c.tname(t);
                let why = match i {
                    Inst::Drop(_) if c.callable(t).is_some() => format!("suelta un `{n}`, y no se sabe qué hace al soltarse: pídelo en su cota con `drop(…)`, o recíbelo con `view`"),
                    Inst::Drop(_) => format!("cierra un `{n}`, y no se sabe qué hace al cerrarse: pide `Copy` en su cota, o recíbelo con `view`"),
                    Inst::Copy(..) => format!("copia un `{n}`, que puede reservar memoria"),
                    Inst::Format(..) | Inst::Print(_) => format!("muestra un `{n}` con el código de su tipo"),
                    _ => format!("compara un `{n}` con el código de su tipo"),
                };
                if matches!(i, Inst::Drop(_) | Inst::Copy(..)) { draft.by(t, false, e, at, why); } else { draft.unknown(e, at, why); }
            }
            _ => { draft.bits |= e; draft.sure |= e; }
        }
    }
    crate::cost::draft(c, &f, &dead, draft);
}
/// El valor cuyo tipo decide qué hace la instrucción.
pub fn subject(c: &mut Checker, locals: &[Local], i: &Inst) -> Option<T> {
    match i { Inst::Drop(p) | Inst::Format(_, p) | Inst::Print(p) | Inst::Eq(_, p, _) | Inst::Cmp(_, p, _) | Inst::Hash(_, p) => Some(c.place_ty(locals, p)), Inst::Copy(l, _) => Some(locals[*l as usize].ty), _ => None }
}
/// Lo que hacen las instrucciones desde `from`, dentro de una guarda.
pub fn guard(c: &mut Checker, locals: &[Local], code: &[Inst], locs: &[Loc], from: usize) -> (Option<(u8, Loc)>, Vec<(Node, Loc)>) {
    let (mut own, mut calls) = (None, vec![]);
    for (i, at) in code.iter().zip(locs).skip(from) {
        let mut to = vec![];
        let mut e = effects_of(c, locals, i, &mut to);
        // Con qué compara un `T` se mira al saber su tipo.
        let t = subject_ty(c, locals, i);
        if c.types.has_param(t) { e = 0; }
        if e != 0 && own.is_none() { own = Some((e, *at)); }
        calls.extend(to.into_iter().map(|g| (g, *at)));
    }
    (own, calls)
}
fn subject_ty(c: &mut Checker, locals: &[Local], i: &Inst) -> T {
    match i { Inst::Eq(_, p, _) | Inst::Cmp(_, p, _) | Inst::Hash(_, p) => c.place_ty(locals, p), Inst::Copy(l, _) => locals[*l as usize].ty, _ => UNIT }
}

pub struct Effects<'c> {
    c: &'c Checker,
    own: Vec<u8>,
    first: HashMap<(usize, u8), Loc>,
    calls: Vec<Vec<F>>,
    /// Lo que hace cada función, con lo que hacen las que llama.
    pub all: Vec<u8>,
    /// Lo mismo, de cada definición genérica.
    pub drafts: HashMap<Node, u8>,
    /// Dónde se prepara un trabajo cuyo marco se reserva.
    frames: std::collections::HashSet<(u32, u32, u32)>,
}

/// De `Checker::given[k]`: lo apuntado de su definición, qué razones de `why` no cuentan al saber qué closures son, y las que se llaman.
pub fn given(c: &Checker, k: usize) -> Option<(&Draft, std::collections::HashSet<usize>, Vec<(Node, Span)>)> {
    let (f, ts) = &c.given[k];
    let d = c.drafts.get(&Node::Fn(*f))?;
    let (mut gone, mut calls) = (std::collections::HashSet::new(), vec![]);
    for (n, (t, call)) in &d.open {
        let Ty::Param(o, i) = *c.types.get(*t) else { continue };
        let Some(Ty::Closure(x)) = ts.get(i as usize).filter(|_| o == c.fns[*f].owner).map(|t| c.types.get(*t)) else { continue };
        // Copiar o soltar una que solo lleva números no hace nada. De las demás no se sabe aquí.
        if *call { calls.push((Node::Closure(*x), d.why[*n].2)); } else if !c.closures[*x].caps.iter().all(|(_, m, t)| *m != CapMode::Own || c.types.scalar(*t)) { continue; }
        gone.insert(*n);
    }
    Some((d, gone, calls))
}

impl Effects<'_> {
    fn node(&self, n: Node) -> u8 {
        match n {
            Node::Bits(b) => b,
            Node::Frame(f, s, e) => if self.frames.contains(&(f, s, e)) { ALLOC } else { 0 },
            Node::Asked(f) => !mask(self.c.fns[f].decl.with.as_ref()) & ALL,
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
            Node::Given(k) => self.name(Node::Fn(self.c.given[k].0)),
            Node::Closure(_) => "una closure".into(),
            Node::Asked(f) => format!("`{}.{}`", self.c.traits[self.c.trait_of(f).unwrap()].name, self.c.fns[f].decl.name.name),
            Node::Bits(_) | Node::Needs(_) | Node::Frame(..) => "lo que recibe".into(),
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
            if let Node::Asked(_) = n { return format!("espera a {}, y ese trait no lo promete: escríbelo en su firma con `with`", self.name(n)); }
            if let Some(f) = concrete(n) {
                if let Some((_, why)) = self.c.dispatched(f) { return link(why); }
                if self.own[f as usize] & b != 0 {
                    let at = self.first[&(f as usize, b)];
                    let (file, text) = &self.c.files[at.file as usize];
                    let place = if at.end > 0 && !file.starts_with("std/") { format!(" en {file}:{}", crate::diag::position(text, at.start).0) } else { String::new() };
                    if let Some(x) = self.c.funcs[f as usize].as_ref().and_then(|f| vague(self.c, f, at)) { return link(&format!("{x}{place}")); }
                    if b == BLOCK && self.c.funcs[f as usize].as_ref().is_some_and(|f| f.code.iter().zip(&f.locs).any(|(i, l)| *l == at && writes(i))) { return link(&written(&place)); }
                    let unshares = b == ALLOC && self.c.funcs[f as usize].as_ref().is_some_and(|f| f.code.iter().zip(&f.locs).any(|(i, l)| *l == at && matches!(i, Inst::Unique(_))));
                    // El marco de un trabajo que no se queda donde se prepara: `frames.rs`.
                    let frame = self.c.funcs[f as usize].as_ref().filter(|_| b == ALLOC).and_then(|f| f.code.iter().zip(&f.locs).find_map(|(i, l)| if let (Inst::MakeFuture(_, g, _, None), true) = (i, *l == at) { Some(*g) } else { None }));
                    if let Some(g) = frame { return link(&format!("{FRAMES} {}{place}", self.name(Node::Made(g)))); }
                    return link(&format!("{}{place}", if unshares { UNSHARES } else { does(b) }));
                }
                for g in &self.calls[f as usize] { if self.all[*g as usize] & b != 0 {
                    if let Some((_, why)) = self.c.dispatched(*g) { return link(why); }
                    queue.push_back((Node::Made(*g), link(&format!("llama a {}", self.name(Node::Made(*g)))))); } }
            } else if let Node::Given(k) = n {
                let Some((d, gone, more)) = given(self.c, k) else { continue };
                if let Some((_, w)) = d.why.iter().enumerate().find(|(i, w)| w.0 & b != 0 && !gone.contains(i)) { return link(&w.1); }
                if d.sure & b != 0 { return link(&if b == BLOCK && d.writes { written("") } else { does(b).into() }); }
                for (g, _) in d.calls.iter().chain(&more) { if self.node(*g) & b != 0 { queue.push_back((*g, link(&format!("llama a {}", self.name(*g))))); } }
            } else if let Some(d) = self.c.drafts.get(&n) {
                if let Some(w) = d.why.iter().find(|w| w.0 & b != 0) { return link(&w.1); }
                if d.bits & b != 0 { return link(&if b == BLOCK && d.writes { written("") } else { does(b).into() }); }
                for (g, _) in &d.calls { if self.node(*g) & b != 0 { queue.push_back((*g, link(&format!("llama a {}", self.name(*g))))); } }
            }
        }
        does(b).into()
    }
}

/// Escribe en la consola: en una tubería llena, espera a que alguien la lea.
fn writes(i: &Inst) -> bool { matches!(i, Inst::Print(_)) || matches!(i, Inst::CallExt(_, n, _) if n.starts_with("console_write") || n == "console_flush") }
fn written(place: &str) -> String { format!("escribe en la consola{place}, y eso puede esperar a quien la lee") }

/// Lo que hay en ese sitio, si es un trabajo recibido: sin contrato no se sabe qué hace, y con él, puede hacer lo que no prometa.
fn vague(c: &Checker, f: &Func, at: Loc) -> Option<String> {
    f.code.iter().zip(&f.locs).filter(|x| *x.1 == at).find_map(|(i, _)| match i {
        Inst::Runs(None, ..) => Some(HIRED.to_owned()),
        Inst::Drop(p) if p.proj.is_empty() && matches!(c.types.get(f.locals[p.base as usize].ty), Ty::Future(..)) => Some(LEFT.to_owned()),
        _ => None,
    })
}
pub const HIRED: &str = "hace un trabajo recibido, y su tipo no lo promete: pídelo con `resume(…)` en `(Future<…> with {…})`";
pub const LEFT: &str = "suelta un trabajo recibido, y su tipo no lo promete: pídelo con `drop(…)` en `(Future<…> with {…})`";

/// Lo que hace cada función del programa, también por medio de las que llama.
pub fn measure(c: &mut Checker) -> Effects<'_> {
    let (mut own, mut calls, mut first, mut frames) = (vec![], vec![], HashMap::new(), std::collections::HashSet::new());
    // Una constante se calcula al compilar: usarla solo cuesta montar otra vez su valor.
    let fixed: Vec<Option<bool>> = { let mut v = vec![None; c.funcs.len()]; for k in 0..c.consts.len() { if let Some(f) = c.consts[k].func { v[f as usize] = Some(builds(c, c.consts[k].decl_ty)); } } v };
    for k in 0..c.funcs.len() {
        let (mut e, mut to) = (0, vec![]);
        if let Some(f) = c.funcs[k].clone() {
            let dead = doomed(c, &f);
            for (n, i) in f.code.iter().enumerate() {
                if dead[n] { continue; }
                if let Inst::MakeFuture(_, _, _, None) = i { let l = f.locs[n]; frames.insert((l.file, l.start, l.end)); }
                let x = effects_of(c, &f.locals, i, &mut to);
                for b in EACH { if x & b != 0 { first.entry((k, b)).or_insert(f.locs[n]); } }
                e |= x;
            }
            // De un `dyn` se cuenta lo que promete, no lo que hacen los tipos que lleva hoy.
            if let Some((bits, _)) = c.dispatched(k as F) {
                (e, to) = (bits, vec![]);
                for b in EACH { first.insert((k, b), Loc::default()); }
            }
            if let Some(heap) = fixed[k] { e = e & (IO | BLOCK) | if heap { ALLOC } else { 0 }; first.insert((k, ALLOC), f.locs[0]); }
        }
        own.push(e);
        calls.push(to.into_iter().filter_map(|n| if let Node::Made(f) = n { Some(f) } else { None }).collect::<Vec<_>>());
    }
    let c = &*c;
    frames.extend(c.drafts.values().flat_map(|d| &d.frames));
    let mut all = own.clone();
    loop {
        let mut changed = false;
        for i in 0..all.len() {
            let e = calls[i].iter().fold(all[i], |e, g| e | all.get(*g as usize).copied().unwrap_or(0) & if fixed[i].is_some() { IO | BLOCK } else { u8::MAX });
            changed |= e != all[i];
            all[i] = e;
        }
        if !changed { break; }
    }
    let mut parts: Vec<(Node, u8, Vec<Node>)> = c.drafts.iter().map(|(n, d)| (*n, d.bits, d.calls.iter().map(|g| g.0).collect())).collect();
    for k in 0..c.given.len() {
        let Some((d, gone, more)) = given(c, k) else { continue };
        let own = d.why.iter().enumerate().filter(|(i, _)| !gone.contains(i)).fold(d.sure, |e, (_, w)| e | w.0);
        parts.push((Node::Given(k), own, d.calls.iter().chain(&more).map(|g| g.0).collect()));
    }
    let mut fx = Effects { c, own, first, calls, all, drafts: parts.iter().map(|(n, e, _)| (*n, *e)).collect(), frames };
    loop {
        let next: HashMap<Node, u8> = parts.iter().map(|(n, _, calls)| (*n, calls.iter().fold(fx.drafts[n], |e, g| e | fx.node(*g)))).collect();
        if next == fx.drafts { return fx; }
        fx.drafts = next;
    }
}

/// Cada efecto de `who`, y de dónde sale.
pub fn explain(c: &mut Checker, who: Node) -> Vec<(u8, String)> {
    let fx = measure(c);
    EACH.into_iter().filter(|b| fx.node(who) & b != 0).map(|b| (b, fx.why(who, b))).collect()
}

/// Los efectos de cada una.
pub fn done_by(c: &mut Checker, all: &[Node]) -> Vec<u8> { let fx = measure(c); all.iter().map(|n| fx.node(*n)).collect() }

/// Lo que cumple hoy cada función, por su módulo y el principio de su nombre, como se escribe detrás de `with`.
pub fn kept(c: &mut Checker) -> HashMap<(usize, u32), String> {
    let fx = measure(c);
    (0..fx.c.fns.len()).filter_map(|f| {
        let i = &fx.c.fns[f];
        let bits = match &i.decl.external {
            // De una de C solo se sabe lo que se escriba.
            Some(_) if fx.c.modules[i.module].foreign => return None,
            Some(n) => outside(fx.c, n, i.sig.ret),
            None => fx.node(Node::Fn(f)),
        };
        Some(((i.module, i.decl.name.span.start), words(bits)))
    }).collect()
}
/// El contrato de quien solo puede hacer `bits`, como se escribe.
pub fn words(bits: u8) -> String {
    let free = |b: u8| bits & b == 0;
    let mut out = vec![];
    if free(ALLOC | REGION) { out.push("no_alloc"); } else if free(ALLOC) { out.push("no_heap_alloc"); }
    for (b, n) in [(BLOCK, "no_block"), (SUSPEND, "no_suspend"), (IO, "no_io")] { if free(b) { out.push(n); } }
    if out.is_empty() { "unrestricted".into() } else { out.join(", ") }
}

/// Un sitio del código que reserva memoria.
#[derive(PartialEq, Eq)]
pub struct Site { pub what: &'static str, pub place: String, pub again: bool }

/// Los sitios que pueden reservar al ejecutar `start`, en el orden en que se encuentran.
pub fn reserves(c: &mut Checker, start: F) -> Vec<Site> {
    let mut out: Vec<Site> = vec![];
    let mut work = std::collections::VecDeque::from([(start, false)]);
    let mut seen: HashMap<F, bool> = HashMap::new();
    while let Some((k, mut again)) = work.pop_front() {
        match seen.get(&k) { Some(true) => continue, Some(false) if !again => continue, _ => {} }
        seen.insert(k, again);
        let Some(f) = c.funcs[k as usize].clone() else { continue };
        let dead = doomed(c, &f);
        again |= f.code.iter().any(|i| matches!(i, Inst::Call(_, g, _) if *g == k));
        let loops: Vec<(usize, usize)> = f.code.iter().enumerate().filter_map(|(n, i)| if let Inst::Jump(t) = i && *t as usize <= n { Some((*t as usize, n)) } else { None }).collect();
        for (n, i) in f.code.iter().enumerate() {
            if dead[n] { continue; }
            let again = again || loops.iter().any(|(a, b)| (*a..=*b).contains(&n));
            let mut to = vec![];
            if effects_of(c, &f.locals, i, &mut to) & ALLOC != 0 {
                let what = match i {
                    Inst::Concat(..) => "une textos",
                    Inst::Format(..) => "pasa un valor a texto",
                    Inst::OpenRegion(..) => "abre una región",
                    Inst::Push(..) | Inst::Extend(..) | Inst::Room(..) => "amplía una lista",
                    Inst::MakeList(..) => "crea una lista",
                    Inst::Copy(..) => "copia una lista",
                    Inst::MakeGen(..) => "crea un generador",
                    Inst::MakeFuture(..) => "guarda una llamada `async`",
                    Inst::MakeStruct(..) => "pone un valor en memoria compartida",
                    Inst::Unique(..) => "copia lo compartido para cambiarlo",
                    _ => "crea un texto o una lista",
                };
                let (file, text) = &c.files[f.locs[n].file as usize];
                let place = if file.starts_with("std/") || f.locs[n].end == 0 { format!("dentro de `{}`", f.name) } else { format!("en {file}:{}", crate::diag::position(text, f.locs[n].start).0) };
                match out.iter_mut().find(|s| s.what == what && s.place == place) { Some(s) => s.again |= again, None => out.push(Site { what, place, again }) }
            }
            for g in to {
                match g {
                    Node::Made(g) => work.push_back((g, again)),
                    Node::Fn(g) => if let Some(g) = c.instances.get(&(g, vec![])) { work.push_back((*g, again)); },
                    _ => {}
                }
            }
        }
    }
    out
}

pub const FRAMES: &str = "reserva el marco de";
pub const UNSHARES: &str = "abre con `PrepareUnique` algo compartido, que copia si lo tiene alguien más";

pub fn check_effects(c: &mut Checker) -> Vec<Diag> {
    if c.promises.is_empty() { return vec![]; }
    let fx = measure(c);
    let c = fx.c;
    let mut out: Vec<Diag> = vec![];
    let made: HashMap<F, usize> = c.instances.iter().filter(|x| !x.0.1.is_empty()).map(|((f, _), i)| (*i, *f)).collect();
    // Una genérica que cumple con lo que piden sus cotas solo puede fallar porque alguien le dio lo que no las cumple.
    let blameless = |p: &Promise| matches!(p.who, Node::Made(i) if made.get(&i).is_some_and(|f| fx.drafts.contains_key(&Node::Fn(*f)) && fx.node(Node::Fn(*f)) & p.mask == 0));
    let given = c.promises.iter().any(|p| matches!(p.at, At::Span(..) | At::Op(..) | At::Work { inner: false, .. }) && fx.node(p.who) & p.mask != 0);
    for p in &c.promises {
        if given && (matches!(p.at, At::With(..)) && blameless(p) || matches!(p.at, At::Work { inner: true, .. })) { continue; }
        // Sin regiones en el programa, nadie puede ocupar sitio en una.
        let bad = fx.node(p.who) & p.mask & if c.special.region.is_none() { !REGION } else { u8::MAX };
        if bad == 0 { continue; }
        let first = [IO, BLOCK, SUSPEND, ALLOC, REGION].into_iter().find(|b| bad & b != 0).unwrap();
        let code = |b: u8| match b { ALLOC | REGION => "NX-E0412", BLOCK => "NX-E0413", SUSPEND => "NX-E0414", _ => "NX-E0415" };
        let word = |b: u8| match b { ALLOC | REGION => "no_alloc", BLOCK => "no_block", SUSPEND => "no_suspend", _ => "no_io" };
        match &p.at {
            At::With(m, w) => for n in &w.items {
                let Some(b) = EACH.into_iter().find(|b| bad & bit(&n.name) & b != 0) else { continue };
                let code = if n.name == "no_heap_alloc" { "NX-E0416" } else { code(b) };
                out.push(*c.diag(*m, n.span, code, format!("se promete `{}` y {}", n.name, fx.why(p.who, b))).help(if fx.why(p.who, b).contains(FRAMES) { "prepararlo no reserva si se espera o se suelta en la misma función; sí si se devuelve, se guarda dentro de otra cosa, se llama a sí mismo o pasa de 64 KB".into() } else if fx.why(p.who, b).contains(UNSHARES) { "usa `TryEdit`, que lo cambia solo si nadie más lo tiene y si no lo dice".into() } else { format!("quita `{}`, o evita esa parte", n.name) }));
            },
            At::Span(file, s) => out.push(*Diag::new(*file, s.start, s.end, code(first), format!("aquí se exige `{}` y {}", word(first), fx.why(p.who, first))).help(format!("evita esa parte, o quita `{}` de donde se exige", word(first)))),
            At::Op(file, s, op) => out.push(*Diag::new(*file, s.start, s.end, code(first), format!("aquí se exige `{op}({})`, y {} esta función {}", word(first), match *op { "create" => "crear", "copy" => "copiar", _ => "soltar" }, fx.why(p.who, first))).help(match *op {
                "create" => "captura con `move` o `view` en vez de `copy`, o quita lo que exige la cota".to_owned(),
                "copy" => "no captures listas, o quita lo que exige la cota".into(),
                _ => "no captures lo que hace algo al cerrarse, o quita lo que exige la cota".into(),
            })),
            At::Work { file, at, op, why, .. } => {
                let does = match *op { "create" => "prepararlo", "resume" => "hacerlo", "cancel" => "cancelarlo", _ => "soltarlo" };
                let why = match why { Some(w) => w.clone(), None if *op == "create" => "su marco se reserva aquí".into(), None => fx.why(p.who, first) };
                out.push(*Diag::new(*file, at.start, at.end, code(first), format!("aquí se espera un trabajo con `{op}({})`, y {does} no lo cumple: {why}", word(first))).help(match *op {
                    "create" => "prepararlo no reserva si se espera o se suelta en la misma función, o en otra que no se lo lleve; si se devuelve o se guarda, quita `no_alloc` de `create`".into(),
                    _ => format!("evita esa parte, o quita `{}` de `{op}` en el tipo que se espera", word(first)),
                }));
            }
            At::Const(file, s) => out.push(*Diag::new(*file, s.start, s.end, "NX-E1316", format!("esto se calcula al compilar y {}", fx.why(p.who, first))).help("una constante solo puede calcular: ni escribe, ni lee, ni abre nada")),
            // Con otro tipo dentro ya se dijo.
            At::Storage(file, s, _) if out.iter().any(|d| (d.file, d.start, d.code) == (*file, s.start, "NX-E1603")) => {}
            At::Storage(file, s, says) => out.push(*Diag::new(*file, s.start, s.end, "NX-E1603", format!("{says}, y {}", fx.why(p.who, first)))),
            At::Guard(at) => out.push(*Diag::new(at.file, at.start, at.end, "NX-E1305", format!("la condición de un caso solo mira, y {}", fx.why(p.who, first))).help("calcula el valor antes del `match`, o hazlo dentro del caso")),
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| seen.insert((d.file, d.start, d.end, d.code)));
    out.sort_by_key(|d| (d.file, d.start));
    out
}
/// ¿Copiarlo reserva memoria? Un String comparte la suya.
pub fn deep(c: &mut Checker, t: T) -> bool { reaches(c, t, false) }
/// ¿Hay que reservar para montar un valor así desde cero? Copiar lo compartido no reserva; crearlo, sí.
pub fn builds(c: &mut Checker, t: T) -> bool { reaches(c, t, true) }
fn reaches(c: &mut Checker, t: T, new: bool) -> bool {
    fn go(c: &mut Checker, t: T, new: bool, seen: &mut Vec<T>) -> bool {
        if seen.contains(&t) { return false; }
        seen.push(t);
        match c.types.get(t).clone() {
            Ty::List(_) => true,
            Ty::Param(..) | Ty::Assoc { .. } | Ty::Dyn(_) => c.call_rest(t).copy & ALLOC == 0,
            Ty::Adt(a, _) if Some(a) == c.special.shared => new,
            // Lo que haga su función al copiarlo, que puede ser reservar.
            Ty::Adt(a, _) if c.adts[a].storage.is_some() => true,
            Ty::Adt(..) if c.is_slice(t) => false,
            Ty::Adt(a, args) => (0..c.adts[a].parts.len()).any(|v| c.parts(a, &args, v).into_iter().any(|p| go(c, p, new, seen))),
            Ty::Closure(i) => c.closures[i].caps.clone().into_iter().any(|(_, m, t)| m == CapMode::Own && go(c, t, new, seen)),
            _ => false,
        }
    }
    go(c, t, new, &mut vec![])
}
