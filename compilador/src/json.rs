//! JSON para hablar con un editor.
use crate::diag::quote;

#[derive(Clone, Debug, PartialEq)]
pub enum Json { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>), /** Ya escrito. */ Raw(String) }
use Json::*;

const NULL: Json = Null;

impl Json {
    /// `Null` si no está.
    pub fn get(&self, k: &str) -> &Json { match self { Obj(v) => v.iter().rev().find(|x| x.0 == k).map_or(&NULL, |x| &x.1), _ => &NULL } }
    /// Varios `get` seguidos: `a.b.c`.
    pub fn at(&self, path: &str) -> &Json { path.split('.').fold(self, |j, k| j.get(k)) }
    pub fn str(&self) -> Option<&str> { if let Str(s) = self { Some(s) } else { None } }
    pub fn num(&self) -> Option<u32> { if let Num(n) = self && *n >= 0.0 && *n <= f64::from(u32::MAX) { Some(*n as u32) } else { None } }
    pub fn items(&self) -> &[Json] { if let Arr(v) = self { v } else { &[] } }
}
impl From<&str> for Json { fn from(s: &str) -> Self { Str(s.into()) } }
impl From<String> for Json { fn from(s: String) -> Self { Str(s) } }
impl From<bool> for Json { fn from(b: bool) -> Self { Bool(b) } }
impl From<u32> for Json { fn from(n: u32) -> Self { Num(n.into()) } }
impl From<Vec<Json>> for Json { fn from(v: Vec<Json>) -> Self { Arr(v) } }
pub fn obj<const N: usize>(v: [(&str, Json); N]) -> Json { Obj(v.into_iter().map(|(k, x)| (k.to_owned(), x)).collect()) }

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Null => f.write_str("null"),
            Bool(b) => write!(f, "{b}"),
            Num(n) => write!(f, "{n}"),
            Str(s) => f.write_str(&quote(s)),
            Raw(s) => f.write_str(s),
            Arr(v) => {
                f.write_str("[")?;
                for (i, x) in v.iter().enumerate() { if i > 0 { f.write_str(",")?; } write!(f, "{x}")?; }
                f.write_str("]")
            }
            Obj(v) => {
                f.write_str("{")?;
                for (i, (k, x)) in v.iter().enumerate() { if i > 0 { f.write_str(",")?; } write!(f, "{}:{x}", quote(k))?; }
                f.write_str("}")
            }
        }
    }
}

pub fn parse(s: &str) -> Option<Json> {
    let mut p = P { s, i: 0 };
    let v = p.value(0)?;
    p.space();
    (p.i == s.len()).then_some(v)
}

struct P<'a> { s: &'a str, i: usize }

impl P<'_> {
    fn peek(&self) -> Option<u8> { self.s.as_bytes().get(self.i).copied() }
    fn space(&mut self) { while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) { self.i += 1; } }
    fn eat(&mut self, w: &str) -> Option<()> { self.space(); self.s[self.i..].starts_with(w).then(|| self.i += w.len()) }
    fn value(&mut self, depth: u32) -> Option<Json> {
        if depth > 200 { return None; }
        self.space();
        Some(match self.peek()? {
            b'n' => { self.eat("null")?; Null }
            b't' => { self.eat("true")?; Bool(true) }
            b'f' => { self.eat("false")?; Bool(false) }
            b'"' => Str(self.string()?),
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                if self.eat("]").is_some() { return Some(Arr(v)); }
                loop { v.push(self.value(depth + 1)?); if self.eat(",").is_none() { break; } }
                self.eat("]")?;
                Arr(v)
            }
            b'{' => {
                self.i += 1;
                let mut v = vec![];
                if self.eat("}").is_some() { return Some(Obj(v)); }
                loop {
                    self.space();
                    let k = self.string()?;
                    self.eat(":")?;
                    v.push((k, self.value(depth + 1)?));
                    if self.eat(",").is_none() { break; }
                }
                self.eat("}")?;
                Obj(v)
            }
            _ => {
                let from = self.i;
                while matches!(self.peek(), Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) { self.i += 1; }
                Num(self.s[from..self.i].parse().ok()?)
            }
        })
    }
    fn hex(&mut self) -> Option<u32> {
        let n = u32::from_str_radix(self.s.get(self.i..self.i + 4)?, 16).ok()?;
        self.i += 4;
        Some(n)
    }
    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' { return None; }
        self.i += 1;
        let mut o = String::new();
        loop {
            let c = self.s[self.i..].chars().next()?;
            self.i += c.len_utf8();
            match c {
                '"' => return Some(o),
                '\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    o.push(match e {
                        b'n' => '\n', b'r' => '\r', b't' => '\t', b'b' => '\u{8}', b'f' => '\u{c}',
                        b'"' | b'\\' | b'/' => e as char,
                        b'u' => {
                            let mut n = self.hex()?;
                            if (0xD800..0xDC00).contains(&n) && self.s[self.i..].starts_with("\\u") {
                                let back = self.i;
                                self.i += 2;
                                let low = self.hex()?;
                                if (0xDC00..0xE000).contains(&low) { n = 0x10000 + ((n - 0xD800) << 10) + (low - 0xDC00); } else { self.i = back; }
                            }
                            // Medio carácter suelto no es texto.
                            char::from_u32(n).unwrap_or('\u{fffd}')
                        }
                        _ => return None,
                    });
                }
                c => o.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let s = r#"{"a":[1,-2.5,true,null],"ñ":"línea\n\"😀\""}"#;
        assert_eq!(parse(s).unwrap().to_string(), s);
        assert_eq!(parse(r#""\ud83d\ude00\ud800x""#), Some(Str("😀\u{fffd}x".into())));
        assert_eq!(parse(r#"{"a":{"b":7}}"#).unwrap().at("a.b").num(), Some(7));
        for bad in ["", "[1", "{\"a\"}", "1 2", "\"\\x\"", &"[".repeat(500)] { assert_eq!(parse(bad), None, "{bad}"); }
    }
}
