//! Errores de compilación.
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub struct Diag { pub file: u32, pub start: u32, pub end: u32, pub code: &'static str, pub msg: String, pub help: Option<String> }

pub type R<X> = Result<X, Box<Diag>>;

impl Diag {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(file: u32, start: u32, end: u32, code: &'static str, msg: impl Into<String>) -> Box<Self> {
        Box::new(Self { file, start, end, code, msg: msg.into(), help: None })
    }
    pub fn help(mut self: Box<Self>, h: impl Into<String>) -> Box<Self> { self.help = Some(h.into()); self }
}

/// Línea y columna (desde 1; la columna cuenta caracteres) y el texto de la línea.
pub fn position(src: &str, at: u32) -> (usize, usize, &str) {
    let at = (at as usize).min(src.len());
    let from = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let to = src[at..].find('\n').map_or(src.len(), |i| at + i);
    (src[..at].matches('\n').count() + 1, src[from..at].chars().count() + 1, src[from..to].trim_end_matches('\r'))
}

pub fn render(files: &[(String, String)], d: &Diag) -> String {
    let (name, src) = &files[d.file as usize];
    let (line, col, text) = position(src, d.start);
    let len = src.get(d.start as usize..(d.end as usize).min(src.len())).map_or(1, |s| s.split('\n').next().unwrap().chars().count()).max(1);
    let mut o = format!("error[{}]: {}\n  --> {name}:{line}:{col}\n", d.code, d.msg);
    let n = line.to_string();
    let pad = " ".repeat(n.len());
    let lead: String = text.chars().take(col - 1).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
    let _ = write!(o, "{pad} |\n{n} | {text}\n{pad} | {lead}{}\n", "^".repeat(len));
    if let Some(h) = &d.help { let _ = writeln!(o, "{pad} = ayuda: {h}"); }
    o
}

pub fn json(files: &[(String, String)], d: &Diag) -> String {
    let (name, src) = &files[d.file as usize];
    let (line, col, _) = position(src, d.start);
    format!(
        "{{\"code\":{},\"message\":{},\"help\":{},\"file\":{},\"line\":{line},\"column\":{col},\"start\":{},\"end\":{}}}",
        quote(d.code), quote(&d.msg), d.help.as_ref().map_or("null".into(), |h| quote(h)), quote(name), d.start, d.end
    )
}

/// Una lista JSON con todos los errores.
pub fn json_list(files: &[(String, String)], list: &[Diag]) -> String { format!("[{}]", list.iter().map(|d| json(files, d)).collect::<Vec<_>>().join(",")) }
/// Cuenta los errores de un programa, como todas las órdenes: en JSON por la salida, o para leer por
/// la de errores. Devuelve el código con que se acaba.
pub fn report((files, errors): &(Vec<(String, String)>, Vec<Diag>), as_json: bool) -> u8 {
    if as_json { println!("{}", json_list(files, errors)); } else {
        for d in errors { eprintln!("{}", render(files, d)); }
        eprintln!("{}", if errors.len() == 1 { "1 error".into() } else { format!("{} errores", errors.len()) });
    }
    1
}

pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if c < ' ' => { let _ = write!(o, "\\u{:04x}", c as u32); }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// El nombre de `all` que más se parece a `n`: solo cambian mayúsculas, o una o dos letras.
pub fn near<'a>(n: &str, all: &'a [String]) -> Option<&'a String> {
    let low = n.to_lowercase();
    let most = if n.len() < 4 { 0 } else if n.len() < 7 { 1 } else { 2 };
    all.iter().map(|a| (distance(&low, &a.to_lowercase()), a)).filter(|(d, _)| *d <= most).min_by_key(|(d, _)| *d).map(|(_, a)| a)
}
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = if x == *y { diagonal } else { 1 + diagonal.min(row[j]).min(row[j + 1]) };
            diagonal = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}
/// Dice el nombre que se quería escribir o, si no se adivina, cuáles hay.
pub fn offer(d: Box<Diag>, n: &str, all: &[String]) -> Box<Diag> {
    if d.help.is_some() || all.is_empty() { return d; }
    match near(n, all) { Some(k) => d.help(format!("¿querías decir `{k}`?")), None => d.help(format!("tiene: {}", all.join(", "))) }
}
