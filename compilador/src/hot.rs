//! Recarga en caliente: el código de un programa cambia sin pararlo (F0-D17 §7, niveles H1 y H1b). Es una propiedad del lenguaje: está
//! puesta siempre, y solo cuesta algo cuando hay un cambio.
//!
//! Un hilo mira los archivos. Cuando cambian, compila el programa entero, dice si el cambio cabe en el que está en marcha (`refusals`) y une
//! la IR nueva a la vieja (`merge`). Cada tipo y cada función conservan su número, así que los valores vivos siguen valiendo sin tocarlos. Una
//! función cambiada recibe un número nuevo y la de antes se queda en el suyo: quien esté a medias la acaba, y quien llame, llama a la nueva.
//!
//! Cada hilo del programa mira `Hot::turn` en cada llamada y en cada vuelta de un bucle, y si ha cambiado pasa al programa nuevo. Al empezar
//! la vuelta de un bucle de una función que ya tiene otra, sigue en el mismo bucle de la nueva, con sus variables (`Entry`).
use crate::ast::{self, Decl};
use crate::diag::quote;
use crate::ir::*;
use crate::morph::{At, Plan};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// Cómo se pasa del principio de una vuelta de un bucle al mismo sitio de la función nueva.
#[derive(Clone, Debug)]
pub struct Entry {
    pub to: usize,
    /// Los locales que siguen: el viejo y el nuevo, que pasa a ser otro nombre del mismo sitio.
    pub pairs: Vec<(L, L)>,
    /// Los viejos que el bucle nuevo lee y el viejo no: tienen que tener valor. No lo tienen si la función ya venía de otro cambio.
    pub must: Vec<(L, String)>,
}
/// Por cada principio de bucle de una función, por dónde sigue en la nueva o por qué no puede.
pub type Entries = HashMap<usize, Result<Entry, String>>;

/// El programa tal como queda tras un cambio.
pub struct Version {
    pub program: Arc<Program>,
    /// Las funciones que ya no son la última: cuál es ahora.
    pub past: BTreeMap<F, F>,
    /// Se calculan cuando un bucle los necesita.
    entries: Mutex<HashMap<F, Arc<Entries>>>,
}
impl Version {
    fn new(program: Arc<Program>, past: BTreeMap<F, F>) -> Arc<Self> { Arc::new(Version { program, past, entries: Mutex::default() }) }
    /// Por dónde sale `old` de cada uno de sus bucles hacia la función que hay ahora.
    pub fn entries(&self, old: F) -> Arc<Entries> {
        let mut all = lock(&self.entries);
        all.entry(old).or_insert_with(|| Arc::new(entries(&self.program.funcs[old as usize], &self.program.funcs[self.past[&old] as usize]))).clone()
    }
}
pub struct Hot { /** Para a todos los hilos (`interp/alive.rs`). */ pub(crate) gate: crate::interp::Gate, turn: AtomicU64, now: Mutex<Arc<Version>>, /** De qué funciones se ha dicho ya que siguen con lo de antes, y ante cuál. */ told: Mutex<HashSet<(F, F)>>, json: bool }
fn lock<X>(m: &Mutex<X>) -> MutexGuard<'_, X> { m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }

impl Hot {
    /// Cuántos cambios van.
    #[inline(always)]
    pub fn turn(&self) -> u64 { self.turn.load(Relaxed) }
    pub fn now(&self) -> Arc<Version> { lock(&self.now).clone() }
    fn put(&self, v: Arc<Version>) { *lock(&self.now) = v; self.nudge(); }
    /// Que cada hilo mire qué hay.
    pub(crate) fn nudge(&self) { self.turn.fetch_add(1, SeqCst); }
    /// La función `f`, que está en marcha, sigue con su código de antes. Se dice una vez.
    pub fn keeps(&self, v: &Version, f: F, why: &str) {
        if !lock(&self.told).insert((f, v.past[&f])) { return; }
        eprintln!("{}", kept(self.json, crate::interp::short_name(&v.program.funcs[f as usize].name), why));
    }
}
/// Un aviso: una frase, o una línea de JSON.
fn note(json: bool, status: &str, text: &str, more: &[(&str, String)]) -> String {
    if !json { return text.into(); }
    let more: String = more.iter().map(|(k, v)| format!(",{}:{v}", quote(k))).collect();
    format!("{{\"reload\":{},\"message\":{}{more}}}", quote(status), quote(text))
}
/// Una función en marcha sigue como estaba.
pub fn kept(json: bool, name: &str, why: &str) -> String {
    let name = if name.starts_with("closure#") { "una closure" } else { name };
    note(json, "kept", &format!("recarga: `{name}` está en marcha y sigue con su código de antes hasta que acabe: {why}"), &[("function", quote(name)), ("reason", quote(why))])
}
/// Quien pone en marcha cada cambio. `Err`: no se puede sin reiniciar, y por qué.
pub trait Sink {
    /// ¿Le hace falta el código de las funciones que ya no están en el programa, y el texto con el que se escribieron? Un ejecutable ya lo lleva.
    const PAST: bool = true;
    /// Da cuántos valores ha convertido. `again`: ya hay otro cambio, y este no hace falta.
    fn put(&mut self, next: &Next, again: &dyn Fn() -> bool) -> Result<usize, Not>;
}
/// Por qué no se ha puesto en marcha un cambio.
pub enum Not {
    /// Pide reiniciar.
    Restart(String),
    /// Hay un valor vivo que no se puede convertir: de qué tipo, si es que falló su `Upgrade`, y qué pasa.
    Value(String, bool, String),
    /// Ha llegado otro antes.
    Again,
}
impl From<String> for Not { fn from(s: String) -> Self { Not::Restart(s) } }
impl Sink for Arc<Hot> {
    fn put(&mut self, next: &Next, again: &dyn Fn() -> bool) -> Result<usize, Not> {
        if !next.unit.program.foreign.is_empty() { return Err(Not::Restart("ahora usa una librería de C".into())); }
        let version = Version::new(next.unit.program.clone(), next.unit.past.clone());
        let Some(plan) = &next.plan else { Hot::put(self, version); return Ok(0) };
        let mut wait = Waiting::new(self.json, &plan.names);
        loop {
            let v = version.clone();
            match crate::interp::change(self, plan, &mut || Hot::put(self, v.clone())) {
                Ok(n) => return Ok(n),
                Err(crate::interp::No::Never(name, up, why)) => return Err(Not::Value(name, up, why)),
                Err(crate::interp::No::Yet(why)) => if !wait.more(&why, again) { return Err(Not::Again); },
            }
        }
    }
}
/// Un cambio que no puede entrar todavía. Se intenta cada vez más despacio, y se dice una vez por motivo.
pub struct Waiting { json: bool, names: Vec<String>, start: Instant, rest: Duration, told: HashSet<String> }
impl Waiting {
    pub fn new(json: bool, names: &[String]) -> Self { Waiting { json, names: names.to_vec(), start: Instant::now(), rest: Duration::from_millis(5), told: HashSet::new() } }
    /// Espera un poco. `false`: ya hay otro cambio.
    pub fn more(&mut self, why: &str, again: &dyn Fn() -> bool) -> bool {
        if self.start.elapsed() > Duration::from_millis(700) && self.told.insert(why.to_owned()) {
            eprintln!("{}", note(self.json, "waiting", &format!("recarga: el cambio de `{}` espera, y sigue en marcha el programa anterior: {why}", self.names.join("`, `")), &[("types", list(&self.names)), ("reason", quote(why))]));
        }
        std::thread::sleep(self.rest);
        self.rest = (self.rest * 3 / 2).min(Duration::from_millis(500));
        !again()
    }
}
/// ¿Rodea a este bucle otro del que sí se puede salir? Entonces cambiará en su próxima vuelta.
pub fn later(f: &Func, entries: &Entries, head: usize) -> bool { loops(f).iter().any(|l| l.0 < head && head <= l.1 && entries.get(&l.0).is_some_and(Result::is_ok)) }
/// ¿Pasa por aquí un bucle de `f`? Entonces, si cambia, podrá seguir en la nueva.
pub fn looping(f: &Func, pc: usize) -> bool { loops(f).iter().any(|l| (l.0..=l.1).contains(&pc)) }
fn list(names: &[String]) -> String { format!("[{}]", names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(",")) }

/// Pone en marcha el hilo que mira los archivos de `p`. `load` vuelve a compilar.
pub fn watch(p: Program, json: bool, load: impl Fn() -> Result<Program, crate::check::Rejected> + Send + 'static) -> Arc<Hot> {
    let p = Arc::new(p);
    let hot = Arc::new(Hot { gate: Default::default(), turn: AtomicU64::new(0), now: Mutex::new(Version::new(p.clone(), BTreeMap::new())), told: Mutex::default(), json });
    // Sin hilo no hay recarga, y el programa va igual.
    let h = hot.clone();
    let _ = crate::stack::deep(move || Watcher { sink: h, json, base: Err(p) }.run(&load));
    hot
}

/// Mira los archivos de `base` y pone en marcha cada cambio.
pub struct Watcher<S: Sink> { pub sink: S, pub json: bool, /** Lo que está en marcha; hasta el primer cambio, sin preparar. */ pub base: Result<Unit, Arc<Program>> }
/// Cómo está un archivo, sin leerlo.
type Mark = Option<(SystemTime, u64)>;
fn mark(name: &str) -> Mark { let m = std::fs::metadata(name).ok()?; Some((m.modified().ok()?, m.len())) }
impl<S: Sink> Watcher<S> {
    fn say(&self, status: &str, text: &str, more: &[(&str, String)]) { eprintln!("{}", note(self.json, status, text, more)); }
    pub fn run(mut self, load: &dyn Fn() -> Result<Program, crate::check::Rejected>) {
        let p = match &self.base { Err(p) => p.clone(), Ok(u) => u.program.clone() };
        let marks = |files: &[(String, String)]| -> BTreeMap<String, Mark> { files.iter().filter(|f| ours(&f.0)).map(|f| (f.0.clone(), mark(&f.0))).collect() };
        // El texto con el que está hecho lo último que se compiló, y cómo estaba cada archivo.
        let mut texts: BTreeMap<String, u64> = p.files.iter().filter(|f| ours(&f.0)).map(|(n, t)| (n.clone(), print(t.as_bytes()))).collect();
        // Si cambió entre leerlo y llegar aquí, se verá en la primera vuelta.
        let mut seen: BTreeMap<String, Mark> = texts.keys().map(|n| (n.clone(), None)).collect();
        drop(p);
        let mut rest = Duration::ZERO;
        let mut empty: Option<Instant> = None;
        loop {
            std::thread::sleep(rest);
            let start = Instant::now();
            let now: BTreeMap<String, Mark> = seen.keys().map(|n| (n.clone(), mark(n))).collect();
            // Con miles de archivos, mirarlos no pasa de una parte pequeña del tiempo.
            rest = Duration::from_millis(60).max(start.elapsed() * 50);
            if now == seen { continue; }
            // Un editor puede escribir en varias veces, y un cambio, tocar varios archivos. Uno que falta está a punto de volver.
            std::thread::sleep(Duration::from_millis(30));
            if now.iter().any(|(n, m)| m.is_none() || mark(n) != *m) { rest = Duration::from_millis(10); continue; }
            // Uno vacío suele estar a medio guardar: primero se vacía y luego se escribe. Si sigue así un segundo, es que lo quieren así.
            if now.iter().any(|(n, m)| matches!(m, Some((_, 0))) && seen[n] != *m) && *empty.get_or_insert(start) + Duration::from_secs(1) > start { rest = Duration::from_millis(10); continue; }
            empty = None;
            let read: Option<BTreeMap<String, u64>> = now.keys().map(|n| Some((n.clone(), print(without_mark(&std::fs::read(n).ok()?))))).collect();
            let Some(read) = read else { continue };
            seen = now;
            if read == texts { continue; }
            texts = read;
            let new = load();
            if let Ok(p) = &new {
                texts = p.files.iter().filter(|f| ours(&f.0)).map(|(n, t)| (n.clone(), print(t.as_bytes()))).collect();
                let before = std::mem::take(&mut seen);
                seen = marks(&p.files).into_iter().map(|(n, m)| { let m = before.get(&n).copied().unwrap_or(m); (n, m) }).collect();
            }
            let now = seen.clone();
            self.offer(new, &|| now.iter().any(|(n, m)| mark(n) != *m));
        }
    }
    fn offer(&mut self, new: Result<Program, crate::check::Rejected>, again: &dyn Fn() -> bool) {
        let new = match new {
            Ok(p) => p,
            Err((files, errors)) => {
                if !self.json { for d in &errors { eprintln!("{}", crate::diag::render(&files, d)); } }
                return self.say("invalid", "recarga: el programa nuevo tiene errores; sigue en marcha el anterior", &[("errors", crate::diag::json_list(&files, &errors))]);
            }
        };
        if let Err(p) = &self.base { self.base = Ok(Unit::new(p.clone())); }
        let Ok(base) = &self.base else { unreachable!("recién preparada") };
        let refusals = refusals(&base.files, &new.files);
        if let Some(first) = refusals.first() {
            let mut fields: Vec<_> = refusals.iter().map(|r| r.field.to_owned()).collect();
            fields.sort();
            fields.dedup();
            let mut text = String::from("error[NX-E1701]: este cambio pide reiniciar; sigue en marcha el programa anterior");
            for r in &refusals { text += &format!("\n  {}: {}", r.name, r.text); }
            let all: Vec<_> = refusals.iter().map(|r| format!("{{\"cause\":{},\"name\":{},\"message\":{}}}", quote(r.cause), quote(&r.name), quote(&r.text))).collect();
            return self.say("restart", &text, &[("code", quote("NX-E1701")), ("cause", quote(first.cause)), ("changed_fields", list(&fields)), ("changes", format!("[{}]", all.join(",")))]);
        }
        let next = merge(base, new, S::PAST);
        let count = match self.sink.put(&next, again) {
            Ok(n) => n,
            Err(Not::Again) => return,
            Err(Not::Restart(why)) => return self.say("restart", &format!("recarga: {why}; reinicia el programa"), &[("reason", quote(&why))]),
            Err(Not::Value(name, up, why)) => {
                let cause = if up { "upgrade_failed" } else { "frame_layout_changed" };
                let text = format!("error[NX-E1701]: este cambio pide reiniciar; sigue en marcha el programa anterior\n  {name}: {}{why}", if up { "" } else { "hay valores vivos, y no se pueden pasar solos: " });
                return self.say("restart", &text, &[("code", quote("NX-E1701")), ("cause", quote(cause)), ("changed_fields", list(&["frame_layout".into()])), ("changes", format!("[{{\"cause\":{},\"name\":{},\"message\":{}}}]", quote(cause), quote(&name), quote(&why)))]);
            }
        };
        let (names, changed, types) = (next.names, next.changed, next.plan.is_some());
        self.base = Ok(next.unit);
        if types {
            let how = match count { 0 => "no había valores que convertir".to_owned(), 1 => "1 valor convertido".into(), n => format!("{n} valores convertidos") };
            return self.say("applied", &format!("recarga hecha: {} ({how})", names.join(", ")), &[("functions", list(&names)), ("converted", count.to_string())]);
        }
        if !changed { return self.say("unchanged", "recarga: nada que cambiar en lo que se ejecuta", &[]); }
        self.say("applied", &format!("recarga hecha: {}", names.join(", ")), &[("functions", list(&names))]);
    }
}
fn ours(name: &str) -> bool { !name.starts_with("std/") }
fn print(bytes: &[u8]) -> u64 { let mut h = std::hash::DefaultHasher::new(); bytes.hash(&mut h); h.finish() }
fn without_mark(b: &[u8]) -> &[u8] { b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b) }

// ---- Qué cambios caben ----

/// Un cambio que no cabe en un programa en marcha. Las causas y los campos son los de D17 R47.
#[derive(Debug)]
pub struct Refusal { pub cause: &'static str, pub field: &'static str, pub name: String, pub text: String }

#[derive(PartialEq, Clone, Copy)]
enum Kind { Fn, Type, Const, Alias, Trait, /** Un `impl reload.Upgrade`: solo sirve para el cambio. */ Upgrade }
/// Lo que una declaración enseña a las demás, en partes: qué se dice si cambia cada una.
struct Face { kind: Kind, parts: [String; 4], /** De qué tipo pasa. */ from: String }
impl Face { fn new(kind: Kind, parts: [String; 4]) -> Self { Face { kind, parts, from: String::new() } } }

/// El árbol en texto, sin dónde está cada cosa.
fn bare(x: &dyn std::fmt::Debug) -> String {
    let all = format!("{x:?}");
    let (mut out, mut rest) = (String::with_capacity(all.len()), all.as_str());
    while let Some(at) = rest.find("Span { start: ") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        rest = &rest[rest.find('}').map_or(rest.len(), |i| i + 1)..];
    }
    out + rest
}
fn function(f: &ast::FnDecl) -> Face {
    let mut f = f.clone();
    f.body = f.body.map(|_| ast::Block::default());
    let promises = bare(&f.with);
    let origins = bare(&f.origins);
    let public = f.public.to_string();
    (f.with, f.origins, f.public) = (None, Default::default(), Default::default());
    Face::new(Kind::Fn, [bare(&f), promises, origins, public])
}
fn faces(files: &[(String, String)]) -> BTreeMap<(String, String), Face> {
    let mut out = BTreeMap::new();
    for (file, text) in files.iter().filter(|f| ours(&f.0)) {
        let Ok(decls) = crate::lex::lex(0, text).and_then(|t| crate::parse::parse(0, t)) else { continue };
        let mut add = |name: String, f: Face| { out.insert((file.clone(), name), f); };
        for d in &decls {
            let whole = || [bare(d), String::new(), String::new(), String::new()];
            match d {
                Decl::Fn(f) => add(f.name.name.clone(), function(f)),
                Decl::Adt(a) => {
                    // Lo que lleva se puede cambiar (`morph.rs`); lo que promete, no.
                    let mut a = a.clone();
                    match &mut a.body { ast::AdtBody::Struct(f) => f.clear(), ast::AdtBody::Enum(v) => v.clear(), ast::AdtBody::Handle(_) => {} }
                    add(a.name.name.clone(), Face::new(Kind::Type, [String::new(), bare(&a), String::new(), String::new()]));
                }
                Decl::Const { name, public, ty, .. } => add(name.name.clone(), Face::new(Kind::Const, [bare(ty), String::new(), String::new(), public.to_string()])),
                Decl::Alias { name, .. } => add(name.name.clone(), Face::new(Kind::Alias, whole())),
                Decl::Trait { name, .. } => {
                    let mut d = d.clone();
                    if let Decl::Trait { methods, .. } = &mut d { for m in methods { if let Some(b) = &mut m.body { *b = ast::Block::default(); } } }
                    add(name.name.clone(), Face::new(Kind::Trait, [bare(&d), String::new(), String::new(), String::new()]));
                }
                Decl::Impl { tr, ty, methods, .. } => {
                    let of = |t: &ast::Type| text.get(t.span.start as usize..t.span.end as usize).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
                    let tr = of(tr);
                    let name = |s: &str| { let s = &s[..s.find('<').unwrap_or(s.len())]; s.rsplit('.').next().unwrap_or(s).trim().to_owned() };
                    let from = tr.split_once('<').filter(|x| name(x.0) == "Upgrade").map(|x| name(x.1.trim_end_matches('>')));
                    for m in methods { let mut f = function(m); if let Some(from) = &from { (f.kind, f.from) = (Kind::Upgrade, from.clone()); } add(format!("{}.{} ({tr})", of(ty), m.name.name), f); }
                }
                Decl::Extend { ty, methods } => {
                    let of = text.get(ty.span.start as usize..ty.span.end as usize).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
                    for m in methods { add(format!("{of}.{}", m.name.name), function(m)); }
                }
                Decl::Mod { .. } | Decl::Use { .. } | Decl::UseExtension(_) => {}
            }
        }
    }
    out
}

/// Por qué el programa nuevo no cabe en el que está en marcha, lo más grave primero.
pub fn refusals(old: &[(String, String)], new: &[(String, String)]) -> Vec<Refusal> {
    let (old, new) = (faces(old), faces(new));
    // Los tipos de antes que solo se conservan para un `Upgrade` se pueden quitar.
    let spent: HashSet<String> = old.values().filter(|f| f.kind == Kind::Upgrade).map(|f| f.from.clone()).collect();
    let mut out = vec![];
    let mut add = |cause, field, name: &str, text: &str| out.push(Refusal { cause, field, name: name.into(), text: text.into() });
    for (at, o) in &old {
        let name = &at.1;
        let n = new.get(at).filter(|n| n.kind == o.kind);
        match (o.kind, n) {
            (Kind::Upgrade, _) => {}
            (Kind::Type, None) if spent.contains(name) => {}
            (Kind::Trait, n) if n.is_none_or(|n| n.parts != o.parts) => add("trait_reload_unsupported", if n.is_some() { "signature" } else { "removed" }, name, "es un trait, y sus requisitos no se cambian en marcha"),
            (Kind::Alias, n) if n.is_none_or(|n| n.parts != o.parts) => add("alias_reload_unsupported", if n.is_some() { "signature" } else { "removed" }, name, "es otro nombre de un tipo, y no se cambia en marcha"),
            (_, None) => add("declaration_removed", "removed", name, "ya no está, y el programa en marcha puede estar usándola"),
            (Kind::Type, Some(n)) if n.parts != o.parts => add("contracts_changed", "public_interface", name, "han cambiado sus atributos, sus parámetros o quién lo ve"),
            (Kind::Fn | Kind::Const, Some(n)) => {
                if n.parts[0] != o.parts[0] { add("signature_changed", "signature", name, if o.kind == Kind::Const { "tiene otro tipo" } else { "tiene otra firma" }); }
                if n.parts[1] != o.parts[1] { add("contracts_changed", "contracts", name, "promete otra cosa en su `with`"); }
                if n.parts[2] != o.parts[2] { add("contracts_changed", "provenance", name, "dice otra cosa de lo que deja prestado"); }
                if n.parts[3] != o.parts[3] { add("contracts_changed", "public_interface", name, "ha cambiado quién la ve: `pub`, `pub(package)` o nada"); }
            }
            _ => {}
        }
    }
    for (at, n) in &new {
        if old.contains_key(at) { continue; }
        match n.kind {
            Kind::Trait => add("trait_reload_unsupported", "added", &at.1, "es un trait nuevo"),
            Kind::Alias => add("alias_reload_unsupported", "added", &at.1, "es otro nombre nuevo de un tipo"),
            _ => {}
        }
    }
    let order = ["trait_reload_unsupported", "alias_reload_unsupported", "declaration_removed", "signature_changed", "contracts_changed", "frame_layout_changed"];
    out.sort_by_key(|r| order.iter().position(|c| *c == r.cause));
    out
}

// ---- Unir la IR nueva a la vieja ----

/// Nombre de cada función que no depende de las demás: una closure se llama por la función que la crea y su orden en ella.
fn keys(p: &Program) -> Vec<String> {
    let closure: HashMap<&str, usize> = p.funcs.iter().enumerate().filter(|f| f.1.name.starts_with("closure#")).map(|(i, f)| (f.name.as_str(), i)).collect();
    let mut made: HashMap<usize, (usize, usize, usize)> = HashMap::new();
    for (i, f) in p.funcs.iter().enumerate() {
        let mut mine: Vec<usize> = vec![];
        for x in &f.code {
            // También quien hace la llamada de una `async`, o el generador, que es otra función.
            let g = match x {
                Inst::MakeClosure(l, _) | Inst::MakeGen(l, _) => match p.types[f.locals[*l as usize].ty as usize] { TyDef::Closure { func, .. } | TyDef::Gen { func, .. } => func as usize, _ => continue },
                Inst::MakeFuture(_, g, ..) => *g as usize,
                _ => continue,
            };
            if p.funcs[g].name.starts_with("closure#") && !mine.contains(&g) { mine.push(g); }
        }
        let n = mine.len();
        for (k, g) in mine.into_iter().enumerate() { made.entry(g).or_insert((i, k, n)); }
    }
    struct Names<'p> { p: &'p Program, closure: HashMap<&'p str, usize>, made: HashMap<usize, (usize, usize, usize)>, done: Vec<Option<String>> }
    impl Names<'_> {
        /// El mismo texto con cada `closure#12` por su nombre estable.
        fn text(&mut self, s: &str, depth: usize) -> String {
            let (mut out, mut rest) = (String::new(), s);
            while let Some(at) = rest.find("closure#") {
                let end = at + 8 + rest[at + 8..].bytes().take_while(u8::is_ascii_digit).count();
                out.push_str(&rest[..at]);
                match self.closure.get(&rest[at..end]).copied() { Some(g) => out += &self.name(g, depth + 1), None => out.push_str("closure") }
                rest = &rest[end..];
            }
            out + rest
        }
        fn name(&mut self, f: usize, depth: usize) -> String {
            if let Some(n) = &self.done[f] { return n.clone(); }
            // No la hace nadie: su número.
            if depth > 50 { return self.p.funcs[f].name.clone(); }
            let func = &self.p.funcs[f];
            let file = func.locs.first().map_or("", |l| &self.p.files[l.file as usize].0);
            let n = match self.made.get(&f).copied() {
                Some((of, k, n)) if func.name.starts_with("closure#") => format!("[{}/{k}/{n}{}]", self.name(of, depth + 1), &func.name[func.name.find(|c: char| c == '.' || c == ' ').unwrap_or(func.name.len())..]),
                _ => format!("{file}:{}", self.text(&func.name, depth)),
            };
            self.done[f] = Some(n.clone());
            n
        }
    }
    let mut names = Names { p, closure, made, done: vec![None; p.funcs.len()] };
    (0..p.funcs.len()).map(|f| names.name(f, 0)).collect()
}

/// Las partes de un tipo que son otros tipos.
pub fn parts(d: &mut TyDef, f: &mut dyn FnMut(&mut T)) {
    match d {
        TyDef::List(t) | TyDef::Array(t, _) | TyDef::Slice(t) | TyDef::Future(t) | TyDef::Common(t) | TyDef::Held(t) | TyDef::Regional(t) | TyDef::Raw(t) | TyDef::Shared(t) | TyDef::Gen { item: t, .. } => f(t),
        TyDef::Struct { fields, .. } => for x in fields { f(&mut x.1); },
        TyDef::Enum { variants, .. } => for v in variants { for t in &mut v.1 { f(t); } },
        TyDef::Closure { caps, .. } => for c in caps { f(&mut c.2); },
        _ => {}
    }
}
/// Los nombres de los tipos de `p`, con las closures por su nombre estable.
fn type_names(p: &Program, keys: &[String]) -> Vec<String> {
    p.names.iter().map(|n| {
        let (mut out, mut rest) = (String::new(), n.as_str());
        while let Some(at) = rest.find('#') {
            let end = at + 1 + rest[at + 1..].bytes().take_while(u8::is_ascii_digit).count();
            out.push_str(&rest[..at]);
            if let Ok(i) = rest[at + 1..end].parse::<usize>() && !out.ends_with("enorme") { out += &keys[i]; } else { out += &rest[at..end]; }
            rest = &rest[end..];
        }
        out + rest
    }).collect()
}
/// La clase de cada tipo de los dos programas: la misma si son el mismo tipo, también si se nombran a sí mismos. Con `loose`, un tipo declarado es
/// el mismo si se llama igual, lleve lo que lleve.
fn classes(progs: [(&Program, &[String], &[String]); 2], loose: bool) -> [Vec<u64>; 2] {
    let hash = |x: &dyn Fn(&mut std::hash::DefaultHasher)| { let mut h = std::hash::DefaultHasher::new(); x(&mut h); h.finish() };
    // Primero, cada uno sin mirar sus partes.
    let named = |d: &TyDef| loose && matches!(d, TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Handle { .. });
    let mut now = progs.map(|(p, keys, names)| p.types.iter().zip(names).map(|(d, full)| {
        if named(d) { return hash(&|h| { full.hash(h); "nombre".hash(h); }); }
        let mut d = d.clone();
        parts(&mut d, &mut |t| *t = 0);
        let func = if let TyDef::Closure { func, .. } | TyDef::Gen { func, .. } = &mut d { keys[std::mem::take(func) as usize].as_str() } else { "" };
        let name = if let TyDef::Struct { name, .. } | TyDef::Enum { name, .. } = &mut d {
            let mut out = String::new();
            let mut rest = name.as_str();
            while let Some(at) = rest.find("closure#") { out.push_str(&rest[..at + 7]); rest = rest[at + 8..].trim_start_matches(|c: char| c.is_ascii_digit()); }
            *name = out + rest;
            name.clone()
        } else { String::new() };
        hash(&|h| { d.hash(h); func.hash(h); name.hash(h); full.hash(h); })
    }).collect::<Vec<u64>>());
    let count = |c: &[Vec<u64>; 2]| c.iter().flatten().collect::<HashSet<_>>().len();
    let mut n = count(&now);
    loop {
        let next = [0, 1].map(|k| progs[k].0.types.iter().enumerate().map(|(i, d)| if named(d) { now[k][i] } else { hash(&|h| { now[k][i].hash(h); parts(&mut d.clone(), &mut |t| now[k][*t as usize].hash(h)); }) }).collect::<Vec<u64>>());
        let m = count(&next);
        now = next;
        if m == n { return now; }
        n = m;
    }
}

impl Inst {
    pub(crate) fn renumber(&mut self, t: &dyn Fn(T) -> T, f: &dyn Fn(F) -> F) {
        match self {
            Inst::Bin(.., x) | Inst::Un(.., x) | Inst::Cast(.., x) | Inst::Trunc(.., x) => *x = t(*x),
            Inst::Call(_, g, _) | Inst::MakeFuture(_, g, ..) | Inst::Static(_, g) | Inst::Runs(Some(g), ..) => *g = f(*g),
            _ => {}
        }
    }
    /// Cambia el número de cada local que nombra.
    fn relocal(&mut self, f: &dyn Fn(L) -> L) {
        use Inst::*;
        fn opnd(o: &mut Opnd, f: &dyn Fn(L) -> L) { if let Opnd::Local(l) = o { *l = f(*l); } }
        fn place(p: &mut Place, f: &dyn Fn(L) -> L) { p.base = f(p.base); for x in &mut p.proj { if let Proj::Index(o) | Proj::At(o) = x { opnd(o, f); } } }
        fn args(a: &mut [crate::ir::Arg], f: &dyn Fn(L) -> L) { for a in a { match a { crate::ir::Arg::Val(o) => opnd(o, f), crate::ir::Arg::Ref(p) => place(p, f) } } }
        match self {
            Const(l, _) | Static(l, _) => *l = f(*l),
            Copy(l, p) | Take(l, p) | Ref(l, p) | Peek(l, p) | Wrap(l, _, p) | Hash(l, p) | Format(l, p) | MakeRegional(l, p) | Poll(l, p) | Finish(l, p) | Lock(l, p) | Last(l, p) | Live(l, p)
            | Tag(l, p) | Next(l, p) | Len(l, p) | Alone(l, p) | Left(l, p) | Pop(l, p) => { *l = f(*l); place(p, f); }
            Store(p, o) | Push(p, o) => { place(p, f); opnd(o, f); }
            Slice(l, p, a, b) => { *l = f(*l); place(p, f); opnd(a, f); opnd(b, f); }
            Gather(l, v) | Scatter(v, l) | Concat(l, v) => { *l = f(*l); for p in v { place(p, f); } }
            Drop(p) | Unique(p) | Print(p) => place(p, f),
            Bin(l, _, a, b, _) => { *l = f(*l); opnd(a, f); opnd(b, f); }
            Un(l, _, o, _) | Cast(l, o, _) | Trunc(l, o, _) | OpenRegion(l, o) | Fetch(l, o) => { *l = f(*l); opnd(o, f); }
            Eq(l, a, b) | Cmp(l, a, b) => { *l = f(*l); place(a, f); place(b, f); }
            MakeStruct(l, v) | MakeEnum(l, _, v) | MakeList(l, v) => { *l = f(*l); for o in v { opnd(o, f); } }
            MakeClosure(l, a) | MakeGen(l, a) | MakeFuture(l, _, a, _) | Call(l, _, a) | CallExt(l, _, a) | CallC(l, _, a) => { *l = f(*l); args(a, f); }
            Keep(a, b) => { opnd(a, f); opnd(b, f); }
            Extend(a, b) => { place(a, f); place(b, f); }
            Room(l, p, o) => { *l = f(*l); place(p, f); opnd(o, f); }
            Raw(l, _, p, v) => { *l = f(*l); if let Some(p) = p { place(p, f); } for o in v { opnd(o, f); } }
            Br(o, ..) | Ret(o) | Yield(o) | Fault(o) => opnd(o, f),
            Jump(_) | Runs(..) => {}
        }
    }
}

/// Un programa en marcha tal como lo ve quien prepara los cambios.
pub struct Unit {
    pub program: Arc<Program>,
    /// El nombre estable de cada función; vacío, si ya hay otra en su lugar.
    keys: Vec<String>,
    /// El de cada tipo declarado.
    names: Vec<String>,
    /// Los tipos que ya son otros: nadie tiene un valor suyo.
    stale: HashSet<T>,
    /// Las que ya no son la última: cuál es ahora.
    pub past: BTreeMap<F, F>,
    files: Files,
}
impl Unit {
    pub fn new(program: Arc<Program>) -> Self { let keys = keys(&program); Unit { names: type_names(&program, &keys), keys, stale: HashSet::new(), past: BTreeMap::new(), files: program.files.clone(), program } }
}
type Files = Vec<(String, String)>;
/// Lo que hay que hacer para pasar de un programa al siguiente.
pub struct Next { pub unit: Unit, /** Cómo se llama lo que cambia. */ pub names: Vec<String>, pub changed: bool, /** Si cambian tipos: cómo se convierten sus valores. */ pub plan: Option<Arc<Plan>> }

/// Cómo está escrito un tipo del programa, en una línea.
fn written(files: &[(String, String)], name: &str) -> String {
    for (_, text) in files.iter().filter(|f| ours(&f.0)) {
        let Ok(decls) = crate::lex::lex(0, text).and_then(|t| crate::parse::parse(0, t)) else { continue };
        for d in &decls {
            let Decl::Adt(a) = d else { continue };
            if a.name.name != name { continue; }
            let after = &text[a.name.span.end as usize..];
            let mut deep = 0;
            let end = after.char_indices().find(|(_, c)| { deep += match c { '{' => 1, '}' => -1, _ => 0 }; *c == '}' && deep == 0 }).map_or(after.len(), |x| x.0 + 1);
            let kind = if matches!(a.body, ast::AdtBody::Enum(_)) { "enum" } else { "struct" };
            return format!("{kind} {name}{}", after[..end].split_whitespace().collect::<Vec<_>>().join(" ").replacen('{', " {", 1).replace("  {", " {"));
        }
    }
    String::new()
}

/// Une el programa nuevo al que está en marcha. Lo que no cambia conserva su número; una función cambiada recibe otro, y la de antes se queda en
/// el suyo con el código que tenía, para quien esté a medias.
pub fn merge(old: &Unit, mut new: Program, past_code: bool) -> Next {
    let sources = new.files.clone();
    let (op, nk) = (&*old.program, keys(&new));
    let nn = type_names(&new, &nk);
    // Qué tipos llevan ahora otra cosa, aunque se llamen igual, y cuáles los llevan dentro.
    let [ol, nl] = classes([(op, &old.keys, &old.names), (&new, &nk, &nn)], true);
    let by: HashMap<u64, usize> = nl.iter().enumerate().rev().map(|(i, c)| (*c, i)).collect();
    let bodies: Vec<T> = op.types.iter().enumerate().filter(|(o, d)| {
        let Some(n) = by.get(&ol[*o]) else { return false };
        let like = |x: &T, y: &T| ol[*x as usize] == nl[*y as usize];
        !old.stale.contains(&(*o as T)) && match (d, &new.types[*n]) {
            (TyDef::Struct { fields: a, close: c, .. }, TyDef::Struct { fields: b, close: d, .. }) => c != d || a.len() != b.len() || a.iter().zip(b).any(|(x, y)| x.0 != y.0 || !like(&x.1, &y.1)),
            (TyDef::Enum { variants: a, labels: e, close: c, .. }, TyDef::Enum { variants: b, labels: g, close: d, .. }) => c != d || e != g || a.len() != b.len() || a.iter().zip(b).any(|(x, y)| x.0 != y.0 || x.1.len() != y.1.len() || x.1.iter().zip(&y.1).any(|(x, y)| !like(x, y))),
            (TyDef::Struct { .. }, TyDef::Enum { .. }) | (TyDef::Enum { .. }, TyDef::Struct { .. }) => true,
            _ => false,
        }
    }).map(|x| x.0 as T).collect();
    let touched = if bodies.is_empty() { vec![] } else { crate::morph::spread(op, bodies.iter().copied().collect()) };
    // Un marco vivo es de la función que lo creó. Si esa cambia, su tipo es otro, y cambia quien lo nombre: quien recorre un generador, y
    // quien suelta una llamada `async` a medias.
    let mut split: HashSet<usize> = HashSet::new();
    let (ty, fresh, fun, changed, really, now) = loop {
        let mut tk = nk.clone();
        for i in &split { tk[*i].push_str(" (otra)"); }
        let [oc, nc] = classes([(op, &old.keys, &old.names), (&new, &tk, &nn)], false);
        let mut first: HashMap<u64, T> = HashMap::new();
        for (i, c) in oc.iter().enumerate() { first.entry(*c).or_insert(i as T); }
        let mut fresh = vec![];
        let ty: Vec<T> = nc.iter().enumerate().map(|(i, c)| *first.entry(*c).or_insert_with(|| { fresh.push(i); (op.types.len() + fresh.len() - 1) as T })).collect();
        let same = |t: T| first[&oc[t as usize]];
        // El número que tendrá cada tipo de antes: el suyo, o el del que se llama igual.
        let now: Vec<T> = (0..op.types.len() as T).map(|t| if touched.get(t as usize) == Some(&true) && !old.stale.contains(&t) { by.get(&ol[t as usize]).map_or(same(t), |n| ty[*n]) } else { same(t) }).collect();
        // Funciones: el mismo nombre y la misma forma.
        let shape = |f: &Func, ty: &dyn Fn(T) -> T| (f.params, ty(f.ret), f.generator.map(ty), f.task.is_some(), f.locals[..f.params as usize].iter().map(|l| (ty(l.ty), l.is_ref)).collect::<Vec<_>>());
        let mut at: HashMap<_, std::collections::VecDeque<F>> = HashMap::new();
        for (i, f) in op.funcs.iter().enumerate() { if !old.keys[i].is_empty() { at.entry((old.keys[i].as_str(), shape(f, &|t| now[t as usize]))).or_default().push_back(i as F); } }
        let fun: Vec<Option<F>> = new.funcs.iter().enumerate().map(|(i, f)| at.get_mut(&(nk[i].as_str(), shape(f, &|t| ty[t as usize])))?.pop_front()).collect();
        let (t, f) = (|x: T| ty[x as usize], |x: F| fun[x as usize].unwrap_or(F::MAX));
        // Las que no son iguales, y si es solo porque un tipo suyo es otro.
        let differs = |i: usize, g: &Func, same: &dyn Fn(T) -> T| fun[i].is_some_and(|j| {
            let o = &op.funcs[j as usize];
            o.code.len() != g.code.len() || o.locals.len() != g.locals.len() || o.task.map(|k| k.result) != g.task.map(|k| k.result)
                || !o.locals.iter().zip(&g.locals).all(|(a, b)| same(a.ty) == t(b.ty) && a.is_ref == b.is_ref)
                || !o.code.iter().zip(&g.code).all(|(a, b)| { if let (Inst::CallC(_, i, _), Inst::CallC(_, k, _)) = (a, b) && op.foreign[*i as usize].symbol != new.foreign[*k as usize].symbol { return false; } let (mut a, mut b) = (a.clone(), b.clone()); a.renumber(same, &|x| x); b.renumber(&t, &f); a == b })
        });
        let changed: HashSet<usize> = new.funcs.iter().enumerate().filter(|(i, g)| differs(*i, g, &same)).map(|(i, _)| i).collect();
        let more: Vec<usize> = changed.iter().copied().filter(|i| new.funcs[*i].generator.is_some() && !split.contains(i)).collect();
        if more.is_empty() {
            let really: HashSet<usize> = if touched.is_empty() { changed.clone() } else { changed.iter().copied().filter(|i| differs(*i, &new.funcs[*i], &|t| now[t as usize])).collect() };
            break (ty, fresh, fun, changed, really, now);
        }
        split.extend(more);
    };
    let mut count = op.funcs.len() as F;
    let fun: Vec<(F, Option<F>)> = fun.into_iter().enumerate().map(|(i, j)| match j { Some(j) if !changed.contains(&i) => (j, None), j => { count += 1; (count - 1, j) } }).collect();
    let (t, f) = (|x: T| ty[x as usize], |x: F| fun[x as usize].0);
    // Las funciones de C conservan también su número: lo de antes las sigue llamando.
    let mut foreign = op.foreign.clone();
    let outside: Vec<u32> = std::mem::take(&mut new.foreign).into_iter().map(|mut x| {
        x.ret = t(x.ret);
        for q in &mut x.params { q.1 = t(q.1); }
        foreign.iter().position(|y| *y == x).unwrap_or_else(|| { foreign.push(x); foreign.len() - 1 }) as u32
    }).collect();

    let (mut types, mut type_names, mut full) = (op.types.clone(), old.names.clone(), op.names.clone());
    for i in fresh {
        type_names.push(nn[i].clone());
        full.push(new.names[i].clone());
        let mut d = new.types[i].clone();
        parts(&mut d, &mut |x| *x = t(*x));
        types.push(d);
    }
    // A quién llama una closure, lo dice su tipo.
    for (i, d) in new.types.iter().enumerate() { if let TyDef::Closure { func, .. } | TyDef::Gen { func, .. } = d && let TyDef::Closure { func: g, .. } | TyDef::Gen { func: g, .. } = &mut types[t(i as T) as usize] { *g = f(*func); } }
    // Cada archivo conserva su número: está dentro de lo ya compilado.
    let mut files = op.files.clone();
    let home: Vec<u32> = new.files.iter().map(|(n, x)| {
        let i = files.iter().rposition(|f| f.0 == *n).unwrap_or_else(|| { files.push((n.clone(), x.clone())); files.len() - 1 });
        if files[i].1 != *x { files.push((n.clone(), x.clone())); files.len() as u32 - 1 } else { i as u32 }
    }).collect();
    let (mut funcs, mut keys, mut past, mut names) = (op.funcs.clone(), old.keys.clone(), old.past.clone(), vec![]);
    funcs.resize(count as usize, Func { name: String::new(), params: 0, ret: 0, locals: vec![], code: vec![], locs: vec![], generator: None, task: None });
    keys.resize(count as usize, String::new());
    for (i, mut g) in std::mem::take(&mut new.funcs).into_iter().enumerate() {
        for x in &mut g.code { x.renumber(&t, &f); if let Inst::CallC(_, k, _) = x { *k = outside[*k as usize]; } }
        for l in &mut g.locals { l.ty = t(l.ty); }
        (g.ret, g.generator) = (t(g.ret), g.generator.map(t));
        if let Some(k) = &mut g.task { k.closer = k.closer.map(f); }
        let (to, was) = fun[i];
        if to as usize >= op.funcs.len() && (was.is_none() || really.contains(&i)) && let Some(l) = g.locs.first() && ours(&new.files[l.file as usize].0) { names.push(if g.name.starts_with("closure#") { "una closure".into() } else { g.name.clone() }); }
        for l in &mut g.locs { l.file = home[l.file as usize]; }
        if let Some(j) = was {
            for v in past.values_mut() { if *v == j { *v = to; } }
            past.insert(j, to);
            keys[j as usize].clear();
        }
        keys[to as usize].clone_from(&nk[i]);
        funcs[to as usize] = g;
    }
    // Las de antes que siguen a medias llaman a las de ahora.
    let last = |g: F| past.get(&g).copied().unwrap_or(g);
    for j in past.keys() { for x in &mut funcs[*j as usize].code { x.renumber(&|x| x, &last); } }
    // Las que ya no están no se confunden con otra que llegue con su nombre.
    let live: HashSet<F> = fun.iter().map(|x| x.0).collect();
    for (i, k) in keys.iter_mut().enumerate() { if !live.contains(&(i as F)) { k.clear(); } }
    if !past_code {
        for (_, g) in funcs.iter_mut().enumerate().filter(|x| !live.contains(&(x.0 as F))) { (g.code, g.locs) = (vec![Inst::Jump(0)], vec![Default::default()]); }
        for (i, x) in files.iter_mut().enumerate() { if !home.contains(&(i as u32)) { x.1 = String::new(); } }
    }
    names.sort();
    names.dedup();
    // Una closure cambia a quien la crea.
    if names.len() > 1 { names.retain(|n| n != "una closure"); }
    let program = Program { types, funcs, main: f(new.main), report: f(new.report), foreign, links: new.links, files, threads: new.threads, names: full, upgrades: new.upgrades.iter().map(|(a, b, g)| (t(*a), t(*b), f(*g))).collect() };
    let changed = !names.is_empty() || program.funcs.len() > op.funcs.len();
    let program = Arc::new(program);
    // Un tipo al que se vuelve deja de estar gastado.
    let used: HashSet<T> = ty.iter().copied().collect();
    let mut stale: HashSet<T> = old.stale.iter().copied().filter(|t| !used.contains(t)).collect();
    let plan = (!bodies.is_empty()).then(|| {
        stale.extend((0..op.types.len() as T).filter(|t| touched[*t as usize] && now[*t as usize] != *t && !used.contains(t)));
        let mut names: Vec<_> = bodies.iter().map(|b| crate::morph::short(&op.names[*b as usize]).to_owned()).collect();
        names.sort();
        names.dedup();
        Arc::new(Plan::new(old.program.clone(), program.clone(), past.clone(), now, touched, names, &|n| written(&old.files, n)))
    });
    if let Some(p) = &plan { names.splice(0..0, p.names.iter().cloned()); }
    Next { unit: Unit { program, keys, names: type_names, stale, past, files: sources }, names, changed, plan }
}

/// Si soltar un valor de este tipo puede hacer algo más que devolver memoria.
pub fn closes(types: &[TyDef], t: T) -> bool {
    fn go(types: &[TyDef], t: T, seen: &mut HashSet<T>) -> bool {
        if !seen.insert(t) { return false; }
        match &types[t as usize] {
            TyDef::Resource(_) | TyDef::Gen { .. } | TyDef::Future(_) | TyDef::Held(_) | TyDef::Region | TyDef::Handle { .. } | TyDef::Struct { close: true, .. } | TyDef::Enum { close: true, .. } => true,
            // Lo que otra closure o una vista mira no es suyo.
            TyDef::Closure { caps, .. } => caps.iter().any(|c| c.1 == CapMode::Own && go(types, c.2, seen)),
            TyDef::Slice(_) => false,
            d => { let mut any = false; parts(&mut d.clone(), &mut |t| any |= go(types, *t, seen)); any }
        }
    }
    go(types, t, &mut HashSet::new())
}
// ---- Pasar de un bucle al mismo bucle ----

/// Los principios de bucle, con el camino hasta cada uno: su orden entre los que tienen el mismo alrededor.
pub(crate) fn loops(f: &Func) -> Vec<(usize, usize, Vec<usize>)> {
    let mut ends: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, x) in f.code.iter().enumerate() { if let Inst::Jump(t) = x && *t as usize <= i { ends.insert(*t as usize, i); } }
    let mut out: Vec<(usize, usize, Vec<usize>)> = vec![];
    let (mut open, mut next): (Vec<(usize, usize)>, Vec<usize>) = (vec![], vec![0]);
    for (from, to) in ends {
        while open.last().is_some_and(|o| from > o.1) { open.pop(); next.pop(); }
        let path: Vec<usize> = open.iter().map(|o| o.0).chain([*next.last().unwrap()]).collect();
        open.push((*next.last().unwrap(), to));
        *next.last_mut().unwrap() += 1;
        next.push(0);
        out.push((from, to, path));
    }
    out
}

/// Qué locales se leen, desde cada principio de bucle, antes de escribirse; y cuáles solo se sueltan.
pub(crate) fn needed(f: &Func, heads: &[usize]) -> HashMap<usize, (HashSet<L>, HashSet<L>)> {
    let n = f.locals.len();
    // En dos juegos de bits: leer y soltar.
    let words = n.div_ceil(64) * 2;
    let half = words / 2;
    let mut live = vec![0u64; (f.code.len() + 1) * words];
    let bit = |l: L| (l as usize / 64, 1u64 << (l % 64));
    loop {
        let mut again = false;
        for i in (0..f.code.len()).rev() {
            let x = &f.code[i];
            let to: [Option<usize>; 2] = match x { Inst::Jump(t) => [Some(*t as usize), None], Inst::Br(_, a, b) => [Some(*a as usize), Some(*b as usize)], Inst::Ret(_) | Inst::Fault(_) => [None, None], _ => [Some(i + 1), None] };
            let mut s = vec![0u64; words];
            for t in to.into_iter().flatten() { for w in 0..words { s[w] |= live[t * words + w]; } }
            if let Some(d) = x.dst() { let (w, b) = bit(d); s[w] &= !b; s[w + half] &= !b; }
            x.places(&mut |p, only| if !only || !p.proj.is_empty() { let (w, b) = bit(p.base); s[w] |= b; });
            if let Inst::Drop(p) = x { let (w, b) = bit(p.base); s[w + half] |= b; for q in &p.proj { if let Proj::Index(Opnd::Local(l)) | Proj::At(Opnd::Local(l)) = q { let (w, b) = bit(*l); s[w] |= b; } } }
            if live[i * words..(i + 1) * words] != s[..] { live[i * words..(i + 1) * words].copy_from_slice(&s); again = true; }
        }
        if !again { break; }
    }
    heads.iter().map(|h| {
        let has = |l: usize, side: usize| live[h * words + side + l / 64] >> (l % 64) & 1 == 1;
        (*h, ((0..n).filter(|l| has(*l, 0)).map(|l| l as L).collect(), (0..n).filter(|l| has(*l, half)).map(|l| l as L).collect()))
    }).collect()
}

/// Un código con los locales numerados por orden de aparición: igual en dos funciones si hacen lo mismo con otros números.
fn plain(f: &Func, to: usize, now: &dyn Fn(T) -> T) -> Vec<(Inst, Vec<(T, bool)>)> {
    let seen: std::cell::RefCell<(HashMap<L, L>, Vec<(T, bool)>)> = Default::default();
    f.code[..to].iter().map(|x| {
        let mut x = x.clone();
        x.relocal(&|l| { let mut s = seen.borrow_mut(); let n = s.0.len() as L; if let Some(k) = s.0.get(&l) { return *k; } s.0.insert(l, n); let d = &f.locals[l as usize]; s.1.push((now(d.ty), d.is_ref)); n });
        x.renumber(now, &|f| f);
        (x, std::mem::take(&mut seen.borrow_mut().1))
    }).collect()
}

/// Dos versiones de una función en el mismo programa. `now`: el número que tiene ahora cada tipo de la vieja.
struct Link<'a> { old: &'a Func, new: &'a Func, now: &'a dyn Fn(T) -> T, pair: HashMap<L, L>, a: Loops, b: Loops }
type Loops = Vec<(usize, usize, Vec<usize>)>;
impl<'a> Link<'a> {
    fn new(old: &'a Func, new: &'a Func, now: &'a dyn Fn(T) -> T) -> Self {
        let mut x = Link { old, new, now, pair: (0..new.params).map(|l| (l, l)).collect(), a: loops(old), b: loops(new) };
        if let (Some(a), Some(b)) = (&old.task, &new.task) { x.pair.insert(b.result, a.result); }
        // Las variables, por su nombre. Si hay varias con el mismo, solo si son las mismas.
        let mut by: HashMap<&str, [Vec<L>; 2]> = HashMap::new();
        for (k, f) in [old, new].into_iter().enumerate() { for (i, l) in f.locals.iter().enumerate().skip(new.params as usize) { if let Some(n) = &l.name { by.entry(n).or_default()[k].push(i as L); } } }
        for [a, b] in by.values() { if a.len() == b.len() { for (o, n) in a.iter().zip(b) { if x.kin(*o, *n) { x.pair.insert(*n, *o); } } } }
        x
    }
    /// ¿Vale el local de antes para este de ahora?
    fn kin(&self, o: L, n: L) -> bool { let (o, n) = (&self.old.locals[o as usize], &self.new.locals[n as usize]); (self.now)(o.ty) == n.ty && o.is_ref == n.is_ref }
    /// ¿Hay los mismos bucles por ese camino?
    fn around(&self, path: &[usize]) -> Result<(), String> {
        let brothers = |v: &Loops, path: &[usize]| v.iter().filter(|l| l.2.len() == path.len() && l.2[..path.len() - 1] == path[..path.len() - 1]).count();
        for k in 1..=path.len() { if brothers(&self.a, &path[..k]) != brothers(&self.b, &path[..k]) { return Err("tiene más bucles o menos que antes, y no se sabe en cuál seguir".to_owned()); } }
        Ok(())
    }
    /// De un punto al otro. `ol` y `nl`: lo que se lee y lo que se suelta desde cada uno. `into`: donde va a quedar un resultado que está al llegar.
    fn join(&self, h: usize, to: usize, ol: &Needs, nl: &Needs, into: Option<(L, L)>) -> Result<Entry, String> {
        let (old, new) = (self.old, self.new);
        let ((reads, dropped), (wants, drops)) = (ol, nl);
        let mut pair = self.pair.clone();
        if let Some((o, n)) = into { pair.retain(|_, x| *x != o); pair.insert(n, o); }
        let pair = &pair;
        let (mut pairs, mut must) = (vec![], vec![]);
        let mut wanted: Vec<L> = wants.iter().copied().collect();
        wanted.sort();
        for l in &wanted {
            let Some(o) = pair.get(l) else { if new.locals[*l as usize].name.is_some() { return Err(format!("usa `{}`, que se crea antes de donde está", name(new, *l))); } continue };
            if !reads.contains(o) && into.is_none_or(|x| x.0 != *o) {
                if self.plain(false, h) != self.plain(true, to) { return Err(format!("ahora usa `{}`, que antes no usaba, y también ha cambiado lo de antes", name(new, *l))); }
                must.push((*o, name(new, *l).to_owned()));
            }
            pairs.push((*o, *l));
        }
        // Lo que no tiene nombre, como lo que un bucle recorre: en el mismo orden.
        let loose = |f: &Func, s: &mut dyn Iterator<Item = L>, known: &dyn Fn(L) -> bool| { let mut v: Vec<L> = s.filter(|l| !known(*l) && f.locals[*l as usize].name.is_none()).collect(); v.sort(); v };
        let taken: HashSet<L> = pair.values().copied().collect();
        let (is_old, is_new) = (|l: L| taken.contains(&l), |l: L| pair.contains_key(&l));
        let (from, into_) = (loose(old, &mut reads.iter().copied(), &is_old), loose(new, &mut wants.iter().copied(), &is_new));
        if from.len() != into_.len() || from.iter().zip(&into_).any(|(x, y)| !self.kin(*x, *y)) { return Err("lo que tiene a medias ha cambiado".to_owned()); }
        pairs.extend(from.into_iter().zip(into_));
        // Los que solo se sueltan después: los que no tengan pareja estarán vacíos, o se mira al pasar.
        for l in drops.difference(wants) { if let Some(o) = pair.get(l) { pairs.push((*o, *l)); } }
        let (more, mut left) = (loose(old, &mut dropped.difference(reads).copied(), &is_old), loose(new, &mut drops.difference(wants).copied(), &is_new));
        for l in more { if let Some(k) = left.iter().position(|x| self.kin(l, *x)) { pairs.push((l, left.remove(k))); } }
        if let (Some(a), Some(b)) = (&old.task, &new.task) && !pairs.contains(&(a.result, b.result)) { pairs.push((a.result, b.result)); }
        if let Some(x) = into && !pairs.contains(&x) { pairs.push(x); }
        Ok(Entry { to, pairs, must })
    }
    fn plain(&self, new: bool, to: usize) -> Vec<(Inst, Vec<(T, bool)>)> { if new { plain(self.new, to, &|t| t) } else { plain(self.old, to, self.now) } }
}
type Needs = (HashSet<L>, HashSet<L>);

/// Cómo se pasa de `old` a `new`, dos versiones de la misma función en el mismo programa, desde cada principio de bucle.
pub fn entries(old: &Func, new: &Func) -> Entries {
    let k = Link::new(old, new, &|t| t);
    let heads = |v: &Loops| v.iter().map(|l| l.0).collect::<Vec<_>>();
    let (ol, nl) = (needed(old, &heads(&k.a)), needed(new, &heads(&k.b)));
    k.a.iter().map(|(h, _, path)| (*h, k.around(path).and_then(|()| {
        let to = k.b.iter().find(|l| l.2 == *path).expect("mismo camino").0;
        k.join(*h, to, &ol[h], &nl[&to], None)
    }))).collect()
}
/// Lo mismo desde donde está parada: `pc`, según `at`.
pub fn link_at(old: &Func, new: &Func, now: &dyn Fn(T) -> T, pc: usize, at: At) -> Result<Entry, String> {
    let k = Link::new(old, new, now);
    let go = |h: usize, to: usize, into| k.join(h, to, &needed(old, &[h])[&h], &needed(new, &[to])[&to], into);
    if at == At::Start { return go(0, 0, None); }
    let here = if at == At::After { pc - 1 } else { pc };
    if let Inst::Jump(h) = &old.code[here] && at == At::Here && *h as usize <= here {
        let path = &k.a.iter().find(|l| l.0 == *h as usize).expect("bucle").2;
        k.around(path)?;
        return go(*h as usize, k.b.iter().find(|l| l.2 == *path).expect("mismo camino").0, None);
    }
    // La misma llamada: a lo mismo, en el mismo bucle y en el mismo orden.
    #[derive(PartialEq)]
    enum Step<'x> { Call(F), Ext(&'x str), C(u32), Yield, Next, Poll }
    fn step(x: &Inst) -> Option<Step<'_>> { Some(match x { Inst::Call(_, f, _) => Step::Call(*f), Inst::CallExt(_, n, _) => Step::Ext(n), Inst::CallC(_, n, _) => Step::C(*n), Inst::Yield(_) => Step::Yield, Inst::Next(..) => Step::Next, Inst::Poll(..) => Step::Poll, _ => return None }) }
    let inside = |v: &Loops, pc: usize| v.iter().filter(|l| l.0 <= pc && pc <= l.1).max_by_key(|l| l.2.len()).map(|l| l.2.clone()).unwrap_or_default();
    let what = step(&old.code[here]).ok_or("está en mitad de algo que no se puede seguir en la nueva")?;
    let path = inside(&k.a, here);
    k.around(&path)?;
    let all = |f: &Func, v: &Loops| f.code.iter().enumerate().filter(|(i, x)| step(x).as_ref() == Some(&what) && inside(v, *i) == path).map(|x| x.0).collect::<Vec<_>>();
    let (a, b) = (all(old, &k.a), all(new, &k.b));
    if a.len() != b.len() { return Err("no se sabe por qué llamada va: ahora hay más, o menos, de las iguales a esa".into()); }
    let to = b[a.iter().position(|i| *i == here).expect("está en la lista")];
    if at == At::Here { return go(here, to, None); }
    let into = match (old.code[here].dst(), new.code[to].dst()) { (Some(o), Some(n)) if k.kin(o, n) => Some((o, n)), (None, None) => None, _ => return Err("lo que da la llamada en la que está ahora es otra cosa".into()) };
    go(here + 1, to + 1, into)
}
fn name(f: &Func, l: L) -> &str { f.locals[l as usize].name.as_deref().unwrap_or("…") }
