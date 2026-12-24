//! `nexo build`: busca un compilador de C ya instalado y produce el ejecutable.
//!
//! Orden: `NEXO_CC` (o `--cc`), clang, gcc y, en Windows, el clang y el cl.exe de Visual
//! Studio o Build Tools aunque no estén en el PATH.
use crate::ir::Link;
use std::path::{Path, PathBuf};
use std::process::Command;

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

pub const NO_COMPILER: &str = if cfg!(windows) {
    "no encuentro un compilador de C. Instala \"Build Tools para Visual Studio\" con la carga \
     \"Desarrollo para el escritorio con C++\", o LLVM (clang), y repite la orden. \
     Si ya tienes uno en otra carpeta, indícalo con --cc RUTA"
} else {
    "no encuentro un compilador de C. Instala clang o gcc y repite la orden. \
     Si ya tienes uno en otra carpeta, indícalo con --cc RUTA"
};

/// Compila `code` y deja el ejecutable en `options.output`.
pub fn build(code: &str, options: &Options) -> Result<(), String> {
    let _t = crate::times::part("compilar C");
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
    let linked = find_links(options)?;
    let folder = Workspace::new()?;
    let source = folder.0.join("programa.c");
    std::fs::write(&source, code).map_err(|e| format!("no puedo escribir {}: {e}", source.display()))?;
    // Se compila aparte y se mueve al final: un fallo no estropea el ejecutable anterior.
    let made = folder.0.join(if cfg!(windows) { "programa.exe" } else { "programa" });
    let mut command = Command::new(&compiler.program);
    command.current_dir(&folder.0).envs(compiler.env.iter().map(|(k, v)| (*k, v.as_str())));
    match compiler.style {
        Style::Gnu => {
            command.args(["-std=gnu11", "-w", "-fno-strict-aliasing"]);
            command.args(if options.debug { ["-O0", "-g"] } else { ["-O2", "-DNDEBUG"] });
            if options.shared {
                command.args(["-shared", "-fvisibility=hidden"]);
                if !cfg!(windows) { command.arg("-fPIC"); }
                // Lo que falte se dice ahora, y no al cargarla.
                command.args(if cfg!(target_os = "macos") { &["-undefined", "dynamic_lookup"][..] } else if cfg!(windows) { &[][..] } else { &["-Wl,-z,defs"][..] });
            }
            command.arg(&source).args(&linked.sources).arg("-o").arg(&made).args(&linked.files);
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
            command.args(["/nologo", "/std:c11", "/utf-8", "/TC", "/w", "/MT"]);
            command.args(if options.debug { ["/Od", "/Z7"] } else { ["/O2", "/DNDEBUG"] });
            if options.shared { command.arg("/LD"); }
            command.arg(&source).args(&linked.sources).arg(format!("/Fe{}", made.display()));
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
        let kept = folder.keep();
        return Err(format!(
            "el compilador de C ({}) rechazó el código generado; es un error de Nexo. El código está en {}\n{}",
            compiler.program.display(), kept.join("programa.c").display(), String::from_utf8_lossy(&text)
        ));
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
pub fn run(code: &str, mut options: Options, args: &[String]) -> Result<i32, String> {
    let folder = Workspace::new()?;
    options.output = folder.0.join("programa").with_extension(std::env::consts::EXE_EXTENSION);
    build(code, &options)?;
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
