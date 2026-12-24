//! La parte de TOML que usan `nexo.toml` y `nexo.lock`: tablas, textos, números, `true`/`false`,
//! listas y tablas en una línea. Lo demás se rechaza diciendo qué es.
use crate::ast::{Ident, Span};
use crate::diag::{Diag, R};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Text(String), Int(i64), Bool(bool), List(Vec<Value>), Table(Vec<(Ident, Value)>) }
#[derive(Clone, Debug)]
pub struct Value { pub kind: Kind, pub span: Span }
impl PartialEq for Value { fn eq(&self, o: &Self) -> bool { self.kind == o.kind } }
impl PartialEq for Ident { fn eq(&self, o: &Self) -> bool { self.name == o.name } }

/// `[nombre.de.tabla]` o `[[nombre]]`, y lo que lleva debajo. La primera no tiene nombre.
#[derive(Clone, Debug)]
pub struct Table { pub name: Vec<Ident>, pub many: bool, pub span: Span, pub entries: Vec<(Ident, Value)> }

pub fn parse(src: &str) -> R<Vec<Table>> {
    let mut p = Parser { src, i: 0 };
    let mut out = vec![Table { name: vec![], many: false, span: Span::default(), entries: vec![] }];
    loop {
        p.blank(true);
        let start = p.i;
        let Some(c) = p.peek() else { return Ok(out) };
        if c == '[' {
            p.i += 1;
            let many = p.eat('[');
            let mut name = vec![];
            loop {
                p.blank(false);
                name.push(p.key()?);
                p.blank(false);
                if !p.eat('.') { break; }
            }
            if !p.eat(']') || many && !p.eat(']') { return p.fail(p.i, "falta `]`"); }
            let span = p.span(start);
            if !many && let Some(k) = out.iter().find(|t| t.name == name) && !k.name.is_empty() {
                return Err(p.at(span, format!("la tabla `{}` ya está escrita antes", src[span.start as usize..span.end as usize].trim_matches(['[', ']']))));
            }
            out.push(Table { name, many, span, entries: vec![] });
        } else {
            let e = p.entry()?;
            let t = out.last_mut().unwrap();
            p.once(&t.entries, &e.0)?;
            t.entries.push(e);
        }
        p.blank(false);
        if !matches!(p.peek(), None | Some('\n')) { return p.fail(p.i, "sobra esto: cada cosa va en su línea"); }
    }
}

struct Parser<'a> { src: &'a str, i: usize }
impl Parser<'_> {
    fn peek(&self) -> Option<char> { self.src[self.i..].chars().next() }
    fn eat(&mut self, c: char) -> bool { let yes = self.peek() == Some(c); if yes { self.i += c.len_utf8(); } yes }
    fn span(&self, start: usize) -> Span { Span { start: start as u32, end: self.i as u32 } }
    fn at(&self, s: Span, msg: impl Into<String>) -> Box<Diag> { Diag::new(0, s.start, s.end, "NX-E0002", msg) }
    fn fail<X>(&self, start: usize, msg: impl Into<String>) -> R<X> {
        let end = self.src[start..].chars().next().map_or(start, |c| start + if c == '\n' { 0 } else { c.len_utf8() });
        Err(self.at(Span { start: start as u32, end: end as u32 }, msg))
    }
    /// Espacios y comentarios; con `lines`, también los saltos de línea.
    fn blank(&mut self, lines: bool) {
        while let Some(c) = self.peek() {
            match c {
                ' ' | '\t' | '\r' => self.i += 1,
                '\n' if lines => self.i += 1,
                '#' => self.i += self.src[self.i..].find('\n').unwrap_or(self.src.len() - self.i),
                _ => break,
            }
        }
    }
    fn once(&self, all: &[(Ident, Value)], n: &Ident) -> R<()> {
        if all.iter().any(|x| x.0.name == n.name) { return Err(self.at(n.span, format!("`{}` está dos veces", n.name))); }
        Ok(())
    }
    fn entry(&mut self) -> R<(Ident, Value)> {
        let k = self.key()?;
        self.blank(false);
        if self.peek() == Some('.') { return self.fail(self.i, "los nombres con punto no están admitidos").map_err(|e| e.help(format!("escribe una tabla: `{} = {{ … }}`", k.name))); }
        if !self.eat('=') { return self.fail(self.i, format!("falta `=` detrás de `{}`", k.name)); }
        self.blank(false);
        Ok((k, self.value()?))
    }
    fn word(&mut self) -> &str {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) { self.i += 1; }
        &self.src[start..self.i]
    }
    fn key(&mut self) -> R<Ident> {
        let start = self.i;
        let name = if matches!(self.peek(), Some('"' | '\'')) { self.text()? } else { self.word().to_owned() };
        if name.is_empty() { return self.fail(start, "aquí va un nombre"); }
        Ok(Ident { name, span: self.span(start) })
    }
    fn text(&mut self) -> R<String> {
        let start = self.i;
        let quote = self.peek().unwrap();
        self.i += 1;
        let mut out = String::new();
        if self.src[self.i..].starts_with([quote; 2]) { return self.fail(start, "los textos de varias líneas no están admitidos"); }
        loop {
            let Some(c) = self.peek().filter(|c| *c != '\n') else { return self.fail(start, "falta cerrar las comillas") };
            self.i += c.len_utf8();
            match c {
                c if c == quote => return Ok(out),
                '\\' if quote == '"' => {
                    let e = self.peek();
                    self.i += e.map_or(0, char::len_utf8);
                    out.push(match e {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('t') => '\t',
                        _ => return Err(self.at(Span { start: (self.i - 1 - e.map_or(0, char::len_utf8)) as u32, end: self.i as u32 }, "esa barra no se entiende").help("en una ruta usa `/`, que también vale en Windows")),
                    });
                }
                c => out.push(c),
            }
        }
    }
    fn value(&mut self) -> R<Value> {
        let start = self.i;
        let kind = match self.peek() {
            Some('"' | '\'') => Kind::Text(self.text()?),
            Some('[') => {
                self.i += 1;
                let mut list = vec![];
                loop {
                    self.blank(true);
                    if self.eat(']') { break; }
                    list.push(self.value()?);
                    self.blank(true);
                    if !self.eat(',') { if !self.eat(']') { return self.fail(self.i, "falta `,` o `]`"); } break; }
                }
                Kind::List(list)
            }
            Some('{') => {
                self.i += 1;
                let mut list: Vec<(Ident, Value)> = vec![];
                self.blank(false);
                if !self.eat('}') {
                    loop {
                        self.blank(false);
                        let e = self.entry()?;
                        self.once(&list, &e.0)?;
                        list.push(e);
                        self.blank(false);
                        if !self.eat(',') { if !self.eat('}') { return self.fail(self.i, "falta `,` o `}`"); } break; }
                    }
                }
                Kind::Table(list)
            }
            _ => {
                let w = self.word().to_owned();
                match w.as_str() {
                    "true" => Kind::Bool(true),
                    "false" => Kind::Bool(false),
                    w => match w.parse() {
                        Ok(n) => Kind::Int(n),
                        Err(_) if w.is_empty() => return self.fail(start, "falta el valor"),
                        Err(_) => return Err(self.at(self.span(start), format!("`{w}` no es un valor")).help(format!("un texto va entre comillas: \"{w}\""))),
                    },
                }
            }
        };
        Ok(Value { kind, span: self.span(start) })
    }
}

/// Un texto como se escribe en TOML.
pub fn quote(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_nexo_writes() {
        let t = parse("# a\r\nformat = 1\r\n[package] # b\nname = \"a#b\"\nroot = 'x\\y'\n[dependencies]\n\"g\" = { path = \"../g\", ok = true }\n[[package]]\nl = [\n \"a\", # c\n 'b',\n]\n[[package]]\n").unwrap();
        assert_eq!(t.len(), 5);
        assert_eq!(t[0].entries[0].1.kind, Kind::Int(1));
        assert_eq!(t[1].entries[0].1.kind, Kind::Text("a#b".into()));
        assert_eq!(t[1].entries[1].1.kind, Kind::Text("x\\y".into()));
        assert!(matches!(&t[2].entries[0].1.kind, Kind::Table(x) if x.len() == 2 && x[1].1.kind == Kind::Bool(true)));
        assert!(matches!(&t[3].entries[0].1.kind, Kind::List(x) if x.len() == 2) && t[3].many);
    }

    #[test]
    fn mistakes_have_a_place() {
        for (src, part, msg) in [
            ("a = 1\na = 2", "a", "dos veces"), ("a = x", "x", "no es un valor"), ("a", "", "falta `=`"), ("a = \"x", "\"", "comillas"),
            ("a = 1 b", "b", "sobra"), ("[a]\n[a]", "[a]", "ya está"), ("a = \"..\\geo\"", "\\g", "barra"), ("a = ", "", "falta el valor"),
            ("a = [1 2]", "2", "falta `,`"), ("a.b = 1", ".", "punto"), ("[a", "", "falta `]`"), ("= 1", "=", "un nombre"), ("á = 1", "á", "un nombre"),
        ] {
            let e = parse(src).unwrap_err();
            assert!(e.msg.contains(msg), "{src}: {}", e.msg);
            assert_eq!(&src[e.start as usize..e.end as usize], part, "{src}");
        }
    }
}
