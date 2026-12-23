//! Módulos, declaraciones, firmas e instancias. La bajada de cuerpos está en `lower.rs`.
use crate::ast::*;
use crate::diag::{Diag, R};
use crate::ir::{self, CapMode, F, IntKind, T, TyDef};
use crate::types::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Module(usize), Fn(usize), Adt(usize), Const(usize), Alias(usize), Trait(usize), Variant(usize, usize) }

pub struct Module {
    pub name: String,
    pub parent: Option<usize>,
    pub file: u32,
    /// nombre -> (elemento, es público)
    pub items: HashMap<String, (Item, bool)>,
    uses: Vec<(bool, UseItem)>,
    /// `unsafe mod`: puede declarar funciones de C.
    pub foreign: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cap { Format, PartialEq, Order, Hash, Copy }
impl Cap {
    fn by_name(n: &str) -> Option<Self> {
        Some(match n {
            "Format" => Self::Format,
            "PartialEq" => Self::PartialEq,
            "Order" => Self::Order,
            "Hash" => Self::Hash,
            "Copy" => Self::Copy,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self { Self::Format => "Format", Self::PartialEq => "PartialEq", Self::Order => "Order", Self::Hash => "Hash", Self::Copy => "Copy" }
    }
}

#[derive(Clone, Debug)]
pub enum RBound {
    Cap(Cap),
    Trait(usize, Vec<T>),
    Call { mutable: bool, params: Vec<(Mode, T)>, ret: T },
}

/// Parámetros genéricos de una declaración: nombres y cotas. Su índice en
/// `Checker::owners` es el `owner` de `Ty::Param`.
#[derive(Default, Clone)]
pub struct Owner { pub names: Vec<String>, pub bounds: Vec<Vec<RBound>> }

pub struct PSig { pub name: String, pub mode: Mode, pub ty: T, pub default: Option<Expr> }
pub struct Sig { pub params: Vec<PSig>, pub ret: T }

pub struct FnInfo {
    pub decl: Rc<FnDecl>,
    pub module: usize,
    pub owner: u32,
    pub sig: Rc<Sig>,
    /// Texto que va delante del nombre: `Tipo.`
    pub prefix: String,
}

pub struct AdtInfo {
    pub decl: Rc<AdtDecl>,
    pub module: usize,
    pub owner: u32,
    /// Struct: un único grupo con los campos. Enum: uno por variante.
    pub parts: Vec<Vec<T>>,
    pub derives: Vec<Cap>,
}
impl AdtInfo {
    pub fn is_enum(&self) -> bool { matches!(self.decl.body, AdtBody::Enum(_)) }
}

pub struct TraitInfo { pub name: String, pub module: usize, pub owner: u32, pub methods: HashMap<String, usize> }

/// Métodos de `extend` o `impl` para un tipo (con parámetros de `owner`).
pub struct Methods { pub owner: u32, pub ty: T, pub tr: Option<(usize, Vec<T>)>, pub fns: HashMap<String, usize> }

pub struct ConstInfo { pub decl_ty: T, pub value: Rc<Expr>, pub module: usize, pub name: String }

pub struct ClosureInfo {
    pub params: Vec<(Mode, T)>,
    pub ret: T,
    pub caps: Vec<(String, CapMode, T)>,
    /// Captura algo con `edit`: hay que llamarla con `edit`.
    pub mutates: bool,
    pub func: F,
}

pub struct Checker {
    pub files: Vec<(String, String)>,
    pub modules: Vec<Module>,
    pub types: Types,
    pub owners: Vec<Owner>,
    pub fns: Vec<FnInfo>,
    pub adts: Vec<AdtInfo>,
    pub traits: Vec<TraitInfo>,
    pub consts: Vec<ConstInfo>,
    pub aliases: Vec<(Rc<Type>, usize, Option<T>)>,
    pub methods: Vec<Methods>,
    pub closures: Vec<ClosureInfo>,
    pub funcs: Vec<Option<ir::Func>>,
    instances: HashMap<(usize, Vec<T>), F>,
    queue: VecDeque<(usize, Vec<T>, F)>,
    pub errors: Vec<Diag>,
    pub option: usize,
    pub result: usize,
    alias_stack: Vec<usize>,
    /// Funciones con `with …`, para comprobar sus efectos al final.
    pub with_checks: Vec<(F, With, usize)>,
    pub foreign: Vec<ir::Foreign>,
    links: Vec<ir::Link>,
}

pub struct TyEnv<'a> { pub module: usize, pub names: &'a [(String, T)] }

const PRELUDE: usize = 0;

/// Carga el programa cuya raíz es `path` y lo baja a IR.
pub fn compile(path: &str, src: &str, need_main: bool) -> Result<ir::Program, (Vec<(String, String)>, Vec<Diag>)> {
    let mut c = Checker {
        files: vec![], modules: vec![], types: Types::new(), owners: vec![], fns: vec![], adts: vec![], traits: vec![],
        consts: vec![], aliases: vec![], methods: vec![], closures: vec![], funcs: vec![], instances: HashMap::new(),
        queue: VecDeque::new(), errors: vec![], option: 0, result: 0, alias_stack: vec![], with_checks: vec![], foreign: vec![], links: vec![],
    };
    let r = c.run(path, src, need_main);
    if let Err(e) = r { c.errors.push(*e); }
    if !c.errors.is_empty() {
        let mut seen = HashSet::new();
        c.errors.retain(|e| seen.insert((e.file, e.start, e.end, e.msg.clone())));
        c.errors.sort_by_key(|e| (e.file, e.start));
        return Err((c.files, c.errors));
    }
    let main = c.main_fn();
    let bad = crate::own::check_effects(&c);
    if !bad.is_empty() { return Err((c.files, bad)); }
    let types = c.lower_types();
    Ok(ir::Program { types, funcs: c.funcs.into_iter().map(Option::unwrap).collect(), main: main.unwrap_or(0), foreign: c.foreign, links: c.links, files: c.files })
}

type Decls = Vec<(usize, Decl)>;

impl Checker {
    fn main_fn(&mut self) -> Option<F> {
        let root = self.root();
        match self.modules[root].items.get("Main") { Some((Item::Fn(f), _)) => self.instances.get(&(*f, vec![])).copied(), _ => None }
    }
    fn root(&self) -> usize { 1 }

    fn run(&mut self, path: &str, src: &str, need_main: bool) -> R<()> {
        let mut decls: Decls = vec![];
        self.load_std("prelude", &mut decls)?;
        let root = self.new_module("package".into(), None, path, src, &mut decls)?;
        self.load_children(root, path, &mut decls)?;
        crate::derive::expand(&mut decls);
        self.load_used_std(&mut decls)?;
        self.collect(decls)?;
        // Cada función se comprueba una vez con sus parámetros de tipo sin resolver.
        for f in 0..self.fns.len() {
            let generic = !self.owners[self.fns[f].owner as usize].names.is_empty();
            let args = self.own_params(f);
            if self.fns[f].decl.body.is_none() { continue; }
            if generic { self.check_generic(f, args); } else { self.instance(f, args); }
        }
        if need_main {
            let Some((Item::Fn(m), _)) = self.modules[root].items.get("Main") else {
                return Err(Diag::new(self.modules[root].file, 0, 0, "NX-E0109", "falta la función de entrada `fn Main()`"));
            };
            let m = *m;
            let (sig, d) = (self.fns[m].sig.clone(), self.fns[m].decl.clone());
            let ok = match self.types.get(sig.ret).clone() {
                Ty::Unit => true,
                Ty::Adt(a, args) => a == self.result && args[0] == UNIT && self.has_cap(args[1], Cap::Format),
                _ => false,
            };
            if !sig.params.is_empty() || !ok || d.is_gen || !d.generics.is_empty() {
                return Err(self.diag(root, d.name.span, "NX-E0109", "`Main` no lleva parámetros y devuelve `()` o `Result<(), E>`, con E imprimible"));
            }
        }
        while let Some((f, args, id)) = self.queue.pop_front() {
            if self.funcs.len() > 60_000 {
                return Err(self.diag(self.fns[f].module, self.fns[f].decl.name.span, "NX-E0003", "demasiadas instancias de funciones genéricas: ¿se llama a sí misma con tipos cada vez mayores?"));
            }
            match crate::lower::lower_fn(self, f, &args, id) {
                Ok(func) => self.funcs[id as usize] = Some(func),
                Err(mut e) => {
                    if !args.is_empty() {
                        let n: Vec<_> = args.iter().map(|t| self.tname(*t)).collect();
                        e.msg = format!("{} (al usar `{}` con {})", e.msg, self.fns[f].decl.name.name, n.join(", "));
                    }
                    self.errors.push(*e);
                }
            }
        }
        Ok(())
    }

    fn check_generic(&mut self, f: usize, args: Vec<T>) {
        let (n, q, c, w) = (self.funcs.len(), std::mem::take(&mut self.queue), self.closures.len(), self.with_checks.len());
        let saved = self.instances.clone();
        self.funcs.push(None);
        if let Err(e) = crate::lower::lower_fn(self, f, &args, n as F) { self.errors.push(*e); }
        self.funcs.truncate(n);
        self.with_checks.truncate(w);
        for x in &mut self.closures[c..] { x.func = F::MAX; }
        self.queue = q;
        self.instances = saved;
    }

    pub fn own_params(&mut self, f: usize) -> Vec<T> {
        let o = self.fns[f].owner;
        (0..self.owners[o as usize].names.len()).map(|i| self.types.add(Ty::Param(o, i as u32))).collect()
    }

    // ---- Carga ----

    fn new_module(&mut self, name: String, parent: Option<usize>, path: &str, src: &str, decls: &mut Decls) -> R<usize> {
        // PowerShell y algunos editores de Windows ponen esta marca al guardar en UTF-8. No es parte
        // del texto: sin ella, las columnas cuentan como en el editor.
        let src = src.strip_prefix('\u{feff}').unwrap_or(src);
        let file = self.files.len() as u32;
        self.files.push((path.to_owned(), src.to_owned()));
        let id = self.modules.len();
        self.modules.push(Module { name, parent, file, items: HashMap::new(), uses: vec![], foreign: false });
        if src.len() > u32::MAX as usize / 2 { return Err(Diag::new(file, 0, 0, "NX-E0003", "archivo demasiado grande")); }
        let toks = crate::lex::lex(file, src)?;
        for d in crate::parse::parse(file, toks)? { decls.push((id, d)); }
        Ok(id)
    }

    fn load_children(&mut self, m: usize, path: &str, decls: &mut Decls) -> R<()> {
        let p = std::path::Path::new(path);
        // La raíz carga `red.n` a su lado; `red.n` carga `red/http.n`.
        let dir = if self.modules[m].parent.is_none() { p.parent().map(Into::into).unwrap_or_default() } else { p.with_extension("") };
        let mods: Vec<_> = decls.iter().filter_map(|(i, d)| match d { Decl::Mod { name, public, foreign, links } if *i == m => Some((name.clone(), *public, *foreign, links.clone())), _ => None }).collect();
        for (name, public, foreign, links) in mods {
            let file = dir.join(format!("{}.n", name.name));
            let Ok(src) = std::fs::read_to_string(&file) else {
                return Err(self.diag(m, name.span, "NX-E1321", format!("no encuentro el archivo del módulo: {}", file.display())));
            };
            let full = format!("{}.{}", self.modules[m].name, name.name);
            let child = self.new_module(full, Some(m), &file.to_string_lossy(), &src, decls)?;
            self.modules[child].foreign = foreign;
            for name in links {
                let link = ir::Link { name, dir: p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new(".")).into() };
                if !self.links.contains(&link) { self.links.push(link); }
            }
            self.add_item(m, &name, Item::Module(child), public)?;
            self.load_children(child, &file.to_string_lossy(), decls)?;
        }
        Ok(())
    }

    fn std_module(&self, name: &str) -> Option<usize> { self.modules.iter().position(|m| m.name == format!("std.{name}")) }

    fn load_std(&mut self, name: &str, decls: &mut Decls) -> R<Option<usize>> {
        if let Some(m) = self.std_module(name) { return Ok(Some(m)); }
        let Some((_, src)) = crate::stdlib::MODULES.iter().find(|(n, _)| *n == name) else { return Ok(None) };
        self.new_module(format!("std.{name}"), None, &format!("std/{name}.n"), src, decls).map(Some)
    }

    fn load_used_std(&mut self, decls: &mut Decls) -> R<()> {
        let mut i = 0;
        while i < decls.len() {
            let (m, d) = decls[i].clone();
            if let Decl::Use { items, .. } = &d {
                for it in items {
                    if it.path[0].name != "std" { continue; }
                    let Some(n) = it.path.get(1) else {
                        return Err(self.diag(m, it.path[0].span, "NX-E0101", "importa un módulo concreto: `use std.console`"));
                    };
                    if self.load_std(&n.name, decls)?.is_none() {
                        let names: Vec<_> = crate::stdlib::MODULES.iter().map(|x| x.0).filter(|x| *x != "prelude").collect();
                        return Err(self.diag(m, n.span, "NX-E0101", format!("no existe el módulo `std.{}`", n.name)).help(format!("existen: {}", names.join(", "))));
                    }
                }
            }
            i += 1;
        }
        Ok(())
    }

    pub fn diag(&self, m: usize, s: Span, code: &'static str, msg: impl Into<String>) -> Box<Diag> {
        Diag::new(self.modules[m].file, s.start, s.end, code, msg)
    }

    fn add_item(&mut self, m: usize, n: &Ident, it: Item, public: bool) -> R<()> {
        if self.modules[m].items.insert(n.name.clone(), (it, public)).is_some() {
            return Err(self.diag(m, n.span, "NX-E0110", format!("`{}` ya está declarado en este módulo", n.name)));
        }
        Ok(())
    }

    // ---- Declaraciones ----

    fn new_owner(&mut self, names: Vec<String>) -> u32 {
        let bounds = names.iter().map(|_| vec![]).collect();
        self.owners.push(Owner { names, bounds });
        self.owners.len() as u32 - 1
    }
    pub fn env_of(&mut self, owner: u32) -> Vec<(String, T)> {
        let names = self.owners[owner as usize].names.clone();
        names.into_iter().enumerate().map(|(i, n)| (n, self.types.add(Ty::Param(owner, i as u32)))).collect()
    }

    fn collect(&mut self, decls: Decls) -> R<()> {
        let mut fns = vec![];
        let mut consts = vec![];
        let mut blocks = vec![];
        let mut traits = vec![];
        let mut extensions = vec![];
        for (m, d) in decls {
            match d {
                Decl::Fn(f) => {
                    let id = self.placeholder_fn(m, f, String::new());
                    let d = self.fns[id].decl.clone();
                    self.add_item(m, &d.name, Item::Fn(id), d.public)?;
                    fns.push(id);
                }
                Decl::Adt(a) => {
                    if matches!(a.body, AdtBody::Handle(_)) && !self.modules[m].foreign {
                        return Err(self.diag(m, a.name.span, "NX-E1601", format!("`struct {};` es un puntero de C y solo se declara en un `unsafe mod`", a.name.name)).help("un struct normal lleva sus campos entre llaves"));
                    }
                    if let AdtBody::Handle(Some(close)) = &a.body && !crate::foreign::c_name(close) {
                        return Err(self.diag(m, a.name.span, "NX-E1602", format!("`{close}` no es el nombre de una función de C")));
                    }
                    let owner = self.new_owner(a.generics.iter().map(|g| g.name.name.clone()).collect());
                    let mut derives = vec![];
                    for x in &a.derives {
                        match Cap::by_name(&x.name) {
                            Some(c) if c != Cap::Copy && !derives.contains(&c) => derives.push(c),
                            _ => return Err(self.diag(m, x.span, "NX-E1403", format!("no se puede derivar `{}`", x.name)).help("se derivan Format, PartialEq, Order, Hash y JsonEncode, cada uno una vez")),
                        }
                    }
                    self.add_item(m, &a.name, Item::Adt(self.adts.len()), a.public)?;
                    self.adts.push(AdtInfo { decl: Rc::new(a), module: m, owner, parts: vec![], derives });
                }
                Decl::Const { name, public, ty, value } => {
                    self.add_item(m, &name, Item::Const(self.consts.len()), public)?;
                    self.consts.push(ConstInfo { decl_ty: UNIT, value: Rc::new(value), module: m, name: name.name });
                    consts.push(ty);
                }
                Decl::Alias { name, public, ty } => {
                    self.add_item(m, &name, Item::Alias(self.aliases.len()), public)?;
                    self.aliases.push((Rc::new(ty), m, None));
                }
                Decl::Trait { name, public, generics, methods } => {
                    self.add_item(m, &name, Item::Trait(self.traits.len()), public)?;
                    let mut names = vec!["Self".to_owned()];
                    names.extend(generics.iter().map(|g| g.name.name.clone()));
                    let owner = self.new_owner(names);
                    self.traits.push(TraitInfo { name: name.name, module: m, owner, methods: HashMap::new() });
                    traits.push((self.traits.len() - 1, generics, methods));
                }
                Decl::Impl { generics, tr, ty, methods } => blocks.push((m, Some((generics, tr)), ty, methods)),
                Decl::Extend { ty, methods } => blocks.push((m, None, ty, methods)),
                Decl::Mod { .. } => {}
                Decl::Use { public, items } => self.modules[m].uses.extend(items.into_iter().map(|i| (public, i))),
                Decl::UseExtension(p) => extensions.push((m, p)),
            }
        }
        for (n, slot) in [("Option", 0), ("Result", 1)] {
            let Some((Item::Adt(a), _)) = self.modules[PRELUDE].items.get(n) else { unreachable!() };
            if slot == 0 { self.option = *a } else { self.result = *a }
        }
        for a in [self.option, self.result] {
            let AdtBody::Enum(vs) = &self.adts[a].decl.clone().body else { unreachable!() };
            for (i, v) in vs.iter().enumerate() { self.modules[PRELUDE].items.insert(v.name.name.clone(), (Item::Variant(a, i), true)); }
        }
        self.resolve_uses()?;
        for (m, p) in extensions {
            // Las extensiones de un tipo ya son visibles; solo se comprueba que la ruta exista.
            self.resolve_path(m, &p)?;
        }
        // Cotas y campos de los tipos.
        for a in 0..self.adts.len() {
            let (d, m, o) = (self.adts[a].decl.clone(), self.adts[a].module, self.adts[a].owner);
            let env = self.env_of(o);
            self.set_bounds(o, 0, &d.generics, m, &env)?;
            let e = TyEnv { module: m, names: &env };
            let mut parts = vec![];
            match &d.body {
                AdtBody::Struct(fs) => parts.push(fs.iter().map(|f| self.ty(&f.ty, &e)).collect::<R<Vec<_>>>()?),
                AdtBody::Handle(_) => parts.push(vec![]),
                AdtBody::Enum(vs) => for v in vs { parts.push(v.payload.iter().map(|t| self.ty(t, &e)).collect::<R<Vec<_>>>()?); }
            }
            self.adts[a].parts = parts;
        }
        self.check_layouts()?;
        for a in 0..self.adts.len() { self.check_growth(a)?; }
        for a in 0..self.adts.len() {
            let (d, m) = (self.adts[a].decl.clone(), self.adts[a].module);
            let types: Vec<(T, Span)> = match &d.body {
                AdtBody::Struct(fs) => self.adts[a].parts[0].iter().copied().zip(fs.iter().map(|f| f.ty.span)).collect(),
                AdtBody::Handle(_) => vec![],
                AdtBody::Enum(vs) => self.adts[a].parts.concat().into_iter().zip(vs.iter().flat_map(|v| v.payload.iter().map(|t| t.span))).collect(),
            };
            for (t, s) in types {
                for c in self.adts[a].derives.clone() {
                    if !self.types.has_param(t) && !self.has_cap(t, c) {
                        return Err(self.diag(m, s, "NX-E1403", format!("no se puede derivar {}: `{}` no lo tiene", c.name(), self.tname(t))));
                    }
                }
            }
        }
        for (i, ty) in consts.iter().enumerate() {
            let m = self.consts[i].module;
            self.consts[i].decl_ty = self.ty(ty, &TyEnv { module: m, names: &[] })?;
        }
        for id in fns { self.finish_fn(id, &[], None)?; }
        for (t, generics, methods) in traits {
            let (m, o) = (self.traits[t].module, self.traits[t].owner);
            let env = self.env_of(o);
            self.set_bounds(o, 1, &generics, m, &env)?;
            let args: Vec<T> = env[1..].iter().map(|x| x.1).collect();
            self.owners[o as usize].bounds[0].push(RBound::Trait(t, args));
            let prefix = format!("{}.", self.traits[t].name);
            for f in methods {
                let id = self.placeholder_fn(m, f, prefix.clone());
                let n = self.fns[id].decl.name.name.clone();
                self.finish_fn(id, &[o], Some(env[0].1))?;
                self.traits[t].methods.insert(n, id);
            }
        }
        let mut late = vec![];
        for (m, tr, ty, methods) in blocks {
            // `extend Caja<A, B>`: los argumentos que no son tipos conocidos son parámetros.
            let mut names = vec![];
            let mut generics = vec![];
            match &tr {
                Some((g, _)) => { names.extend(g.iter().map(|x| x.name.name.clone())); generics = g.clone(); }
                None => if let TypeKind::Path(_, args) = &ty.kind {
                    for a in args {
                        if let TypeKind::Path(p, sub) = &a.kind && p.len() == 1 && sub.is_empty() && !self.is_type_name(m, &p[0].name) { names.push(p[0].name.clone()); }
                    }
                }
            }
            let o = self.new_owner(names);
            let env = self.env_of(o);
            self.set_bounds(o, 0, &generics, m, &env)?;
            let e = TyEnv { module: m, names: &env };
            let t = self.ty(&ty, &e)?;
            if tr.is_none() && let Ty::Adt(a, args) = self.types.get(t).clone() {
                // Hereda las cotas de la declaración del tipo.
                let bs = self.owners[self.adts[a].owner as usize].bounds.clone();
                let ao = self.adts[a].owner;
                let full: Vec<_> = args.iter().map(|x| Some(*x)).collect();
                for (x, b) in args.iter().zip(bs) {
                    if let Ty::Param(po, i) = *self.types.get(*x) && po == o {
                        let b = b.iter().map(|b| self.subst_bound(b, ao, &full)).collect::<Vec<_>>();
                        self.owners[o as usize].bounds[i as usize].extend(b);
                    }
                }
            }
            let tr2 = match &tr { Some((_, tr)) => Some(self.trait_ref(tr, &e)?), None => None };
            let mut fns = HashMap::new();
            let prefix = format!("{}.", self.tname(t));
            for f in methods {
                let id = self.placeholder_fn(m, f, prefix.clone());
                let n = self.fns[id].decl.name.clone();
                self.finish_fn(id, &[o], Some(t))?;
                if tr2.is_none() {
                    for other in &self.methods {
                        if other.tr.is_none() && other.fns.contains_key(&n.name) && self.overlap(other.ty, t) {
                            return Err(self.diag(m, n.span, "NX-E1322", format!("`{}` ya tiene un método `{}`", self.tname(t), n.name)));
                        }
                    }
                }
                fns.insert(n.name, id);
            }
            if let Some((tid, _)) = tr2 {
                for other in &self.methods {
                    if other.tr.as_ref().is_some_and(|x| x.0 == tid) && self.overlap(other.ty, t) {
                        return Err(self.diag(m, ty.span, "NX-E1322", format!("`{}` ya implementa `{}`", self.tname(t), self.traits[tid].name)));
                    }
                }
                late.push((self.methods.len(), m, ty.span));
            }
            self.methods.push(Methods { owner: o, ty: t, tr: tr2, fns });
        }
        for (i, m, span) in late { self.check_impl(i, m, span)?; }
        Ok(())
    }

    /// ¿Pueden coincidir dos tipos con parámetros? Aproximación por la cabeza del tipo.
    fn overlap(&self, a: T, b: T) -> bool {
        match (self.types.get(a), self.types.get(b)) {
            (Ty::Param(..), _) | (_, Ty::Param(..)) => true,
            (Ty::Array(x), Ty::Array(y)) => self.overlap(*x, *y),
            (Ty::Adt(d, x), Ty::Adt(e, y)) => d == e && x.iter().zip(y).all(|(x, y)| self.overlap(*x, *y)),
            _ => a == b,
        }
    }

    fn check_impl(&mut self, i: usize, m: usize, span: Span) -> R<()> {
        let (tid, targs) = self.methods[i].tr.clone().unwrap();
        let mut want: Vec<_> = self.traits[tid].methods.iter().map(|(n, f)| (n.clone(), *f)).collect();
        want.sort();
        for (n, tf) in &want {
            let Some(f) = self.methods[i].fns.get(n).copied() else {
                if self.fns[*tf].decl.body.is_some() { continue; }
                return Err(self.diag(m, span, "NX-E1318", format!("falta el método `{n}` que pide `{}`", self.traits[tid].name)));
            };
            // El método tiene sus propios parámetros de tipo: primero van los del `impl`.
            let own = self.own_params(f);
            let io = self.methods[i].owner;
            let mine: Vec<_> = own.iter().map(|t| Some(*t)).collect();
            let mut args = vec![];
            for t in std::iter::once(self.methods[i].ty).chain(targs.iter().copied()) { args.push(self.types.subst(t, io, &mine)); }
            args.extend(own[self.owners[self.methods[i].owner as usize].names.len()..].iter().map(|t| Some(*t)));
            let (a, b) = (self.fns[*tf].sig.clone(), self.fns[f].sig.clone());
            let o = self.fns[*tf].owner;
            let same = a.params.len() == b.params.len()
                && a.params.iter().zip(&b.params).all(|(x, y)| x.mode == y.mode && self.types.subst(x.ty, o, &args) == Some(y.ty))
                && self.types.subst(a.ret, o, &args) == Some(b.ret);
            if !same {
                return Err(self.diag(self.fns[f].module, self.fns[f].decl.name.span, "NX-E1318", format!("la firma de `{n}` no coincide con la de `{}`", self.traits[tid].name)));
            }
        }
        for (n, f) in &self.methods[i].fns {
            if !want.iter().any(|w| w.0 == *n) {
                return Err(self.diag(m, self.fns[*f].decl.name.span, "NX-E1318", format!("`{}` no tiene un método `{n}`", self.traits[tid].name)));
            }
        }
        Ok(())
    }

    fn is_type_name(&self, m: usize, n: &str) -> bool {
        builtin(n).is_some() || n == "Array" || matches!(self.lookup(m, n), Some((Item::Adt(_) | Item::Alias(_) | Item::Module(_), _)))
    }

    fn placeholder_fn(&mut self, m: usize, d: FnDecl, prefix: String) -> usize {
        self.fns.push(FnInfo { decl: Rc::new(d), module: m, owner: 0, sig: Rc::new(Sig { params: vec![], ret: UNIT }), prefix });
        self.fns.len() - 1
    }

    /// Calcula la firma. `outer` son los dueños de los parámetros del bloque que la contiene.
    fn finish_fn(&mut self, id: usize, outer: &[u32], self_ty: Option<T>) -> R<()> {
        let (d, m) = (self.fns[id].decl.clone(), self.fns[id].module);
        let mut names = vec![];
        let mut bounds = vec![];
        let mut outer_owner = None;
        for o in outer {
            names.extend(self.owners[*o as usize].names.clone());
            bounds.extend(self.owners[*o as usize].bounds.clone());
            outer_owner = Some(*o);
        }
        let k = names.len();
        names.extend(d.generics.iter().map(|g| g.name.name.clone()));
        let owner = self.new_owner(names);
        let env = self.env_of(owner);
        let outer_args: Vec<_> = env[..k].iter().map(|x| Some(x.1)).collect();
        for (i, bs) in bounds.iter().enumerate() {
            self.owners[owner as usize].bounds[i] = bs.iter().map(|b| self.subst_bound(b, outer_owner.unwrap(), &outer_args)).collect();
        }
        self.set_bounds(owner, k, &d.generics, m, &env)?;
        for g in &d.wheres {
            let Some(i) = env[..k].iter().position(|x| x.0 == g.name.name) else {
                return Err(self.diag(m, g.name.span, "NX-E0101", format!("`{}` no es un parámetro de tipo", g.name.name)));
            };
            self.set_bounds(owner, i, std::slice::from_ref(g), m, &env)?;
        }
        let self_ty = self_ty.map(|t| match outer_owner { Some(o) => self.types.subst(t, o, &outer_args).unwrap(), None => t });
        let e = TyEnv { module: m, names: &env };
        let mut params = vec![];
        for (i, p) in d.params.iter().enumerate() {
            let ty = match &p.ty {
                Some(t) => self.ty(t, &e)?,
                None => match self_ty {
                    Some(t) if i == 0 => t,
                    _ => return Err(self.diag(m, p.name.span, "NX-E0002", "`self` solo puede ser el primer parámetro de un método")),
                },
            };
            if d.is_gen && !(p.mode == Mode::Move || p.mode == Mode::View && self.types.scalar(ty)) {
                return Err(self.diag(m, p.name.span, "NX-E1204", "un generador guarda sus parámetros: usa `move` para los valores que no son números ni Bool"));
            }
            params.push(PSig { name: p.name.name.clone(), mode: p.mode, ty, default: p.default.clone() });
        }
        let ret = match &d.ret { Some(t) => self.ty(t, &e)?, None => UNIT };
        if d.is_gen && d.ret.is_none() {
            return Err(self.diag(m, d.name.span, "NX-E1204", "un generador declara lo que produce: `gen fn F() -> I64`"));
        }
        if d.external.is_some() == d.body.is_some() && (d.external.is_some() || self.traits.iter().all(|t| Some(t.owner) != outer_owner)) {
            return Err(self.diag(m, d.name.span, "NX-E0002", if d.body.is_some() { "una función `@extern` no lleva cuerpo" } else { "falta el cuerpo de la función" }));
        }
        if d.external.is_some() { self.check_foreign(m, &d, &params, ret)?; }
        let f = &mut self.fns[id];
        f.owner = owner;
        f.sig = Rc::new(Sig { params, ret });
        Ok(())
    }

    fn set_bounds(&mut self, owner: u32, from: usize, gs: &[Generic], m: usize, env: &[(String, T)]) -> R<()> {
        for (i, g) in gs.iter().enumerate() {
            let mut out = vec![];
            for b in &g.bounds { out.push(self.bound(b, &TyEnv { module: m, names: env })?); }
            self.owners[owner as usize].bounds[from + i].extend(out);
        }
        Ok(())
    }
    pub fn call_bound(&self, o: u32, i: u32) -> Option<RBound> {
        self.owners[o as usize].bounds[i as usize].iter().find(|b| matches!(b, RBound::Call { .. })).cloned()
    }
    fn trait_ref(&mut self, t: &Type, e: &TyEnv) -> R<(usize, Vec<T>)> {
        if let TypeKind::Path(p, args) = &t.kind && let Item::Trait(id) = self.resolve_path(e.module, p)? {
            let n = self.owners[self.traits[id].owner as usize].names.len() - 1;
            if args.len() != n { return Err(self.diag(e.module, t.span, "NX-E0102", format!("`{}` lleva {n} argumentos de tipo", self.traits[id].name))); }
            return Ok((id, args.iter().map(|a| self.ty(a, e)).collect::<R<_>>()?));
        }
        Err(self.diag(e.module, t.span, "NX-E0101", "se esperaba un trait"))
    }
    fn bound(&mut self, b: &Bound, e: &TyEnv) -> R<RBound> {
        Ok(match b {
            Bound::Call { mutable, params, ret, .. } => RBound::Call {
                mutable: *mutable,
                params: params.iter().map(|(m, t)| Ok((*m, self.ty(t, e)?))).collect::<R<_>>()?,
                ret: self.ty(ret, e)?,
            },
            Bound::Trait(t) => {
                if let TypeKind::Path(p, a) = &t.kind && p.len() == 1 && a.is_empty() && self.lookup(e.module, &p[0].name).is_none() && let Some(c) = Cap::by_name(&p[0].name) { return Ok(RBound::Cap(c)); }
                let (id, args) = self.trait_ref(t, e)?;
                RBound::Trait(id, args)
            }
        })
    }
    pub fn subst_bound(&mut self, b: &RBound, o: u32, args: &[Option<T>]) -> RBound {
        let mut s = |t: T| self.types.subst(t, o, args).unwrap_or(t);
        match b {
            RBound::Cap(c) => RBound::Cap(*c),
            RBound::Trait(t, a) => RBound::Trait(*t, a.iter().map(|x| s(*x)).collect()),
            RBound::Call { mutable, params, ret } => RBound::Call { mutable: *mutable, params: params.iter().map(|(m, t)| (*m, s(*t))).collect(), ret: s(*ret) },
        }
    }

    // ---- Nombres ----

    fn resolve_uses(&mut self) -> R<()> {
        let mut pending: Vec<(usize, bool, UseItem)> = vec![];
        for m in 0..self.modules.len() {
            for (p, u) in std::mem::take(&mut self.modules[m].uses) { pending.push((m, p, u)); }
        }
        // Varias vueltas: un import puede pasar por otro `pub use`.
        loop {
            let n = pending.len();
            let mut left = vec![];
            for (m, p, u) in pending {
                match self.resolve_path(m, &u.path) {
                    Ok(it) => {
                        if self.modules[m].items.get(&u.alias.name).is_some_and(|x| x.0 == it) {
                            return Err(self.diag(m, u.alias.span, "NX-E0110", format!("`{}` ya está importado", u.alias.name)));
                        }
                        self.add_item(m, &u.alias, it, p)?;
                    }
                    Err(_) => left.push((m, p, u)),
                }
            }
            if left.is_empty() { return Ok(()); }
            if left.len() == n { let (m, _, u) = &left[0]; return self.resolve_path(*m, &u.path).map(|_| ()); }
            pending = left;
        }
    }

    pub fn lookup(&self, m: usize, n: &str) -> Option<(Item, bool)> {
        self.modules[m].items.get(n).or_else(|| self.modules[PRELUDE].items.get(n)).copied()
    }
    fn inside(&self, mut m: usize, outer: usize) -> bool {
        loop {
            if m == outer { return true; }
            match self.modules[m].parent { Some(p) => m = p, None => return false }
        }
    }
    /// ¿Puede el código de `from` ver los campos privados de un tipo de `m`?
    pub fn sees(&self, from: usize, m: usize) -> bool { self.inside(from, m) }

    pub fn head(&self, m: usize, n: &str) -> Option<Item> {
        match n {
            "self" => Some(Item::Module(m)),
            "super" => self.modules[m].parent.map(Item::Module),
            "package" => {
                let mut r = m;
                while let Some(p) = self.modules[r].parent { r = p; }
                Some(Item::Module(r))
            }
            _ => self.lookup(m, n).map(|x| x.0),
        }
    }
    /// Un paso de ruta: `item.n`.
    pub fn step(&self, from: usize, it: Item, n: &Ident) -> R<Option<Item>> {
        Ok(match it {
            Item::Module(k) => match self.modules[k].items.get(&n.name) {
                Some((i, public)) => {
                    if !public && !self.inside(from, k) {
                        return Err(self.diag(from, n.span, "NX-E1308", format!("`{}` es privado de `{}`", n.name, self.modules[k].name)).help("decláralo con `pub`"));
                    }
                    Some(*i)
                }
                None => return Err(self.diag(from, n.span, "NX-E0101", format!("`{}` no tiene `{}`", self.modules[k].name, n.name))),
            },
            Item::Adt(a) => match &self.adts[a].decl.body {
                AdtBody::Enum(vs) => vs.iter().position(|v| v.name.name == n.name).map(|i| Item::Variant(a, i)),
                AdtBody::Struct(_) | AdtBody::Handle(_) => None,
            },
            _ => None,
        })
    }
    pub fn resolve_path(&self, m: usize, p: &[Ident]) -> R<Item> {
        let mut start = 1;
        let mut it = if p[0].name == "std" && self.lookup(m, "std").is_none() && p.len() > 1 {
            start = 2;
            match self.std_module(&p[1].name) { Some(k) => Item::Module(k), None => return Err(self.diag(m, p[1].span, "NX-E0101", format!("importa antes `std.{}`", p[1].name))) }
        } else {
            match self.head(m, &p[0].name) { Some(i) => i, None => return Err(self.unknown(m, &p[0])) }
        };
        for n in &p[start..] {
            it = match self.step(m, it, n)? { Some(i) => i, None => return Err(self.diag(m, n.span, "NX-E0101", format!("no existe `{}` ahí", n.name))) };
        }
        Ok(it)
    }
    pub fn unknown(&self, m: usize, n: &Ident) -> Box<Diag> {
        let d = self.diag(m, n.span, "NX-E0101", format!("no existe `{}`", n.name));
        if crate::stdlib::MODULES.iter().any(|x| x.0 == n.name) { return d.help(format!("falta `use std.{}` al principio del archivo", n.name)); }
        match n.name.as_str() {
            "String" | "I64" => d,
            "print" | "println" => d.help("para escribir: `Print(x)`, o `console.Println(texto)` con `use std.console`"),
            "i64" | "int" | "Int" => d.help("el entero de 64 bits es `I64`"),
            "bool" => d.help("es `Bool`"),
            "str" | "string" => d.help("es `String`"),
            "len" => d.help("es `Len(x)`"),
            "null" | "nil" => d.help("la ausencia de valor es `None`, de tipo `Option<T>`"),
            _ => match self.modules[m].items.keys().chain(self.modules[PRELUDE].items.keys()).find(|k| k.eq_ignore_ascii_case(&n.name)) {
                Some(k) => d.help(format!("¿querías decir `{k}`?")),
                None => d,
            },
        }
    }

    // ---- Tipos ----

    pub fn ty(&mut self, t: &Type, e: &TyEnv) -> R<T> {
        let (p, args) = match &t.kind { TypeKind::Unit => return Ok(UNIT), TypeKind::Path(p, a) => (p, a) };
        let arity = |s: &Self, n: usize| if args.len() == n { Ok(()) } else {
            Err(s.diag(e.module, t.span, "NX-E0102", format!("`{}` lleva {n} argumentos de tipo y hay {}", p.last().unwrap().name, args.len())))
        };
        if p.len() == 1 {
            let n = p[0].name.as_str();
            if let Some((_, x)) = e.names.iter().rev().find(|x| x.0 == n) { arity(self, 0)?; return Ok(*x); }
            if !matches!(self.modules[e.module].items.get(n), Some((Item::Adt(_) | Item::Alias(_) | Item::Module(_), _))) {
                if let Some(b) = builtin(n) { arity(self, 0)?; return Ok(self.types.add(b)); }
                if n == "Array" { arity(self, 1)?; let x = self.ty(&args[0], e)?; return Ok(self.types.add(Ty::Array(x))); }
            }
        }
        match self.resolve_path(e.module, p)? {
            Item::Adt(a) => {
                arity(self, self.adts[a].decl.generics.len())?;
                let v = args.iter().map(|x| self.ty(x, e)).collect::<R<Vec<_>>>()?;
                Ok(self.types.add(Ty::Adt(a, v)))
            }
            Item::Alias(i) => {
                arity(self, 0)?;
                if let Some(t) = self.aliases[i].2 { return Ok(t); }
                if self.alias_stack.contains(&i) { return Err(self.diag(e.module, t.span, "NX-E1323", "este alias se define con él mismo")); }
                self.alias_stack.push(i);
                let (ty, m, _) = self.aliases[i].clone();
                let r = self.ty(&ty, &TyEnv { module: m, names: &[] });
                self.alias_stack.pop();
                self.aliases[i].2 = Some(*r.as_ref().map_err(Clone::clone)?);
                r
            }
            Item::Trait(_) => Err(self.diag(e.module, t.span, "NX-E0102", format!("`{}` es un trait, no un tipo", p.last().unwrap().name)).help("úsalo como cota: `fn F<T: Trait>(x: view T)`")),
            _ => Err(self.diag(e.module, t.span, "NX-E0102", format!("`{}` no es un tipo", p.last().unwrap().name))),
        }
    }

    /// Un tipo no puede contenerse a sí mismo sin un Array por medio.
    fn check_layouts(&self) -> R<()> {
        fn visit(c: &Checker, a: usize, state: &mut [u8]) -> R<()> {
            state[a] = 1;
            for t in c.adts[a].parts.concat() { walk(c, a, t, state)?; }
            state[a] = 2;
            Ok(())
        }
        fn walk(c: &Checker, from: usize, t: T, state: &mut [u8]) -> R<()> {
            if let Ty::Adt(b, args) = c.types.get(t) {
                if state[*b] == 1 {
                    let d = &c.adts[from];
                    return Err(c.diag(d.module, d.decl.name.span, "NX-E1323", format!("`{}` se contiene a sí mismo y tendría tamaño infinito", d.decl.name.name)).help("pon la parte recursiva dentro de un `Array<…>`"));
                }
                if state[*b] == 0 { visit(c, *b, state)?; }
                for x in args { walk(c, from, *x, state)?; }
            }
            Ok(())
        }
        let mut state = vec![0; self.adts.len()];
        for a in 0..self.adts.len() { if state[a] == 0 { visit(self, a, &mut state)?; } }
        Ok(())
    }

    /// `struct L<T> { x: Array<L<L<T>>> }` necesitaría infinitos tipos distintos.
    fn check_growth(&mut self, a: usize) -> R<()> {
        let own: Vec<T> = self.env_of(self.adts[a].owner).into_iter().map(|x| x.1).collect();
        let first = self.types.add(Ty::Adt(a, own));
        let (mut seen, mut work) = (HashSet::from([first]), vec![first]);
        while let Some(t) = work.pop() {
            if self.types.too_deep(t) {
                let d = &self.adts[a];
                return Err(self.diag(d.module, d.decl.name.span, "NX-E1323", format!("`{}` se contiene con argumentos de tipo cada vez más grandes", d.decl.name.name)));
            }
            let next = match self.types.get(t).clone() {
                Ty::Array(e) => vec![e],
                Ty::Adt(b, args) => (0..self.adts[b].parts.len()).flat_map(|v| self.parts(b, &args, v)).collect(),
                _ => vec![],
            };
            for n in next { if seen.insert(n) { work.push(n); } }
        }
        Ok(())
    }

    /// Tipos de los campos (struct) o de los datos de la variante `v`, ya sustituidos.
    pub fn parts(&mut self, a: usize, args: &[T], v: usize) -> Vec<T> {
        let o = self.adts[a].owner;
        let full: Vec<_> = args.iter().map(|x| Some(*x)).collect();
        self.adts[a].parts[v].clone().into_iter().map(|t| self.types.subst(t, o, &full).unwrap()).collect()
    }
    pub fn mk_option(&mut self, t: T) -> T { let o = self.option; self.types.add(Ty::Adt(o, vec![t])) }
    pub fn array(&mut self, t: T) -> T { self.types.add(Ty::Array(t)) }

    pub fn has_cap(&mut self, t: T, c: Cap) -> bool { self.cap(t, c, &mut HashSet::new()) }
    fn cap(&mut self, t: T, c: Cap, seen: &mut HashSet<T>) -> bool {
        if self.types.too_deep(t) { return true; }
        match self.types.get(t).clone() {
            Ty::Never | Ty::Unit | Ty::Bool | Ty::Int(_) | Ty::String => true,
            Ty::F32 | Ty::F64 => true,
            Ty::Array(e) => !seen.insert(t) || self.cap(e, c, seen),
            Ty::Adt(a, args) => {
                if !seen.insert(t) { return true; }
                if let AdtBody::Handle(close) = &self.adts[a].decl.body { return close.is_none() && matches!(c, Cap::Copy | Cap::PartialEq); }
                if c != Cap::Copy && !self.adts[a].derives.contains(&c) { return false; }
                (0..self.adts[a].parts.len()).all(|v| self.parts(a, &args, v).into_iter().all(|p| self.cap(p, c, seen)))
            }
            Ty::Closure(i) => c == Cap::Copy && !self.closures[i].mutates && self.closures[i].caps.clone().into_iter().all(|(_, m, t)| m == CapMode::Own && self.cap(t, c, seen)),
            Ty::Gen(..) | Ty::Resource(_) => false,
            // Un `T` sin cota se copia; si el tipo real no puede, se avisa al usarlo.
            Ty::Param(o, i) => c == Cap::Copy || self.owners[o as usize].bounds[i as usize].iter().any(|b| matches!(b, RBound::Cap(x) if *x == c)),
        }
    }
    /// El tipo de dentro que impide la capacidad.
    pub fn lacks(&mut self, t: T, c: Cap) -> T {
        let inner = match self.types.get(t).clone() {
            Ty::Array(e) => vec![e],
            Ty::Adt(a, args) if self.adts[a].derives.contains(&c) => (0..self.adts[a].parts.len()).flat_map(|v| self.parts(a, &args, v)).collect(),
            _ => vec![],
        };
        match inner.into_iter().find(|p| *p != t && !self.has_cap(*p, c)) { Some(p) => self.lacks(p, c), None => t }
    }
    pub fn copyable(&mut self, t: T) -> bool { self.has_cap(t, Cap::Copy) }
    /// ¿Contiene una closure que apunta a variables de fuera?
    pub fn has_refs(&mut self, t: T) -> bool {
        match self.types.get(t).clone() {
            Ty::Closure(i) => self.closures[i].caps.clone().iter().any(|(_, m, t)| *m == CapMode::Ref || self.has_refs(*t)),
            Ty::Array(e) => self.has_refs(e),
            Ty::Adt(_, args) => args.iter().any(|a| self.has_refs(*a)),
            _ => false,
        }
    }

    pub fn satisfies(&mut self, t: T, b: &RBound) -> bool {
        match b {
            RBound::Cap(c) => self.has_cap(t, *c),
            RBound::Trait(id, args) => match self.types.get(t).clone() {
                Ty::Param(o, i) => self.owners[o as usize].bounds[i as usize].iter().any(|b| matches!(b, RBound::Trait(x, a) if x == id && a == args)),
                _ => self.find_impl(t, *id, args).is_some(),
            },
            RBound::Call { mutable, params, ret } => match self.callable(t) {
                Some((p, r, m)) => p == *params && r == *ret && (*mutable || !m),
                None => false,
            },
        }
    }
    pub fn find_impl(&mut self, t: T, tr: usize, targs: &[T]) -> Option<(usize, Vec<T>)> {
        for i in 0..self.methods.len() {
            let Some((x, a)) = &self.methods[i].tr else { continue };
            if *x != tr { continue; }
            let o = self.methods[i].owner;
            let mut sol = vec![None; self.owners[o as usize].names.len()];
            let a = a.clone();
            if self.types.unify(self.methods[i].ty, t, o, &mut sol) && a.iter().zip(targs).all(|(p, q)| self.types.unify(*p, *q, o, &mut sol)) && self.bounds_ok(o, &sol) {
                return Some((i, sol.into_iter().map(|x| x.unwrap_or(UNIT)).collect()));
            }
        }
        None
    }
    fn bounds_ok(&mut self, o: u32, sol: &[Option<T>]) -> bool {
        let bs = self.owners[o as usize].bounds.clone();
        bs.iter().zip(sol).all(|(bs, t)| t.is_none() || bs.iter().all(|b| { let b = self.subst_bound(b, o, sol); self.satisfies(t.unwrap(), &b) }))
    }
    /// Parámetros, resultado y si necesita `edit` para llamarse.
    pub fn callable(&mut self, t: T) -> Option<(Vec<(Mode, T)>, T, bool)> {
        match self.types.get(t).clone() {
            Ty::Closure(i) => { let c = &self.closures[i]; Some((c.params.clone(), c.ret, c.mutates)) }
            Ty::Param(o, i) => self.owners[o as usize].bounds[i as usize].iter().find_map(|b| match b {
                RBound::Call { mutable, params, ret } => Some((params.clone(), *ret, *mutable)),
                _ => None,
            }),
            _ => None,
        }
    }

    /// Busca un método: `(función, argumentos genéricos ya fijados)`.
    pub fn method(&mut self, t: T, n: &str) -> Option<(usize, Vec<Option<T>>)> {
        for i in 0..self.methods.len() {
            let Some(f) = self.methods[i].fns.get(n).copied() else { continue };
            if self.methods[i].tr.is_some() { continue; }
            let o = self.methods[i].owner;
            let mut sol = vec![None; self.owners[o as usize].names.len()];
            if self.types.unify(self.methods[i].ty, t, o, &mut sol) { return Some((f, self.pad(f, sol))); }
        }
        if let Ty::Param(o, i) = *self.types.get(t) {
            for b in self.owners[o as usize].bounds[i as usize].clone() {
                if let RBound::Trait(tr, args) = b && let Some(f) = self.traits[tr].methods.get(n).copied() {
                    let mut sol = vec![Some(t)];
                    sol.extend(args.iter().map(|a| Some(*a)));
                    return Some((f, self.pad(f, sol)));
                }
            }
            return None;
        }
        for tr in 0..self.traits.len() {
            let Some(tf) = self.traits[tr].methods.get(n).copied() else { continue };
            for i in 0..self.methods.len() {
                let Some((x, targs)) = self.methods[i].tr.clone() else { continue };
                let o = self.methods[i].owner;
                let mut sol = vec![None; self.owners[o as usize].names.len()];
                if x != tr || !self.types.unify(self.methods[i].ty, t, o, &mut sol) || !self.bounds_ok(o, &sol) { continue; }
                if let Some(f) = self.methods[i].fns.get(n).copied() { return Some((f, self.pad(f, sol))); }
                // Método con cuerpo en el propio trait.
                let mut s = vec![Some(t)];
                for a in targs { s.push(self.types.subst(a, o, &sol)); }
                return Some((tf, self.pad(tf, s)));
            }
        }
        None
    }
    fn pad(&self, f: usize, mut sol: Vec<Option<T>>) -> Vec<Option<T>> {
        sol.resize(self.owners[self.fns[f].owner as usize].names.len(), None);
        sol
    }

    /// Función sin `self` declarada en un `extend` del tipo `a`: `Tipo.Crear()`.
    pub fn static_method(&self, a: usize, n: &str) -> Option<(usize, u32, T)> {
        self.methods.iter().find_map(|m| match self.types.get(m.ty) {
            Ty::Adt(b, _) if *b == a => m.fns.get(n).filter(|f| self.fns[**f].decl.params.first().is_none_or(|p| p.name.name != "self")).map(|f| (*f, m.owner, m.ty)),
            _ => None,
        })
    }

    pub fn instance(&mut self, f: usize, args: Vec<T>) -> F {
        if let Some(i) = self.instances.get(&(f, args.clone())) { return *i; }
        let id = self.funcs.len() as F;
        self.funcs.push(None);
        self.instances.insert((f, args.clone()), id);
        self.queue.push_back((f, args, id));
        id
    }

    pub fn tname(&self, t: T) -> String {
        match self.types.get(t) {
            _ if self.types.is_huge(t) => "…".into(),
            Ty::Never => "nada".into(),
            Ty::Unit => "()".into(),
            Ty::Bool => "Bool".into(),
            Ty::Int(k) => k.name().into(),
            Ty::F32 => "F32".into(),
            Ty::F64 => "F64".into(),
            Ty::String => "String".into(),
            Ty::Array(e) => format!("Array<{}>", self.tname(*e)),
            Ty::Adt(a, args) => {
                let n = &self.adts[*a].decl.name.name;
                if args.is_empty() { n.clone() } else { format!("{n}<{}>", args.iter().map(|x| self.tname(*x)).collect::<Vec<_>>().join(", ")) }
            }
            Ty::Closure(i) => {
                let c = &self.closures[*i];
                let p: Vec<_> = c.params.iter().map(|(m, t)| format!("{} {}", mode_name(*m), self.tname(*t))).collect();
                format!("fn({}) -> {}", p.join(", "), self.tname(c.ret))
            }
            Ty::Gen(_, i) => format!("generador de {}", self.tname(*i)),
            Ty::Resource(n) => (*n).into(),
            Ty::Param(o, i) => self.owners[*o as usize].names[*i as usize].clone(),
        }
    }

    fn lower_types(&mut self) -> Vec<TyDef> {
        let mut out = vec![];
        let mut i = 0;
        // La lista puede crecer mientras se sustituyen campos.
        while i < self.types.list.len() {
            let t = self.types.list[i].clone();
            let generic = self.types.has_param(i as T);
            out.push(match t {
                _ if generic || self.types.too_deep(i as T) => TyDef::Unit,
                Ty::Never | Ty::Unit | Ty::Param(..) => TyDef::Unit,
                Ty::Bool => TyDef::Bool,
                Ty::Int(k) => TyDef::Int(k),
                Ty::F32 => TyDef::F32,
                Ty::F64 => TyDef::F64,
                Ty::String => TyDef::String,
                Ty::Array(e) => TyDef::Array(e),
                Ty::Adt(a, args) => {
                    let d = self.adts[a].decl.clone();
                    let name = d.name.name.clone();
                    match &d.body {
                        AdtBody::Struct(fs) => TyDef::Struct { name, fields: fs.iter().map(|f| f.name.name.clone()).zip(self.parts(a, &args, 0)).collect() },
                        AdtBody::Handle(close) => TyDef::Handle { name, close: close.clone() },
                        AdtBody::Enum(vs) => TyDef::Enum { name, variants: vs.iter().enumerate().map(|(v, x)| (x.name.name.clone(), self.parts(a, &args, v))).collect() },
                    }
                }
                Ty::Closure(c) => {
                    let c = &self.closures[c];
                    if (c.func as usize) < self.funcs.len() { TyDef::Closure { func: c.func, caps: c.caps.clone() } } else { TyDef::Unit }
                }
                Ty::Gen(f, item) => if (f as usize) < self.funcs.len() { TyDef::Gen { func: f, item } } else { TyDef::Unit },
                Ty::Resource(n) => TyDef::Resource(n.into()),
            });
            i += 1;
        }
        // Lo que ninguna función usa (restos de comprobar genéricos) queda como Unit.
        let mut used = vec![false; out.len()];
        let mut stack: Vec<T> = self.funcs.iter().flatten().flat_map(|f| f.locals.iter().map(|l| l.ty).chain([f.ret]).chain(f.generator)).collect();
        stack.extend(self.foreign.iter().flat_map(|f| f.params.iter().map(|p| p.1).chain([f.ret])));
        while let Some(t) = stack.pop() {
            if std::mem::replace(&mut used[t as usize], true) { continue; }
            match &out[t as usize] {
                TyDef::Array(e) | TyDef::Gen { item: e, .. } => stack.push(*e),
                TyDef::Struct { fields, .. } => stack.extend(fields.iter().map(|f| f.1)),
                TyDef::Enum { variants, .. } => stack.extend(variants.iter().flat_map(|v| v.1.iter().copied())),
                TyDef::Closure { caps, .. } => stack.extend(caps.iter().map(|c| c.2)),
                _ => {}
            }
        }
        for (d, u) in out.iter_mut().zip(used) { if !u && matches!(d, TyDef::Array(_) | TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Closure { .. } | TyDef::Gen { .. }) { *d = TyDef::Unit; } }
        out
    }
}

pub fn builtin(n: &str) -> Option<Ty> {
    Some(match n {
        "Bool" => Ty::Bool,
        "I8" => Ty::Int(IntKind::I8), "I16" => Ty::Int(IntKind::I16), "I32" => Ty::Int(IntKind::I32), "I64" => Ty::Int(IntKind::I64),
        "U8" => Ty::Int(IntKind::U8), "U16" => Ty::Int(IntKind::U16), "U32" => Ty::Int(IntKind::U32), "U64" => Ty::Int(IntKind::U64),
        "F32" => Ty::F32, "F64" => Ty::F64, "String" => Ty::String,
        "MockResource" => Ty::Resource("MockResource"), "MockBlockingResource" => Ty::Resource("MockBlockingResource"),
        // Los envuelve la biblioteca: `net.Connection`, `net.Listener`.
        "RawSocket" => Ty::Resource("RawSocket"),
        _ => return None,
    })
}
pub fn mode_name(m: Mode) -> &'static str { match m { Mode::View => "view", Mode::Edit => "edit", Mode::Move => "move" } }
