//! Intérprete de la IR: la referencia de comportamiento de `nexo run`.
//!
//! Un valor vive en un solo sitio y las referencias son punteros a ese sitio. Es válido
//! porque la IR garantiza que un lugar prestado no se mueve ni cambia mientras se usa
//! (ver las reglas de `ir.rs`); es la misma base sobre la que trabaja el C generado.
use std::cell::{Cell, UnsafeCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::{Relaxed, Release, SeqCst}, fence};

use crate::ir::*;
use crate::raw::Block;
use crate::tasks::Failure;
use crate::hot::{Hot, Version};
use crate::rt::{self, Ext, Host};
use crate::share::{self, Rc};

mod alive;
pub(crate) use alive::{Gate, No, change, shows};
mod quick;

/// La consola pidió parar lo que se está ejecutando.
pub static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Llamadas anidadas antes de dar la pila por agotada.
const MAX_FRAMES: usize = 1_000_000;
const CHUNK: usize = 1 << 14;
/// La pila de cada hilo de más, como en un ejecutable.
const STACK: usize = 256 << 20;

#[derive(Default)]
pub(crate) enum V {
    /// Vacío: sin iniciar, movido o soltado.
    #[default]
    Nil,
    /// Enteros (U64 por sus bits), Bool y Unit.
    I(i64),
    F(f64),
    S(Rc<String>),
    A(Box<Vec<V>>),
    /// Vista de elementos de otro: el primero y cuántos.
    W(*mut V, usize),
    /// Struct y entorno de closure.
    G(Box<[V]>),
    E(u32, Box<[V]>),
    /// Referencia a un lugar.
    P(*mut V),
    Gen(Box<GenFrame>),
    R(i64, i64),
    /// Lo que tienen a la vez varias copias.
    C(Rc<UnsafeCell<V>>),
    /// Un bloque de `std.mem`.
    M(Box<Block<V>>),
    /// Una región.
    Q(Rc<Book>),
    /// El sitio de una lista en su región.
    H(Box<Room>),
}

/// Las cuentas de una región. Los valores viven aparte, pero lo que cabe es lo mismo que en un
/// ejecutable: mismos tamaños y mismo reparto (`nx_region_room` en `nx_core.h`).
pub(crate) struct Book { cap: u64, used: AtomicU64 }
pub(crate) struct Room { book: Rc<Book>, at: u64, room: i64 }
impl Room {
    fn find(&mut self, len: i64, extra: i64, each: u64) -> bool {
        if self.room - len >= extra { return true; }
        let Some(least) = len.checked_add(extra) else { return false };
        let old = (self.room as u64 * each).next_multiple_of(16);
        // Dos hilos pueden pedir a la vez, cada uno para su lista: si otro se adelanta, se vuelve a mirar.
        loop {
            let used = self.book.used.load(Relaxed);
            let at = if old > 0 && self.at + old == used { self.at } else { used };
            let fits = [least.max(4).max(self.room.saturating_mul(2)), least].into_iter().find_map(|want| Some((want, (want as u64).checked_mul(each).filter(|b| at <= self.book.cap && *b <= self.book.cap - at)?)));
            let Some((want, bytes)) = fits else { return false };
            if self.book.used.compare_exchange(used, at + bytes.next_multiple_of(16), Relaxed, Relaxed).is_err() { continue; }
            (self.at, self.room) = (at, want);
            return true;
        }
    }
}
impl Book { fn left(&self) -> u64 { self.cap.saturating_sub(self.used.load(Relaxed)) } }

/// `busy`: su código está en marcha, así que sus locales no casan con `pc`.
pub(crate) struct GenFrame { func: F, pc: usize, done: bool, busy: bool, locals: Box<[V]>, /** Los locales de antes de cada cambio: los de ahora son otro nombre de algunos. */ before: Vec<Box<[V]>> }

struct Frame { func: F, pc: usize, locals: *mut V, dest: *mut V, gen_: *mut GenFrame, chunk: usize, top: usize }

/// Fallo del programa: su mensaje.
struct Fail { msg: String, /** Se acabó el trabajo permitido, no es culpa del programa. */ limit: bool }
type R<X> = Result<X, Box<Fail>>;
fn fail<X>(msg: impl Into<String>) -> R<X> { Err(Box::new(Fail { msg: msg.into(), limit: false })) }

/// Hasta dónde puede llegar una ejecución.
#[derive(Clone, Copy)]
struct Limits {
    /// Trabajo que queda: saltos, llamadas y memoria movida. Sin límite al ejecutar.
    fuel: u64,
    frames: usize,
    /// El proceso es de este programa: si falla, acaba.
    alone: bool,
}
/// Lo que comparten los hilos de un programa. Lo que hay en `kept` lo puede estar mirando otro cuando acaba el hilo que lo hizo.
#[derive(Default)]
struct Shared {
    /// Los bloques que nadie tiene.
    loose: Mutex<crate::raw::Loose<V>>,
    kept: Mutex<Vec<HashMap<F, Box<V>>>>,
}
/// Un trabajo que cambia de hilo.
struct Moved<X>(X);
// SAFETY: quien lo manda deja de usarlo. Qué valores pueden ir a otro hilo lo decide `Lower::can_leave`, y sus cuentas son atómicas.
unsafe impl<X> Send for Moved<X> {}
impl<X> Moved<X> { fn open(self) -> X { self.0 } }

struct Machine<'p, 'h> {
    p: &'p Program,
    host: &'h mut Host,
    /// `needs_drop` de cada tipo.
    drops: Vec<bool>,
    /// Hay recursos: soltar tiene efectos y un orden.
    resources: bool,
    strings: HashMap<*const u8, Rc<String>, std::hash::BuildHasherDefault<ByAddress>>,
    /// Sitio para los argumentos de una externa, de una llamada a otra.
    spare: (Vec<rt::Ext>, Vec<(usize, *mut V, T)>),
    /// Las listas constantes que se leen donde están.
    fixed: HashMap<F, Box<V>>,
    chunks: Vec<Box<[V]>>,
    chunk: usize,
    top: usize,
    fuel: u64,
    frames: usize,
    limits: Limits,
    /// Con varios hilos: si alguno ha fallado, los demás lo dejan.
    halt: Option<Arc<crate::tasks::Homes>>,
    /// La sesión de consola se paró en un `Yield`: el tipo de lo que entregó.
    paused: Option<T>,
    /// Donde va el resultado de lo que no da nada.
    sink: Box<V>,
    /// Las funciones de la biblioteca que aquí tienen un atajo (`quick.rs`).
    quick: Vec<Option<quick::Quick>>,
    shared: Arc<Shared>,
    hot: Option<Arc<Hot>>,
    /// Cuántos cambios conoce este hilo, y qué funciones ya no son la última.
    turn: u64,
    old: Vec<bool>,
    /// Los bucles de los que no se puede salir hacia la función de ahora, y las vueltas que han dado así.
    stuck: HashMap<(F, usize), u32>,
    /// El programa que ejecuta este hilo y el que había antes, por si algo de la instrucción en curso lo mira todavía.
    held: [Option<Arc<Version>>; 2],
    /// Su sitio entre los hilos que se pueden parar para cambiar valores.
    seat: usize,
    /// Los locales de llamadas que siguieron en otra función sin ser la última: se quedan donde están.
    aside: Vec<Box<[V]>>,
}

/// Valor ya calculado.
pub enum Lit { Const(Const), List(Vec<Lit>), Struct(Vec<Lit>), Enum(u32, Vec<Lit>) }
pub struct Failed { pub msg: String, pub limit: bool, pub at: Loc }

/// Trabajo de una constante: unos segundos en el peor caso.
const CONST_FUEL: u64 = 10_000_000;
const CONST_FRAMES: usize = 10_000;
const CONST_PARTS: usize = 200_000;

/// Llama a `f`, sin parámetros ni efectos, con un límite de trabajo.
pub fn evaluate(p: &Program, f: F) -> Result<Lit, Failed> {
    let mut host = Host::with_streams(Box::new(std::io::empty()), Box::new(std::io::sink()), Box::new(std::io::sink()), vec![]);
    let mut m = Machine::new(p, &mut host, Limits { fuel: CONST_FUEL, frames: CONST_FRAMES, alone: false }, Arc::default());
    let (mut result, mut at) = (V::Nil, Loc::default());
    let mut stack = vec![];
    let r = m.execute(f, &mut result, &mut at, &mut stack);
    if r.is_err() { std::mem::forget(std::mem::take(&mut m.chunks)); }
    if let Err(e) = r { return Err(Failed { msg: e.msg, limit: e.limit, at: blamed_with(p, at, &stack, true) }); }
    let mut left = CONST_PARTS;
    m.lit(&result, p.funcs[f as usize].ret, &mut left).ok_or(Failed { msg: "el resultado es demasiado grande".into(), limit: true, at })
}

/// Dónde se señala un fallo: el de una función de la biblioteca, donde se la llamó.
///
/// Lo del preámbulo se señala ahí mismo al ejecutar, porque decir quién llama a cada método de una lista o de un texto costaría tiempo en un
/// ejecutable. Al calcular una constante no cuesta nada (`prelude`).
fn blamed(p: &Program, at: Loc, stack: &[Frame]) -> Loc { blamed_with(p, at, stack, false) }
fn blamed_with(p: &Program, at: Loc, stack: &[Frame], prelude: bool) -> Loc {
    let library = crate::stdlib::library(p);
    let inside = |l: &Loc| library.get(l.file as usize) == Some(&true) || prelude && p.files.get(l.file as usize).is_some_and(|f| f.0 == "std/prelude.n");
    if !inside(&at) { return at; }
    let callers = stack.iter().rev().filter_map(|f| p.funcs[f.func as usize].locs.get(f.pc.wrapping_sub(1)));
    callers.copied().find(|l| !inside(l)).unwrap_or(at)
}

fn said(p: &Program, f: &Failure) -> String {
    let (name, text) = &p.files[f.at.file as usize];
    let (line, column, _) = crate::diag::position(text, f.at.start);
    format!("fallo: {} en {name}:{line}:{column}", f.msg)
}

/// Lo que hace un hilo que no es el del programa: `work`, el reparto que le toca.
fn work(p: &Program, mut host: Host, mut work: V, limits: Limits, shared: Arc<Shared>, hot: Option<Arc<Hot>>) {
    let mut m = Machine::new(p, &mut host, limits, shared);
    m.follow(hot, true);
    m.host.tasks.open();
    let V::Gen(g) = &mut work else { unreachable!("trabajo de un hilo") };
    let (mut result, mut at, mut stack) = (V::Nil, Loc::default(), vec![]);
    let f = Frame { func: g.func, pc: g.pc, locals: g.locals.as_mut_ptr(), dest: &mut result, gen_: &mut **g, chunk: 0, top: 0 };
    if let Err(e) = m.go(f, &mut at, &mut stack) {
        let p = m.p;
        let f = Failure { msg: e.msg, at: blamed(p, at, &stack) };
        // Lo que queda a medias puede apuntarse entre sí: no se recorre.
        std::mem::forget((std::mem::take(&mut m.chunks), std::mem::take(&mut m.fixed), work));
        let text = said(p, &f);
        let homes = m.host.tasks.homes().clone();
        if homes.fail(f) && limits.alone {
            m.host.close_all();
            let _ = m.host.print_error(&text);
            std::process::exit(101);
        }
        m.host.tasks.leave();
        return;
    }
    m.host.tasks.close();
    let fixed = std::mem::take(&mut m.fixed);
    m.shared.kept.lock().unwrap().push(fixed);
}

/// Ejecuta el programa y devuelve su código de salida.
pub fn run(p: &Program, host: &mut Host) -> i32 { start(p, host, None) }
/// Ejecuta el programa de `hot`, y sus cambios según llegan.
pub fn run_hot(host: &mut Host, hot: Arc<Hot>) -> i32 { let first = hot.now(); start(&first.program, host, Some(hot)) }
fn start(p: &Program, host: &mut Host, hot: Option<Arc<Hot>>) -> i32 {
    let alone = host.system;
    let mut m = Machine::new(p, host, Limits { fuel: u64::MAX, frames: MAX_FRAMES, alone }, Arc::default());
    m.follow(hot, false);
    let (mut result, mut at) = (V::Nil, Loc::default());
    let mut stack = vec![];
    let outcome = m.execute(p.main, &mut result, &mut at, &mut stack);
    let p = m.p;
    let code = match outcome {
        Err(error) => {
            let f = m.failed(*error, blamed(p, at, &stack));
            m.host.close_all();
            let _ = m.host.print_error(&said(p, &f));
            // Los demás hilos siguen con lo suyo, y nadie los va a esperar.
            if m.halt.is_some() && alone { m.host.flush(); std::process::exit(101); }
            101
        }
        Ok(()) => match (&result, &p.types[p.funcs[p.main as usize].ret as usize]) {
            (V::E(1, payload), TyDef::Enum { variants, .. }) if let (Some(V::I(failed)), Some(t)) = (payload.first(), variants[1].1.first())
                && matches!(m.def(*t), TyDef::Int(IntKind::I64)) && let Some(status) = m.host.finish(*failed) => status,
            (V::E(1, payload), TyDef::Enum { variants, .. }) => {
                let mut text = "error: ".to_owned();
                if let (Some(v), Some(t)) = (payload.first(), variants[1].1.first()) {
                    match (v, m.def(*t)) {
                        // Un código de la biblioteca se escribe con su explicación.
                        (V::I(code), TyDef::Int(IntKind::I64)) => text += &m.report(*code),
                        _ => m.format(*t, v, &mut text),
                    }
                }
                let _ = m.host.print_error(&text);
                1
            }
            _ => 0,
        },
    };
    let code = if m.host.flush() || code != 0 { code } else {
        m.host.nobody();
        let _ = m.host.print_error("error: no se pudo escribir en la consola (-9002)");
        1
    };
    // Tras un fallo los valores quedan a medias y pueden prestarse entre sí: no se recorren.
    if code == 101 { std::mem::forget(std::mem::take(&mut m.chunks)); }
    code
}

/// Los valores de una sesión de consola. Cada uno vive siempre en el mismo sitio: una closure
/// de una entrada puede apuntar a una variable de otra.
#[derive(Default)]
pub struct Slots(Vec<*mut V>);
impl Drop for Slots {
    // SAFETY: cada puntero salió de `Box::into_raw` en `Slots::grow` y nadie más lo libera.
    fn drop(&mut self) { for p in self.0.drain(..) { drop(unsafe { Box::from_raw(p) }); } }
}
impl Slots {
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    fn grow(&mut self, n: usize) { while self.0.len() < n { self.0.push(Box::into_raw(Box::new(V::Nil))); } }
    fn shrink(&mut self, n: usize) { for p in self.0.drain(n..) { drop(unsafe { Box::from_raw(p) }); } }
}

/// Cómo acabó una entrada. Si no fue `Done`, `lost` son las variables que quedaron a medias.
pub enum Outcome {
    Done,
    /// Un `?` encontró un error. `text` es lo que se enseña, con su `error: ` delante.
    Error { text: String, lost: Vec<usize> },
    Fault { text: String, at: Loc, lost: Vec<usize> },
}

/// Ejecuta la sesión `p` desde `pc` hasta la siguiente pausa. `vars[i]` es el local de la
/// variable `i`, que vive en el hueco `i`; las que pasan de `keep` son de esta entrada, y si
/// falla desaparecen con ella. Si falla, también se pierden las de un tipo que diga `risky`.
pub fn resume(p: &Program, host: &mut Host, slots: &mut Slots, vars: &[L], keep: usize, pc: usize, risky: &dyn Fn(T) -> bool) -> Outcome {
    slots.grow(vars.len());
    let main = &p.funcs[p.main as usize];
    let mut m = Machine::new(p, host, Limits { fuel: u64::MAX - 1, frames: MAX_FRAMES, alone: false }, Arc::default());
    for (l, slot) in vars.iter().zip(&slots.0) {
        let t = main.locals[*l as usize].ty;
        // Cada programa numera sus funciones a su manera: un generador vivo sigue con la suya.
        if m.holds_gen(t, &mut vec![]) { m.renumber(t, unsafe { &mut **slot }); }
    }
    let (mut result, mut at) = (V::Nil, Loc::default());
    let mut f = m.frame(p.main, &mut result);
    f.pc = pc;
    // SAFETY: los huecos no se mueven mientras dure la sesión, y son lugares como otro cualquiera.
    for (l, slot) in vars.iter().zip(&slots.0) { unsafe { *f.locals.add(*l as usize) = V::P(*slot) } }
    // Lo que ya faltaba, entero o por campos, porque se movió antes.
    let gone: Vec<Vec<Vec<usize>>> = slots.0.iter().map(|s| { let mut out = vec![]; gaps(unsafe { &**s }, &mut vec![], &mut out); out }).collect();
    let mut stack = vec![];
    let r = m.go(f, &mut at, &mut stack).map_err(|e| { let f = m.failed(*e, blamed(p, at, &stack)); at = f.at; f });
    // Si la entrada acaba con un `?` dentro de un trabajo, no queda nadie que lo siga.
    if m.paused.is_some() { m.host.tasks.abandon(); }
    // Una vista de una lista constante puede seguir en una variable.
    std::mem::forget(std::mem::take(&mut m.fixed));
    let error = match (&r, m.paused) {
        (Ok(()), Some(t)) => match (&result, m.def(t)) {
            // El de `cli.Exit` se enseña tal cual: es la ayuda, o un error que ya dice `error:`.
            (V::I(code), TyDef::Int(IntKind::I64)) if m.host.exits(*code) => Some(m.report(*code)),
            (V::I(code), TyDef::Int(IntKind::I64)) => Some(format!("error: {}", m.report(*code))),
            (V::S(s), _) => Some(format!("error: {s}")),
            _ => None,
        },
        _ => None,
    };
    if r.is_ok() && error.is_none() { return Outcome::Done; }
    // Lo que haya a medias en las llamadas puede apuntarse entre sí: no se recorre.
    std::mem::forget(std::mem::take(&mut m.chunks));
    let (mut lost, mut open) = (vec![], vec![]);
    for (i, (l, slot)) in vars.iter().zip(&slots.0).enumerate().take(keep) {
        let (t, v) = (main.locals[*l as usize].ty, unsafe { &mut **slot });
        if !m.drops[t as usize] && !risky(t) { continue; }
        if !risky(t) && m.whole(t, v, Some(&mut vec![]), &gone[i]) { m.opened(t, v, &mut open); } else { lost.push(i); *v = V::Nil; }
    }
    m.host.close_except(&open);
    slots.shrink(keep);
    match (r, error) {
        (Err(f), _) => Outcome::Fault { text: f.msg, at, lost },
        (_, text) => Outcome::Error { text: text.unwrap_or_default(), lost },
    }
}

/// Los huecos de un valor, por el camino de campos que lleva a cada uno.
fn gaps(v: &V, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    match v {
        V::Nil => out.push(path.clone()),
        V::G(items) => for (i, v) in items.iter().enumerate() { path.push(i); gaps(v, path, out); path.pop(); },
        _ => {}
    }
}

impl Drop for Machine<'_, '_> {
    fn drop(&mut self) { if let Some(h) = self.hot.take() { self.host.tasks.gate = None; h.gate.leave(self.seat); } }
}
impl<'p, 'h> Machine<'p, 'h> {
    fn new(p: &'p Program, host: &'h mut Host, limits: Limits, shared: Arc<Shared>) -> Self {
        if p.threads { share::many(); }
        Machine {
            p,
            drops: (0..p.types.len()).map(|t| p.needs_drop(t as T)).collect(),
            resources: p.types.iter().any(|t| matches!(t, TyDef::Resource(_))),
            halt: p.threads.then(|| host.tasks.homes().clone()),
            host, limits, fuel: limits.fuel, frames: limits.frames, shared,
            strings: HashMap::default(), spare: (vec![], vec![]), fixed: HashMap::new(), chunks: vec![], chunk: 0, top: 0, paused: None, sink: Box::new(V::Nil), hot: None, turn: 0, old: vec![], stuck: Default::default(), held: [None, None], seat: 0, aside: vec![],
            quick: if limits.frames == MAX_FRAMES { quick::find(p) } else { vec![] },
        }
    }
    /// El programa ha fallado aquí; o antes en otro hilo, y entonces vale lo de allí.
    fn failed(&mut self, e: Fail, at: Loc) -> Failure {
        let here = Failure { msg: e.msg, at };
        let Some(homes) = &self.halt else { return here };
        if self.limits.alone {
            // Quien falla el primero lo dice y acaba con el proceso.
            if !homes.fail(Failure { msg: String::new(), at }) { loop { std::thread::park(); } }
            return here;
        }
        self.host.tasks.abandon().unwrap_or(here)
    }
    /// Otro hilo para este programa.
    fn hire(&mut self, id: i64) {
        // SAFETY: quien ejecuta el programa espera a sus hilos antes de devolver el control: al acabar el último `task.Run`
        // (`Tasks::retire`) o al fallar (`Tasks::abandon`). El programa sigue ahí hasta entonces.
        let p: &'static Program = unsafe { std::mem::transmute::<&Program, &'static Program>(self.p) };
        let (mut host, limits, shared, hot) = (self.host.child(0), self.limits, self.shared.clone(), self.hot.clone());
        if let Some(h) = &hot { h.gate.coming(); }
        let gate = hot.clone();
        let mut made = false;
        self.host.tasks.hire(id, |home, job| {
            host.tasks.home = home;
            let all = Moved((host, job, shared, hot));
            std::thread::Builder::new().stack_size(STACK).spawn(move || { let (host, job, shared, hot) = all.open(); work(p, host, job, limits, shared, hot) }).inspect(|_| made = true)
        });
        if !made && let Some(h) = gate { h.gate.gone(); }
    }
    /// Las partes de un valor con su tipo. Lo que una closure presta es de otro.
    fn parts(&self, t: T, v: &mut V, f: &mut dyn FnMut(T, &mut V)) {
        match (v, self.def(t)) {
            (V::A(items), TyDef::List(e) | TyDef::Array(e, _)) => for v in items.iter_mut() { f(*e, v); },
            (V::M(b), TyDef::Raw(e)) => for v in b.each() { f(*e, v); },
            // SAFETY: nadie más mira dentro mientras se recorre.
            (V::C(x), TyDef::Shared(e)) => f(*e, unsafe { &mut *x.get() }),
            (V::C(x), TyDef::Common(e)) => f(*e, unsafe { &mut *child(&mut *x.get(), 0) }),
            (V::G(items), _) => for (i, v) in items.iter_mut().enumerate() { if !matches!(v, V::P(_)) { f(self.field(t, 0, i), v); } },
            (V::E(tag, items), _) => for (i, v) in items.iter_mut().enumerate() { f(self.field(t, *tag, i), v); },
            (V::Gen(g), _) => {
                let locals = &self.p.funcs[g.func as usize].locals;
                for (v, l) in g.locals.iter_mut().zip(locals) { if !l.is_ref && !matches!(v, V::Nil) { f(l.ty, v); } }
            }
            _ => {}
        }
    }
    fn holds_gen(&self, t: T, seen: &mut Vec<T>) -> bool {
        if seen.contains(&t) { return false; }
        seen.push(t);
        match self.def(t) {
            TyDef::Gen { .. } => true,
            TyDef::List(e) | TyDef::Array(e, _) | TyDef::Raw(e) | TyDef::Shared(e) | TyDef::Common(e) => self.holds_gen(*e, seen),
            TyDef::Struct { fields, .. } => fields.iter().any(|f| self.holds_gen(f.1, seen)),
            TyDef::Enum { variants, .. } => variants.iter().flat_map(|v| &v.1).any(|t| self.holds_gen(*t, seen)),
            TyDef::Closure { caps, .. } => caps.iter().any(|c| c.1 == CapMode::Own && self.holds_gen(c.2, seen)),
            _ => false,
        }
    }
    fn renumber(&self, t: T, v: &mut V) {
        if let (V::Gen(g), TyDef::Gen { func, .. }) = (&mut *v, self.def(t)) { g.func = *func; }
        self.parts(t, v, &mut |t, v| self.renumber(t, v));
    }
    /// ¿Está todo en su sitio, menos lo que ya faltaba (`gone`)? `path`: los campos hasta aquí.
    fn whole(&self, t: T, v: &mut V, mut path: Option<&mut Vec<usize>>, gone: &[Vec<usize>]) -> bool {
        if matches!(v, V::Nil) { return path.is_some_and(|p| gone.contains(p)); }
        if matches!(v, V::Gen(g) if g.busy) { return false; }
        let fields = matches!(v, V::G(_));
        let (mut ok, mut i) = (true, 0);
        // Las capturas prestadas no cuentan, pero ocupan su sitio.
        let at: Vec<usize> = if let V::G(items) = &*v { (0..items.len()).filter(|i| !matches!(items[*i], V::P(_))).collect() } else { vec![] };
        self.parts(t, v, &mut |t, v| {
            if !ok { return; }
            ok = match &mut path {
                Some(p) if fields => { p.push(at[i]); let ok = self.whole(t, v, Some(p), gone); p.pop(); ok }
                _ => self.whole(t, v, None, gone),
            };
            i += 1;
        });
        ok
    }
    /// Los recursos del entorno que un valor tiene abiertos.
    fn opened(&self, t: T, v: &mut V, out: &mut Vec<(&'p str, i64)>) {
        if let (V::R(id, _), TyDef::Resource(kind)) = (&*v, self.def(t)) { out.push((kind, *id)); }
        self.parts(t, v, &mut |t, v| self.opened(t, v, out));
    }

    fn def(&self, t: T) -> &'p TyDef { &self.p.types[t as usize] }

    fn frame(&mut self, func: F, dest: *mut V) -> Frame {
        let need = self.p.funcs[func as usize].locals.len();
        let (chunk, top) = (self.chunk, self.top);
        if self.chunks.is_empty() || self.top + need > self.chunks[self.chunk].len() {
            if !self.chunks.is_empty() { self.chunk += 1; }
            self.top = 0;
            let size = CHUNK.max(need);
            let fresh = || (0..size).map(|_| V::Nil).collect::<Box<[V]>>();
            if self.chunk == self.chunks.len() { self.chunks.push(fresh()); }
            else if self.chunks[self.chunk].len() < need { self.chunks[self.chunk] = fresh(); }
        }
        let locals = self.chunks[self.chunk][self.top..].as_mut_ptr();
        self.top += need;
        Frame { func, pc: 0, locals, dest, gen_: std::ptr::null_mut(), chunk, top }
    }
    fn release(&mut self, f: &Frame) {
        if f.gen_.is_null() { self.chunk = f.chunk; self.top = f.top; }
    }

    #[inline(always)]
    fn burn(&mut self, n: u64) -> R<()> {
        if self.frames == MAX_FRAMES && INTERRUPTED.load(Relaxed) { return fail("interrumpido"); }
        match self.fuel.checked_sub(n) {
            Some(left) => { self.fuel = left; Ok(()) }
            None => Err(Box::new(Fail { msg: "pasa del límite de trabajo".into(), limit: true })),
        }
    }
    fn too_deep<X>(&self) -> R<X> {
        if self.frames == MAX_FRAMES { return fail("se agotó la pila de llamadas"); }
        Err(Box::new(Fail { msg: format!("más de {} llamadas anidadas", self.frames), limit: true }))
    }
    /// Lo que cuesta mover un valor, contado por sus partes.
    fn weight(v: &V) -> u64 {
        match v {
            V::A(items) => items.iter().map(Self::weight).sum::<u64>() + 1,
            V::C(x) => Self::weight(shared(x)) + 1,
            V::G(items) | V::E(_, items) => items.iter().map(Self::weight).sum::<u64>() + 1,
            _ => 1,
        }
    }
    fn lit(&self, v: &V, t: T, left: &mut usize) -> Option<Lit> {
        *left = left.checked_sub(1)?;
        let list = |items: &[V], of: &dyn Fn(usize) -> T, left: &mut usize| items.iter().enumerate().map(|(i, v)| self.lit(v, of(i), left)).collect::<Option<Vec<_>>>();
        Some(match (v, self.def(t)) {
            (_, TyDef::Unit) => Lit::Const(Const::Unit),
            (V::I(x), TyDef::Bool) => Lit::Const(Const::Bool(*x != 0)),
            (V::I(x), TyDef::Int(k)) => Lit::Const(Const::Int(wide(*k, *x))),
            (V::F(x), _) => Lit::Const(Const::Float(*x)),
            (V::S(s), _) => { *left = left.checked_sub(s.len() / 16)?; Lit::Const(Const::Str(s.to_string())) }
            (V::A(items), TyDef::List(e) | TyDef::Array(e, _)) => Lit::List(list(items, &|_| *e, left)?),
            (V::C(x), TyDef::Shared(e)) => Lit::Struct(vec![self.lit(shared(x), *e, left)?]),
            (V::G(items), _) => Lit::Struct(list(items, &|i| self.field(t, 0, i), left)?),
            (V::E(tag, items), _) => Lit::Enum(*tag, list(items, &|i| self.field(t, *tag, i), left)?),
            _ => return None,
        })
    }

    /// El texto de un código de error, que lo da la biblioteca.
    fn report(&mut self, code: i64) -> String {
        // Una entrada de la consola que acaba con `?` deja sus locales a medias: esta llamada va en otro sitio.
        std::mem::forget(std::mem::take(&mut self.chunks));
        (self.chunk, self.top) = (0, 0);
        let mut result = V::Nil;
        let f = self.frame(self.p.report, &mut result);
        // SAFETY: el primer local es el parámetro, y nadie más mira esta llamada.
        unsafe { *f.locals = V::I(code) };
        (self.fuel, self.paused) = (u64::MAX, None);
        let _ = self.go(f, &mut Loc::default(), &mut vec![]);
        if let V::S(text) = &result { text.to_string() } else { code.to_string() }
    }
    fn execute(&mut self, start: F, result: *mut V, at: &mut Loc, stack: &mut Vec<Frame>) -> R<()> {
        let f = self.frame(start, result);
        self.go(f, at, stack)
    }
    fn go(&mut self, mut f: Frame, at: &mut Loc, stack: &mut Vec<Frame>) -> R<()> {
        let mut func = &self.p.funcs[f.func as usize];
        let limited = self.fuel != u64::MAX;
        let (mut homes, hot) = (self.halt.clone(), self.hot.clone());
        let bell = homes.is_some() || hot.is_some();
        // Donde un bucle o una llamada pasa siempre.
        macro_rules! watch { ($pc:expr) => { if bell {
            if let Some(h) = &homes && h.halted().load(Relaxed) { return fail("otro hilo ha fallado"); }
            if let Some(h) = &hot && h.turn() != self.turn {
                let here = $pc != f.pc;
                f.pc = $pc;
                self.renew(h, &mut f, here, stack);
                (homes, func) = (self.halt.clone(), &self.p.funcs[f.func as usize]);
                continue;
            }
        } } }
        // SAFETY (en todo el bucle): `f.locals` apunta a los locales vivos de esta llamada,
        // que no se mueven mientras exista, y la IR garantiza que las referencias apuntan
        // a lugares vivos y que ningún destino coincide con un lugar leído a la vez.
        loop {
            let pc = f.pc;
            f.pc = pc + 1;
            *at = func.locs.get(pc).copied().unwrap_or_default();
            let here = f.locals;
            let l = |x: &L| unsafe { deref(here.add(*x as usize)) };
            let ty = |x: &L| func.locals[*x as usize].ty;
            macro_rules! set { ($to:expr, $v:expr) => {{ let v = $v; unsafe { put(l($to), v) } }}; }
            macro_rules! at { ($place:expr) => {{ let (at, _) = self.place(&f, func, $place)?; unsafe { &*at } }}; }
            match &func.code[pc] {
                Inst::Const(d, c) => set!(d, self.constant(c, ty(d))),
                Inst::Copy(d, p) => { if limited { self.burn(Self::weight(at!(p)))?; } let v = clone(at!(p)); set!(d, v) }
                Inst::Take(d, p) => {
                    let (from, t) = self.place(&f, func, p)?;
                    let v = if self.drops[t as usize] { unsafe { std::mem::replace(&mut *from, V::Nil) } } else { clone(unsafe { &*from }) };
                    set!(d, v)
                }
                Inst::Store(p, o) => {
                    let (to, t) = self.place(&f, func, p)?;
                    let v = self.val(&f, func, o, t);
                    unsafe { put(to, v) }
                }
                Inst::Ref(d, p) => { let (to, _) = self.place(&f, func, p)?; unsafe { *f.locals.add(*d as usize) = V::P(to) } }
                Inst::Static(d, g) => { let to = self.fixed(*g); unsafe { *f.locals.add(*d as usize) = V::P(to) } }
                Inst::Peek(d, p) => { let (to, _) = self.place(&f, func, p)?; unsafe { *f.locals.add(*d as usize) = V::P(to) } }
                Inst::Slice(d, p, a, n) => {
                    let (at, _) = self.place(&f, func, p)?;
                    let get = |o: &Opnd| match o { Opnd::Const(Const::Int(x)) => *x as usize, Opnd::Local(x) => int(unsafe { &*l(x) }) as usize, _ => unreachable!("límite") };
                    // SAFETY: los límites se comprobaron antes, y lo que se mira no se mueve mientras exista la vista.
                    let first = match unsafe { &mut *at } { V::A(items) => items.as_mut_ptr(), V::W(p, _) => *p, V::M(b) => b.first(), _ => std::ptr::null_mut() };
                    set!(d, V::W(first.wrapping_add(get(a)), get(n)))
                }
                // El struct montado vive en el propio local.
                Inst::Gather(d, parts) => {
                    let v = parts.iter().map(|p| Ok(clone(at!(p)))).collect::<R<_>>()?;
                    unsafe { *f.locals.add(*d as usize) = V::G(v) }
                }
                // Solo se lee: basta con saber dónde está.
                Inst::Wrap(d, k, p) => { let (to, _) = self.place(&f, func, p)?; unsafe { *f.locals.add(*d as usize) = V::E(*k, Box::new([V::P(to)])) } }
                Inst::Scatter(parts, s) => for (i, p) in parts.iter().enumerate() {
                    let v = clone(unsafe { &*child(&mut *l(s), i as u32) });
                    let (to, _) = self.place(&f, func, p)?;
                    unsafe { *to = v }
                },
                Inst::OpenRegion(d, o) => {
                    let t = self.opnd_type(func, o);
                    let cap = int(&self.val(&f, func, o, t));
                    if cap < 0 { return fail(format!("una región no puede tener {cap} bytes")); }
                    set!(d, V::Q(Rc::new(Book { cap: cap as u64, used: AtomicU64::new(0) })))
                }
                Inst::MakeRegional(d, p) => {
                    let V::Q(book) = at!(p) else { unreachable!("región") };
                    let v = V::G(Box::new([V::A(Box::default()), V::H(Box::new(Room { book: book.clone(), at: 0, room: 0 }))]));
                    set!(d, v)
                }
                Inst::Room(d, p, n) => {
                    let (place, t) = self.place(&f, func, p)?;
                    let nt = self.opnd_type(func, n);
                    let n = int(&self.val(&f, func, n, nt));
                    let v = if let TyDef::List(_) = self.def(t) {
                        // Si no cabe, el fallo es el mismo que al llenarla.
                        if limited { self.burn(n.max(0) as u64 / 16)?; }
                        if let V::A(items) = unsafe { &mut *place } && let Ok(n) = usize::try_from(n) && items.try_reserve(n).is_err() { self.host.out_of_memory(); }
                        V::I(1)
                    } else { truth(self.room(unsafe { &mut *place }, t, n)) };
                    set!(d, v)
                }
                Inst::Raw(d, op, p, v) => {
                    // De este lugar solo interesa el tipo.
                    if op.of_type() && let Some(p) = p {
                        let t = func.locals[p.base as usize].ty;
                        let (size, align) = layout(&self.p.types, t);
                        set!(d, V::I(match op { RawOp::Size => size, RawOp::Align => align, RawOp::Offset(i) => offset(&self.p.types, t, *i), _ => unreachable!() } as i64));
                        continue;
                    }
                    if *op == RawOp::Fence { fence(SeqCst); }
                    let Some(p) = p else { set!(d, if *op == RawOp::Empty { V::M(Box::default()) } else { V::I(0) }); continue };
                    let (place, t) = self.place(&f, func, p)?;
                    // `List.Capacity` y `List.TryReserve`.
                    if let TyDef::List(_) = self.def(t) {
                        if *op == RawOp::TryRoom {
                            let nt = self.opnd_type(func, &v[0]);
                            let n = int(&self.val(&f, func, &v[0], nt)).max(0);
                            if limited { self.burn(n as u64 / 16)?; }
                            let V::A(items) = (unsafe { &mut *place }) else { unreachable!("lista") };
                            set!(d, truth(usize::try_from(n).is_ok_and(|n| items.try_reserve(n).is_ok())));
                            continue;
                        }
                        set!(d, V::I(if let V::A(items) = unsafe { &*place } { items.capacity() as i64 } else { 0 }));
                        continue;
                    }
                    if let TyDef::Int(_) = self.def(t) {
                        let mut arg = |i: usize| self.val(&f, func, &v[i], t);
                        let (x, y) = (if v.is_empty() { V::I(0) } else { arg(0) }, if v.len() > 1 { arg(1) } else { V::I(0) });
                        let atom = atom(unsafe { &mut *place });
                        let old = match op {
                            RawOp::AtomLoad => atom.load(SeqCst),
                            RawOp::AtomStore => { atom.store(int(&x), SeqCst); 0 }
                            RawOp::AtomCas => atom.compare_exchange(int(&x), int(&y), SeqCst, SeqCst).unwrap_or_else(|now| now),
                            RawOp::AtomAdd | RawOp::AtomSub => {
                                let by = if *op == RawOp::AtomAdd { Bin::Add } else { Bin::Sub };
                                let mut old = atom.load(SeqCst);
                                loop {
                                    let new = int(&self.binary(by, V::I(old), clone(&x), t)?);
                                    match atom.compare_exchange_weak(old, new, SeqCst, SeqCst) { Ok(_) => break old, Err(now) => old = now }
                                }
                            }
                            _ => unreachable!("atómico"),
                        };
                        set!(d, V::I(old));
                        continue;
                    }
                    let TyDef::Raw(e) = self.def(t) else { unreachable!("bloque") };
                    let mut ops = vec![];
                    for (i, o) in v.iter().enumerate() { let t = if *op == RawOp::Init && i == 1 { *e } else { self.opnd_type(func, o) }; ops.push(self.val(&f, func, o, t)); }
                    if limited && matches!(op, RawOp::Reserve | RawOp::Resize) { self.burn(int(&ops[0]) as u64)?; }
                    let V::M(b) = (unsafe { &mut *place }) else { unreachable!("bloque") };
                    let (r, gone) = self.raw(*op, b, ops, *e)?;
                    if gone { unsafe { *place = V::Nil } }
                    set!(d, r)
                }
                Inst::Left(d, p) => {
                    let V::Q(book) = at!(p) else { unreachable!("región") };
                    set!(d, V::I(book.left() as i64))
                }
                Inst::Drop(p) => {
                    let (from, t) = self.place(&f, func, p)?;
                    if let TyDef::Future(_) = self.def(t) {
                        // Lo suelta la función que lo hizo.
                        let V::Gen(g) = (unsafe { &*from }) else { continue };
                        let closer = self.p.funcs[g.func as usize].task.and_then(|t| t.closer).expect("quien suelta un futuro");
                        if stack.len() >= self.frames { return self.too_deep(); }
                        let sink: *mut V = &mut *self.sink;
                        let next = self.frame(closer, sink);
                        for i in 0..self.p.funcs[closer as usize].locals.len() { unsafe { *next.locals.add(i) = if i == 0 { V::P(from) } else { V::Nil } } }
                        stack.push(std::mem::replace(&mut f, next));
                        func = &self.p.funcs[closer as usize];
                        continue;
                    }
                    if self.drops[t as usize] { let v = unsafe { std::mem::replace(&mut *from, V::Nil) }; self.drop(v, t); }
                }
                // Con enteros de 64 bits, lo de casi siempre.
                Inst::Bin(d, op, a, b, t) if let TyDef::Int(IntKind::I64) = self.def(*t) && let Some(v) = {
                    let get = |o: &Opnd| match o { Opnd::Const(Const::Int(x)) => *x as i64, Opnd::Local(x) => int(unsafe { &*l(x) }), _ => unreachable!("entero") };
                    plain(*op, get(a), get(b))
                } => set!(d, V::I(v)),
                Inst::Bin(d, op, a, b, t) => {
                    let (a, b) = (self.val(&f, func, a, *t), self.val(&f, func, b, *t));
                    set!(d, self.binary(*op, a, b, *t)?)
                }
                Inst::Un(d, Un::Not, a, t) => { let v = V::I(i64::from(int(&self.val(&f, func, a, *t)) == 0)); set!(d, v) }
                Inst::Un(d, Un::Neg, a, t) => {
                    let v = match (self.val(&f, func, a, *t), self.def(*t)) {
                        (V::F(x), _) => V::F(-x),
                        (V::I(x), TyDef::Int(k)) => fit(*k, -wide(*k, x), "negar")?,
                        _ => unreachable!("negación"),
                    };
                    set!(d, v)
                }
                Inst::Trunc(d, a, from) => { let v = self.val(&f, func, a, *from); if let TyDef::Int(k) = self.def(ty(d)) { set!(d, V::I(low_bits(*k, int(&v) as u64))) } }
                Inst::Cast(d, a, from) => { let v = self.val(&f, func, a, *from); set!(d, self.cast(v, *from, ty(d))?) }
                Inst::Eq(d, a, b) => {
                    let (a, t) = self.place(&f, func, a)?;
                    let b = at!(b);
                    let v = V::I(i64::from(self.eq(t, unsafe { &*a }, b)));
                    set!(d, v)
                }
                Inst::Cmp(d, a, b) => {
                    let (a, t) = self.place(&f, func, a)?;
                    let b = at!(b);
                    let v = V::I(self.cmp(t, unsafe { &*a }, b) as i64);
                    set!(d, v)
                }
                Inst::Hash(d, p) => {
                    let (at, t) = self.place(&f, func, p)?;
                    let mut h = Mix::new();
                    self.hash(t, unsafe { &*at }, &mut h);
                    set!(d, V::I(h.end() as i64))
                }
                Inst::Format(d, p) => {
                    let (at, t) = self.place(&f, func, p)?;
                    let v = match unsafe { &*at } {
                        V::S(s) => V::S(s.clone()),
                        v => { let mut s = String::new(); self.format(t, v, &mut s); V::S(Rc::new(s)) }
                    };
                    set!(d, v)
                }
                Inst::Concat(d, parts) => {
                    if limited { let mut n = 1; for p in parts { n += text(at!(p)).len() as u64 / 16; } self.burn(n)?; }
                    let mut s = String::new();
                    // `t = "{t}…"`: si lo siguiente es soltar el primero, se amplía en su sitio.
                    let first = parts.first().filter(|p| p.proj.is_empty() && matches!(func.code.get(pc + 1), Some(Inst::Drop(q)) if q == *p) && !parts[1..].contains(p));
                    if let Some(p) = first && let V::S(own) = unsafe { &mut *l(&p.base) } && let Some(own) = Rc::get_mut(own) { s = std::mem::take(own); }
                    for p in &parts[usize::from(!s.is_empty())..] { s.push_str(text(at!(p))); }
                    set!(d, V::S(Rc::new(s)))
                }
                Inst::MakeStruct(d, ops) => {
                    if let TyDef::Shared(e) = self.def(ty(d)) {
                        let v = self.val(&f, func, &ops[0], *e);
                        set!(d, V::C(Rc::new(UnsafeCell::new(v))));
                        continue;
                    }
                    if let TyDef::Common(e) = self.def(ty(d)) {
                        let v = V::G(Box::new([self.val(&f, func, &ops[0], *e), V::I(0)]));
                        set!(d, V::C(Rc::new(UnsafeCell::new(v))));
                        continue;
                    }
                    if let TyDef::Array(e, n) = self.def(ty(d)) {
                        let v = if ops.is_empty() { (0..*n).map(|_| V::Nil).collect() } else { ops.iter().map(|o| self.val(&f, func, o, *e)).collect() };
                        set!(d, V::A(Box::new(v)));
                        continue;
                    }
                    let TyDef::Struct { fields, .. } = self.def(ty(d)) else { unreachable!("MakeStruct") };
                    let v = ops.iter().zip(fields).map(|(o, (_, t))| self.val(&f, func, o, *t)).collect();
                    set!(d, V::G(v))
                }
                Inst::MakeEnum(d, tag, ops) => {
                    let TyDef::Enum { variants, .. } = self.def(ty(d)) else { unreachable!("MakeEnum") };
                    let v = ops.iter().zip(&variants[*tag as usize].1).map(|(o, t)| self.val(&f, func, o, *t)).collect();
                    set!(d, V::E(*tag, v))
                }
                Inst::MakeList(d, ops) => {
                    let TyDef::List(e) = self.def(ty(d)) else { unreachable!("MakeList") };
                    let v = ops.iter().map(|o| self.val(&f, func, o, *e)).collect();
                    set!(d, V::A(Box::new(v)))
                }
                Inst::MakeClosure(d, args) => {
                    let TyDef::Closure { caps, .. } = self.def(ty(d)) else { unreachable!("MakeClosure") };
                    let mut v = Vec::with_capacity(args.len());
                    for (a, (_, _, t)) in args.iter().zip(caps) { v.push(self.arg(&f, func, a, *t)?); }
                    set!(d, V::G(v.into()))
                }
                Inst::MakeGen(d, args) => {
                    let TyDef::Gen { func: body, .. } = self.def(ty(d)) else { unreachable!("MakeGen") };
                    let target = &self.p.funcs[*body as usize];
                    let mut locals: Box<[V]> = target.locals.iter().map(|_| V::Nil).collect();
                    for (i, a) in args.iter().enumerate() { locals[i] = self.arg(&f, func, a, target.locals[i].ty)?; }
                    set!(d, V::Gen(Box::new(GenFrame { func: *body, pc: 0, done: false, busy: false, locals, before: vec![] })))
                }
                Inst::MakeFuture(d, body, args, _) => {
                    let target = &self.p.funcs[*body as usize];
                    let mut locals: Box<[V]> = target.locals.iter().map(|_| V::Nil).collect();
                    for (i, a) in args.iter().enumerate() { locals[i] = self.arg(&f, func, a, target.locals[i].ty)?; }
                    set!(d, V::Gen(Box::new(GenFrame { func: *body, pc: 0, done: false, busy: false, locals, before: vec![] })))
                }
                Inst::Poll(d, p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::Gen(g) = (unsafe { &mut *place }) else { unreachable!("futuro vacío") };
                    if g.done { set!(d, truth(false)); continue; }
                    if stack.len() >= self.frames { return self.too_deep(); }
                    let next = Frame { func: g.func, pc: g.pc, locals: g.locals.as_mut_ptr(), dest: l(d), gen_: &mut **g, chunk: 0, top: 0 };
                    func = &self.p.funcs[g.func as usize];
                    g.busy = true;
                    stack.push(std::mem::replace(&mut f, next));
                }
                Inst::Finish(d, p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::Gen(mut g) = (unsafe { std::mem::replace(&mut *place, V::Nil) }) else { unreachable!("futuro vacío") };
                    let at = self.p.funcs[g.func as usize].task.expect("futuro").result as usize;
                    let v = std::mem::replace(unsafe { &mut *deref(&mut g.locals[at]) }, V::Nil);
                    set!(d, if let TyDef::Unit = self.def(ty(d)) { V::I(0) } else { v })
                }
                Inst::Keep(id, o) => {
                    let id = int(&self.val(&f, func, id, 0));
                    let t = self.opnd_type(func, o);
                    let v = self.val(&f, func, o, t);
                    self.host.tasks.keep(id, v);
                }
                Inst::Fetch(d, id) => {
                    let id = int(&self.val(&f, func, id, 0));
                    let v = self.host.tasks.fetch(id).unwrap_or(V::Nil);
                    set!(d, v)
                }
                Inst::Runs(..) => {}
                Inst::Lock(d, p) => {
                    let V::C(x) = at!(p) else { unreachable!("Lock") };
                    let V::G(parts) = (unsafe { &mut *x.get() }) else { unreachable!("Lock") };
                    let (door, me) = (atom(&mut parts[1]), self.host.tasks.home() + 1);
                    let mut turns = 0;
                    // Con varios hilos puede tenerlo otro: es un momento, porque nadie espera con uno abierto.
                    let mut change = false;
                    while let Err(who) = door.compare_exchange(0, me, SeqCst, SeqCst) {
                        if who == me { return fail("este `Mutex` ya está abierto aquí"); }
                        change = bell && (homes.as_ref().is_some_and(|h| h.halted().load(Relaxed)) || hot.as_ref().is_some_and(|h| h.turn() != self.turn));
                        if change { break; }
                        turns += 1;
                        if turns > 100 { std::thread::yield_now(); } else { std::hint::spin_loop(); }
                    }
                    // Fuera de la espera: `watch!` vuelve a empezar la instrucción, que aún no ha abierto nada.
                    if change { watch!(pc); f.pc = pc; continue; }
                    let v = V::C(x.clone());
                    set!(d, v);
                    watch!(f.pc);
                }
                Inst::Last(d, p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::C(x) = (unsafe { &*place }) else { unreachable!("Last") };
                    let last = Rc::strong_count(x) == 1;
                    if !last { unsafe { *place = V::Nil } }
                    set!(d, truth(last))
                }
                Inst::Live(d, p) => { let v = truth(!matches!(at!(p), V::Nil)); set!(d, v) }
                Inst::Tag(d, p) => {
                    let V::E(tag, _) = at!(p) else { unreachable!("etiqueta") };
                    set!(d, V::I(i64::from(*tag)))
                }
                Inst::Call(d, callee, args) => {
                    if let Some(q) = self.quick.get(*callee as usize).copied().flatten() {
                        // Si ningún argumento puede fallar, ni se miran.
                        if let quick::Quick::Same(x) = q && args.iter().all(|a| !matches!(a, Arg::Ref(p) if !p.proj.is_empty())) { set!(d, V::I(x)); continue; }
                        // El primero es siempre el texto; los demás, según cuál.
                        let number = Cell::new(V::Nil);
                        let v = |i: usize| match args.get(i) {
                            Some(Arg::Ref(p)) => self.place(&f, func, p).map(|x| x.0 as *const V),
                            Some(Arg::Val(Opnd::Local(x))) => Ok(l(x) as *const V),
                            Some(Arg::Val(Opnd::Const(Const::Int(x)))) => { number.set(V::I(*x as i64)); Ok(number.as_ptr() as *const V) }
                            _ => Ok(std::ptr::null()),
                        };
                        let (a, b, c) = (v(0)?, v(1)?, v(2)?);
                        // SAFETY: son lugares vivos de esta llamada, y solo se leen.
                        if let Some(v) = unsafe { quick::call(q, a.as_ref(), b.as_ref(), c.as_ref()) } { set!(d, v); continue; }
                    }
                    if limited { self.burn(1)?; }
                    watch!(pc);
                    if stack.len() >= self.frames {
                        *at = self.p.funcs[*callee as usize].locs.first().copied().unwrap_or_default();
                        return self.too_deep();
                    }
                    let target = &self.p.funcs[*callee as usize];
                    let next = self.frame(*callee, l(d));
                    for (i, slot) in target.locals.iter().enumerate() {
                        let v = match args.get(i) { Some(a) => self.arg(&f, func, a, slot.ty)?, None => V::Nil };
                        unsafe { put(next.locals.add(i), v) }
                    }
                    stack.push(std::mem::replace(&mut f, next));
                    func = target;
                }
                Inst::CallC(..) => unreachable!("las librerías de C solo van en nativo"),
                // Las dos que más se llaman, sin rodeos.
                Inst::CallExt(d, name, args) if let ("text_byte_len", [Arg::Ref(p)]) | ("text_byte_at", [Arg::Ref(p), Arg::Val(_)]) = (name.as_str(), args.as_slice()) => {
                    if limited { self.burn(1)?; }
                    let at = match args.get(1) { Some(Arg::Val(Opnd::Local(x))) => int(unsafe { &*l(x) }), Some(Arg::Val(Opnd::Const(Const::Int(x)))) => *x as i64, _ => -1 };
                    let V::S(s) = at!(p) else { unreachable!("texto") };
                    let v = if args.len() == 1 { s.len() as i64 } else { usize::try_from(at).ok().and_then(|at| s.as_bytes().get(at)).map_or(-1, |b| i64::from(*b)) };
                    set!(d, V::I(v))
                }
                // Sin pasar toda la lista a bytes y de vuelta.
                Inst::CallExt(d, name, args) if let ("bytes_append", [Arg::Ref(to), Arg::Ref(p), from, end]) = (name.as_str(), args.as_slice()) => {
                    let mut at = [from, end].map(|x| match x { Arg::Val(Opnd::Local(x)) => int(unsafe { &*l(x) }) as usize, Arg::Val(Opnd::Const(Const::Int(x))) => *x as usize, _ => unreachable!("índice") });
                    at.sort_unstable();
                    if limited { self.burn(1 + (at[1] - at[0]) as u64 / 16)?; }
                    let V::S(s) = at!(p) else { unreachable!("texto") };
                    let s = s.clone();
                    let (place, _) = self.place(&f, func, to)?;
                    let part = s.as_bytes()[at[0]..at[1]].iter().map(|b| V::I(i64::from(*b)));
                    match unsafe { &mut *place } { V::A(items) => items.extend(part), other => *other = V::A(Box::new(part.collect())) }
                    set!(d, V::I(0))
                }
                Inst::CallExt(d, name, args) => {
                    let (mut list, mut back) = std::mem::take(&mut self.spare);
                    // Un parámetro `edit` sale de su sitio y vuelve: así no se copia.
                    for (i, a) in args.iter().enumerate() {
                        let (v, t) = match a {
                            Arg::Val(o) => { let t = self.opnd_type(func, o); (self.val(&f, func, o, t), t) }
                            Arg::Ref(p) => {
                                let (place, t) = self.place(&f, func, p)?;
                                back.push((i, place, t));
                                // Unos bytes dejan aquí el sitio que tenían, que puede ser el que se reservó para leer.
                                if let TyDef::List(e) = self.def(t) && *self.def(*e) == TyDef::Int(IntKind::U8) && let V::A(items) = unsafe { &mut *place } {
                                    list.push(Ext::Bytes(items.drain(..).map(|v| int(&v) as u8).collect()));
                                    continue;
                                }
                                let v = unsafe { std::mem::replace(&mut *place, V::Nil) };
                                (v, t)
                            }
                        };
                        list.push(self.to_ext(t, v));
                    }
                    if limited {
                        // Esta reserva lo que se le pide.
                        let size = |e: &Ext| if let Ext::Str(s) = e { s.len() as u64 } else { 1 };
                        let n = match (name.as_str(), list.as_slice()) {
                            ("text_room", [_, Ext::Int(n)]) => (*n).max(0) as u64,
                            _ => list.iter().map(size).sum(),
                        };
                        self.burn(1 + n / 16)?;
                    }
                    if name == "task_hire" && let Ext::Int(id) = list[0] { self.hire(id); }
                    let call = rt::lookup(name).unwrap_or_else(|| panic!("falta la externa {name}"));
                    let r = match &hot {
                        Some(h) if alive::shows(name) => {
                            self.show(h, &mut f, stack, &mut back, false);
                            // Mientras espera, quien cambia los valores puede estar copiando este mismo texto, y sin hilos su cuenta no es atómica:
                            // el que se va a sustituir se suelta después.
                            let mut held = vec![];
                            if alive::waits(name) {
                                for (i, ..) in &back { if let Ext::Str(s) = &mut list[*i] { let own = Rc::new(String::clone(s)); held.push(std::mem::replace(s, own)); } }
                                h.gate.rest(self.seat);
                            }
                            let r = call(&mut list, self.host);
                            if alive::waits(name) { h.gate.back(self.seat); }
                            r
                        }
                        _ => call(&mut list, self.host),
                    };
                    for (i, place, t) in back.drain(..) {
                        let x = std::mem::replace(&mut list[i], Ext::Unit);
                        match (unsafe { &mut *place }, &x) {
                            (V::A(items), Ext::Bytes(bytes)) => { items.clear(); items.extend(bytes.iter().map(|b| V::I(i64::from(*b)))); }
                            (to, _) => *to = self.from_ext(t, x),
                        }
                    }
                    list.clear();
                    self.spare = (list, back);
                    let v = self.from_ext(ty(d), r);
                    set!(d, v);
                    // Lo que llega de otro hilo puede ser de un programa más nuevo.
                    watch!(f.pc);
                }
                Inst::Next(d, p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::Gen(g) = (unsafe { &mut *place }) else { unreachable!("generador") };
                    if g.done { set!(d, V::E(0, Box::default())) } else {
                        if stack.len() >= self.frames { return self.too_deep(); }
                        let next = Frame { func: g.func, pc: g.pc, locals: g.locals.as_mut_ptr(), dest: l(d), gen_: &mut **g, chunk: 0, top: 0 };
                        func = &self.p.funcs[g.func as usize];
                        g.busy = true;
                        stack.push(std::mem::replace(&mut f, next));
                    }
                }
                Inst::Unique(p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::C(x) = (unsafe { &mut *place }) else { unreachable!("Unique") };
                    if Rc::strong_count(x) > 1 {
                        if limited { self.burn(Self::weight(shared(x)))?; }
                        let own = clone(shared(x));
                        *x = Rc::new(UnsafeCell::new(own));
                    }
                }
                Inst::Alone(d, p) => { let V::C(x) = at!(p) else { unreachable!("Alone") }; let one = Rc::strong_count(x) == 1; set!(d, truth(one)) }
                Inst::Len(d, p) => {
                    let n = items(at!(p)).len();
                    set!(d, V::I(n as i64))
                }
                Inst::Push(p, o) => {
                    let (place, t) = self.place(&f, func, p)?;
                    if let TyDef::Regional(a) = self.def(t) {
                        let TyDef::List(e) = self.def(*a) else { unreachable!("Push") };
                        let at = unsafe { &mut *place };
                        if !self.room(at, t, 1) { return fail(self.full(at)); }
                        let v = self.val(&f, func, o, *e);
                        let V::A(items) = (unsafe { &mut *child(at, 0) }) else { unreachable!("Push") };
                        items.push(v);
                        continue;
                    }
                    let TyDef::List(e) = self.def(t) else { unreachable!("Push") };
                    let v = self.val(&f, func, o, *e);
                    match unsafe { &mut *place } { V::A(items) => items.push(v), slot => *slot = V::A(Box::new(vec![v])) }
                }
                Inst::Extend(p, q) => {
                    let (place, t) = self.place(&f, func, p)?;
                    let more: Vec<V> = items(at!(q)).iter().map(clone).collect();
                    if limited { self.burn(more.iter().map(Self::weight).sum())?; }
                    let place = if let TyDef::Regional(_) = self.def(t) {
                        let at = unsafe { &mut *place };
                        if !self.room(at, t, more.len() as i64) { return fail(self.full(at)); }
                        child(at, 0)
                    } else { place };
                    match unsafe { &mut *place } { V::A(items) => items.extend(more), slot => *slot = V::A(Box::new(more)) }
                }
                Inst::Pop(d, p) => {
                    let (place, _) = self.place(&f, func, p)?;
                    let V::A(items) = (unsafe { &mut *place }) else { unreachable!("Pop") };
                    let v = match items.pop() { Some(v) => V::E(1, Box::new([v])), None => V::E(0, Box::default()) };
                    set!(d, v)
                }
                Inst::Print(p) => {
                    let (at, t) = self.place(&f, func, p)?;
                    let out = match unsafe { &*at } {
                        V::S(s) => self.host.print(s, true),
                        v => { let mut s = String::new(); self.format(t, v, &mut s); self.host.print(&s, true) }
                    };
                    if out.is_err() { self.host.nobody(); }
                }
                Inst::Jump(to) => {
                    if limited { self.burn(1)?; }
                    watch!(pc);
                    f.pc = *to as usize;
                    if !self.old.is_empty() && f.pc <= pc && self.old[f.func as usize] && self.cross(&mut f) { func = &self.p.funcs[f.func as usize]; }
                }
                Inst::Br(c, yes, no) => {
                    let c = match c { Opnd::Local(x) => int(unsafe { &*l(x) }) != 0, Opnd::Const(c) => matches!(c, Const::Bool(true)) };
                    f.pc = if c { *yes } else { *no } as usize;
                }
                Inst::Ret(o) => {
                    let v = if f.gen_.is_null() { self.val(&f, func, o, func.ret) } else {
                        // SAFETY: el generador sigue en su lugar; quien llamó lo tiene prestado.
                        unsafe { ((*f.gen_).done, (*f.gen_).busy) = (true, false) }
                        if func.task.is_some() { V::I(0) } else { V::E(0, Box::default()) }
                    };
                    self.release(&f);
                    unsafe { put(f.dest, v) }
                    let Some(back) = stack.pop() else { return Ok(()) };
                    f = back;
                    func = &self.p.funcs[f.func as usize];
                }
                Inst::Yield(o) if f.gen_.is_null() => {
                    let t = self.opnd_type(func, o);
                    self.paused = Some(t);
                    let v = self.val(&f, func, o, t);
                    unsafe { *f.dest = v }
                    return Ok(());
                }
                Inst::Yield(o) => {
                    let v = self.val(&f, func, o, func.generator.unwrap_or(func.ret));
                    unsafe { ((*f.gen_).pc, (*f.gen_).busy) = (f.pc, false); *f.dest = if func.task.is_some() { V::I(1) } else { V::E(1, Box::new([v])) } }
                    f = stack.pop().expect("generador sin quien lo reanude");
                    func = &self.p.funcs[f.func as usize];
                }
                Inst::Fault(o) => {
                    let t = self.opnd_type(func, o);
                    let v = self.val(&f, func, o, t);
                    return fail(text(&v));
                }
            }
        }
    }

    /// Este hilo va a seguir los cambios de `hot`, desde el programa que hay ahora.
    fn follow(&mut self, hot: Option<Arc<Hot>>, came: bool) {
        let Some(h) = &hot else { return };
        self.sit(h, came);
        self.host.tasks.gate = Some((h.clone(), self.seat));
        let turn = h.turn();
        self.take_on(h.now(), turn);
        self.hot = hot;
    }
    /// Todo a la vez. Los valores no cambian: cada tipo y cada función siguen teniendo su número.
    fn take_on(&mut self, v: Arc<Version>, turn: u64) {
        // SAFETY: `held` lo tiene mientras se use, y una vez más.
        self.p = unsafe { &*Arc::as_ptr(&v.program) };
        self.turn = turn;
        // Van por la dirección del texto, que es la del programa de antes.
        self.strings.clear();
        self.drops = (0..self.p.types.len()).map(|t| self.p.needs_drop(t as T)).collect();
        self.resources = self.p.types.iter().any(|t| matches!(t, TyDef::Resource(_)));
        self.quick = quick::find(self.p);
        if self.p.threads && self.halt.is_none() { share::many(); self.halt = Some(self.host.tasks.homes().clone()); }
        self.old = if v.past.is_empty() { vec![] } else { (0..self.p.funcs.len()).map(|f| v.past.contains_key(&(f as F))).collect() };
        self.stuck.clear();
        self.held = [Some(v), self.held[0].take()];
    }
    /// Pasa al programa nuevo. `f` y `pc`: por dónde va este hilo.
    #[cold]
    #[inline(never)]
    fn renew(&mut self, hot: &Hot, top: &mut Frame, here: bool, stack: &mut Vec<Frame>) {
        // Se van a cambiar valores: se espera aquí. Puede volver en otra función.
        if hot.gate.stopping() {
            self.show(hot, top, stack, std::ptr::null_mut(), here);
            hot.gate.rest(self.seat);
            hot.gate.back(self.seat);
        }
        let turn = hot.turn();
        let v = hot.now();
        if self.held[0].as_ref().is_some_and(|x| Arc::ptr_eq(x, &v)) { self.turn = turn; return; }
        let (f, pc) = (top.func, top.pc);
        let before = std::mem::take(&mut self.old);
        // Lo que está a medias fuera de un bucle acaba con su código. Los bucles lo intentan en su próxima vuelta.
        for (g, pc) in stack.iter().map(|s| (s.func, s.pc)).chain([(f, pc)]) {
            // Lo que llama un bucle acaba antes que él.
            if crate::hot::looping(&v.program.funcs[g as usize], pc) { break; }
            if v.past.contains_key(&g) && before.get(g as usize) != Some(&true) { hot.keeps(&v, g, if g == v.program.main { "no está en un bucle, y nadie la va a llamar otra vez" } else { "no está en un bucle" }); }
        }
        self.take_on(v, turn);
        self.clean(hot);
    }
    /// Al empezar una vuelta de un bucle de una función que ya tiene otra: sigue en el mismo sitio de la nueva, si puede.
    #[cold]
    #[inline(never)]
    fn cross(&mut self, f: &mut Frame) -> bool {
        let here = (f.func, f.pc);
        if let Some(n) = self.stuck.get_mut(&here) {
            *n = n.saturating_add(1);
            // Un generador casi siempre acaba enseguida, y el siguiente ya es de los nuevos.
            if *n == 100 && self.p.funcs[f.func as usize].generator.is_some() && let (Some(h), Some(v)) = (&self.hot, &self.held[0]) { h.keeps(v, f.func, "un generador a medias acaba como empezó"); }
            return false;
        }
        let (v, hot) = (self.held[0].clone().expect("hay cambios"), self.hot.clone().expect("hay cambios"));
        let func = &self.p.funcs[f.func as usize];
        if func.generator.is_some() && func.task.is_none() {
            self.stuck.insert(here, 0);
            return false;
        }
        let entries = v.entries(f.func);
        // SAFETY: son los locales de la llamada en marcha.
        let at = |l: L| unsafe { &*deref(f.locals.add(l as usize)) };
        let fits = entries.get(&f.pc).ok_or_else(|| "no se sabe por dónde seguir".to_owned()).and_then(|x| x.as_ref().map_err(Clone::clone)).and_then(|x| {
            if let Some(m) = x.must.iter().find(|m| matches!(at(m.0), V::Nil)) { return Err(format!("el bucle usa `{}`, que se crea antes de entrar en él", m.1)); }
            // Lo que la función nueva no conoce no tendría quien lo cerrase.
            for (l, d) in func.locals.iter().enumerate() {
                let l = l as L;
                if d.is_ref || !self.drops[d.ty as usize] || x.pairs.iter().any(|p| p.0 == l) || self.empty(d.ty, at(l)) || !crate::hot::closes(&self.p.types, d.ty) { continue; }
                return Err(match &d.name { Some(n) => format!("la función nueva no tiene `{n}`, y hay que cerrarlo"), None => "el bucle tiene a medias algo que hay que cerrar".into() });
            }
            Ok(x)
        });
        let x = match fits { Ok(x) => x, Err(why) => {
            self.stuck.insert(here, 0);
            if !crate::hot::later(func, &entries, f.pc) { hot.keeps(&v, f.func, &why); }
            return false;
        } };
        let to = v.past[&f.func];
        let new = &self.p.funcs[to as usize];
        // Los locales de antes se quedan donde están, porque puede haber referencias a ellos; los nuevos son otro nombre de los que siguen.
        let fresh: Vec<V> = {
            let mut all: Vec<V> = new.locals.iter().map(|_| V::Nil).collect();
            // SAFETY: como arriba.
            for (a, b) in &x.pairs { all[*b as usize] = unsafe { let from = f.locals.add(*a as usize); if new.locals[*b as usize].is_ref { clone_ref(&*from) } else { V::P(deref(from)) } }; }
            all
        };
        f.locals = if f.gen_.is_null() {
            let next = self.frame(to, f.dest);
            for (i, v) in fresh.into_iter().enumerate() { unsafe { *next.locals.add(i) = v } }
            next.locals
        } else {
            // SAFETY: un generador que está en marcha sigue en su sitio.
            let g = unsafe { &mut *f.gen_ };
            g.func = to;
            let old = std::mem::replace(&mut g.locals, fresh.into());
            g.before.push(old);
            g.locals.as_mut_ptr()
        };
        (f.func, f.pc) = (to, x.to);
        true
    }
    /// ¿No queda nada que soltar? Un valor sin limpieza propia puede tener ya vacías todas sus partes.
    fn empty(&self, t: T, v: &V) -> bool {
        match (v, self.def(t)) {
            (V::Nil, _) => true,
            (V::G(all), TyDef::Struct { close: false, .. } | TyDef::Closure { .. }) => all.iter().enumerate().all(|(i, v)| matches!(v, V::P(_)) || !self.drops[self.field(t, 0, i) as usize] || self.empty(self.field(t, 0, i), v)),
            (V::E(k, all), TyDef::Enum { close: false, .. }) => all.iter().enumerate().all(|(i, v)| !self.drops[self.field(t, *k, i) as usize] || self.empty(self.field(t, *k, i), v)),
            _ => false,
        }
    }

    fn opnd_type(&self, func: &Func, o: &Opnd) -> T {
        let find = |want: fn(&TyDef) -> bool| self.p.types.iter().position(want).unwrap_or(0) as T;
        match o {
            Opnd::Local(l) => func.locals[*l as usize].ty,
            Opnd::Const(Const::Unit) => find(|t| matches!(t, TyDef::Unit)),
            Opnd::Const(Const::Bool(_)) => find(|t| matches!(t, TyDef::Bool)),
            Opnd::Const(Const::Int(_)) => find(|t| matches!(t, TyDef::Int(IntKind::I64))),
            Opnd::Const(Const::Float(_)) => find(|t| matches!(t, TyDef::F64)),
            Opnd::Const(Const::Str(_)) => find(|t| matches!(t, TyDef::String)),
        }
    }
    /// Una constante que se lee donde está: su código solo monta valores, y se monta una vez.
    fn fixed(&mut self, g: F) -> *mut V {
        if !self.fixed.contains_key(&g) {
            let f = &self.p.funcs[g as usize];
            let mut made: Vec<V> = f.locals.iter().map(|_| V::Nil).collect();
            let ty = |l: L| f.locals[l as usize].ty;
            for i in &f.code {
                match i {
                    Inst::MakeList(l, ops) => { let e = self.field(ty(*l), 0, 0); made[*l as usize] = V::A(Box::new(ops.iter().map(|o| self.piece(&mut made, o, e)).collect())); }
                    Inst::Push(p, o) => { let e = self.field(ty(p.base), 0, 0); let v = self.piece(&mut made, o, e); if let V::A(items) = &mut made[p.base as usize] { items.push(v); } }
                    Inst::MakeStruct(l, ops) => {
                        let parts: Vec<V> = ops.iter().enumerate().map(|(k, o)| { let t = self.field(ty(*l), 0, k); self.piece(&mut made, o, t) }).collect();
                        made[*l as usize] = if let TyDef::Array(..) = self.def(ty(*l)) { V::A(Box::new(parts)) } else { V::G(parts.into()) };
                    }
                    Inst::MakeEnum(l, v, ops) => made[*l as usize] = V::E(*v, ops.iter().enumerate().map(|(k, o)| { let t = self.field(ty(*l), *v, k); self.piece(&mut made, o, t) }).collect()),
                    Inst::Ret(o) => { let v = self.piece(&mut made, o, f.ret); self.fixed.insert(g, Box::new(v)); break; }
                    _ => unreachable!("constante sin calcular"),
                }
            }
        }
        &mut **self.fixed.get_mut(&g).expect("recién puesta")
    }
    fn piece(&mut self, made: &mut [V], o: &Opnd, t: T) -> V { match o { Opnd::Const(c) => self.constant(c, t), Opnd::Local(l) => std::mem::take(&mut made[*l as usize]) } }
    fn constant(&mut self, c: &Const, t: T) -> V {
        let float = |x: f64| V::F(if matches!(self.p.types[t as usize], TyDef::F32) { x as f32 as f64 } else { x });
        match c {
            Const::Unit => V::I(0),
            Const::Bool(b) => V::I(i64::from(*b)),
            Const::Int(v) if matches!(self.def(t), TyDef::F32 | TyDef::F64) => float(*v as f64),
            Const::Int(v) => V::I(*v as i64),
            Const::Float(x) => float(*x),
            Const::Str(s) => V::S(self.strings.entry(s.as_ptr()).or_insert_with(|| Rc::new(s.clone())).clone()),
        }
    }
    fn val(&mut self, f: &Frame, func: &Func, o: &Opnd, t: T) -> V {
        match o {
            Opnd::Const(c) => self.constant(c, t),
            Opnd::Local(l) => {
                // SAFETY: local vivo de la llamada en curso.
                let at = unsafe { &mut *deref(f.locals.add(*l as usize)) };
                match at {
                    V::I(x) => V::I(*x),
                    V::F(x) => V::F(*x),
                    _ if self.drops[func.locals[*l as usize].ty as usize] => std::mem::replace(at, V::Nil),
                    _ => clone(at),
                }
            }
        }
    }
    fn arg(&mut self, f: &Frame, func: &Func, a: &Arg, t: T) -> R<V> {
        Ok(match a { Arg::Val(o) => self.val(f, func, o, t), Arg::Ref(p) => V::P(self.place(f, func, p)?.0) })
    }
    fn place(&self, f: &Frame, func: &Func, p: &Place) -> R<(*mut V, T)> {
        // SAFETY: igual que en `execute`; cada paso baja a un hijo del lugar anterior.
        let mut at = unsafe { deref(f.locals.add(p.base as usize)) };
        let mut t = func.locals[p.base as usize].ty;
        for step in &p.proj {
            let v = unsafe { &mut *at };
            (at, t) = match (step, self.def(t)) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => (child(v, *i), fields[*i as usize].1),
                (Proj::Field(i), TyDef::Closure { caps, .. }) => (child(v, *i), caps[*i as usize].2),
                (Proj::Field(i), TyDef::Gen { func, .. }) => {
                    let V::Gen(g) = v else { unreachable!("generador") };
                    (unsafe { deref(&mut g.locals[*i as usize]) }, self.p.funcs[*func as usize].locals[*i as usize].ty)
                }
                (Proj::Payload(_, i), TyDef::Enum { variants, .. }) => {
                    let Proj::Payload(tag, _) = step else { unreachable!() };
                    // Lo prestado como `dyn` está en otro sitio.
                    (unsafe { deref(child(v, *i)) }, variants[*tag as usize].1[*i as usize])
                }
                (Proj::Field(0), TyDef::Regional(a)) => (child(v, 0), *a),
                (Proj::Field(0), TyDef::Held(e) | TyDef::Common(e)) => { let V::C(x) = v else { unreachable!("Held") }; (child(unsafe { &mut *x.get() }, 0), *e) }
                (Proj::Field(0), TyDef::Shared(e)) => { let V::C(x) = v else { unreachable!("Shared") }; (x.get(), *e) }
                (Proj::Index(o) | Proj::At(o), TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _)) => {
                    let index = match o {
                        Opnd::Const(Const::Int(x)) => *x,
                        Opnd::Const(c) => unreachable!("índice {c:?}"),
                        Opnd::Local(l) => {
                            let x = int(unsafe { &*deref(f.locals.add(*l as usize)) });
                            match self.def(func.locals[*l as usize].ty) { TyDef::Int(k) => wide(*k, x), _ => i128::from(x) }
                        }
                    };
                    let empty = &mut vec![];
                    // SAFETY: lo que mira una vista sigue en su sitio mientras exista.
                    let items = match v { V::A(items) => &mut ***items, V::W(p, n) => unsafe { std::slice::from_raw_parts_mut(if *n == 0 { std::ptr::dangling_mut() } else { *p }, *n) }, _ => &mut **empty };
                    let n = items.len();
                    match usize::try_from(index).ok().and_then(|i| items.get_mut(i)) {
                        Some(item) => (item as *mut V, *e),
                        None => return fail(format!("índice {index} fuera de rango (longitud {n})")),
                    }
                }
                (Proj::Index(o) | Proj::At(o), TyDef::Raw(e)) => {
                    let i = match o { Opnd::Const(Const::Int(x)) => *x as i64, Opnd::Const(c) => unreachable!("índice {c:?}"), Opnd::Local(l) => int(unsafe { &*deref(f.locals.add(*l as usize)) }) };
                    let V::M(b) = v else { unreachable!("bloque") };
                    match b.get(i) { Ok(v) => (v as *mut V, *e), Err(m) => return fail(m) }
                }
                (step, ty) => unreachable!("proyección {step:?} de {ty:?}"),
            };
            at = unsafe { deref(at) };
        }
        Ok((at, t))
    }

    fn loose(&self) -> std::sync::MutexGuard<'_, crate::raw::Loose<V>> { self.shared.loose.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    /// Una operación con un bloque. `true`: el bloque ya no existe.
    fn raw(&self, op: RawOp, b: &mut Block<V>, ops: Vec<V>, e: T) -> R<(V, bool)> {
        let mut ops = ops.into_iter();
        let mut n = || int(&ops.next().expect("operando"));
        Ok((match op {
            RawOp::Reserve => truth(b.reserve(n(), layout(&self.p.types, e).0)),
            RawOp::Resize => match b.resize(n(), layout(&self.p.types, e).0) { Ok(x) => truth(x), Err(m) => return fail(m) },
            RawOp::Release if b.count() > 0 => return fail(format!("el bloque todavía tiene {} valores: sácalos antes de devolverlo", b.count())),
            RawOp::Release => return Ok((V::I(0), true)),
            RawOp::Capacity => V::I(b.cap),
            RawOp::IsLive => truth(b.is_live(n())),
            RawOp::Filled => V::I(b.filled()),
            RawOp::Init => { let i = n(); let v = ops.next().expect("operando"); if let Err(m) = b.init(i, v) { return fail(m); } V::I(0) }
            RawOp::Take => match b.take(n()) { Ok(v) => v, Err(m) => return fail(m) },
            RawOp::Span => { let (a, z) = (n(), n()); if let Err(m) = b.span(a, z) { return fail(m); } V::I(0) }
            RawOp::Source => V::I(b.source),
            RawOp::Mark => { let k = n(); if b.cap > 0 { b.source = k; } V::I(0) }
            RawOp::Disown => V::I(self.loose().add(b)),
            RawOp::Age => V::I(self.loose().age(n())),
            RawOp::Adopt => { let (i, age) = (n(), n()); if let Err(m) = self.loose().adopt(b, i, age) { return fail(m); } V::I(0) }
            RawOp::Lend(edit) => { let (i, age) = (n(), n()); if let Err(m) = self.loose().lend(b, i, age, edit) { return fail(m); } V::I(0) }
            RawOp::Return(edit) => { let i = n(); self.loose().back(b, i, edit); V::I(0) }
            _ => unreachable!("sin bloque"),
        }, false))
    }

    /// ¿Caben `extra` elementos más en esta lista de una región?
    fn room(&self, v: &mut V, t: T, extra: i64) -> bool {
        let TyDef::Regional(a) = self.def(t) else { unreachable!("región") };
        let TyDef::List(e) = self.def(*a) else { unreachable!("región") };
        let V::G(parts) = v else { unreachable!("región") };
        let [V::A(items), V::H(room)] = &mut **parts else { unreachable!("región") };
        room.find(items.len() as i64, extra, layout(&self.p.types, *e).0)
    }
    fn full(&self, v: &V) -> String {
        let V::G(parts) = v else { unreachable!("región") };
        let V::H(room) = &parts[1] else { unreachable!("región") };
        format!("la región está llena: quedan {} bytes libres", room.book.left())
    }

    fn binary(&self, op: Bin, a: V, b: V, t: T) -> R<V> {
        if let (V::F(a), V::F(b)) = (&a, &b) {
            let (a, b) = (*a, *b);
            let single = matches!(self.def(t), TyDef::F32);
            let round = |x: f64, y: f32| V::F(if single { f64::from(y) } else { x });
            let (c, d) = (a as f32, b as f32);
            return Ok(match op {
                Bin::Add => round(a + b, c + d), Bin::Sub => round(a - b, c - d), Bin::Mul => round(a * b, c * d),
                Bin::Div => round(a / b, c / d), Bin::Rem => round(a % b, c % d),
                Bin::Lt => truth(a < b), Bin::Le => truth(a <= b), Bin::Gt => truth(a > b), Bin::Ge => truth(a >= b),
                Bin::Eq => truth(a == b), Bin::Ne => truth(a != b),
                _ => unreachable!("solo enteros"),
            });
        }
        let (a, b) = (int(&a), int(&b));
        let kind = match self.def(t) { TyDef::Int(k) => *k, _ => IntKind::I64 };
        if let Some(v) = modular(op, kind, a, b) { return Ok(v); }
        if kind == IntKind::I64 {
            let (value, verb) = match op {
                Bin::Add => (a.checked_add(b), "sumar"),
                Bin::Sub => (a.checked_sub(b), "restar"),
                Bin::Mul => (a.checked_mul(b), "multiplicar"),
                Bin::Div | Bin::Rem if b == 0 => return fail("división por cero"),
                Bin::Div => (a.checked_div(b), "dividir"),
                Bin::Rem => (Some(a.wrapping_rem(b)), ""),
                Bin::Lt => return Ok(truth(a < b)), Bin::Le => return Ok(truth(a <= b)),
                Bin::Gt => return Ok(truth(a > b)), Bin::Ge => return Ok(truth(a >= b)),
                Bin::Eq => return Ok(truth(a == b)), Bin::Ne => return Ok(truth(a != b)),
                _ => unreachable!(),
            };
            return match value { Some(v) => Ok(V::I(v)), None => fail(format!("desbordamiento al {verb}")) };
        }
        let (x, y) = (wide(kind, a), wide(kind, b));
        Ok(match op {
            Bin::Add => fit(kind, x + y, "sumar")?,
            Bin::Sub => fit(kind, x - y, "restar")?,
            Bin::Mul => match x.checked_mul(y) { Some(v) => fit(kind, v, "multiplicar")?, None => return fail("desbordamiento al multiplicar") },
            Bin::Div | Bin::Rem if y == 0 => return fail("división por cero"),
            Bin::Div => fit(kind, x / y, "dividir")?,
            Bin::Rem => V::I((x % y) as i64),
            Bin::Lt => truth(x < y), Bin::Le => truth(x <= y), Bin::Gt => truth(x > y), Bin::Ge => truth(x >= y),
            Bin::Eq => truth(x == y), Bin::Ne => truth(x != y),
            _ => unreachable!(),
        })
    }
    fn cast(&self, v: V, from: T, to: T) -> R<V> {
        Ok(match (v, self.def(from), self.def(to)) {
            (V::I(x), TyDef::Int(k), TyDef::Int(to)) => {
                let x = wide(*k, x);
                let (lo, hi) = to.range();
                if x < lo || x > hi { return fail(format!("{x} no cabe en {}", to.name())); }
                V::I(x as i64)
            }
            (V::I(x), TyDef::Int(k), TyDef::F32) => V::F(f64::from(wide(*k, x) as f32)),
            (V::I(x), TyDef::Int(k), _) => V::F(wide(*k, x) as f64),
            (V::F(x), from, TyDef::Int(to)) => {
                let (lo, hi) = to.range();
                let whole = x.trunc();
                if !(whole >= lo as f64 && whole < (hi + 1) as f64) {
                    let x = if matches!(from, TyDef::F32) { format!("{:?}", x as f32) } else { format!("{x:?}") };
                    return fail(format!("{x} no cabe en {}", to.name()));
                }
                V::I(whole as i128 as i64)
            }
            (V::F(x), _, TyDef::F32) => V::F(f64::from(x as f32)),
            (v, ..) => v,
        })
    }

    fn eq(&self, t: T, a: &V, b: &V) -> bool {
        match (a, b) {
            (V::I(a), V::I(b)) => a == b,
            (V::F(a), V::F(b)) => a == b,
            (V::S(a), V::S(b)) => a == b,
            (V::C(a), V::C(b)) => { let TyDef::Shared(e) = self.def(t) else { unreachable!() }; self.eq(*e, shared(a), shared(b)) }
            (V::A(_) | V::W(..), V::A(_) | V::W(..)) => {
                let (a, b) = (items(a), items(b));
                let (TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _)) = self.def(t) else { unreachable!() };
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| self.eq(*e, a, b))
            }
            (V::G(a), V::G(b)) => a.iter().zip(b).enumerate().all(|(i, (a, b))| self.eq(self.field(t, 0, i), a, b)),
            (V::E(x, a), V::E(y, b)) => x == y && a.iter().zip(b).enumerate().all(|(i, (a, b))| self.eq(self.field(t, *x, i), a, b)),
            (V::P(a), V::P(b)) => std::ptr::eq(*a, *b),
            (V::R(a, _), V::R(b, _)) => a == b,
            _ => unreachable!("igualdad"),
        }
    }
    fn field(&self, t: T, tag: u32, i: usize) -> T {
        match self.def(t) {
            TyDef::Struct { fields, .. } => fields[i].1,
            TyDef::Enum { variants, .. } => variants[tag as usize].1[i],
            TyDef::Closure { caps, .. } => caps[i].2,
            TyDef::Regional(a) | TyDef::List(a) | TyDef::Array(a, _) => *a,
            other => unreachable!("campo de {other:?}"),
        }
    }
    fn cmp(&self, t: T, a: &V, b: &V) -> Ordering {
        let list = |a: &[V], b: &[V], tag: u32| {
            a.iter().zip(b).enumerate().map(|(i, (a, b))| self.cmp(self.field(t, tag, i), a, b)).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
        };
        match (a, b) {
            (V::I(a), V::I(b)) => if matches!(self.def(t), TyDef::Int(IntKind::U64)) { (*a as u64).cmp(&(*b as u64)) } else { a.cmp(b) },
            (V::F(a), V::F(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (V::S(a), V::S(b)) => a.as_bytes().cmp(b.as_bytes()),
            (V::C(a), V::C(b)) => { let TyDef::Shared(e) = self.def(t) else { unreachable!() }; self.cmp(*e, shared(a), shared(b)) }
            (V::A(_) | V::W(..), V::A(_) | V::W(..)) => {
                let (a, b) = (items(a), items(b));
                let (TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _)) = self.def(t) else { unreachable!() };
                a.iter().zip(b.iter()).map(|(a, b)| self.cmp(*e, a, b)).find(|o| o.is_ne()).unwrap_or_else(|| a.len().cmp(&b.len()))
            }
            (V::G(a), V::G(b)) => list(a, b, 0),
            (V::E(x, a), V::E(y, b)) => x.cmp(y).then_with(|| list(a, b, *x)),
            _ => unreachable!("orden"),
        }
    }
    fn hash(&self, t: T, v: &V, h: &mut Mix) {
        match v {
            V::I(_) if matches!(self.def(t), TyDef::Unit) => {}
            V::I(x) => h.word(*x as u64),
            V::F(x) => h.word(if *x == 0.0 { 0 } else { x.to_bits() }),
            V::S(s) => h.bytes(s.as_bytes()),
            V::C(x) => { let TyDef::Shared(e) = self.def(t) else { unreachable!() }; self.hash(*e, shared(x), h) }
            V::A(_) | V::W(..) => {
                let items = items(v);
                let (TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _)) = self.def(t) else { unreachable!() };
                if *self.def(*e) == TyDef::Int(IntKind::U8) && !matches!(self.def(t), TyDef::Array(..)) {
                    return h.bytes(&items.iter().map(|v| if let V::I(x) = v { *x as u8 } else { 0 }).collect::<Vec<_>>());
                }
                h.word(items.len() as u64);
                items.iter().for_each(|v| self.hash(*e, v, h));
            }
            V::G(items) => items.iter().enumerate().for_each(|(i, v)| self.hash(self.field(t, 0, i), v, h)),
            V::E(tag, items) => {
                h.word(u64::from(*tag));
                items.iter().enumerate().for_each(|(i, v)| self.hash(self.field(t, *tag, i), v, h));
            }
            _ => unreachable!("hash"),
        }
    }
    fn format(&self, t: T, v: &V, o: &mut String) {
        match (v, self.def(t)) {
            (_, TyDef::Unit) => o.push_str("()"),
            (V::I(x), TyDef::Bool) => o.push_str(if *x != 0 { "true" } else { "false" }),
            (V::I(x), TyDef::Int(k)) => { let _ = write!(o, "{}", wide(*k, *x)); }
            (V::F(x), TyDef::F32) => { let _ = write!(o, "{:?}", *x as f32); }
            (V::F(x), _) => { let _ = write!(o, "{x:?}"); }
            (V::S(s), _) => o.push_str(s),
            (V::C(x), TyDef::Shared(e)) => self.format(*e, shared(x), o),
            (V::A(_) | V::W(..), TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _)) => {
                let items = items(v);
                o.push('[');
                for (i, v) in items.iter().enumerate() { if i > 0 { o.push_str(", "); } self.format(*e, v, o); }
                o.push(']');
            }
            (V::G(items), TyDef::Struct { name, fields, .. }) => {
                let _ = write!(o, "{}(", short_name(name));
                for (i, (v, (field, t))) in items.iter().zip(fields).enumerate() {
                    let _ = write!(o, "{}{field}: ", if i > 0 { ", " } else { "" });
                    self.format(*t, v, o);
                }
                o.push(')');
            }
            (V::E(tag, items), TyDef::Enum { name, variants, .. }) => {
                let (variant, types) = &variants[*tag as usize];
                let short = short_name(name);
                if !matches!(short, "Option" | "Result" | "TaskOutcome") { let _ = write!(o, "{short}."); }
                o.push_str(variant);
                if types.is_empty() { return; }
                o.push('(');
                for (i, (v, t)) in items.iter().zip(types).enumerate() { if i > 0 { o.push_str(", "); } self.format(*t, v, o); }
                o.push(')');
            }
            (_, TyDef::Closure { .. }) => o.push_str("<closure>"),
            (_, TyDef::Gen { .. }) => o.push_str("<generador>"),
            (_, TyDef::Resource(_) | TyDef::Handle { .. }) => o.push_str("<recurso>"),
            (_, ty) => unreachable!("formato de {ty:?}"),
        }
    }

    /// Suelta un valor. Con recursos, en el orden de la IR: lo último declarado, primero.
    fn drop(&mut self, v: V, t: T) {
        // Un `Mutex` abierto se cierra aunque no haya nada más que hacer.
        if !self.drops[t as usize] || !self.resources && !matches!(self.def(t), TyDef::Held(_)) { return; }
        match (v, self.def(t)) {
            (V::R(id, tag), TyDef::Resource(kind)) if id != 0 => rt::drop_resource(kind, id, tag, self.host),
            (V::A(items), TyDef::List(e) | TyDef::Array(e, _)) => for v in items.into_iter().rev() { self.drop(v, *e); },
            (V::M(mut b), TyDef::Raw(e)) => for v in b.each().rev() { self.drop(std::mem::take(v), *e); },
            (V::C(x), TyDef::Common(e)) => if let Some(x) = Rc::into_inner(x) && let V::G(parts) = x.into_inner() { for v in parts.into_iter().take(1) { self.drop(v, *e); } },
            (V::C(x), TyDef::Held(_)) => if let V::G(parts) = unsafe { &mut *x.get() } { atom(&mut parts[1]).store(0, Release); },
            (V::C(x), TyDef::Shared(e)) => if let Some(x) = Rc::into_inner(x) { self.drop(x.into_inner(), *e); },
            (V::G(items), TyDef::Regional(a)) => if let Some(v) = items.into_iter().next() { self.drop(v, *a); },
            (V::G(items), TyDef::Struct { .. } | TyDef::Closure { .. }) => {
                for (i, v) in items.into_iter().enumerate().rev() { let t = self.field(t, 0, i); self.drop(v, t); }
            }
            (V::E(tag, items), _) => for (i, v) in items.into_iter().enumerate().rev() { let t = self.field(t, tag, i); self.drop(v, t); },
            (V::Gen(g), _) => {
                let locals = &self.p.funcs[g.func as usize].locals;
                for (v, l) in g.locals.into_iter().zip(locals).rev() { if !l.is_ref { self.drop(v, l.ty); } }
            }
            _ => {}
        }
    }

    fn to_ext(&self, t: T, v: V) -> Ext {
        match (v, self.def(t)) {
            (_, TyDef::Unit) => Ext::Unit,
            (V::I(x), TyDef::Bool) => Ext::Bool(x != 0),
            (V::I(x), _) => Ext::Int(x),
            (V::F(x), _) => Ext::Float(x),
            (V::S(s), _) => Ext::Str(s),
            (V::R(id, tag), _) => Ext::Res(id, tag),
            (v @ V::W(..), _) => Ext::Bytes(items(&v).iter().map(|v| int(v) as u8).collect()),
            (V::A(items), TyDef::List(e)) => match self.def(*e) {
                TyDef::String => Ext::Strs(items.into_iter().map(|v| match v { V::S(s) => s, _ => Rc::default() }).collect()),
                TyDef::Int(IntKind::U8) => Ext::Bytes(items.iter().map(|v| int(v) as u8).collect()),
                _ => Ext::Ints(items.iter().map(int).collect()),
            },
            (v @ V::A(_), TyDef::Slice(_)) => Ext::Bytes(items(&v).iter().map(|v| int(v) as u8).collect()),
            // Un lugar vacío que la externa va a llenar.
            (_, TyDef::String) => Ext::Str(Rc::default()),
            (_, TyDef::List(e)) => match self.def(*e) { TyDef::String => Ext::Strs(vec![]), TyDef::Int(IntKind::U8) => Ext::Bytes(vec![]), _ => Ext::Ints(vec![]) },
            (_, TyDef::Resource(_)) => Ext::Res(0, 0),
            (_, TyDef::Bool) => Ext::Bool(false),
            (_, TyDef::F32 | TyDef::F64) => Ext::Float(0.0),
            (_, TyDef::Int(_)) => Ext::Int(0),
            (_, ty) => panic!("una externa no puede recibir {ty:?}"),
        }
    }
    fn from_ext(&self, _: T, e: Ext) -> V {
        match e {
            Ext::Unit => V::I(0),
            Ext::Bool(b) => V::I(i64::from(b)),
            Ext::Int(x) => V::I(x),
            Ext::Float(x) => V::F(x),
            Ext::Str(s) => V::S(s),
            Ext::Strs(items) => V::A(Box::new(items.into_iter().map(V::S).collect())),
            Ext::Ints(items) => V::A(Box::new(items.into_iter().map(V::I).collect())),
            Ext::Bytes(items) => V::A(Box::new(items.into_iter().map(|b| V::I(i64::from(b))).collect())),
            Ext::Res(id, tag) => V::R(id, tag),
        }
    }
}

/// Nombre con el que se escribe un struct o enum: sin módulo ni argumentos.
pub fn short_name(name: &str) -> &str {
    let head = name.split('<').next().unwrap_or(name);
    head.rsplit('.').next().unwrap_or(head)
}
/// Una referencia puede no tener valor todavía.
fn clone_ref(v: &V) -> V { match v { V::P(p) => V::P(*p), _ => V::Nil } }
/// Deja un valor en un sitio, y suelta el que había si tiene algo que soltar. SAFETY: `at` apunta a un valor vivo.
#[inline(always)]
unsafe fn put(at: *mut V, v: V) {
    if let V::Nil | V::I(_) | V::F(_) | V::P(_) = unsafe { &*at } { unsafe { at.write(v) } } else { unsafe { *at = v } }
}
/// Una cuenta con enteros de 64 bits. `None`: no cabe, o es de las raras.
#[inline(always)]
fn plain(op: Bin, a: i64, b: i64) -> Option<i64> {
    match op {
        Bin::Add => a.checked_add(b), Bin::Sub => a.checked_sub(b), Bin::Mul => a.checked_mul(b),
        Bin::Lt => Some(i64::from(a < b)), Bin::Le => Some(i64::from(a <= b)), Bin::Gt => Some(i64::from(a > b)), Bin::Ge => Some(i64::from(a >= b)),
        Bin::Eq => Some(i64::from(a == b)), Bin::Ne => Some(i64::from(a != b)),
        _ => None,
    }
}
/// Para una tabla cuya clave es una dirección: revolverla más no la hace mejor.
#[derive(Default)]
struct ByAddress(u64);
impl std::hash::Hasher for ByAddress {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, bytes: &[u8]) { for b in bytes { self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x9E37_79B9_7F4A_7C15); } }
    fn write_usize(&mut self, x: usize) { self.0 = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15); self.0 ^= self.0 >> 32; }
}
/// Sigue una referencia. SAFETY: `at` apunta a un valor vivo.
#[inline(always)]
unsafe fn deref(at: *mut V) -> *mut V { if let V::P(to) = unsafe { &*at } { *to } else { at } }
fn child(v: &mut V, i: u32) -> *mut V {
    match v { V::G(items) | V::E(_, items) => &mut items[i as usize], _ => unreachable!("campo de un valor vacío") }
}
/// Los elementos de una lista, de un `Array` o de una vista.
fn items(v: &V) -> &[V] {
    // SAFETY: lo que mira una vista sigue en su sitio mientras exista.
    match v { V::A(items) => items, V::W(p, n) if *n > 0 => unsafe { std::slice::from_raw_parts(*p, *n) }, _ => &[] }
}
fn clone(v: &V) -> V {
    match v {
        V::Nil => V::Nil,
        V::W(p, n) => V::W(*p, *n),
        V::I(x) => V::I(*x),
        V::F(x) => V::F(*x),
        V::S(s) => V::S(s.clone()),
        V::A(items) => V::A(Box::new(items.iter().map(clone).collect())),
        V::C(x) => V::C(x.clone()),
        V::G(items) => V::G(items.iter().map(clone).collect()),
        V::E(tag, items) => V::E(*tag, items.iter().map(|v| if let V::P(p) = v { clone(unsafe { &**p }) } else { clone(v) }).collect()),
        V::P(at) => V::P(*at),
        V::Gen(_) | V::R(..) | V::M(_) | V::Q(_) | V::H(_) => unreachable!("copia de un valor que no se copia"),
    }
}
/// SAFETY: solo se cambia lo que tiene uno solo, y mientras tanto nadie lo mira.
fn shared(x: &UnsafeCell<V>) -> &V { unsafe { &*x.get() } }
#[inline(always)]
fn int(v: &V) -> i64 { match v { V::I(x) => *x, _ => unreachable!("entero") } }
fn text(v: &V) -> &str { match v { V::S(s) => s, _ => unreachable!("texto") } }
/// Un entero que pueden tocar varios hilos.
fn atom(v: &mut V) -> &AtomicI64 {
    let V::I(x) = v else { unreachable!("atómico") };
    // SAFETY: es un entero alineado, y mientras se comparte solo se toca así.
    unsafe { AtomicI64::from_ptr(x) }
}
fn truth(b: bool) -> V { V::I(i64::from(b)) }
/// Las operaciones que dan la vuelta, y las que dicen si haría falta.
fn modular(op: Bin, k: IntKind, a: i64, b: i64) -> Option<V> {
    let (x, y) = (wide(k, a), wide(k, b));
    let exact = match op {
        Bin::WrapAdd | Bin::OverAdd => Some(x + y),
        Bin::WrapSub | Bin::OverSub => Some(x - y),
        Bin::WrapMul | Bin::OverMul => x.checked_mul(y),
        Bin::And => return Some(V::I(a & b)),
        Bin::Or => return Some(V::I(a | b)),
        Bin::Xor => return Some(V::I(a ^ b)),
        Bin::Shl => return Some(V::I(low_bits(k, (a as u64) << b))),
        Bin::Shr => return Some(V::I(((a as u64) >> b) as i64)),
        _ => return None,
    };
    if matches!(op, Bin::OverAdd | Bin::OverSub | Bin::OverMul) { return Some(truth(exact.is_none_or(|v| v < k.range().0 || v > k.range().1))); }
    Some(V::I(low_bits(k, exact.unwrap_or_else(|| x.wrapping_mul(y)) as u64)))
}
/// El entero de tipo `k` que forman los bits bajos de `x`.
fn low_bits(k: IntKind, x: u64) -> i64 {
    let shift = 64 - k.bits();
    if k.signed() { ((x << shift) as i64) >> shift } else { ((x << shift) >> shift) as i64 }
}
/// Valor matemático de un entero guardado.
fn wide(k: IntKind, x: i64) -> i128 { if k == IntKind::U64 { i128::from(x as u64) } else { i128::from(x) } }
fn fit(k: IntKind, x: i128, verb: &str) -> R<V> {
    let (lo, hi) = k.range();
    if x < lo || x > hi { fail(format!("desbordamiento al {verb}")) } else { Ok(V::I(x as i64)) }
}

/// El de `nx_core.h`, con las mismas cuentas.
struct Mix(u64);
impl Mix {
    const BY: u64 = 0x9E37_79B9_7F4A_7C15;
    fn new() -> Self { Self(0xcbf2_9ce4_8422_2325) }
    fn fold(&mut self, x: u64, y: u64) { let n = u128::from(self.0 ^ x) * u128::from(y ^ Self::BY); self.0 = n as u64 ^ (n >> 64) as u64; }
    fn word(&mut self, x: u64) { self.fold(x, 0); }
    /// De 16 en 16; lo que falte del último trozo son ceros.
    fn bytes(&mut self, all: &[u8]) {
        self.0 ^= (all.len() as u64).wrapping_mul(Self::BY);
        let mut rest = all;
        loop {
            let (part, next) = rest.split_at(rest.len().min(16));
            let mut two = [0; 16];
            two[..part.len()].copy_from_slice(part);
            let two = u128::from_le_bytes(two);
            self.fold(two as u64, (two >> 64) as u64);
            if next.is_empty() { return; }
            rest = next;
        }
    }
    fn end(self) -> u64 { self.0 ^ self.0 >> 32 }
}
