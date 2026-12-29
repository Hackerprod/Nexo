//! Un parámetro `view String` no cambia mientras dura la función, así que se mira una sola vez dónde están sus letras y cuántas son: si no, cada
//! `ByteAt` de un bucle vuelve a preguntar si el texto va dentro de su valor.
//!
//! Vale también para uno `edit` que la función solo lee. No se hace donde la función puede parar a mitad para cambiar el programa (`hot.rs`):
//! mientras, el texto puede pasar a otro sitio. Ni si se lo pasa a una que puede cambiar ella sola: la siguiente podría escribir en él.
use super::*;

/// Las externas que solo quieren las letras, y cómo se llaman cuando ya se sabe dónde están.
pub fn direct(name: &str) -> Option<&'static str> {
    Some(match name { "text_byte_len" => "", "text_byte_at" => "nx_byte_at", "text_word_at" => "nx_word_at", "text_find_byte" => "nx_find_byte", _ => return None })
}

/// De cada función, qué parámetros de texto no cambia ni ella ni nadie a quien se los pase. `open`: las que se pueden cambiar en marcha.
pub fn steady(p: &Program, open: &dyn Fn(F) -> bool) -> Vec<Vec<bool>> {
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
                        if let Arg::Ref(q) = a && out[k].get(q.base as usize) == Some(&true) && (open(*g) || !(q.proj.is_empty() && out[*g as usize].get(i) == Some(&true))) { out[k][q.base as usize] = false; again = true; }
                    },
                    Inst::Drop(q) => lose(q.base),
                    _ => ins.places(&mut |q, _| lose(q.base)),
                }
            }
        }
        if !again { return out; }
    }
}

/// Lecturas `s.ByteAt(i)` que ya se sabe que caen dentro, porque para llegar a ellas hay que pasar por `i < s.ByteLen()` y desde ahí `i` no ha
/// cambiado. El compilador de C no siempre lo ve, y vuelve a mirar en cada letra lo que acaba de mirar.
///
/// `i` es un local que nunca es negativo: empieza en cero o más, y solo crece. Cualquier duda deja la lectura como estaba.
pub fn sure(p: &Program, f: &Func, live: &[bool], targets: &[u32], texts: &BTreeSet<L>) -> HashSet<usize> {
    let mut found = HashSet::new();
    if texts.is_empty() { return found; }
    let mut reads: Vec<(usize, L, L)> = vec![];
    for (k, ins) in f.code.iter().enumerate().filter(|(k, _)| live[*k]) {
        if let Some((s, i)) = letter(p, ins) && texts.contains(&s) { reads.push((k, s, i)); }
    }
    let mut pairs: Vec<(L, L)> = reads.iter().map(|r| (r.1, r.2)).collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (s, i) in pairs {
        if !grows(p, f, live, targets, i, &mut vec![]) { continue; }
        let Some(seen) = unknown(f, live, targets, i, &|e| within(f, e, s, 0)) else { continue };
        found.extend(reads.iter().filter(|r| (r.1, r.2) == (s, i) && !seen[r.0]).map(|r| r.0));
    }
    found
}
/// A qué instrucciones se llega sin saber que `i` es menor que algo que cumple `end`: desde el principio y desde donde `i` cambia. `None` si nunca
/// se compara.
fn unknown(f: &Func, live: &[bool], targets: &[u32], i: L, end: &dyn Fn(&Opnd) -> bool) -> Option<Vec<bool>> {
    // De qué salto a cuál se sabe.
    let known: Vec<(usize, usize)> = (0..f.code.len()).filter(|k| live[*k]).filter_map(|k| tested(f, targets, k, i, end)).collect();
    if known.is_empty() { return None; }
    let mut seen = vec![false; f.code.len()];
    let mut todo: Vec<usize> = vec![0];
    todo.extend(f.code.iter().enumerate().filter(|(k, x)| live[*k] && sets(x, i)).map(|(k, _)| k + 1));
    while let Some(k) = todo.pop() {
        if k >= seen.len() || std::mem::replace(&mut seen[k], true) { continue; }
        let mut go = |to: usize| if !known.contains(&(k, to)) { todo.push(to); };
        match &f.code[k] {
            Inst::Jump(to) => go(*to as usize),
            Inst::Br(_, a, b) => { go(*a as usize); go(*b as usize); }
            Inst::Ret(_) | Inst::Fault(_) => {}
            _ => go(k + 1),
        }
    }
    Some(seen)
}
/// Qué texto lee y por qué local, si es una lectura de una letra.
pub fn letter(p: &Program, ins: &Inst) -> Option<(L, L)> {
    let args = match ins {
        Inst::Call(_, g, args) => {
            let g = &p.funcs[*g as usize];
            if g.name != "String.ByteAt" || !g.locs.first().is_some_and(|l| p.files[l.file as usize].0 == "std/prelude.n") { return None; }
            args
        }
        Inst::CallExt(_, name, args) if name == "text_byte_at" => args,
        _ => return None,
    };
    if let [Arg::Ref(q), Arg::Val(Opnd::Local(i))] = args.as_slice() && q.proj.is_empty() { Some((q.base, *i)) } else { None }
}
/// ¿Nunca es negativo? Empieza en cero o más, y solo se le suma. Una suma que podría dar la vuelta no la da si antes se miró que era menor que algo.
fn grows(p: &Program, f: &Func, live: &[bool], targets: &[u32], l: L, seen: &mut Vec<L>) -> bool {
    if seen.contains(&l) { return true; }
    seen.push(l);
    let local = &f.locals[l as usize];
    if l < f.params || local.is_ref || !matches!(p.types[local.ty as usize], TyDef::Int(IntKind::I64)) || !fast::clean(f, l) { return false; }
    f.code.iter().enumerate().filter(|(k, x)| live[*k] && sets(x, l)).all(|(k, ins)| {
        let mut part = |o: &Opnd| match o { Opnd::Const(Const::Int(n)) => *n >= 0, Opnd::Local(x) => grows(p, f, live, targets, *x, seen), _ => false };
        match ins {
            Inst::Const(_, Const::Int(n)) => *n >= 0,
            Inst::Copy(_, q) => q.proj.is_empty() && part(&Opnd::Local(q.base)),
            Inst::Store(q, o) => q.proj.is_empty() && part(o),
            Inst::Bin(_, Bin::Add, a, b, _) => part(a) && part(b),
            Inst::Bin(_, Bin::WrapAdd, Opnd::Local(a), Opnd::Const(Const::Int(1)), _) => *a == l && unknown(f, live, targets, l, &|_| true).is_some_and(|seen| !seen[k]),
            Inst::CallExt(_, name, _) => name == "text_byte_len",
            _ => false,
        }
    })
}
/// ¿Le da valor a ese local?
fn sets(ins: &Inst, l: L) -> bool { ins.dst() == Some(l) || matches!(ins, Inst::Store(q, _) if q.base == l) }
/// Si en `k` se compara `i` con algo que cumple `end` y se salta según salga: por qué salto es menor.
fn tested(f: &Func, targets: &[u32], k: usize, i: L, end: &dyn Fn(&Opnd) -> bool) -> Option<(usize, usize)> {
    let Inst::Bin(c, op, a, b, _) = &f.code[k] else { return None };
    // En un `and`, lo que sale se guarda antes de saltar.
    let (c, at) = match f.code.get(k + 1) { Some(Inst::Store(q, Opnd::Local(x))) if x == c && q.proj.is_empty() => (&q.base, k + 2), _ => (c, k + 1) };
    let Some(Inst::Br(Opnd::Local(x), yes, no)) = f.code.get(at) else { return None };
    if x != c || yes == no || targets[k + 1..=at].iter().any(|n| *n > 0) { return None; }
    let me = |o: &Opnd| *o == Opnd::Local(i);
    let to = match op {
        Bin::Lt if me(a) && end(b) => yes,
        Bin::Gt if me(b) && end(a) => yes,
        Bin::Ge if me(a) && end(b) => no,
        Bin::Le if me(b) && end(a) => no,
        _ => return None,
    };
    Some((at, *to as usize))
}
/// ¿Es la longitud de ese texto, o algo menos?
fn within(f: &Func, o: &Opnd, s: L, depth: u32) -> bool {
    let Opnd::Local(l) = o else { return false };
    if depth > 8 || *l < f.params || f.locals[*l as usize].is_ref || !fast::clean(f, *l) { return false; }
    let mut made = f.code.iter().filter(|x| sets(x, *l));
    let (Some(ins), None) = (made.next(), made.next()) else { return false };
    match ins {
        Inst::CallExt(_, name, args) => name == "text_byte_len" && matches!(args.first(), Some(Arg::Ref(q)) if q.proj.is_empty() && q.base == s),
        Inst::Copy(_, q) => q.proj.is_empty() && within(f, &Opnd::Local(q.base), s, depth + 1),
        Inst::Store(_, o) => within(f, o, s, depth + 1),
        Inst::Bin(_, Bin::Sub, a, Opnd::Const(Const::Int(n)), _) => *n >= 0 && within(f, a, s, depth + 1),
        _ => false,
    }
}
