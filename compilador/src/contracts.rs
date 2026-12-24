//! `nexo fmt --add-contracts`: escribe `with unrestricted` en las funciones públicas que no dicen
//! su contrato. No promete nada, así que el programa hace lo mismo (F0-D15 §3.3).
use crate::ast::{Decl, FnDecl, Ident, With};
use crate::diag::R;
use crate::{fmt, lex, parse};

fn functions(ast: &mut [Decl]) -> impl Iterator<Item = &mut FnDecl> {
    ast.iter_mut().flat_map(|d| match d {
        Decl::Fn(f) => std::slice::from_mut(f),
        Decl::Extend { methods, .. } => methods.as_mut_slice(),
        _ => &mut [],
    })
}

/// Las funciones públicas sin contrato y el texto que lo tiene.
pub struct Added { pub names: Vec<Ident>, pub text: String }

pub fn add(file: u32, src: &str) -> R<Added> {
    let toks = lex::lex(file, src)?;
    let mut ast = parse::parse(file, toks.clone())?;
    let (mut names, mut text, mut from) = (vec![], String::new(), 0);
    for f in functions(&mut ast).filter(|f| f.public && f.with.is_none()) {
        // Va detrás del resultado, y `where` detrás de él.
        let inside = |t: &lex::Token| f.span.start <= t.start && t.end <= f.span.end;
        let stop = toks.iter().position(|t| inside(t) && t.tok == lex::Tok::Kw("where")).unwrap_or_else(|| toks.iter().position(|t| t.start >= f.span.end).unwrap());
        let at = toks[stop - 1].end as usize;
        text += &src[from..at];
        text += " with unrestricted";
        from = at;
        names.push(f.name.clone());
        f.with = Some(With { items: vec![Ident { name: "unrestricted".into(), span: f.span }], ops: vec![], span: f.span });
    }
    text += &src[from..];
    // Lo escrito es lo leído más esos contratos.
    let new = parse::parse(file, lex::lex(file, &text)?)?;
    assert_eq!(fmt::bare(&new), fmt::bare(&ast), "fallo de Nexo: el contrato no ha quedado en su sitio");
    Ok(Added { names, text })
}
