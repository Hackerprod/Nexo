//! El C de un programa que se puede cambiar en marcha (`nexo run --hot --native`, F0-D17 H2): el ejecutable, y una biblioteca por
//! cambio con las funciones cambiadas y las nuevas. La parte de C está en `rt/nx_hot.h`.
//!
//! Los locales de cada función van en un marco, como los de un generador, y `hot.rs` hace que cada uno conserve su sitio de un cambio a
//! otro. Así, al empezar otra vuelta de un bucle, la función nueva puede seguir con el marco de la vieja (`cross`).
use super::units::{Id, Split, Writer, declaration, known};
use super::*;
use crate::hot::Entries;

/// El programa de antes, y lo que cambia.
pub struct Change<'a> { pub old: &'a Program, pub changed: &'a HashMap<F, Entries> }

const HOT: &str = include_str!("../../rt/nx_hot.h");
/// Con esto delante, las variables de `nx_core.h` son del ejecutable, y las bibliotecas las ven.
const HOST: &str = "#ifdef _WIN32\n#define NX_EXPORT __declspec(dllexport)\n#else\n#define NX_EXPORT __attribute__((visibility(\"default\")))\n#endif\n#define NX_STATE NX_EXPORT\n#define NX_HOT_FIELD int f;\nNX_EXPORT const char* const* nx_files;\n";
const GUEST: &str = "#define NX_UNIT\n#ifdef _WIN32\n#define NX_STATE extern __declspec(dllimport)\n#define NX_EXPORT __declspec(dllexport)\n#else\n#define NX_STATE extern\n#define NX_EXPORT __attribute__((visibility(\"default\")))\n#endif\n#define NX_HOT_FIELD int f;\n#include <stdbool.h>\nNX_STATE const char* const* nx_files;\n";
/// Dentro del propio ejecutable no se importa nada.
const PART: &str = "#define NX_UNIT\n#define NX_STATE extern\n#define NX_EXPORT\n#define NX_HOT_FIELD int f;\n#include <stdbool.h>\nextern const char* const* nx_files;\n";

/// Los principios de bucle.
pub(super) fn heads(f: &Func, live: &[bool]) -> BTreeSet<usize> { f.code.iter().enumerate().filter_map(|(i, x)| match x { Inst::Jump(t) if live[i] && *t as usize <= i => Some(*t as usize), _ => None }).collect() }
/// El estado de un marco que va a empezar una vuelta.
pub(super) fn state(head: usize) -> i64 { -(head as i64 + 2) }

impl Gen<'_> {
    /// Lo que hace una función al seguir en la nueva desde `z_`.
    pub(super) fn go_on(&self, f: F) -> String {
        let func = &self.p.funcs[f as usize];
        match (func.task.is_some(), func.generator) {
            (true, _) => format!("s->at=z_;s->head.run=(nx_bool(*)(void*))nx_hot[{f}];return s->head.run(s);"),
            (_, Some(t)) => format!("s->at=z_;return ((nx_bool(*)(G{f}*,{}*))nx_hot[{f}])(s,out);", self.c(t)),
            _ => format!("return (({}(*)(G{f}*,int))nx_hot_run[{f}])(s,z_);", self.c(func.ret)),
        }
    }
    /// Una función normal se parte en dos: la que prepara el marco, que es a la que se llama, y su cuerpo.
    pub(super) fn runs(&self, funcs: &mut Vec<Function>) {
        for (f, func) in self.p.funcs.iter().enumerate() {
            if func.generator.is_some() { continue; }
            let set: String = (0..func.params).map(|i| format!("s->l{i}=l{i};")).collect();
            let body = format!("{{union{{G{f} f;char pad[sizeof(G{f})+NX_HOT_SPARE];}}z;G{f}* s=&z.f;{} r;memset(s,0,sizeof(G{f}));s->room=sizeof z;{set}nx_hot_live[{f}]++;r=fr{f}(s,0);nx_hot_live[{f}]--;return r;}}\n", self.c(func.ret));
            let run = std::mem::replace(&mut funcs[f].body, body);
            funcs.push(Function { name: format!("fr{f}"), signature: format!("{} fr{f}(G{f}* s,int at)", self.c(func.ret)), body: run });
        }
    }
    /// ¿No queda en `e` nada que cerrar? Lo demás se puede soltar siempre.
    fn calm(&self, t: T, e: &str) -> String {
        let all = |v: Vec<String>| { let v: Vec<String> = v.into_iter().filter(|x| x != "1").collect(); if v.is_empty() { "1".to_owned() } else { format!("({})", v.join("&&")) } };
        if !crate::hot::closes(&self.p.types, t) { return "1".into(); }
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
    /// Los punteros que puede haber dentro de un valor hacia el marco de quien lo tiene. `None`: no se sabe decir.
    fn pointers(&self, t: T, e: &str, out: &mut Vec<String>, seen: &mut Vec<T>) -> Option<()> {
        match self.def(t) {
            TyDef::Slice(_) => out.push(format!("{e}.p")),
            TyDef::Struct { fields, .. } => for (i, f) in fields.iter().enumerate() { self.pointers(f.1, &format!("{e}.f{i}"), out, seen)?; },
            TyDef::Closure { caps, .. } => for (i, c) in caps.iter().enumerate() { if c.1 == CapMode::Ref { out.push(format!("{e}.c{i}")); } else { self.pointers(c.2, &format!("{e}.c{i}"), out, seen)?; } },
            TyDef::Enum { variants, .. } => for t in variants.iter().flat_map(|v| &v.1) { self.none(*t, seen)?; },
            TyDef::Array(e, _) | TyDef::List(e) => self.none(*e, seen)?,
            _ => {}
        }
        Some(())
    }
    fn none(&self, t: T, seen: &mut Vec<T>) -> Option<()> {
        if seen.contains(&t) { return Some(()); }
        seen.push(t);
        let mut out = vec![];
        self.pointers(t, "", &mut out, seen)?;
        out.is_empty().then_some(())
    }
    /// `fcross(f, h, marco, por qué)`: comprueba y pasa el marco de `f`, que va a empezar una vuelta del bucle `h`, a la función nueva. 0: no se puede.
    pub(super) fn cross(&mut self, change: Option<&Change>) -> Function {
        let mut o = String::from("{switch(f){\n");
        let mut list: Vec<_> = change.map_or(vec![], |c| c.changed.iter().collect());
        list.sort_by_key(|x| x.0);
        for (f, entries) in list {
            let (old, new) = (&change.unwrap().old.funcs[*f as usize], &self.p.funcs[*f as usize]);
            let _ = writeln!(o, "case {f}:{{G{f}* s=(G{f}*)z;switch(h){{");
            let mut entries: Vec<_> = entries.iter().collect();
            entries.sort_by_key(|x| x.0);
            for (h, entry) in entries {
                let _ = write!(o, "case {h}:{{");
                let stop = |when: &str, text: &str| format!("if({when}){{*why={};return 0;}}", c_string(text));
                let x = match entry { Ok(x) => x, Err(e) => { let _ = write!(o, "{}}}\n", stop("1", e)); continue; } };
                if let Some(m) = x.must.first() { o += &stop("s->came", &format!("el bucle usa `{}`, que se crea antes de entrar en él", m.1)); }
                o += &stop(&format!("sizeof(G{f})>s->room"), "tiene demasiadas variables nuevas");
                let n = old.locals.len();
                let moved = |l: usize| x.moves.iter().any(|m| m.0 as usize == l || m.1 as usize == l);
                // Los tipos son los nuevos: en estos sitios son los mismos.
                let left: Vec<usize> = (0..n).filter(|l| !x.keep.contains(&(*l as L))).collect();
                for l in &left {
                    let d = &new.locals[*l];
                    if d.is_ref || !self.droppable(d.ty) { continue; }
                    let c = self.calm(d.ty, &format!("s->l{l}"));
                    if c != "1" { o += &stop(&format!("!{c}"), &match &old.locals[*l].name { Some(n) => format!("la función nueva no tiene `{n}`, y hay que cerrarlo"), None => "el bucle tiene a medias algo que hay que cerrar".into() }); }
                }
                let still: Vec<usize> = (0..n).filter(|l| !moved(*l) && (x.keep.contains(&(*l as L)) || old.locals[*l].name.is_some() && old.locals[*l].name == new.locals[*l].name)).collect();
                for l in &x.keep {
                    let d = &new.locals[*l as usize];
                    let (mut at, e) = (vec![], format!("s->l{l}"));
                    let known = if d.is_ref { at.push(e); Some(()) } else { self.pointers(d.ty, &e, &mut at, &mut vec![]) };
                    if known.is_none() { o += &stop("1", "el bucle guarda vistas que no se sabe pasar"); }
                    for p in at {
                        let ok: String = still.iter().map(|k| format!("&&!(q>=(char*)&s->l{k}&&q<(char*)(&s->l{k}+1))")).collect();
                        let _ = write!(o, "{{char* q=(char*){p};{}}}", stop(&format!("q>=(char*)s&&q<(char*)s+s->room{ok}"), "el bucle mira una variable que ha cambiado"));
                    }
                }
                // A partir de aquí ya no se vuelve atrás.
                for l in left { let d = &new.locals[l]; if !d.is_ref && self.droppable(d.ty) { o += &self.drop(d.ty, &format!("s->l{l}")); } let _ = write!(o, "memset(&s->l{l},0,sizeof s->l{l});"); }
                let c = |g: &Self, l: L| format!("{}{}", g.c(new.locals[l as usize].ty), if new.locals[l as usize].is_ref { "*" } else { "" });
                for (i, m) in x.moves.iter().enumerate() { let _ = write!(o, "{{{} m{i}=s->l{};memset(&s->l{},0,sizeof m{i});", c(self, m.0), m.0, m.0); }
                for (i, m) in x.moves.iter().enumerate() { let _ = write!(o, "s->l{}=m{i};", m.1); }
                o.extend(x.moves.iter().map(|_| '}'));
                if let Some(first) = (n < new.locals.len()).then(|| format!("l{n}")).or_else(|| gathered(new).first().map(|l| format!("b{l}"))) { let _ = write!(o, "memset(&s->{first},0,(size_t)((char*)(s+1)-(char*)&s->{first}));"); }
                let _ = writeln!(o, "s->came=1;return {};}}", state(x.to));
            }
            o += "default:break;}break;}\n";
        }
        o += "default:break;}return 0;}\n";
        Function { name: "fcross".into(), signature: "int fcross(int f,int h,void* z,const char** why)".into(), body: o }
    }
}

/// Lo que lleva esas funciones, con la tabla que dice dónde está cada una.
fn emit(p: &Program, split: &Split, funcs: &[F], id: u64, base: u64, changed: &[F]) -> String {
    let n = p.funcs.len();
    // Las que van aquí: esas, sus cuerpos y lo que sueltan los marcos que nombran.
    let mut own: BTreeSet<usize> = funcs.iter().map(|f| *f as usize).collect();
    let (mut need, mut todo): (BTreeSet<Id>, Vec<Id>) = (BTreeSet::new(), vec![]);
    let ask = |text: &str, need: &mut BTreeSet<Id>, todo: &mut Vec<Id>| units::words(text, |w, _| if let Some(id) = split.names.get(w) && need.insert(*id) { todo.push(*id); });
    let run = |f: F| split.names.get(format!("fr{f}").as_str()).copied();
    for f in funcs { let id = Id::Func(*f as usize); need.insert(id); todo.push(id); if let Some(id) = run(*f) { need.insert(id); todo.push(id); } }
    ask("fcross", &mut need, &mut todo);
    while let Some(id) = todo.pop() {
        match id {
            Id::Forward(i) => if let Some(t) = split.pieces.forwards[i].0.iter().find_map(|n| split.pieces.types.get(n)) { need.insert(Id::Type(*t)); ask(&split.pieces.type_list[*t], &mut need, &mut todo); },
            Id::Text(i) => ask(&split.pieces.strings[i].1, &mut need, &mut todo),
            Id::Foreign(i) => ask(&split.pieces.foreign[i].1, &mut need, &mut todo),
            Id::Helper(i) => { let h = &split.pieces.helpers[i]; ask(&h.signature, &mut need, &mut todo); ask(&h.body, &mut need, &mut todo); }
            Id::Func(i) => {
                ask(&split.pieces.funcs[i].signature, &mut need, &mut todo);
                if i >= n { own.insert(i); }
                if own.contains(&i) { ask(&split.pieces.funcs[i].body, &mut need, &mut todo); }
            }
            Id::Type(_) | Id::Extern(_) => {}
        }
    }
    let mut w = Writer { split, out: String::new(), names: HashMap::new(), table: 0 };
    for id in &need {
        match id {
            Id::Forward(i) => w.line(&split.pieces.forwards[*i].1, ""),
            Id::Type(i) => w.line(&split.pieces.type_list[*i], ""),
            Id::Text(i) => w.line(&split.pieces.strings[*i].1, ""),
            Id::Foreign(i) => w.line(&split.pieces.foreign[*i].1, ""),
            Id::Helper(i) => w.line(&format!("static {}", split.pieces.helpers[*i].signature), ";"),
            Id::Func(i) => {
                let f = &split.pieces.funcs[*i];
                if *i < n { w.line(&format!("typedef {}", f.signature.replacen(&f.name, &format!("(*nT{i})"), 1)), ";"); }
                if own.contains(i) { w.line(&format!("static {}", f.signature), ";"); }
            }
            Id::Extern(i) => w.line(&split.externs[*i], ";"),
        }
    }
    for id in &need { if let Id::Helper(i) = id { let h = &split.pieces.helpers[*i]; w.table = 0; w.line(&format!("static {}", h.signature), ""); w.table = n; w.line(&h.body, ""); } }
    for f in &own { let f = &split.pieces.funcs[*f]; w.table = 0; w.line(&format!("static {}", f.signature), ""); w.table = n; w.line(&f.body, ""); }
    let mut out = w.out;
    let name = |id: Id| if let Id::Func(i) = id { split.stable[i].clone() } else { unreachable!("función") };
    out += "static const nx_hot_fn nx_fns[]={";
    for f in funcs { let _ = write!(out, "{{{f},(void*){},{}}},", name(Id::Func(*f as usize)), run(*f).map_or("0".into(), |r| format!("(void*){}", name(r)))); }
    let list: String = changed.iter().map(|f| format!("{f},")).collect();
    let _ = writeln!(out, "{{0,0,0}}}};static const int nx_list[]={{{list}0}};\n{}", split.pieces.files.replace("nx_files[]", "nx_names[]"));
    let _ = writeln!(out, "NX_EXPORT const nx_hot_gen {}={{{id},{base},{},{},nx_fns,nx_list,nx_names,{}}};", if id == 0 { "nx_gen_first" } else { "nx_gen" }, funcs.len(), changed.len(), name(split.names["fcross"]));
    out
}
fn split<'a>(p: &Program, pieces: &'a Pieces, id: u64) -> Result<Split<'a>, String> {
    if p.funcs.len() > 60_000 { return Err("el programa tiene demasiadas funciones para cambiarlo en marcha".into()); }
    let (names, externs) = known(pieces).ok_or("falta una función de la biblioteca de C")?;
    Ok(Split { pieces, names, stable: (0..pieces.funcs.len()).map(|i| format!("nh{i}_{id}")).collect(), externs })
}

/// El ejecutable: el arranque y la biblioteca de C, y el programa.
pub fn host(p: &Program) -> Result<[String; 2], String> {
    let mut pieces = pieces_of(p, Start::Main, &[], false, Some(None));
    let part = { let s = split(p, &pieces, 0)?; format!("{PART}{CORE}extern nx_u64 nx_caller;\n{HOT}{}", emit(p, &s, &(0..p.funcs.len() as F).collect::<Vec<_>>(), 0, 0, &[])) };
    // Un cambio puede usar cualquier función de la biblioteca de C.
    let all = crate::stdlib::MODULES.iter().flat_map(|m| m.1.split("@extern(\"").skip(1)).filter_map(|r| r.split('"').next()).map(|n| format!("nx_{n}"))
        .chain(["nx_drop_RawFile", "nx_drop_RawDir", "nx_drop_RawSocket", "nx_drop_MockResource", "nx_task_keep", "nx_task_fetch", "nx_task_new"].map(String::from)).filter(|n| declaration(n).is_some());
    pieces.externs.extend(all);
    let mut main = format!("#define NX_UNITS\n{HOST}{CORE}NX_EXPORT nx_u64 nx_caller;\n");
    for n in &pieces.externs { let _ = writeln!(main, "#define NX_USE_{}", n.trim_start_matches("nx_")); }
    for l in STD.split_inclusive('\n') {
        let shared = l.starts_with("static ") && l.find('(').is_some_and(|at| pieces.externs.contains(l[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap()));
        if shared { let l = &l["static ".len()..]; main += "NX_EXPORT "; main += l.strip_prefix("inline ").unwrap_or(l); } else { main += l; }
    }
    main += HOT;
    let s = split(p, &pieces, 0)?;
    // `nx_program` y lo que necesita: tipos y ayudas, y las funciones por la tabla.
    let entry = Entry(&s).write(p);
    main += &entry;
    Ok([main, part])
}
/// Escribe el arranque: como `emit` sin funciones propias.
struct Entry<'a>(&'a Split<'a>);
impl Entry<'_> {
    fn write(&self, p: &Program) -> String {
        let (s, n) = (self.0, p.funcs.len());
        let (mut need, mut todo): (BTreeSet<Id>, Vec<Id>) = (BTreeSet::new(), vec![]);
        let ask = |text: &str, need: &mut BTreeSet<Id>, todo: &mut Vec<Id>| units::words(text, |w, _| if let Some(id) = s.names.get(w) && need.insert(*id) { todo.push(*id); });
        ask(&s.pieces.entry, &mut need, &mut todo);
        while let Some(id) = todo.pop() {
            match id {
                Id::Forward(i) => if let Some(t) = s.pieces.forwards[i].0.iter().find_map(|n| s.pieces.types.get(n)) { need.insert(Id::Type(*t)); ask(&s.pieces.type_list[*t], &mut need, &mut todo); },
                Id::Text(i) => ask(&s.pieces.strings[i].1, &mut need, &mut todo),
                Id::Helper(i) => { let h = &s.pieces.helpers[i]; ask(&h.signature, &mut need, &mut todo); ask(&h.body, &mut need, &mut todo); }
                Id::Func(i) => ask(&s.pieces.funcs[i].signature, &mut need, &mut todo),
                _ => {}
            }
        }
        let mut w = Writer { split: s, out: String::from("extern const nx_hot_gen nx_gen_first;\n"), names: HashMap::new(), table: 0 };
        for id in &need {
            match id {
                Id::Forward(i) => w.line(&s.pieces.forwards[*i].1, ""),
                Id::Type(i) => w.line(&s.pieces.type_list[*i], ""),
                Id::Text(i) => w.line(&s.pieces.strings[*i].1, ""),
                Id::Helper(i) => w.line(&format!("static {}", s.pieces.helpers[*i].signature), ";"),
                Id::Func(i) if *i < n => { let f = &s.pieces.funcs[*i]; w.line(&format!("typedef {}", f.signature.replacen(&f.name, &format!("(*nT{i})"), 1)), ";"); }
                _ => {}
            }
        }
        for id in &need { if let Id::Helper(i) = id { let h = &s.pieces.helpers[*i]; w.table = 0; w.line(&format!("static {}", h.signature), ""); w.table = n; w.line(&h.body, ""); } }
        w.table = n;
        w.line(&format!("static int nx_program(void){{nx_hot_start(&nx_gen_first);{}}}", s.pieces.entry), "");
        w.out
    }
}

/// La biblioteca de un cambio, hecho sobre el que tiene el número `base`.
pub fn library(p: &Program, change: &Change, id: u64, base: u64) -> Result<String, String> {
    let mut changed: Vec<F> = change.changed.keys().copied().collect();
    changed.sort();
    let funcs: Vec<F> = changed.iter().copied().chain(change.old.funcs.len() as F..p.funcs.len() as F).collect();
    let pieces = pieces_of(p, Start::Main, &[], false, Some(Some(Change { old: change.old, changed: change.changed })));
    let s = split(p, &pieces, id)?;
    Ok(format!("{GUEST}{CORE}NX_STATE nx_u64 nx_caller;\n{HOT}{}", emit(p, &s, &funcs, id, base, &changed)))
}
