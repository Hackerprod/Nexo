//! `nexo check --costs`: en qué sitios de cada función se puede reservar memoria, y qué se sabe de
//! cada uno. Todo sale de la IR ya terminada, la misma que se ejecuta.
//!
//! No se mezcla lo que se sabe con lo que se supone (roadmap, P06):
//!
//! * **verificado**: cada vez que se pasa por ahí, reserva; o, si no aparece ningún sitio, no
//!   reserva nunca. `tests/costes.rs` lo comprueba contando las reservas de verdad.
//! * **estimado**: puede reservar o no, según los datos.
//! * **desconocido**: lo decide un tipo que aún no se sabe, o código de C que no se ve.
use crate::ast::Span;
use crate::check::{Checker, Rejected};
use crate::diag::{Diag, json_list, position, quote};
use crate::ir::*;
use crate::own::{self, ALLOC, BLOCK, Draft, IO, Node, REGION, SUSPEND, does};
use crate::types::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sure { Verified, Estimated, Unknown }
impl Sure { fn name(self) -> &'static str { match self { Self::Verified => "verified", Self::Estimated => "estimated", Self::Unknown => "unknown" } } }

/// Lo que reserva, por sí misma, una instrucción.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    /// Nombre fijo, para quien lea el JSON.
    pub kind: &'static str,
    /// «une textos» y «unir textos».
    says: String,
    may: String,
    pub sure: Sure,
    /// Cuántas reservas como mucho, si se sabe.
    pub most: Option<u32>,
}

/// Lo que hace una instrucción con efectos `e` (`own::effects_of`), si es reservar.
pub fn cause(c: &mut Checker, locals: &[Local], i: &Inst, e: u8) -> Option<Cause> {
    if e & (ALLOC | REGION) == 0 { return None; }
    let is = |kind, says: &str, may: &str, sure, most| Some(Cause { kind, says: says.into(), may: may.into(), sure, most });
    use Sure::*;
    match i {
        _ if e & ALLOC == 0 => match i {
            Inst::MakeRegional(..) => is("region_list", "crea una lista en una región", "crear una lista en una región", Estimated, Some(0)),
            _ => is("region_space", "ocupa sitio en una región", "ocupar sitio en una región", Estimated, Some(0)),
        },
        Inst::Concat(..) => is("concat", "une textos en uno nuevo", "unir textos en uno nuevo", Estimated, Some(1)),
        // El búfer empieza con 64 bytes, y un texto de hasta 23 va dentro del valor: un entero no reserva.
        Inst::Format(_, p) => { let t = c.place_ty(locals, p); let small = c.types.scalar(t); is("format", "pasa un valor a texto", "pasar un valor a texto", if small { Estimated } else { Verified }, small.then_some(1)) }
        Inst::OpenRegion(..) => is("open_region", "abre una región", "abrir una región", Verified, Some(1)),
        Inst::Push(..) | Inst::Room(..) | Inst::Raw(_, crate::ir::RawOp::TryRoom, ..) => is("grow_list", "amplía una lista", "ampliar una lista", Estimated, Some(1)),
        Inst::Raw(..) => is("block", "pide un bloque de memoria", "pedir un bloque de memoria", Estimated, Some(1)),
        Inst::Extend(p, _) => {
            // Si copiar un elemento no reserva, es ampliar una vez.
            let t = c.place_ty(locals, p);
            let flat = c.items(t).is_some_and(|x| !own::deep(c, x));
            is("grow_list", "amplía una lista", "ampliar una lista", Estimated, flat.then_some(1))
        }
        Inst::MakeList(..) => is("new_list", "crea una lista", "crear una lista", Verified, Some(1)),
        Inst::MakeStruct(..) => is("new_shared", "pone un valor en memoria compartida", "poner un valor en memoria compartida", Verified, Some(1)),
        Inst::Unique(p) => {
            let t = c.place_ty(locals, p);
            let flat = matches!(c.types.get(t).clone(), Ty::Adt(_, x) if !own::deep(c, x[0]));
            is("unshare", "copia lo compartido si lo tiene alguien más", "copiar lo compartido si lo tiene alguien más", Estimated, flat.then_some(1))
        }
        Inst::MakeGen(..) => is("new_generator", "crea un generador", "crear un generador", Verified, Some(1)),
        Inst::MakeFuture(_, _, _, None) => is("new_future", "guarda una llamada `async` para hacerla después", "guardar una llamada `async` para hacerla después", Verified, Some(1)),
        Inst::Copy(l, _) => {
            // Copiar una lista de valores sueltos es un solo bloque.
            let flat = matches!(c.types.get(locals[*l as usize].ty).clone(), Ty::List(x) if !own::deep(c, x));
            is("copy_list", "copia una lista", "copiar una lista", Estimated, flat.then_some(1))
        }
        Inst::CallExt(l, n, _) => match c.types.get(locals[*l as usize].ty) {
            _ if ["fs_", "net_", "env_", "process_"].iter().any(|x| n.starts_with(x)) => is("system", "prepara una petición al sistema", "preparar una petición al sistema", Estimated, None),
            _ if n.starts_with("task_") => is("task", "apunta una tarea en el reparto", "apuntar una tarea en el reparto", Estimated, None),
            Ty::List(_) => is("library_list", "crea una lista", "crear una lista", Estimated, None),
            _ => is("library_text", "crea un texto", "crear un texto", Estimated, None),
        },
        Inst::CallC(..) => is("foreign", "llama a una función de C, y no se sabe qué hace", "", Unknown, None),
        Inst::Runs(..) => is("unknown_async", "hace un `Future` recibido, y no se sabe qué hace", "", Unknown, None),
        Inst::Drop(p) if { let t = c.place_ty(locals, p); matches!(c.types.get(t), Ty::Future(..)) } && crate::own::left_open(c, locals, p).is_none() => is("unknown_async", "suelta un `Future` a medias, y no se sabe qué cierra", "", Unknown, None),
        Inst::Drop(_) => is("foreign", "cierra algo de una librería de C, y no se sabe qué hace", "", Unknown, None),
        _ => is("other", does(ALLOC), "reservar memoria", Estimated, None),
    }
}

/// Usar una constante con listas las vuelve a crear, también con su valor ya calculado.
fn constant() -> Cause { Cause { kind: "constant", says: "crea el valor de una constante".into(), may: "crear el valor de una constante".into(), sure: Sure::Estimated, most: None } }

/// Un sitio de una función donde se reserva, o desde donde se llega a uno.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub at: Loc,
    /// A quién se llama hasta llegar: `Cargar`, `List<I64>.Sort`…
    pub calls: Vec<String>,
    pub cause: Cause,
    /// El sitio que reserva, si no es este ni está en la biblioteca.
    pub origin: Option<Loc>,
    /// Qué se sabe de este sitio, contando el camino.
    pub sure: Sure,
    /// Puede pasar muchas veces en una sola llamada.
    pub repeats: bool,
}

/// Lo que se sabe de una función del programa.
#[derive(Clone, Debug)]
pub struct Cost {
    pub name: String,
    pub at: Loc,
    pub points: Vec<Point>,
    /// Los contratos que podría llevar: se ha comprobado que los cumple.
    pub keeps: Vec<&'static str>,
    /// Los que ya lleva.
    pub promised: Vec<String>,
    /// Reservas por llamada, como mucho. `None`: no se sabe, o no tiene límite.
    pub most: Option<u32>,
    /// Reserva siempre que termina sin fallar.
    pub always: bool,
    /// De una función genérica: con qué tipos se usa y si reserva con ellos.
    pub uses: Vec<(String, bool)>,
}

/// Lo que se espera de una instrucción al ejecutarla: sirve para comprobar el análisis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark { Any, Never, Always, AtMost(u32) }

pub struct Report { pub costs: Vec<Cost>, pub marks: Vec<Vec<Mark>> }

/// Una instrucción que reserva o llama a quien reserva.
struct Step { n: usize, own: Option<Cause>, to: Vec<F>, again: bool }
struct Body { steps: Vec<Step>, dead: Vec<bool> }

struct Model<'c> { c: &'c mut Checker, bodies: Vec<Option<Body>>, all: Vec<u8>, always: Vec<bool>, most: Vec<Option<u32>> }

/// Las instrucciones de un bucle: las que hay entre un salto atrás y su destino.
fn loops(f: &Func) -> Vec<bool> {
    let mut out = vec![false; f.code.len()];
    let mut back = |from: usize, to: u32| if to as usize <= from { out[to as usize..=from].fill(true); };
    for (n, i) in f.code.iter().enumerate() { match i { Inst::Jump(t) => back(n, *t), Inst::Br(_, a, b) => { back(n, *a); back(n, *b); } _ => {} } }
    out
}

/// Lo que se apunta de un cuerpo genérico mientras se comprueba, para contarlo después.
pub fn draft(c: &mut Checker, f: &Func, dead: &[bool], draft: &mut Draft) {
    let again = loops(f);
    // Aquí un método de un trait se llama con un número que no es el suyo: por eso se mira el tipo.
    let fixed: Vec<(F, T)> = (0..c.consts.len()).filter_map(|k| { let t = c.consts[k].decl_ty; Some((c.consts[k].func.filter(|_| own::builds(c, t))?, t)) }).collect();
    for (n, i) in f.code.iter().enumerate() {
        if dead[n] { continue; }
        let at = Span { start: f.locs[n].start, end: f.locs[n].end };
        if again[n] { draft.again.insert((at.start, at.end)); }
        let e = own::effects_of(c, &f.locals, i, &mut vec![]);
        let open = own::subject(c, &f.locals, i).is_some_and(|t| c.types.has_param(t));
        // Lo que depende de un tipo ya está en `draft.why`, con su frase.
        let own = if matches!(i, Inst::Call(l, g, a) if a.is_empty() && fixed.contains(&(*g, f.locals[*l as usize].ty))) { Some(constant()) } else { cause(c, &f.locals, i, e) };
        if !open && let Some(x) = own { draft.points.push((at, x)); }
    }
}

impl Model<'_> {
    fn new(c: &mut Checker) -> Model<'_> {
        let fx = own::measure(c);
        let all = fx.all.clone();
        let mut bodies = vec![];
        let fixed: HashSet<F> = c.consts.iter().filter_map(|k| k.func).collect();
        for k in 0..c.funcs.len() {
            let Some(f) = c.funcs[k].clone() else { bodies.push(None); continue };
            if fixed.contains(&(k as F)) {
                let steps = if all[k] & ALLOC == 0 { vec![] } else { vec![Step { n: 0, own: Some(constant()), to: vec![], again: false }] };
                bodies.push(Some(Body { steps, dead: vec![true; f.code.len()] }));
                continue;
            }
            // Lo que haga un `dyn` lo dice su trait, no los tipos que lleva en este programa.
            if let Some((bits, why)) = c.dispatched(k as F) {
                let kind = if bits & ALLOC != 0 { "dynamic" } else { "region_dynamic" };
                let own = Cause { kind, says: why.into(), may: String::new(), sure: Sure::Unknown, most: if bits & ALLOC != 0 { None } else { Some(0) } };
                let steps = if bits & (ALLOC | REGION) == 0 { vec![] } else { vec![Step { n: 0, own: Some(own), to: vec![], again: false }] };
                bodies.push(Some(Body { steps, dead: vec![true; f.code.len()] }));
                continue;
            }
            let (dead, again) = (own::doomed(c, &f), loops(&f));
            let mut steps = vec![];
            for (n, i) in f.code.iter().enumerate() {
                if dead[n] { continue; }
                let mut to = vec![];
                let e = own::effects_of(c, &f.locals, i, &mut to);
                let own = cause(c, &f.locals, i, e);
                let to: Vec<F> = to.into_iter().filter_map(|t| match t { Node::Made(g) => Some(g), Node::Fn(g) => c.instances.get(&(g, vec![])).copied(), _ => None })
                    .filter(|g| all.get(*g as usize).is_some_and(|e| e & (ALLOC | REGION) != 0)).collect();
                if own.is_some() || !to.is_empty() { steps.push(Step { n, own, to, again: again[n] }); }
            }
            bodies.push(Some(Body { steps, dead }));
        }
        let n = bodies.len();
        let mut m = Model { c, bodies, all, always: vec![false; n], most: vec![Some(0); n] };
        m.find_always();
        m.find_most();
        m
    }
    /// ¿Reserva esta instrucción cada vez que se ejecuta?
    fn certain(&self, k: usize, s: &Step) -> bool {
        let Some(f) = &self.c.funcs[k] else { return false };
        s.own.as_ref().is_some_and(|c| c.sure == Sure::Verified && c.most != Some(0)) || matches!(f.code[s.n], Inst::Call(_, g, _) if self.always[g as usize])
    }
    /// Una función reserva siempre si todos los caminos hasta un `return` pasan por un sitio que
    /// reserva siempre. Se empieza por «ninguna»: así una recursión no se da la razón a sí misma.
    fn find_always(&mut self) {
        loop {
            let mut changed = false;
            for k in 0..self.bodies.len() {
                if self.always[k] || self.all[k] & ALLOC == 0 { continue; }
                let (Some(f), Some(b)) = (&self.c.funcs[k], &self.bodies[k]) else { continue };
                if f.generator.is_some() { continue; }
                let sure: HashSet<usize> = b.steps.iter().filter(|s| self.certain(k, s)).map(|s| s.n).collect();
                if sure.is_empty() { continue; }
                let (mut seen, mut work, mut free, mut returns) = (vec![false; f.code.len() + 1], vec![0usize], false, false);
                // Los caminos que no pasan por ninguno de esos sitios.
                while let Some(n) = work.pop() {
                    if n >= f.code.len() || std::mem::replace(&mut seen[n], true) || sure.contains(&n) { continue; }
                    match &f.code[n] {
                        Inst::Ret(_) => free = true,
                        Inst::Fault(_) => {}
                        Inst::Jump(t) => work.push(*t as usize),
                        Inst::Br(_, a, b) => work.extend([*a as usize, *b as usize]),
                        _ => work.push(n + 1),
                    }
                }
                for i in &f.code { returns |= matches!(i, Inst::Ret(_)); }
                if !free && returns { self.always[k] = true; changed = true; }
            }
            if !changed { return; }
        }
    }
    /// Cuántas reservas hace como mucho una llamada. Cada instrucción fuera de un bucle pasa una vez.
    fn find_most(&mut self) {
        // Quien puede llegar a llamarse a sí mismo no tiene límite.
        const OPEN: u8 = 1;
        const DONE: u8 = 2;
        fn go(m: &mut Model, k: usize, state: &mut [u8]) -> Option<u32> {
            match state[k] { DONE => return m.most[k], OPEN => return None, _ => {} }
            state[k] = OPEN;
            let steps: Vec<_> = m.bodies[k].as_ref().map_or(vec![], |b| b.steps.iter().map(|s| (s.own.as_ref().map(|c| c.most), s.to.clone(), s.again)).collect());
            let gen_fn = m.c.funcs[k].as_ref().is_some_and(|f| f.generator.is_some());
            let mut total = Some(0u32);
            for (own, to, again) in steps {
                let mut here = own.unwrap_or(Some(0));
                for g in to { let n = go(m, g as usize, state); here = here.and_then(|h| h.checked_add(n?)); }
                if again && here != Some(0) { here = None; }
                total = total.and_then(|t| t.checked_add(here?));
            }
            if gen_fn && total != Some(0) { total = None; }
            // Lo encontrado a mitad de un ciclo no vale para quien se está mirando.
            state[k] = DONE;
            m.most[k] = total;
            total
        }
        let mut state = vec![0u8; self.bodies.len()];
        for k in 0..self.bodies.len() { go(self, k, &mut state); }
    }

    /// El camino más corto desde `f` hasta un sitio que reserva: antes, uno por el que pase siempre;
    /// y uno que no se conoce, solo si no hay otro.
    fn trace(&self, f: F, region_only: bool) -> Option<(Vec<String>, Cause, Loc, bool)> {
        let want = if region_only { REGION } else { ALLOC };
        for need in [Sure::Verified, Sure::Estimated, Sure::Unknown] {
            if need == Sure::Verified && !self.always[f as usize] { continue; }
            let mut queue = VecDeque::from([(f, vec![], false)]);
            let mut seen = HashSet::from([f]);
            while let Some((k, calls, again)) = queue.pop_front() {
                let (Some(func), Some(b)) = (&self.c.funcs[k as usize], &self.bodies[k as usize]) else { continue };
                let calls: Vec<String> = calls.iter().cloned().chain(Some(self.name(k)).filter(|n| self.c.dispatched(k).is_none() && calls.last() != Some(n))).collect();
                let steps = || b.steps.iter().filter(|s| need != Sure::Verified || self.certain(k as usize, s));
                if let Some(s) = steps().filter(|s| s.own.as_ref().is_some_and(|c| c.kind.starts_with("region_") == region_only && c.sure <= need)).min_by_key(|s| s.own.as_ref().map(|c| c.sure)) {
                    return Some((calls, s.own.clone().unwrap(), func.locs[s.n], again || s.again));
                }
                for s in steps() { for g in &s.to { if self.all[*g as usize] & want != 0 && seen.insert(*g) { queue.push_back((*g, calls.clone(), again || s.again)); } } }
            }
        }
        None
    }
    /// La función ya hecha que llama un cuerpo genérico, si no depende de sus tipos.
    fn concrete(&self, n: &Node) -> Option<F> {
        match n {
            Node::Made(g) => Some(*g),
            Node::Fn(g) if !self.c.drafts.contains_key(n) => self.c.instances.get(&(*g, vec![])).copied(),
            Node::Closure(i) if (self.c.closures[*i].func as usize) < self.all.len() => Some(self.c.closures[*i].func),
            _ => None,
        }
    }
    /// Lo que podría reservar un método de un trait del que no se sabe el tipo.
    fn asked(&self, n: &Node) -> Option<Cause> {
        let Node::Asked(f) = n else { return None };
        let (tr, d) = (self.c.trait_of(*f)?, &self.c.fns[*f].decl);
        if own::mask(d.with.as_ref()) & ALLOC != 0 { return None; }
        Some(Cause { kind: "depends_on_type", says: format!("espera a `{}.{}`, y ese trait no lo promete: escríbelo en su firma con `with`", self.c.traits[tr].name, d.name.name), may: String::new(), sure: Sure::Unknown, most: None })
    }
    fn name(&self, k: F) -> String {
        let n = self.c.funcs[k as usize].as_ref().map_or("", |f| f.name.as_str());
        pretty(n)
    }
    fn in_std(&self, at: Loc) -> bool { at.end == 0 || self.c.files[at.file as usize].0.starts_with("std/") }

    fn points(&self, k: usize) -> Vec<Point> {
        let (Some(f), Some(b)) = (&self.c.funcs[k], &self.bodies[k]) else { return vec![] };
        let mut out: Vec<Point> = vec![];
        for s in &b.steps {
            let at = f.locs[s.n];
            if let Some(c) = &s.own { add(&mut out, Point { at, calls: vec![], sure: c.sure, cause: c.clone(), origin: None, repeats: s.again }); }
            for g in &s.to {
                let region_only = self.all[*g as usize] & ALLOC == 0;
                let Some((calls, cause, origin, again)) = self.trace(*g, region_only) else { continue };
                let certain = matches!(f.code[s.n], Inst::Call(_, h, _) if h == *g) && self.always[*g as usize];
                let sure = if certain { Sure::Verified } else if cause.sure == Sure::Unknown { Sure::Unknown } else { Sure::Estimated };
                let repeats = s.again || again || self.most[*g as usize].is_none() && self.loops_inside(*g);
                add(&mut out, Point { at, calls, sure, cause, origin: (!self.in_std(origin)).then_some(origin), repeats });
            }
        }
        out.sort_by_key(|p| (p.at.start, p.at.end));
        out
    }
    /// ¿Hay, desde `f`, algún sitio que reserve dentro de un bucle o de una recursión?
    fn loops_inside(&self, f: F) -> bool {
        let (mut seen, mut work) = (HashSet::from([f]), vec![f]);
        while let Some(k) = work.pop() {
            let Some(b) = &self.bodies[k as usize] else { continue };
            for s in &b.steps {
                if s.again { return true; }
                for g in &s.to { if *g == f { return true; } if seen.insert(*g) { work.push(*g); } }
            }
        }
        false
    }
    fn marks(&self, k: usize) -> Vec<Mark> {
        let (Some(f), Some(b)) = (&self.c.funcs[k], &self.bodies[k]) else { return vec![] };
        let mut out: Vec<Mark> = b.dead.iter().map(|d| if *d { Mark::Any } else { Mark::Never }).collect();
        for s in b.steps.iter().filter(|s| !b.dead[s.n]) {
            let most = s.to.iter().fold(s.own.as_ref().map_or(Some(0), |c| c.most), |t, g| t.and_then(|t| t.checked_add(self.most[*g as usize]?)));
            out[s.n] = if self.certain(k, s) { Mark::Always } else { most.map_or(Mark::Any, Mark::AtMost) };
        }
        // Lo que hace un trabajo `async` se cuenta en `Runs`, y pasa en el `Poll` de detrás.
        for (n, i) in f.code.iter().enumerate() { if matches!(i, Inst::Poll(..)) && !(n > 0 && matches!(f.code[n - 1], Inst::Runs(..)) && out[n - 1] == Mark::Never) { out[n] = Mark::Any; } }
        for (n, i) in f.code.iter().enumerate() { if matches!(i, Inst::Jump(_) | Inst::Br(..) | Inst::Ret(_) | Inst::Yield(_) | Inst::Fault(_)) { out[n] = Mark::Any; } }
        out
    }
}
/// Una línea por sitio: lo que se dice igual del mismo trozo de código se junta.
fn add(out: &mut Vec<Point>, p: Point) {
    match out.iter_mut().find(|x| x.at == p.at && x.calls == p.calls && x.cause.kind == p.cause.kind && x.origin == p.origin) {
        Some(x) => { x.sure = x.sure.max(p.sure); x.repeats |= p.repeats; }
        None => out.push(p),
    }
}
/// Los nombres que pone el compilador, dichos para quien no los escribió.
fn pretty(n: &str) -> String {
    if n.starts_with("closure#") { return "una closure".into(); }
    for (h, what) in [("Close", "el cierre de"), ("Eq", "la comparación de"), ("Cmp", "el orden de"), ("Hash", "el hash de"), ("Format", "el texto de"), ("Print", "el texto de")] {
        if let Some(t) = n.strip_prefix(h).and_then(|n| n.strip_prefix('<')).and_then(|n| n.strip_suffix('>')) { return format!("{what} `{t}`"); }
    }
    format!("`{n}`")
}

const EACH: [(u8, &str); 5] = [(ALLOC | REGION, "no_alloc"), (ALLOC, "no_heap_alloc"), (IO, "no_io"), (BLOCK, "no_block"), (SUSPEND, "no_suspend")];
/// Los contratos que cumple quien hace `e`. `no_heap_alloc` solo dice algo si `no_alloc` no vale.
fn keeps(e: u8) -> Vec<&'static str> { EACH.iter().filter(|(b, n)| e & b == 0 && (*n != "no_heap_alloc" || e & REGION != 0)).map(|x| x.1).collect() }

/// Cuenta cada función escrita en el programa. `c` ya está comprobado y sin errores.
pub fn report(c: &mut Checker) -> Report {
    // Una función genérica se cuenta por su definición: vale para cualquier tipo.
    let drafted: HashMap<Node, u8> = own::measure(c).drafts.clone();
    let m = Model::new(c);
    let mut costs = vec![];
    for f in 0..m.c.fns.len() {
        let i = &m.c.fns[f];
        let module = &m.c.modules[i.module];
        let Some(path) = module.name.strip_prefix("package") else { continue };
        if i.decl.body.is_none() { continue; }
        // Lo que escribe `@derive` señala a su `@derive`.
        let at = Loc { file: module.file, start: i.decl.name.span.start, end: i.decl.name.span.end };
        let name = format!("{}{}{}", path.strip_prefix('.').map_or(String::new(), |p| format!("{p}.")), i.prefix, i.decl.name.name);
        let promised = i.decl.with.as_ref().map_or(vec![], |w| w.items.iter().map(|n| n.name.clone()).collect());
        if let Some(k) = m.c.instances.get(&(f, vec![])).map(|k| *k as usize) {
            costs.push(Cost { name, at, points: m.points(k), keeps: keeps(m.all[k]), promised, most: m.most[k], always: m.always[k], uses: vec![] });
            continue;
        }
        let Some(d) = m.c.drafts.get(&Node::Fn(f)) else { continue };
        let e = drafted.get(&Node::Fn(f)).copied().unwrap_or(0);
        let mut uses: Vec<_> = m.c.instances.iter().filter(|(k, _)| k.0 == f && k.1.iter().any(|t| !matches!(m.c.types.get(*t), Ty::Region(_)))).map(|(k, i)| (k.1.iter().map(|t| m.c.tname(*t)).collect::<Vec<_>>().join(", "), m.all[*i as usize] & ALLOC != 0)).collect();
        uses.sort();
        uses.dedup();
        let points = generic_points(&m, d, &drafted, module.file);
        costs.push(Cost { name, at, points, keeps: keeps(e), promised, most: (e & ALLOC == 0).then_some(0), always: false, uses });
    }
    costs.sort_by_key(|c| (c.at.file, c.at.start));
    let marks = (0..m.bodies.len()).map(|k| m.marks(k)).collect();
    Report { costs, marks }
}

/// Los sitios de una definición genérica: los suyos, los que dependen de un tipo y a quién llama.
fn generic_points(m: &Model, d: &Draft, drafted: &HashMap<Node, u8>, file: u32) -> Vec<Point> {
    let loc = |s: &Span| Loc { file, start: s.start, end: s.end };
    let again = |s: &Span| d.again.contains(&(s.start, s.end));
    let mut out = vec![];
    for (at, c) in &d.points { add(&mut out, Point { at: loc(at), calls: vec![], sure: c.sure, cause: c.clone(), origin: None, repeats: again(at) }); }
    let open = |w: &str| Cause { kind: "depends_on_type", says: w.to_owned(), may: String::new(), sure: Sure::Unknown, most: None };
    for (b, w, at) in &d.why { if b & ALLOC != 0 { add(&mut out, Point { at: loc(at), calls: vec![], sure: Sure::Unknown, cause: open(w), origin: None, repeats: again(at) }); } }
    for (n, at) in &d.calls {
        if let Some(cause) = m.asked(n) {
            add(&mut out, Point { at: loc(at), calls: vec![], sure: Sure::Unknown, cause, origin: None, repeats: again(at) });
        } else if let Some(g) = m.concrete(n) {
            if m.all[g as usize] & (ALLOC | REGION) == 0 { continue; }
            let Some((calls, cause, origin, more)) = m.trace(g, m.all[g as usize] & ALLOC == 0) else { continue };
            let sure = if cause.sure == Sure::Unknown { Sure::Unknown } else { Sure::Estimated };
            add(&mut out, Point { at: loc(at), calls, sure, cause, origin: (!m.in_std(origin)).then_some(origin), repeats: again(at) || more });
        } else if let Some(e) = drafted.get(n).filter(|e| **e & (ALLOC | REGION) != 0) {
            let Some((calls, cause, origin, more)) = trace_generic(m, *n, drafted, e & ALLOC == 0) else { continue };
            let sure = if cause.sure == Sure::Unknown { Sure::Unknown } else { Sure::Estimated };
            add(&mut out, Point { at: loc(at), calls, sure, cause, origin: origin.filter(|o| !m.in_std(*o)), repeats: again(at) || more });
        }
    }
    out.sort_by_key(|p| (p.at.start, p.at.end));
    out
}
/// Como `trace`, por definiciones genéricas.
fn trace_generic(m: &Model, from: Node, drafted: &HashMap<Node, u8>, region_only: bool) -> Option<(Vec<String>, Cause, Option<Loc>, bool)> {
    let want = if region_only { REGION } else { ALLOC };
    let mut queue = VecDeque::from([(from, vec![], false)]);
    let mut seen = HashSet::from([from]);
    while let Some((n, calls, again)) = queue.pop_front() {
        if let Some(k) = m.concrete(&n) {
            let Some((more, cause, at, loops)) = m.trace(k, region_only) else { continue };
            return Some((calls.into_iter().chain(more).collect(), cause, Some(at), again || loops));
        }
        // Con closures sabidas, de su definición no cuenta lo que haría otra cualquiera.
        let (d, gone, known) = match n {
            Node::Given(k) => { let Some(x) = own::given(m.c, k) else { continue }; x }
            _ => { let Some(d) = m.c.drafts.get(&n) else { continue }; (d, HashSet::new(), vec![]) }
        };
        let (file, name) = match if let Node::Given(k) = n { Node::Fn(m.c.given[k].0) } else { n } {
            Node::Fn(f) => (Some(m.c.modules[m.c.fns[f].module].file), format!("`{}{}`", m.c.fns[f].prefix, m.c.fns[f].decl.name.name)),
            _ => (None, "una closure".to_owned()),
        };
        let calls: Vec<String> = calls.into_iter().chain([name]).collect();
        let place = |s: &Span| file.map(|f| Loc { file: f, start: s.start, end: s.end });
        let more = |s: &Span| again || d.again.contains(&(s.start, s.end));
        if let Some((at, c)) = d.points.iter().filter(|p| p.1.kind.starts_with("region_") == region_only).min_by_key(|p| p.1.sure) { return Some((calls, c.clone(), place(at), more(at))); }
        if let Some((_, w, at)) = d.why.iter().enumerate().find(|(i, w)| w.0 & want != 0 && !gone.contains(i)).map(|x| x.1) {
            return Some((calls, Cause { kind: "depends_on_type", says: w.clone(), may: String::new(), sure: Sure::Unknown, most: None }, place(at), more(at)));
        }
        if let Some((cause, at)) = d.calls.iter().find_map(|(g, at)| Some((m.asked(g)?, at))) { return Some((calls, cause, place(at), more(at))); }
        for (g, at) in d.calls.iter().chain(&known) {
            let e = m.concrete(g).map_or_else(|| drafted.get(g).copied().unwrap_or(0), |k| m.all[k as usize]);
            if e & want != 0 && seen.insert(*g) { queue.push_back((*g, calls.clone(), more(at))); }
        }
    }
    None
}

type Files = [(String, String)];

/// «llama a `Cargar`, que puede ampliar una lista en app.n:20, y puede repetirse».
fn sentence(files: &Files, p: &Point) -> String {
    let mut o = String::new();
    for n in &p.calls { let _ = match n.strip_prefix("el ") { Some(n) => write!(o, "llama al {n}, que "), None => write!(o, "llama a {n}, que ") }; }
    if p.cause.sure == Sure::Estimated || p.sure == Sure::Estimated { let _ = write!(o, "puede {}", p.cause.may); } else { o += &p.cause.says; }
    if let Some(at) = p.origin {
        let (f, text) = &files[at.file as usize];
        let line = position(text, at.start).0;
        let _ = if at.file == p.at.file { write!(o, ", en la línea {line}") } else { write!(o, ", en {f}:{line}") };
    }
    if p.repeats { o += "; puede repetirse"; }
    o
}
pub fn matches(c: &Cost, only: Option<&str>) -> bool { only.is_none_or(|t| c.name.contains(t)) }

/// Lo que enseña `nexo check --costs`.
pub fn render(files: &Files, costs: &[&Cost]) -> String {
    let mut o = String::new();
    let mut file = None;
    for c in costs {
        let (name, text) = &files[c.at.file as usize];
        if file != Some(c.at.file) { let _ = writeln!(o, "{}{name}", if file.is_some() { "\n" } else { "" }); file = Some(c.at.file); }
        let any = |sure: Sure| c.points.iter().any(|p| p.sure == sure && !p.cause.kind.starts_with("region_"));
        let head = if c.points.is_empty() { "no reserva memoria (comprobado)".to_owned() } else {
            let what = if c.always { "reserva siempre" } else if any(Sure::Verified) || any(Sure::Estimated) { "puede reservar" } else if any(Sure::Unknown) { "no se sabe si reserva" } else { "solo ocupa sitio en una región" };
            let n = c.points.len();
            let sites = if n == 1 { " en 1 sitio".to_owned() } else { format!(" en {n} sitios") };
            let most = match c.most { Some(1) => "; como mucho 1 reserva por llamada".into(), Some(n) if n > 0 => format!("; como mucho {n} reservas por llamada"), _ => String::new() };
            if what.starts_with("solo") { format!("{what},{sites}") } else if what.starts_with("no se") { format!("{what}: depende de {}", &sites[4..]) } else { format!("{what}{sites}{most}") }
        };
        let _ = writeln!(o, "  {}: `{}` {head}", position(text, c.at.start).0, c.name);
        for p in &c.points {
            let (line, column, _) = position(text, p.at.start);
            let _ = writeln!(o, "      {line}:{column} {}", sentence(files, p));
        }
        if !c.uses.is_empty() {
            let (yes, no): (Vec<_>, Vec<_>) = c.uses.iter().partition(|u| u.1);
            let list = |v: Vec<&(String, bool)>| v.iter().map(|u| format!("`{}`", u.0)).collect::<Vec<_>>().join(", ");
            if !no.is_empty() { let _ = writeln!(o, "      no reserva con {}", list(no)); }
            if !yes.is_empty() { let _ = writeln!(o, "      puede reservar con {}", list(yes)); }
        }
        let missing: Vec<_> = c.keeps.iter().filter(|k| !c.promised.iter().any(|p| p == *k)).copied().collect();
        if !missing.is_empty() { let _ = writeln!(o, "      cumple `{}`", missing.join("`, `")); }
    }
    o
}

fn list(v: impl IntoIterator<Item = String>) -> String { format!("[{}]", v.into_iter().collect::<Vec<_>>().join(",")) }

/// Lo mismo, para programas.
pub fn json(files: &Files, errors: &[Diag], costs: &[&Cost]) -> String {
    let place = |at: &Loc| { let (f, text) = &files[at.file as usize]; let (l, c, _) = position(text, at.start); format!("\"file\":{},\"line\":{l},\"column\":{c},\"start\":{},\"end\":{}", quote(f), at.start, at.end) };
    let functions = costs.iter().map(|c| {
        let points = c.points.iter().map(|p| format!(
            "{{{},\"kind\":{},\"certainty\":{},\"repeats\":{},\"calls\":{},\"origin\":{},\"message\":{}}}",
            place(&p.at), quote(p.cause.kind), quote(p.sure.name()), p.repeats, list(p.calls.iter().map(|n| quote(&n.replace('`', "")))),
            p.origin.as_ref().map_or("null".into(), |o| format!("{{{}}}", place(o))), quote(&sentence(files, p))));
        format!(
            "{{\"name\":{},{},\"allocates\":{},\"certainty\":{},\"max_allocations\":{},\"allocations\":{},\"keeps\":{},\"promises\":{},\"uses\":{}}}",
            quote(&c.name), place(&c.at), quote(allocates(c)), quote(if c.points.is_empty() || c.always { "verified" } else { c.points.iter().map(|p| p.sure).max().unwrap().name() }),
            c.most.map_or("null".into(), |n| n.to_string()), list(points), list(c.keeps.iter().map(|k| quote(k))), list(c.promised.iter().map(|k| quote(k))),
            list(c.uses.iter().map(|u| format!("{{\"types\":{},\"allocates\":{}}}", quote(&u.0), quote(if u.1 { "maybe" } else { "never" })))))
    });
    format!("{{\"errors\":{},\"functions\":{}}}", json_list(files, errors), list(functions))
}
fn allocates(c: &Cost) -> &'static str {
    let heap = c.points.iter().any(|p| !p.cause.kind.starts_with("region_"));
    if !heap { "never" } else if c.always { "always" } else { "maybe" }
}

/// Comprueba el programa y cuenta lo que cuesta cada función suya.
pub fn compile(path: &str, src: &str, need_main: bool) -> (Result<Program, Rejected>, Option<Report>) { crate::check::compile_costs(path, src, need_main) }
