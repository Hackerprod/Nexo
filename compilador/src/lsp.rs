//! `nexo lsp`: el servidor de lenguaje. Habla LSP por la entrada y la salida estándar.
//!
//! Los errores son los de `nexo check`, con los textos que el editor tiene abiertos en vez de los
//! del disco. Para explicar, ir a la definición y completar se mira el programa aparte, sin parar en
//! cada error (`check::study`). Con cada cambio se vuelve a mirar el programa entero.
use crate::check::{Open, compile_open, study};
use crate::diag::{self, Diag};
use crate::json::{self, Json, obj};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

pub mod scope;
pub mod see;
pub mod text;
use see::View;
use text::Lines;

/// Cuánto se espera sin cambios antes de buscar errores.
const PAUSE: Duration = Duration::from_millis(120);
const MAX_MESSAGE: usize = 1 << 28;

/// Un documento abierto. Su texto va sin la marca UTF-8 inicial.
struct Doc { uri: String, text: String, version: Json, mark: bool }

struct Server<W: Write> {
    out: W,
    docs: BTreeMap<PathBuf, Doc>,
    open: Open,
    /// Programas ya mirados con los textos de ahora. `None`: no se pudo.
    views: HashMap<PathBuf, Option<View>>,
    roots: HashMap<PathBuf, PathBuf>,
    /// Hay cambios sin comprobar.
    dirty: bool,
    /// Archivos con errores enseñados.
    shown: HashSet<String>,
    snippets: bool,
    ready: bool,
    closing: bool,
}

pub fn main() -> u8 {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut input = std::io::BufReader::new(std::io::stdin().lock());
        while let Some(body) = read(&mut input) { if tx.send(body).is_err() { break; } }
    });
    serve(rx, std::io::stdout().lock())
}

/// Un mensaje del editor. `None` cuando no hay más.
fn read(input: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut size = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 { return None; }
        let line = line.trim_end();
        if line.is_empty() { if size.is_some() { break; } continue; }
        if let Some((k, v)) = line.split_once(':') && k.eq_ignore_ascii_case("content-length") { size = v.trim().parse::<usize>().ok().filter(|n| *n <= MAX_MESSAGE); size?; }
    }
    let mut body = vec![0; size?];
    input.read_exact(&mut body).ok()?;
    Some(body)
}

/// Atiende hasta que el editor se va. Devuelve el código con el que hay que terminar.
pub fn serve(input: Receiver<Vec<u8>>, out: impl Write) -> u8 {
    let mut s = Server { out, docs: BTreeMap::new(), open: Open::default(), views: HashMap::new(), roots: HashMap::new(), dirty: false, shown: HashSet::new(), snippets: false, ready: false, closing: false };
    let mut queue: VecDeque<Json> = VecDeque::new();
    loop {
        // Primero se recoge todo lo que haya llegado: así una petición retirada no se atiende.
        while let Ok(b) = input.try_recv() { s.take(&b, &mut queue); }
        let Some(m) = queue.pop_front() else {
            let next = if s.dirty { input.recv_timeout(PAUSE) } else { input.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match next {
                Ok(b) => s.take(&b, &mut queue),
                Err(RecvTimeoutError::Timeout) => s.check(),
                Err(RecvTimeoutError::Disconnected) => return u8::from(!s.closing),
            }
            continue;
        };
        if m.get("method").str() == Some("exit") { return u8::from(!s.closing); }
        s.handle(&m);
    }
}

fn error(code: i32, text: &str) -> Json { obj([("code", Json::Num(code.into())), ("message", text.into())]) }

impl<W: Write> Server<W> {
    fn send(&mut self, m: Vec<(&str, Json)>) {
        let mut all = vec![("jsonrpc".to_owned(), Json::from("2.0"))];
        all.extend(m.into_iter().map(|(k, v)| (k.to_owned(), v)));
        let body = Json::Obj(all).to_string();
        // Si el editor ya no escucha, el final de la entrada nos cerrará.
        let _ = write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| self.out.flush());
    }
    fn reply(&mut self, id: &Json, r: Result<Json, Json>) {
        match r { Ok(v) => self.send(vec![("id", id.clone()), ("result", v)]), Err(e) => self.send(vec![("id", id.clone()), ("error", e)]) }
    }
    /// Pone un mensaje en la cola, o quita de ella la petición que retira.
    fn take(&mut self, body: &[u8], queue: &mut VecDeque<Json>) {
        let Some(m) = std::str::from_utf8(body).ok().and_then(json::parse) else { return self.reply(&Json::Null, Err(error(-32700, "no es JSON"))) };
        if m.get("method").str() == Some("$/cancelRequest") {
            let id = m.at("params.id").clone();
            if let Some(i) = queue.iter().position(|q| *q.get("id") == id && q.get("method") != &Json::Null) { queue.remove(i); self.reply(&id, Err(error(-32800, "petición retirada"))); }
            return;
        }
        queue.push_back(m);
    }

    fn handle(&mut self, m: &Json) {
        // Sin `method` es una respuesta, y aquí no se pregunta nada.
        let Some(method) = m.get("method").str() else { return };
        let (id, p) = (m.get("id"), m.get("params"));
        if *id == Json::Null { return self.notice(method, p); }
        let r = match method {
            "initialize" => { self.ready = true; self.snippets = *p.at("capabilities.textDocument.completion.completionItem.snippetSupport") == Json::Bool(true); Ok(abilities()) }
            _ if !self.ready => Err(error(-32002, "falta `initialize`")),
            _ if self.closing => Err(error(-32600, "ya se pidió cerrar")),
            "shutdown" => { self.closing = true; Ok(Json::Null) }
            "textDocument/hover" => Ok(self.at(p, |v, f, at| v.hover(f, at)).map_or(Json::Null, |(d, (s, text))| obj([
                ("contents", obj([("kind", "markdown".into()), ("value", text.into())])), ("range", d.range(s.start, s.end)),
            ]))),
            "textDocument/definition" => Ok(self.definition(p)),
            "textDocument/completion" => Ok(self.completion(p)),
            "textDocument/formatting" => Ok(self.format(p)),
            _ => Err(error(-32601, "no sé hacer eso")),
        };
        self.reply(id, r);
    }
    fn notice(&mut self, method: &str, p: &Json) {
        let doc = p.get("textDocument");
        let path = || doc.get("uri").str().map(path_of);
        match method {
            "textDocument/didOpen" => if let (Some(uri), Some(path), Some(text)) = (doc.get("uri").str(), path(), doc.get("text").str()) {
                self.docs.insert(path, Doc { uri: uri.into(), text: text.strip_prefix('\u{feff}').unwrap_or(text).into(), version: doc.get("version").clone(), mark: text.starts_with('\u{feff}') });
                self.changed();
            },
            "textDocument/didChange" => if let Some(d) = path().and_then(|p| self.docs.get_mut(&p)) && let Some(text) = p.get("contentChanges").items().last().and_then(|c| c.get("text").str()) {
                (d.text, d.version, d.mark) = (text.strip_prefix('\u{feff}').unwrap_or(text).into(), doc.get("version").clone(), text.starts_with('\u{feff}'));
                self.changed();
            },
            "textDocument/didClose" => if let Some(p) = path() { self.docs.remove(&p); self.changed(); },
            "textDocument/didSave" | "workspace/didChangeWatchedFiles" => self.changed(),
            _ => {}
        }
    }
    fn changed(&mut self) {
        self.open = Rc::new(self.docs.iter().map(|(p, d)| (p.clone(), d.text.clone())).collect());
        self.views.clear();
        self.roots.clear();
        self.dirty = true;
    }

    /// El archivo por el que empieza el programa en que está `f`.
    fn root(&mut self, f: &Path) -> PathBuf {
        if let Some(r) = self.roots.get(f) { return r.clone(); }
        let mut s = crate::testing::Sources { open: self.open.clone(), ..Default::default() };
        let r = s.root(f);
        self.roots.insert(f.into(), r.clone());
        r
    }
    /// El programa en que está `path` y cómo se llama ahí ese archivo.
    fn view(&mut self, path: &Path) -> Option<(&mut View, String)> {
        // Un archivo de la biblioteca se mira solo, como si alguien lo usara.
        let (root, src, name) = match library(path) {
            Some(n) => {
                let (_, text) = crate::stdlib::MODULES.iter().find(|m| m.0 == n)?;
                // Si alguien lo cambió, lo que sabemos ya no es de ese texto.
                if self.docs.get(path).is_some_and(|d| d.text.replace("\r\n", "\n") != *text) { return None; }
                (path.to_path_buf(), if n == "prelude" { String::new() } else { format!("use std.{n};") }, format!("std/{n}.n"))
            }
            None => { let r = self.root(path); (r.clone(), self.source(&r)?, path.to_string_lossy().into_owned()) }
        };
        if !self.views.contains_key(&root) {
            let (open, at) = (self.open.clone(), root.to_string_lossy().into_owned());
            let v = quiet(|| View::new(study(&at, &src, open)));
            self.views.insert(root.clone(), v);
        }
        Some((self.views.get_mut(&root)?.as_mut()?, name))
    }
    fn source(&self, path: &Path) -> Option<String> { self.open.get(path).cloned().or_else(|| std::fs::read_to_string(path).ok()) }

    /// Contesta sobre el sitio que señala el editor.
    fn at<X>(&mut self, p: &Json, f: impl FnOnce(&mut View, u32, u32) -> Option<X>) -> Option<(Place, X)> {
        let path = path_of(p.at("textDocument.uri").str()?);
        let (line, col) = (p.at("position.line").num()?, p.at("position.character").num()?);
        let d = self.docs.get(&path)?;
        let place = Place { text: d.text.clone(), mark: d.mark };
        let at = place.offset(line, col);
        let (v, name) = self.view(&path)?;
        let file = v.file(&name)?;
        // El compilador lee la biblioteca con saltos `\n`; un editor de Windows puede tener otros.
        if v.files()[file as usize].1 != place.text { return None; }
        quiet(|| f(v, file, at)).flatten().map(|x| (place, x))
    }
    fn definition(&mut self, p: &Json) -> Json {
        let found = self.at(p, |v, f, at| { let s = v.definition(f, at)?; let (name, text) = &v.files()[s.file as usize]; Some((name.clone(), Lines::new(text).range(s.at.start, s.at.end))) });
        let Some((_, (name, range))) = found else { return Json::Null };
        let Some(uri) = self.uri(&name) else { return Json::Null };
        obj([("uri", uri.into()), ("range", range)])
    }
    fn completion(&mut self, p: &Json) -> Json {
        let Some((place, (from, offers))) = self.at(p, |v, f, at| v.complete(f, at)) else { return Json::Null };
        let to = place.offset(p.at("position.line").num().unwrap_or(0), p.at("position.character").num().unwrap_or(0));
        let called = place.text[to as usize..].starts_with('(');
        let range = place.range(from, to);
        offers.into_iter().map(|o| {
            let (text, snippet) = match o.call {
                Some(args) if !called => if !args { (format!("{}()", o.name), false) } else if self.snippets { (format!("{}($0)", o.name), true) } else { (o.name.clone(), false) },
                _ => (o.name.clone(), false),
            };
            let mut v = vec![("label".to_owned(), Json::from(o.name.as_str())), ("kind".into(), o.kind.into()), ("sortText".into(), format!("{}{}", o.order, o.name).into()), ("filterText".into(), o.name.as_str().into()),
                ("textEdit".into(), obj([("range", range.clone()), ("newText", text.into())]))];
            if snippet { v.push(("insertTextFormat".into(), 2.into())); }
            if !o.detail.is_empty() { v.push(("detail".into(), o.detail.into())); }
            if !o.doc.is_empty() { v.push(("documentation".into(), obj([("kind", "markdown".into()), ("value", o.doc.into())]))); }
            Json::Obj(v)
        }).collect::<Vec<_>>().into()
    }
    /// Lo que cambia `nexo fmt`, por trozos: así el cursor se queda donde estaba.
    fn format(&mut self, p: &Json) -> Json {
        let Some(d) = p.at("textDocument.uri").str().and_then(|u| self.docs.get(&path_of(u))) else { return Json::Null };
        let Some(Ok(new)) = quiet(|| crate::fmt::format(0, &d.text)) else { return Json::Null };
        let place = Place { text: d.text.clone(), mark: d.mark };
        let end = if d.text.contains("\r\n") { "\r\n" } else { "\n" };
        edits(&d.text, &new.text, end).into_iter().map(|(a, b, t)| obj([("range", place.range(a, b)), ("newText", t.into())])).collect::<Vec<_>>().into()
    }

    /// Busca los errores de todos los programas abiertos y los enseña, cada uno en su archivo.
    fn check(&mut self) {
        self.dirty = false;
        let paths: Vec<PathBuf> = self.docs.keys().filter(|p| library(p).is_none()).cloned().collect();
        let roots: std::collections::BTreeSet<PathBuf> = paths.iter().map(|p| self.root(p)).collect();
        let mut found: BTreeMap<String, Vec<Json>> = paths.iter().filter_map(|p| Some((self.docs.get(p)?.uri.clone(), vec![]))).collect();
        for root in roots {
            let Some(src) = self.source(&root) else { continue };
            let (open, name) = (self.open.clone(), root.to_string_lossy().into_owned());
            let r = quiet(|| compile_open(&name, &src, open).err());
            let (files, errors) = match r {
                Some(None) => continue,
                Some(Some(x)) => x,
                // Un fallo del compilador no deja al editor sin ayuda.
                None => (vec![(name.clone(), src.clone())], vec![*Diag::new(0, 0, 0, "NX-E0003", "el comprobador ha fallado con este programa; es un fallo de Nexo")]),
            };
            for d in errors {
                let (file, text) = &files[d.file as usize];
                let Some(uri) = self.uri(file) else { continue };
                let place = Place { text: text.clone(), mark: self.docs.get(Path::new(file)).is_some_and(|d| d.mark) };
                let message = match &d.help { Some(h) => format!("{}\nayuda: {h}", d.msg), None => d.msg.clone() };
                found.entry(uri).or_default().push(obj([
                    ("range", place.range(d.start, d.end)), ("severity", 1.into()), ("code", d.code.into()), ("source", "nexo".into()), ("message", message.into()),
                    // El mismo diagnóstico que da `nexo check --json`.
                    ("data", Json::Raw(diag::json(&files, &d))),
                ]));
            }
        }
        for uri in std::mem::take(&mut self.shown) { found.entry(uri).or_default(); }
        for (uri, list) in found {
            if !list.is_empty() { self.shown.insert(uri.clone()); }
            let mut p = vec![("uri".to_owned(), Json::from(uri.as_str())), ("diagnostics".into(), list.into())];
            if let Some(d) = self.docs.values().find(|d| d.uri == uri) && d.version != Json::Null { p.push(("version".into(), d.version.clone())); }
            self.send(vec![("method", "textDocument/publishDiagnostics".into()), ("params", Json::Obj(p))]);
        }
    }
    /// La dirección de un archivo del programa. La de uno de la biblioteca es una copia para leer.
    fn uri(&self, name: &str) -> Option<String> {
        if let Some(n) = name.strip_prefix("std/").and_then(|n| n.strip_suffix(".n")) && let Some((_, text)) = crate::stdlib::MODULES.iter().find(|m| m.0 == n) {
            let path = library_dir()?.join(format!("{n}.n"));
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
                std::fs::create_dir_all(path.parent()?).ok()?;
                let _ = std::fs::remove_file(&path);
                std::fs::write(&path, text).ok()?;
            }
            return Some(uri_of(&path));
        }
        let path = Path::new(name);
        Some(self.docs.get(path).map_or_else(|| uri_of(path), |d| d.uri.clone()))
    }
}

/// Un documento y sus posiciones. Si empieza por la marca UTF-8, el editor la cuenta.
struct Place { text: String, mark: bool }
impl Place {
    fn offset(&self, line: u32, col: u32) -> u32 { Lines::new(&self.text).offset(line, if self.mark && line == 0 { col.saturating_sub(1) } else { col }) }
    fn range(&self, a: u32, b: u32) -> Json {
        let l = Lines::new(&self.text);
        if !self.mark { return l.range(a, b); }
        let p = |at| { let (y, x) = l.position(at); obj([("line", y.into()), ("character", (x + u32::from(y == 0)).into())]) };
        obj([("start", p(a)), ("end", p(b.max(a)))])
    }
}

/// Hace algo que no debería fallar. Si falla, `None`, y el servidor sigue.
fn quiet<X>(f: impl FnOnce() -> X) -> Option<X> { catch_unwind(AssertUnwindSafe(f)).ok() }

fn abilities() -> Json {
    obj([
        ("capabilities", obj([
            ("positionEncoding", "utf-16".into()),
            ("textDocumentSync", obj([("openClose", true.into()), ("change", 1.into()), ("save", true.into())])),
            ("hoverProvider", true.into()),
            ("definitionProvider", true.into()),
            ("completionProvider", obj([("triggerCharacters", vec![".".into(), "@".into()].into())])),
            ("documentFormattingProvider", true.into()),
        ])),
        ("serverInfo", obj([("name", "nexo".into()), ("version", env!("CARGO_PKG_VERSION").into())])),
    ])
}

/// Los trozos de `old` que hay que cambiar para que diga `new`, por líneas enteras.
pub fn edits(old: &str, new: &str, end: &str) -> Vec<(u32, u32, String)> {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let same = |x: &str, y: &str| x.strip_suffix('\n').map(|x| x.strip_suffix('\r').unwrap_or(x)) == y.strip_suffix('\n') && x.ends_with('\n') == y.ends_with('\n');
    let mut at = vec![0u32];
    for l in &a { at.push(at.last().unwrap() + l.len() as u32); }
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && same(a[i], b[j]) { (i, j) = (i + 1, j + 1); continue; }
        // La coincidencia más cercana por delante; si no hay cerca, se cambia hasta el final.
        let (mut di, mut dj) = (a.len() - i, b.len() - j);
        'near: for d in 1..200 {
            for x in 0..=d {
                let (p, q) = (i + x, j + d - x);
                // Una línea vacía o una llave coinciden en cualquier parte: no dicen nada.
                if p < a.len() && q < b.len() && same(a[p], b[q]) && a[p].trim().len() > 1 { (di, dj) = (x, d - x); break 'near; }
            }
        }
        out.push((at[i], at[i + di], b[j..j + dj].concat().replace('\n', end)));
        (i, j) = (i + di, j + dj);
    }
    out
}

// ---- Rutas ----

/// Dónde se copia la biblioteca para que el editor pueda abrirla.
fn library_dir() -> Option<PathBuf> {
    let set = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(windows) { set("LOCALAPPDATA") } else if cfg!(target_os = "macos") { set("HOME").map(|h| h.join("Library/Caches")) } else { set("XDG_CACHE_HOME").or_else(|| set("HOME").map(|h| h.join(".cache"))) };
    Some(base?.join("nexo-std").join(env!("CARGO_PKG_VERSION")))
}
/// El módulo de la biblioteca cuya copia es `path`.
fn library(path: &Path) -> Option<&'static str> {
    if path.parent()? != library_dir()? { return None; }
    let n = path.file_stem()?.to_str()?;
    crate::stdlib::MODULES.iter().map(|m| m.0).find(|m| *m == n)
}

/// La ruta de una dirección `file:`. Lo que no está en el disco se queda con su dirección.
fn path_of(uri: &str) -> PathBuf {
    let Some(rest) = uri.strip_prefix("file://") else { return uri.into() };
    let mut bytes = vec![];
    let mut i = 0;
    while i < rest.len() {
        let c = rest.as_bytes()[i];
        if c == b'%' && let Some(x) = rest.get(i + 1..i + 3).and_then(|s| u8::from_str_radix(s, 16).ok()) { bytes.push(x); i += 3; } else { bytes.push(c); i += 1; }
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if !cfg!(windows) { return text.into(); }
    let c: Vec<char> = text.chars().take(3).collect();
    if let ['/', d, ':'] = c[..] && d.is_ascii_alphabetic() { return format!("{}{}", d.to_ascii_uppercase(), text[2..].replace('/', "\\")).into(); }
    // `file://servidor/carpeta`
    if text.starts_with('/') { text.replace('/', "\\").into() } else { format!("\\\\{}", text.replace('/', "\\")).into() }
}
fn uri_of(path: &Path) -> String {
    let text = path.to_string_lossy();
    if text.starts_with("untitled:") { return text.into_owned(); }
    let text = if cfg!(windows) { text.replace('\\', "/") } else { text.into_owned() };
    let text = text.strip_prefix("//").map_or_else(|| if text.starts_with('/') { text.clone() } else { format!("/{text}") }, str::to_owned);
    let mut o = String::from("file://");
    for b in text.bytes() { if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) { o.push(b as char); } else { o.push_str(&format!("%{b:02X}")); } }
    o
}
