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
    /// El ejecutable se puede cambiar en marcha: con qué nombre busca lo que dejó `vivo::save`.
    pub hot: Option<String>,
    /// Bytes de pila de cada hilo del programa. Sin decirlo, los de `NX_STACK_BYTES`.
    pub stack: Option<u64>,
    /// Para qué procesador, y de ahí en adelante. Sin decirlo, cualquiera del sistema.
    pub cpu: Option<String>,
    /// Con qué nombre salen en el ejecutable las rutas que empiezan así.
    pub names: Vec<(String, String)>,
}

/// `--map-path /home/yo/juego=juego`.
pub fn renamed(text: &str) -> Result<(String, String), String> {
    let bad = |why: &str| Err(format!("`--map-path {text}`: {why}"));
    let Some((from, to)) = text.split_once('=') else { return bad("se escribe `CARPETA=NOMBRE`") };
    let from = plain(from);
    let to = to.replace('\\', "/").trim_end_matches('/').to_owned();
    if from.is_empty() { return bad("falta la carpeta"); }
    if to == "std" || to.starts_with("std/") { return bad("`std` es la biblioteca"); }
    Ok((from, to))
}
/// Con barras de las de siempre, y sin `.` ni `..` que sobren.
fn plain(path: &str) -> String {
    let clean = crate::package::clean(Path::new(path)).to_string_lossy().replace('\\', "/");
    if clean.len() > 1 { clean.trim_end_matches('/').to_owned() } else { clean }
}
/// Cambia el principio de cada ruta por su nombre: así el mismo código da el mismo ejecutable esté donde esté. Vale el más largo que coincida.
pub fn rename(files: &mut [(String, String)], names: &[(String, String)]) {
    if names.is_empty() { return; }
    for (name, _) in files.iter_mut().filter(|f| !f.0.starts_with("std/")) {
        let path = plain(name);
        let rest = |from: &str| { let rest = path.strip_prefix(from)?; if from.ends_with('/') { Some(rest) } else { rest.strip_prefix('/') } };
        if let Some((rest, _, to)) = names.iter().filter_map(|(from, to)| Some((rest(from)?, from.len(), to))).max_by_key(|x| x.1) {
            *name = if to.is_empty() { rest.to_owned() } else { format!("{to}/{rest}") };
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn paths_get_their_new_name() {
        let names: Vec<_> = ["/a/b=x", "/a/b/c/=y/z/", "rel/./d/..=", "/solo=s"].iter().map(|n| super::renamed(n).unwrap()).collect();
        for (path, want) in [("/a/b/m.n", "x/m.n"), ("/a/b/c/m.n", "y/z/m.n"), ("/a/bc/m.n", "/a/bc/m.n"), ("/a/b/c/../m.n", "x/m.n"), ("rel/m.n", "m.n"), ("std/fs.n", "std/fs.n"), ("/solo/ñ/m.n", "s/ñ/m.n"), ("m.n", "m.n")] {
            let mut files = vec![(path.to_owned(), String::new())];
            super::rename(&mut files, &names);
            assert_eq!(files[0].0, want, "{path}");
        }
        for bad in ["", "/a", "=x", "/a=std", "/a=std/x"] { assert!(super::renamed(bad).is_err(), "{bad}"); }
        assert_eq!(super::renamed("/=raiz").unwrap(), ("/".into(), "raiz".into()));
    }
}

/// `--stack`: megas, o `512K`, `64M` y `1G`. Con menos de medio mega no queda sitio para lo que usa la biblioteca de C.
pub fn stack_size(text: &str) -> Result<u64, String> {
    let (digits, unit) = match text.char_indices().last() { Some((i, 'K')) => (&text[..i], 10), Some((i, 'M')) => (&text[..i], 20), Some((i, 'G')) => (&text[..i], 30), _ => (text, 20) };
    let size = digits.parse::<u64>().ok().filter(|_| digits.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.checked_mul(1 << unit));
    match size {
        None => Err(format!("`{text}` no es un tamaño de pila: se escribe en megas, `--stack 16`, o con su unidad, `--stack 512K`")),
        Some(n) if !(512 << 10..=16 << 30).contains(&n) => Err(format!("la pila va de 512K a 16G, y `{text}` se sale")),
        Some(n) => Ok(n),
    }
}
/// `--cpu`: el nombre que entiende el compilador de C, sin nada que pueda ser otra opción.
pub fn cpu_name(text: &str) -> Result<String, String> {
    if text.is_empty() || text.starts_with(['-', '+', '.']) || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_+.".contains(&b)) { return Err(format!("`{text}` no es el nombre de un procesador, como `x86-64-v3`, `native` o `cortex-a76`")); }
    Ok(text.to_owned())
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
    match if options.debug && !options.shared { crate::cgen::units::units(p, limit, options.hot.as_deref()) } else { None } {
        Some(units) => build_units(&units, options),
        None => build(&match &options.hot { Some(id) => crate::cgen::generate_hot(p, id), None => crate::cgen::generate(p) }, options),
    }
}

/// Las opciones de compilar, iguales con un `.c` y con muchos.
fn flags(style: Style, o: &Options) -> Vec<String> {
    let (mut v, more, define) = match style {
        Style::Gnu => (vec!["-std=gnu11", "-w", "-fno-strict-aliasing", "-ffp-contract=off"], if o.debug { ["-O0", "-g"] } else { ["-O3", "-DNDEBUG"] }, "-D"),
        Style::Msvc => (vec!["/nologo", "/std:c11", "/utf-8", "/TC", "/w", "/MT"], if o.debug { ["/Od", "/Z7"] } else { ["/O2", "/DNDEBUG"] }, "/D"),
    };
    v.extend(more);
    let mut v: Vec<String> = v.into_iter().map(str::to_owned).collect();
    if let Some(n) = o.stack { v.push(format!("{define}NX_STACK_BYTES={n}")); }
    match (&o.cpu, style) {
        (None, _) => {}
        // En ARM, `-mcpu` elige el procesador y `-march`, la versión de las instrucciones.
        (Some(c), Style::Gnu) => v.push(format!("{}{c}", if cfg!(target_arch = "aarch64") && !c.starts_with("armv") { "-mcpu=" } else { "-march=" })),
        (Some(c), Style::Msvc) => match c.as_str() {
            "x86-64-v3" => v.push("/arch:AVX2".into()),
            "x86-64-v4" => v.push("/arch:AVX512".into()),
            // Las que faltan no tienen opción propia, y lo que hace sin ninguna vale también ahí.
            _ => {}
        },
    }
    v
}
/// Con el de Visual Studio no hay más nombres que los que tienen su opción.
fn knows_cpu(compiler: &Compiler, o: &Options) -> Result<(), String> {
    match &o.cpu {
        Some(c) if compiler.style == Style::Msvc && !["x86-64", "x86-64-v2", "x86-64-v3", "x86-64-v4"].contains(&c.as_str()) => Err(format!("el compilador de Visual Studio solo admite en `--cpu` de `x86-64` a `x86-64-v4`, y se pide `{c}`; con clang valen los demás")),
        _ => Ok(()),
    }
}

/// Compila `code` y deja el ejecutable en `options.output`.
pub fn build(code: &str, options: &Options) -> Result<(), String> {
    let _t = part("compilar C");
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    knows_cpu(&compiler, options)?;
    let folder = Workspace::new()?;
    let source = folder.0.join("programa.c");
    std::fs::write(&source, code).map_err(|e| format!("no puedo escribir {}: {e}", source.display()))?;
    finish(&compiler, folder, &[source], options, code)
}

/// Compila cada parte que no esté ya compilada, y las une. La primera es la que tiene `main`.
fn build_units(units: &[String], options: &Options) -> Result<(), String> {
    let t = part("compilar C");
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    knows_cpu(&compiler, options)?;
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
    let made = match all(false) { Ok(m) => m, Err(text) => return Err(rejected(&compiler, options, folder.keep().join("parte*.c"), &text)) };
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
    match all(true) { Ok(m) => { let f = files(&m); finish(&compiler, folder, &f, options, &code) } Err(text) => Err(rejected(&compiler, options, folder.keep().join("parte*.c"), &text)) }
}

/// De quién es la culpa se sabe con un programa que no tiene nada de Nexo: si tampoco lo compila, es de ese compilador o de cómo se le llama.
fn rejected(compiler: &Compiler, options: &Options, code: PathBuf, text: &str) -> String {
    let (who, at) = (compiler.program.display(), code.display());
    match works(compiler, options) {
        Some(false) => format!("el compilador de C ({who}) falló, y falla también con un programa de una línea: no es por el código de Nexo, sino por ese compilador, su configuración o las opciones pedidas. El código está en {at}\n{text}"),
        _ => format!("el compilador de C ({who}) no pudo compilar o enlazar el código generado, y uno de una línea sí. Lo más probable es un error de Nexo. El código está en {at}\n{text}"),
    }
}
/// ¿Hace un ejecutable de un programa de una línea, con las mismas opciones? `None` si no se puede probar.
fn works(compiler: &Compiler, options: &Options) -> Option<bool> {
    let folder = Workspace::new().ok()?;
    let (source, made) = (folder.0.join("prueba.c"), folder.0.join(if cfg!(windows) { "prueba.exe" } else { "prueba" }));
    std::fs::write(&source, "#include <stdio.h>\nint main(void) { return puts(\"\") < 0; }\n").ok()?;
    let mut c = compiler.command(&folder.0);
    c.args(flags(compiler.style, options)).arg(&source);
    match compiler.style { Style::Gnu => { c.arg("-o").arg(&made); } Style::Msvc => { c.arg(format!("/Fe{}", made.display())); } }
    Some(c.args(&options.extra).output().ok()?.status.success())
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
    command.args(flags(compiler.style, options).into_iter().filter(|f| !ready || f != "/TC"));
    match compiler.style {
        Style::Gnu => {
            if options.shared {
                command.args(["-shared", "-fvisibility=hidden"]);
                if !cfg!(windows) { command.arg("-fPIC"); }
                // Lo que falte se dice ahora, y no al cargarla.
                command.args(if cfg!(target_os = "macos") { &["-undefined", "dynamic_lookup"][..] } else if cfg!(windows) { &[][..] } else { &["-Wl,-z,defs"][..] });
            }
            command.args(&parts).args(&linked.sources).arg("-o").arg(&made);
            for f in &linked.files {
                // Con su ruta, una que no lleve escrito su nombre solo valdría mientras estuviera ahí.
                match (f.parent(), f.file_name()) {
                    (Some(dir), Some(name)) if cfg!(target_os = "linux") && f.extension().is_some_and(|e| e == "so") => { command.arg("-L").arg(dir).arg(format!("-l:{}", name.to_string_lossy())); }
                    _ => { command.arg(f); }
                }
            }
            command.args(linked.system.iter().map(|n| format!("-l{n}")));
            if !cfg!(windows) {
                let mut folders: Vec<_> = linked.files.iter().filter_map(|f| f.parent()).collect();
                folders.dedup();
                for f in &folders { command.arg(format!("-Wl,-rpath,{}", f.display())); }
                if !folders.is_empty() && cfg!(target_os = "linux") { command.arg("-Wl,-rpath,$ORIGIN"); }
                if !folders.is_empty() && cfg!(target_os = "macos") { command.arg("-Wl,-rpath,@loader_path"); }
            }
            command.args(if cfg!(windows) { &["-lws2_32"][..] } else { if cfg!(target_os = "linux") { &["-pthread", "-lm", "-ldl"][..] } else { &["-pthread", "-lm"] } });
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
        return Err(rejected(compiler, options, folder.keep().join("programa.c"), &String::from_utf8_lossy(&text)));
    }
    if cfg!(target_os = "macos") { for f in &linked.files { by_folder(f, &made); } }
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
pub fn run(p: &Program, mut options: Options, args: &[OsString], json: bool) -> Result<i32, String> {
    let folder = Workspace::new()?;
    options.output = folder.0.join("programa").with_extension(std::env::consts::EXE_EXTENSION);
    build_program(p, &options)?;
    let status = Command::new(&options.output).args(args).envs(json.then_some(("NEXO_RELOAD", "json"))).status().map_err(|e| format!("no puedo ejecutar el programa: {e}"))?;
    status.code().ok_or_else(|| format!("el programa se cerró de golpe ({status})"))
}

/// Funciones que el enlazador no encontró.
fn missing_symbols(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for line in text.lines() {
        let name = [("undefined reference to `", '\''), ("undefined symbol: ", ' '), ("external symbol ", ' '), ("mbolo externo ", ' '), ("  \"_", '"')].iter()
            .find_map(|(before, end)| line.split_once(before).map(|(_, rest)| rest.split(*end).next().unwrap_or(rest)));
        if let Some(name) = name.map(|n| n.trim_start_matches("__imp_")) && !out.contains(&name) { out.push(name); }
    }
    out
}

/// En macOS cada librería lleva escrito dónde se la busca. Si solo dice su nombre, como las que se acaban de hacer, se busca en la carpeta desde la
/// que se ejecuta el programa. Aquí pasa a buscarse, como en Linux, donde estaba y al lado del ejecutable.
fn by_folder(library: &Path, made: &Path) {
    let Ok(out) = Command::new("otool").arg("-D").arg(library).output() else { return };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(name) = text.lines().nth(1).map(str::trim).filter(|n| !n.starts_with(['/', '@'])) else { return };
    let Some(file) = library.file_name() else { return };
    // Si no se puede, queda como lo dejó el enlazador.
    let _ = Command::new("install_name_tool").args(["-change", name, &format!("@rpath/{}", file.to_string_lossy())]).arg(made).output();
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
