//! Un programa en marcha, y cambios en su archivo.
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct Live { pub child: Child, pub input: Option<ChildStdin>, pub out: Receiver<String>, pub notes: Receiver<String>, pub dir: PathBuf, pub src: String, pub status: String }
pub fn lines(from: impl std::io::Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(from).lines() { if tx.send(l.unwrap()).is_err() { break; } });
    rx
}
pub const LONG: Duration = Duration::from_secs(20);
// Cada caso va dos veces: con `nexo run` y en un ejecutable.
thread_local! { pub static NATIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[allow(unused_macros)]
macro_rules! both { ($($name:ident)*) => { mod native { $(#[test] fn $name() { super::NATIVE.set(true); super::$name(); })* } } }
/// Escribe el programa. Con `NEXO_CADENAS`, guarda allí cada versión, y con eso se hizo `autoalojamiento/cadenas`.
pub fn save(dir: &std::path::Path, text: &str) {
    if let Ok(all) = std::env::var("NEXO_CADENAS") {
        let to = std::path::Path::new(&all).join(dir.file_name().unwrap());
        std::fs::create_dir_all(&to).unwrap();
        let n = std::fs::read_dir(&to).unwrap().count();
        std::fs::write(to.join(format!("{n}.n")), text).unwrap();
    }
    std::fs::write(dir.join("p.n"), text).unwrap();
}
/// Cómo se ejecuta `p.n` en esa carpeta.
pub fn start(dir: &std::path::Path) -> Command {
    let nexo = env!("CARGO_BIN_EXE_nexo");
    // `NEXO_EN_NEXO`: el compilador escrito en Nexo, ya hecho, en lugar de este.
    let other = std::env::var_os("NEXO_EN_NEXO");
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let set = |c: &mut Command| { c.current_dir(dir).env("NEXO_CACHE", dir.join("cache")); if other.is_some() { c.env("NEXO_STD", here.join("std")).env("NEXO_RT", here.join("rt")); } };
    if let Some(other) = other.as_ref().filter(|_| !NATIVE.get()) { let mut c = Command::new(other); set(c.args(["ejecutar", "--json", "p.n"])); return c; }
    if !NATIVE.get() { let mut c = Command::new(nexo); c.args(["run", "--json", "p.n"]).current_dir(dir).env("NEXO_CACHE", dir.join("cache")); return c; }
    // `NEXO_UNIT`: sin optimizar y por partes, como un programa grande.
    let mut o = Command::new(other.as_deref().unwrap_or(nexo.as_ref()));
    set(o.args(["build", "p.n", "-o", "p.exe"]).args(std::env::var_os("NEXO_UNIT").map(|_| "--debug")));
    let o = o.output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut c = Command::new(dir.join("p.exe"));
    set(c.env("NEXO_RELOAD", "json"));
    c
}
#[allow(dead_code)]
impl Live {
    pub fn start(name: &str, src: &str) -> Live { Live::with(name, src, &[]) }
    /// Una línea. La primera puede tardar más: antes se compila, y una máquina recién encendida lo hace despacio.
    pub fn line(&mut self) -> String { self.out.recv_timeout(LONG * 3).unwrap_or_else(|_| panic!("no escribe: {:?}", self.notes.try_iter().collect::<Vec<_>>())) }
    pub fn with(name: &str, src: &str, more: &[(&str, &str)]) -> Live {
        let dir = std::env::temp_dir().join(format!("nexo-recarga-{name}-{}-{}", NATIVE.get(), std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in more { std::fs::write(dir.join(n), t).unwrap(); }
        save(&dir, src);
        let mut child = start(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (input, out, notes) = (child.stdin.take(), lines(child.stdout.take().unwrap()), lines(child.stderr.take().unwrap()));
        Live { child, input, out, notes, dir, src: src.into(), status: String::new() }
    }
    pub fn send(&mut self, line: &str) { writeln!(self.input.as_mut().unwrap(), "{line}").unwrap(); }
    /// Manda una línea y da lo que contesta.
    pub fn ask(&mut self, line: &str) -> String {
        self.send(line);
        self.out.recv_timeout(LONG).unwrap_or_else(|_| panic!("no contesta a {line}: {:?}", self.notes.try_iter().collect::<Vec<_>>()))
    }
    /// Cambia el archivo y espera a que diga qué pasa. Da el aviso.
    pub fn edit(&mut self, from: &str, to: &str) -> String {
        assert!(self.src.contains(from), "no está: {from}");
        self.src = self.src.replace(from, to);
        save(&self.dir, &self.src);
        self.status = self.notes.recv_timeout(LONG).unwrap_or_else(|_| panic!("sin aviso: {to}"));
        self.status.clone()
    }
    /// El cambio entra, sin que el programa tenga que hacer nada. La vuelta del bucle en la que está acaba con lo de antes.
    pub fn applied(&mut self, from: &str, to: &str) { let n = self.edit(from, to); assert!(n.starts_with("{\"reload\":\"applied\""), "{n}"); self.ask("nada"); }
    /// Entra, pero una función que está en marcha no puede cambiar hasta que acabe.
    pub fn kept(&mut self, from: &str, to: &str, why: &str) {
        self.applied(from, to);
        let n = self.notes.recv_timeout(LONG).unwrap();
        assert!(n.starts_with("{\"reload\":\"kept\"") && n.contains(why), "{n}");
    }
    pub fn refused(&mut self, from: &str, to: &str, cause: &str) {
        let n = self.edit(from, to);
        assert!(n.starts_with("{\"reload\":\"restart\"") && n.contains(&format!("\"cause\":\"{cause}\"")) && n.contains("NX-E1701"), "{n}");
    }
    /// Cierra la entrada y da lo último que escribe.
    pub fn end(mut self) -> Vec<String> {
        self.input = None;
        let code = self.child.wait().unwrap();
        let rest: Vec<String> = self.out.iter().collect();
        let notes: Vec<_> = self.notes.iter().collect();
        assert!(code.success(), "{code:?} {rest:?} {notes:?}");
        std::fs::remove_dir_all(&self.dir).unwrap();
        rest
    }
}
