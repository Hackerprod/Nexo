//! `nexo test`: busca las pruebas, ejecuta cada una en su propio proceso y cuenta lo que pasó.
//!
//! El proceso de una prueba es este mismo programa con la orden interna `test-caso`, o el
//! ejecutable de C si el programa usa librerías de C. Así una prueba que se cuelga, agota la
//! memoria o se cierra de golpe no estropea las demás.
use crate::check::{Rejected, Test, compile_example, compile_tests};
use crate::diag::{self, Diag, quote};
use crate::doc::{self, Example};
use crate::{cgen, interp, ir, package, rt, toolchain};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const USAGE: &str = "uso: nexo test [archivo.n o carpeta…] [--doc] [--filter TEXTO] [--timeout SEGUNDOS] [--memory MB] [--net] [--json]";
/// Lo que se guarda de cada salida; de una más larga quedan el principio y el final.
const KEPT: usize = 1 << 16;
const RETURNED: &str = "devuelve un error: ";

/// Lo que se deja hacer a una prueba.
#[derive(Clone, Copy)]
struct Limits { seconds: f64, memory: u64, net: bool }

/// Dónde se vio algo: archivo, línea y columna.
#[derive(Clone)]
struct Spot { file: String, line: usize, column: usize }

struct Done {
    name: String,
    at: Spot,
    /// El motivo con el que tiene que fallar, si lo pide.
    fails: Option<String>,
    /// `None` si va bien. Si no, qué clase de fallo, en una palabra, y su explicación.
    wrong: Option<(&'static str, String, Option<Spot>)>,
    stdout: String,
    stderr: String,
    time: Duration,
}

impl Done {
    /// Una prueba que debe fallar va bien si falla por lo que dice, y no por otra cosa.
    fn expect(&mut self) {
        let Some(want) = &self.fails else { return };
        self.wrong = match self.wrong.take() {
            None => Some(("expected", format!("tenía que fallar con `{want}` y acaba bien"), None)),
            Some((kind @ ("failure" | "error"), why, at)) => {
                if why.strip_prefix(RETURNED).unwrap_or(&why).contains(want.as_str()) { None } else {
                    Some(("expected", format!("tenía que fallar con `{want}` y {}{why}", if kind == "error" { "" } else { "falla con otro motivo: " }), at))
                }
            }
            // Colgarse o cerrarse de golpe nunca es lo esperado.
            other => other,
        };
    }
}

struct Report { json: bool, done: Vec<Done>, errors: Vec<String>, broken: usize, warnings: Vec<String>, file: String }

pub fn main(args: &[String]) -> u8 {
    let (mut paths, mut filter, mut docs, mut json) = (vec![], String::new(), false, false);
    let mut limits = Limits { seconds: 60.0, memory: 1024, net: false };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--doc" => docs = true,
            "--json" => json = true,
            "--net" => limits.net = true,
            "--filter" | "--timeout" | "--memory" => {
                let Some(v) = it.next() else { eprintln!("falta el valor después de {a}"); return 2 };
                if a == "--filter" { filter.clone_from(v); } else if !limits.set(&a[2..], v) { eprintln!("{a} necesita un número mayor que cero y hay `{v}`"); return 2; }
            }
            x if x.starts_with('-') => { eprintln!("opción desconocida: {x}\n{USAGE}"); return 2; }
            x => paths.push(PathBuf::from(x)),
        }
    }
    if paths.is_empty() { paths.push(".".into()); }
    if let Some(p) = paths.iter().find(|p| !p.exists()) { eprintln!("error: no existe {}", p.display()); return 2; }
    let mut r = Report { json, done: vec![], errors: vec![], broken: 0, warnings: vec![], file: String::new() };
    let started = Instant::now();
    let ok = if docs { run_docs(&paths, &filter, limits, &mut r) } else { run_tests(&paths, &filter, limits, &mut r) };
    if let Err(e) = ok { eprintln!("error: {e}"); return 2; }
    r.finish(started.elapsed(), docs, &filter)
}

impl Limits {
    fn set(&mut self, name: &str, value: &str) -> bool {
        match name {
            "timeout" => value.parse().ok().filter(|v: &f64| *v > 0.0 && *v <= 1e6).map(|v| self.seconds = v),
            "memory" => value.parse().ok().filter(|v| *v > 0).map(|v| self.memory = v),
            _ => None,
        }.is_some()
    }
}

// ---- Pruebas de un programa ----

fn run_tests(paths: &[PathBuf], filter: &str, limits: Limits, r: &mut Report) -> Result<(), String> {
    let mut sources = Sources::default();
    let mut files = vec![];
    for p in paths {
        if p.is_dir() { list(p, &["n"], &mut files).map_err(|e| format!("no puedo leer {}: {e}", p.display()))?; } else { files.push(p.clone()); }
    }
    // Un archivo que empieza por `// compile_fail NX-E…` es una prueba de que ese programa no compila.
    let mut negative = vec![];
    files.retain(|f| match must_fail(f) { Some(code) => { negative.push((f.clone(), code)); false }, None => true });
    for (f, code) in negative {
        let name = f.display().to_string();
        if !name.contains(filter) { continue; }
        let started = Instant::now();
        let mut done = Done { name: format!("compile_fail {code}"), at: Spot { file: name.clone(), line: 1, column: 1 }, fails: None, wrong: None, stdout: String::new(), stderr: String::new(), time: Duration::ZERO };
        let src = match read(&f) { Ok(s) => s, Err(e) => { r.broke(&name, &e); continue; } };
        done.wrong = match package::settled(&f).and_then(|()| crate::check::compile(&name, &src, false)) {
            Ok(_) => Some(("expected", format!("se esperaba el error {code} y compila"), None)),
            Err((files, errors)) => errors.iter().find(|d| d.code != code).map(|d| ("expected", format!("se esperaba el error {code} y hay {}: {}", d.code, d.msg), Some(diag_spot(&files, d)))),
        };
        done.time = started.elapsed();
        r.add(done);
    }
    // Un módulo se prueba desde el programa que lo carga. De cada programa, qué archivos se piden.
    let mut programs: Vec<(PathBuf, Vec<PathBuf>)> = vec![];
    for f in &files {
        let root = sources.root(f);
        let own = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
        match programs.iter_mut().find(|p| same(&p.0, &root)) { Some(p) => p.1.push(own), None => programs.push((root, vec![own])) }
    }
    let mut seen = HashSet::new();
    for (root, wanted) in programs {
        // Un programa sin pruebas no se compila: sus errores no son asunto de esta orden.
        if !sources.mentions_tests(&root) { continue; }
        let name = root.display().to_string();
        let src = match read(&root) { Ok(s) => s, Err(e) => { r.broke(&name, &e); continue; } };
        let t = match package::settled(&root).and_then(|()| compile_tests(&name, &src)) { Ok(t) => t, Err(e) => { r.rejected(&e); continue; } };
        let whole = std::fs::canonicalize(&root).is_ok_and(|c| wanted.contains(&c));
        let mut asked = |at: &ir::Loc, test: &str| {
            let file = std::fs::canonicalize(&t.program.files[at.file as usize].0).unwrap_or_default();
            (whole || wanted.iter().any(|w| *w == file || file.starts_with(w.with_extension("")))) && seen.insert((file, test.to_owned()))
        };
        for n in t.not_tests.iter().filter(|n| asked(&n.at, &n.name)) {
            let s = spot(&t.program.files, n.at);
            r.warn(format!("{}:{}:{}: `{}` no se ejecuta: {}. Una prueba no lleva parámetros, o solo de tipos con `test.Fixture`, y devuelve `()` o `Result<(), E>`", s.file, s.line, s.column, n.name, n.why));
        }
        let tests: Vec<&Test> = t.tests.iter().filter(|x| x.name.contains(filter) && asked(&x.at, &x.name)).collect();
        if tests.is_empty() { continue; }
        let native = match Native::new(&t.program, &tests.iter().map(|t| t.func).collect::<Vec<_>>(), limits.net) {
            Ok(n) => n,
            Err(e) => { r.broke(&name, &e); continue; }
        };
        let place = root.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        for (i, test) in tests.iter().enumerate() {
            let dir = toolchain::Workspace::new()?;
            let mut limits = limits;
            let mut fails = None;
            if let Some(s) = &test.spec {
                limits.seconds = s.timeout.unwrap_or(limits.seconds);
                limits.memory = s.memory.unwrap_or(limits.memory);
                fails.clone_from(&s.fails);
            }
            let mut c = match &native {
                Some(n) => n.command(i, place),
                None => { let mut c = itself(limits)?; c.arg("fn").arg(&root).arg(&test.name).arg(place); c }
            };
            let mut done = Done { name: test.name.clone(), at: spot(&t.program.files, test.at), fails, wrong: None, stdout: String::new(), stderr: String::new(), time: Duration::ZERO };
            launch(&mut c, dir.path(), limits, &mut done)?;
            done.expect();
            r.add(done);
        }
    }
    Ok(())
}

/// El código de `// compile_fail NX-E0412` si es la primera línea del archivo.
fn must_fail(f: &Path) -> Option<String> {
    let src = std::fs::read_to_string(f).ok()?;
    let first = src.strip_prefix('\u{feff}').unwrap_or(&src).lines().next()?;
    let code = first.trim_end().strip_prefix("// compile_fail ")?.split_whitespace().next()?;
    (code.len() == 8 && code.starts_with("NX-E") && code[4..].bytes().all(|b| b.is_ascii_digit())).then(|| code.to_owned())
}

/// Los programas de unas carpetas: quién carga a quién.
#[derive(Default)]
struct Sources { mods: HashMap<PathBuf, Vec<String>>, roots: HashMap<PathBuf, Option<PathBuf>>, folders: HashMap<PathBuf, Vec<PathBuf>> }

impl Sources {
    fn mods(&mut self, f: &Path) -> &[String] {
        self.mods.entry(f.into()).or_insert_with(|| {
            let src = std::fs::read_to_string(f).unwrap_or_default();
            let decls = crate::lex::lex(0, src.strip_prefix('\u{feff}').unwrap_or(&src)).and_then(|t| crate::parse::parse(0, t)).unwrap_or_default();
            decls.into_iter().filter_map(|d| match d { crate::ast::Decl::Mod { name, .. } => Some(name.name), _ => None }).collect()
        })
    }
    /// El archivo principal del programa en que está `f`. Es `f` si nadie lo carga.
    fn root(&mut self, f: &Path) -> PathBuf { self.parent(f).map_or_else(|| f.into(), |p| self.root(&p)) }
    /// Quién lo declara: un programa principal de su carpeta, o `red.n` para `red/http.n`.
    fn parent(&mut self, f: &Path) -> Option<PathBuf> {
        if let Some(known) = self.roots.get(f) { return known.clone(); }
        self.roots.insert(f.into(), None);
        let stem = f.file_stem()?.to_string_lossy().into_owned();
        let dir = f.parent()?.to_path_buf();
        let mut found = None;
        let above = if dir.file_name().is_some() { dir.with_extension("n") } else { std::path::absolute(&dir).unwrap_or_default().with_extension("n") };
        if above.is_file() && self.mods(&above).contains(&stem) && self.parent(&above).is_some() { found = Some(above); }
        if found.is_none() {
            let near = self.folders.entry(dir.clone()).or_insert_with(|| {
                let mut all: Vec<_> = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { &dir }).into_iter().flatten().flatten()
                    .map(|e| dir.join(e.file_name())).filter(|p| p.extension().is_some_and(|x| x == "n")).collect();
                all.sort();
                all
            }).clone();
            found = near.into_iter().find(|g| *g != f && self.mods(g).contains(&stem) && self.parent(g).is_none());
        }
        self.roots.insert(f.into(), found.clone());
        found
    }
    fn mentions_tests(&mut self, root: &Path) -> bool {
        let mut todo = vec![(root.to_path_buf(), root.parent().unwrap_or(Path::new("")).to_path_buf())];
        let mut seen = HashSet::new();
        while let Some((f, dir)) = todo.pop() {
            if !seen.insert(f.clone()) { continue; }
            if std::fs::read_to_string(&f).is_ok_and(|s| s.contains("Test")) { return true; }
            for m in self.mods(&f) { let c = dir.join(format!("{m}.n")); todo.push((c, dir.join(m))); }
        }
        false
    }
}

fn same(a: &Path, b: &Path) -> bool { a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b) }

/// Los archivos de una carpeta con esas extensiones, sin seguir enlaces ni entrar en carpetas ocultas.
fn list(dir: &Path, kinds: &[&str], out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut all = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    all.sort_by_key(std::fs::DirEntry::file_name);
    let dir = if dir == Path::new(".") { Path::new("") } else { dir };
    for e in all {
        let (kind, path) = (e.file_type()?, dir.join(e.file_name()));
        if kind.is_dir() { if !e.file_name().to_string_lossy().starts_with('.') { list(&path, kinds, out)?; } }
        else if kind.is_file() && path.extension().is_some_and(|x| kinds.iter().any(|k| x == *k)) { out.push(path); }
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("no puedo leer {}: {e}", path.display()))?;
    String::from_utf8(bytes).map_err(|_| format!("{} no es texto UTF-8", path.display()))
}

fn spot(files: &[(String, String)], at: ir::Loc) -> Spot {
    let (file, src) = &files[at.file as usize];
    let (line, column, _) = diag::position(src, at.start);
    Spot { file: file.clone(), line, column }
}

// ---- Ejemplos de la documentación ----

/// Lo que se espera de un ejemplo, según las palabras de su valla.
struct Plan { fails: Option<String>, run: bool, limits: Limits }

fn plan(e: &Example, mut limits: Limits) -> Result<Plan, String> {
    let (mut fails, mut run, mut code) = (false, true, None);
    for w in &e.words {
        match w.as_str() {
            "compile_fail" => fails = true,
            "no_run" => run = false,
            "net" => limits.net = true,
            x if x.starts_with("NX-") => code = Some(x.to_owned()),
            x => if !x.split_once('=').is_some_and(|(n, v)| limits.set(n, v)) {
                return Err(format!("no conozco `{x}` detrás de ```nexo; valen `compile_fail NX-E…`, `no_run`, `net`, `timeout=SEGUNDOS` y `memory=MB`"));
            },
        }
    }
    match (fails, &code) {
        (true, None) => Err("`compile_fail` necesita el código del error que se espera, como `compile_fail NX-E0102`".into()),
        (false, Some(c)) => Err(format!("`{c}` va detrás de `compile_fail`")),
        _ => Ok(Plan { fails: code, run, limits }),
    }
}

fn examples(path: &Path) -> Result<Vec<Example>, String> { Ok(doc::examples(&read(path)?, path.extension().is_some_and(|x| x == "n"))) }

fn has_main(source: &str) -> bool {
    crate::lex::lex(0, source).and_then(|t| crate::parse::parse(0, t))
        .is_ok_and(|d| d.iter().any(|d| matches!(d, crate::ast::Decl::Fn(f) if f.name.name == "Main")))
}

fn run_docs(paths: &[PathBuf], filter: &str, limits: Limits, r: &mut Report) -> Result<(), String> {
    let mut files = vec![];
    for p in paths {
        if p.is_dir() { list(p, &["md", "n"], &mut files).map_err(|e| format!("no puedo leer {}: {e}", p.display()))?; } else { files.push(p.clone()); }
    }
    for path in files {
        let file = path.display().to_string();
        let all = match examples(&path) { Ok(all) => all, Err(e) => { r.broke(&file, &e); continue; } };
        for e in all {
            let name = format!("{file}:{}", e.line);
            if !name.contains(filter) { continue; }
            let mut done = Done { name, at: Spot { file: file.clone(), line: e.line, column: 1 }, fails: None, wrong: None, stdout: String::new(), stderr: String::new(), time: Duration::ZERO };
            let started = Instant::now();
            example(&path, &file, &e, limits, &mut done)?;
            if done.time == Duration::ZERO { done.time = started.elapsed(); }
            r.add(done);
        }
    }
    Ok(())
}

fn example(path: &Path, file: &str, e: &Example, limits: Limits, done: &mut Done) -> Result<(), String> {
    let plan = match plan(e, limits) { Ok(p) => p, Err(m) => { done.wrong = Some(("example", m, None)); return Ok(()); } };
    let run = plan.run && plan.fails.is_none() && has_main(&e.source);
    let made = package::settled(path).and_then(|()| compile_example(file, &e.source, run));
    if let Some(code) = &plan.fails {
        done.wrong = match &made {
            Ok(_) => Some(("example", format!("se esperaba el error {code} y el ejemplo no tiene ninguno"), None)),
            Err((files, errors)) => errors.iter().find(|d| d.code != code).map(|d| ("example", format!("se esperaba el error {code} y hay {}: {}", d.code, d.msg), Some(diag_spot(files, d)))),
        };
        return Ok(());
    }
    let p = match made {
        Ok(p) => p,
        Err((files, errors)) => {
            let more = if errors.len() > 1 { format!(" (y {} más)", errors.len() - 1) } else { String::new() };
            done.wrong = Some(("compile", format!("{}: {}{more}", errors[0].code, errors[0].msg), Some(diag_spot(&files, &errors[0]))));
            return Ok(());
        }
    };
    if !run { return Ok(()); }
    let dir = toolchain::Workspace::new()?;
    // Un ejemplo no deja nada escrito junto a la guía: trabaja en su carpeta temporal.
    let native = match Native::new(&p, &[p.main], plan.limits.net) {
        Ok(n) => n,
        Err(why) => { done.wrong = Some(("compile", why, None)); return Ok(()); }
    };
    let mut c = match &native {
        Some(n) => n.command(0, dir.path()),
        None => { let mut c = itself(plan.limits)?; c.arg("doc").arg(path).arg(e.line.to_string()).arg(dir.path()); c }
    };
    launch(&mut c, dir.path(), plan.limits, done)?;
    compare(e, done);
    Ok(())
}

/// Compara lo escrito con el bloque ```` ```salida ````.
fn compare(e: &Example, done: &mut Done) {
    let Some((first, want)) = e.output.as_ref().filter(|_| done.wrong.is_none()) else { return };
    let got = done.stdout.replace('\r', "");
    if got == *want { return; }
    let (a, b): (Vec<_>, Vec<_>) = (want.lines().collect(), got.lines().collect());
    let i = a.iter().zip(&b).position(|(a, b)| a != b).unwrap_or(a.len().min(b.len()));
    let what = match (a.get(i), b.get(i)) {
        (Some(a), Some(b)) => format!("se esperaba `{a}` y escribe `{b}`"),
        (Some(a), None) => format!("falta la línea `{a}`"),
        (None, Some(b)) => format!("sobra la línea `{b}`"),
        (None, None) => "solo cambia el salto de línea final".into(),
    };
    done.wrong = Some(("output", format!("no escribe la salida del ejemplo: {what}"), Some(Spot { file: done.at.file.clone(), line: first + i, column: 1 })));
}

fn diag_spot(files: &[(String, String)], d: &Diag) -> Spot { spot(files, ir::Loc { file: d.file, start: d.start, end: d.end }) }

// ---- Procesos ----

/// Este mismo programa, para una sola prueba.
fn itself(limits: Limits) -> Result<Command, String> {
    let mut c = Command::new(std::env::current_exe().map_err(|e| format!("no encuentro el ejecutable de Nexo: {e}"))?);
    c.arg("test-caso").arg(if limits.net { "net" } else { "-" });
    Ok(c)
}

/// `nexo test-caso net|- fn ARCHIVO NOMBRE CARPETA`, o `doc ARCHIVO LÍNEA CARPETA`.
pub fn case(args: &[String]) -> u8 {
    let [net, kind, path, which, place] = args else { eprintln!("orden interna de `nexo test`"); return 2 };
    let program = if kind == "fn" {
        read(Path::new(path)).ok().and_then(|src| compile_tests(path, &src).ok())
            .and_then(|mut t| { t.program.main = t.tests.iter().find(|t| t.name == *which)?.func; Some(t.program) })
    } else {
        examples(Path::new(path)).ok().and_then(|all| all.into_iter().find(|e| e.line.to_string() == *which)).and_then(|e| compile_example(path, &e.source, true).ok())
    };
    let Some(p) = program else { eprintln!("{path} ha cambiado mientras se probaba; repite la orden"); return 2 };
    if let Err(e) = std::env::set_current_dir(place) { eprintln!("no puedo entrar en {place}: {e}"); return 2; }
    let mut host = rt::Host::system(vec![]);
    host.online = net == "net";
    interp::run(&p, &mut host) as u8
}

/// Ejecutable con todas las pruebas de un programa que usa librerías de C.
struct Native { exe: PathBuf, _folder: toolchain::Workspace }
impl Native {
    fn new(p: &ir::Program, entries: &[ir::F], net: bool) -> Result<Option<Self>, String> {
        if p.foreign.is_empty() { return Ok(None); }
        let folder = toolchain::Workspace::new()?;
        let exe = folder.path().join("pruebas").with_extension(std::env::consts::EXE_EXTENSION);
        let o = toolchain::Options { output: exe.clone(), debug: true, links: p.links.clone(), ..Default::default() };
        toolchain::build(&cgen::generate_tests(p, entries, net), &o)?;
        Ok(Some(Self { exe, _folder: folder }))
    }
    fn command(&self, which: usize, place: &Path) -> Command {
        let mut c = Command::new(&self.exe);
        c.env("NEXO_TEST", which.to_string()).current_dir(place);
        c
    }
}

/// Lee hasta el final y guarda el principio y el final.
fn collect(mut from: impl Read) -> String {
    let (mut head, mut tail, mut cut, mut buffer) = (vec![], vec![], false, [0; 8192]);
    while let Ok(n @ 1..) = from.read(&mut buffer) {
        let room = (KEPT - head.len()).min(n);
        head.extend_from_slice(&buffer[..room]);
        tail.extend_from_slice(&buffer[room..n]);
        if tail.len() > 2 * KEPT { tail.drain(..tail.len() - KEPT); cut = true; }
    }
    if cut { head.extend_from_slice("\n[…]\n".as_bytes()); }
    head.extend(tail);
    String::from_utf8_lossy(&head).into_owned()
}

/// Ejecuta, vigila el tiempo y la memoria, y apunta en `done` qué pasó.
fn launch(c: &mut Command, dir: &Path, limits: Limits, done: &mut Done) -> Result<(), String> {
    c.env("NEXO_TEST_DIR", dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = c.spawn().map_err(|e| format!("no puedo ejecutar la prueba: {e}"))?;
    let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (out, err) = (std::thread::spawn(|| collect(out)), std::thread::spawn(|| collect(err)));
    let mut wait = Duration::from_micros(500);
    let (status, stopped) = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break (s, None); }
        let over = if started.elapsed().as_secs_f64() > limits.seconds { Some(("timeout", format!("no acaba en {} s", limits.seconds))) }
            else if memory(&child).is_some_and(|m| m > limits.memory << 20) { Some(("memory", format!("usa más de {} MB de memoria", limits.memory))) }
            else { None };
        if over.is_some() {
            let _ = child.kill();
            break (child.wait().map_err(|e| e.to_string())?, over);
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_millis(10));
    };
    done.time = started.elapsed();
    (done.stdout, done.stderr) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    done.wrong = match (stopped, status.code()) {
        (Some((kind, why)), _) => Some((kind, why, None)),
        (None, Some(0)) => None,
        (None, code) => {
            // Lo último que escribe un programa que falla es su motivo.
            let last = |mark: &str| {
                let at = if done.stderr.starts_with(mark) { Some(0) } else { None };
                let at = done.stderr.rfind(&format!("\n{mark}")).map(|i| i + 1).or(at)?;
                Some((at, done.stderr[at + mark.len()..].trim_end().to_owned()))
            };
            let found = match code {
                Some(101) => last("fallo: ").map(|(at, m)| (at, match place(&m) { Some((m, s)) => ("failure", m, Some(s)), None => ("failure", m, None) })),
                Some(1) => last("error: ").map(|(at, m)| (at, ("error", format!("{RETURNED}{m}"), None))),
                _ => None,
            };
            match found {
                Some((at, wrong)) => { done.stderr.truncate(at); Some(wrong) }
                None => Some(("crash", format!("el proceso se cerró de golpe ({status})"), None)),
            }
        }
    };
    Ok(())
}

/// `motivo en archivo:línea:columna`.
fn place(text: &str) -> Option<(String, Spot)> {
    let (rest, column) = text.rsplit_once(':')?;
    let (rest, line) = rest.rsplit_once(':')?;
    let (why, file) = rest.rsplit_once(" en ")?;
    Some((why.to_owned(), Spot { file: file.to_owned(), line: line.parse().ok()?, column: column.parse().ok()? }))
}

/// Memoria que ocupa un proceso, en bytes. `None` donde no se sabe medir.
#[cfg(target_os = "linux")]
fn memory(c: &Child) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{}/status", c.id())).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    line.split_whitespace().next()?.parse::<u64>().ok().map(|k| k * 1024)
}
#[cfg(windows)]
fn memory(c: &Child) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct Counters { size: u32, faults: u32, peak_set: usize, set: usize, quotas: [usize; 4], used: usize, peak: usize }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn K32GetProcessMemoryInfo(process: *mut std::ffi::c_void, out: *mut Counters, size: u32) -> i32; }
    let size = size_of::<Counters>() as u32;
    let mut out = Counters { size, ..Default::default() };
    // SAFETY: el proceso sigue abierto mientras viva `c`, y `out` mide lo que se dice.
    let ok = unsafe { K32GetProcessMemoryInfo(c.as_raw_handle().cast(), &mut out, size) };
    (ok != 0).then_some(out.used as u64)
}
#[cfg(not(any(target_os = "linux", windows)))]
fn memory(_: &Child) -> Option<u64> { None }

// ---- Resultado ----

fn count(n: usize, one: &str, many: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {many}") } }

fn indent(text: &str, by: &str) {
    const MOST: usize = 40;
    let all = text.lines().count();
    for l in text.lines().take(MOST) { println!("{by}{}", l.trim_end()); }
    if all > MOST { println!("{by}… y {}", count(all - MOST, "línea más", "líneas más")); }
}

impl Report {
    fn warn(&mut self, text: String) {
        if !self.json { eprintln!("aviso: {text}"); }
        self.warnings.push(text);
    }
    fn rejected(&mut self, (files, errors): &Rejected) {
        for d in errors {
            if self.json { self.errors.push(diag::json(files, d)); } else { eprintln!("{}", diag::render(files, d)); }
        }
        self.broken += 1;
    }
    /// Un archivo con el que no se pudo ni empezar.
    fn broke(&mut self, file: &str, why: &str) {
        if self.json { self.errors.push(format!("{{\"code\":null,\"message\":{},\"file\":{}}}", quote(why), quote(file))); } else { eprintln!("error: {file}: {why}"); }
        self.broken += 1;
    }
    fn add(&mut self, d: Done) {
        if !self.json {
            if d.at.file != self.file { println!("{}", d.at.file); self.file.clone_from(&d.at.file); }
            let name = d.name.strip_prefix(&format!("{}:", d.at.file)).map_or(d.name.clone(), |line| format!("línea {line}"));
            println!("  {}  {name}", if d.wrong.is_none() { "bien " } else { "FALLA" });
            if let Some((_, why, at)) = &d.wrong {
                indent(why, "         ");
                let at = at.as_ref().unwrap_or(&d.at);
                println!("         --> {}:{}:{}", at.file, at.line, at.column);
                let src = std::fs::read_to_string(&at.file).unwrap_or_default();
                if let Some(l) = src.lines().nth(at.line - 1).map(str::trim).filter(|l| !l.is_empty()) { println!("             {l}"); }
                for (title, text) in [("salida", &d.stdout), ("salida de errores", &d.stderr)] {
                    if !text.is_empty() { println!("         {title}:"); indent(text, "           "); }
                }
            }
        }
        self.done.push(d);
    }
    fn finish(self, time: Duration, docs: bool, filter: &str) -> u8 {
        let bad = self.done.iter().filter(|d| d.wrong.is_some()).count();
        let good = self.done.len() - bad;
        if self.json {
            let place = |s: &Spot| format!("\"file\":{},\"line\":{},\"column\":{}", quote(&s.file), s.line, s.column);
            let tests: Vec<_> = self.done.iter().map(|d| {
                let wrong = d.wrong.as_ref().map_or("null".into(), |(kind, why, at)| {
                    format!("{{\"kind\":{},\"message\":{},{}}}", quote(kind), quote(why), place(at.as_ref().unwrap_or(&d.at)))
                });
                format!("{{\"name\":{},{},\"fails\":{},\"passed\":{},\"failure\":{wrong},\"stdout\":{},\"stderr\":{},\"ms\":{}}}",
                    quote(&d.name), place(&d.at), d.fails.as_ref().map_or("null".into(), |f| quote(f)), d.wrong.is_none(), quote(&d.stdout), quote(&d.stderr), d.time.as_millis())
            }).collect();
            println!("{{\"passed\":{good},\"failed\":{bad},\"ms\":{},\"tests\":[{}],\"errors\":[{}],\"warnings\":[{}]}}", time.as_millis(),
                tests.join(","), self.errors.join(","), self.warnings.iter().map(|w| quote(w)).collect::<Vec<_>>().join(","));
        } else if !self.done.is_empty() || self.broken > 0 {
            if !self.done.is_empty() { println!(); }
            let mut parts = vec![format!("{good} bien")];
            if bad > 0 { parts.push(count(bad, "falla", "fallan")); }
            if self.broken > 0 { parts.push(count(self.broken, "programa no compila", "programas no compilan")); }
            println!("{}: {} ({:.2} s)", count(self.done.len(), "prueba", "pruebas"), parts.join(", "), time.as_secs_f64());
        }
        if bad + self.broken > 0 { return 1; }
        if self.done.is_empty() {
            // Que un filtro mal escrito no parezca un éxito.
            eprintln!("error: {}", match (docs, filter.is_empty()) {
                (_, false) => format!("no hay nada con `{filter}` en el nombre"),
                (true, _) => "no hay ningún bloque ```nexo".into(),
                (false, _) => "no hay ninguna prueba: son las funciones sin parámetros que empiezan por `Test`, como `fn TestSuma()`".into(),
            });
            return 2;
        }
        0
    }
}
