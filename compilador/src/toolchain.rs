//! `nexo build`: busca un compilador de C ya instalado y produce el ejecutable.
//!
//! Orden: `NEXO_CC` (o `--cc`), clang, gcc y, en Windows, el clang y el cl.exe de Visual
//! Studio o Build Tools aunque no estén en el PATH.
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
    let compiler = find(options.cc.as_deref()).ok_or(NO_COMPILER)?;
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
            command.arg(&source).arg("-o").arg(&made);
            if !cfg!(windows) { command.args(["-pthread", "-lm"]); }
        }
        Style::Msvc => {
            command.args(["/nologo", "/std:c11", "/utf-8", "/TC", "/w", "/MT"]);
            command.args(if options.debug { ["/Od", "/Z7"] } else { ["/O2", "/DNDEBUG"] });
            command.arg(&source).arg(format!("/Fe{}", made.display()));
        }
    }
    command.args(&options.extra);
    let out = command.output().map_err(|e| format!("no puedo ejecutar {}: {e}", compiler.program.display()))?;
    if !out.status.success() {
        let text = [out.stdout, out.stderr].concat();
        let kept = folder.keep();
        return Err(format!(
            "el compilador de C ({}) rechazó el código generado; es un error de Nexo. El código está en {}\n{}",
            compiler.program.display(), kept.join("programa.c").display(), String::from_utf8_lossy(&text)
        ));
    }
    install(&made, &options.output)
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
struct Workspace(PathBuf);
impl Workspace {
    fn new() -> Result<Self, String> {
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

pub const USAGE: &str = "uso: nexo build PROGRAMA.n [-o SALIDA] [--debug] [--cc COMPILADOR] [--emit-c ARCHIVO.c]";

/// Orden `nexo build`. `compile` traduce la fuente a IR y ya habrá mostrado sus errores si da `None`.
/// Devuelve el código de salida: 0 bien, 1 errores en el programa, 2 uso o entorno.
pub fn command(args: &[String], compile: impl FnOnce(&str) -> Option<crate::ir::Program>) -> i32 {
    let (mut file, mut emit, mut options) = (None, None, Options::default());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("falta el valor de {arg}"));
        let taken = match arg.as_str() {
            "-o" | "--output" => value().map(|v| options.output = v.into()),
            "--cc" => value().map(|v| options.cc = Some(v)),
            "--emit-c" => value().map(|v| emit = Some(v)),
            "--debug" => { options.debug = true; Ok(()) }
            other if other.starts_with('-') => Err(format!("no conozco la opción {other}")),
            other if file.is_some() => Err(format!("sobra {other}")),
            other => { file = Some(other.to_owned()); Ok(()) }
        };
        if let Err(error) = taken { eprintln!("error: {error}\n{USAGE}"); return 2; }
    }
    let Some(file) = file else { eprintln!("{USAGE}"); return 2 };
    let Some(program) = compile(&file) else { return 1 };
    let code = crate::cgen::generate(&program);
    let result = if let Some(path) = emit {
        std::fs::write(&path, code).map(|()| path.clone()).map_err(|e| format!("no puedo escribir {path}: {e}"))
    } else {
        if options.output.as_os_str().is_empty() {
            // Junto a la fuente, con su nombre.
            options.output = Path::new(&file).with_extension(std::env::consts::EXE_EXTENSION);
            if options.output == Path::new(&file) { options.output = "programa".into(); }
        } else if cfg!(windows) && options.output.extension().is_none() {
            options.output.set_extension("exe");
        }
        build(&code, &options).map(|()| options.output.display().to_string())
    };
    match result {
        Ok(path) => { println!("listo: {path}"); 0 }
        Err(error) => { eprintln!("error: {error}"); 2 }
    }
}
