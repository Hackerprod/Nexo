//! Lo que necesita un ejecutable para cambiar un tipo con valores vivos (F0-D17 §7, H3): qué hay en cada sitio donde puede estar parado el programa,
//! cómo es cada tipo antes y ahora, y por dónde sigue cada función a medias. Quien lo hace es `rt/nx_alive.h`, y qué se puede lo dice `morph.rs`.
use super::hot::*;
use super::*;
use crate::hot::{closes, link_at, loops, needed};
use crate::morph::{At, How, Plan as Change, spread};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) const ENGINE: &str = include_str!("../../rt/nx_alive.h");
const MARK: &str = "/* ---- Aquí van las tablas ---- */\n";
pub(super) fn before() -> &'static str { &ENGINE[..ENGINE.find(MARK).expect("la marca")] }
pub(super) fn behind() -> &'static str { &ENGINE[ENGINE.find(MARK).expect("la marca")..] }

const REF: u32 = 1; const DROP: u32 = 2; const IDLE: u32 = 4; const INTO: u32 = 8; const PIN: u32 = 16; const TORN: u32 = 32; const ALIAS: u32 = 64; const LATE: u32 = 128;
/// El resultado de una llamada `async` que ya acabó.
const DONE: i64 = -1_000_000_000;

struct Row { t: T, flags: u32, z: i32, l: L, to: i32, off: u64 }
struct Point { part: usize, slot: usize, h: i64, rows: Vec<Row>, cross: Option<F>, entry: i64, next: i64, busy: u8, why: Option<String>, calm: Vec<(usize, T, String)> }
pub(super) struct Points { all: Vec<Point>, cares: Vec<(usize, usize)>, /** Los tipos de ahora que son otros. */ fresh: HashSet<T>, /** Los que apuntan a algo. */ deep: Vec<bool> }

/// Dónde está cada local en el marco de una función `async`, y si lo que hay es dónde está en el de otra.
fn offsets(p: &Program, copies: &Copies, f: F) -> Vec<(u64, bool)> {
    let func = &p.funcs[f as usize];
    let mut at = 36u64;
    func.locals.iter().enumerate().map(|(l, d)| {
        let alias = copies.get(&f).is_some_and(|c| c.into.is_some() || c.from.iter().any(|x| x.1 as usize == l));
        let (size, align) = if alias || d.is_ref { (8, 8) } else { layout(&p.types, d.ty) };
        at = at.next_multiple_of(align) + size;
        (at - size, alias)
    }).collect()
}
/// En qué instrucciones puede tener cada local una parte que ya se ha movido a otro sitio.
fn torn(p: &Program, f: &Func, who: &dyn Fn(T) -> bool) -> Vec<HashSet<L>> {
    let part = |q: &Place| !q.proj.is_empty() && !f.locals[q.base as usize].is_ref && who(f.locals[q.base as usize].ty) && q.proj.iter().all(|x| matches!(x, Proj::Field(_) | Proj::Payload(..)));
    let mut at = vec![HashSet::new(); f.code.len() + 1];
    if !f.code.iter().any(|i| matches!(i, Inst::Take(_, q) if part(q) && p.needs_drop(f.locals[i.dst().unwrap() as usize].ty))) { return at; }
    loop {
        let mut again = false;
        for (i, x) in f.code.iter().enumerate() {
            let mut s = at[i].clone();
            if let Some(d) = x.dst() { s.remove(&d); }
            if let Inst::Store(q, _) | Inst::Drop(q) = x && q.proj.is_empty() { s.remove(&q.base); }
            if let Inst::Take(d, q) = x { if part(q) && p.needs_drop(f.locals[*d as usize].ty) { s.insert(q.base); } else if q.proj.is_empty() { if s.remove(&q.base) { s.insert(*d); } } }
            let to: [Option<usize>; 2] = match x { Inst::Jump(t) => [Some(*t as usize), None], Inst::Br(_, a, b) => [Some(*a as usize), Some(*b as usize)], Inst::Ret(_) | Inst::Fault(_) => [None, None], _ => [Some(i + 1), None] };
            for t in to.into_iter().flatten() { for l in &s { again |= at[t].insert(*l); } }
        }
        if !again { return at; }
    }
}

/// Lo que hay en cada sitio de lo que ya está en marcha, y las funciones nuevas para seguir por en medio, que se añaden a `all`.
pub(super) fn points(parts: &[Part], change: &Change, p: &Program, past: &BTreeMap<F, F>, all: &mut Program, copies: &mut Copies, of: &mut HashMap<F, F>) -> Points {
    let last = |f: F| past.get(&f).copied().unwrap_or(f);
    let known = change.touched.len();
    let moved = |t: T| (t as usize) < known && change.touched[t as usize];
    let fresh: HashSet<T> = (0..known as T).filter(|t| moved(*t) && change.now[*t as usize] != *t).map(|t| change.now[t as usize]).collect();
    // Los que apuntan a algo, o tienen una llamada `async`: hay que mirar dentro aunque no cambien.
    let deep = spread(p, p.types.iter().enumerate().filter(|(_, d)| match d {
        TyDef::Slice(_) | TyDef::Future(_) => true,
        TyDef::Closure { caps, .. } => caps.iter().any(|c| c.1 == CapMode::Ref),
        TyDef::Gen { func, .. } => p.funcs[*func as usize].locals.iter().any(|l| l.is_ref),
        _ => false,
    }).map(|x| x.0 as T).collect());
    let now = |t: T| if (t as usize) < known { change.now[t as usize] } else { t };
    let mut out = Points { all: vec![], cares: vec![], fresh, deep };
    // Una por cada función en la que se sigue, con todos los sitios por los que se puede entrar.
    let mut made: BTreeMap<F, F> = BTreeMap::new();
    for (n, part) in parts.iter().enumerate() {
        let limit = part.types as T;
        let moved = |t: T| t < limit && moved(t);
        for (k, f) in part.plan.slots.iter().enumerate().filter(|(_, f)| part.own.contains(f)) {
            let func = &part.program.funcs[*f as usize];
            let uses = func.locals.iter().any(|l| moved(l.ty));
            let cares = |l: L| { let d = &func.locals[l as usize]; d.is_ref || moved(d.ty) || d.ty < limit && out.deep[d.ty as usize] };
            if !uses && !(0..func.locals.len() as L).any(cares) { continue; }
            let framed = func.task.is_some();
            // Dónde puede estar parada: el número del sitio, la instrucción, y lo que hay.
            let mut places: Vec<(i64, usize, At, Vec<(L, u32, i32)>)> = vec![];
            let ends = loops(func);
            let role = |r: Role| match r { Role::Value => 0, Role::Drop => DROP, Role::Held => IDLE, Role::Into => INTO };
            if let Some(heads) = part.plan.heads(*f) {
                let need = needed(func, &heads.keys().copied().collect::<Vec<_>>());
                for (h, given) in heads {
                    let end = ends.iter().find(|l| l.0 == *h).expect("un bucle").1;
                    places.push((*h as i64, end, At::Here, given.iter().enumerate().map(|(i, l)| (*l, if need[h].0.contains(l) { 0 } else if need[h].1.contains(l) { DROP } else { 0 }, i as i32)).collect()));
                }
            }
            if let Some(calls) = part.plan.calls(*f) {
                for (i, given) in calls {
                    let mut z = -1;
                    let mut rows: Vec<(L, u32, i32)> = given.iter().map(|(l, r, _)| { if *r != Role::Into { z += 1; } (*l, role(*r), if *r == Role::Into { -1 } else { z }) }).collect();
                    if let Inst::CallExt(_, name, args) = &func.code[*i] && waits(name) { for a in args { if let Arg::Ref(q) = a && let Some(r) = rows.iter_mut().find(|r| r.0 == q.base) { r.1 |= PIN; } } }
                    if let Inst::CallC(_, _, args) = &func.code[*i] { for a in args { if let Arg::Ref(q) = a && let Some(r) = rows.iter_mut().find(|r| r.0 == q.base) { r.1 |= PIN; } } }
                    places.push((after(*i), i + 1, At::After, rows));
                }
            }
            if let Some(t) = &func.task {
                let stops: Vec<usize> = func.code.iter().enumerate().filter(|x| matches!(x.1, Inst::Yield(_))).map(|x| x.0 + 1).collect();
                let need = needed(func, &stops);
                for i in stops {
                    let (reads, drops) = &need[&i];
                    let mut rows: BTreeMap<L, u32> = drops.iter().map(|l| (*l, DROP)).collect();
                    for l in reads.iter().chain([&t.result]) { rows.insert(*l, 0); }
                    if !reads.contains(&t.result) { rows.insert(t.result, DROP); }
                    places.push((after(i - 1), i, At::After, rows.into_iter().map(|(l, r)| (l, r, -1)).collect()));
                }
                places.push((-1, 0, At::Start, (0..func.params).map(|l| (l, 0, -1)).chain((t.result >= func.params).then_some((t.result, DROP, -1))).collect()));
                places.push((DONE, 0, At::Start, vec![(t.result, 0, 0)]));
            }
            let off = if framed { offsets(&part.program, &part.copies, *f) } else { vec![] };
            let to = last(part.origin(*f));
            let mut today = func.clone();
            for x in &mut today.code { x.renumber(&|t| t, &|g| last(part.origin(g))); }
            let gone = p.funcs[to as usize].locals.iter().any(|l| moved(l.ty) && now(l.ty) != l.ty);
            let same = uses && !gone && change.aligned(&today, &p.funcs[to as usize]);
            let halves = torn(&part.program, func, &|t| moved(t));
            let temps = gathered(func);
            if uses { out.cares.push((n, k)); }
            for (h, pc, at, mut given) in places {
                let done = h == DONE;
                let result = func.task.map(|t| t.result);
                let cross = uses && (!done || moved(func.locals[given[0].0 as usize].ty));
                let mut point = Point { part: n, slot: k, h, rows: vec![], cross: None, entry: 0, next: 0, busy: 0, why: None, calm: vec![] };
                let mut pairs: Vec<(L, L)> = vec![];
                if cross {
                    let way = if done { Ok((0, vec![(result.unwrap(), p.funcs[to as usize].task.map_or(0, |t| t.result))])) } else if gone { Err("ya no está en el programa nuevo, o es otra".to_owned()) }
                        else if same { Ok((if at == At::Here { h as usize } else { pc }, (0..func.locals.len() as L).map(|l| (l, l)).collect())) }
                        else { link_at(&today, &p.funcs[to as usize], &now, pc, at).and_then(|x| {
                            for m in &x.must {
                                if given.iter().any(|g| g.0 == m.0) { continue; }
                                let sure = super::hot::known(func, &[pc]);
                                if framed && sure[&pc].contains(&m.0) { given.push((m.0, 0, -1)); } else { return Err(format!("usa `{}`, que hasta ahora no hacía falta guardar mientras espera", m.1)); }
                            }
                            Ok((x.to, x.pairs))
                        }) };
                    match way {
                        Ok((e, p2)) => {
                            pairs = p2;
                            let g = *made.entry(to).or_insert_with(|| {
                                let g = copy(all, to, None);
                                of.insert(g, to);
                                if let Some(c) = all.funcs[g as usize].task.and_then(|t| t.closer) { of.insert(c, c); }
                                copies.insert(g, Copy { from: vec![], into: Some(vec![]), apart: out.fresh.contains(&p.funcs[to as usize].ret) });
                                g
                            });
                            let into = copies.get_mut(&g).unwrap().into.as_mut().unwrap();
                            if !done && !into.contains(&e) { into.push(e); }
                            point.cross = Some(g);
                            point.entry = if done { -1 } else { e as i64 };
                            point.next = match at { _ if done => DONE, At::Start => -1, At::Here => e as i64, At::After => -(e as i64 + 1) };
                        }
                        Err(why) => { let name = short_name(&func.name).trim_end_matches(" (sigue)").to_owned(); point.why = Some(format!("{} está en marcha y no puede seguir en la nueva: {why}", if name.starts_with("closure#") { "una closure".into() } else { format!("`{name}`") })); }
                    }
                }
                let mirrors = |l: L, busy: &mut u8| if temps.contains(&l) { *busy = (*busy).max(if moved(func.locals[l as usize].ty) { 2 } else { 1 }); };
                if at == At::After && let Inst::Call(_, _, a) | Inst::CallExt(_, _, a) | Inst::CallC(_, _, a) = &func.code[pc - 1] { for a in a { match a { Arg::Ref(q) => mirrors(q.base, &mut point.busy), Arg::Val(Opnd::Local(l)) => mirrors(*l, &mut point.busy), _ => {} } } }
                for (l, flags, z) in given {
                    let d = &func.locals[l as usize];
                    let to = pairs.iter().find(|q| q.0 == l).map_or(-1, |q| q.1 as i32);
                    if !cares(l) && point.cross.is_none() { continue; }
                    if temps.contains(&l) { mirrors(l, &mut point.busy); }
                    if d.ty >= limit { point.why = Some("está soltando una llamada `async` a medias".into()); continue; }
                    let mut flags = flags;
                    if d.is_ref { flags |= REF; }
                    if !d.is_ref && halves[pc].contains(&l) { flags |= TORN; }
                    let mut o = 0;
                    if framed { o = off[l as usize].0; if off[l as usize].1 { flags |= ALIAS; } }
                    if point.cross.is_some() && !done && to < 0 && !d.is_ref && flags & (IDLE | INTO) == 0 && closes(&part.program.types, d.ty) { point.calm.push((point.rows.len(), d.ty, d.name.clone().map_or_else(|| "tiene a medias algo que hay que cerrar".to_owned(), |n| format!("la función nueva no tiene `{n}`, y hay que cerrarlo")))); }
                    point.rows.push(Row { t: d.ty, flags, z, l, to, off: o });
                }
                if point.rows.is_empty() && !uses { continue; }
                out.all.push(point);
            }
        }
    }
    out.all.sort_by_key(|x| (x.part, x.slot, x.h));
    out.cares.sort_unstable();
    out
}

/// Los tipos de las tablas, por orden.
struct Types<'a> { p: &'a Program, deep: &'a [bool], change: &'a Change, at: HashMap<T, usize>, list: Vec<T> }
impl Types<'_> {
    fn moved(&self, t: T) -> bool { self.change.touched.get(t as usize) == Some(&true) }
    fn now(&self, t: T) -> T { self.change.now.get(t as usize).copied().unwrap_or(t) }
    fn add(&mut self, t: T) -> usize { if let Some(i) = self.at.get(&t) { return *i; } self.at.insert(t, self.list.len()); self.list.push(t); self.list.len() - 1 }
}

/// Las tablas. Lo que hace falta y es código va a `funcs`.
pub(super) fn tables(g: &mut Gen, funcs: &mut Vec<Function>, points: &Points, change: &Arc<Change>, plan: &Plan) -> String {
    let p = g.p;
    let mut ts = Types { p, deep: &points.deep, change, at: HashMap::new(), list: vec![] };
    let mut names: HashMap<String, String> = HashMap::new();
    let start = funcs.len();
    let mut named = |funcs: &mut Vec<Function>, how: &dyn Fn(&str) -> String, body: String| names.entry(body).or_insert_with_key(|b| { let name = format!("ng{}", funcs.len() - start); funcs.push(Function { signature: how(&name), name: name.clone(), body: b.clone() }); name }).clone();
    let action = |n: &str| format!("void {n}(void* p)");
    // Los sitios.
    let (mut locals, mut places, mut why, mut most) = (String::new(), String::new(), vec![], 1);
    let mut crosses: Vec<F> = vec![];
    let mut count = 0;
    for x in &points.all {
        let from = count;
        most = most.max(x.rows.len());
        for r in &x.rows {
            let t = ts.add(r.t);
            let c = g.c(r.t).to_owned();
            let _ = write!(locals, "{{{t},{},{},{},{},{},{},{}}},\n", r.flags, r.z, r.l, r.to, r.off, if r.flags & REF != 0 { "sizeof(void*)".into() } else { format!("sizeof({c})") }, format_args!("sizeof({})", g.c(ts.now(r.t))));
            count += 1;
        }
        let cross = x.cross.map_or(-1, |f| crosses.iter().position(|y| *y == f).unwrap_or_else(|| { crosses.push(f); crosses.len() - 1 }) as i64);
        let text = x.why.as_ref().map_or("0".to_owned(), |w| { why.push(w.clone()); c_string(w) });
        let calm: String = x.calm.iter().filter_map(|(i, t, m)| { let e = g.calm(*t, &format!("(*({}*)z[{i}])", g.c(*t))); (e != "1").then(|| format!("if(z[{i}]&&!{e})return {};", c_string(m))) }).collect();
        let calm = if calm.is_empty() { "0".into() } else { named(funcs, &|n| format!("const char* {n}(void** z)"), format!("{{{calm}return 0;}}\n")) };
        let _ = write!(places, "{{{},{},{},{from},{},{cross},{},{},{},{text},{calm}}},\n", x.part, x.slot, x.h, x.rows.len(), x.entry, x.next, x.busy);
    }
    // Por dónde se sigue.
    let mut ways = String::new();
    for f in &crosses {
        let func = &p.funcs[*f as usize];
        let slot = plan.slot(*f);
        let (go, make, result) = if let Some(t) = &func.task {
            let set: String = func.locals.iter().enumerate().map(|(l, d)| { let c = format!("{}{}", g.c(d.ty), if d.is_ref { "*" } else { "" }); format!("g->l{l}=z[{l}]?({c}*)z[{l}]:&g->y{l};") }).collect();
            let name = named(funcs, &|n| format!("void* {n}(void** z,int e,void* s,void* cell)"), format!("{{G{f}* g=(G{f}*)nx_zalloc(sizeof(G{f}));{set}g->head.run={};g->head.drop=e{f};g->head.out=(void*)g->l{};g->at=e<0?-1:-2-e;nx_host->wrap(s,&g->head,cell);return g;}}\n", g.fname(*f), t.result));
            ("0".to_owned(), name, t.result as i64)
        } else { (format!("(void*){}", g.fname(*f)), "0".into(), -1) };
        let _ = write!(ways, "{{{go},{make},{slot},{},{result},{}}},\n", func.locals.len(), if points.fresh.contains(&func.ret) { format!("sizeof({})", g.c(func.ret)) } else { "0".into() });
    }
    // Los tipos, con lo que llevan dentro.
    let (mut parts, mut variants, mut types, mut drops): (Vec<String>, Vec<String>, Vec<String>, Vec<String>) = Default::default();
    let mut at = 0;
    while at < ts.list.len() {
        let t = ts.list[at];
        at += 1;
        let (moved, n) = (ts.moved(t), ts.now(t));
        let (old, new) = (g.c(t).to_owned(), g.c(n).to_owned());
        let how = change.how.get(&t);
        let mut bad = if let Some(How::No(why)) = how { Some(why.clone()) } else { None };
        // La posición de una parte antes y ahora.
        let place = |c: &str, path: String| format!("offsetof({c},{path})");
        let (mut kind, mut elem, mut count, mut off, mut noff, mut from, mut many, mut vivo) = ("NA_LEAF", 0, "0".to_owned(), "0".to_owned(), "0".to_owned(), 0, 0, false);
        let mut one = |g: &mut Gen, funcs: &mut Vec<Function>, ts: &mut Types, drops: &mut Vec<String>, off: String, x: T, to: Option<String>, is_ref: bool| -> String {
            let i = ts.add(x);
            let (mut flags, mut drop) = (if is_ref { REF } else { 0 }, -1i64);
            if to.is_none() && g.droppable(x) {
                let shares = ts.moved(x) && ts.change.shares(x);
                if shares { flags |= DROP; }
                if closes(&ts.p.types, x) { flags |= LATE; }
                let body = format!("{{{}}}\n", g.drop(x, &format!("(*({}*)p)", g.c(x))));
                let name = named(funcs, &action, body);
                drop = drops.iter().position(|d| *d == name).unwrap_or_else(|| { drops.push(name); drops.len() - 1 }) as i64;
            }
            format!("{{{off},{},{},{i},{flags},{drop}}}", if is_ref { "sizeof(void*)".into() } else { format!("sizeof({})", g.c(x)) }, to.unwrap_or("-1".into()))
        };
        match &p.types[t as usize] {
            TyDef::String => kind = "NA_STRING",
            TyDef::Resource(_) | TyDef::Handle { .. } => kind = "NA_ID",
            TyDef::List(e) => { kind = "NA_LIST"; elem = ts.add(*e); }
            TyDef::Slice(e) => { kind = "NA_SLICE"; elem = ts.add(*e); }
            TyDef::Array(e, k) => { kind = "NA_ARRAY"; elem = ts.add(*e); count = k.to_string(); }
            TyDef::Future(_) => kind = "NA_FUTURE",
            TyDef::Shared(e) => { kind = "NA_SHARED"; elem = ts.add(*e); count = format!("sizeof(S{n})"); off = format!("offsetof(S{t},v)"); noff = format!("offsetof(S{n},v)"); }
            TyDef::Common(e) | TyDef::Held(e) => {
                kind = if matches!(p.types[t as usize], TyDef::Common(_)) { "NA_COMMON" } else { "NA_HELD" };
                let (a, b) = (*e, ts.now(*e));
                elem = ts.add(a); count = format!("sizeof(K{b})"); off = format!("offsetof(K{a},v)"); noff = format!("offsetof(K{b},v)");
            }
            TyDef::Raw(_) | TyDef::Regional(_) | TyDef::Region | TyDef::Gen { .. } => kind = "NA_OTHER",
            TyDef::Struct { fields, close, .. } => {
                (kind, from, vivo) = ("NA_STRUCT", parts.len(), *close);
                many = fields.len();
                let there: Vec<Option<usize>> = if let Some(How::Fields(list, _)) = how { (0..fields.len()).map(|i| list.iter().position(|k| *k == i)).collect() } else { (0..fields.len()).map(Some).collect() };
                // Con un `Upgrade`, o si no se puede, no hay parejas: lo de dentro solo se mira.
                let plain = !matches!(how, Some(How::Upgrade(_) | How::No(_)));
                for (i, (_, x)) in fields.iter().enumerate() { let to = if plain { there[i].map(|k| place(&new, format!("f{k}"))) } else { Some("0".into()) }; let text = one(g, funcs, &mut ts, &mut drops, place(&old, format!("f{i}")), *x, to, false); parts.push(text); }
            }
            TyDef::Enum { variants: list, close, .. } => {
                (kind, vivo) = ("NA_ENUM", *close);
                let wide = |k: T| matches!(&p.types[k as usize], TyDef::Enum { variants, .. } if variants.len() >= 255);
                count = if wide(t) { "4".into() } else { "1".into() };
                off = place(&old, "tag".into());
                noff = if wide(n) { format!("~(nx_i64)offsetof({new},tag)") } else { place(&new, "tag".into()) };
                let plain = !matches!(how, Some(How::Upgrade(_) | How::No(_)));
                let mut rows = vec![];
                for (v, (_, inside)) in list.iter().enumerate() {
                    let to = match how { Some(How::Tags(tags)) => tags[v].clone(), _ => Ok(v as u32) };
                    let first = parts.len();
                    for (i, x) in inside.iter().enumerate() {
                        let there = Some(match &to { Ok(k) if plain => place(&new, format!("u.v{k}.f{i}")), _ => "0".into() });
                        let text = one(g, funcs, &mut ts, &mut drops, place(&old, format!("u.v{v}.f{i}")), *x, there, false);
                        parts.push(text);
                    }
                    rows.push(format!("{{{first},{},{},{}}}", inside.len(), to.as_ref().copied().unwrap_or(0), to.as_ref().err().map_or("0".to_owned(), |e| c_string(e))));
                }
                (from, many) = (variants.len(), list.len());
                variants.extend(rows);
            }
            TyDef::Closure { caps, .. } => {
                (kind, from, many) = ("NA_CLOSURE", parts.len(), caps.len());
                let fits = matches!(&p.types[n as usize], TyDef::Closure { caps: b, .. } if b.len() == caps.len() && caps.iter().zip(b).all(|(x, y)| x.1 == y.1 && ts.now(x.2) == y.2));
                if moved && !fits { bad = Some("la guarda una closure que ahora captura otra cosa".into()); }
                for (i, (_, mode, x)) in caps.iter().enumerate() { let text = one(g, funcs, &mut ts, &mut drops, place(&old, format!("c{i}")), *x, Some(if fits { place(&new, format!("c{i}")) } else { "0".into() }), *mode == CapMode::Ref); parts.push(text); }
            }
            _ => {}
        }
        let (mut up, mut drop, mut undo) = ("0".to_owned(), "0".to_owned(), "0".to_owned());
        if let Some(How::Upgrade(f)) = how {
            let func = &p.funcs[*f as usize];
            let (arg, ret) = (&func.locals[0], g.c(func.ret).to_owned());
            let a = format!("{}({}*)a", if arg.is_ref { "" } else { "*" }, g.c(arg.ty));
            up = named(funcs, &|n| format!("nx_bool {n}(void* a,void* b)"), format!("{{{ret} r={}({a});if(r.tag==0){{*({new}*)b=r.u.v0.f0;return 1;}}return na_refused(&r.u.v1.f0);}}\n", g.fname(*f)));
            if g.droppable(t) { let b = format!("{{{}}}\n", g.drop(t, &format!("(*({old}*)p)"))); drop = named(funcs, &action, b); }
            if g.droppable(n) { let b = format!("{{{}}}\n", g.drop(n, &format!("(*({new}*)p)"))); undo = named(funcs, &action, b); }
        }
        if moved && n != t && matches!(p.types[t as usize], TyDef::Shared(_) | TyDef::Common(_)) { let b = format!("{{{}}}\n", g.drop(n, &format!("(*({new}*)p)"))); undo = named(funcs, &action, b); }
        let name = p.names.get(t as usize).map_or("", |n| crate::morph::short(n));
        types.push(format!("{{{kind},{},{},{},{elem},sizeof({old}),sizeof({new}),{count},{off},{noff},{from},{many},{up},{drop},{undo},{},{},{}}}", u8::from(moved), u8::from(ts.deep.get(t as usize) == Some(&true)), u8::from(vivo), u8::from(matches!(how, Some(How::Fields(..)))), c_string(name), bad.map_or("0".into(), |b| c_string(&b))));
    }
    let list = |kind: &str, name: &str, all: &str, none: &str| format!("static const {kind} {name}[]={{{}}};\n", if all.is_empty() { none } else { all });
    let mut out = list("na_part", "na_parts", &parts.join(",\n"), "{0}");
    out += &list("na_variant", "na_variants", &variants.join(",\n"), "{0}");
    out += &list("na_type", "na_types", &types.join(",\n"), "{0}");
    out += &format!("static void (*const na_drops[])(void*)={{{}0}};\n", drops.iter().map(|d| format!("{d},")).collect::<String>());
    out += &list("na_local", "na_locals", &locals, "{0}");
    out += &list("na_point", "na_points", &places, "{0}");
    out += &list("na_cross", "na_crosses", &ways, "{0}");
    out += &format!("static const int na_cares[][2]={{{}{{-1,-1}}}};\nenum {{ na_point_n={}, na_care_n={}, NA_MOST={most} }};\n", points.cares.iter().map(|c| format!("{{{},{}}},", c.0, c.1)).collect::<String>(), points.all.len(), points.cares.len());
    out
}
