//! `nexo fmt --add-contracts`: escribe los contratos que faltan en lo público y en las funciones recibidas
//! (F0-D13 §9, F0-D11 §5.2 y F0-D12 §4). Con `unrestricted` no prometen nada, así que el programa hace lo mismo.
use crate::ast::Span;
use crate::diag::R;
use crate::parse::Gap;
use crate::{lex, parse};
use std::collections::BTreeMap;

/// Por principio: el final y lo que va ahí. Dos añadidos en el mismo sitio van uno detrás del otro.
pub type Edits<K> = BTreeMap<K, (u32, String)>;

pub fn put<K: Ord>(edits: &mut Edits<K>, at: K, end: u32, text: &str) {
    let e = edits.entry(at).or_insert((end, String::new()));
    e.1 += text;
}
/// Apunta lo que escriben estos contratos en el archivo `file`. Van por su principio: donde acaban dos a la vez, lo de dentro se escribe antes.
pub fn fill(edits: &mut Edits<(u32, u32)>, file: u32, gaps: &[Gap]) {
    for (start, end, text) in gaps.iter().rev().flat_map(|g| &g.edits) { put(edits, (file, *start), *end, text); }
}
/// `text` con esos cambios.
pub fn apply<'a>(text: &str, edits: impl Iterator<Item = (u32, &'a (u32, String))>) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (start, (end, new)) in edits {
        out += &text[from..start as usize];
        out += new;
        from = *end as usize;
    }
    out + &text[from..]
}

/// Qué falta y dónde, y el texto que lo tiene.
pub struct Added { pub gaps: Vec<(Span, String)>, pub text: String }

pub fn add(file: u32, src: &str) -> R<Added> {
    let (_, bad, gaps) = parse::parse_all(file, lex::lex(file, src)?);
    if let Some(e) = bad.into_iter().next() { return Err(Box::new(e)); }
    let mut edits = Edits::new();
    fill(&mut edits, file, &gaps);
    let text = apply(src, edits.iter().map(|(k, e)| (k.1, e)));
    // Lo escrito se entiende y ya no le falta nada.
    let (_, bad, left) = parse::parse_all(file, lex::lex(file, &text)?);
    assert!(bad.is_empty() && left.is_empty(), "fallo de Nexo: el contrato no ha quedado en su sitio");
    Ok(Added { gaps: gaps.iter().map(|g| (g.span, g.diag(file, None).msg)).collect(), text })
}
