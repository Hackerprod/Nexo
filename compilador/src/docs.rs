//! `nexo doc`: lo que publica un programa, una librería o `std`, con sus firmas, sus contratos y los
//! comentarios que lleva encima cada declaración.
//!
//! Sale del programa ya comprobado: el comprobador dice qué es cada nombre, y el texto con la forma
//! de `nexo fmt`, cómo está escrito. No escribe ningún archivo, tampoco `nexo.lock`.
use crate::ast::*;
use crate::check::{self, Checker, Item, Rejected};
use crate::diag::{position, quote};
use crate::lex::{self, Tok, Token};
use crate::{fmt, package, parse};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const USAGE: &str = "uso: nexo doc [archivo.n, carpeta, std.modulo o dependencia] [Nombre] [--all] [--json]";

/// Lo que el lenguaje da sin declararlo en ningún sitio. Se enseña con `std.prelude`.
const LANGUAGE: &[(&str, &str)] = &[
    ("fn Print<T: Format>(x: view T)", "Escribe el valor y un salto de línea."),
    ("fn AssertEq<T: PartialEq>(a: view T, b: view T)", "Para el programa si no son iguales, y dice cuánto valen."),
    ("fn Fail(message: view String)", "Para el programa con ese mensaje. No vuelve."),
    ("fn Drop<T>(x: move T)", "Cierra o suelta el valor ahora, sin esperar al final del bloque."),
    ("fn Len<T>(xs: view List<T>) -> I64", "Cuántos elementos hay."),
    ("fn Push<T>(xs: edit List<T>, x: move T)", "Añade al final."),
    ("fn Pop<T>(xs: edit List<T>) -> Option<T>", "Quita el último y lo da."),
    ("fn Swap<T>(xs: edit List<T>, i: view I64, j: view I64)", "Cambia de sitio dos elementos, sin copiarlos."),
    ("fn Replace<T>(place: edit T, new: move T) -> T", "Pone `new` en su sitio y da lo que había."),
    ("fn Next<T: Iterator>(it: edit T) -> Option<T.Item>", "El siguiente de un generador o de un `Iterator`."),
    ("fn HashOf<T: Hash>(x: view T) -> U64", "El número con que se busca en un mapa."),
];

#[derive(Clone, Default)]
struct Entry {
    kind: &'static str,
    name: String,
    path: String,
    signature: String,
    doc: String,
    derives: Vec<String>,
    /// `@json(…)` de un campo: lo escrito, y su nombre ahí si no se deja fuera.
    json: Option<(String, Option<String>)>,
    /// De dónde viene, si se vuelve a publicar.
    from: Option<String>,
    /// Lo que hay que escribir para usarlo, si no basta con su nombre.
    activate: Option<String>,
    function: Option<Function>,
    members: Vec<Entry>,
    /// Un struct con campos que no se enseñan.
    hidden: bool,
    at: Option<(String, usize)>,
}
#[derive(Clone)]
struct Function { params: Vec<[Option<String>; 4]>, returns: String, with: Option<Vec<String>> }
#[derive(Clone)]
struct Module { name: String, file: String, doc: String, items: Vec<Entry> }

pub fn main(args: &[String]) -> u8 {
    let (mut all, mut json, mut what) = (false, false, vec![]);
    for a in args {
        match a.as_str() {
            "--all" => all = true,
            "--json" => json = true,
            x if x.starts_with('-') || what.len() == 2 => { eprintln!("{USAGE}"); return 2; }
            x => what.push(x),
        }
    }
    let target = match Target::find(what.first().copied(), what.get(1).copied()) {
        Ok(t) => t,
        Err(Trouble::Say(m)) => { eprintln!("{m}"); return 2; }
        Err(Trouble::Errors(e)) => return crate::diag::report(&e, json),
    };
    let modules = match target.modules(all) { Ok(m) => m, Err(e) => return crate::diag::report(&e, json) };
    let whole = target.rest.is_empty();
    let found = select(&modules, &target.name, &target.rest);
    if found.is_empty() {
        let name = target.rest.join(".");
        let private = !all && target.modules(true).is_ok_and(|m| !select(&m, &target.name, &target.rest).is_empty());
        eprintln!("error: {} no publica `{name}`{}", target.title, if private { ", que es privado; con `--all` se enseña" } else { "" });
        let near = near(&modules, target.rest.last().unwrap());
        if !private && !near.is_empty() { eprintln!("se parecen: {}", near.join(", ")); }
        return 1;
    }
    if json {
        println!("{{\"name\":{},\"version\":{},\"modules\":[{}]}}", quote(&target.name), target.version.as_ref().map_or("null".into(), |v| quote(v)), found.iter().map(Module::json).collect::<Vec<_>>().join(","));
        return 0;
    }
    if whole && target.name == "std" { overview(&found); return 0; }
    let mut out = String::new();
    if whole { out += &target.title; if let Some(v) = &target.version { out += &format!(" {v}"); } out.push('\n'); }
    for m in &found { m.text(&mut out, whole && found.len() == 1); }
    print!("{out}");
    if whole && found.iter().all(|m| m.items.is_empty()) { println!("\nNo publica nada. Con `--all` se enseña también lo privado."); }
    0
}

enum Trouble { Say(String), Errors(Rejected) }

/// De qué se pide la documentación.
struct Target {
    /// Su archivo principal; `None` es la biblioteca.
    root: Option<PathBuf>,
    /// Cómo se llama su módulo raíz para quien pregunta.
    name: String,
    title: String,
    version: Option<String>,
    /// Lo que se busca dentro.
    rest: Vec<String>,
}
impl Target {
    fn find(what: Option<&str>, inside: Option<&str>) -> Result<Self, Trouble> {
        let words = |s: &str| s.split('.').map(str::to_owned).collect::<Vec<_>>();
        let mut rest: Vec<String> = inside.map(words).unwrap_or_default();
        let project = |dir: &Path, name: Option<&str>, rest: Vec<String>| {
            let g = package::graph(dir).map_err(Trouble::Errors)?;
            let me = &g.packages[0];
            let k = match name { None => 0, Some(n) if n == me.name || n == "package" => 0, Some(n) => match me.deps.iter().find(|d| d.0 == n) {
                Some(d) => d.1,
                None => {
                    let known: Vec<_> = me.deps.iter().map(|d| format!("`{}`", d.0)).chain([format!("`{}`", me.name), "`std`".into()]).collect();
                    return Err(Trouble::Say(format!("error: `{n}` no es un archivo, ni una carpeta, ni una dependencia de `{}`; hay {}", me.name, known.join(", "))));
                }
            } };
            let p = &g.packages[k];
            Ok(Self { root: Some(p.root.clone()), name: name.unwrap_or(&p.name).into(), title: p.name.clone(), version: Some(p.version.clone()), rest })
        };
        let Some(what) = what else {
            let Some(dir) = package::find(Path::new("")) else { return Err(Trouble::Say(format!("{USAGE}\nen esta carpeta no hay ningún {}", package::MANIFEST))) };
            return project(&dir, None, rest);
        };
        if what == "std" || what.starts_with("std.") {
            let mut path = words(what);
            path.remove(0);
            path.append(&mut rest);
            return Ok(Self { root: None, name: "std".into(), title: "std".into(), version: None, rest: path });
        }
        let path = Path::new(what);
        if path.is_dir() {
            if !path.join(package::MANIFEST).is_file() { return Err(Trouble::Say(format!("{USAGE}\nen {what} no hay ningún {}", package::MANIFEST))); }
            return project(&package::clean(path), None, rest);
        }
        if path.is_file() || what.ends_with(".n") || what.contains(['/', '\\']) { return Ok(Self { root: Some(path.into()), name: "package".into(), title: what.into(), version: None, rest }); }
        let mut path = words(what);
        path.append(&mut rest);
        let first = path.remove(0);
        match package::find(Path::new("")) {
            Some(dir) => project(&dir, Some(&first), path),
            None => Err(Trouble::Say(format!("error: no existe `{what}`; la biblioteca se pide con `std`, como `nexo doc std.json`"))),
        }
    }
    fn modules(&self, all: bool) -> Result<Vec<Module>, Rejected> {
        let Some(root) = &self.root else {
            let c = Checker::library();
            let mut out: Vec<Module> = vec![];
            for m in 0..c.modules.len() {
                if let Some(n) = c.modules[m].name.strip_prefix("std.") { out.extend(Reader::new(&c, m, format!("std.{n}"), all).modules()); }
            }
            // El preámbulo se carga el primero, y se lee mejor el último.
            out.sort_by(|a, b| (a.name == "std.prelude").cmp(&(b.name == "std.prelude")).then(a.name.cmp(&b.name)));
            let mut items: Vec<Entry> = LANGUAGE.iter().map(|(s, d)| native(s, d)).collect();
            let prelude = out.last_mut().unwrap();
            items.append(&mut prelude.items);
            prelude.items = items;
            return Ok(out);
        };
        let name = root.to_string_lossy();
        let src = match std::fs::read(root).map(String::from_utf8) {
            Ok(Ok(s)) => s,
            other => {
                let why = match other { Err(e) => format!("no puedo leerlo: {e}"), _ => "no es texto UTF-8".into() };
                return Err((vec![(name.into(), String::new())], vec![*crate::diag::Diag::new(0, 0, 0, "NX-E0004", why)]));
            }
        };
        check::compile_noted(&name, &src, false, check::Open::default(), |c| Reader::new(c, 1, self.name.clone(), all).modules()).map(|x| x.1)
    }
}

/// La firma y el comentario de una función del programa ya comprobado.
pub fn of_function(c: &Checker, f: usize) -> (String, String) {
    let (page, name) = (Page::new(c, c.fns[f].module), &c.fns[f].decl.name.name);
    let r = Reader::new(c, c.fns[f].module, String::new(), true);
    page.decls.iter().find_map(|d| match d { Decl::Fn(d) if d.name.name == *name => Some(r.method(&page, d, None, "")), _ => None }).map_or_else(Default::default, |e| (e.signature, e.doc))
}
/// Lo que dice de sí mismo el archivo principal.
pub fn intro(c: &Checker) -> String { Page::new(c, check::ROOT).intro() }

fn native(signature: &str, doc: &str) -> Entry {
    let toks = lex::lex(0, signature).unwrap();
    let Tok::Name(name) = &toks[1].tok else { unreachable!() };
    let text = format!("{signature} {{ }}");
    let Decl::Fn(f) = parse::parse(0, lex::lex(0, &text).unwrap()).unwrap().remove(0) else { unreachable!() };
    Entry { kind: "fn", name: name.clone(), path: format!("std.prelude.{name}"), signature: signature.into(), doc: doc.into(), function: Some(function(&text, &f)), ..Entry::default() }
}

fn part(text: &str, s: Span) -> String { squash(&text[s.start as usize..s.end as usize]) }
/// En una línea y sin comentarios.
fn squash(s: &str) -> String {
    s.lines().map(|l| match l.find("//") { Some(i) if l[..i].matches('"').count() % 2 == 0 => &l[..i], _ => l }).flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ")
}
fn function(text: &str, f: &FnDecl) -> Function {
    Function {
        params: f.params.iter().map(|p| [
            Some(p.name.name.clone()),
            Some(match p.mode { Mode::View => "view", Mode::Edit => "edit", Mode::Move => "move" }.into()),
            p.ty.as_ref().map(|t| part(text, t.span)),
            p.default.as_ref().map(|d| part(text, d.span)),
        ]).collect(),
        returns: f.ret.as_ref().map_or("()".into(), |t| part(text, t.span)),
        with: f.with.as_ref().map(|w| w.items.iter().map(|i| i.name.clone()).collect()),
    }
}

/// Un archivo con la forma oficial, para leerlo, y sus declaraciones donde están de verdad.
struct Page { text: String, toks: Vec<Token>, decls: Vec<Decl>, original: Vec<Decl>, file: String, source: String }
impl Page {
    fn new(c: &Checker, m: usize) -> Self {
        let (file, source) = c.files[c.modules[m].file as usize].clone();
        let read = |t: &str| lex::lex(0, t).and_then(|t| parse::parse(0, t)).unwrap_or_default();
        let text = fmt::format(0, &source).map_or_else(|_| source.clone(), |f| f.text);
        Self { toks: lex::lex(0, &text).unwrap_or_default(), decls: read(&text), original: read(&source), text, file, source }
    }
    /// El token en que empieza lo que contiene la posición `at`: detrás del último `ends`.
    fn first(&self, at: u32, ends: &[&str]) -> usize {
        let mut i = self.toks.partition_point(|t| t.start < at);
        while i > 0 && !matches!(&self.toks[i - 1].tok, Tok::Sym(s) if ends.contains(s)) { i -= 1; }
        i
    }
    /// Se salta los `@…` del principio.
    fn bare(&self, mut i: usize) -> usize {
        while self.toks[i].tok == Tok::Sym("@") {
            i += 2;
            if self.toks[i].tok != Tok::Sym("(") { continue; }
            let mut depth = 0;
            loop {
                match self.toks[i].tok { Tok::Sym("(") => depth += 1, Tok::Sym(")") => depth -= 1, _ => {} }
                i += 1;
                if depth == 0 { break; }
            }
        }
        i
    }
    /// Desde el token `i` hasta el primero de `ends`.
    fn head(&self, i: usize, ends: &[&str]) -> String {
        let last = self.toks[i..].iter().find(|t| matches!(&t.tok, Tok::Sym(s) if ends.contains(s)) || t.tok == Tok::Eof).unwrap();
        squash(&self.text[self.toks[i].start as usize..last.start as usize])
    }
    /// El comentario pegado encima del token `i`.
    fn above(&self, i: usize) -> String {
        let from = if i == 0 { 0 } else { self.toks[i - 1].end as usize };
        let gap = &self.text[from..self.toks[i].start as usize];
        // Lo que sigue en la línea de antes es de lo de antes, y lo último es la sangría de esto.
        let mut lines: Vec<_> = gap.split('\n').map(str::trim).collect();
        lines.pop();
        if i > 0 && !lines.is_empty() && self.toks[i - 1].tok != Tok::Sym("{") { lines.remove(0); }
        let n = lines.iter().rev().take_while(|l| l.starts_with("//")).count();
        plain(&lines[lines.len() - n..])
    }
    /// El que va detrás, en su misma línea.
    fn beside(&self, i: usize) -> String {
        let end = self.toks[i].end as usize;
        let rest = self.text[end..].split('\n').next().unwrap().trim();
        if rest.starts_with("//") { plain(&[rest]) } else { String::new() }
    }
    /// Lo primero del archivo, si habla de él y no de lo que hay debajo.
    fn intro(&self) -> String {
        let end = self.toks.first().map_or(self.text.len(), |t| t.start as usize);
        let lines: Vec<_> = self.text[..end].lines().map(str::trim).collect();
        let n = lines.iter().take_while(|l| l.starts_with("//")).count();
        let public = self.toks.get(self.bare(0)).is_some_and(|t| t.tok == Tok::Kw("pub")) && !matches!(self.toks.get(self.bare(0) + 1).map(|t| &t.tok), Some(Tok::Kw("use" | "mod")));
        if n == lines.len() && public { String::new() } else { plain(&lines[..n]) }
    }
}
/// El texto de unos comentarios. Si alguno lleva `///`, solo esos son documentación (F0-D14).
fn plain(lines: &[&str]) -> String {
    let formal = lines.iter().any(|l| l.starts_with("///"));
    let text: Vec<_> = lines.iter().filter(|l| !formal || l.starts_with("///")).map(|l| { let l = l.trim_start_matches('/'); l.strip_prefix(' ').unwrap_or(l) }).collect();
    text.join("\n").trim_matches('\n').to_owned()
}

/// Lee los módulos de un paquete.
struct Reader<'a> { c: &'a Checker, root: usize, name: String, all: bool, pages: HashMap<usize, Rc<Page>>, /** Los que se ven desde fuera. */ open: Vec<usize> }
impl<'a> Reader<'a> {
    fn new(c: &'a Checker, root: usize, name: String, all: bool) -> Self {
        let mut open = vec![root];
        for m in root + 1..c.modules.len() {
            let Some(p) = c.modules[m].parent.filter(|p| open.contains(p)) else { continue };
            if all || c.modules[p].items.values().any(|i| *i == (Item::Module(m), Vis::All)) { open.push(m); }
        }
        Self { c, root, name, all, pages: HashMap::new(), open }
    }
    fn page(&mut self, m: usize) -> Rc<Page> { let c = self.c; self.pages.entry(m).or_insert_with(|| Rc::new(Page::new(c, m))).clone() }
    /// Cómo se escribe el módulo `m` desde fuera.
    fn path(&self, m: usize) -> String {
        if self.c.package(m) != self.c.package(self.root) || self.c.modules[self.root].name.starts_with("std.") && m != self.root { return self.c.modules[m].name.clone(); }
        format!("{}{}", self.name, &self.c.modules[m].name[self.c.modules[self.root].name.len()..])
    }
    fn modules(&mut self) -> Vec<Module> { self.open.clone().into_iter().map(|m| self.module(m)).collect() }

    fn module(&mut self, m: usize) -> Module {
        let page = self.page(m);
        let (name, mut items) = (self.path(m), vec![]);
        for (i, d) in page.decls.iter().enumerate() {
            let public = match d {
                Decl::Fn(f) => f.public.all(),
                Decl::Adt(a) => a.public.all(),
                Decl::Const { public, .. } | Decl::Alias { public, .. } | Decl::Trait { public, .. } => public.all(),
                Decl::Use { public, items: list } => {
                    if public.all() || self.all && public.shared() { for u in list { items.extend(self.again(m, u, *public)); } }
                    continue;
                }
                Decl::Extend { .. } | Decl::Impl { .. } => { items.extend(self.block(m, &page, i, &name)); continue; }
                Decl::Mod { .. } | Decl::UseExtension(_) => continue,
            };
            if public || self.all { items.push(self.entry(m, &page, i, &name)); }
        }
        Module { doc: page.intro(), file: page.file.clone(), name, items }
    }

    /// La línea del original en que está `s`.
    fn at(page: &Page, s: Span) -> Option<(String, usize)> { Some((page.file.clone(), position(&page.source, s.start).0)) }

    fn method(&self, page: &Page, f: &FnDecl, at: Option<Span>, path: &str) -> Entry {
        let first = page.first(f.name.span.start, &[";", "{", "}"]);
        let from = page.bare(first);
        let signature = match &f.body { Some(b) => squash(&page.text[page.toks[from].start as usize..b.span.start as usize]), None => page.head(from, &[";"]) };
        Entry {
            kind: "fn", name: f.name.name.clone(), path: format!("{path}.{}", f.name.name), signature, doc: page.above(first), function: Some(function(&page.text, f)),
            at: at.and_then(|s| Self::at(page, s)), ..Entry::default()
        }
    }
    fn methods(&self, page: &Page, list: &[FnDecl], original: &[FnDecl], every: bool, path: &str) -> Vec<Entry> {
        list.iter().enumerate().filter(|(_, f)| every || f.public.all() || self.all).map(|(i, f)| self.method(page, f, original.get(i).map(|f| f.name.span), path)).collect()
    }

    fn entry(&mut self, m: usize, page: &Page, i: usize, path: &str) -> Entry {
        let d = &page.decls[i];
        let old = page.original.get(i);
        let name = d.name().unwrap().to_owned();
        let span = |d: &Decl| match d { Decl::Fn(f) => f.name.span, Decl::Adt(a) => a.name.span, Decl::Const { name, .. } | Decl::Alias { name, .. } | Decl::Trait { name, .. } => name.span, _ => unreachable!() };
        if let Decl::Fn(f) = d { return self.method(page, f, old.map(span), path); }
        let first = page.first(span(d).start, &[";", "{", "}"]);
        let from = page.bare(first);
        let mine = format!("{path}.{name}");
        let mut e = Entry { path: mine.clone(), doc: page.above(first), at: old.and_then(|d| Self::at(page, span(d))), name, ..Entry::default() };
        (e.kind, e.signature) = match d {
            Decl::Const { .. } => ("const", page.head(from, &[";"])),
            Decl::Alias { .. } => ("type", page.head(from, &[";"])),
            Decl::Trait { .. } => ("trait", page.head(from, &["{"])),
            Decl::Adt(a) => (if matches!(a.body, AdtBody::Enum(_)) { "enum" } else { "struct" }, page.head(from, &["{", ";"])),
            _ => unreachable!(),
        };
        if e.signature.chars().count() > 160 { e.signature = e.signature.chars().take(159).chain(['…']).collect(); }
        match d {
            Decl::Trait { assoc, methods, .. } => {
                for a in assoc {
                    let k = page.first(a.name.span.start, &[";", "{", "}"]);
                    e.members.push(Entry { kind: "type", name: a.name.name.clone(), path: format!("{mine}.{}", a.name.name), signature: page.head(k, &[";"]), doc: page.above(k), ..Entry::default() });
                }
                let old = match old { Some(Decl::Trait { methods, .. }) => methods.as_slice(), _ => &[] };
                e.members.extend(self.methods(page, methods, old, true, &mine));
            }
            Decl::Adt(a) => {
                e.derives = a.derives.iter().map(|d| d.name.clone()).collect();
                let mut part = |kind, n: &Ident, json: Option<&JsonField>, ends: &[&str]| {
                    let top = page.first(n.span.start, ends);
                    let k = page.bare(top);
                    let last = k + page.toks[k..].iter().position(|t| t.start > n.span.start && matches!(&t.tok, Tok::Sym(s) if *s == ";" || *s == "}" || *s == "," && !matches!(kind, "field"))).unwrap_or(0);
                    // Las comas de una variante van también dentro de sus paréntesis.
                    let last = if kind == "variant" { let mut depth = 0; k + page.toks[k..].iter().position(|t| match t.tok { Tok::Sym("(" | "<") => { depth += 1; false } Tok::Sym(")" | ">") => { depth -= 1; false } Tok::Sym("," | "}") => depth == 0, _ => false }).unwrap_or(0) } else { last };
                    let doc = Some(page.above(top)).filter(|d| !d.is_empty()).unwrap_or_else(|| if page.toks[last].tok == Tok::Sym("}") { page.beside(last - 1) } else { page.beside(last) });
                    e.members.push(Entry { kind, name: n.name.clone(), path: format!("{mine}.{}", n.name), signature: squash(&page.text[page.toks[k].start as usize..page.toks[last].start as usize]), doc, json: json.map(|j| (squash(&page.text[page.toks[top].start as usize..page.toks[k - 1].end as usize]), j.name.as_ref().map(|n| n.name.clone()))), ..Entry::default() });
                };
                match &a.body {
                    AdtBody::Struct(fs) => { for f in fs.iter().filter(|f| f.public.all() || self.all) { part("field", &f.name, f.json.as_ref(), &[";", "{"]); } e.hidden = !self.all && fs.iter().any(|f| !f.public.all()); }
                    AdtBody::Enum(vs) => for v in vs { part("variant", &v.name, None, &["{", ","]); },
                    AdtBody::Handle(_) => e.hidden = !self.all,
                }
                let _ = m;
            }
            _ => {}
        }
        // Lo que añaden sus `extend` y sus `impl` del mismo archivo.
        if let Decl::Adt(_) = d {
            for (k, b) in page.decls.iter().enumerate() {
                let (Decl::Extend { ty, .. } | Decl::Impl { ty, .. }) = b else { continue };
                if self.owner(m, ty) != Some((m, e.name.clone())) { continue; }
                match (b, page.original.get(k)) {
                    (Decl::Extend { methods, .. }, old) => { let old = match old { Some(Decl::Extend { methods, .. }) => methods.as_slice(), _ => &[] }; e.members.extend(self.methods(page, methods, old, false, &mine)); }
                    (Decl::Impl { tr, .. }, _) if self.shown(m, tr) => {
                        let k = page.first(tr.span.start, &[";", "{", "}"]);
                        let signature = page.head(k, &["{"]);
                        e.members.push(Entry { kind: "impl", name: part(&page.text, tr.span), path: mine.clone(), signature, doc: page.above(k), ..Entry::default() });
                    }
                    _ => {}
                }
            }
        }
        e
    }

    /// De quién es un tipo: su módulo y su nombre. `None`: del lenguaje.
    fn owner(&self, m: usize, t: &Type) -> Option<(usize, String)> {
        let TypeKind::Path(p, _) = &t.kind else { return None };
        match self.c.resolve_path(m, p) { Ok(Item::Adt(a)) => Some((self.c.adts[a].module, self.c.adts[a].decl.name.name.clone())), _ => None }
    }
    /// ¿Se ve desde fuera el tipo o el trait que nombra `t`?
    fn shown(&self, m: usize, t: &Type) -> bool {
        let TypeKind::Path(p, _) = &t.kind else { return true };
        self.all || match self.c.resolve_path(m, p) {
            Ok(Item::Adt(a)) => self.c.adts[a].decl.public.all(),
            Ok(Item::Trait(t)) => { let t = &self.c.traits[t]; self.c.modules[t.module].items.get(&t.name).is_some_and(|i| i.1.all()) }
            _ => true,
        }
    }
    /// Un `extend` o un `impl` para un tipo que no se declara aquí.
    fn block(&mut self, m: usize, page: &Page, i: usize, path: &str) -> Option<Entry> {
        let (ty, tr, methods) = match &page.decls[i] { Decl::Extend { ty, methods } => (ty, None, methods), Decl::Impl { ty, tr, methods, .. } => (ty, Some(tr), methods), _ => unreachable!() };
        if self.owner(m, ty).is_some_and(|o| o.0 == m) || !self.shown(m, ty) || tr.is_some_and(|t| !self.shown(m, t)) { return None; }
        let first = page.first(ty.span.start, &[";", "{", "}"]);
        let name = part(&page.text, ty.span);
        let head = name.split('<').next().unwrap().rsplit('.').next().unwrap().to_owned();
        let mine = format!("{path}.{head}");
        let mut e = Entry { kind: if tr.is_some() { "impl" } else { "extension" }, name: head.clone(), path: mine.clone(), signature: page.head(first, &["{"]), doc: page.above(first), ..Entry::default() };
        if tr.is_none() {
            let old = match page.original.get(i) { Some(Decl::Extend { methods, .. }) => methods.as_slice(), _ => &[] };
            e.members = self.methods(page, methods, old, false, &mine);
            if e.members.is_empty() { return None; }
            e.at = old.first().and_then(|f| Self::at(page, f.name.span));
            if self.c.package(m) != check::PRELUDE { e.activate = Some(format!("use extension {mine};")); }
        }
        Some(e)
    }

    /// Lo que publica un `pub use`.
    fn again(&mut self, m: usize, u: &UseItem, public: Vis) -> Option<Entry> {
        let c = self.c;
        let it = c.modules[m].items.get(&u.alias.name)?.0;
        let path = format!("{}.{}", self.path(m), u.alias.name);
        let written = u.path.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(".");
        let short = |kind, from: String, doc| Entry { kind, name: u.alias.name.clone(), path: path.clone(), signature: format!("{} use {written}{}", if public.all() { "pub" } else { "pub(package)" }, if written.ends_with(&u.alias.name) { String::new() } else { format!(" as {}", u.alias.name) }), from: Some(from), doc, ..Entry::default() };
        let (home, name) = match it {
            Item::Module(k) => return Some(short("module", self.path(k), self.page(k).intro())),
            Item::Fn(f) => (c.fns[f].module, c.fns[f].decl.name.name.clone()),
            Item::Adt(a) => (c.adts[a].module, c.adts[a].decl.name.name.clone()),
            Item::Trait(t) => (c.traits[t].module, c.traits[t].name.clone()),
            Item::Const(k) => (c.consts[k].module, c.consts[k].name.clone()),
            Item::Alias(a) => { let h = c.aliases[a].1; (h, c.modules[h].items.iter().find(|(n, i)| i.0 == it && self.page(h).decls.iter().any(|d| d.name() == Some(n)))?.0.clone()) }
            Item::Variant(a, _) => return Some(short("variant", format!("{}.{}", self.path(c.adts[a].module), c.adts[a].decl.name.name), String::new())),
        };
        let page = self.page(home);
        let i = page.decls.iter().position(|d| d.name() == Some(&name))?;
        let from = format!("{}.{name}", self.path(home));
        let base = path.rsplit_once('.').unwrap().0.to_owned();
        let mut e = self.entry(home, &page, i, &base);
        // Ya está contado entero en su módulo.
        if self.open.contains(&home) { return Some(short(e.kind, from, e.doc.split("\n\n").next().unwrap_or("").into())); }
        if e.name != u.alias.name {
            let old = format!("{base}.{}", e.name);
            for x in &mut e.members { x.path = x.path.replacen(&old, &path, 1); }
            let (was, now) = (format!("{} {}", e.kind, e.name), format!("{} {}", e.kind, u.alias.name));
            e.signature = e.signature.replacen(&was, &now, 1);
            (e.name, e.path) = (u.alias.name.clone(), path);
        }
        e.from = Some(from);
        Some(e)
    }
}

// ---- Buscar ----

/// Lo que nombra `rest` dentro de `name`: un módulo, una declaración, un miembro o, si no hay nada
/// justo ahí, lo que se llame así en cualquier parte.
fn select(all: &[Module], name: &str, rest: &[String]) -> Vec<Module> {
    if rest.is_empty() { return all.to_vec(); }
    let full = format!("{name}.{}", rest.join("."));
    let inner: Vec<_> = all.iter().filter(|m| m.name == full || m.name.starts_with(&format!("{full}."))).cloned().collect();
    if !inner.is_empty() { return inner; }
    let keep = |test: &dyn Fn(&Entry) -> bool| -> Vec<Module> {
        all.iter().filter_map(|m| {
            let items: Vec<Entry> = m.items.iter().filter_map(|e| {
                if test(e) { return Some(e.clone()); }
                let members: Vec<_> = e.members.iter().filter(|x| x.kind != "impl" && test(x)).cloned().collect();
                (!members.is_empty()).then(|| Entry { members, doc: String::new(), hidden: false, ..e.clone() })
            }).collect();
            (!items.is_empty()).then(|| Module { items, doc: String::new(), ..m.clone() })
        }).collect()
    };
    let mut found = keep(&|e| e.path == full);
    if found.is_empty() { let tail = format!(".{}", rest.join(".")); found = keep(&|e| e.path.ends_with(&tail)); }
    // Si solo dice de dónde viene, se enseña aquello.
    let from: Vec<String> = found.iter().flat_map(|m| &m.items).filter(|e| e.members.is_empty()).filter_map(|e| e.from.clone()).collect();
    let real = keep(&|e| from.contains(&e.path));
    if real.is_empty() { found } else { real }
}
fn near(all: &[Module], word: &str) -> Vec<String> {
    let w = word.to_lowercase();
    let mut out: Vec<String> = all.iter().flat_map(|m| &m.items).flat_map(|e| std::iter::once(e).chain(&e.members)).filter(|e| e.kind != "impl")
        .filter(|e| { let n = e.name.to_lowercase(); n.contains(&w) || w.contains(&n) && n.len() > 2 }).map(|e| format!("`{}`", e.path)).collect();
    out.dedup();
    out.truncate(8);
    out
}

// ---- Enseñar ----

fn indent(out: &mut String, by: usize, text: &str) {
    for l in text.lines() { if !l.is_empty() { *out += &" ".repeat(by); *out += l; } out.push('\n'); }
}
impl Module {
    fn text(&self, out: &mut String, alone: bool) {
        if !out.is_empty() && !alone { out.push('\n'); }
        if !alone { *out += &self.name; out.push('\n'); }
        indent(out, 2, &self.doc);
        let mut last = "";
        for e in &self.items {
            let kind = if e.doc.is_empty() { e.kind } else { "" };
            if kind != "impl" || last != "impl" { out.push('\n'); }
            e.text(out, 2);
            last = kind;
        }
    }
    fn json(&self) -> String {
        format!("{{\"name\":{},\"file\":{},\"doc\":{},\"items\":[{}]}}", quote(&self.name), quote(&self.file), quote(&self.doc), self.items.iter().map(Entry::json).collect::<Vec<_>>().join(","))
    }
}
impl Entry {
    fn text(&self, out: &mut String, by: usize) {
        if !self.derives.is_empty() { indent(out, by, &format!("@derive({})", self.derives.join(", "))); }
        if let Some((written, _)) = &self.json { indent(out, by, written); }
        indent(out, by, &self.signature);
        let by = by + 4;
        if let Some(f) = &self.from { indent(out, by, &format!("Es {f}.")); }
        if let Some(a) = &self.activate { indent(out, by, &format!("Se activa con `{a}`")); }
        indent(out, by, &self.doc);
        for m in &self.members { m.text(out, by); }
        if self.hidden { indent(out, by, "(lo demás es privado)"); }
    }
    fn json(&self) -> String {
        let list = |l: &[String]| format!("[{}]", l.iter().map(|s| quote(s)).collect::<Vec<_>>().join(","));
        let or_null = |s: &Option<String>| s.as_ref().map_or("null".into(), |s| quote(s));
        let mut o = format!("{{\"kind\":{},\"name\":{},\"path\":{},\"signature\":{},\"doc\":{}", quote(self.kind), quote(&self.name), quote(&self.path), quote(&self.signature), quote(&self.doc));
        if let Some(f) = &self.function {
            let params: Vec<_> = f.params.iter().map(|[n, m, t, d]| format!("{{\"name\":{},\"mode\":{},\"type\":{},\"default\":{}}}", or_null(n), or_null(m), or_null(t), or_null(d))).collect();
            o += &format!(",\"params\":[{}],\"returns\":{},\"contract\":{}", params.join(","), quote(&f.returns), f.with.as_ref().map_or("null".into(), |w| list(w)));
        }
        if matches!(self.kind, "struct" | "enum") { o += &format!(",\"derives\":{},\"private_fields\":{}", list(&self.derives), self.hidden); }
        if let Some((_, name)) = &self.json { o += &name.as_ref().map_or(",\"json_skip\":true".into(), |n| format!(",\"json_name\":{}", quote(n))); }
        if self.signature.contains("pub(package) ") { o += ",\"visibility\":\"package\""; }
        if let Some(f) = &self.from { o += &format!(",\"from\":{}", quote(f)); }
        if let Some(a) = &self.activate { o += &format!(",\"activate\":{}", quote(a)); }
        if let Some((f, l)) = &self.at { o += &format!(",\"file\":{},\"line\":{l}", quote(f)); }
        if !self.members.is_empty() { o += &format!(",\"members\":[{}]", self.members.iter().map(Self::json).collect::<Vec<_>>().join(",")); }
        o + "}"
    }
}

/// `nexo doc std`: un vistazo, porque entera es larga.
fn overview(all: &[Module]) {
    for m in all {
        println!("{}", m.name);
        let first = m.doc.split("\n\n").next().unwrap_or("").replace('\n', " ");
        if !first.is_empty() { println!("  {}", first.split_inclusive(". ").next().unwrap_or("").trim_end()); }
        let mut names: Vec<&str> = m.items.iter().filter(|e| e.kind != "impl").map(|e| e.name.as_str()).collect();
        names.dedup();
        let mut line = String::from(" ");
        for n in names {
            if line.chars().count() + n.chars().count() > 98 { println!("{line}"); line = String::from(" "); }
            line += &format!(" {n}");
        }
        if !line.trim().is_empty() { println!("{line}"); }
    }
    println!("\nMás: `nexo doc std.json` enseña un módulo y `nexo doc std.json.Parse`, una función.");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_language_functions_are_all_here() {
        let mut mine: Vec<_> = super::LANGUAGE.iter().map(|x| super::native(x.0, x.1).name).collect();
        let mut real: Vec<_> = crate::lower::INTRINSICS.iter().filter(|n| !n.starts_with("Mock") && **n != "Inspect").map(|n| (*n).to_owned()).collect();
        mine.sort();
        real.sort();
        assert_eq!(mine, real);
    }
}
