//! `F(xs[a..<b])` donde se espera una lista: `F` solo la mira, así que no hace falta copiar el trozo. Se le da una
//! cabecera de lista que apunta a los elementos de `xs` y que nadie suelta.
//!
//! La copia se quita solo si nada puede notarlo: la lista no se usa en ningún otro sitio, entre hacerla y llamar no pasa nada que
//! toque `xs`, la llamada no recibe otra cosa por la que llegar a `xs` para cambiarlo, y lo que da no puede llevar nada prestado.
//! `nexo run` sigue copiando, y los costes cuentan la copia: ninguna promesa depende de esto.
use super::*;

/// Los locales de `f` que se prestan en vez de copiarse.
/// `lasts`: una llamada que puede tardar, y entonces cada uno tiene que tener lo suyo, por si mientras se cambia el programa.
pub fn lent(p: &Program, f: &Func, targets: &[u32], lasts: &dyn Fn(F) -> bool) -> HashSet<L> {
    let mut found = HashSet::new();
    if f.generator.is_some() { return found; }
    for (i, ins) in f.code.iter().enumerate() {
        let Inst::Extend(to, part) = ins else { continue };
        if !to.proj.is_empty() || !part.proj.is_empty() || to.base < f.params || !matches!(p.types[f.locals[to.base as usize].ty as usize], TyDef::List(_)) { continue; }
        if reaches_a_call(p, f, targets, i, to.base, part.base, lasts) && only_there(f, to.base) { found.insert(to.base); }
    }
    found
}

/// La hace un `MakeList` vacío, la llena un `Extend`, la mira una llamada y luego se suelta. Nada más.
fn only_there(f: &Func, l: L) -> bool {
    let (mut made, mut filled, mut seen, mut other) = (0, 0, 0, false);
    for ins in &f.code {
        match ins {
            Inst::MakeList(d, items) if *d == l => { made += 1; other |= !items.is_empty(); continue; }
            Inst::Drop(q) if q.base == l && q.proj.is_empty() => continue,
            Inst::Drop(q) => other |= q.base == l,
            Inst::Extend(q, _) if q.base == l => { filled += 1; continue; }
            _ => {}
        }
        other |= ins.dst() == Some(l);
        ins.places(&mut |q, _| if q.base == l { seen += 1; other |= !matches!(ins, Inst::Call(..)) || !q.proj.is_empty(); });
    }
    made == 1 && filled == 1 && seen == 1 && !other
}

fn reaches_a_call(p: &Program, f: &Func, targets: &[u32], from: usize, l: L, part: L, lasts: &dyn Fn(F) -> bool) -> bool {
    // De dónde es el trozo: lo último que se hizo antes con `part`.
    let Some(Inst::Slice(_, source, ..)) = f.code[..from].iter().rev().find(|x| x.dst() == Some(part)) else { return false };
    let own = |l: L| !f.locals[l as usize].is_ref;
    let plain = |l: L| own(l) && matches!(p.types[f.locals[l as usize].ty as usize], TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64);
    for (i, ins) in f.code.iter().enumerate().skip(from + 1) {
        if targets[i] > 0 { return false; }
        match ins {
            Inst::Const(d, _) | Inst::Copy(d, _) | Inst::Bin(d, ..) | Inst::Un(d, ..) | Inst::Cast(d, ..) | Inst::Trunc(d, ..) | Inst::Len(d, _) if plain(*d) => {}
            Inst::Ref(..) => {}
            Inst::Call(d, g, args) => {
                // Un local propio que no es el del trozo está en otra memoria, si el del trozo no es a su vez una vista.
                // Lo que llega por un parámetro no mira locales de aquí.
                let known = source.base < f.params || (own(source.base) && !borrows(p, f.locals[source.base as usize].ty, &mut HashSet::new()));
                let apart = |q: &Place| own(q.base) && q.base != source.base && known;
                return !lasts(*g) && args.contains(&Arg::Ref(Place::local(l)))
                    && !borrows(p, f.locals[*d as usize].ty, &mut HashSet::new())
                    && args.iter().all(|a| match a {
                        Arg::Val(Opnd::Const(_)) => true,
                        Arg::Val(Opnd::Local(x)) => plain(*x),
                        Arg::Ref(q) => (q.base == l && q.proj.is_empty()) || (apart(q) && !borrows(p, f.locals[q.base as usize].ty, &mut HashSet::new())),
                    });
            }
            _ => return false,
        }
    }
    false
}

/// ¿Un valor de este tipo puede llevar dentro algo de otro?
pub fn borrows(p: &Program, t: T, seen: &mut HashSet<T>) -> bool {
    if !seen.insert(t) { return false; }
    let mut any = |ts: &mut dyn Iterator<Item = T>| { for t in ts { if borrows(p, t, seen) { return true; } } false };
    match &p.types[t as usize] {
        TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64 | TyDef::String => false,
        TyDef::List(e) | TyDef::Array(e, _) => any(&mut std::iter::once(*e)),
        TyDef::Struct { fields, .. } => any(&mut fields.iter().map(|f| f.1)),
        TyDef::Enum { variants, .. } => any(&mut variants.iter().flat_map(|v| v.1.iter().copied())),
        _ => true,
    }
}

/// `Par(z, z)`: el valor se copia aparte y de ahí a su campo. Si es grande y es de números, va derecho: el C no siempre quita la copia de en medio.
/// Da de dónde sale cada uno de esos locales, que entonces no se escriben.
///
/// Es un local sin nombre que se copia de otro propio, y que se usa una vez, justo detrás: entre medias solo hay otras copias, que no lo cambian. Y
/// lo que se llena no es de donde sale.
pub fn onward<'f>(p: &Program, f: &'f Func, targets: &[u32]) -> HashMap<L, &'f Place> {
    let mut found = HashMap::new();
    if f.generator.is_some() { return found; }
    for (i, ins) in f.code.iter().enumerate() {
        let Inst::Copy(d, from) = ins else { continue };
        let local = &f.locals[*d as usize];
        if *d < f.params || local.is_ref || local.name.is_some() || *d == from.base || !wide(p, local.ty) || !within(p, f, from) { continue; }
        let mut used = false;
        for j in i + 1..f.code.len() {
            if targets[j] > 0 { break; }
            let next = &f.code[j];
            let mut here = false;
            next.places(&mut |q, _| here |= q.base == *d);
            if !here && matches!(next, Inst::Copy(x, _) | Inst::Const(x, _) if *x != from.base) { continue; }
            used = here && match next {
                Inst::MakeStruct(x, _) => *x != from.base && !f.locals[*x as usize].is_ref && matches!(p.types[f.locals[*x as usize].ty as usize], TyDef::Struct { .. } | TyDef::Array(..)),
                Inst::MakeEnum(x, ..) => *x != from.base && !f.locals[*x as usize].is_ref,
                _ => false,
            };
            break;
        }
        if used && once(f, *d) { found.insert(*d, from); }
    }
    found
}
/// Un valor de números que no cabe en unos pocos registros.
fn wide(p: &Program, t: T) -> bool { matches!(p.types[t as usize], TyDef::Struct { .. } | TyDef::Array(..)) && !p.needs_drop(t) && crate::ir::layout(&p.types, t).0 >= 64 }
/// Un local propio, o un campo de los suyos.
fn within(p: &Program, f: &Func, q: &Place) -> bool {
    let mut t = f.locals[q.base as usize].ty;
    !f.locals[q.base as usize].is_ref && q.proj.iter().all(|x| match (x, &p.types[t as usize]) {
        (Proj::Field(i), TyDef::Struct { fields, .. }) => { t = fields[*i as usize].1; true }
        _ => false,
    })
}
/// Se le da valor en un sitio y se usa en otro.
fn once(f: &Func, l: L) -> bool {
    let (mut made, mut seen) = (0, 0);
    for x in &f.code { made += usize::from(x.dst() == Some(l)); x.places(&mut |q, _| seen += usize::from(q.base == l)); }
    made == 1 && seen == 1
}
