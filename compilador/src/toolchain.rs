//! `nexo build`: busca un compilador de C ya instalado y produce el ejecutable.
//!
//! Orden: `NEXO_CC` (o `--cc`), clang, gcc y, en Windows, el clang y el cl.exe de Visual
//! Studio o Build Tools aunque no estén en el PATH.
use crate::cache::Cache;
use crate::ir::{Link, Program};
use crate::times::part;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Ejecutable de salida.
    pub output: PathBuf,
    /// Compilador elegido a mano.
    pub cc: Option<String>,
    /// Sin optimizar y con símbolos.
    pub debug: bool,
    /// Argumentos añadidos al final.
    pub extra: Vec<String>,
    /// Librerías de C que pide el programa.
    pub links: Vec<Link>,
    /// Carpetas donde buscarlas, además de la del archivo que las pide.
    pub folders: Vec<PathBuf>,
    /// Desde qué tamaño se compila por partes, y la carpeta de lo ya compilado. Sin decirlo, `NEXO_UNIT` y `NEXO_CACHE`,
    /// y si no, lo normal.
    pub unit: Option<usize>,
    pub cache: Option<PathBuf>,
    /// Una librería que carga otro programa, en vez de un ejecutable.
    pub shared: bool,
}

/// Lo que se le pasa al compilador por cada librería.
#[derive(Default)]
struct Linked {
    sources: Vec<PathBuf>,
    /// Archivos ya compilados.
    files: Vec<PathBuf>,
    /// Del sistema: las busca el enlazador.
    system: Vec<String>,
    /// DLL que tienen que estar junto al ejecutable.
    beside: Vec<PathBuf>,
}

fn find_links(o: &Options) -> Result<Linked, String> {
    let mut out = Linked::default();
    for link in &o.links {
        let here = std::path::absolute(&link.dir).map_err(|e| e.to_string())?;
        let folders: Vec<PathBuf> = std::iter::once(here).chain(o.folders.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone()))).collect();
        let seek = |name: &Path| folders.iter().map(|f| f.join(name)).find(|p| p.is_file());
        let missing = || format!("no encuentro la librería \"{}\" en {}", link.name, folders.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", "));
        let path = Path::new(&link.name);
        let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let found = match kind.as_str() {
            "c" => { out.sources.push(seek(path).ok_or_else(missing)?); continue; }
            "dll" if cfg!(windows) => Some(seek(&path.with_extension("lib")).ok_or_else(|| missing() + ": para usar una DLL hace falta también su archivo .lib")?),
            "lib" | "a" | "o" | "obj" | "so" | "dylib" | "dll" => Some(seek(path).ok_or_else(missing)?),
            _ => {
                let (parent, name) = (path.parent().unwrap_or(Path::new("")), path.file_name().unwrap_or_default().to_string_lossy());
                let names = if cfg!(windows) { vec![format!("{name}.lib")] } else if cfg!(target_os = "macos") { vec![format!("lib{name}.dylib"), format!("lib{name}.a")] } else { vec![format!("lib{name}.so"), format!("lib{name}.a")] };
                let found = names.iter().find_map(|n| seek(&parent.join(n)));
                if found.is_none() && !parent.as_os_str().is_empty() { return Err(missing()); }
                found
            }
        };
        let Some(file) = found else { out.system.push(link.name.clone()); continue };
        if cfg!(windows) {
            let dll = file.with_extension("dll");
            if dll.is_file() { out.beside.push(dll); }
        }
        out.files.push(file);
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style { Gnu, Msvc }

#[derive(Clone, Debug)]
struct Compiler { program: PathBuf, style: Style, env: Vec<(&'static str, String)> }
impl Compiler {
    fn command(&self, folder: &Path) -> Command {
        let mut c = Command::new(&self.program);
        c.current_dir(folder).envs(self.env.iter().map(|(k, v)| (*k, v.as_str())));
        c
    }
}

pub const NO_COMPILER: &str = if cfg!(windows) {
    "no encuentro un compilador de C. Instala \"Build Tools para Visual Studio\" con la carga \
     \"Desarrollo para el escritorio con C++\", o LLVM (clang), y repite la orden. \
     Si ya tienes uno en otra carpeta, indícalo con --cc RUTA"
} else {
    "no encuentro un compilador de C. Instala clang o gcc y repite la orden. \
     Si ya tienes uno en otra carpeta, indícalo con --cc RUTA"
};

/// Lo que ocupa en C, sin contar la biblioteca, cada parte en que se divide un programa grande.
const UNIT: usize = 400_000;

/// Crea el ejecutable de un programa. Sin optimizar y si es grande, por partes: a la vez, y solo las que han cambiado.
/// Optimizado va siempre en un solo `.c`, para que el compilador de C pueda meter unas funciones en otras.
pub fn build_program(p: &Program, options: &Options) -> Result<(), String> {
    let limit = options.unit.or_else(|| std::env::var("NEXO_UNIT").ok()?.parse().ok()).unwrap_or(UNIT);
    match if options.debug && !options.shared { crate::cgen::units::units(p, limit) } else { None } {
        Some(units) => build_units(&units, options),
        None => build(&crate::cgen::generate(p), options),
    }
}

/// Las opciones de compilar, iguales con un `.c` y con muchos.
fn flags(style: Style, o: &Options) -> Vec<&'static str> {
    match style {
        Style::Gnu => {
            let mut v = vec!["-std=gnu11", "-w", "-fno-strict-aliasing", "-ffp-contract=off"];
            v.extend(if o.debug { ["-O0", "-g"] } else { ["-O2", "-DNDEBUG"] });
            v
        }
        Style::Msvc => {
            let mut v = vec!["/nologo", "/std:c11", "/utf-8", "/TC", "/w", "/MT"];
            v.extend(if o.debug { ["/Od", "/Z7"] } else { ["/O2", "/DNDEBUG"] });
            v
        }
    }
}

/// Compila `code` y deja el ejecutable en `options.output`.
pub fn build(code: &str, options: &Options) -> Result<(), String> {
    let _t = part("compilar C");
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    let folder = Workspace::new()?;
    let source = folder.0.join("programa.c");
    std::fs::write(&source, code).map_err(|e| format!("no puedo escribir {}: {e}", source.display()))?;
    finish(&compiler, folder, &[source], options, code)
}

/// Compila cada parte que no esté ya compilada, y las une. La primera es la que tiene `main`.
fn build_units(units: &[String], options: &Options) -> Result<(), String> {
    let t = part("compilar C");
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    let folder = Workspace::new()?;
    let cache = Cache::open(options.cache.clone());
    // Con qué se compila. Un compilador que se actualiza cambia de fecha o de tamaño.
    let real = std::fs::canonicalize(&compiler.program).unwrap_or_else(|_| compiler.program.clone());
    let stamp = std::fs::metadata(&real).map(|m| (m.len(), m.modified().ok())).ok();
    let with = format!("{} {real:?} {stamp:?} {:?} {:?} {:?}\n", env!("CARGO_PKG_VERSION"), compiler.env, flags(compiler.style, options), options.extra);
    let compile = |i: usize, fresh: bool| -> Result<(PathBuf, String), String> {
        let key = crate::package::sha256(format!("{with}{}", units[i]).as_bytes());
        if !fresh && let Some(old) = cache.get(&key) { return Ok((old, key)); }
        let (source, made) = (folder.0.join(format!("parte{i}.c")), folder.0.join(format!("parte{i}.o")));
        std::fs::write(&source, &units[i]).map_err(|e| format!("no puedo escribir {}: {e}", source.display()))?;
        let mut command = compiler.command(&folder.0);
        command.args(flags(compiler.style, options));
        match compiler.style { Style::Gnu => { command.arg("-c").arg(&source).arg("-o").arg(&made); } Style::Msvc => { command.arg("/c").arg(&source).arg(format!("/Fo{}", made.display())); } }
        let out = command.args(&options.extra).output().map_err(|e| format!("no puedo ejecutar {}: {e}", compiler.program.display()))?;
        if !out.status.success() { return Err(String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned()); }
        cache.put(&key, &made);
        Ok((made, key))
    };
    let all = |fresh: bool| -> Result<Vec<(PathBuf, String)>, String> {
        let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
        std::thread::scope(|s| for _ in 0..crate::cgen::units::threads().min(units.len()) { s.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= units.len() { return; }
            let r = compile(i, fresh);
            if r.is_err() { next.store(units.len(), Ordering::Relaxed); }
            done.lock().unwrap().push((i, r));
        }); });
        let mut done = done.into_inner().unwrap();
        done.sort_by_key(|x| x.0);
        done.into_iter().map(|x| x.1).collect()
    };
    let made = match all(false) { Ok(m) => m, Err(text) => return Err(rejected(&compiler, folder.keep().join("parte*.c"), &text)) };
    drop(t);
    let _t = part("enlazar");
    let files = |m: &[(PathBuf, String)]| m.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    let reused = made.iter().any(|x| !x.0.starts_with(&folder.0));
    cache.trim();
    let code = units.join("\n");
    if !reused { return finish(&compiler, folder, &files(&made), options, &code); }
    if finish(&compiler, Workspace::new()?, &files(&made), options, &code).is_ok() { return Ok(()); }
    // Algo de lo guardado puede estar roto, o haberse borrado mientras tanto.
    for (_, key) in &made { cache.forget(key); }
    match all(true) { Ok(m) => { let f = files(&m); finish(&compiler, folder, &f, options, &code) } Err(text) => Err(rejected(&compiler, folder.keep().join("parte*.c"), &text)) }
}

/// Las opciones de lo que se cambia en marcha: el ejecutable y sus bibliotecas comparten la memoria de C.
fn hot_flags(c: &Compiler) -> Vec<&'static str> {
    let o = Options { debug: true, ..Default::default() };
    let mut v: Vec<_> = flags(c.style, &o).into_iter().map(|f| if f == "/MT" { "/MD" } else { f }).collect();
    if c.style == Style::Gnu { v.push(if cfg!(windows) { "-fms-runtime-lib=dll" } else { "-fPIC" }); }
    v
}
fn hot_run(compiler: &Compiler, mut command: Command, code: &Path) -> Result<(), String> {
    let out = command.output().map_err(|e| format!("no puedo ejecutar {}: {e}", compiler.program.display()))?;
    if out.status.success() { Ok(()) } else { Err(rejected(compiler, code.into(), &String::from_utf8_lossy(&[out.stdout, out.stderr].concat()))) }
}
/// El ejecutable de `cgen/hot.rs`, en `dir/programa`.
pub fn hot_host(units: &[String; 2], dir: &Path, options: &Options) -> Result<(), String> {
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    let files = [dir.join("programa0.c"), dir.join("programa1.c")];
    for (f, u) in files.iter().zip(units) { std::fs::write(f, u).map_err(|e| format!("no puedo escribir {}: {e}", f.display()))?; }
    let made = dir.join("programa").with_extension(std::env::consts::EXE_EXTENSION);
    let mut c = compiler.command(dir);
    c.args(hot_flags(&compiler)).args(&files);
    match compiler.style {
        Style::Gnu => { c.arg("-o").arg(&made).args(if cfg!(windows) { &["-lws2_32", "-Wl,-implib:programa.lib"][..] } else { &["-rdynamic", "-pthread", "-ldl", "-lm"] }); }
        Style::Msvc => { c.arg("/MP").arg(format!("/Fe{}", made.display())).args(["/link", "/IMPLIB:programa.lib"]); }
    }
    c.args(&options.extra);
    hot_run(&compiler, c, &files[1])
}
/// La biblioteca de un cambio. Da dónde está.
pub fn hot_library(code: &str, dir: &Path, name: &str, options: &Options) -> Result<PathBuf, String> {
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    let source = dir.join(format!("{name}.c"));
    std::fs::write(&source, code).map_err(|e| format!("no puedo escribir {}: {e}", source.display()))?;
    let made = dir.join(format!("{name}.{}", std::env::consts::DLL_EXTENSION));
    let mut c = compiler.command(dir);
    c.args(hot_flags(&compiler));
    match compiler.style {
        Style::Gnu => { c.arg("-shared").arg(&source).arg("-o").arg(&made).args(if cfg!(windows) { &["programa.lib"][..] } else { &[] }); }
        Style::Msvc => { c.arg("/LD").arg(&source).arg(format!("/Fe{}", made.display())).args(["/link", "programa.lib"]); }
    }
    hot_run(&compiler, c, &source)?;
    Ok(made)
}

fn rejected(compiler: &Compiler, code: PathBuf, text: &str) -> String {
    format!("el compilador de C ({}) rechazó el código generado; es un error de Nexo. El código está en {}\n{text}", compiler.program.display(), code.display())
}

/// Los archivos de una orden. Si son muchos van en una lista aparte: Windows no admite órdenes de más de 32.767 letras.
fn listed(compiler: &Compiler, folder: &Path, sources: &[PathBuf]) -> Result<Vec<OsString>, String> {
    if sources.len() < 50 { return Ok(sources.iter().map(|s| s.into()).collect()); }
    let list = folder.join("partes.rsp");
    let text: String = sources.iter().map(|s| format!("\"{}\"\n", s.display())).collect();
    let bytes = match compiler.style {
        // cl la lee en la codificación de Windows, salvo que empiece con la marca de UTF-16.
        Style::Msvc => "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect(),
        // Para los demás, `\\` quita su sentido a lo que sigue.
        Style::Gnu => if cfg!(windows) { text.replace('\\', "/") } else { text }.into_bytes(),
    };
    std::fs::write(&list, bytes).map_err(|e| format!("no puedo escribir {}: {e}", list.display()))?;
    let mut arg = OsString::from("@");
    arg.push(&list);
    Ok(vec![arg])
}

/// Une lo que haya en `sources`, `.c` o ya compilado, con las librerías que pide el programa. `code` es su C.
fn finish(compiler: &Compiler, folder: Workspace, sources: &[PathBuf], options: &Options, code: &str) -> Result<(), String> {
    let linked = find_links(options)?;
    // Se compila aparte y se mueve al final: un fallo no estropea el ejecutable anterior.
    let made = folder.0.join(if cfg!(windows) { "programa.exe" } else { "programa" });
    let mut command = compiler.command(&folder.0);
    let parts = listed(compiler, &folder.0, sources)?;
    let ready = sources.first().is_some_and(|s| s.extension().is_some_and(|e| e == "o"));
    command.args(flags(compiler.style, options).into_iter().filter(|f| !ready || *f != "/TC"));
    match compiler.style {
        Style::Gnu => {
            if options.shared {
                command.args(["-shared", "-fvisibility=hidden"]);
                if !cfg!(windows) { command.arg("-fPIC"); }
                // Lo que falte se dice ahora, y no al cargarla.
                command.args(if cfg!(target_os = "macos") { &["-undefined", "dynamic_lookup"][..] } else if cfg!(windows) { &[][..] } else { &["-Wl,-z,defs"][..] });
            }
            command.args(&parts).args(&linked.sources).arg("-o").arg(&made).args(&linked.files);
            command.args(linked.system.iter().map(|n| format!("-l{n}")));
            if !cfg!(windows) {
                let mut folders: Vec<_> = linked.files.iter().filter_map(|f| f.parent()).collect();
                folders.dedup();
                for f in &folders { command.arg(format!("-Wl,-rpath,{}", f.display())); }
                if !folders.is_empty() && cfg!(target_os = "linux") { command.arg("-Wl,-rpath,$ORIGIN"); }
            }
            command.args(if cfg!(windows) { &["-lws2_32"][..] } else { &["-pthread", "-lm"] });
        }
        Style::Msvc => {
            if options.shared { command.arg("/LD"); }
            command.args(&parts).args(&linked.sources).arg(format!("/Fe{}", made.display()));
        }
    }
    command.args(&options.extra);
    if compiler.style == Style::Msvc && !(linked.files.is_empty() && linked.system.is_empty()) {
        command.arg("/link").args(&linked.files).args(linked.system.iter().map(|n| format!("{n}.lib")));
    }
    let out = command.output().map_err(|e| format!("no puedo ejecutar {}: {e}", compiler.program.display()))?;
    if !out.status.success() {
        let text = [out.stdout, out.stderr].concat();
        if !options.links.is_empty() {
            let shown = String::from_utf8_lossy(&text);
            // Con cl, el enlazador nombra el alias que pone el generador.
            let real = |n: &str| code.split_once(&format!("/alternatename:{n}=")).and_then(|(_, r)| r.split('"').next().map(str::to_owned)).unwrap_or_else(|| n.to_owned());
            let names: Vec<String> = missing_symbols(&shown).into_iter().map(real).collect();
            if !names.is_empty() {
                let links = options.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", ");
                return Err(format!("no están en las librerías de C ({links}): {}", names.join(", ")));
            }
            return Err(format!("no pude compilar el programa con sus librerías de C ({}):\n{}", options.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", "), String::from_utf8_lossy(&text)));
        }
        return Err(rejected(compiler, folder.keep().join("programa.c"), &String::from_utf8_lossy(&text)));
    }
    install(&made, &options.output)?;
    let beside = options.output.parent().unwrap_or(Path::new(""));
    for dll in &linked.beside {
        let to = beside.join(dll.file_name().unwrap());
        if std::path::absolute(&to).ok() != Some(dll.clone()) {
            std::fs::copy(dll, &to).map_err(|e| format!("no puedo copiar {} a su lado: {e}", dll.display()))?;
        }
    }
    Ok(())
}

/// Compila en una carpeta temporal y ejecuta. Para programas que usan librerías de C.
pub fn run(p: &Program, mut options: Options, args: &[OsString]) -> Result<i32, String> {
    let folder = Workspace::new()?;
    options.output = folder.0.join("programa").with_extension(std::env::consts::EXE_EXTENSION);
    build_program(p, &options)?;
    let status = Command::new(&options.output).args(args).status().map_err(|e| format!("no puedo ejecutar el programa: {e}"))?;
    status.code().ok_or_else(|| format!("el programa se cerró de golpe ({status})"))
}

/// Funciones que el enlazador no encontró.
fn missing_symbols(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for line in text.lines() {
        let name = [("undefined reference to `", '\''), ("undefined symbol: ", ' '), ("external symbol ", ' '), ("mbolo externo ", ' ')].iter()
            .find_map(|(before, end)| line.split_once(before).map(|(_, rest)| rest.split(*end).next().unwrap_or(rest)));
        if let Some(name) = name.map(|n| n.trim_start_matches("__imp_")) && !out.contains(&name) { out.push(name); }
    }
    out
}

fn install(made: &Path, output: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| {
        let busy = if cfg!(windows) { ". ¿Está abierto?" } else { "" };
        format!("no puedo escribir {}: {e}{busy}", output.display())
    };
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    if std::fs::rename(made, output).is_ok() { return Ok(()); }
    // Otra unidad o un programa en marcha: quitar el viejo y copiar.
    if output.is_file() { std::fs::remove_file(output).map_err(fail)?; }
    std::fs::copy(made, output).map(|_| ()).map_err(fail)
}

/// Carpeta temporal que se borra al terminar.
pub struct Workspace(PathBuf);
impl Workspace {
    pub fn path(&self) -> &Path { &self.0 }
    pub fn new() -> Result<Self, String> {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("nexo-{}-{n}-{time}", std::process::id()));
        std::fs::create_dir(&path).map_err(|e| format!("no puedo crear {}: {e}", path.display()))?;
        Ok(Self(path))
    }
    fn keep(mut self) -> PathBuf { std::mem::take(&mut self.0) }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() { let _ = std::fs::remove_dir_all(&self.0); }
    }
}

fn find(chosen: Option<&str>) -> Option<Compiler> {
    let chosen = chosen.map(str::to_owned).or_else(|| std::env::var("NEXO_CC").ok()).filter(|s| !s.is_empty());
    if let Some(name) = chosen {
        let found = in_path(&name);
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if matches!(stem.as_str(), "cl" | "clang-cl") {
            let studio = if std::env::var_os("INCLUDE").is_some() { None } else { msvc_roots().iter().find_map(|root| msvc(root)) };
            let program = found.or_else(|| studio.as_ref().filter(|_| stem == "cl").map(|c| c.program.clone())).unwrap_or_else(|| name.into());
            return Some(Compiler { program, style: Style::Msvc, env: studio.map_or(vec![], |c| c.env) });
        }
        let program = found.unwrap_or_else(|| name.into());
        return Some(gnu(program));
    }
    if let Some(found) = ["clang", "gcc", "cc"].iter().find_map(|name| in_path(name)) { return Some(gnu(found)); }
    if !cfg!(windows) { return None; }
    if std::env::var_os("INCLUDE").is_some() && let Some(cl) = in_path("cl") {
        return Some(Compiler { program: cl, style: Style::Msvc, env: vec![] });
    }
    let roots = msvc_roots();
    let llvm = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("LLVM/bin/clang.exe"));
    let folder = if cfg!(target_arch = "aarch64") { "ARM64" } else { "x64" };
    let bundled = roots.iter().map(|r| r.join("VC/Tools/Llvm").join(folder).join("bin/clang.exe"));
    // clang encuentra solo las bibliotecas de Visual Studio, pero las necesita.
    if roots.iter().any(|r| msvc(r).is_some()) && let Some(clang) = llvm.into_iter().chain(bundled).find(|p| p.is_file()) {
        return Some(gnu(clang));
    }
    roots.iter().find_map(|root| msvc(root))
}

fn gnu(program: PathBuf) -> Compiler { Compiler { program, style: Style::Gnu, env: vec![] } }

fn in_path(name: &str) -> Option<PathBuf> {
    if name.contains(['/', '\\']) { return Path::new(name).is_file().then(|| name.into()); }
    let file = if cfg!(windows) && !name.to_lowercase().ends_with(".exe") { format!("{name}.exe") } else { name.to_owned() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|dir| dir.join(&file)).find(|p| p.is_file())
}

/// Instalaciones de Visual Studio o Build Tools con C++, la más nueva primero.
fn msvc_roots() -> Vec<PathBuf> {
    let programs = std::env::var_os("ProgramFiles(x86)").unwrap_or_else(|| "C:\\Program Files (x86)".into());
    let vswhere = PathBuf::from(programs).join("Microsoft Visual Studio/Installer/vswhere.exe");
    let Ok(out) = Command::new(vswhere)
        .args(["-all", "-products", "*", "-prerelease", "-sort", "-utf8", "-property", "installationPath"]).output()
    else { return vec![] };
    String::from_utf8_lossy(&out.stdout).lines().map(|l| PathBuf::from(l.trim())).filter(|p| p.is_dir()).collect()
}

/// cl.exe con las rutas que pondría vcvars, sin pagar los segundos que tarda.
fn msvc(root: &Path) -> Option<Compiler> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let tools = newest(&root.join("VC/Tools/MSVC"), &format!("bin/Host{arch}/{arch}/cl.exe"))?;
    let programs = std::env::var_os("ProgramFiles(x86)").unwrap_or_else(|| "C:\\Program Files (x86)".into());
    let kits = PathBuf::from(programs).join("Windows Kits/10");
    let include = newest(&kits.join("Include"), "um/windows.h")?;
    let lib = kits.join("Lib").join(include.file_name()?);
    let join = |paths: &[PathBuf]| paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(";");
    let bin = tools.join(format!("bin/Host{arch}/{arch}"));
    let path = std::env::var("PATH").unwrap_or_default();
    Some(Compiler {
        program: bin.join("cl.exe"),
        style: Style::Msvc,
        env: vec![
            ("INCLUDE", join(&[tools.join("include"), include.join("ucrt"), include.join("um"), include.join("shared")])),
            ("LIB", join(&[tools.join("lib").join(arch), lib.join("ucrt").join(arch), lib.join("um").join(arch)])),
            ("PATH", format!("{};{path}", bin.display())),
        ],
    })
}

/// Subcarpeta con el número de versión más alto que contiene `probe`.
fn newest(folder: &Path, probe: &str) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).filter(|p| p.join(probe).is_file())
        .max_by_key(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            name.split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>()
        })
}
