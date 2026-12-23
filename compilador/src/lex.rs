//! Analizador léxico: bytes UTF-8 a tokens con posición. Los saltos de línea no son
//! tokens; cada token recuerda si lo precede uno (`nl`).
use crate::diag::{Diag, R};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(String),
    /// Palabra reservada.
    Kw(&'static str),
    Int(i128),
    Float(f64),
    Str(Vec<Part>),
    Sym(&'static str),
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Hole(Vec<Token>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token { pub tok: Tok, pub start: u32, pub end: u32, pub nl: bool }

pub const KEYWORDS: &[&str] = &[
    "fn", "let", "var", "return", "if", "then", "else", "while", "true", "false", "with", "and", "or",
    "not", "match", "for", "break", "continue", "gen", "yield", "async", "await", "region", "struct",
    "enum", "type", "trait", "impl", "where", "dyn", "mod", "use", "pub", "extend", "extension",
    "comptime", "const", "self", "super", "package", "unsafe",
];

const SYMBOLS: &[&str] = &[
    "..<", "..=", "+=", "-=", "*=", "/=", "%=", "!=", "->", "=>", "==", "<=", ">=", "..", "(", ")", "{",
    "}", "[", "]", ",", ":", ";", "?", "+", "-", "<", ">", "=", "@", ".", "*", "/", "%",
];

pub fn lex(file: u32, src: &str) -> R<Vec<Token>> {
    let mut lx = Lexer { file, src, i: 0 };
    let mut out = vec![];
    loop {
        let t = lx.next(false)?;
        let end = t.tok == Tok::Eof;
        out.push(t);
        if end { return Ok(out); }
    }
}

struct Lexer<'a> { file: u32, src: &'a str, i: usize }

impl Lexer<'_> {
    fn err<X>(&self, a: usize, b: usize, m: impl Into<String>) -> R<X> {
        Err(Diag::new(self.file, a as u32, b as u32, "NX-E0001", m))
    }
    fn hole<X>(&self, a: usize, b: usize, m: &str) -> R<X> { Err(Diag::new(self.file, a as u32, b as u32, "NX-E1401", m)) }
    fn peek(&self) -> Option<char> { self.src[self.i..].chars().next() }

    fn next(&mut self, hole: bool) -> R<Token> {
        let mut nl = false;
        while let Some(c) = self.peek() {
            if c == '\n' || c == '\r' {
                if hole { return self.hole(self.i, self.i + 1, "un hueco `{…}` no puede ocupar varias líneas"); }
                nl = true;
                self.i += 1;
            } else if c.is_whitespace() {
                self.i += c.len_utf8();
            } else if self.src[self.i..].starts_with("//") {
                if hole { return self.hole(self.i, self.i + 2, "no se admite un comentario dentro de `{…}`"); }
                while let Some(c) = self.peek() {
                    if c == '\n' || c == '\r' { break; }
                    self.i += c.len_utf8();
                }
            } else { break; }
        }
        let start = self.i;
        let Some(c) = self.peek() else {
            return Ok(Token { tok: Tok::Eof, start: start as u32, end: start as u32, nl });
        };
        let b = self.src.as_bytes();
        let tok = if c.is_ascii_alphabetic() || c == '_' {
            while self.i < b.len() && (b[self.i].is_ascii_alphanumeric() || b[self.i] == b'_') { self.i += 1; }
            let w = &self.src[start..self.i];
            match KEYWORDS.iter().find(|k| **k == w) { Some(k) => Tok::Kw(k), None => Tok::Name(w.to_owned()) }
        } else if c.is_ascii_digit() {
            while self.i < b.len() && b[self.i].is_ascii_digit() { self.i += 1; }
            if self.i + 1 < b.len() && b[self.i] == b'.' && b[self.i + 1].is_ascii_digit() {
                self.i += 1;
                while self.i < b.len() && b[self.i].is_ascii_digit() { self.i += 1; }
                let v: f64 = self.src[start..self.i].parse().unwrap();
                if v.is_infinite() { return Err(Diag::new(self.file, start as u32, self.i as u32, "NX-E0107", "este número es demasiado grande para `F64`")); }
                Tok::Float(v)
            } else {
                match self.src[start..self.i].parse::<i128>() {
                    Ok(n) if n <= u64::MAX as i128 => Tok::Int(n),
                    _ => return self.err(start, self.i, "el número no cabe en ningún entero de Nexo"),
                }
            }
        } else if c == '"' {
            self.i += 1;
            Tok::Str(self.string(start)?)
        } else if let Some(s) = SYMBOLS.iter().find(|s| self.src[self.i..].starts_with(**s)) {
            self.i += s.len();
            Tok::Sym(s)
        } else {
            let hint = match c {
                '!' => "; para negar se usa `not`",
                '&' => "; la conjunción es `and`",
                '|' => "; la disyunción es `or`",
                '\'' => "; el texto va entre comillas dobles",
                _ => "",
            };
            return self.err(start, start + c.len_utf8(), format!("carácter no válido `{c}`{hint}"));
        };
        Ok(Token { tok, start: start as u32, end: self.i as u32, nl })
    }

    fn string(&mut self, open: usize) -> R<Vec<Part>> {
        let mut parts = vec![];
        let mut text = String::new();
        loop {
            let at = self.i;
            let Some(c) = self.peek() else { return self.err(open, self.i, "falta cerrar el texto con `\"`"); };
            self.i += c.len_utf8();
            match c {
                '\n' | '\r' => return self.err(open, at, "falta cerrar el texto con `\"` antes del salto de línea"),
                '"' => {
                    if !text.is_empty() || parts.is_empty() { parts.push(Part::Text(text)); }
                    return Ok(parts);
                }
                '\\' => {
                    let e = self.peek();
                    self.i += e.map_or(0, char::len_utf8);
                    text.push(match e {
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some('"') => '"',
                        Some('\\') => '\\',
                        _ => return self.err(at, self.i, "escape no válido; existen \\\" \\\\ \\n \\r \\t"),
                    });
                }
                '{' if self.peek() == Some('{') => { self.i += 1; text.push('{'); }
                '}' if self.peek() == Some('}') => { self.i += 1; text.push('}'); }
                '}' => return self.hole(at, at + 1, "una `}` literal se escribe `}}`"),
                '{' => {
                    if !text.is_empty() { parts.push(Part::Text(std::mem::take(&mut text))); }
                    let mut toks = vec![];
                    let mut depth = 0;
                    loop {
                        let t = self.next(true)?;
                        match &t.tok {
                            Tok::Eof => return self.hole(at, at + 1, "falta cerrar el hueco con `}`"),
                            Tok::Sym("{") => depth += 1,
                            Tok::Sym("}") if depth == 0 => {
                                if toks.is_empty() { return self.hole(at, self.i, "hueco vacío: escribe una expresión entre las llaves"); }
                                toks.push(Token { tok: Tok::Eof, start: t.start, end: t.start, nl: false });
                                break;
                            }
                            Tok::Sym("}") => depth -= 1,
                            _ => {}
                        }
                        toks.push(t);
                    }
                    parts.push(Part::Hole(toks));
                }
                c => text.push(c),
            }
        }
    }
}
