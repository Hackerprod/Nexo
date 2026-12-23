//! `nexo fmt`: la forma única de escribir un programa (F0-D15 §5).
//!
//! No imprime el árbol: recorre los tokens del texto con las marcas que deja el analizador
//! (`parse::Mark`), así que nombres, literales, paréntesis y comentarios son los escritos. Solo
//! elige los espacios, pone o quita `;` y `,` donde no cambian nada, y abrevia una rama que
//! únicamente entrega un valor. Antes de darlo por bueno vuelve a leer lo que ha escrito.
use crate::ast::Decl;
use crate::diag::Diag;
use crate::lex::{self, Tok, Token};
use crate::parse::{self, Mark};
use std::collections::HashMap;

pub struct Formatted { pub text: String, pub ast: Vec<Decl> }

pub enum Fail {
    /// El mismo error que daría `check`.
    Syntax(Box<Diag>),
    /// Lo escrito no decía lo mismo que lo leído: un fallo del formateador.
    Changed,
}
impl From<Box<Diag>> for Fail { fn from(d: Box<Diag>) -> Self { Self::Syntax(d) } }

/// `src` va sin marca UTF-8 inicial.
pub fn format(file: u32, src: &str) -> Result<Formatted, Fail> {
    let toks = lex::lex(file, src)?;
    let (ast, marks) = parse::parse_marked(file, toks.clone())?;
    let sheet = Sheet::new(src, toks, marks);
    let text = print(&sheet.out, &sheet.rest);
    if same(file, &sheet, &ast, &text) { Ok(Formatted { text, ast }) } else { Err(Fail::Changed) }
}

#[derive(Clone, Debug, PartialEq)]
struct Comment<'a> { text: &'a str, trailing: bool, blank: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Word, BlockOpen, BlockClose, Open, Close, Sep,
    /// Pegado a los dos lados: `.`, `..<`, `..=`.
    Tight,
    /// Pegado a lo anterior: `:`, `?`.
    After,
    /// Pegado a lo siguiente: `@`, `-` de signo.
    Before,
}

/// Un token de la salida.
struct Out<'a> {
    text: &'a str,
    role: Role,
    /// Apertura pegada a lo anterior.
    attach: bool,
    /// Llave del cuerpo de una sentencia o declaración.
    own: bool,
    /// Empieza línea.
    start: bool,
    /// Declaración de módulo: si va sin cuerpo.
    decl: Option<bool>,
    /// Había una línea vacía justo delante.
    blank: bool,
    comments: Vec<Comment<'a>>,
}

struct Sheet<'a> { out: Vec<Out<'a>>, rest: Vec<Comment<'a>>, all: Vec<&'a str> }

/// Los comentarios que hay entre dos tokens, y si hay una línea vacía al final.
fn gap(text: &str, first: bool) -> (Vec<Comment<'_>>, bool) {
    let (mut out, mut lines, mut i) = (vec![], 0, 0);
    while let Some(c) = text[i..].chars().next() {
        if c == '/' {
            let end = text[i..].find(['\n', '\r']).map_or(text.len(), |n| i + n);
            out.push(Comment { text: text[i..end].trim_end(), trailing: lines == 0 && !first, blank: lines > 1 });
            (i, lines) = (end, 0);
            continue;
        }
        i += if text[i..].starts_with("\r\n") { 2 } else { c.len_utf8() };
        if c == '\n' || c == '\r' { lines += 1; }
    }
    (out, lines > 1)
}

impl<'a> Sheet<'a> {
    fn new(src: &'a str, toks: Vec<Token>, marks: Vec<(u32, Mark)>) -> Self {
        let mut at: HashMap<u32, Vec<Mark>> = HashMap::new();
        for (p, m) in marks { at.entry(p).or_default().push(m); }
        let has = |p: u32, m: Mark| at.get(&p).is_some_and(|v| v.contains(&m));
        // `>=` que cierra tipos son dos tokens.
        let mut list = vec![];
        for t in &toks {
            if t.tok == Tok::Sym(">=") && has(t.start, Mark::Angle) {
                list.push((t.start, t.start + 1, false));
                list.push((t.start + 1, t.end, false));
            } else { list.push((t.start, t.end, t.tok == Tok::Eof)); }
        }
        let index: HashMap<u32, usize> = list.iter().enumerate().map(|(i, t)| (t.0, i)).collect();
        // El hueco que hay delante de cada token.
        let mut gaps: Vec<_> = list.iter().enumerate().map(|(i, t)| {
            let from = if i == 0 { 0 } else { list[i - 1].1 };
            gap(&src[from as usize..t.0 as usize], i == 0)
        }).collect();
        let all = gaps.iter().flat_map(|g| g.0.iter().map(|c| c.text)).collect();

        // Ramas que se abrevian: qué se escribe en lugar de cada token (`""`, nada).
        let mut instead: HashMap<usize, &'a str> = HashMap::new();
        let mut ended: Vec<u32> = vec![];
        for (&p, ms) in &at {
            for m in ms {
                let Mark::Simple { close, end, group } = *m else { continue };
                let (a, b) = (index[&p], index[&close]);
                if gaps[a..=b].iter().any(|g| !g.0.is_empty()) { continue; }
                ended.push(end);
                instead.insert(a, if group { "(" } else { "" });
                instead.insert(b, if group { ")" } else { "" });
                instead.insert(a + 1, "");
                instead.insert(a + 2, "");
                for i in (a..b).rev() {
                    if list[i].0 < end { break; }
                    instead.insert(i, "");
                }
            }
        }

        let mut out: Vec<Out> = vec![];
        let mut open: Vec<(Role, bool)> = vec![];
        let mut waiting: Vec<Comment> = vec![];
        for (i, &(start, end, eof)) in list.iter().enumerate() {
            let (comments, blank) = std::mem::take(&mut gaps[i]);
            waiting.extend(comments);
            if eof { break; }
            let written = &src[start as usize..end as usize];
            let text = match instead.get(&i) {
                Some(s) => s,
                None if has(start, Mark::Drop) => "",
                None if has(start, Mark::Semi) => ";",
                None => written,
            };
            // El final de una sentencia sigue contando aunque su último token se quite.
            let extra = if has(end, Mark::End) && !ended.contains(&end) { ";" } else if has(end, Mark::Comma) { "," } else { "" };
            let extra = Out { text: extra, role: Role::Sep, attach: false, own: false, start: false, decl: None, blank: false, comments: vec![] };
            if text.is_empty() {
                if !extra.text.is_empty() { out.push(extra); }
                continue;
            }
            let (attach, angle) = (has(start, Mark::Attach), has(start, Mark::Angle));
            let mut own = has(start, Mark::Block(true));
            let role = match text {
                "{" if own || has(start, Mark::Block(false)) => { open.push((Role::BlockClose, own)); Role::BlockOpen }
                "{" | "(" | "[" => { open.push((Role::Close, false)); Role::Open }
                "}" | ")" | "]" => { let role; (role, own) = open.pop().unwrap(); role }
                "<" if angle => Role::Open,
                ">" if angle => Role::Close,
                "," | ";" => Role::Sep,
                "." | "..<" | "..=" => Role::Tight,
                ":" | "?" => Role::After,
                "@" => Role::Before,
                "-" if has(start, Mark::Unary) => Role::Before,
                _ => Role::Word,
            };
            let decl = at.get(&start).and_then(|v| v.iter().find_map(|m| if let Mark::Decl(b) = m { Some(*b) } else { None }));
            // Un separador nunca se aparta de lo que cierra: los comentarios van detrás.
            let comments = if role == Role::Sep { vec![] } else { std::mem::take(&mut waiting) };
            out.push(Out { text, role, attach: attach || angle, own, start: decl.is_some() || has(start, Mark::Start), decl, blank, comments });
            if !extra.text.is_empty() { out.push(extra); }
        }
        // Solo puede compartir línea con el código el primer comentario de cada hueco.
        for v in out.iter_mut().map(|o| &mut o.comments).chain([&mut waiting]) {
            for c in v.iter_mut().skip(1) { c.trailing = false; }
        }
        // Entre dos declaraciones hay una línea vacía, salvo que las dos ocupen una sola línea.
        let mut before = None;
        for o in &mut out {
            let Some(bare) = o.decl else { continue };
            if before.is_some_and(|b: bool| !(b && bare)) {
                let own = o.comments.iter().position(|c| !c.trailing);
                if !o.blank && !o.comments.iter().any(|c| !c.trailing && c.blank) {
                    match own { Some(i) => o.comments[i].blank = true, None => o.blank = true }
                }
            }
            before = Some(bare);
        }
        Sheet { out, rest: waiting, all }
    }
}

/// Dónde estamos: un bloque o una lista entre paréntesis.
struct Frame {
    indent: usize,
    /// La línea sigue a otra que cortó un comentario.
    more: bool,
    /// Sus elementos van en líneas propias, porque dentro hay un comentario.
    split: bool,
}

struct Page { text: String, frames: Vec<Frame> }

impl Page {
    fn fresh(&self) -> bool { self.text.is_empty() || self.text.ends_with('\n') }
    fn line(&mut self) { if !self.fresh() { self.text.push('\n'); } }
    fn blank(&mut self) { self.line(); if !self.text.is_empty() { self.text.push('\n'); } }
    fn comment(&mut self, c: &Comment, indent: usize, first: bool) {
        if c.trailing && !self.fresh() { self.text.push(' '); } else {
            self.line();
            if c.blank && !first { self.blank(); }
            self.text.push_str(&"    ".repeat(indent));
        }
        self.text.push_str(c.text);
        self.text.push('\n');
    }
}

fn print(out: &[Out], rest: &[Comment]) -> String {
    // Qué listas se parten: las que llevan un comentario directamente dentro.
    let (mut split, mut stack) = (vec![false; out.len()], vec![]);
    for (i, o) in out.iter().enumerate() {
        if !o.comments.is_empty() && let Some(&a) = stack.last() { split[a] = true; }
        match o.role {
            Role::BlockOpen | Role::Open => stack.push(i),
            Role::BlockClose | Role::Close => { stack.pop(); }
            _ => {}
        }
    }
    let mut p = Page { text: String::new(), frames: vec![Frame { indent: 0, more: false, split: false }] };
    for (i, o) in out.iter().enumerate() {
        let prev = i.checked_sub(1).map(|i| &out[i]);
        let after = |r: Role| prev.is_some_and(|p| p.role == r);
        let closes = matches!(o.role, Role::Close | Role::BlockClose);
        // Un comentario a mitad de algo deja el resto en otra línea, con más sangría.
        let hangs = !(o.own || o.text == "else" && prev.is_some_and(|p| p.own));
        let top = p.frames.last_mut().unwrap();
        if o.start || closes || after(Role::BlockOpen) { top.more = false; } else if !o.comments.is_empty() {
            top.more = hangs && !(top.split && (after(Role::Open) || prev.is_some_and(|p| p.text == ",")));
        }
        let indent = top.indent + top.more as usize;
        let opened = after(Role::BlockOpen) || (top.split && after(Role::Open));
        for (k, c) in o.comments.iter().enumerate() { p.comment(c, indent, opened && k == 0); }
        if closes {
            let f = p.frames.pop().unwrap();
            if (o.role == Role::BlockClose && !after(Role::BlockOpen)) || f.split { p.line(); }
        } else if o.start {
            p.line();
            if o.blank && (!opened || !o.comments.is_empty()) { p.blank(); }
        } else if opened { p.line(); }
        let f = p.frames.last_mut().unwrap();
        if o.own { f.more = false; }
        let (indent, more) = (f.indent, f.more);
        if p.fresh() { p.text.push_str(&"    ".repeat(indent + more as usize)); } else if prev.is_some_and(|prev| space(prev, o)) { p.text.push(' '); }
        p.text.push_str(o.text);
        if matches!(o.role, Role::BlockOpen | Role::Open) {
            let inside = (o.role == Role::BlockOpen || split[i]) as usize;
            p.frames.push(Frame { indent: indent + more as usize + inside, more: false, split: split[i] && o.role == Role::Open });
        }
    }
    for c in rest { p.comment(c, 0, false); }
    p.line();
    p.text
}

fn space(a: &Out, b: &Out) -> bool {
    if matches!(a.role, Role::Open | Role::Tight | Role::Before) { return false; }
    match b.role {
        Role::Sep | Role::Tight | Role::After | Role::Close => false,
        Role::BlockClose => a.role != Role::BlockOpen,
        Role::Open => !b.attach,
        _ => true,
    }
}

/// Lo escrito dice lo mismo que lo leído: mismo árbol, mismos tokens salvo separadores y las
/// llaves de una rama abreviada, y mismos comentarios.
fn same(file: u32, sheet: &Sheet, ast: &[Decl], text: &str) -> bool {
    let Ok(toks) = lex::lex(file, text) else { return false };
    let Ok((again, marks)) = parse::parse_marked(file, toks.clone()) else { if std::env::var("NEXO_FMT_DBG").is_ok() { eprintln!("NOPARSE\n{text}"); } return false };
    let new = Sheet::new(text, toks, marks);
    let words = |s: &Sheet| s.out.iter().map(|o| o.text.to_owned()).collect::<Vec<_>>();
    if std::env::var("NEXO_FMT_DBG").is_ok() { eprintln!("{} {} {} {}\n{text}\n----{}", new.all == sheet.all, words(&new) == words(sheet), bare(&again) == bare(ast), print(&new.out, &new.rest) == text, print(&new.out, &new.rest)); }
    new.all == sheet.all && words(&new) == words(sheet) && bare(&again) == bare(ast) && print(&new.out, &new.rest) == text
}

/// El árbol sin posiciones.
pub fn bare(ast: &[Decl]) -> String {
    let full = format!("{ast:?}");
    let mut parts = full.split("Span { start: ");
    let mut out = parts.next().unwrap().to_owned();
    for p in parts { out.push_str(p.split_once('}').map_or(p, |x| x.1)); }
    out
}
