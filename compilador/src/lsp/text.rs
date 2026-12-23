//! Posiciones: el protocolo cuenta líneas y unidades de UTF-16; el compilador, bytes.
use crate::json::{Json, obj};

/// Dónde empieza cada línea.
pub struct Lines<'a> { text: &'a str, starts: Vec<usize> }

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Self {
        let b = text.as_bytes();
        let ends = (0..b.len()).filter(|i| b[*i] == b'\n' || b[*i] == b'\r' && b.get(i + 1) != Some(&b'\n'));
        Self { text, starts: std::iter::once(0).chain(ends.map(|i| i + 1)).collect() }
    }
    /// El byte de una posición. Si se sale de su línea o parte un carácter, el más cercano por la izquierda.
    pub fn offset(&self, line: u32, col: u32) -> u32 {
        let Some(from) = self.starts.get(line as usize) else { return self.text.len() as u32 };
        let to = self.starts.get(line as usize + 1).copied().unwrap_or(self.text.len());
        let (mut at, mut units) = (*from, 0);
        for c in self.text[*from..to].trim_end_matches(['\n', '\r']).chars() {
            units += c.len_utf16() as u32;
            if units > col { break; }
            at += c.len_utf8();
        }
        at as u32
    }
    pub fn position(&self, at: u32) -> (u32, u32) {
        let mut at = (at as usize).min(self.text.len());
        while !self.text.is_char_boundary(at) { at -= 1; }
        let line = self.starts.partition_point(|s| *s <= at) - 1;
        (line as u32, self.text[self.starts[line]..at].encode_utf16().count() as u32)
    }
    pub fn range(&self, start: u32, end: u32) -> Json {
        let p = |at| { let (l, c) = self.position(at); obj([("line", l.into()), ("character", c.into())]) };
        obj([("start", p(start)), ("end", p(end.max(start)))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_utf16() {
        let t = "añ😀b\r\n😀x\rz";
        let l = Lines::new(t);
        for (at, p) in [(0, (0, 0)), (1, (0, 1)), (3, (0, 2)), (7, (0, 4)), (8, (0, 5)), (10, (1, 0)), (14, (1, 2)), (16, (2, 0)), (17, (2, 1))] {
            assert_eq!(l.position(at), p, "{at}");
            assert_eq!(l.offset(p.0, p.1), at, "{p:?}");
        }
        // En medio de un carácter, más allá de la línea y más allá del texto.
        assert_eq!((l.offset(0, 3), l.offset(0, 99), l.offset(9, 0)), (3, 8, 17));
    }
}
