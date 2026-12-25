//! Recarga en caliente: cambiar el código de un programa sin pararlo (F0-D17 §7, niveles H1 y H1b).
//!
//! Un hilo mira los archivos. Cuando cambian, compila el programa entero, dice si el cambio cabe en el que está en
//! marcha (`refusals`) y une la IR nueva a la vieja (`merge`): cada tipo y cada función conservan su número y lo nuevo
//! va al final. Por eso los valores vivos, que solo saben de números, siguen valiendo sin tocarlos.
//!
//! Lo que ejecuta el programa mira `Hot::ready` donde un bucle o una llamada pasa siempre, y cambia el programa entero
//! de una vez cuando ninguna función cambiada está a medias. La única excepción es la que está al principio de una
//! vuelta de un bucle: sigue en el mismo bucle de la nueva, con sus variables (`Entry`).
use crate::ast::{self, Decl};
use crate::diag::quote;
use crate::ir::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Sitios de más en el marco de un generador, para las variables que añada un cambio.
pub const SPARE: usize = 64;

/// Cómo se pasa del principio de una vuelta de un bucle al mismo sitio de la función nueva.
#[derive(Clone, Debug)]
pub struct Entry {
    pub to: usize,
    /// De qué local viejo sale cada uno que no está en su sitio.
    pub moves: Vec<(L, L)>,
    /// Los que pueden tener un valor al llegar. Otro local que lo tenga impide pasar.
    pub keep: HashSet<L>,
    /// Los que el bucle nuevo lee y el viejo no: tienen que tener valor. No lo tienen si la función ya venía de otro cambio.
    pub must: Vec<(L, String)>,
}
/// Una función cambiada: por cada principio de bucle de la vieja, por dónde sigue en la nueva o por qué no puede.
pub type Entries = HashMap<usize, Result<Entry, String>>;

pub struct Edit {
    pub id: u64,
    pub program: Box<Program>,
    pub changed: HashMap<F, Entries>,
    /// Lo que se enseña: las funciones y constantes cambiadas o nuevas.
    pub names: Vec<String>,
    pub since: Instant,
}

#[derive(Default)]
struct State { next: Option<Edit>, /** El último cambio puesto en marcha. */ done: u64, /** Por qué no entra todavía, y si se sabe porque ha llegado a donde podía entrar. */ why: Option<(String, bool)>, told: bool }
pub struct Hot { pub ready: AtomicBool, state: Mutex<State>, json: bool }

impl Hot {
    fn state(&self) -> std::sync::MutexGuard<'_, State> { self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    /// El cambio que espera, si `fits` dice que cabe ahora. Si no, `fits` cuenta por qué.
    pub fn take(&self, fits: impl FnOnce(&Edit) -> Result<(), (String, bool)>) -> Option<Edit> {
        let mut s = self.state();
        let Some(e) = &s.next else { self.ready.store(false, Relaxed); return None };
        if let Err(why) = fits(e) { if why.1 || !s.why.as_ref().is_some_and(|w| w.1) { s.why = Some(why); } return None; }
        let e = s.next.take()?;
        (s.done, s.why) = (e.id, None);
        self.ready.store(false, Relaxed);
        self.applied(&e);
        Some(e)
    }
    fn applied(&self, e: &Edit) { self.say("applied", &format!("recarga hecha: {}", e.names.join(", ")), &[("functions", list(&e.names))]); }
    fn say(&self, status: &str, text: &str, more: &[(&str, String)]) {
        if !self.json { eprintln!("{text}"); return; }
        let more: String = more.iter().map(|(k, v)| format!(",{}:{v}", quote(k))).collect();
        eprintln!("{{\"reload\":{},\"message\":{}{more}}}", quote(status), quote(text));
    }
}
/// Por qué no entra un cambio mientras esa función esté en marcha.
pub fn waits(g: &Func, entries: &Entries) -> String {
    let name = crate::interp::short_name(&g.name);
    let name = if name.starts_with("closure#") { "una closure".to_owned() } else { format!("`{name}`") };
    match entries.values().find_map(|x| x.as_ref().err()) {
        Some(why) => format!("{name} está en marcha, y {why}"),
        None if entries.is_empty() => format!("{name} está en marcha y tiene que acabar"),
        None => format!("{name} está en marcha, y no ha llegado al final de una vuelta de su bucle"),
    }
}
pub fn stopped(g: &Func) -> String { format!("hay una llamada a `{}` a medias, parada en un `await` o en un `yield`", crate::interp::short_name(&g.name)) }

/// Un ejecutable en marcha que carga cada cambio como una biblioteca. Hablan por dos archivos de una carpeta temporal.
pub struct Native { dir: crate::toolchain::Workspace, options: crate::toolchain::Options, read: usize }
impl Native {
    /// Construye el ejecutable de un programa ya preparado (`prepare`).
    pub fn new(p: &Program, options: crate::toolchain::Options) -> Result<Self, String> {
        let dir = crate::toolchain::Workspace::new()?;
        crate::toolchain::hot_host(&crate::cgen::hot::host(p)?, dir.path(), &options)?;
        std::fs::write(dir.path().join("dice"), "").map_err(|e| e.to_string())?;
        Ok(Native { dir, options, read: 0 })
    }
    /// La orden que lo ejecuta.
    pub fn command(&self) -> std::process::Command {
        let d = self.dir.path();
        let mut c = std::process::Command::new(d.join("programa").with_extension(std::env::consts::EXE_EXTENSION));
        c.env("NEXO_HOT_IN", d.join("cambio")).env("NEXO_HOT_OUT", d.join("dice")).env("NEXO_HOT_PID", std::process::id().to_string());
        c
    }
    pub fn folder(&self) -> PathBuf { self.dir.path().into() }
    fn send(&mut self, base: &Program, e: &Edit, on: u64) -> Result<(), String> {
        let code = crate::cgen::hot::library(&e.program, &crate::cgen::hot::Change { old: base, changed: &e.changed }, e.id, on)?;
        let made = crate::toolchain::hot_library(&code, self.dir.path(), &format!("cambio{}", e.id), &self.options)?;
        self.write(&made.to_string_lossy());
        Ok(())
    }
    fn write(&mut self, line: &str) { let _ = std::fs::write(self.dir.path().join("cambio"), format!("{line}\n")); }
    /// Las líneas nuevas: qué, con qué cambio, en qué función y por qué.
    fn heard(&mut self) -> Vec<(char, u64, F, String)> {
        let all = std::fs::read(self.dir.path().join("dice")).unwrap_or_default();
        let new = &all[self.read.min(all.len())..];
        let end = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.read += end;
        String::from_utf8_lossy(&new[..end]).lines().filter_map(|l| { let mut w = l.splitn(4, ' '); Some((w.next()?.chars().next()?, w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next().unwrap_or("").to_owned())) }).collect()
    }
}
fn list(names: &[String]) -> String { format!("[{}]", names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(",")) }

/// Pone en marcha el hilo que mira los archivos de `p`. `load` vuelve a compilar.
pub fn watch(p: &Program, json: bool, native: Option<Native>, load: impl Fn() -> Result<Program, crate::check::Rejected> + Send + 'static) -> Arc<Hot> {
    let hot = Arc::new(Hot { ready: AtomicBool::new(false), state: Mutex::default(), json });
    let (h, base) = (hot.clone(), p.clone());
    std::thread::Builder::new().stack_size(1 << 30).spawn(move || Watcher { hot: h, files: base.files.clone(), base, sent: None, last: 0, native, done: 0 }.run(&load)).expect("no se pudo crear el hilo de la recarga");
    hot
}

type Files = Vec<(String, String)>;
struct Watcher { hot: Arc<Hot>, /** Lo que está en marcha, y sus archivos: los del programa unido llevan además los de antes. */ base: Program, files: Files, sent: Option<(u64, Program, Files)>, last: u64, native: Option<Native>, /** El número del cambio que está puesto. */ done: u64 }
impl Watcher {
    fn run(mut self, load: &dyn Fn() -> Result<Program, crate::check::Rejected>) {
        let mut seen: BTreeMap<PathBuf, u64> = self.base.files.iter().filter(|f| ours(&f.0)).map(|(n, t)| (n.into(), print(t.as_bytes()))).collect();
        loop {
            std::thread::sleep(Duration::from_millis(60));
            let mut late = self.listen();
            self.remind();
            let read = |seen: &BTreeMap<PathBuf, u64>| -> Option<BTreeMap<PathBuf, u64>> { seen.keys().map(|p| Some((p.clone(), print(without_mark(&std::fs::read(p).ok()?))))).collect() };
            let Some(now) = read(&seen) else { continue };
            if now == seen && !late { continue; }
            // Un editor puede escribir en varias veces, y un cambio, tocar varios archivos.
            std::thread::sleep(Duration::from_millis(40));
            if read(&seen).as_ref() != Some(&now) { continue; }
            late |= self.listen();
            let _ = late;
            seen = now;
            let new = load();
            if let Ok(p) = &new { seen = p.files.iter().filter(|f| ours(&f.0)).map(|(n, t)| (n.into(), print(t.as_bytes()))).collect(); }
            self.offer(new);
        }
    }
    /// Lo que ya está puesto pasa a ser la base; lo que aún no lo está se retira, porque hay algo más nuevo.
    fn settle(&mut self) {
        self.listen();
        let mut s = self.hot.state();
        if s.next.is_some() && let Some(n) = &mut self.native { n.write(&format!("- {}", self.last)); }
        s.next = None;
        self.hot.ready.store(false, Relaxed);
        (s.why, s.told) = (None, false);
        if let Some((id, p, files)) = self.sent.take() && s.done == id { (self.base, self.files) = (p, files); }
    }
    fn offer(&mut self, new: Result<Program, crate::check::Rejected>) {
        self.settle();
        let new = match new {
            Ok(p) => p,
            Err((files, errors)) => {
                if !self.hot.json { for d in &errors { eprintln!("{}", crate::diag::render(&files, d)); } }
                return self.hot.say("invalid", "recarga: el programa nuevo tiene errores; sigue en marcha el anterior", &[("errors", crate::diag::json_list(&files, &errors))]);
            }
        };
        if !new.foreign.is_empty() { return self.hot.say("restart", "recarga: usa una librería de C; reinicia el programa", &[]); }
        let refusals = refusals(&self.files, &new.files);
        if let Some(first) = refusals.first() {
            let mut fields: Vec<_> = refusals.iter().map(|r| r.field.to_owned()).collect();
            fields.sort();
            fields.dedup();
            let mut text = String::from("error[NX-E1701]: este cambio pide reiniciar; sigue en marcha el programa anterior");
            for r in &refusals { text += &format!("\n  {}: {}", r.name, r.text); }
            let all: Vec<_> = refusals.iter().map(|r| format!("{{\"cause\":{},\"name\":{},\"message\":{}}}", quote(r.cause), quote(&r.name), quote(&r.text))).collect();
            return self.hot.say("restart", &text, &[("code", quote("NX-E1701")), ("cause", quote(first.cause)), ("changed_fields", list(&fields)), ("changes", format!("[{}]", all.join(",")))]);
        }
        let files = new.files.clone();
        let (program, changed, names) = merge(&self.base, new);
        if names.is_empty() && changed.is_empty() { if self.native.is_none() { (self.base, self.files) = (program, files); } return self.hot.say("unchanged", "recarga: nada que cambiar en lo que se ejecuta", &[]); }
        self.last += 1;
        self.sent = Some((self.last, program.clone(), files));
        let edit = Edit { id: self.last, program: Box::new(program), changed, names, since: Instant::now() };
        if let Some(n) = &mut self.native {
            if let Err(e) = n.send(&self.base, &edit, self.done) { self.sent = None; return self.hot.say("failed", &format!("recarga: {e}"), &[]); }
            self.hot.state().next = Some(Edit { since: Instant::now(), ..edit });
            return;
        }
        self.hot.state().next = Some(edit);
        self.hot.ready.store(true, Release);
    }
    /// Lo que ha dicho el ejecutable. `true`: el último cambio se hizo sobre algo que ya no está puesto, y hay que repetirlo.
    fn listen(&mut self) -> bool {
        let Some(n) = &mut self.native else { return false };
        let mut late = false;
        for (what, id, f, text) in n.heard() {
            let mut s = self.hot.state();
            match what {
                'a' => {
                    self.done = id;
                    if s.next.as_ref().is_some_and(|e| e.id == id) { let e = s.next.take().unwrap(); (s.done, s.why) = (id, None); self.hot.applied(&e); }
                    if let Some((i, p, files)) = self.sent.take_if(|x| x.0 == id) { s.done = i; (self.base, self.files) = (p, files); }
                }
                's' => late |= id == self.last,
                'e' => { s.next = None; self.hot.say("failed", &format!("recarga: no se pudo cargar el cambio: {text}"), &[]); }
                _ => if let Some(e) = s.next.as_ref().filter(|e| e.id == id && e.changed.contains_key(&f)) {
                    let g = &self.base.funcs[f as usize];
                    let why = if what == 'w' { format!("`{}` está en marcha, y {text}", crate::interp::short_name(&g.name)) }
                        else if g.generator.is_some() && e.changed[&f].values().all(Result::is_ok) { stopped(g) } else { waits(g, &e.changed[&f]) };
                    s.why = Some((why, what == 'w'));
                },
            }
        }
        late
    }
    /// Dice una vez que un cambio sigue esperando, y a qué.
    fn remind(&mut self) {
        let mut s = self.hot.state();
        let Some(e) = &s.next else { return };
        if s.told || e.since.elapsed() < Duration::from_millis(600) { return; }
        let names = list(&e.names);
        let why = s.why.clone().map(|w| w.0).unwrap_or_else(|| "el programa está esperando fuera de Nexo: a que alguien escriba, a la red o al reloj".into());
        s.told = true;
        drop(s);
        self.hot.say("waiting", &format!("recarga en espera: {why}. Entrará en cuanto pueda; si no puede, reinicia"), &[("reason", quote(&why)), ("functions", names)]);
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
enum Kind { Fn, Type, Const, Alias, Trait }
/// Lo que una declaración enseña a las demás, en partes: qué se dice si cambia cada una.
struct Face { kind: Kind, parts: [String; 4] }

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
    (f.with, f.origins, f.public) = (None, Default::default(), false);
    Face { kind: Kind::Fn, parts: [bare(&f), promises, origins, public] }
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
                    let types = match &a.body {
                        ast::AdtBody::Struct(f) => bare(&f.iter().map(|f| &f.ty).collect::<Vec<_>>()),
                        ast::AdtBody::Enum(v) => bare(&v.iter().map(|v| &v.payload).collect::<Vec<_>>()),
                        ast::AdtBody::Handle(_) => String::new(),
                    };
                    add(a.name.name.clone(), Face { kind: Kind::Type, parts: [types, bare(d), String::new(), String::new()] });
                }
                Decl::Const { name, public, ty, .. } => add(name.name.clone(), Face { kind: Kind::Const, parts: [bare(ty), String::new(), String::new(), public.to_string()] }),
                Decl::Alias { name, .. } => add(name.name.clone(), Face { kind: Kind::Alias, parts: whole() }),
                Decl::Trait { name, .. } => {
                    let mut d = d.clone();
                    if let Decl::Trait { methods, .. } = &mut d { for m in methods { if let Some(b) = &mut m.body { *b = ast::Block::default(); } } }
                    add(name.name.clone(), Face { kind: Kind::Trait, parts: [bare(&d), String::new(), String::new(), String::new()] });
                }
                Decl::Impl { tr, ty, methods, .. } => {
                    let of = |t: &ast::Type| text.get(t.span.start as usize..t.span.end as usize).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
                    for m in methods { add(format!("{}.{} ({})", of(ty), m.name.name, of(tr)), function(m)); }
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
    let mut out = vec![];
    let mut add = |cause, field, name: &str, text: &str| out.push(Refusal { cause, field, name: name.into(), text: text.into() });
    for (at, o) in &old {
        let name = &at.1;
        let n = new.get(at).filter(|n| n.kind == o.kind);
        match (o.kind, n) {
            (Kind::Trait, n) if n.is_none_or(|n| n.parts != o.parts) => add("trait_reload_unsupported", if n.is_some() { "signature" } else { "removed" }, name, "es un trait, y sus requisitos no se cambian en marcha"),
            (Kind::Alias, n) if n.is_none_or(|n| n.parts != o.parts) => add("alias_reload_unsupported", if n.is_some() { "signature" } else { "removed" }, name, "es otro nombre de un tipo, y no se cambia en marcha"),
            (_, None) => add("declaration_removed", "removed", name, "ya no está, y el programa en marcha puede estar usándola"),
            (Kind::Type, Some(n)) if n.parts[0] != o.parts[0] => add("frame_layout_changed", "frame_layout", name, "tiene otros datos dentro, y puede haber valores vivos con los de antes"),
            (Kind::Type, Some(n)) if n.parts != o.parts => add("contracts_changed", "public_interface", name, "han cambiado sus nombres o sus atributos"),
            (Kind::Fn | Kind::Const, Some(n)) => {
                if n.parts[0] != o.parts[0] { add("signature_changed", "signature", name, if o.kind == Kind::Const { "tiene otro tipo" } else { "tiene otra firma" }); }
                if n.parts[1] != o.parts[1] { add("contracts_changed", "contracts", name, "promete otra cosa en su `with`"); }
                if n.parts[2] != o.parts[2] { add("contracts_changed", "provenance", name, "dice otra cosa de lo que deja prestado"); }
                if n.parts[3] != o.parts[3] { add("contracts_changed", "public_interface", name, "ha pasado de pública a privada, o al revés"); }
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
            if let Inst::MakeClosure(l, _) = x && let TyDef::Closure { func, .. } = p.types[f.locals[*l as usize].ty as usize] && !mine.contains(&(func as usize)) { mine.push(func as usize); }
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
            if depth > 50 { return "…".into(); }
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
fn parts(d: &mut TyDef, f: &mut dyn FnMut(&mut T)) {
    match d {
        TyDef::List(t) | TyDef::Array(t, _) | TyDef::Slice(t) | TyDef::Future(t) | TyDef::Common(t) | TyDef::Held(t) | TyDef::Regional(t) | TyDef::Raw(t) | TyDef::Shared(t) | TyDef::Gen { item: t, .. } => f(t),
        TyDef::Struct { fields, .. } => for x in fields { f(&mut x.1); },
        TyDef::Enum { variants, .. } => for v in variants { for t in &mut v.1 { f(t); } },
        TyDef::Closure { caps, .. } => for c in caps { f(&mut c.2); },
        _ => {}
    }
}
/// La clase de cada tipo de los dos programas: la misma si son el mismo tipo, también si se nombran a sí mismos.
fn classes(progs: [(&Program, &[String]); 2]) -> [Vec<u64>; 2] {
    let hash = |x: &dyn Fn(&mut std::hash::DefaultHasher)| { let mut h = std::hash::DefaultHasher::new(); x(&mut h); h.finish() };
    // Primero, cada uno sin mirar sus partes.
    let mut now = progs.map(|(p, keys)| p.types.iter().map(|d| {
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
        hash(&|h| { d.hash(h); func.hash(h); name.hash(h); })
    }).collect::<Vec<u64>>());
    let count = |c: &[Vec<u64>; 2]| c.iter().flatten().collect::<HashSet<_>>().len();
    let mut n = count(&now);
    loop {
        let next = [0, 1].map(|k| progs[k].0.types.iter().enumerate().map(|(i, d)| hash(&|h| { now[k][i].hash(h); parts(&mut d.clone(), &mut |t| now[k][*t as usize].hash(h)); })).collect::<Vec<u64>>());
        let m = count(&next);
        now = next;
        if m == n { return now; }
        n = m;
    }
}

impl Inst {
    fn renumber(&mut self, t: &dyn Fn(T) -> T, f: &dyn Fn(F) -> F) {
        match self {
            Inst::Bin(.., x) | Inst::Un(.., x) | Inst::Cast(.., x) | Inst::Trunc(.., x) => *x = t(*x),
            Inst::Call(_, g, _) | Inst::MakeFuture(_, g, ..) | Inst::Static(_, g) | Inst::Runs(Some(g), _) => *g = f(*g),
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

/// El programa nuevo con los números del viejo, qué funciones cambian y cómo se llama lo que cambia.
pub fn merge(old: &Program, mut new: Program) -> (Program, HashMap<F, Entries>, Vec<String>) {
    let (ok, nk) = (keys(old), keys(&new));
    let [oc, nc] = classes([(old, &ok), (&new, &nk)]);
    // Tipos.
    let mut first: HashMap<u64, T> = HashMap::new();
    for (i, c) in oc.iter().enumerate() { first.entry(*c).or_insert(i as T); }
    let mut types = old.types.clone();
    let mut fresh = vec![];
    let ty: Vec<T> = nc.iter().enumerate().map(|(i, c)| *first.entry(*c).or_insert_with(|| { fresh.push(i); (types.len() + fresh.len() - 1) as T })).collect();
    // Funciones: el mismo nombre y la misma forma.
    let shape = |f: &Func, ty: &dyn Fn(T) -> T| (f.params, ty(f.ret), f.generator.map(ty), f.task.is_some(), f.locals[..f.params as usize].iter().map(|l| (ty(l.ty), l.is_ref)).collect::<Vec<_>>());
    // El primero de su clase, que es al que van los del programa nuevo.
    let same = |t: T| first[&oc[t as usize]];
    let mut at: HashMap<_, std::collections::VecDeque<F>> = HashMap::new();
    for (i, f) in old.funcs.iter().enumerate() { at.entry((ok[i].as_str(), shape(f, &same))).or_default().push_back(i as F); }
    let mut count = old.funcs.len();
    let fun: Vec<F> = new.funcs.iter().enumerate().map(|(i, f)| at.get_mut(&(nk[i].as_str(), shape(f, &|t| ty[t as usize]))).and_then(|q| q.pop_front()).unwrap_or_else(|| { count += 1; count as F - 1 })).collect();
    let (t, f) = (|x: T| ty[x as usize], |x: F| fun[x as usize]);
    for i in fresh {
        let mut d = new.types[i].clone();
        parts(&mut d, &mut |x| *x = t(*x));
        if let TyDef::Closure { func, .. } | TyDef::Gen { func, .. } = &mut d { *func = f(*func); }
        types.push(d);
    }
    let shown = |g: &Func, p: &Program| -> Option<String> {
        let ours = g.locs.first().is_some_and(|l| ours(&p.files[l.file as usize].0));
        ours.then(|| if g.name.starts_with("closure#") { "una closure".into() } else { g.name.clone() })
    };
    let mut funcs: Vec<Option<Func>> = vec![None; count];
    let (mut changed, mut names) = (HashMap::new(), vec![]);
    for (i, mut g) in std::mem::take(&mut new.funcs).into_iter().enumerate() {
        for x in &mut g.code { x.renumber(&t, &f); }
        for l in &mut g.locals { l.ty = t(l.ty); }
        (g.ret, g.generator) = (t(g.ret), g.generator.map(t));
        if let Some(k) = &mut g.task { k.closer = k.closer.map(f); }
        let to = fun[i];
        match old.funcs.get(to as usize) {
            None => names.extend(shown(&g, &new)),
            Some(o) => {
                let equal = o.code == g.code && o.task == g.task && o.locals.len() == g.locals.len() && o.locals.iter().zip(&g.locals).all(|(a, b)| same(a.ty) == b.ty && a.is_ref == b.is_ref);
                if !equal {
                    let entries = align(o, &mut g, &types, &same);
                    names.extend(shown(&g, &new));
                    changed.insert(to, entries);
                }
            }
        }
        funcs[to as usize] = Some(g);
    }
    // Quien mira una lista constante la tiene prestada mientras está en marcha.
    let users: Vec<F> = funcs.iter().enumerate().filter(|(i, g)| !changed.contains_key(&(*i as F)) && *i < old.funcs.len() && g.as_ref().is_some_and(|g| g.code.iter().any(|x| matches!(x, Inst::Static(_, c) if changed.contains_key(c))))).map(|(i, _)| i as F).collect();
    for u in users { let e = align(&old.funcs[u as usize], funcs[u as usize].as_mut().unwrap(), &types, &same); changed.insert(u, e); }
    // Cada archivo conserva su número: está dentro de lo ya compilado. Las funciones que ya no están pueden seguir en una closure o en
    // un generador, y se quedan con el texto en que se escribieron.
    let mut files = old.files.clone();
    let home: Vec<u32> = new.files.iter().map(|(n, t)| {
        let i = files.iter().position(|f| f.0 == *n).unwrap_or_else(|| { files.push((n.clone(), String::new())); files.len() - 1 });
        files[i].1.clone_from(t);
        i as u32
    }).collect();
    let mut moved: HashMap<u32, u32> = HashMap::new();
    let funcs = funcs.into_iter().enumerate().map(|(i, g)| match g {
        Some(mut g) => { for l in &mut g.locs { l.file = home[l.file as usize]; } g }
        None => {
            let mut g = old.funcs[i].clone();
            for l in &mut g.locs {
                if files[l.file as usize].1 == old.files[l.file as usize].1 { continue; }
                l.file = *moved.entry(l.file).or_insert_with(|| { files.push(old.files[l.file as usize].clone()); files.len() as u32 - 1 });
            }
            g
        }
    }).collect();
    names.sort();
    names.dedup();
    // Una constante pequeña no cambia ninguna función propia si nadie la usa; una closure cambia a quien la crea.
    if names.len() > 1 { names.retain(|n| n != "una closure"); }
    (Program { types, funcs, main: f(new.main), report: f(new.report), foreign: vec![], links: new.links, files, threads: false }, changed, names)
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
/// Un programa que se va a cambiar en marcha: en un hilo, y con el marco de cada llamada `async` aparte, porque puede crecer.
pub fn prepare(p: &mut Program) {
    p.threads = false;
    for f in &mut p.funcs { for i in &mut f.code { if let Inst::MakeFuture(.., k) = i { *k = None; } } }
}

// ---- Pasar de un bucle al mismo bucle ----

/// Los principios de bucle, con el camino hasta cada uno: su orden entre los que tienen el mismo alrededor.
fn loops(f: &Func) -> Vec<(usize, usize, Vec<usize>)> {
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
fn needed(f: &Func, heads: &[usize]) -> HashMap<usize, (HashSet<L>, HashSet<L>)> {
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

/// Da a los locales de la función nueva los números de la vieja, y dice cómo se pasa de una a otra en cada bucle.
fn align(old: &Func, new: &mut Func, types: &[TyDef], same: &dyn Fn(T) -> T) -> Entries {
    let kind = |f: &Func, l: usize| { let x = &f.locals[l]; (same_or(types, x.ty, same, f as *const Func == old as *const Func), x.is_ref) };
    let mut to: Vec<Option<L>> = vec![None; new.locals.len()];
    let mut used = vec![false; old.locals.len()];
    for l in 0..new.params as usize { to[l] = Some(l as L); used[l] = true; }
    if let (Some(a), Some(b)) = (&old.task, &new.task) { to[b.result as usize] = Some(a.result); used[a.result as usize] = true; }
    // Las variables, por su nombre. Si hay varias con el mismo, solo si son las mismas.
    let mut by: HashMap<&str, [Vec<usize>; 2]> = HashMap::new();
    for (k, f) in [old, &*new].into_iter().enumerate() { for (i, l) in f.locals.iter().enumerate().skip(new.params as usize) { if let Some(n) = &l.name { by.entry(n).or_default()[k].push(i); } } }
    for [a, b] in by.values() {
        if a.len() != b.len() { continue; }
        for (x, y) in a.iter().zip(b) { if kind(old, *x) == kind(new, *y) && !used[*x] && to[*y].is_none() { to[*y] = Some(*x as L); used[*x] = true; } }
    }
    let known: Vec<bool> = to.iter().map(Option::is_some).collect();
    // Los demás, en el primer sitio sin nombre que sirva, y si no, al final.
    let mut free: HashMap<(T, bool), std::collections::VecDeque<L>> = HashMap::new();
    for (i, l) in old.locals.iter().enumerate() { if !used[i] && l.name.is_none() { free.entry(kind(old, i)).or_default().push_back(i as L); } }
    let mut size = old.locals.len();
    let to: Vec<L> = to.into_iter().enumerate().map(|(i, x)| x.or_else(|| free.get_mut(&kind(new, i))?.pop_front()).unwrap_or_else(|| { size += 1; size as L - 1 })).collect();
    let mut locals = old.locals.clone();
    locals.resize(size, Local { ty: 0, is_ref: false, name: None });
    for (i, l) in new.locals.iter().enumerate() { locals[to[i] as usize] = l.clone(); }
    for x in &mut new.code { x.relocal(&|l| to[l as usize]); }
    if let Some(k) = &mut new.task { k.result = to[k.result as usize]; }
    let named: HashSet<L> = known.iter().zip(&to).filter(|(k, _)| **k).map(|(_, l)| *l).collect();
    new.locals = locals;

    let (a, b) = (loops(old), loops(new));
    let heads = |v: &[(usize, usize, Vec<usize>)]| v.iter().map(|l| l.0).collect::<Vec<_>>();
    let (ol, nl) = (needed(old, &heads(&a)), needed(new, &heads(&b)));
    let brothers = |v: &[(usize, usize, Vec<usize>)], path: &[usize]| v.iter().filter(|l| l.2.len() == path.len() && l.2[..path.len() - 1] == path[..path.len() - 1]).count();
    a.iter().map(|(h, _, path)| (*h, (|| {
        for k in 1..=path.len() { if brothers(&a, &path[..k]) != brothers(&b, &path[..k]) { return Err("tiene más bucles o menos que antes, y no se sabe en cuál seguir".to_owned()); } }
        let to = b.iter().find(|l| l.2 == *path).expect("mismo camino").0;
        let ((reads, dropped), (wants, drops)) = (&ol[h], &nl[&to]);
        let loose = |f: &Func, s: &HashSet<L>, named: &dyn Fn(L) -> bool| { let mut v: Vec<L> = s.iter().copied().filter(|l| !named(*l) && f.locals[*l as usize].name.is_none()).collect(); v.sort(); v };
        let is = |l: L| named.contains(&l);
        let mut must = vec![];
        for l in wants {
            if is(*l) { if !reads.contains(l) { must.push((*l, name(new, *l).to_owned())); }
                if !reads.contains(l) && !(old.code.get(..*h) == new.code.get(..to)) { return Err(format!("ahora el bucle usa `{}`, que antes no usaba, y también ha cambiado lo de antes del bucle", name(new, *l))); } }
            else if new.locals[*l as usize].name.is_some() { return Err(format!("el bucle usa `{}`, que se crea antes de entrar en él", name(new, *l))); }
        }
        let (from, into) = (loose(old, reads, &is), loose(new, wants, &is));
        if from.len() != into.len() || from.iter().zip(&into).any(|(x, y)| kind(old, *x as usize) != kind(new, *y as usize)) { return Err("lo que recorre el bucle ha cambiado".to_owned()); }
        // Los que solo se sueltan después: los que no tengan pareja estarán vacíos, o se mira al pasar.
        let (more, mut left) = (loose(old, &dropped.difference(reads).copied().collect(), &is), loose(new, &drops.difference(wants).copied().collect(), &is));
        let (mut from, mut into) = (from, into);
        for l in more { if let Some(k) = left.iter().position(|x| kind(old, l as usize) == kind(new, *x as usize)) { from.push(l); into.push(left.remove(k)); } }
        let mut keep: HashSet<L> = wants.iter().chain(drops).copied().filter(|l| is(*l)).collect();
        keep.extend(&from);
        let moves = from.into_iter().zip(into).filter(|(x, y)| x != y).collect();
        Ok(Entry { to, moves, keep, must })
    })())).collect()
}
fn name(f: &Func, l: L) -> &str { f.locals[l as usize].name.as_deref().unwrap_or("…") }
fn same_or(_: &[TyDef], t: T, same: &dyn Fn(T) -> T, old: bool) -> T { if old { same(t) } else { t } }
