//! Ejemplos escritos en la documentación: los bloques ```` ```nexo ```` de un `.md` o de los
//! comentarios de un `.n`, que `nexo test --doc` ejecuta.

/// Un ejemplo. `source` ocupa las mismas líneas y columnas que en su archivo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Example {
    /// Línea de la valla que lo abre, desde 1.
    pub line: usize,
    pub source: String,
    /// Lo que va detrás de `nexo` en la valla.
    pub words: Vec<String>,
    /// El bloque ```` ```salida ```` que sigue: su primera línea y su texto.
    pub output: Option<(usize, String)>,
}

/// La valla de una línea: su signo, cuántos lleva y lo que la acompaña.
fn fence(text: &str) -> Option<(char, usize, &str)> {
    let text = text.trim_start();
    let mark = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let rest = text.trim_start_matches(mark);
    let count = text.len() - rest.len();
    (count >= 3 && !(mark == '`' && rest.contains('`'))).then_some((mark, count, rest.trim()))
}

/// Los ejemplos de `text`. Con `comments`, solo lo que hay en líneas de comentario.
pub fn examples(text: &str, comments: bool) -> Vec<Example> {
    let mut out: Vec<Example> = vec![];
    // El bloque abierto: su valla y si es código, una salida u otra cosa.
    #[derive(PartialEq)]
    enum Kind { Code, Output, Other }
    let mut open: Option<(char, usize, Kind)> = None;
    // Lo último que se cerró fue un ejemplo: aquí puede venir su salida.
    let mut fresh = false;
    for (i, line) in text.lines().enumerate() {
        // Lo que ocupa el margen se cambia por espacios, para no mover las columnas.
        let (margin, body) = if comments {
            let inner = line.trim_start();
            let Some(rest) = inner.strip_prefix("//") else {
                // Se acaba el comentario, y con él lo que siguiera abierto.
                (open, fresh) = (None, false);
                continue;
            };
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            (line[..line.len() - rest.len()].chars().count(), rest)
        } else { (0, line) };
        match &open {
            None => match fence(body) {
                Some((mark, count, info)) => {
                    let mut words = info.split([' ', ',', '\t']).filter(|w| !w.is_empty()).map(str::to_owned);
                    let kind = match words.next().as_deref() {
                        Some("nexo") => {
                            out.push(Example { line: i + 1, source: "\n".repeat(i + 1), words: words.collect(), output: None });
                            Kind::Code
                        }
                        Some("salida") if fresh => { out.last_mut().unwrap().output = Some((i + 2, String::new())); Kind::Output }
                        _ => Kind::Other,
                    };
                    open = Some((mark, count, kind));
                    fresh = false;
                }
                None => fresh &= body.trim().is_empty(),
            },
            Some((mark, count, kind)) => {
                if fence(body).is_some_and(|(m, n, info)| m == *mark && n >= *count && info.is_empty()) {
                    fresh = *kind == Kind::Code;
                    open = None;
                    continue;
                }
                match kind {
                    Kind::Code => { let e = out.last_mut().unwrap(); e.source += &" ".repeat(margin); e.source += body; e.source.push('\n'); }
                    Kind::Output => { let o = &mut out.last_mut().unwrap().output.as_mut().unwrap().1; *o += body; o.push('\n'); }
                    Kind::Other => {}
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_blocks_keep_their_place() {
        let text = "a\n```nexo\nfn A() {}\n```\n\n```salida\nx\n\ny\n```\n````md\n```nexo\nno\n```\n````\n~~~nexo no_run, timeout=5\nB\n~~~\ntexto\n```salida\nsuelta\n```\n";
        let found = examples(text, false);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], Example { line: 2, source: "\n\nfn A() {}\n".into(), words: vec![], output: Some((7, "x\n\ny\n".into())) });
        assert_eq!((found[1].line, found[1].words.as_slice(), &found[1].output), (16, &["no_run".to_owned(), "timeout=5".into()][..], &None));
        assert_eq!(found[1].source.lines().nth(16), Some("B"));
    }

    #[test]
    fn comments_keep_their_columns() {
        let text = "// ```nexo\n//  fn A() {}\n// ```\nfn B() {}\n    /// ```nexo\n    /// C\nlet x;\n// ```salida\n// z\n// ```\n";
        let example = |line, source: &str| Example { line, source: source.into(), words: vec![], output: None };
        assert_eq!(examples(text, true), [example(1, "\n    fn A() {}\n"), example(5, "\n\n\n\n\n        C\n")]);
        assert!(examples("```nexo\nA\n```\n", true).is_empty());
    }
}
