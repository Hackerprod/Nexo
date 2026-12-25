//! Un parámetro `view String` no cambia mientras dura la función, así que se mira una sola vez dónde están sus letras y cuántas son: si no, cada
//! `ByteAt` de un bucle vuelve a preguntar si el texto va dentro de su valor.
//!
//! Vale también para uno `edit` que la función solo lee. No se hace donde la función puede parar a mitad para cambiar el programa (`hot.rs`):
//! mientras, el texto puede pasar a otro sitio.
use super::*;

/// Las externas que solo quieren las letras, y cómo se llaman cuando ya se sabe dónde están.
pub fn direct(name: &str) -> Option<&'static str> {
    Some(match name { "text_byte_len" => "", "text_byte_at" => "nx_byte_at", "text_word_at" => "nx_word_at", "text_find_byte" => "nx_find_byte", _ => return None })
}

/// De cada función, qué parámetros de texto no cambia ni ella ni nadie a quien se los pase.
pub fn steady(p: &Program) -> Vec<Vec<bool>> {
    let mut out: Vec<Vec<bool>> = p.funcs.iter().map(|f| f.locals[..f.params as usize].iter().map(|l| f.generator.is_none() && l.is_ref && p.types[l.ty as usize] == TyDef::String).collect()).collect();
    loop {
        let mut again = false;
        for (k, f) in p.funcs.iter().enumerate().filter(|(_, f)| f.generator.is_none()) {
            for ins in &f.code {
                let mut lose = |l: L| if let Some(x) = out[k].get_mut(l as usize) && *x { *x = false; again = true; };
                if let Some(d) = ins.dst() { lose(d); }
                match ins {
                    // Solo leen.
                    Inst::Copy(..) | Inst::Eq(..) | Inst::Cmp(..) | Inst::Hash(..) | Inst::Format(..) | Inst::Concat(..) | Inst::Print(_) => {}
                    Inst::CallExt(_, name, _) if direct(name).is_some() || matches!(name.as_str(), "text_slice" | "text_to_bytes") => {}
                    Inst::CallExt(_, name, args) if name == "text_append" => if let Some(Arg::Ref(q)) = args.first() { lose(q.base); },
                    Inst::Call(_, g, args) => for (i, a) in args.iter().enumerate() {
                        if let Arg::Ref(q) = a && out[k].get(q.base as usize) == Some(&true) && !(q.proj.is_empty() && out[*g as usize].get(i) == Some(&true)) { out[k][q.base as usize] = false; again = true; }
                    },
                    Inst::Drop(q) => lose(q.base),
                    _ => ins.places(&mut |q, _| lose(q.base)),
                }
            }
        }
        if !again { return out; }
    }
}
