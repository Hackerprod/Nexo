//! Analizador léxico: bytes UTF-8 a tokens con posición. Los saltos de línea no son
//! tokens; cada token recuerda si lo precede uno (`nl`).
use crate::diag::{Diag, R};

/// Cómo se escriben las operaciones que en otros lenguajes son `&`, `|`, `<<`…
pub const BITS: &str = "las operaciones de bits son métodos de los enteros sin signo: `a.BitAnd(b)`, `a.BitOr(b)`, `a.ShiftLeft(3)`";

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

pub fn lex(file: u32, src: &str) -> R<Vec<Token>> { lex_all(file, src).map_err(|mut e| Box::new(e.swap_remove(0))) }

/// Como `lex`, con todos los errores: detrás de uno se sigue por el carácter siguiente, o por la línea
/// siguiente si es un texto sin cerrar.
pub fn lex_all(file: u32, src: &str) -> Result<Vec<Token>, Vec<Diag>> {
    let mut lx = Lexer { file, src, i: 0 };
    let (mut out, mut bad) = (vec![], vec![]);
    loop {
        match lx.next(false) {
            Ok(t) => {
                let end = t.tok == Tok::Eof;
                out.push(t);
                if end { return if bad.is_empty() { Ok(out) } else { Err(bad) }; }
            }
            Err(e) => {
                lx.i = if src[e.start as usize..].starts_with('"') || e.code == "NX-E1401" { src[e.start as usize..].find('\n').map_or(src.len(), |n| e.start as usize + n) } else { (e.end as usize).max(lx.i) };
                bad.push(*e);
            }
        }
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
            let digits = |from: usize| b[from..].iter().take_while(|x| x.is_ascii_digit()).count();
            let whole = self.i;
            if b.get(self.i) == Some(&b'.') && digits(self.i + 1) > 0 { self.i += 1 + digits(self.i + 1); }
            // `e` y detrás una cifra, o un signo y una cifra.
            if matches!(b.get(self.i), Some(b'e' | b'E')) {
                let power = self.i + 1 + usize::from(matches!(b.get(self.i + 1), Some(b'+' | b'-')));
                if power < b.len() && digits(power) > 0 { self.i = power + digits(power); }
            }
            // `1_000`, `0xFF`, `5u8` y `1e`. Una palabra del lenguaje pegada, como en `1then`, sí vale.
            let from = self.i;
            let to = from + b[from..].iter().take_while(|x| x.is_ascii_alphanumeric() || **x == b'_').count();
            if to > from && !KEYWORDS.contains(&&self.src[from..to]) {
                self.i = to;
                return self.err(start, to, format!("`{}` no es un número", &self.src[start..to])).map_err(|d| d.help("un número lleva solo cifras y, si es decimal, un punto o un exponente, como `1.5` y `1e-6`: sin `_`, `0x` ni tipo detrás. Para darle un tipo: `U8(5)`"));
            }
            if self.i > whole {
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
            // `&&`, `||` y `'a'` son un solo error.
            let rest = &self.src[start + c.len_utf8()..];
            let mut end = start + c.len_utf8() + if matches!(c, '&' | '|') && rest.starts_with(c) { 1 } else { 0 };
            if c == '\'' && let Some(n) = rest.char_indices().skip(1).take(2).find(|x| x.1 == '\'').map(|x| x.0) { end += n + 1; }
            // `|x| …`, donde empieza un valor, es una función sin nombre de otros lenguajes.
            let value = self.src[..start].trim_end();
            if c == '|' && (value.ends_with(['(', ',', '=', '[', '{', ';']) || ["edit", "move", "view", "return"].iter().any(|k| value.ends_with(k))) {
                if end - start == 1 { end += rest.find(['|', '\n']).map_or(0, |n| if rest[n..].starts_with('|') { n + 1 } else { 0 }); }
                return Err(Diag::new(self.file, start as u32, end as u32, "NX-E0001", "una función sin nombre no se escribe con `|`").help("se escribe `fn(x: view I64) -> I64 { return x + 1; }`; si cambia algo de fuera, lo dice delante: `fn [edit total](x: view I64) { … }`"));
            }
            let hint = match c {
                '!' => "; para negar se usa `not`",
                '&' => "; la conjunción es `and`",
                '|' => "; la disyunción es `or`",
                '\'' => "; el texto va entre comillas dobles",
                _ => "",
            };
            let help = match c {
                '&' | '|' if end - start == 1 => Some(BITS),
                '^' | '~' => Some("las operaciones de bits son métodos de los enteros sin signo: `a.BitXor(b)`, `a.BitNot()`. Una potencia es `math.Pow(a, b)`"),
                '\'' => Some("una letra también es un texto: `\"a\"`. `texto.Graphemes()` da así cada una"),
                '#' => Some("un comentario empieza por `//`"),
                c if c.is_alphabetic() => Some("los nombres llevan letras sin acento, números y `_`"),
                _ => None,
            };
            let e = Diag::new(self.file, start as u32, end as u32, "NX-E0001", format!("carácter no válido `{c}`{hint}"));
            return Err(if let Some(h) = help { e.help(h) } else { e });
        };
        Ok(Token { tok, start: start as u32, end: self.i as u32, nl })
    }

    fn string(&mut self, open: usize) -> R<Vec<Part>> {
        if self.src[open..].starts_with("\"\"\"") {
            return self.err(open, open + 3, "un texto ocupa una sola línea: no existe `\"\"\"`").map_err(|d| d.help("escribe `\\n` donde cambie de línea, o une las líneas con `text.Join([\"una\", \"dos\"], \"\\n\")`"));
        }
        let mut parts = vec![];
        let mut text = String::new();
        loop {
            let at = self.i;
            let Some(c) = self.peek() else { return self.err(open, self.i, "falta cerrar el texto con `\"`"); };
            self.i += c.len_utf8();
            match c {
                '\n' | '\r' => return self.err(open, at, "falta cerrar el texto con `\"` antes del salto de línea").map_err(|d| d.help("un texto ocupa una sola línea; el cambio de línea se escribe `\\n`")),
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
                        // Si la `{` era una llave normal, la comilla que cierra el texto parece abrir otro, y el error
                        // saldría más adelante, donde no es.
                        let quote = self.src[self.i..].trim_start_matches([' ', '\t']).starts_with('"');
                        let ends = toks.last().is_some_and(|t: &Token| matches!(t.tok, Tok::Name(_) | Tok::Int(_) | Tok::Float(_) | Tok::Str(_) | Tok::Sym(")" | "]" | ";")));
                        let t = match self.next(true) {
                            r if quote && (ends || matches!(&r, Err(e) if e.msg.starts_with("falta cerrar el texto"))) => return self.hole(at, at + 1, "esta `{` abre un hueco y no se cierra").map_err(|d| d.help("una llave normal se escribe `{{`, y la de cierre, `}}`")),
                            t => t?,
                        };
                        match &t.tok {
                            Tok::Eof => return self.hole(at, at + 1, "falta cerrar el hueco con `}`"),
                            Tok::Sym("{") => depth += 1,
                            Tok::Sym("}") if depth == 0 => {
                                if toks.is_empty() { return self.hole(at, self.i, "hueco vacío: escribe una expresión entre las llaves").map_err(|d| d.help("si eran llaves normales: `{{}}`")); }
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
