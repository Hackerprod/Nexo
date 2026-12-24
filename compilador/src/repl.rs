//! `nexo repl`: lee entradas, las pasa a la sesión y enseña lo que sale.
//!
//! Lo que un programa lee de la consola y lo que escribe la persona vienen de la misma entrada,
//! así que una línea nunca se pierde entre los dos. Sin una terminal delante no hay indicadores:
//! se puede probar con un archivo, `nexo repl < guion.txt`.
use crate::check::Rejected;
use crate::diag;
use crate::interp::INTERRUPTED;
use crate::package::{self, Graph};
use crate::own::{self, ALLOC, BLOCK, IO, SUSPEND};
use crate::rt::{Host, code};
use crate::session::{Reading, Session, read};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

const HELP: &str = "\
Escribe Nexo y verás el resultado. Una expresión sin `;` al final enseña su valor y su tipo.
Si algo queda abierto, sigue en la línea siguiente.

  :type expresión      su tipo, sin ejecutarla; de una función, su firma
  :effects expresión   si reserva memoria, escribe, lee o espera, y por qué
  :cost expresión      en qué sitios del código puede reservar memoria
  :load archivo.n      carga sus declaraciones; luego puedes llamar a `Main()`
  :reset               cierra lo abierto y empieza de cero
  :cancel              olvida lo que llevas escrito de una entrada
  :quit                sale";

struct Repl<'h> { host: &'h mut Host, session: Session, count: usize }

/// Lee hasta el final de la entrada o `:quit`. `prompt`: hay una persona delante. `project`: el de
/// la carpeta en que se abre.
pub fn run(host: &mut Host, prompt: bool, project: Option<Graph>) -> u8 {
    let mut session = Session::default();
    session.graph = project.map(Rc::new);
    let mut r = Repl { host, session, count: 0 };
    if prompt {
        r.say(&format!("Nexo {}. Escribe `:help` para ver las órdenes y `:quit` para salir.", env!("CARGO_PKG_VERSION")));
        if let Some(p) = r.session.graph.as_ref().map(|g| g.packages[0].clone()) {
            let deps: Vec<_> = p.deps.iter().map(|d| format!("`{}`", d.0)).collect();
            r.say(&format!("Proyecto `{}` {}{}", p.name, p.version, if deps.is_empty() { String::new() } else { format!(", con {}", deps.join(", ")) }));
        }
    }
    let mut text = String::new();
    loop {
        if prompt { let _ = r.host.print(if text.is_empty() { "nexo> " } else { "  ... " }, false); }
        let line = match r.host.read_line() {
            Ok(Some(l)) => l,
            Ok(None) => { if prompt { r.say(""); } break }
            Err(code::NOT_UTF8) => { r.warn("error: esa línea no es texto UTF-8"); continue; }
            Err(_) => break,
        };
        if CANCELLED.swap(false, SeqCst) { text.clear(); }
        let order = line.trim();
        if order == ":cancel" { text.clear(); continue; }
        if text.is_empty() && let Some(o) = order.strip_prefix(':') {
            if !r.order(o) { break; }
            continue;
        }
        // Una línea vacía da por acabado algo como `let x =`, que si no esperaría más.
        let enough = order.is_empty() && !text.is_empty();
        text += &line;
        text.push('\n');
        match read(&text, enough) {
            Reading::More => continue,
            Reading::Empty => {}
            Reading::Ready => r.entry(text.trim_end()),
        }
        text.clear();
    }
    if !text.trim().is_empty() { r.entry(text.trim_end()); }
    r.close();
    u8::from(!r.host.flush())
}

impl Repl<'_> {
    fn say(&mut self, s: &str) { let _ = self.host.print(s, true); }
    fn warn(&mut self, s: &str) { let _ = self.host.print_error(s); }
    fn close(&mut self) { if let Some(t) = self.session.close(self.host) { self.warn(&t); } }

    fn errors(&mut self, name: &str, (files, list): Rejected) {
        if list.iter().all(|d| files[d.file as usize].0 != name && !files[d.file as usize].0.starts_with("std/")) { self.warn("esta entrada no encaja con lo que ya estaba escrito:"); }
        for d in &list { let t = diag::render(&files, d); self.warn(t.trim_end()); }
    }

    fn entry(&mut self, src: &str) {
        self.count += 1;
        let name = format!("entrada {}", self.count);
        if self.execute(&name, src, true) || !matches!(src.trim().trim_end_matches("()"), "exit" | "quit" | "salir") { return; }
        self.warn("para salir: `:quit`");
    }
    fn execute(&mut self, name: &str, src: &str, tell: bool) -> bool { self.execute_in(self.session.graph.clone(), name, src, tell) }
    fn execute_in(&mut self, graph: Option<Rc<Graph>>, name: &str, src: &str, tell: bool) -> bool {
        INTERRUPTED.store(false, SeqCst);
        BUSY.store(true, SeqCst);
        let done = self.session.run_in(graph, name, src, self.host);
        BUSY.store(false, SeqCst);
        let done = match done { Ok(r) => r, Err(e) => { self.errors(name, e); return false; } };
        if tell {
            for n in &done.again { self.say(&format!("`{n}` tiene una versión nueva; lo que ya estaba definido sigue con la anterior")); }
            for (n, t) in &done.vars { self.say(&format!("{n} : {t}")); }
        }
        let Some(f) = done.failure else { return true };
        self.warn(&f.text);
        for n in f.lost { self.warn(&format!("`{n}` se pierde: la entrada la dejó a medias")); }
        false
    }

    /// Una orden, ya sin los dos puntos. `false`: salir.
    fn order(&mut self, text: &str) -> bool {
        let (name, rest) = text.split_once(char::is_whitespace).map_or((text, ""), |(a, b)| (a, b.trim()));
        let need = |r: &mut Self, what: &str| { let empty = rest.is_empty(); if empty { r.warn(&format!("uso: `:{name} {what}`")); } empty };
        match name {
            "quit" | "exit" | "q" => return false,
            "help" | "h" | "?" => self.say(HELP),
            "reset" => { self.close(); self.count = 0; self.say("sesión nueva"); }
            "load" => if !need(self, "archivo.n") { self.load(rest); },
            "type" => if !need(self, "expresión") { match self.session.type_of(":type", rest) { Ok(t) => self.say(&t), Err(e) => self.errors(":type", e) } },
            "effects" => if !need(self, "expresión") { match self.session.effects(":effects", rest) { Ok(l) => self.effects(&l), Err(e) => self.errors(":effects", e) } },
            "cost" => if !need(self, "expresión") { match self.session.cost(":cost", rest) { Ok(l) => self.cost(l), Err(e) => self.errors(":cost", e) } },
            _ => self.warn(&format!("no existe la orden `:{name}`; `:help` enseña las que hay")),
        }
        true
    }
    fn load(&mut self, path: &str) {
        let path = path.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(path);
        let src = match std::fs::read(path).map(String::from_utf8) {
            Ok(Ok(s)) => s,
            Ok(Err(_)) => return self.warn(&format!("error: {path} no es texto UTF-8")),
            Err(e) => return self.warn(&format!("error: no puedo leer {path}: {e}")),
        };
        // Con las dependencias de su proyecto, que puede no ser el de la consola.
        let graph = match package::settled(Path::new(path)).and_then(|()| package::find(Path::new(path)).map(|d| package::graph(&d)).transpose()) {
            Ok(g) => g.map(Rc::new),
            Err(e) => return self.errors(path, e),
        };
        if self.execute_in(graph, path, &src, false) { self.say(&format!("cargado: {path}")); }
    }
    fn effects(&mut self, list: &[(u8, String)]) {
        for (k, (_, why)) in list.iter().enumerate() { if !list[..k].iter().any(|x| x.1 == *why) { self.say(&why.replace(" en :effects:1", "")); } }
        let free: Vec<_> = [(ALLOC | own::REGION, "no_alloc"), (IO, "no_io"), (BLOCK, "no_block"), (SUSPEND, "no_suspend")].iter().filter(|e| list.iter().all(|x| x.0 & e.0 == 0)).map(|e| e.1).collect();
        self.say(&if free.is_empty() { "no puede prometer nada con `with`".into() } else { format!("puede prometer: `with {}`", free.join(", ")) });
    }
    fn cost(&mut self, list: Option<Vec<own::Site>>) {
        let Some(list) = list else { return self.say("depende de los tipos: pregunta por una llamada concreta, como `:cost F(1)`") };
        if list.is_empty() { return self.say("no reserva memoria; comprobado en todo lo que llama"); }
        self.say(&format!("puede reservar memoria en {}:", if list.len() == 1 { "1 sitio".into() } else { format!("{} sitios", list.len()) }));
        for s in list.iter().take(12) { self.say(&format!("  {} {}{}", s.what, s.place.replace("en :cost:1", "aquí mismo"), if s.again { ", y puede repetirse" } else { "" })); }
        if list.len() > 12 { self.say(&format!("  y {} más", list.len() - 12)); }
        self.say("cuánta y cuántas veces depende de los datos, y aquí no se mide");
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);

/// Ctrl+C para la entrada que se está ejecutando, no la sesión. La segunda vez, si la entrada
/// no llega a enterarse (espera a la red, por ejemplo), sale. Sin nada en marcha, olvida lo
/// que se llevaba escrito.
pub mod interrupt {
    use super::*;

    /// `true`: ya está atendido. Se llama desde una señal: solo toca marcas.
    fn attend() -> Option<&'static str> {
        if !BUSY.load(SeqCst) { CANCELLED.store(true, SeqCst); return Some("\nnexo> "); }
        if INTERRUPTED.swap(true, SeqCst) { return None; }
        Some("\n")
    }

    #[cfg(unix)]
    pub fn listen() {
        unsafe extern "C" {
            fn signal(number: i32, handler: usize) -> usize;
            fn write(file: i32, text: *const std::ffi::c_void, len: usize) -> isize;
            fn _exit(code: i32) -> !;
        }
        extern "C" fn on(_: i32) {
            // SAFETY: `write` y `_exit` se pueden usar dentro de una señal.
            match attend() { Some(t) => unsafe { write(1, t.as_ptr().cast(), t.len()); }, None => unsafe { _exit(130) } }
        }
        // SAFETY: 2 es SIGINT, y `on` no reserva ni bloquea.
        unsafe { signal(2, on as *const () as usize); }
    }

    #[cfg(windows)]
    pub fn listen() {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32; }
        extern "system" fn on(kind: u32) -> i32 {
            // 0 es Ctrl+C. Cerrar la ventana y lo demás sigue su curso.
            if kind != 0 { return 0; }
            match attend() { Some(t) => { print!("{t}"); let _ = std::io::Write::flush(&mut std::io::stdout()); 1 } None => 0 }
        }
        // SAFETY: Windows llama a `on` en un hilo aparte, y `on` solo toca marcas y la salida.
        unsafe { SetConsoleCtrlHandler(on, 1); }
    }

    #[cfg(not(any(unix, windows)))]
    pub fn listen() {}
}
