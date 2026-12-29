//! `nexo fmt --fix-names`: cambia los nombres que se salen de la convención en todo el programa
//! (F0-D14 §2.3, F0-D15 §5.2).
//!
//! No sustituye texto: el comprobador dice qué declaración nombra cada sitio (`notes.rs`), y las
//! variables y los parámetros de tipo se siguen por cómo está escrito. Después vuelve a comprobar
//! el programa cambiado y exige que cada nombre se refiera a lo mismo y que el código sea igual.
//! Si algo no cuadra no se cambia nada: ni se añaden sufijos ni se deja a medias.
use crate::ast::*;
use crate::check::{self, Checker, Item};
use crate::ir::{self, TyDef};
use crate::naming::{self, Odd};
use crate::notes::{Named, Notes};
use crate::{diag, lex, parse};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Un sitio de un archivo, con su posición en el texto.
pub type Place = (PathBuf, u32);

/// A qué se refiere un nombre escrito.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Target { /** Lo que se declara ahí. */ At(Place), Module(String), /** Algo del lenguaje. */ Other(String) }

struct File { /** Como lo llama el comprobador. */ name: String, path: PathBuf, text: String, /** De la biblioteca o de otro paquete: no se toca. */ std: bool }
/// Un nombre fuera de la convención, y por qué no se cambia si es que no.
struct Wrong { at: Place, odd: Odd, target: Target, keep: Option<String> }

/// Un programa ya comprobado.
struct Seen { files: Vec<File>, sites: BTreeMap<Place, (u32, Target)>, wrong: Vec<Wrong>, program: ir::Program, /** Los archivos que se pueden cambiar aunque sean de otro paquete. */ given: BTreeSet<PathBuf> }

/// Textos cambiados, por su ruta completa.
type Texts = HashMap<PathBuf, String>;

pub(crate) fn bare_text(s: &str) -> &str { s.strip_prefix('\u{feff}').unwrap_or(s) }
pub(crate) fn whole(path: &str) -> PathBuf { std::fs::canonicalize(path).unwrap_or_else(|_| path.into()) }

/// `known`: los archivos del programa, si ya se saben, para leerlos de `texts`.
fn see(root: &str, known: &[File], texts: &Texts, given: &BTreeSet<PathBuf>) -> Result<Seen, Box<check::Rejected>> {
    let open: HashMap<PathBuf, String> = known.iter().filter_map(|f| Some((f.name.clone().into(), texts.get(&f.path)?.clone()))).collect();
    let src = match open.get(Path::new(root)) {
        Some(s) => s.clone(),
        None => std::fs::read_to_string(root).map_err(|e| Box::new((vec![(root.to_owned(), String::new())], vec![*diag::Diag::new(0, 0, 0, "NX-E1321", format!("no puedo leerlo: {e}"))])))?,
    };
    let (program, (files, sites, wrong)) = check::compile_noted(root, &src, false, Rc::new(open), |c| look(c, given)).map_err(Box::new)?;
    Ok(Seen { files, sites, wrong, program, given: given.clone() })
}

type Looked = (Vec<File>, BTreeMap<Place, (u32, Target)>, Vec<Wrong>);
fn look(c: &Checker, given: &BTreeSet<PathBuf>) -> Looked {
    let notes = c.notes.as_ref().unwrap().borrow();
    let files: Vec<File> = c.files.iter().enumerate().map(|(i, (name, text))| {
        let of = c.modules.iter().position(|m| m.file == i as u32);
        let std = of.is_none_or(|m| c.modules[m].name.starts_with("std."));
        let path = if std { name.into() } else { whole(name) };
        // Otro paquete solo cambia si también se ha dado su carpeta.
        let std = std || c.package(of.unwrap()) != 1 && !given.contains(&path);
        File { name: name.clone(), path, text: text.clone(), std }
    }).collect();
    let asts: Vec<Vec<Decl>> = files.iter().enumerate().map(|(i, f)| parse::parse(i as u32, lex::lex(i as u32, &f.text).unwrap()).unwrap()).collect();
    let mut index = Index { c, notes: &notes, files: &files, named: HashMap::new(), assocs: HashMap::new(), params: HashMap::new(), given: HashMap::new() };
    for (m, module) in c.modules.iter().enumerate() {
        for d in &asts[module.file as usize] {
            let (Decl::Trait { name, .. } | Decl::Alias { name, .. }) = d else { continue };
            let Some((it, _)) = module.items.get(&name.name) else { continue };
            index.named.insert((m, name.name.as_str()), name.span.start);
            if let (Item::Trait(t), Decl::Trait { assoc, generics, .. }) = (it, d) {
                index.assocs.insert(*t, (module.file, assoc.iter().map(|a| a.name.span.start).collect()));
                index.params.insert(*t, generics.iter().map(|g| g.name.span).collect());
            }
        }
    }
    // El método de un `impl` se llama como dice su trait: son un solo nombre.
    for m in &c.methods {
        let Some((t, _)) = &m.tr else { continue };
        for (n, f) in &m.fns { if let Some(of) = c.traits[*t].methods.get(n) { index.given.insert(*f, *of); } }
    }
    let mut w = Walk { x: &index, file: 0, vars: vec![], types: vec![], sites: BTreeMap::new(), generics: vec![], variants: HashSet::new(), bound: vec![] };
    let mut wrong = vec![];
    for (i, f) in files.iter().enumerate().filter(|(_, f)| !f.std) {
        w.file = i as u32;
        w.generics.clear();
        for d in &asts[i] { w.decl(d); }
        w.wheres(&f.text);
        let known = observed(&asts[i]);
        let bound = std::mem::take(&mut w.bound);
        for odd in naming::check(&asts[i]).into_iter().chain(bound) {
            let at = (f.path.clone(), odd.span.start);
            if w.variants.contains(&(i as u32, odd.span.start)) { continue; }
            if asts[i].iter().any(|d| matches!(d, Decl::Mod { name, .. } if name.span == odd.span)) {
                let keep = Some(format!("renombra tú el archivo `{}.n` y su carpeta, si la tiene, y cambia el nombre donde se use", odd.name));
                wrong.push(Wrong { target: Target::Other(odd.name.clone()), at, odd, keep });
                continue;
            }
            if wrong.iter().any(|w: &Wrong| w.at == at) { continue; }
            let Some((_, target)) = w.sites.get(&at).cloned() else { continue };
            let keep = known.get(&odd.span.start).cloned();
            wrong.push(Wrong { at, odd, target, keep });
        }
    }
    let sites = std::mem::take(&mut w.sites);
    (files, sites, wrong)
}

/// Los nombres que se ven al ejecutar el programa: cambiarlos cambiaría lo que hace.
fn observed(ast: &[Decl]) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    for d in ast {
        match d {
            Decl::Adt(a) => {
                let has = |n: &str| a.derives.iter().any(|d| d.name == n);
                let why = |json: bool| match (has("Format"), json && (has("JsonEncode") || has("JsonDecode"))) {
                    (true, true) => Some("sale al mostrar el valor y en su JSON"),
                    (true, false) => Some("sale al mostrar el valor"),
                    (false, true) => Some("sale en su JSON"),
                    _ => None,
                };
                let mut put = |n: &Ident, json, fix: &str| if let Some(w) = why(json) { out.insert(n.span.start, format!("{w}, por su `@derive`{}", if json && !has("Format") { fix } else { "" })); };
                put(&a.name, false, "");
                match &a.body {
                    // Con `@json(name: …)`, su nombre aquí ya no es el de fuera.
                    AdtBody::Struct(fs) => for f in fs { put(&f.name, f.json.is_none(), &format!("; con `@json(name: \"{}\")` encima ya se puede cambiar", f.name.name)); },
                    AdtBody::Enum(vs) => for v in vs { put(&v.name, true, ""); },
                    AdtBody::Handle(_) => {}
                }
            }
            Decl::Fn(f) => {
                let new = naming::function(&f.name.name);
                if new == "Main" { out.insert(f.name.span.start, "el programa empezaría por ella".into()); }
                else if check::names_test(&new) && !check::names_test(&f.name.name) { out.insert(f.name.span.start, "`nexo test` la tomaría por una prueba".into()); }
            }
            _ => {}
        }
    }
    out
}

/// Dónde se declara lo que el comprobador conoce por un número.
struct Index<'a> {
    c: &'a Checker,
    notes: &'a Notes,
    files: &'a [File],
    /// Traits y alias, por módulo y nombre.
    named: HashMap<(usize, &'a str), u32>,
    /// Los tipos asociados de cada trait, y su archivo.
    assocs: HashMap<usize, (u32, Vec<u32>)>,
    /// Los parámetros de tipo de cada trait.
    params: HashMap<usize, Vec<Span>>,
    /// El método del trait al que da cuerpo cada método de un `impl`.
    given: HashMap<usize, usize>,
}
impl Index<'_> {
    fn at(&self, file: u32, start: u32) -> Target { Target::At((self.files[file as usize].path.clone(), start)) }
    fn in_module(&self, m: usize, s: Span) -> Target { self.at(self.c.modules[m].file, s.start) }
    fn item(&self, it: Item) -> Target {
        let c = self.c;
        let named = |m: usize, n: &str| self.named.get(&(m, n)).map_or_else(|| Target::Other(n.to_owned()), |s| self.at(c.modules[m].file, *s));
        match it {
            Item::Module(m) => Target::Module(c.modules[m].name.clone()),
            Item::Fn(f) => { let f = &c.fns[*self.given.get(&f).unwrap_or(&f)]; self.in_module(f.module, f.decl.name.span) }
            Item::Adt(a) => self.in_module(c.adts[a].module, c.adts[a].decl.name.span),
            Item::Variant(a, v) => match &c.adts[a].decl.body { AdtBody::Enum(vs) => self.in_module(c.adts[a].module, vs[v].name.span), _ => unreachable!() },
            Item::Const(k) => self.in_module(c.consts[k].module, c.consts[k].at),
            Item::Trait(t) => named(c.traits[t].module, &c.traits[t].name),
            Item::Alias(a) => {
                let m = c.aliases[a].1;
                let name = c.modules[m].items.iter().find(|(n, i)| i.0 == it && self.named.contains_key(&(m, n.as_str()))).map(|x| x.0.as_str());
                named(m, name.unwrap_or(""))
            }
        }
    }
    fn assoc(&self, tr: usize, i: usize) -> Target { let (f, v) = &self.assocs[&tr]; self.at(*f, v[i]) }
    /// El parámetro de tipo `i` de un dueño: los de fuera van delante.
    fn generic(&self, owner: u32, i: usize) -> Option<Target> {
        let c = self.c;
        // En un trait, el primero es `Self`.
        if let Some(t) = c.traits.iter().position(|t| t.owner == owner) { return Some(self.in_module(c.traits[t].module, *self.params[&t].get(i.checked_sub(1)?)?)); }
        let (m, gs, skip) = if let Some(a) = c.adts.iter().find(|a| a.owner == owner) { (a.module, &a.decl.generics, 0) } else {
            let f = c.fns.iter().find(|f| f.owner == owner)?;
            (f.module, &f.decl.generics, c.owners[owner as usize].names.len() - f.decl.generics.len())
        };
        Some(self.in_module(m, gs.get(i.checked_sub(skip)?)?.name.span))
    }
}

/// Recorre un archivo y apunta qué nombra cada sitio.
struct Walk<'a> {
    x: &'a Index<'a>,
    file: u32,
    /// De fuera adentro: el último con un nombre es el que vale.
    vars: Vec<(String, Target)>,
    types: Vec<(String, Target)>,
    sites: BTreeMap<Place, (u32, Target)>,
    /// Los parámetros de tipo declarados, en orden.
    generics: Vec<(u32, String, Target)>,
    /// Nombres sueltos de un patrón que son una variante y no una variable.
    variants: HashSet<(u32, u32)>,
    /// Los que son una variable y no lo parecen.
    bound: Vec<Odd>,
}

impl Walk<'_> {
    fn here(&self, s: Span) -> Target { self.x.at(self.file, s.start) }
    fn put(&mut self, n: &str, s: Span, t: Target) {
        // Lo que escribe el compilador, o va entre paréntesis, no está ahí con ese nombre.
        let f = &self.x.files[self.file as usize];
        let Some(rest) = f.text.get(s.start as usize..s.end as usize) else { return };
        let start = s.start + (rest.len() - rest.trim_start_matches(['(', ' ', '\t', '\r', '\n']).len()) as u32;
        if f.text[start as usize..].starts_with(n) { self.sites.insert((f.path.clone(), start), (start + n.len() as u32, t)); }
    }
    fn noted(&self, s: Span) -> Option<Target> {
        Some(match *self.x.notes.names.get(&(self.file, s.start, s.end))? {
            Named::Item(it) => self.x.item(it),
            Named::Field(a, i) => {
                let a = &self.x.c.adts[a];
                let AdtBody::Struct(fs) = &a.decl.body else { return None };
                self.x.in_module(a.module, fs[i].name.span)
            }
            Named::Data(a, v, i) => {
                let a = &self.x.c.adts[a];
                let AdtBody::Enum(vs) = &a.decl.body else { return None };
                self.x.in_module(a.module, vs[v].labels[i].span)
            }
        })
    }
    /// Un nombre que el comprobador resolvió.
    fn use_(&mut self, n: &Ident) {
        let t = self.noted(n.span).unwrap_or_else(|| Target::Other(n.name.clone()));
        self.put(&n.name, n.span, t);
    }
    fn declare(&mut self, n: &Ident) -> Target { let t = self.here(n.span); self.put(&n.name, n.span, t.clone()); t }
    fn var(&mut self, n: &Ident) { let t = self.declare(n); self.vars.push((n.name.clone(), t)); }

    fn decl(&mut self, d: &Decl) {
        let types = self.types.len();
        match d {
            Decl::Fn(f) => { self.declare(&f.name); self.func(f); }
            Decl::Adt(a) => {
                self.declare(&a.name);
                self.generics(&a.generics);
                if let Some(x) = &a.storage { self.ty(&x.element); for n in x.copy.iter().chain(&x.drop) { self.use_(n); } }
                match &a.body {
                    AdtBody::Struct(fs) => for f in fs { self.declare(&f.name); self.ty(&f.ty); },
                    AdtBody::Enum(vs) => for v in vs { self.declare(&v.name); for n in &v.labels { self.declare(n); } for t in &v.payload { self.ty(t); } },
                    AdtBody::Handle(_) => {}
                }
            }
            Decl::Const { name, ty, value, .. } => { self.declare(name); self.ty(ty); self.expr(value); }
            Decl::Alias { name, ty, .. } => { self.declare(name); self.ty(ty); }
            Decl::Trait { name, generics, assoc, methods, .. } => {
                self.declare(name);
                for a in assoc { let t = self.declare(&a.name); self.types.push((a.name.name.clone(), t)); }
                self.generics(generics);
                for a in assoc { self.bounds(&a.bounds); }
                for m in methods { self.declare(&m.name); self.func(m); }
            }
            Decl::Impl { generics, tr, ty, assoc, methods } => {
                let of = match &tr.kind { TypeKind::Path(p, _) => p.last().and_then(|n| self.x.notes.names.get(&(self.file, n.span.start, n.span.end))), _ => None };
                let of = if let Some(Named::Item(Item::Trait(t))) = of { Some(*t) } else { None };
                for a in assoc {
                    let t = of.and_then(|t| Some(self.x.assoc(t, self.x.c.traits[t].assoc.iter().position(|x| x.0 == a.name.name)?))).unwrap_or_else(|| self.here(a.name.span));
                    self.put(&a.name.name, a.name.span, t.clone());
                    self.types.push((a.name.name.clone(), t));
                }
                self.generics(generics);
                self.ty(tr);
                self.ty(ty);
                for a in assoc { if let Some(t) = &a.ty { self.ty(t); } }
                for m in methods {
                    let t = of.and_then(|t| self.x.c.traits[t].methods.get(&m.name.name)).map_or_else(|| self.here(m.name.span), |f| self.x.item(Item::Fn(*f)));
                    self.put(&m.name.name, m.name.span, t);
                    self.func(m);
                }
            }
            Decl::Extend { ty, methods } => {
                // `extend Caja<T>`: ahí se declara `T`, si no es un tipo que ya exista.
                if let TypeKind::Path(p, args) = &ty.kind {
                    for n in p { self.use_(n); }
                    for a in args {
                        if let TypeKind::Path(p, sub) = &a.kind && let [n] = p.as_slice() && sub.is_empty() && self.noted(n.span).is_none() && check::builtin(&n.name).is_none() {
                            let t = self.declare(n);
                            self.types.push((n.name.clone(), t));
                        } else { self.ty(a); }
                    }
                }
                for m in methods { self.declare(&m.name); self.func(m); }
            }
            Decl::Mod { name, .. } => self.use_(name),
            Decl::Use { items, .. } => for i in items {
                for n in &i.path { self.use_(n); }
                // El nombre que le da `as`: si es el mismo, cambia con él.
                let last = i.path.last().unwrap();
                if i.alias.span != last.span { let t = self.noted(last.span).unwrap_or_else(|| Target::Other(last.name.clone())); self.put(&i.alias.name, i.alias.span, t); }
            },
            Decl::UseExtension(p) => for n in p { self.use_(n); },
        }
        self.types.truncate(types);
    }
    fn generics(&mut self, gs: &[Generic]) {
        for g in gs {
            let t = self.declare(&g.name);
            self.types.push((g.name.name.clone(), t.clone()));
            self.generics.push((g.name.span.start, g.name.name.clone(), t));
        }
        for g in gs { self.bounds(&g.bounds); }
    }
    fn bounds(&mut self, bs: &[Bound]) {
        for b in bs {
            match b { Bound::Trait(t) => self.ty(t), Bound::Call { params, names, ret, origins, .. } => {
                let n = self.vars.len();
                for p in params { self.ty(&p.1); }
                for p in names.iter().flatten() { self.var(p); }
                self.ty(ret);
                self.origins(origins);
                self.vars.truncate(n);
            } }
        }
    }
    /// Los parámetros que nombran `from`, `result_from` y `retains`.
    fn origins(&mut self, p: &Provenance) {
        for n in p.names() { if let Some(t) = self.vars.iter().rev().find(|x| x.0 == n.name).map(|x| x.1.clone()) { self.put(&n.name, n.span, t); } }
    }
    /// `where T: …` sobre un parámetro de la propia declaración: el árbol no guarda ese sitio.
    fn wheres(&mut self, text: &str) {
        use lex::Tok;
        let toks = lex::lex(self.file, text).unwrap();
        for i in 0..toks.len() {
            if toks[i].tok != Tok::Kw("where") { continue; }
            let (mut j, mut depth) = (i, 0);
            while let Some(t) = toks.get(j) {
                match &t.tok {
                    Tok::Eof | Tok::Sym(";") => break,
                    Tok::Sym("{") if toks[j - 1].tok == Tok::Kw("with") => depth += 1,
                    Tok::Sym("{") if depth == 0 => break,
                    Tok::Sym("<" | "(") => depth += 1,
                    Tok::Sym(">" | ")" | "}") => depth -= 1,
                    _ => {}
                }
                if depth == 0 && matches!(t.tok, Tok::Kw("where") | Tok::Sym(",")) && let (Tok::Name(n), Tok::Sym(":")) = (&toks[j + 1].tok, &toks[j + 2].tok) {
                    let s = Span { start: toks[j + 1].start, end: toks[j + 1].end };
                    let known = self.sites.contains_key(&(self.x.files[self.file as usize].path.clone(), s.start));
                    if !known && let Some(g) = self.generics.iter().filter(|g| g.0 < s.start && g.1 == *n).max_by_key(|g| g.0).cloned() { self.put(n, s, g.2); }
                }
                j += 1;
            }
        }
    }
    fn ty(&mut self, t: &Type) {
        match &t.kind {
            TypeKind::Unit | TypeKind::Int(_) | TypeKind::Bool(_) => {}
            TypeKind::Named(n, v) => { self.of_type(n); self.ty(v); }
            TypeKind::Dyn(bs) => self.bounds(bs),
            TypeKind::Work(t, _) => self.ty(t),
            TypeKind::Path(p, args) => {
                match self.types.iter().rev().find(|x| x.0 == p[0].name).map(|x| x.1.clone()) {
                    Some(t) => { self.put(&p[0].name, p[0].span, t); for n in &p[1..] { self.of_type(n); } }
                    None => for n in p { self.use_(n); },
                }
                for a in args { self.ty(a); }
            }
        }
    }
    /// Un tipo asociado o un parámetro constante, dichos por su nombre.
    fn of_type(&mut self, n: &Ident) {
        let at = (self.file, n.span.start);
        let t = match (self.x.notes.assocs.get(&at), self.x.notes.generics.get(&at)) {
            (Some((t, i)), _) => Some(self.x.assoc(*t, *i)),
            (_, Some((o, i))) => self.x.generic(*o, *i),
            _ => None,
        };
        self.put(&n.name, n.span, t.unwrap_or_else(|| Target::Other(n.name.clone())));
    }

    fn func(&mut self, f: &FnDecl) {
        let (vars, types) = (self.vars.len(), self.types.len());
        self.generics(&f.generics);
        for w in &f.wheres {
            if let Some(t) = self.types.iter().rev().find(|x| x.0 == w.name.name).map(|x| x.1.clone()) { self.put(&w.name.name, w.name.span, t); }
            self.bounds(&w.bounds);
        }
        // Un valor por defecto no ve los demás parámetros.
        for p in &f.params { if let Some(d) = &p.default { self.expr(d); } }
        for p in &f.params { if let Some(t) = &p.ty { self.ty(t); } self.var(&p.name); }
        if let Some(t) = &f.ret { self.ty(t); }
        self.origins(&f.origins);
        if let Some(b) = &f.body { self.block(b); }
        self.vars.truncate(vars);
        self.types.truncate(types);
    }
    fn block(&mut self, b: &Block) {
        let n = self.vars.len();
        for s in &b.stmts { self.stmt(s); }
        self.vars.truncate(n);
    }
    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => { if let Some(t) = ty { self.ty(t); } self.expr(value); self.var(name); }
            StmtKind::Assign(a, b) | StmtKind::Compound(_, a, b, _) => { self.expr(a); self.expr(b); }
            StmtKind::Return(e) => if let Some(e) = e { self.expr(e); },
            StmtKind::Value(e) | StmtKind::Yield(e) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::If(c, a, b) => { self.expr(c); self.block(a); if let Some(b) = b { self.block(b); } }
            StmtKind::While(c, b) => { self.expr(c); self.block(b); }
            StmtKind::For { name, iter, body, .. } => { self.expr(iter); let n = self.vars.len(); self.var(name); self.block(body); self.vars.truncate(n); }
            StmtKind::Region { name, capacity: e, body, .. } | StmtKind::Guard { name, value: e, body } => { self.expr(e); let n = self.vars.len(); self.var(name); self.block(body); self.vars.truncate(n); }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Match(e, arms) => self.arms(e, arms),
            StmtKind::Block(b) => self.block(b),
        }
    }
    fn arms(&mut self, e: &Expr, arms: &[Arm]) {
        self.expr(e);
        for a in arms {
            let n = self.vars.len();
            self.pattern(&a.pat, n);
            if let Some(g) = &a.guard { self.expr(g); }
            self.block(&a.body);
            self.vars.truncate(n);
        }
    }
    /// `from`: desde dónde están en `vars` los nombres de este brazo.
    fn pattern(&mut self, p: &Pattern, from: usize) {
        match &p.kind {
            PatKind::Bind(m, n) => if *m == Mode::View && self.noted(n.span).is_some() { self.variants.insert((self.file, n.span.start)); self.use_(n); } else {
                // En `A(x) or B(x)`, `x` es una sola variable.
                match self.vars[from..].iter().find(|v| v.0 == n.name).map(|v| v.1.clone()) { Some(t) => self.put(&n.name, n.span, t), None => self.var(n) }
                self.bound.extend(naming::bound(n));
            },
            PatKind::Ctor(path, ps) => { for n in path { self.use_(n); } for p in ps { self.pattern(p, from); } }
            PatKind::Or(ps) => for p in ps { self.pattern(p, from); },
            PatKind::Str(_) | PatKind::Any | PatKind::Int(_) | PatKind::Bool(_) | PatKind::Unit => {}
        }
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit => {}
            // `mem.OffsetOf<P>("x")`: el nombre de un campo, entre comillas.
            ExprKind::Str(ps) if let [StrPart::Text(n)] = ps.as_slice() && let Some(t) = self.noted(Span { start: e.span.start + 1, end: e.span.end.saturating_sub(1) }) => self.put(n, Span { start: e.span.start + 1, end: e.span.end - 1 }, t),
            ExprKind::Str(ps) => for p in ps { if let StrPart::Hole(e) = p { self.expr(e); } },
            ExprKind::Name(n) => {
                let known = self.vars.iter().rev().chain(self.types.iter().rev()).find(|x| x.0 == *n).map(|x| x.1.clone());
                let t = known.or_else(|| self.noted(e.span)).unwrap_or_else(|| Target::Other(n.clone()));
                self.put(n, e.span, t);
            }
            ExprKind::Generic(e, ts) => { self.expr(e); for t in ts { self.ty(t); } }
            ExprKind::List(v) => for e in v { self.expr(e); },
            ExprKind::Field(b, n) => { self.expr(b); self.use_(n); }
            ExprKind::Access(_, e) | ExprKind::Try(e) | ExprKind::Await(e) | ExprKind::Neg(e) | ExprKind::Not(e) => self.expr(e),
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b, _) | ExprKind::Range { lo: a, hi: b, .. } => { self.expr(a); self.expr(b); }
            ExprKind::Call(f, args) => {
                self.expr(f);
                for a in args {
                    if let Some(l) = &a.label {
                        match self.x.notes.labels.get(&(self.file, l.span.start)) {
                            Some((f, i)) => { let f = &self.x.c.fns[*f]; let t = self.x.in_module(f.module, f.decl.params[*i].name.span); self.put(&l.name, l.span, t); }
                            None => self.use_(l),
                        }
                    }
                    self.expr(&a.value);
                }
            }
            ExprKind::If(c, a, b) => { self.expr(c); self.block(a); self.block(b); }
            ExprKind::Match(e, arms) => self.arms(e, arms),
            ExprKind::Closure(c) => {
                for (_, n) in c.captures.iter().flatten() { if let Some(t) = self.vars.iter().rev().find(|x| x.0 == n.name).map(|x| x.1.clone()) { self.put(&n.name, n.span, t); } }
                let n = self.vars.len();
                for p in &c.params { if let Some(t) = &p.ty { self.ty(t); } }
                for p in &c.params { self.var(&p.name); }
                if let Some(t) = &c.ret { self.ty(t); }
                self.origins(&c.origins);
                self.block(&c.body);
                self.vars.truncate(n);
            }
        }
    }
}

// ---- El cambio ----

/// Un nombre que cambia: dónde se declara y en cuántos sitios está.
#[derive(Debug)]
pub struct Change { pub at: Place, pub old: String, pub new: String, pub sites: usize }
/// Uno que se queda como está, o que impide el cambio, y por qué.
#[derive(Debug)]
pub struct Stay { pub at: Place, pub old: String, pub new: String, pub why: String }

#[derive(Debug, Default)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub kept: Vec<Stay>,
    /// Si hay alguno, no se cambia nada.
    pub blocked: Vec<Stay>,
    /// Los archivos que cambian: ruta, texto de antes y de después.
    pub files: Vec<(PathBuf, String, String)>,
    /// Todos los del programa que no son de la biblioteca.
    pub all: Vec<PathBuf>,
}

/// Qué nombre nuevo toma cada declaración.
type Names = BTreeMap<Target, (String, String)>;

/// Los módulos que declara un archivo. Vale aunque tenga errores.
pub(crate) fn declares(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(toks) = lex::lex(0, bare_text(&text)) else { return vec![] };
    toks.windows(2).filter_map(|t| match (&t[0].tok, &t[1].tok) { (lex::Tok::Kw("mod"), lex::Tok::Name(n)) => Some(n.clone()), _ => None }).collect()
}
/// El archivo de un módulo suyo: al lado si es la raíz de un programa, y si no en su carpeta.
pub(crate) fn child(path: &Path, name: &str) -> PathBuf {
    let inner = path.with_extension("").join(format!("{name}.n"));
    let file = if inner.is_file() { inner } else { path.with_file_name(format!("{name}.n")) };
    std::fs::canonicalize(&file).unwrap_or(file)
}
/// Los archivos que tienen a `path` por módulo.
pub(crate) fn parents(path: &Path) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else { return vec![] };
    let mut near: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).filter(|p| p != path && p.extension().is_some_and(|x| x == "n")).collect();
    near.push(dir.with_extension("n"));
    near.retain(|p| declares(p).iter().any(|n| child(p, n) == path));
    near.sort();
    near
}

/// Un programa que no se puede cambiar: sus errores, o de qué otro archivo es módulo.
pub enum Trouble { Errors(Box<check::Rejected>), Part { module: PathBuf, of: PathBuf } }

/// Qué nombra cada sitio de un programa, en texto: para comparar con el compilador en Nexo.
pub fn told(root: &str) -> String {
    let Ok(s) = see(root, &[], &Texts::new(), &BTreeSet::new()) else { return "no compila\n".into() };
    let out: String = s.sites.iter().map(|((p, start), (end, t))| format!("{} {start}-{end} {}\n", p.display(), match t {
        Target::At((q, at)) => format!("{} {at}", q.display()),
        Target::Module(m) => format!("módulo {m}"),
        Target::Other(n) => format!("otro {n}"),
    })).collect();
    let mut wrong: Vec<_> = s.wrong.iter().map(|w| format!("mal {} {} {} {}\n", w.at.0.display(), w.at.1, w.odd.want, w.keep.as_deref().unwrap_or("-"))).collect();
    wrong.sort();
    out + &wrong.concat()
}

/// Qué cambiar en los programas que forman `files`. Los que comparten un módulo van en un mismo plan.
pub fn plans(files: &[PathBuf]) -> Vec<Result<Plan, Trouble>> {
    let given: BTreeSet<PathBuf> = files.iter().map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.clone())).collect();
    let inner: HashSet<PathBuf> = given.iter().flat_map(|f| declares(f).into_iter().map(|n| child(f, &n)).collect::<Vec<_>>()).collect();
    let mut out = vec![];
    let mut groups: Vec<(HashSet<PathBuf>, Vec<(String, Seen)>)> = vec![];
    for f in files {
        let path = whole(&f.to_string_lossy());
        if inner.contains(&path) || groups.iter().any(|g| g.1.iter().any(|s| whole(&s.0) == path)) { continue; }
        if let Some(of) = parents(&path).into_iter().next() { out.push(Err(Trouble::Part { module: path, of })); continue; }
        let root = f.to_string_lossy().into_owned();
        let seen = match see(&root, &[], &Texts::new(), &given) { Ok(s) => s, Err(e) => { out.push(Err(Trouble::Errors(e))); continue; } };
        let mut mine: HashSet<PathBuf> = seen.files.iter().filter(|f| !f.std).map(|f| f.path.clone()).collect();
        let mut all = vec![];
        for (paths, programs) in std::mem::take(&mut groups) {
            if paths.is_disjoint(&mine) { groups.push((paths, programs)); } else { mine.extend(paths); all.extend(programs); }
        }
        all.push((root, seen));
        groups.push((mine, all));
    }
    for (_, seen) in groups {
        let plan = rename(&seen, wanted);
        // Otro programa que use un módulo de estos dejaría de encontrar sus nombres.
        let part = plan.files.iter().find_map(|f| Some((f.0.clone(), parents(&f.0).into_iter().find(|p| !plan.all.contains(p))?)));
        out.push(match part { Some((module, of)) => Err(Trouble::Part { module, of }), None => Ok(plan) });
    }
    out
}

fn wanted(s: &Seen) -> (Names, Vec<Stay>) {
    let (mut names, mut kept) = (Names::new(), vec![]);
    for w in &s.wrong {
        let (old, new) = (w.odd.name.clone(), w.odd.want.clone());
        match &w.keep { Some(why) => kept.push(Stay { at: w.at.clone(), old, new, why: why.clone() }), None => { names.insert(w.target.clone(), (old, new)); } }
    }
    (names, kept)
}

/// Cambia en unos programas los nombres que diga `wants`: en todos o en ninguno.
fn rename(seen: &[(String, Seen)], wants: impl Fn(&Seen) -> (Names, Vec<Stay>)) -> Plan {
    let (mut names, mut plan) = (Names::new(), Plan::default());
    for (_, s) in seen {
        let (n, kept) = wants(s);
        names.extend(n);
        for k in kept { if !plan.kept.iter().any(|x| x.at == k.at) { plan.kept.push(k); } }
    }
    let all: BTreeMap<&PathBuf, &str> = seen.iter().flat_map(|s| s.1.files.iter().filter(|f| !f.std).map(|f| (&f.path, f.text.as_str()))).collect();
    plan.all = all.keys().map(|p| (*p).clone()).collect();
    let list: Vec<Target> = names.keys().cloned().collect();
    let place = |t: &Target| if let Target::At(p) = t { p.clone() } else { unreachable!() };

    let try_ = |set: &BTreeSet<Target>| attempt(seen, &all, &names, set);
    let mut done = BTreeSet::new();
    let full: BTreeSet<_> = list.iter().cloned().collect();
    match if full.is_empty() { Ok(Texts::new()) } else { try_(&full) } {
        Ok(texts) => {
            for t in &list {
                let (old, new) = names[t].clone();
                let places: BTreeSet<_> = seen.iter().flat_map(|s| s.1.sites.iter()).filter(|(p, (end, x))| x == t && all.get(&p.0).is_some_and(|text| text[p.1 as usize..*end as usize] == old)).map(|x| x.0).collect();
                plan.changes.push(Change { at: place(t), old, new, sites: places.len() });
            }
            for (path, new) in texts { let old = all[&path].to_owned(); plan.files.push((path, old, new)); }
            plan.files.sort();
        }
        Err(why) => {
            // Cuáles son: se van dando por buenos los que pueden cambiar juntos, a mitades.
            let mut left = vec![(list, why)];
            let mut stuck: Vec<(Target, String)> = vec![];
            while let Some((part, why)) = left.pop() {
                if let [t] = part.as_slice() { stuck.push((t.clone(), why)); continue; }
                let half = part.len() / 2;
                for p in [&part[half..], &part[..half]] {
                    let mut set = done.clone();
                    set.extend(p.iter().cloned());
                    match try_(&set) { Ok(_) => done = set, Err(why) => left.push((p.to_vec(), why)) }
                }
            }
            // Uno puede depender de otro que se dio por bueno después.
            stuck.retain(|(t, _)| { let mut set = done.clone(); set.insert(t.clone()); if try_(&set).is_ok() { done = set; false } else { true } });
            if stuck.is_empty() { stuck.push((full.first().unwrap().clone(), "cambia a la vez que otros y no sé hacerlo".into())); }
            for (t, why) in stuck { let (old, new) = names[&t].clone(); plan.blocked.push(Stay { at: place(&t), old, new, why }); }
        }
    }
    plan.blocked.sort_by(|a, b| a.at.cmp(&b.at));
    plan.kept.sort_by(|a, b| a.at.cmp(&b.at));
    plan
}

/// Cambia los nombres de `set` y mira que los programas sigan siendo los mismos.
fn attempt(seen: &[(String, Seen)], all: &BTreeMap<&PathBuf, &str>, names: &Names, set: &BTreeSet<Target>) -> Result<Texts, String> {
    // Los trozos que cambian en cada archivo.
    let mut edits: HashMap<&PathBuf, BTreeMap<u32, (u32, &str)>> = HashMap::new();
    for (p, (end, t)) in seen.iter().flat_map(|s| &s.1.sites) {
        if !set.contains(t) { continue; }
        let (old, new) = &names[t];
        if all[&p.0][p.1 as usize..*end as usize] == **old { edits.entry(&p.0).or_default().insert(p.1, (*end, new)); }
    }
    let mut texts = Texts::new();
    for (p, es) in &edits {
        let (src, mut out, mut from) = (all[p], String::new(), 0);
        for (start, (end, new)) in es { out += &src[from..*start as usize]; out += new; from = *end as usize; }
        texts.insert((*p).clone(), out + &src[from..]);
    }
    // Dónde queda lo que estaba en `p`.
    let moved = |p: &Place| -> Place {
        let Some(es) = edits.get(&p.0) else { return p.clone() };
        let by: i64 = es.range(..p.1).map(|(s, (e, n))| n.len() as i64 - i64::from(e - s)).sum();
        (p.0.clone(), (i64::from(p.1) + by) as u32)
    };
    for (root, old) in seen {
        if !old.files.iter().any(|f| texts.contains_key(&f.path)) { continue; }
        let line = |p: &Place| {
            let f = old.files.iter().find(|f| f.path == p.0).unwrap();
            format!("{}:{}", f.name, diag::position(&f.text, p.1).0)
        };
        let new = match see(root, &old.files, &texts, &old.given) {
            Ok(n) => n,
            Err(e) => {
                let (files, errors) = *e;
                let d = &errors[0];
                let (name, text) = &files[d.file as usize];
                return Err(format!("{} ({name}:{})", d.msg, diag::position(text, d.start).0));
            }
        };
        for (p, (_, t)) in &old.sites {
            let want = if let Target::At(q) = t { Target::At(moved(q)) } else { t.clone() };
            let Some((_, got)) = new.sites.get(&moved(p)) else { return Err(format!("no sé seguir el nombre de {}", line(p))); };
            if *got == want { continue; }
            // Otra declaración, con el nombre nuevo, se pone por medio.
            let other = old.sites.keys().find(|q| Target::At(moved(q)) == *got).map_or("otra cosa".into(), |q| format!("lo de {}", line(q)));
            return Err(format!("en {} pasaría a nombrar {other}", line(p)));
        }
        if new.sites.len() != old.sites.len() { return Err("el programa tendría otros nombres".into()); }
        if !same(&old.program, &new.program) { return Err("cambiaría lo que hace el programa".into()); }
    }
    Ok(texts)
}

/// El mismo código, sin contar cómo se llama cada cosa ni dónde está escrita. Los nombres que el
/// programa puede enseñar ya se apartaron antes (`observed`).
pub(crate) fn same(a: &ir::Program, b: &ir::Program) -> bool {
    let ty = |t: &TyDef| match t.clone() {
        TyDef::Struct { fields, close, .. } => TyDef::Struct { name: String::new(), fields: fields.into_iter().map(|f| (String::new(), f.1)).collect(), close },
        TyDef::Enum { variants, close, .. } => TyDef::Enum { name: String::new(), variants: variants.into_iter().map(|v| (String::new(), v.1)).collect(), labels: vec![], close },
        TyDef::Closure { func, caps } => TyDef::Closure { func, caps: caps.into_iter().map(|c| (String::new(), c.1, c.2)).collect() },
        TyDef::Handle { close, .. } => TyDef::Handle { name: String::new(), close },
        t => t,
    };
    a.types.len() == b.types.len() && a.types.iter().zip(&b.types).all(|(a, b)| ty(a) == ty(b))
        && a.foreign == b.foreign && a.links == b.links && a.main == b.main && a.funcs.len() == b.funcs.len()
        && a.funcs.iter().zip(&b.funcs).all(|(a, b)| {
            a.params == b.params && a.ret == b.ret && a.generator == b.generator && a.code == b.code
                && a.locals.len() == b.locals.len() && a.locals.iter().zip(&b.locals).all(|(a, b)| a.ty == b.ty && a.is_ref == b.is_ref)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() { walk(&p, out); } else if p.extension().is_some_and(|x| x == "n") { out.push(p); }
        }
    }
    fn deep<X: Send>(f: impl FnOnce() -> X + Send) -> X {
        std::thread::scope(|s| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, f).unwrap().join().unwrap())
    }

    fn seen(root: &str) -> Option<Seen> { see(root, &[], &Texts::new(), &BTreeSet::new()).ok() }
    /// Lo que escribe un programa y cómo acaba.
    fn output(p: &ir::Program) -> (Vec<u8>, i32) {
        #[derive(Clone, Default)]
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Sink {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.lock().unwrap().extend_from_slice(b); Ok(b.len()) }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let out = Sink::default();
        let code = crate::interp::run(p, &mut crate::rt::Host::with_streams(Box::new(std::io::empty()), Box::new(out.clone()), Box::new(Sink::default()), vec![]));
        (std::mem::take(&mut *out.0.lock().unwrap()), code)
    }

    /// Nombres al azar que chocan, tapan o no molestan: lo que se da por bueno escribe lo mismo.
    #[test]
    fn a_change_that_is_accepted_does_the_same() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut paths = vec![];
        for d in ["ejemplos", "tests/programas", "tests/compatibilidad", "contrato/valido"] { walk(&here.join(d), &mut paths); }
        paths.sort();
        // Los que esperan a alguien, agotan la memoria o no dan siempre lo mismo no sirven aquí.
        paths.retain(|p| { let t = std::fs::read_to_string(p).unwrap(); !["std.http", "std.net", "std.fs", "std.time", "std.random", "std.test", "9000000000"].iter().any(|x| t.contains(x)) && !p.to_string_lossy().contains("sin_memoria") });
        let next = std::sync::atomic::AtomicUsize::new(0);
        let tries = std::env::var("NEXO_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
        let work = || {
            // Rechazados: no compila, nombra otra cosa, haría otra cosa.
            let (mut good, mut refused) = (0, [0; 3]);
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = paths.get(i) else { return (good, refused) };
                let root = p.to_string_lossy().into_owned();
                let Some(s) = seen(&root) else { continue };
                let one = [(root.clone(), s)];
                let s = &one[0].1;
                let Ok(main) = check::compile(&root, &std::fs::read_to_string(p).unwrap(), true) else { continue };
                if !main.foreign.is_empty() { continue; }
                let before = output(&main);
                let mut seed = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(i as u64 + 1);
                let mut random = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 20) as usize % n };
                let all: BTreeMap<&PathBuf, &str> = s.files.iter().filter(|f| !f.std).map(|f| (&f.path, f.text.as_str())).collect();
                let text = |p: &Place, end: u32| all[&p.0][p.1 as usize..end as usize].to_owned();
                let shown: HashSet<Place> = s.files.iter().filter(|f| !f.std).flat_map(|f| observed(&parse::parse(0, lex::lex(0, &f.text).unwrap()).unwrap()).into_keys().map(|k| (f.path.clone(), k))).collect();
                let own: Vec<(Target, String)> = s.sites.iter().filter(|(p, (end, t))| *t == Target::At((*p).clone()) && !shown.contains(p) && !matches!(text(p, *end).as_str(), "self" | "Main") && !check::names_test(&text(p, *end))).map(|(p, (end, t))| (t.clone(), text(p, *end))).collect();
                if own.is_empty() { continue; }
                // También los de la biblioteca y del lenguaje que usa el programa.
                let words: Vec<String> = s.sites.iter().map(|(p, (end, _))| text(p, *end)).filter(|w| w != "self" && w != "Main" && w != "package" && w != "super").collect::<BTreeSet<_>>().into_iter().collect();
                for _ in 0..tries {
                    let mut names = Names::new();
                    for _ in 0..=random(3) { let (t, old) = own[random(own.len())].clone(); names.insert(t, (old, words[random(words.len())].clone())); }
                    match attempt(&one, &all, &names, &names.keys().cloned().collect()) {
                        Err(why) => refused[if why.contains("pasaría a nombrar") { 1 } else if why.contains("lo que hace") { 2 } else { 0 }] += 1,
                        Ok(texts) => {
                            let open = one[0].1.files.iter().filter_map(|f| Some((f.name.clone().into(), texts.get(&f.path)?.clone()))).collect::<HashMap<PathBuf, String>>();
                            let src = texts.get(&whole(&root)).cloned().unwrap_or_else(|| std::fs::read_to_string(&root).unwrap());
                            let Ok((after, _)) = check::compile_noted(&root, &src, true, Rc::new(open), |_| ()) else { panic!("{root}: {names:?}") };
                            assert_eq!(output(&after), before, "{root}: {names:?}");
                            good += 1;
                        }
                    }
                }
            }
        };
        let all: Vec<_> = std::thread::scope(|s| { let t: Vec<_> = (0..4).map(|_| s.spawn(|| deep(work))).collect(); t.into_iter().map(|t| t.join().unwrap()).collect() });
        let good: usize = all.iter().map(|x| x.0).sum();
        let refused: Vec<usize> = (0..3).map(|k| all.iter().map(|x| x.1[k]).sum()).collect();
        println!("{good} cambios dan lo mismo; rechazados: {refused:?}");
        assert!(good > 500 && refused[0] > 500 && refused[1] > 10, "{good} {refused:?}");
    }

    /// Cada declaración de cada programa del repositorio cambia de nombre, y `attempt` mira que
    /// siga diciendo lo mismo. Si falta por seguir un solo sitio, el programa deja de compilar.
    #[test]
    fn every_name_in_the_repository() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut paths = vec![];
        for d in ["ejemplos", "contrato/valido", "tests/programas", "tests/compatibilidad", "tests/biblioteca"] { walk(&here.join(d), &mut paths); }
        paths.sort();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            let (mut programs, mut names, mut bad) = (0, 0, vec![]);
            while let Some(p) = paths.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let root = p.to_string_lossy().into_owned();
                let wants = |s: &Seen| {
                    let mut n = Names::new();
                    for (p, (end, t)) in &s.sites {
                        let f = s.files.iter().find(|f| f.path == p.0).unwrap();
                        let old = &f.text[p.1 as usize..*end as usize];
                        let shown = observed(&parse::parse(0, lex::lex(0, &f.text).unwrap()).unwrap());
                        if *t != Target::At(p.clone()) || shown.contains_key(&p.1) || matches!(old, "self" | "Main") || check::names_test(old) { continue; }
                        // Con y sin mayúscula: el lenguaje no las distingue.
                        let new = format!("{}{}", if n.len() % 2 == 0 { "zq" } else { "Zq" }, n.len());
                        n.insert(t.clone(), (old.to_owned(), new));
                    }
                    (n, vec![])
                };
                let Ok(seen) = see(&root, &[], &Texts::new(), &BTreeSet::new()) else { continue };
                let plan = rename(&[(root.clone(), seen)], wants);
                for b in plan.blocked { bad.push(format!("{root}: `{}` {}", b.old, b.why)); }
                programs += 1;
                names += plan.changes.len();
            }
            (programs, names, bad)
        };
        let all: Vec<_> = std::thread::scope(|s| { let t: Vec<_> = (0..4).map(|_| s.spawn(|| deep(work))).collect(); t.into_iter().map(|t| t.join().unwrap()).collect() });
        let bad: Vec<_> = all.iter().flat_map(|x| x.2.clone()).collect();
        let (programs, names) = (all.iter().map(|x| x.0).sum::<usize>(), all.iter().map(|x| x.1).sum::<usize>());
        println!("{programs} programas, {names} nombres");
        assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
        assert!(programs > 150 && names > 1400, "{programs} y {names}");
    }
}
