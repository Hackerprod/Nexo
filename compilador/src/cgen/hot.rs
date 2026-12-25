//! El C de un programa que se puede cambiar en marcha (F0-D17 §7, H2), y el de cada cambio. La parte escrita en C está en `rt/nx_hot.h`.
//!
//! Solo se mira si hay algo nuevo donde el programa ya lee, escribe o espera: al entrar en una función que lo hace y al empezar la vuelta de un
//! bucle que lo hace. Al lado de eso no cuesta nada, y lo que solo calcula se compila igual que sin recarga. Cada uno de esos sitios es un
//! `nx_hot_slot`, que se llama como la función: si tiene algo, es por donde se sigue.
//!
//! Un cambio es una biblioteca con las funciones que hacen falta para sustituir a las de todos los sitios que han quedado viejos, y con todo
//! lo que esas funciones llaman: Nexo no tiene variables globales, así que tener dos copias de una función no se nota. Una función vieja sin
//! sitio propio (solo calcula) hace viejas a las que la llaman. El estado de la biblioteca de C es el del ejecutable (`NX_OF`).
use super::units::{Id, Split, Writer, known, words};
use super::*;
use crate::hot::{closes, entries, loops, needed};
use std::sync::Arc;

/// Dónde se mira en cada función: su sitio y, por cada principio de bucle, los locales que se dan a la nueva.
pub struct Plan { pub slots: Vec<F>, at: HashMap<F, usize>, heads: HashMap<F, HashMap<usize, Vec<L>>> }

/// ¿Lee, escribe o espera?
fn acts(p: &Program, f: &Func, i: &Inst, does: &[bool]) -> bool {
    match i {
        Inst::Print(_) | Inst::Poll(..) | Inst::CallC(..) => true,
        Inst::Yield(_) => f.task.is_some(),
        Inst::CallExt(_, n, _) => ["console_", "fs_", "file_", "dir_", "cli_", "time_", "mock_", "net_", "process_", "env_", "app_", "task_"].iter().any(|x| n.starts_with(x)),
        Inst::Call(_, g, _) => does[*g as usize],
        Inst::Next(_, q) => gen_of(p, f, q).is_none_or(|g| does[g as usize]),
        _ => false,
    }
}
/// De qué función es el generador de `q`, si se ve.
fn gen_of(p: &Program, f: &Func, q: &Place) -> Option<F> {
    let mut t = f.locals[q.base as usize].ty;
    for x in &q.proj { t = match (x, &p.types[t as usize]) { (Proj::Field(i), TyDef::Struct { fields, .. }) => fields[*i as usize].1, (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => variants[*v as usize].1[*i as usize], _ => return None }; }
    if let TyDef::Gen { func, .. } = p.types[t as usize] { Some(func) } else { None }
}

impl Plan {
    pub fn looks(&self, f: F) -> bool { self.at.contains_key(&f) }
    pub fn new(p: &Program) -> Plan {
        let mut does = vec![false; p.funcs.len()];
        loop {
            let mut again = false;
            for (i, f) in p.funcs.iter().enumerate() { if !does[i] && f.code.iter().any(|x| acts(p, f, x, &does)) { does[i] = true; again = true; } }
            if !again { break; }
        }
        let (mut slots, mut at, mut heads) = (vec![], HashMap::new(), HashMap::new());
        for (i, f) in p.funcs.iter().enumerate() {
            // Un generador acaba con el código con el que empezó.
            if f.generator.is_some() && f.task.is_none() || !(does[i] || f.task.is_some()) { continue; }
            at.insert(i as F, slots.len());
            slots.push(i as F);
            let live = live(&f.code);
            let list: Vec<usize> = loops(f).into_iter().filter(|(a, b, _)| live[*a] && (*a..=*b).any(|k| live[k] && acts(p, f, &f.code[k], &does))).map(|l| l.0).collect();
            if !list.is_empty() { heads.insert(i as F, given(p, f, &list)); }
        }
        Plan { slots, at, heads }
    }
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
    heads.iter().map(|h| (*h, at[*h].as_ref().map_or(HashSet::new(), |s| (0..f.locals.len()).filter(|l| s[l / 64] >> (l % 64) & 1 == 1 && f.locals[*l].name.is_some()).map(|l| l as L).collect()))).collect()
}

/// Los locales a los que puede quedar apuntando algo: se da dónde están. De los demás se da una copia, y así pueden seguir en registros.
fn held(p: &Program, f: &Func) -> HashSet<L> {
    let mut out = HashSet::new();
    let borrows = |t: T| lent::borrows(p, t, &mut HashSet::new());
    for i in &f.code {
        match i {
            Inst::Ref(_, q) | Inst::Peek(_, q) | Inst::Slice(_, q, ..) => { out.insert(q.base); }
            Inst::Call(d, g, args) => {
                let open = borrows(f.locals[*d as usize].ty) || f.locals[*d as usize].is_ref || p.funcs[*g as usize].locals[..p.funcs[*g as usize].params as usize].iter().any(|l| borrows(l.ty));
                for a in args { if let Arg::Ref(q) = a && open { out.insert(q.base); } }
            }
            Inst::MakeClosure(_, args) | Inst::MakeGen(_, args) | Inst::MakeFuture(_, _, args, _) | Inst::CallExt(_, _, args) | Inst::CallC(_, _, args) => for a in args { if let Arg::Ref(q) = a { out.insert(q.base); } },
            Inst::Wrap(_, _, q) => { out.insert(q.base); }
            Inst::Gather(_, all) => out.extend(all.iter().map(|q| q.base)),
            _ => {}
        }
    }
    out
}

impl Gen<'_> {
    /// Al entrar en `f`: si ya hay otra, se llama a esa.
    pub(super) fn enter(&self, f: F) -> String {
        if !self.hot.as_ref().is_some_and(|h| h.at.contains_key(&f)) { return String::new(); }
        let k = format!("NX_SLOT({})", self.fname(f));
        let func = &self.p.funcs[f as usize];
        if let Some(t) = &func.task {
            let list: String = (0..func.params).chain([t.result]).map(|l| format!("(void*)&{},", self.var(l))).collect();
            return format!(" if(NX_UNLIKELY({k}.to!=0)&&!s->at){{void* z0[]={{{list}0}};if({k}.way(-1,z0,s))return s->head.run(s);}}\n");
        }
        let params = &func.locals[..func.params as usize];
        let types: Vec<String> = params.iter().map(|l| format!("{}{}", self.c(l.ty), if l.is_ref { "*" } else { "" })).collect();
        format!(" if(NX_UNLIKELY({k}.to!=0))return (({}(*)({})){k}.to)({});\n", self.c(func.ret), if types.is_empty() { "void".into() } else { types.join(",") }, (0..params.len()).map(|i| format!("l{i}")).collect::<Vec<_>>().join(","))
    }
    /// Al empezar una vuelta: si ya hay otra función, se sigue en ella con los locales de esta.
    pub(super) fn turn(&mut self, i: usize) {
        let Some(plan) = self.hot.clone() else { return };
        let Some(list) = plan.heads.get(&self.func).and_then(|h| h.get(&i)) else { return };
        let (k, func) = (format!("NX_SLOT({})", self.fname(self.func)), &self.p.funcs[self.func as usize]);
        let held = if self.framed { HashSet::new() } else { held(self.p, func) };
        let (mut copies, mut at) = (String::new(), String::new());
        for l in list {
            let d = &func.locals[*l as usize];
            if self.framed || held.contains(l) { let _ = write!(at, "(void*)&{},", self.var(*l)); } else {
                let _ = write!(copies, "{}{} c{l}={};", self.c(d.ty), if d.is_ref { "*" } else { "" }, self.var(*l));
                let _ = write!(at, "(void*)&c{l},");
            }
        }
        let follow = if self.framed { format!("if({k}.way({i},z,s))return s->head.run(s);") } else { format!("{}(*g)(void**)=({}(*)(void**)){k}.way({i},z,0);if(g)return g(z);", self.c(func.ret), self.c(func.ret)) };
        let _ = writeln!(self.o, " if(NX_UNLIKELY({k}.to!=0)){{{copies}void* z[]={{{at}0}};{follow}}}");
    }
    /// ¿No queda en `e` nada que cerrar? Lo demás se puede soltar siempre.
    fn calm(&self, t: T, e: &str) -> String {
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
/// Una llamada `async` a medias que sigue en otra función: su marco se queda donde está, porque alguien lo tiene, y lleva a uno nuevo.
const SHELL: &str = r#"#define nx_caller NX_OF(19, nx_u64)
typedef struct { nx_future* in; void* out; void (*drop)(void*); } nx_hot_shell;
static nx_bool nx_hot_over(void* z) { (void)z; return 0; }
static nx_bool nx_hot_run(void* z) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = (nx_hot_shell*)v->out;
  if (w->in->run(w->in)) return 1;
  v->out = w->out; v->drop = w->drop; v->run = nx_hot_over; nx_free(w->in); nx_free(w); return 0;
}
static void nx_hot_drop(void* z) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = (nx_hot_shell*)v->out; void (*drop)(void*) = w->drop;
  v->out = w->out; w->in->drop(w->in); nx_free(w); drop(v);
}
static void* nx_hot_wrap(void* z, nx_future* in) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = (nx_hot_shell*)nx_alloc(sizeof *w);
  w->in = in; w->out = v->out; w->drop = v->drop; v->out = w; v->run = nx_hot_run; v->drop = nx_hot_drop; return z;
}
"#;

/// Lo que lleva un ejecutable que se puede cambiar: delante de la biblioteca de C, detrás de ella, y al empezar el programa.
pub(super) const BEFORE: &str = "#define NX_HOT\n";
pub(super) const START: &str = "nx_hot_start();";
pub(super) fn host(externs: &BTreeSet<String>) -> String {
    let list: String = externs.iter().map(|n| format!("(void*){n},")).collect();
    format!("static void* const nx_hot_ext[]={{{list}0}};\n{RUNTIME}")
}
/// La lista de los sitios, y con qué nombre se encuentra lo que hace falta para cambiarlo.
pub(super) fn table(p: &Program, plan: &Plan, id: &str, how: &str) -> String {
    let g = Gen::new(p);
    let list: String = plan.slots.iter().map(|f| format!("&NX_SLOT({}),", g.fname(*f))).collect();
    format!("{how}nx_hot_slot* const nx_hot_all[]={{{list}0}};\n{how}const char nx_hot_id[]=\"{id}\";\n")
}
/// Lo que declara el sitio de `f`.
pub(super) fn slot(p: &Program, f: F, how: &str) -> String { format!("{how}nx_hot_slot NX_SLOT({});\n", Gen::new(p).fname(f)) }

/// Una parte del programa en marcha: el ejecutable o lo que trajo un cambio. Sus funciones son las del programa que había entonces, y detrás, las que
/// se escribieron para seguir en un bucle.
pub struct Part { program: Arc<Program>, plan: Arc<Plan>, /** De esas de detrás: de cuál son copia. */ of: HashMap<F, F>, /** Las que de verdad lleva. */ own: HashSet<F> }
impl Part {
    fn origin(&self, f: F) -> F { self.of.get(&f).copied().unwrap_or(f) }
    /// Las funciones que ya no son lo que hacen: porque han cambiado, o porque llaman a una así que no tiene sitio donde mirarlo.
    fn stale(&self, past: &std::collections::BTreeMap<F, F>) -> Vec<bool> {
        let p = &*self.program;
        let mut old: Vec<bool> = (0..p.funcs.len()).map(|f| past.contains_key(&self.origin(f as F))).collect();
        let looks = |g: F| self.plan.at.contains_key(&g);
        loop {
            let mut again = false;
            for (i, f) in p.funcs.iter().enumerate() {
                if old[i] { continue; }
                let bad = |x: &Inst| match x {
                    Inst::Call(_, g, _) => old[*g as usize] && !looks(*g),
                    Inst::Static(_, g) => old[*g as usize],
                    Inst::MakeGen(l, _) => matches!(p.types[f.locals[*l as usize].ty as usize], TyDef::Gen { func, .. } if old[func as usize]),
                    Inst::Next(_, q) => gen_of(p, f, q).is_some_and(|g| old[g as usize]),
                    _ => false,
                };
                if f.code.iter().any(bad) { old[i] = true; again = true; }
            }
            if !again { return old; }
        }
    }
}
/// Lo que hace falta para escribir el siguiente cambio.
pub struct Session { parts: Vec<Part>, /** Las funciones de la biblioteca de C que lleva el ejecutable. */ externs: Vec<String>, threads: bool }

/// Una copia de una función que empieza en uno de sus bucles, con los locales que son de otra y dónde vienen.
type Copies = HashMap<F, Vec<(usize, L)>>;
/// Un paso: a qué copia, o por qué no se puede.
type Way = Result<F, String>;

/// Escribe en `all` una copia de `f` que empieza en `at`, con su propio marco si es `async`.
fn copy(all: &mut Program, f: F, at: usize) -> F {
    let g = all.funcs.len() as F;
    let mut new = all.funcs[f as usize].clone();
    new.name += " (sigue)";
    for x in &mut new.code { match x { Inst::Jump(t) => *t += 1, Inst::Br(_, a, b) => { *a += 1; *b += 1; } _ => {} } }
    new.code.insert(0, Inst::Jump(at as u32 + 1));
    new.locs.insert(0, new.locs.get(at).copied().unwrap_or_default());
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

impl Session {
    /// El programa de un ejecutable, que se construyó con el mismo.
    pub fn new(p: Arc<Program>) -> Session {
        let pieces = pieces(&p, Start::Main, &[], false, None);
        Session { externs: pieces.externs.iter().cloned().collect(), threads: !pieces.threads().is_empty(), parts: vec![Part { plan: Plan::new(&p).into(), own: (0..p.funcs.len() as F).collect(), program: p, of: HashMap::new() }] }
    }
    /// Ya está cargada.
    pub fn loaded(&mut self, part: Part) { self.parts.push(part); }
    /// La biblioteca que pone en marcha `p`. `past`: cuál es ahora cada función que ya no es la última. `say`: el aviso de que una función sigue con lo
    /// de antes, y por qué. `None`: en lo que hay en marcha no cambia nada.
    pub fn change(&self, p: &Program, past: &std::collections::BTreeMap<F, F>, say: &dyn Fn(&str, &str) -> String) -> Result<Option<(String, Part)>, String> {
        let last = |f: F| past.get(&f).copied().unwrap_or(f);
        let mut all = p.clone();
        let (mut copies, mut of): (Copies, HashMap<F, F>) = Default::default();
        // En qué sitio, de qué función, y por cada bucle, los tipos de lo que se da y a dónde se va. El que no es un bucle: `-1`.
        struct Link<'a> { part: usize, slot: usize, old: &'a Func, to: F, ways: Vec<(i64, Vec<L>, Way)> }
        let mut links: Vec<Link> = vec![];
        let mut seen: HashMap<(F, usize, Vec<(usize, L)>), F> = HashMap::new();
        for (n, part) in self.parts.iter().enumerate() {
            let old = part.stale(past);
            for (k, f) in part.plan.slots.iter().enumerate().filter(|(_, f)| old[**f as usize] && part.own.contains(f)) {
                let (func, to) = (&part.program.funcs[*f as usize], last(part.origin(*f)));
                let mut ways = vec![];
                // Muchos cambios dejan muchas versiones en marcha, y casi todas siguen en el mismo sitio y con lo mismo.
                let mut make = |at: usize, pairs: Vec<(usize, L)>| { if let Some(g) = seen.get(&(to, at, pairs.clone())) { return *g; } let g = copy(&mut all, to, at); of.insert(g, to); if let Some(c) = all.funcs[g as usize].task.and_then(|t| t.closer) { of.insert(c, c); } seen.insert((to, at, pairs.clone()), g); copies.insert(g, pairs); g };
                if let (Some(a), Some(b)) = (&func.task, &p.funcs[to as usize].task) {
                    let given: Vec<L> = (0..func.params).chain([a.result]).collect();
                    let pairs = (0..func.params).chain([b.result]).enumerate().collect();
                    ways.push((-1, given, Ok(make(0, pairs))));
                }
                if let Some(heads) = part.plan.heads.get(f) {
                    let sure = sure(func, &heads.keys().copied().collect::<Vec<_>>());
                    let mut today = func.clone();
                    // A quién llama, visto desde hoy: así se sabe si lo de antes del bucle es lo mismo.
                    for x in &mut today.code { x.renumber(&|t| t, &|g| last(part.origin(g))); }
                    let found = entries(&today, &p.funcs[to as usize]);
                    let mut heads: Vec<_> = heads.iter().collect();
                    heads.sort_by_key(|h| h.0);
                    for (h, given) in heads {
                        let way = found.get(h).cloned().unwrap_or_else(|| Err("no se sabe por dónde seguir".into())).and_then(|x| {
                            if let Some(m) = x.must.iter().find(|m| !sure[h].contains(&m.0) || !given.contains(&m.0)) { return Err(format!("el bucle usa `{}`, que se crea antes de entrar en él", m.1)); }
                            Ok(make(x.to, x.pairs.iter().filter_map(|q| Some((given.iter().position(|l| *l == q.0)?, q.1))).collect()))
                        });
                        ways.push((*h as i64, given.clone(), way));
                    }
                }
                links.push(Link { part: n, slot: k, old: func, to, ways });
            }
        }
        if links.is_empty() { return Ok(None); }

        let plan = Arc::new(Plan::new(&all));
        let mut g = Gen::new(&all);
        g.copies = Some(&copies);
        g.hot = Some(plan.clone());
        let mut funcs = g.functions();
        let from = funcs.len();
        // Cada paso y cada aviso, una vez.
        let (mut ways, mut notes): (HashMap<String, String>, Vec<String>) = Default::default();
        let mut list = String::new();
        for link in &links {
            let mut o = String::from("{switch(h){");
            let short = short_name(&link.old.name).trim_end_matches(" (sigue)").to_owned();
            for (h, given, way) in &link.ways {
                let _ = write!(o, "case {h}:{{");
                let mut stop = |when: &str, why: &str| { let text = say(&short, why); let k = notes.iter().position(|n| *n == text).unwrap_or_else(|| { notes.push(text); notes.len() - 1 }); format!("if({when}){{nx_host->keeps(nx_note{k});return 0;}}") };
                let to = match way { Ok(to) => *to, Err(why) => { let _ = write!(o, "{}}}", stop("1", why)); continue; } };
                let pairs = &copies[&to];
                for (i, l) in given.iter().enumerate() {
                    let d = &link.old.locals[*l as usize];
                    if d.is_ref || !g.droppable(d.ty) || pairs.iter().any(|q| q.0 == i) { continue; }
                    let c = g.calm(d.ty, &format!("(*({}*)z[{i}])", g.c(d.ty)));
                    if c != "1" { o += &stop(&format!("!{c}"), &match &d.name { Some(n) => format!("la función nueva no tiene `{n}`, y hay que cerrarlo"), None => "el bucle tiene a medias algo que hay que cerrar".into() }); }
                }
                let func = &all.funcs[to as usize];
                if func.task.is_some() {
                    let set: String = pairs.iter().map(|(i, l)| { let d = &func.locals[*l as usize]; format!("g->l{l}=({}*{})z[{i}];", g.c(d.ty), if d.is_ref { "*" } else { "" }) }).collect();
                    let _ = write!(o, "G{to}* g=(G{to}*)nx_zalloc(sizeof(G{to}));{set}g->head.run={};g->head.drop=e{to};return nx_hot_wrap(s,&g->head);}}", g.fname(to));
                } else { let _ = write!(o, "return (void*){};}}", g.fname(to)); }
            }
            o += "default:return 0;}}\n";
            let name = ways.entry(o).or_insert_with_key(|o| { let name = format!("nw{}", funcs.len() - from); funcs.push(Function { signature: format!("void* {name}(int h,void** z,void* s)"), name: name.clone(), body: o.clone() }); name });
            let _ = write!(list, "{{{},{},(void*){},{name}}},", link.part, link.slot, g.fname(link.to));
        }
        let to = funcs.len();
        let pieces = g.finish(funcs, String::new());
        if !self.threads && !pieces.threads().is_empty() { return Err("ahora reparte tareas entre hilos, y el ejecutable se hizo sin eso".into()); }
        let (names, externs) = known(&pieces).ok_or("falta una función de la biblioteca de C")?;
        let split = Split { stable: pieces.funcs.iter().map(|f| f.name.clone()).collect(), names, externs, pieces: &pieces, hot: None };

        // Lo que hace falta: los pasos, las nuevas de cada sitio y todo lo que llaman.
        let mut need: BTreeSet<Id> = (from..to).map(Id::Func).collect();
        let mut todo: Vec<Id> = need.iter().copied().collect();
        let ask = |text: &str, need: &mut BTreeSet<Id>, todo: &mut Vec<Id>| words(text, |w, _| if let Some(id) = split.names.get(w) && need.insert(*id) { todo.push(*id); });
        ask(&list, &mut need, &mut todo);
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
        for id in &need { if let Id::Extern(i) = id { match self.externs.iter().position(|n| *n == externs[*i]) { Some(k) => lent.push((*i, k)), None => own.push(*i) } } }
        for i in &own { if keeps_state(&externs[*i]) { return Err(format!("ahora usa `{}` de la biblioteca, que este ejecutable no lleva", externs[*i].trim_start_matches("nx_"))); } }

        let mut out = format!("{GUEST}{}static const char* const* nx_files;\n{CORE}{SHELL}", pieces.threads());
        if !own.is_empty() {
            for i in &own { let _ = writeln!(out, "#define NX_USE_{}", externs[*i].trim_start_matches("nx_")); }
            out.push_str(STD);
        }
        let mut w = Writer { split: &split, out, names: HashMap::new(), lent: lent.iter().map(|x| x.0).collect() };
        for id in &need {
            match id {
                Id::Forward(i) => w.line(&pieces.forwards[*i].1, ""),
                Id::Type(i) => w.line(&pieces.type_list[*i], ""),
                Id::Text(i) => w.line(&pieces.strings[*i].1, ""),
                Id::Foreign(i) => w.line(&pieces.foreign[*i].1, ""),
                Id::Helper(i) => w.line(&format!("static {}", pieces.helpers[*i].signature), ";"),
                Id::Func(i) => w.line(&format!("static {}", pieces.funcs[*i].signature), ";"),
                Id::Extern(i) => if lent.iter().any(|x| x.0 == *i) { let d = split.externs[*i].replacen(&externs[*i], &format!("(*nxh_{})", &externs[*i][3..]), 1); w.line(&format!("static {d}"), ";"); },
            }
        }
        for f in &plan.slots { if need.contains(&Id::Func(*f as usize)) { w.line(&format!("static nx_hot_slot NX_SLOT({});", pieces.funcs[*f as usize].name), ""); } }
        // El sitio de una que no va aquí no se usa.
        let all_slots: String = plan.slots.iter().map(|f| if need.contains(&Id::Func(*f as usize)) { format!("&NX_SLOT({}),", pieces.funcs[*f as usize].name) } else { "0,".into() }).collect();
        w.line(&format!("static nx_hot_slot* const nx_hot_all[]={{{all_slots}0}};"), "");
        for (k, n) in notes.iter().enumerate() { let _ = writeln!(w.out, "static const char nx_note{k}[]={};", c_string(n)); }
        for id in &need { if let Id::Helper(i) = id { let h = &pieces.helpers[*i]; w.line(&format!("static {}", h.signature), ""); w.line(&h.body, ""); } }
        for id in &need { if let Id::Func(i) = id { let f = &pieces.funcs[*i]; w.line(&format!("static {}", f.signature), ""); w.line(&f.body, ""); } }
        w.line(&format!("static const nx_hot_link nx_links[]={{{list}}};"), "");
        let mut out = w.out;
        out += &pieces.files.replace("nx_files[]", "nx_names[]");
        let take: String = lent.iter().map(|(i, k)| format!("*(void**)&nxh_{}=h->ext[{k}];", &externs[*i][3..])).collect();
        let _ = writeln!(out, "static const nx_hot_gen nx_gen={{nx_names,nx_hot_all,nx_links,{}}};\nNX_EXPORT const nx_hot_gen* nx_hot_begin(const nx_hot_host* h){{nx_host=h;nx_files=nx_names;{take}return &nx_gen;}}", links.len());
        let own = need.iter().filter_map(|id| if let Id::Func(i) = id && *i < all.funcs.len() { Some(*i as F) } else { None }).collect();
        drop(split);
        Ok(Some((out, Part { program: Arc::new(all), plan, of, own })))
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
