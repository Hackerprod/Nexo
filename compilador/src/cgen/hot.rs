//! El C de un programa que se puede cambiar en marcha (F0-D17 §7, H2), y el de cada cambio. La parte escrita en C está en `rt/nx_hot.h`.
//!
//! Solo se mira si hay algo nuevo donde el programa ya lee, escribe o espera: al entrar en una función que lo hace y al empezar la vuelta de un
//! bucle que lo hace. Al lado de eso no cuesta nada, y lo que solo calcula se compila igual que sin recarga. Cada uno de esos sitios es un
//! `nx_hot_slot`, que se llama como la función: si tiene algo, es por donde se sigue.
//!
//! Un cambio es una biblioteca con las funciones que hacen falta para sustituir a las de todos los sitios que han quedado viejos, y con todo
//! lo que esas funciones llaman: Nexo no tiene variables globales, así que tener dos copias de una función no se nota. Una función vieja sin
//! sitio propio (solo calcula) hace viejas a las que la llaman. El estado de la biblioteca de C es el del ejecutable (`NX_OF`).
use super::units::{Id, Split, Writer, known as declared, words};
use super::*;
use crate::hot::{closes, entries, loops, needed};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Qué es, en un sitio donde una función espera a otra, cada local del que se da cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Role { /** Se usa después. */ Value, /** Solo se suelta después. */ Drop, /** No se usa, pero alguien lo mira. */ Held, /** Donde quedará lo que da la llamada. */ Into }
/// `true`: se da dónde está, y no una copia.
pub(super) type Given = Vec<(L, Role, bool)>;

/// Dónde se mira en cada función: su sitio y, por cada principio de bucle, los locales que se dan a la nueva. `calls`: en cada llamada que puede
/// tardar, los que hay mientras (H3).
pub struct Plan { pub slots: Vec<F>, at: HashMap<F, usize>, heads: HashMap<F, HashMap<usize, Vec<L>>>, calls: HashMap<F, BTreeMap<usize, Given>>, long: Vec<bool>, /** En las que miran, qué instrucciones leen, escriben o esperan. */ does: HashMap<F, HashSet<usize>> }

/// ¿Lee, escribe o espera?
fn acts(p: &Program, f: &Func, i: &Inst, does: &[bool]) -> bool {
    match i {
        Inst::Print(_) | Inst::Poll(..) | Inst::CallC(..) => true,
        Inst::Yield(_) => f.task.is_some(),
        Inst::CallExt(_, n, _) => ["console_", "fs_", "file_", "dir_", "cli_", "time_", "mock_", "net_", "process_", "env_", "app_", "task_"].iter().any(|x| n.starts_with(x)),
        Inst::Call(_, g, _) => does[*g as usize],
        Inst::Next(_, q) => gen_of(&p.types, f.locals[q.base as usize].ty, q).is_none_or(|g| does[g as usize]),
        _ => false,
    }
}
/// El número de un sitio donde se está haciendo la instrucción `i`. El de un principio de bucle es el suyo.
pub(super) fn after(i: usize) -> i64 { -(i as i64 + 2) }
/// ¿Puede quedarse esperando ahí a algo de fuera? Mientras, el programa se puede cambiar.
pub(super) fn waits(name: &str) -> bool { crate::interp::shows(name) }
/// ¿Puede pasar ahí mucho tiempo, o empezar una vuelta de un bucle de los que se miran?
fn lasts(p: &Program, f: &Func, i: &Inst, long: &[bool]) -> bool {
    match i {
        Inst::Poll(..) => true,
        Inst::CallExt(_, n, _) => waits(n),
        Inst::Call(_, g, _) => long[*g as usize],
        Inst::Next(_, q) => gen_of(&p.types, f.locals[q.base as usize].ty, q).is_none_or(|g| long[g as usize]),
        // C puede llamar a una closure de aquí.
        Inst::CallC(_, k, _) => p.foreign[*k as usize].params.iter().any(|(_, t)| matches!(p.types[*t as usize], TyDef::Closure { func, .. } if long[func as usize])),
        _ => false,
    }
}
/// De qué función es el generador de `q`, si se ve.
fn gen_of(types: &[TyDef], mut t: T, q: &Place) -> Option<F> {
    for x in &q.proj { t = match (x, &types[t as usize]) { (Proj::Field(i), TyDef::Struct { fields, .. }) => fields[*i as usize].1, (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => variants[*v as usize].1[*i as usize], _ => return None }; }
    if let TyDef::Gen { func, .. } = types[t as usize] { Some(func) } else { None }
}

impl Plan {
    pub fn looks(&self, f: F) -> bool { self.at.contains_key(&f) }
    pub fn new(p: &Program) -> Plan {
        let mut does = vec![false; p.funcs.len()];
        // A lo que llama C se entra por aquí o no se entra.
        for (_, t) in p.foreign.iter().flat_map(|f| &f.params) { if let TyDef::Closure { func, .. } = p.types[*t as usize] { does[func as usize] = true; } }
        loop {
            let mut again = false;
            for (i, f) in p.funcs.iter().enumerate() { if !does[i] && f.code.iter().any(|x| acts(p, f, x, &does)) { does[i] = true; again = true; } }
            if !again { break; }
        }
        let (mut slots, mut at, mut heads): (Vec<F>, HashMap<F, usize>, HashMap<F, HashMap<usize, Vec<L>>>) = Default::default();
        for (i, f) in p.funcs.iter().enumerate() {
            // Un generador acaba con el código con el que empezó.
            if f.generator.is_some() && f.task.is_none() || !(does[i] || f.task.is_some()) { continue; }
            at.insert(i as F, slots.len());
            slots.push(i as F);
            let live = live(&f.code);
            let list: Vec<usize> = loops(f).into_iter().filter(|(a, b, _)| live[*a] && (*a..=*b).any(|k| live[k] && acts(p, f, &f.code[k], &does))).map(|l| l.0).collect();
            if !list.is_empty() { heads.insert(i as F, given(p, f, &list)); }
        }
        let mut long: Vec<bool> = (0..p.funcs.len() as F).map(|f| heads.contains_key(&f)).collect();
        loop {
            let mut again = false;
            for (i, f) in p.funcs.iter().enumerate() { if !long[i] && f.code.iter().any(|x| lasts(p, f, x, &long)) { long[i] = true; again = true; } }
            if !again { break; }
        }
        let mut calls = HashMap::new();
        for (i, f) in p.funcs.iter().enumerate() {
            if !long[i] { continue; }
            let live = live(&f.code);
            let list: Vec<usize> = (0..f.code.len()).filter(|k| live[*k] && lasts(p, f, &f.code[*k], &long)).collect();
            if !list.is_empty() { calls.insert(i as F, if at.contains_key(&(i as F)) { during(p, f, &list) } else { list.into_iter().map(|k| (k, vec![])).collect() }); }
        }
        let does = heads.keys().map(|f| { let g = &p.funcs[*f as usize]; (*f, (0..g.code.len()).filter(|k| acts(p, g, &g.code[*k], &does)).collect()) }).collect();
        Plan { slots, at, heads, calls, long, does }
    }
    pub(super) fn does(&self, f: F, i: usize) -> bool { self.does.get(&f).is_some_and(|d| d.contains(&i)) }
    pub(super) fn slot(&self, f: F) -> usize { self.at[&f] }
    /// ¿Puede tardar una llamada a `f`?
    pub fn long(&self, f: F) -> bool { self.long[f as usize] }
}
/// Lo que hay mientras se hacen esas llamadas: lo que se usa detrás, lo que alguien mira, y dónde quedará el resultado.
fn during(p: &Program, f: &Func, list: &[usize]) -> BTreeMap<usize, Given> {
    let after: Vec<usize> = list.iter().map(|i| i + 1).collect();
    let (need, sure, all) = (needed(f, &after), known(f, list), if f.generator.is_none() { roots(p, f) } else { vec![] });
    list.iter().map(|i| {
        let x = &f.code[*i];
        let (reads, drops) = &need[&(i + 1)];
        let into = x.dst().filter(|d| reads.contains(d) || drops.contains(d) || !matches!(p.types[f.locals[*d as usize].ty as usize], TyDef::Unit | TyDef::Bool | TyDef::Int(_)));
        let args: &[Arg] = match x { Inst::Call(_, _, a) | Inst::CallExt(_, _, a) | Inst::CallC(_, _, a) => a, _ => &[] };
        // Lo que se entrega ya es de la otra.
        let gone: Vec<L> = args.iter().filter_map(|a| if let Arg::Val(Opnd::Local(l)) = a && p.needs_drop(f.locals[*l as usize].ty) && !f.locals[*l as usize].is_ref { Some(*l) } else { None }).collect();
        let mut out: BTreeMap<L, Role> = BTreeMap::new();
        let mut seen: BTreeSet<L> = BTreeSet::new();
        for l in reads { out.insert(*l, Role::Value); }
        for l in drops { out.entry(*l).or_insert(Role::Drop); }
        if let Some(t) = &f.task { out.insert(t.result, Role::Value); }
        if f.generator.is_none() {
            let mut held: BTreeSet<L> = out.keys().filter(|l| Some(**l) != x.dst()).flat_map(|l| all[*l as usize].iter().copied()).collect();
            for a in args { match a { Arg::Val(Opnd::Local(l)) => held.extend(&all[*l as usize]), Arg::Ref(q) => { held.extend(&all[q.base as usize]); if !f.locals[q.base as usize].is_ref { held.insert(q.base); } } _ => {} } }
            for l in &held { if sure[i].contains(l) { out.entry(*l).or_insert(Role::Held); } }
            seen = held;
        }
        for l in gone.into_iter().chain(x.dst()) { out.remove(&l); }
        if let Some(d) = into { out.insert(d, Role::Into); }
        // De los demás se da una copia, y así pueden ir en registros. Lo que se ha dado a C, donde está.
        let there = |l: L| { let t = f.locals[l as usize].ty; seen.contains(&l) || !f.locals[l as usize].is_ref && (layout(&p.types, t).0 > 64 || p.foreign.iter().any(|x| x.params.iter().any(|q| q.1 == t && matches!(p.types[t as usize], TyDef::Closure { .. })))) };
        (*i, out.into_iter().map(|(l, r)| (l, r, there(l))).collect())
    }).collect()
}
/// Lo que se da en cada principio de bucle: lo que el bucle o lo que va detrás necesita, y las variables con nombre que seguro que ya tienen valor.
fn given(p: &Program, f: &Func, heads: &[usize]) -> HashMap<usize, Vec<L>> {
    let sure = sure(f, heads);
    needed(f, heads).into_iter().map(|(h, (reads, drops))| {
        let mut all: BTreeSet<L> = reads.into_iter().chain(drops).collect();
        all.extend(sure[&h].iter().filter(|l| !p.needs_drop(f.locals[**l as usize].ty)));
        if let Some(t) = &f.task { all.insert(t.result); }
        (h, all.into_iter().collect())
    }).collect()
}
/// Los locales con nombre que tienen valor en cada principio de bucle, se llegue por donde se llegue.
fn sure(f: &Func, heads: &[usize]) -> HashMap<usize, HashSet<L>> {
    let mut all = known(f, heads);
    for v in all.values_mut() { v.retain(|l| f.locals[*l as usize].name.is_some()); }
    all
}
/// Los que seguro que tienen valor en esos sitios.
pub(super) fn known(f: &Func, heads: &[usize]) -> HashMap<usize, HashSet<L>> {
    let (n, m) = (f.code.len(), f.locals.len().div_ceil(64));
    let mut at: Vec<Option<Vec<u64>>> = vec![None; n + 1];
    let mut first = vec![0u64; m];
    for l in 0..f.params as usize { first[l / 64] |= 1 << (l % 64); }
    at[0] = Some(first);
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        if i >= n { continue; }
        let mut s = at[i].clone().unwrap();
        let x = &f.code[i];
        let set = x.dst().or(if let Inst::Store(q, _) = x && q.proj.is_empty() { Some(q.base) } else { None });
        if let Some(l) = set { s[l as usize / 64] |= 1 << (l % 64); }
        let to: [Option<usize>; 2] = match x { Inst::Jump(t) => [Some(*t as usize), None], Inst::Br(_, a, b) => [Some(*a as usize), Some(*b as usize)], Inst::Ret(_) | Inst::Fault(_) => [None, None], _ => [Some(i + 1), None] };
        for t in to.into_iter().flatten() {
            match &mut at[t] {
                Some(old) => { let mut less = false; for (a, b) in old.iter_mut().zip(&s) { let c = *a & b; less |= c != *a; *a = c; } if less { todo.push(t); } }
                none => { *none = Some(s.clone()); todo.push(t); }
            }
        }
    }
    heads.iter().map(|h| (*h, at[*h].as_ref().map_or(HashSet::new(), |s| (0..f.locals.len()).filter(|l| s[l / 64] >> (l % 64) & 1 == 1).map(|l| l as L).collect()))).collect()
}

/// ¿Puede un valor de este tipo apuntar a un local? Lo de una región apunta a su memoria, que está aparte.
fn points(p: &Program, t: T, seen: &mut HashSet<T>) -> bool {
    if !seen.insert(t) { return false; }
    match &p.types[t as usize] {
        TyDef::Slice(_) | TyDef::Gen { .. } | TyDef::Future(_) | TyDef::Held(_) => true,
        TyDef::Closure { caps, .. } => caps.iter().any(|c| c.1 == CapMode::Ref || points(p, c.2, seen)),
        TyDef::List(e) | TyDef::Array(e, _) | TyDef::Raw(e) | TyDef::Shared(e) | TyDef::Common(e) | TyDef::Regional(e) => points(p, *e, seen),
        TyDef::Struct { fields, .. } => fields.iter().any(|f| points(p, f.1, seen)),
        TyDef::Enum { variants, .. } => variants.iter().flat_map(|v| &v.1).any(|t| points(p, *t, seen)),
        _ => false,
    }
}
/// Los locales de `f` a los que puede apuntar lo que guarda cada local. Lo que está en la memoria de una lista no es de un local: no se mueve.
fn roots(p: &Program, f: &Func) -> Vec<BTreeSet<L>> {
    let mut out: Vec<BTreeSet<L>> = vec![BTreeSet::new(); f.locals.len()];
    let borrows = |t: T| points(p, t, &mut HashSet::new());
    // Dónde está un lugar: en un local, o en lo que apunta uno.
    let at = |out: &[BTreeSet<L>], q: &Place| -> BTreeSet<L> {
        let mut t = f.locals[q.base as usize].ty;
        for x in &q.proj {
            t = match (x, &p.types[t as usize]) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => fields[*i as usize].1,
                (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => variants[*v as usize].1[*i as usize],
                (Proj::Index(_) | Proj::At(_), TyDef::Array(e, _)) => *e,
                (Proj::Index(_) | Proj::At(_), TyDef::List(_) | TyDef::Raw(_)) | (_, TyDef::Shared(_) | TyDef::Regional(_)) => return BTreeSet::new(),
                (Proj::Index(_) | Proj::At(_), TyDef::Slice(_)) => return out[q.base as usize].clone(),
                // Lo demás mira lo de otro: puede ser cualquiera de los que conoce.
                _ => return out[q.base as usize].iter().copied().chain((!f.locals[q.base as usize].is_ref).then_some(q.base)).collect(),
            };
        }
        if f.locals[q.base as usize].is_ref { out[q.base as usize].clone() } else { BTreeSet::from([q.base]) }
    };
    loop {
        let mut again = false;
        for i in &f.code {
            let mut more: BTreeSet<L> = BTreeSet::new();
            let take = |more: &mut BTreeSet<L>, out: &[BTreeSet<L>], o: &Opnd| if let Opnd::Local(l) = o { more.extend(&out[*l as usize]); };
            let mut into: Vec<L> = i.dst().into_iter().collect();
            match i {
                Inst::Ref(_, q) | Inst::Peek(_, q) | Inst::Wrap(_, _, q) | Inst::Lock(_, q) => more.extend(at(&out, q).into_iter().chain(out[q.base as usize].iter().copied())),
                Inst::Slice(_, q, ..) => { more.extend(&out[q.base as usize]); let mut whole = q.clone(); whole.proj.push(Proj::At(Opnd::Const(Const::Int(0)))); more.extend(at(&out, &whole)); }
                Inst::Gather(_, all) => for q in all { more.extend(at(&out, q).into_iter().chain(out[q.base as usize].iter().copied())); },
                Inst::Copy(_, q) | Inst::Take(_, q) => more.extend(&out[q.base as usize]),
                Inst::Store(q, o) | Inst::Push(q, o) => { take(&mut more, &out, o); into.push(q.base); }
                Inst::Extend(q, x) => { more.extend(&out[x.base as usize]); into.push(q.base); }
                Inst::MakeStruct(_, v) | Inst::MakeEnum(_, _, v) | Inst::MakeList(_, v) => for o in v { take(&mut more, &out, o); },
                Inst::Raw(_, _, q, v) => { for o in v { take(&mut more, &out, o); } if let Some(q) = q { more.extend(&out[q.base as usize]); into.push(q.base); } }
                Inst::MakeClosure(d, args) | Inst::MakeGen(d, args) | Inst::MakeFuture(d, _, args, _) | Inst::Call(d, _, args) | Inst::CallExt(d, _, args) | Inst::CallC(d, _, args) => {
                    let made = !matches!(i, Inst::Call(..) | Inst::CallExt(..) | Inst::CallC(..));
                    // Una llamada puede dejar lo que recibe en lo que da, o en lo que se le presta, si es de un tipo que guarda lo de otro.
                    let mut keep = vec![];
                    if made || borrows(f.locals[*d as usize].ty) || f.locals[*d as usize].is_ref { keep.push(*d); }
                    for a in args { if let Arg::Ref(q) = a && borrows(f.locals[q.base as usize].ty) { keep.push(q.base); } }
                    if keep.is_empty() { continue; }
                    for a in args { match a { Arg::Val(o) => take(&mut more, &out, o), Arg::Ref(q) => more.extend(at(&out, q).into_iter().chain(out[q.base as usize].iter().copied())) } }
                    into = keep;
                }
                _ => {}
            }
            for d in into { for l in &more { again |= out[d as usize].insert(*l); } }
        }
        if !again { return out; }
    }
}

impl Gen<'_> {
    /// Al entrar en `f`: si ya hay otra, se llama a esa. En una copia no: a esa se entra una vez, para seguir.
    pub(super) fn enter(&self, f: F) -> String {
        if !self.hot.as_ref().is_some_and(|h| h.at.contains_key(&f)) || self.copies.is_some_and(|c| c.contains_key(&f)) { return String::new(); }
        let k = format!("NX_SLOT({})", self.fname(f));
        let func = &self.p.funcs[f as usize];
        if let Some(t) = &func.task {
            let list: String = (0..func.params).chain([t.result]).map(|l| format!("(void*)&{},", self.var(l))).collect();
            return format!(" if(NX_UNLIKELY(NX_SEE({k}.to)!=0)&&!s->at){{void* z0[]={{{list}0}};if(NX_SEE({k}.way)(-1,z0,s,&{k}))return s->head.run(s);}}\n");
        }
        let params = &func.locals[..func.params as usize];
        let types: Vec<String> = params.iter().map(|l| format!("{}{}", self.c(l.ty), if l.is_ref { "*" } else { "" })).collect();
        format!(" if(NX_UNLIKELY(NX_SEE({k}.to)!=0))return (({}(*)({}))NX_SEE({k}.to))({});\n", self.c(func.ret), if types.is_empty() { "void".into() } else { types.join(",") }, (0..params.len()).map(|i| format!("l{i}")).collect::<Vec<_>>().join(","))
    }
    /// Los locales de `list` para otra función: las copias, y dónde está cada uno. Y cómo se recogen después los que pueden apuntar a algo que
    /// mientras ha cambiado de sitio.
    fn hand(&self, list: &[(L, bool)]) -> (String, String, String) {
        let func = &self.p.funcs[self.func as usize];
        let (mut copies, mut at, mut back) = (String::new(), String::new(), String::new());
        for (l, there) in list {
            let (d, v) = (&func.locals[*l as usize], self.var(*l));
            if *there { let _ = write!(at, "(void*)&{v},"); continue; }
            let _ = write!(copies, "{}{} c{l}={v};", self.c(d.ty), if d.is_ref { "*" } else { "" });
            let _ = write!(at, "(void*)&c{l},");
            if d.is_ref || points(self.p, d.ty, &mut HashSet::new()) { let _ = write!(back, "{v}=c{l};"); }
        }
        (copies, at, back)
    }
    /// Sigue en `g` con lo que hay en `z`, y da lo que dé ella.
    fn go_on(&self, g: &str) -> String { format!("{{{} y={{0}};((void(*)(void**,void*)){g})(z,&y);{}}}", self.c(self.p.funcs[self.func as usize].ret), self.leave("y")) }
    /// Sale de la función con ese valor.
    pub(super) fn leave(&self, v: &str) -> String {
        match self.copies.and_then(|c| c.get(&self.func)) {
            None => format!("return {v};"),
            // La que sigue por otra deja el resultado donde le dicen. Si es de un tipo que ha cambiado, no es donde lo esperaba la otra.
            Some(c) => { let r = self.p.funcs[self.func as usize].ret; let o = if c.apart { format!("z[{}]", self.p.funcs[self.func as usize].locals.len()) } else { "o".into() }; format!("{{*({}*){o}={v};return;}}", self.c(r)) }
        }
    }
    /// ¿Puede parar a mitad de `f` para seguir en otra?
    pub(super) fn stops(&self, f: F) -> bool { self.hot.as_ref().is_some_and(|h| h.heads.contains_key(&f) || h.calls.contains_key(&f)) }
    pub(super) fn turns(&self, f: F) -> bool { self.hot.as_ref().is_some_and(|h| h.heads.contains_key(&f)) }
    /// Al empezar una vuelta: si ya hay otra función, se sigue en ella con los locales de esta. Si se está cambiando algo, se espera.
    /// Solo después de haber leído, escrito o esperado (`nx_did`): así un bucle que casi siempre calcula sigue siendo del compilador de C.
    pub(super) fn turn(&mut self, i: usize) {
        let Some(plan) = self.hot.clone() else { return };
        let Some(list) = plan.heads.get(&self.func).and_then(|h| h.get(&i)) else { return };
        let (k, func) = (format!("NX_SLOT({})", self.fname(self.func)), &self.p.funcs[self.func as usize]);
        // De un local al que apunta algo que sigue se da dónde está. De los demás, una copia, y así pueden ir en registros.
        let held: BTreeSet<L> = if self.framed { list.iter().copied().collect() } else { let all = self.roots.get_or_insert_with(|| roots(self.p, func)); list.iter().flat_map(|l| all[*l as usize].iter().copied()).collect() };
        let (copies, at, back) = self.hand(&list.iter().map(|l| (*l, held.contains(l))).collect::<Vec<_>>());
        let follow = if self.framed { format!("if(NX_SEE({k}.way)({i},z,s,&{k}))return s->head.run(s);") } else { format!("void* g=NX_SEE({k}.way)({i},z,0,&{k});if(g){}{back}", self.go_on("g")) };
        let _ = writeln!(self.o, " if(nx_did){{nx_did=0;if(NX_UNLIKELY(NX_SEE({k}.way)!=0)){{{copies}void* z[]={{{at}0}};{follow}}}}}");
    }
    /// Una llamada que puede tardar, `text`: mientras dura, está apuntado qué hay aquí, y al volver se mira si ha cambiado (H3).
    pub(super) fn during(&self, i: usize, text: String) -> String {
        let Some(list) = self.hot.as_ref().and_then(|h| h.calls.get(&self.func)).and_then(|c| c.get(&i)) else { return text };
        let func = &self.p.funcs[self.func as usize];
        // Las que esperan lo dicen ellas (`nx_hot_rest`), y solo mientras espera el sistema: antes y después piden memoria y tocan lo suyo.
        // Un generador no se puede cambiar a medias, pero hay que saber que está ahí.
        if func.generator.is_some() && func.task.is_none() { return format!("{{nx_hot_call q;NX_HOT_IN(q,0,0,0);{text}NX_HOT_OUT(q);}}"); }
        let k = format!("&NX_SLOT({})", self.fname(self.func));
        if self.framed { return format!("{{nx_hot_call q;NX_HOT_IN(q,{k},{},(void**)s);{text}NX_HOT_OUT(q);if(NX_UNLIKELY(q.go!=0))return s->head.run(s);}}", after(i)); }
        let into = list.iter().find(|x| x.1 == Role::Into).map(|x| x.0);
        let (copies, at, back) = self.hand(&list.iter().filter(|x| x.1 != Role::Into).map(|x| (x.0, x.2)).collect::<Vec<_>>());
        let keep = into.map_or(String::new(), |d| format!("if(q.out)*({}{}*)q.out={};", self.c(func.locals[d as usize].ty), if func.locals[d as usize].is_ref { "*" } else { "" }, self.var(d)));
        format!("{{{copies}void* z[]={{{at}0}};nx_hot_call q;NX_HOT_IN(q,{k},{},z);{text}NX_HOT_OUT(q);if(NX_UNLIKELY(q.go!=0)){{if(q.go!=NX_HOT_BACK){{{keep}{}}}{back}}}}}", after(i), self.go_on("q.go"))
    }
    /// ¿No queda en `e` nada que cerrar? Lo demás se puede soltar siempre.
    pub(super) fn calm(&self, t: T, e: &str) -> String {
        let all = |v: Vec<String>| { let v: Vec<String> = v.into_iter().filter(|x| x != "1").collect(); if v.is_empty() { "1".to_owned() } else { format!("({})", v.join("&&")) } };
        if !closes(&self.p.types, t) { return "1".into(); }
        match self.def(t) {
            TyDef::Resource(_) => format!("!{e}.id"),
            TyDef::Struct { close: true, .. } | TyDef::Enum { close: true, .. } => format!("!{e}.vivo"),
            TyDef::Struct { fields, .. } => all(fields.iter().enumerate().map(|(i, f)| self.calm(f.1, &format!("{e}.f{i}"))).collect()),
            TyDef::Enum { variants, .. } => all(variants.iter().enumerate().map(|(v, p)| { let c = all(p.1.iter().enumerate().map(|(i, t)| self.calm(*t, &format!("{e}.u.v{v}.f{i}"))).collect()); if c == "1" { c } else { format!("({e}.tag!={v}||{c})") } }).collect()),
            TyDef::Closure { caps, .. } => all(caps.iter().enumerate().filter(|c| c.1.1 == CapMode::Own).map(|(i, c)| self.calm(c.2, &format!("{e}.c{i}"))).collect()),
            TyDef::List(_) => format!("!{e}.n"),
            TyDef::Gen { .. } | TyDef::Future(_) | TyDef::Handle { .. } | TyDef::Shared(_) | TyDef::Common(_) | TyDef::Held(_) => format!("!{e}"),
            _ => "0".into(),
        }
    }
}

const RUNTIME: &str = include_str!("../../rt/nx_hot.h");
/// Lo que va delante de una biblioteca que se carga.
const GUEST: &str = "#define NX_HOT\n#define NX_GUEST\n#ifdef _WIN32\n#define NX_EXPORT __declspec(dllexport)\n#else\n#define NX_EXPORT __attribute__((visibility(\"default\")))\n#endif\n#include <stdbool.h>\n";
const CALLER: &str = "#define nx_caller NX_OF(19, nx_u64)\n";

/// Lo que lleva un ejecutable que se puede cambiar: delante de la biblioteca de C, detrás de ella, y al empezar el programa.
pub(super) const BEFORE: &str = "#define NX_HOT\n";
pub(super) const START: &str = "nx_hot_start();";
pub(super) fn host(p: &Program, externs: &BTreeSet<String>) -> String {
    let list: String = externs.iter().map(|n| format!("(void*){n},")).chain(symbols(p).into_iter().map(|s| format!("(void*){},", s.1))).collect();
    format!("static void* const nx_hot_ext[]={{{list}0}};\n{RUNTIME}")
}
/// Las funciones de librerías de C, por su nombre de verdad, y una de las formas de nombrarlas.
fn symbols(p: &Program) -> BTreeMap<String, String> { Gen::new(p).symbols().into_iter().map(|(name, symbol)| (symbol, name)).collect() }
/// La lista de los sitios, y con qué nombre se encuentra lo que hace falta para cambiarlo.
pub(super) fn table(p: &Program, plan: &Plan, id: &str, how: &str) -> String {
    let g = Gen::new(p);
    let list: String = plan.slots.iter().map(|f| format!("&NX_SLOT({}),", g.fname(*f))).collect();
    let runs = runs(p, plan, &|_| true);
    // Si las funciones están en otro archivo, aquí solo se nombran.
    let names: String = if how.is_empty() { plan.slots.iter().filter_map(|f| p.funcs[*f as usize].task.map(|_| format!("nx_bool {}(void*);void e{f}(void*);\n", g.fname(*f)))).collect() } else { String::new() };
    format!("{names}{how}nx_hot_slot* const nx_hot_all[]={{{list}0}};\n{how}const nx_hot_run nx_hot_mine[]={{{runs}{{0,0,0}}}};\n{how}const char nx_hot_id[]=\"{id}\";\n")
}
/// De quién es cada marco.
fn runs(p: &Program, plan: &Plan, has: &dyn Fn(F) -> bool) -> String {
    let g = Gen::new(p);
    plan.slots.iter().enumerate().filter(|(_, f)| p.funcs[**f as usize].task.is_some() && has(**f)).map(|(i, f)| format!("{{{i},(void*){},(void*)e{f}}},", g.fname(*f))).collect()
}
/// Lo que declara cada sitio.
pub(super) fn slots(p: &Program, plan: &Plan, how: &str) -> String { let g = Gen::new(p); plan.slots.iter().map(|f| format!("{how}nx_hot_slot NX_SLOT({});\n", g.fname(*f))).collect() }

/// Una parte del programa en marcha: el ejecutable o lo que trajo un cambio. De cada una se guarda solo lo que lleva, porque un programa que se está
/// escribiendo cambia cientos de veces. Sus funciones y sus tipos tienen el número del programa que había entonces, y detrás van las funciones que se
/// escribieron para seguir en un bucle, con sus tipos.
pub struct Part {
    /** Con las que llaman, aunque no hayan hecho falta: el valor de una constante, por ejemplo, ya está puesto. */ pub(super) funcs: BTreeMap<F, Arc<Func>>,
    /** Las que lleva y tienen sitio, y cuál. */ pub(super) slots: Vec<(usize, F)>, pub(super) heads: HashMap<F, HashMap<usize, Vec<L>>>, pub(super) calls: HashMap<F, BTreeMap<usize, Given>>,
    /** De las de detrás: de cuál son copia. */ of: HashMap<F, F>, pub(super) copies: Copies,
    /** Cuántos tipos son del programa; los de detrás, de esas copias. */ pub(super) limit: T, /** Los que usan sus funciones, con otro número: el que dice `small`. */ pub(super) defs: Vec<TyDef>, small: HashMap<T, T>,
}
/// Lo mismo, salvo en qué línea está escrito.
fn like(a: &Func, b: &Func) -> bool {
    (a.params, a.ret, a.generator, a.task) == (b.params, b.ret, b.generator, b.task) && a.code == b.code
        && a.locals.len() == b.locals.len() && a.locals.iter().zip(&b.locals).all(|(x, y)| (x.ty, x.is_ref, &x.name) == (y.ty, y.is_ref, &y.name))
}
impl Part {
    /// `has`: si la lleva. Las que ya están en otra de `before` no se guardan dos veces.
    fn new(all: &Program, limit: usize, plan: &Plan, before: &[Part], has: &dyn Fn(F) -> bool, of: HashMap<F, F>, copies: &Copies) -> Part {
        let mut funcs: BTreeMap<F, Arc<Func>> = BTreeMap::new();
        let mut todo: Vec<F> = (0..all.funcs.len() as F).filter(|f| has(*f)).collect();
        while let Some(i) = todo.pop() {
            if funcs.contains_key(&i) { continue; }
            let f = &all.funcs[i as usize];
            todo.extend(f.code.iter().filter_map(|x| if let Inst::Call(_, g, _) | Inst::Static(_, g) = x { Some(*g) } else { None }));
            let known = before.iter().rev().find_map(|p| p.funcs.get(&i)).filter(|g| like(g, f)).cloned();
            funcs.insert(i, known.unwrap_or_else(|| { let mut f = f.clone(); f.locs = vec![]; f.into() }));
        }
        let (mut defs, mut small, mut todo): (Vec<TyDef>, HashMap<T, T>, Vec<T>) = Default::default();
        let mut put = |t: T, todo: &mut Vec<T>| *small.entry(t).or_insert_with(|| { todo.push(t); todo.len() as T - 1 });
        for f in funcs.values() { for l in &f.locals { put(l.ty, &mut todo); } }
        while let Some(t) = todo.get(defs.len()).copied() {
            let mut d = all.types[t as usize].clone();
            crate::hot::parts(&mut d, &mut |x| *x = put(*x, &mut todo));
            defs.push(d);
        }
        Part {
            slots: plan.slots.iter().copied().enumerate().filter(|x| has(x.1)).collect(),
            heads: plan.heads.iter().filter(|x| has(*x.0)).map(|(f, h)| (*f, h.clone())).collect(), calls: plan.calls.iter().filter(|x| has(*x.0)).map(|(f, c)| (*f, c.clone())).collect(),
            copies: copies.iter().filter(|x| has(*x.0)).map(|(f, c)| (*f, c.clone())).collect(), of, limit: limit as T, defs, small, funcs,
        }
    }
    pub(super) fn origin(&self, f: F) -> F { self.of.get(&f).copied().unwrap_or(f) }
    /// El número en `defs` de un tipo de los locales de sus funciones.
    pub(super) fn def(&self, t: T) -> T { self.small[&t] }
    /// Las funciones que ya no son lo que hacen: porque han cambiado, o porque llaman a una así que no tiene sitio donde mirarlo.
    fn stale(&self, past: &BTreeMap<F, F>) -> HashSet<F> {
        let mut old: HashSet<F> = self.funcs.keys().copied().filter(|f| past.contains_key(&self.origin(*f))).collect();
        let looks: HashSet<F> = self.slots.iter().map(|x| x.1).collect();
        loop {
            let mut again = false;
            for (i, f) in &self.funcs {
                if old.contains(i) { continue; }
                let bad = |x: &Inst| match x {
                    Inst::Call(_, g, _) => old.contains(g) && !looks.contains(g),
                    Inst::Static(_, g) => old.contains(g),
                    Inst::MakeGen(l, _) => matches!(self.defs[self.def(f.locals[*l as usize].ty) as usize], TyDef::Gen { func, .. } if old.contains(&func)),
                    Inst::Next(_, q) => gen_of(&self.defs, self.def(f.locals[q.base as usize].ty), q).is_some_and(|g| old.contains(&g)),
                    _ => false,
                };
                if f.code.iter().any(bad) { old.insert(*i); again = true; }
            }
            if !again { return old; }
        }
    }
}
/// Lo que hace falta para escribir el siguiente cambio.
pub struct Session { parts: Vec<Part>, /** Las funciones de la biblioteca de C que lleva el ejecutable. */ externs: Vec<String>, /** Y las de otras librerías de C, detrás. */ symbols: Vec<String>, threads: bool }

/// Una copia de una función que empieza en uno de sus bucles, con los locales que son de otra y dónde vienen.
#[derive(Clone, Debug, Default)]
pub struct Copy { /** Cuáles vienen de fuera, y en qué sitio. */ pub from: Vec<(usize, L)>, /** Si vienen todos, cada uno en el suyo, por dónde se puede entrar (H3). */ pub into: Option<Vec<usize>>, /** El resultado es de un tipo que ha cambiado. */ pub apart: bool }
pub(super) type Copies = HashMap<F, Copy>;
/// Un paso: a qué copia, o por qué no se puede.
type Way = Result<F, String>;

/// Escribe en `all` una copia de `f` que empieza en `at`, con su propio marco si es `async`. `None`: se podrá entrar por varios sitios.
pub(super) fn copy(all: &mut Program, f: F, at: Option<usize>) -> F {
    let g = all.funcs.len() as F;
    let mut new = all.funcs[f as usize].clone();
    new.name += " (sigue)";
    if let Some(at) = at {
        for x in &mut new.code { match x { Inst::Jump(t) => *t += 1, Inst::Br(_, a, b) => { *a += 1; *b += 1; } _ => {} } }
        new.code.insert(0, Inst::Jump(at as u32 + 1));
        new.locs.insert(0, new.locs.get(at).copied().unwrap_or_default());
    }
    if new.task.is_none() { new.params = 0; }
    let closer = new.task.and_then(|t| t.closer);
    if let Some(t) = &mut new.task { t.closer = closer.map(|_| g + 1); }
    all.funcs.push(new);
    if let Some(c) = closer {
        let mut c = all.funcs[c as usize].clone();
        let mut own: HashMap<T, T> = HashMap::new();
        for l in &mut c.locals {
            let mut d = all.types[l.ty as usize].clone();
            if let TyDef::Gen { func, .. } = &mut d && *func == f { *func = g; l.ty = *own.entry(l.ty).or_insert_with(|| { all.types.push(d); all.types.len() as T - 1 }); }
        }
        all.funcs.push(c);
    }
    g
}
/// Apunta que `g` es copia de `f`, y que lo que suelta su marco es copia de lo que suelta el de `f`: un marco es igual al otro. Con su propio número
/// se confundiría con la función del programa siguiente que lo tenga.
pub(super) fn whose(all: &Program, g: F, f: F, of: &mut HashMap<F, F>) {
    of.insert(g, f);
    let closer = |x: F| all.funcs[x as usize].task.and_then(|t| t.closer);
    if let (Some(c), Some(d)) = (closer(g), closer(f)) { of.insert(c, d); }
}

impl Session {
    /// El programa de un ejecutable, que se construyó con el mismo.
    pub fn new(p: &Program) -> Session {
        let pieces = pieces(p, Start::Main, &[], false, None);
        Session { externs: pieces.externs.iter().cloned().collect(), symbols: symbols(p).into_keys().collect(), threads: !pieces.threads().is_empty(), parts: vec![Part::new(p, p.types.len(), &Plan::new(p), &[], &|_| true, HashMap::new(), &HashMap::new())] }
    }
    /// Ya está cargada.
    pub fn loaded(&mut self, part: Part) { self.parts.push(part); }
    /// La biblioteca que pone en marcha `p`. `past`: cuál es ahora cada función que ya no es la última. `say`: el aviso de que una función sigue con lo
    /// de antes, y por qué. `None`: en lo que hay en marcha no cambia nada.
    /// `types`: los que cambian, y qué se hace con sus valores.
    pub fn change(&self, p: &Program, past: &BTreeMap<F, F>, types: Option<&Arc<crate::morph::Plan>>, say: &dyn Fn(&str, &str) -> String) -> Result<Option<(String, Part)>, String> {
        let last = |f: F| past.get(&f).copied().unwrap_or(f);
        let mut all = p.clone();
        let (mut copies, mut of): (Copies, HashMap<F, F>) = Default::default();
        // En qué sitio, de qué función, y por cada bucle, los tipos de lo que se da y a dónde se va. El que no es un bucle: `-1`.
        struct Link<'a> { part: usize, slot: usize, old: &'a Func, to: F, ways: Vec<(i64, Vec<L>, Way)> }
        let mut links: Vec<Link> = vec![];
        let mut seen: HashMap<(F, usize, Vec<(usize, L)>), F> = HashMap::new();
        for (n, part) in self.parts.iter().enumerate() {
            let old = part.stale(past);
            for (k, f) in part.slots.iter().filter(|x| old.contains(&x.1)) {
                let (func, to) = (&part.funcs[f], last(part.origin(*f)));
                let mut ways = vec![];
                // Una que tiene valores de los que cambian no sigue así: pasa con ellos, o no pasa nada.
                let moved = |t: T| types.is_some_and(|c| t < part.limit && c.touched.get(t as usize) == Some(&true));
                let whole = func.locals.iter().any(|l| moved(l.ty));
                // Muchos cambios dejan muchas versiones en marcha, y casi todas siguen en el mismo sitio y con lo mismo.
                let mut make = |at: usize, pairs: Vec<(usize, L)>| { if let Some(g) = seen.get(&(to, at, pairs.clone())) { return *g; } let g = copy(&mut all, to, Some(at)); whose(&all, g, to, &mut of); seen.insert((to, at, pairs.clone()), g); copies.insert(g, Copy { from: pairs, into: None, apart: false }); g };
                if let (Some(a), Some(b)) = (&func.task, &p.funcs[to as usize].task) && !func.locals[..func.params as usize].iter().chain([&func.locals[a.result as usize]]).any(|l| moved(l.ty)) {
                    let given: Vec<L> = (0..func.params).chain([a.result]).collect();
                    let pairs = (0..func.params).chain([b.result]).enumerate().collect();
                    ways.push((-1, given, Ok(make(0, pairs))));
                }
                if !whole && let Some(heads) = part.heads.get(f) {
                    let sure = sure(func, &heads.keys().copied().collect::<Vec<_>>());
                    let mut today = Func::clone(func);
                    // A quién llama, visto desde hoy: así se sabe si lo de antes del bucle es lo mismo.
                    for x in &mut today.code { x.renumber(&|t| t, &|g| last(part.origin(g))); }
                    let found = entries(&today, &p.funcs[to as usize]);
                    let mut heads: Vec<_> = heads.iter().collect();
                    heads.sort_by_key(|h| h.0);
                    for (h, given) in heads {
                        let way = found.get(h).cloned().unwrap_or_else(|| Err("no se sabe por dónde seguir".into())).and_then(|x| {
                            if let Some(m) = x.must.iter().find(|m| !sure[h].contains(&m.0) || !given.contains(&m.0)) { return Err(format!("el bucle usa `{}`, que se crea antes de entrar en él", m.1)); }
                            let mut pairs: Vec<(usize, L)> = x.pairs.iter().filter_map(|q| Some((given.iter().position(|l| *l == q.0)?, q.1))).collect();
                            pairs.sort_by_key(|q| q.1);
                            Ok(make(x.to, pairs))
                        });
                        ways.push((*h as i64, given.clone(), way));
                    }
                }
                links.push(Link { part: n, slot: *k, old: &**func, to, ways });
            }
        }
        let points = types.map(|c| super::alive::points(&self.parts, c, p, past, &mut all, &mut copies, &mut of));
        if links.is_empty() && points.is_none() { return Ok(None); }

        // Las que ya son otras no van.
        let mut plan = Plan::new(&all);
        plan.slots.retain(|f| !past.contains_key(f));
        plan.at = plan.slots.iter().enumerate().map(|(i, f)| (*f, i)).collect();
        let plan = Arc::new(plan);
        let mut g = Gen::new(&all);
        g.copies = Some(&copies);
        g.hot = Some(plan.clone());
        let mut funcs = g.functions();
        let from = funcs.len();
        // Cada paso y cada aviso, una vez.
        let (mut ways, mut notes): (HashMap<String, String>, Vec<String>) = Default::default();
        let (mut list, mut ends): (String, Vec<String>) = Default::default();
        for link in &links {
            let mut o = String::from("{(void)z;(void)s;(void)k;switch(h){");
            let short = short_name(&link.old.name).trim_end_matches(" (sigue)").to_owned();
            for (h, given, way) in &link.ways {
                let _ = write!(o, "case {h}:{{");
                let mut stop = |when: &str, why: &str| { let text = say(&short, why); let k = notes.iter().position(|n| *n == text).unwrap_or_else(|| { notes.push(text); notes.len() - 1 }); format!("if({when}){{nx_host->keeps(nx_note{k});return 0;}}") };
                let to = match way { Ok(to) => *to, Err(why) => { let _ = write!(o, "{}}}", stop("1", why)); continue; } };
                let pairs = &copies[&to].from;
                for (i, l) in given.iter().enumerate() {
                    let d = &link.old.locals[*l as usize];
                    if d.is_ref || !g.droppable(d.ty) || pairs.iter().any(|q| q.0 == i) { continue; }
                    let c = g.calm(d.ty, &format!("(*({}*)z[{i}])", g.c(d.ty)));
                    if c != "1" { o += &stop(&format!("!{c}"), &match &d.name { Some(n) => format!("la función nueva no tiene `{n}`, y hay que cerrarlo"), None => "el bucle tiene a medias algo que hay que cerrar".into() }); }
                }
                let func = &all.funcs[to as usize];
                if func.task.is_some() {
                    let set: String = pairs.iter().map(|(i, l)| { let d = &func.locals[*l as usize]; format!("g->l{l}=({}*{})z[{i}];", g.c(d.ty), if d.is_ref { "*" } else { "" }) }).collect();
                    let _ = write!(o, "G{to}* g=(G{to}*)nx_zalloc(sizeof(G{to}));{set}g->head.run={};g->head.drop=e{to};return nx_host->wrap(s,&g->head,0);}}", g.fname(to));
                } else { let _ = write!(o, "return (void*){};}}", g.fname(to)); }
            }
            o += "default:return 0;}}\n";
            let name = ways.entry(o).or_insert_with_key(|o| { let name = format!("nw{}", funcs.len() - from); funcs.push(Function { signature: format!("void* {name}(int h,void** z,void* s,nx_hot_slot* k)"), name: name.clone(), body: o.clone() }); name });
            let mut end = |x: String| ends.iter().position(|e| *e == x).unwrap_or_else(|| { ends.push(x); ends.len() - 1 });
            let _ = write!(list, "{{{},{},{},{}}},", link.part, link.slot, end(format!("(void*){}", g.fname(link.to))), end(format!("(void*){name}")));
        }
        let ends = ends.join(",");
        let tables = points.as_ref().map_or(String::new(), |x| super::alive::tables(&mut g, &mut funcs, x, types.unwrap(), &plan));
        let to = funcs.len();
        let pieces = g.finish(funcs, String::new());
        if !self.threads && !pieces.threads().is_empty() { return Err("ahora reparte tareas entre hilos, y el ejecutable se hizo sin eso".into()); }
        let (names, externs) = declared(&pieces).ok_or("falta una función de la biblioteca de C")?;
        let split = Split { stable: pieces.funcs.iter().map(|f| f.name.clone()).collect(), names, externs, pieces: &pieces, hot: None, program: &all };

        // Lo que hace falta: los pasos, las nuevas de cada sitio y todo lo que llaman.
        let mut need: BTreeSet<Id> = (from..to).map(Id::Func).collect();
        let mut todo: Vec<Id> = need.iter().copied().collect();
        let ask = |text: &str, need: &mut BTreeSet<Id>, todo: &mut Vec<Id>| words(text, |w, _| if let Some(id) = split.names.get(w) && need.insert(*id) { todo.push(*id); });
        ask(&ends, &mut need, &mut todo);
        ask(&tables, &mut need, &mut todo);
        while let Some(id) = todo.pop() {
            match id {
                Id::Forward(i) => if let Some(t) = pieces.forwards[i].0.iter().find_map(|n| pieces.types.get(n)) { need.insert(Id::Type(*t)); ask(&pieces.type_list[*t], &mut need, &mut todo); },
                Id::Text(i) => ask(&pieces.strings[i].1, &mut need, &mut todo),
                Id::Foreign(i) => ask(&pieces.foreign[i].1, &mut need, &mut todo),
                Id::Helper(i) => { let h = &pieces.helpers[i]; ask(&h.signature, &mut need, &mut todo); ask(&h.body, &mut need, &mut todo); }
                Id::Func(i) => { let f = &pieces.funcs[i]; ask(&f.signature, &mut need, &mut todo); ask(&f.body, &mut need, &mut todo); }
                Id::Type(_) | Id::Extern(_) => {}
            }
        }
        let externs: Vec<String> = pieces.externs.iter().cloned().collect();
        let (mut lent, mut own): (Vec<(usize, usize)>, Vec<usize>) = (vec![], vec![]);
        for id in &need { if let Id::Extern(i) = id { match self.externs.iter().position(|n| *n == externs[*i]).filter(|_| points.is_none() || keeps_state(&externs[*i])) { Some(k) => lent.push((*i, k)), None => own.push(*i) } } }
        for i in &own { if keeps_state(&externs[*i]) { return Err(format!("ahora usa `{}` de la biblioteca, que este ejecutable no lleva", externs[*i].trim_start_matches("nx_"))); } }

        // Las de otras librerías de C, que ya están en el programa.
        let names: HashMap<String, String> = Gen::new(&all).symbols().into_iter().collect();
        let mut outside: Vec<(&str, usize)> = vec![];
        for id in &need { if let Id::Foreign(i) = id {
            let (name, symbol) = (&pieces.foreign[*i].0, &names[&pieces.foreign[*i].0]);
            outside.push((name, self.externs.len() + self.symbols.iter().position(|s| s == symbol).ok_or_else(|| format!("ahora llama a `{symbol}` de una librería de C, que este ejecutable no lleva"))?));
        } }

        // Con valores que convertir, un fallo no puede ir a parar al programa: lo que se puede, va aquí.
        let mut out = format!("{GUEST}{}{}static const char* const* nx_files;\n{CORE}{CALLER}", if points.is_some() { "#define NX_ALIVE\n" } else { "" }, pieces.threads());
        if !own.is_empty() {
            for e in &externs { let _ = writeln!(out, "#define NX_USE_{}", e.trim_start_matches("nx_")); }
            out.push_str(STD);
        }
        let mut w = Writer { split: &split, out, names: HashMap::new(), lent: lent.iter().map(|x| x.0).collect() };
        for id in &need {
            match id {
                Id::Forward(i) => w.line(&pieces.forwards[*i].1, ""),
                Id::Type(i) => w.line(&pieces.type_list[*i], ""),
                Id::Text(i) => w.line(&pieces.strings[*i].1, ""),
                Id::Foreign(i) => { let (name, text) = &pieces.foreign[*i]; let text = text.lines().next().unwrap_or("").trim_start_matches("extern "); w.line(&format!("static {}", text[..text.rfind(" NX_SYMBOL(").unwrap_or(text.len())].replacen(&format!(" {name}("), &format!(" (*{name})("), 1)), ";"); }
                Id::Helper(i) => w.line(&format!("static {}", pieces.helpers[*i].signature), ";"),
                Id::Func(i) => w.line(&format!("static {}", pieces.funcs[*i].signature), ";"),
                Id::Extern(i) => if lent.iter().any(|x| x.0 == *i) { let d = split.externs[*i].replacen(&externs[*i], &format!("(*nxh_{})", &externs[*i][3..]), 1); w.line(&format!("static {d}"), ";"); },
            }
        }
        for f in &plan.slots { if need.contains(&Id::Func(*f as usize)) { w.line(&format!("static nx_hot_slot NX_SLOT({});", pieces.funcs[*f as usize].name), ""); } }
        // El sitio de una que no va aquí no se usa.
        let all_slots: String = plan.slots.iter().map(|f| if need.contains(&Id::Func(*f as usize)) { format!("&NX_SLOT({}),", pieces.funcs[*f as usize].name) } else { "&nx_hot_none,".into() }).collect();
        w.line(&format!("static nx_hot_slot nx_hot_none;static nx_hot_slot* const nx_hot_all[]={{{all_slots}0}};"), "");
        w.line(&format!("static const nx_hot_run nx_hot_mine[]={{{}{{0,0,0}}}};", runs(&all, &plan, &|f| need.contains(&Id::Func(f as usize)) && split.names.get(format!("e{f}").as_str()).is_some_and(|e| need.contains(e)))), "");
        if points.is_some() { w.out += super::alive::before(); }
        for (k, n) in notes.iter().enumerate() { let _ = writeln!(w.out, "static const char nx_note{k}[]={};", c_string(n)); }
        for id in &need { if let Id::Helper(i) = id { let h = &pieces.helpers[*i]; w.line(&format!("static {}", h.signature), ""); w.line(&h.body, ""); } }
        for id in &need { if let Id::Func(i) = id { let f = &pieces.funcs[*i]; w.line(&format!("static {}", f.signature), ""); w.line(&f.body, ""); } }
        w.line(&format!("static const nx_hot_link nx_links[]={{{list}{{0,0,0,0}}}};"), "");
        w.line(&format!("static void* const nx_ends[]={{{ends}{}0}};", if ends.is_empty() { "" } else { "," }), "");
        w.line(&tables, "");
        let mut out = w.out;
        if points.is_some() { out += super::alive::behind(); }
        out += &pieces.files.replace("nx_files[]", "nx_names[]");
        let take: String = lent.iter().map(|(i, k)| format!("*(void**)&nxh_{}=h->ext[{k}];", &externs[*i][3..])).chain(outside.iter().map(|(name, k)| format!("*(void**)&{name}=h->ext[{k}];"))).collect();
        let _ = writeln!(out, "static const nx_hot_gen nx_gen={{nx_names,{{nx_hot_all,nx_hot_mine}},nx_links,nx_ends,{},{}}};\nNX_EXPORT const nx_hot_gen* nx_hot_begin(const nx_hot_host* h){{nx_host=h;nx_files=nx_names;{take}return &nx_gen;}}", links.len(), if points.is_some() { "na_change" } else { "0" });
        let has: Vec<bool> = (0..all.funcs.len()).map(|i| need.contains(&Id::Func(i))).collect();
        let part = Part::new(&all, p.types.len(), &plan, &self.parts, &|f| has[f as usize], of, &copies);
        Ok(Some((out, part)))
    }
}

/// ¿Guarda algo entre una llamada y otra una función de la biblioteca de C? Entonces no puede haber dos copias.
fn keeps_state(name: &str) -> bool {
    // Cada trozo de `nx_*.h` que empieza en la primera columna, con lo que declara y lo que nombra.
    static STATE: std::sync::OnceLock<HashMap<&'static str, bool>> = std::sync::OnceLock::new();
    STATE.get_or_init(|| {
        let mut parts: Vec<(&str, &str)> = vec![];
        let mut at = vec![];
        for (i, _) in STD.match_indices("\nstatic ") { at.push(i + 1); }
        at.push(STD.len());
        let mut kept: HashSet<&str> = HashSet::new();
        for w in at.windows(2) {
            let text = &STD[w[0]..w[1]];
            let head = &text[..text.find(['(', '=', ';', '{']).unwrap_or(text.len())];
            let name = head.trim_end().rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
            if text[head.len()..].starts_with('(') { parts.push((name, text)); }
            // Una variable. Las que comparte el ejecutable van con `NX_OWN`.
            else if !head.contains("const ") { for n in text[..text.find('\n').unwrap_or(text.len())].split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|n| n.starts_with("nx_")) { kept.insert(n); } if let Some(n) = text.split_once('}').map(|x| x.1) { for n in n[..n.find('\n').unwrap_or(n.len())].split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|n| n.starts_with("nx_")) { kept.insert(n); } } }
        }
        let mut bad: HashMap<&'static str, bool> = parts.iter().map(|p| (p.0, false)).collect();
        loop {
            let mut again = false;
            for (name, text) in &parts {
                if bad[name] { continue; }
                let hit = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| kept.contains(w) || w != *name && bad.get(w) == Some(&true));
                if hit { bad.insert(name, true); again = true; }
            }
            if !again { return bad; }
        }
    }).get(name).copied().unwrap_or(true)
}
