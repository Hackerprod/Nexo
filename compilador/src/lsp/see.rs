//! Qué hay en un punto de un programa ya mirado con `check::study`: explicarlo, decir dónde se
//! declara y qué se puede escribir ahí.
use super::scope::{self, Kind, Local};
use crate::ast::*;
use crate::check::{Cap, Checker, Item, PRELUDE, builtin, mode_name};
use crate::ir::T;
use crate::lex::{Part, Tok, Token, lex_soft};
use crate::notes::Named;
use crate::parse::parse_soft;
use crate::types::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct View { c: Checker, /** El programa está bien: se sabe qué hace cada función. */ sound: bool, asts: RefCell<HashMap<u32, Ast>> }
type Ast = Rc<Vec<(u32, Decl)>>;

/// Un archivo del programa y su texto, con lo que se declara en un sitio suyo.
pub struct Spot { pub file: u32, pub at: Span }

/// Lo que se propone escribir. `kind` es el número del protocolo.
#[derive(Debug, PartialEq)]
pub struct Offer { pub name: String, pub kind: u32, pub detail: String, pub doc: String, /** Primero los de número menor. */ pub order: u32, /** Se llama: si lleva argumentos. */ pub call: Option<bool> }

const METHOD: u32 = 2;
const FUNCTION: u32 = 3;
const FIELD: u32 = 5;
const VARIABLE: u32 = 6;
const INTERFACE: u32 = 8;
const MODULE: u32 = 9;
const ENUM: u32 = 13;
const KEYWORD: u32 = 14;
const VARIANT: u32 = 20;
const CONSTANT: u32 = 21;
const STRUCT: u32 = 22;
const PARAMETER: u32 = 25;

/// Lo que pone el lenguaje y no está escrito en la biblioteca.
const CORE: &[(&str, &str, &str)] = &[
    ("Print", "fn Print(x: view T)", "Escribe el valor y un salto de línea."),
    ("Len", "fn Len(xs: view Array<T>) -> I64", "Cuántos elementos tiene la lista."),
    ("Push", "fn Push(xs: edit Array<T>, x: move T)", "Añade un elemento al final."),
    ("Pop", "fn Pop(xs: edit Array<T>) -> Option<T>", "Saca el último elemento, o `None` si no hay."),
    ("Swap", "fn Swap(xs: edit Array<T>, i: view I64, j: view I64)", "Cambia de sitio dos elementos."),
    ("Replace", "fn Replace(x: edit T, nuevo: move T) -> T", "Pone un valor nuevo y entrega el que había."),
    ("Next", "fn Next(g: edit Generador) -> Option<T>", "El valor siguiente de un generador, o `None` si acabó."),
    ("Drop", "fn Drop(x: move T)", "Suelta el valor ya, sin esperar al final de su bloque."),
    ("HashOf", "fn HashOf(x: view T) -> U64", "Un número que resume el valor."),
    ("AssertEq", "fn AssertEq(a: view T, b: view T)", "Para el programa si los dos valores no son iguales."),
    ("Fail", "fn Fail(motivo: view String)", "Para el programa con ese motivo."),
    ("Array", "Array<T>", "Una lista que puede crecer. Asignarla la copia."),
    ("String", "String", "Texto en UTF-8."),
    ("Bool", "Bool", "`true` o `false`."),
    ("I8", "I8", "Entero de 8 bits con signo."), ("I16", "I16", "Entero de 16 bits con signo."),
    ("I32", "I32", "Entero de 32 bits con signo."), ("I64", "I64", "Entero de 64 bits con signo: el normal."),
    ("U8", "U8", "Entero de 8 bits sin signo: un byte."), ("U16", "U16", "Entero de 16 bits sin signo."),
    ("U32", "U32", "Entero de 32 bits sin signo."), ("U64", "U64", "Entero de 64 bits sin signo."),
    ("F32", "F32", "Decimal de 32 bits."), ("F64", "F64", "Decimal de 64 bits: el normal."),
];
/// Desde dónde son tipos.
const TYPES: usize = 11;
/// Palabras que ya hacen algo en esta versión.
const WORDS: &[&str] = &["let", "var", "return", "if", "then", "else", "while", "for", "in", "match", "break", "continue", "yield", "fn", "gen", "struct", "enum", "trait", "impl", "extend", "const", "type", "mod", "use", "pub", "with", "where", "comptime", "and", "or", "not", "true", "false", "view", "edit", "move", "copy", "value"];

const ATTRIBUTES: &[(&str, &str)] = &[
    ("derive", "Escribe por ti `Format`, `PartialEq`, `Eq`, `Order`, `Hash` o `JsonEncode`."),
    ("test", "Pide algo más a una prueba: que tenga que fallar, o sus propios límites de tiempo o de memoria."),
    ("extern", "El nombre que una función tiene en C."),
    ("link", "La librería de C que declara el módulo que sigue."),
    ("close", "La función de C que cierra este puntero."),
    ("free", "La función de C que libera el texto devuelto."),
];
/// Las opciones de `@test(…)`.
const TEST: &[(&str, &str)] = &[("fails", "La prueba va bien si falla y el motivo lleva este texto."), ("timeout", "Segundos que puede tardar."), ("memory", "Megas de memoria que puede usar.")];

/// Los tokens de un archivo, con los de los huecos de un texto en su sitio, y dónde está cada hueco.
fn flat(src: &str) -> (Vec<Token>, Vec<(u32, u32)>) {
    fn go(src: &str, toks: Vec<Token>, out: &mut Vec<Token>, holes: &mut Vec<(u32, u32)>) {
        for t in toks {
            let inner = if let Tok::Str(ps) = &t.tok { ps.iter().filter_map(|p| if let Part::Hole(h) = p { Some(h.clone()) } else { None }).collect() } else { vec![] };
            out.push(t);
            for h in inner {
                let open = src[..h[0].start as usize].rfind('{').map_or(h[0].start, |i| i as u32 + 1);
                holes.push((open, h.last().unwrap().start));
                go(src, h, out, holes);
            }
        }
    }
    let (mut out, mut holes) = (vec![], vec![]);
    go(src, lex_soft(0, src), &mut out, &mut holes);
    out.retain(|t| t.tok != Tok::Eof);
    (out, holes)
}

/// Las líneas de comentario pegadas encima de `at`.
fn comment(src: &str, at: u32) -> String {
    let mut lines = vec![];
    let mut rest = src[..at as usize].rfind('\n').map_or("", |i| &src[..i]);
    while !rest.is_empty() {
        let (before, line) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let Some(text) = line.trim().strip_prefix("//") else { break };
        if text.trim_start().starts_with("----") { break; }
        lines.push(text.trim_start_matches('/').strip_prefix(' ').unwrap_or(text));
        rest = before;
    }
    lines.reverse();
    lines.join("\n")
}
fn code(text: &str) -> String { format!("```nexo\n{text}\n```") }
fn one_line(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// La primera línea de una declaración.
fn brief(head: &str) -> String { head.lines().find(|l| !l.starts_with("//")).unwrap_or("").trim_end_matches(" {").to_owned() }

impl View {
    pub fn new(mut c: Checker) -> Self {
        let sound = c.errors.is_empty() && crate::own::check_effects(&mut c).is_empty();
        Self { c, sound, asts: RefCell::default() }
    }
    pub fn files(&self) -> &[(String, String)] { &self.c.files }
    pub fn file(&self, path: &str) -> Option<u32> { self.c.files.iter().position(|f| f.0 == path).map(|i| i as u32) }
    fn src(&self, file: u32) -> &str { &self.c.files[file as usize].1 }
    fn cut(&self, m: usize, a: u32, b: u32) -> String { one_line(&self.src(self.c.modules[m].file)[a as usize..b as usize]) }
    fn ast(&self, file: u32) -> Ast { self.asts.borrow_mut().entry(file).or_insert_with(|| Rc::new(parse_soft(file, lex_soft(file, self.src(file))))).clone() }
    fn module(&self, file: u32) -> Option<usize> { self.c.modules.iter().position(|m| m.file == file) }
    fn named(&self, file: u32, s: Span) -> Option<Named> { self.c.named(file, s) }
    fn typed(&self, file: u32, s: Span) -> Option<T> { self.c.noted(file, s) }
    /// Las variables a la vista. Un tipo de verdad en `extend Caja<I64>` no es un parámetro.
    fn locals(&self, file: u32, m: usize, at: u32) -> Vec<Local> {
        let mut v = scope::locals(&self.ast(file), at);
        v.retain(|l| !matches!(l.kind, Kind::Generic(_)) || builtin(&l.name).is_none() && l.name != "Array" && self.c.lookup(m, &l.name).is_none());
        v
    }

    /// Lo que se nombra en `at`: el token, y una declaración o una variable.
    fn what(&self, file: u32, at: u32) -> Option<(Token, What)> {
        let (toks, _) = flat(self.src(file));
        let i = toks.iter().rposition(|t| t.start <= at && at <= t.end && matches!(t.tok, Tok::Name(_) | Tok::Kw("self" | "super" | "package")))?;
        let t = toks[i].clone();
        let span = Span { start: t.start, end: t.end };
        if let Some(n) = self.named(file, span) { return Some((t, What::Named(n))); }
        let m = self.module(file)?;
        if let Some(it) = self.declared(file, m, span) { return Some((t, What::Named(it))); }
        let name = match &t.tok { Tok::Name(n) => n.as_str(), Tok::Kw(k) => k, _ => return None };
        let sym = |i: usize, s: &str| toks.get(i).is_some_and(|t| matches!(t.tok, Tok::Sym(x) if x == s));
        let member = i > 0 && sym(i - 1, ".");
        if i > 0 && sym(i - 1, "@") { let k = ATTRIBUTES.iter().find(|k| k.0 == name)?; return Some((t, What::Attribute(k.0, k.1))); }
        if !member {
            let l = self.locals(file, m, at).into_iter().rfind(|l| l.name == name);
            // `F(nombre: x)` nombra un parámetro de otro sitio.
            let label = sym(i + 1, ":") && i > 0 && (sym(i - 1, "(") || sym(i - 1, ","));
            if let Some(l) = l && (l.at == span || !label) { return Some((t, What::Local(l))); }
            if let Some(k) = CORE.iter().find(|k| k.0 == name) && !label { return Some((t, What::Core(k.1, k.2))); }
        }
        let ty = self.typed(file, span)?;
        Some((t, What::Value(ty)))
    }
    /// La declaración cuyo nombre está escrito en `s`.
    fn declared(&self, file: u32, m: usize, s: Span) -> Option<Named> {
        let mine = |k: usize, n: &Ident| self.c.modules[k].file == file && n.span == s;
        if let Some(f) = self.c.fns.iter().position(|f| mine(f.module, &f.decl.name)) { return Some(Named::Item(Item::Fn(f))); }
        for (i, a) in self.c.adts.iter().enumerate() {
            if mine(a.module, &a.decl.name) { return Some(Named::Item(Item::Adt(i))); }
            if self.c.modules[a.module].file != file { continue; }
            match &a.decl.body {
                AdtBody::Struct(fs) => if let Some(k) = fs.iter().position(|f| f.name.span == s) { return Some(Named::Field(i, k)); },
                AdtBody::Enum(vs) => if let Some(k) = vs.iter().position(|v| v.name.span == s) { return Some(Named::Item(Item::Variant(i, k))); },
                AdtBody::Handle(_) => {}
            }
        }
        let name = self.src(file).get(s.start as usize..s.end as usize)?;
        let (it, _) = *self.c.modules[m].items.get(name)?;
        let at = match it { Item::Const(k) => self.c.consts[k].at, Item::Trait(_) | Item::Alias(_) => self.written(it)?.at, _ => return None };
        (at == s).then_some(Named::Item(it))
    }
    /// Dónde está el nombre de un trait o de un alias, que el comprobador no guarda.
    fn written(&self, it: Item) -> Option<Spot> {
        let m = match it { Item::Trait(t) => self.c.traits[t].module, Item::Alias(a) => self.c.aliases[a].1, _ => return None };
        let file = self.c.modules[m].file;
        let at = self.ast(file).iter().find_map(|(_, d)| match d {
            Decl::Trait { name, .. } | Decl::Alias { name, .. } if matches!(self.c.modules[m].items.get(&name.name), Some((x, _)) if *x == it) => Some(name.span),
            _ => None,
        })?;
        Some(Spot { file, at })
    }

    pub fn definition(&self, file: u32, at: u32) -> Option<Spot> {
        let spot = |c: &Checker, m: usize, at: Span| Some(Spot { file: c.modules[m].file, at });
        let c = &self.c;
        match self.what(file, at)?.1 {
            What::Local(l) => Some(Spot { file, at: l.at }),
            What::Named(Named::Field(a, i)) => { let AdtBody::Struct(fs) = &c.adts[a].decl.body else { return None }; spot(c, c.adts[a].module, fs[i].name.span) }
            What::Named(Named::Item(it)) => match it {
                Item::Module(m) => spot(c, m, Span::default()),
                Item::Fn(f) => spot(c, c.fns[f].module, c.fns[f].decl.name.span),
                Item::Adt(a) => spot(c, c.adts[a].module, c.adts[a].decl.name.span),
                Item::Const(k) => spot(c, c.consts[k].module, c.consts[k].at),
                Item::Variant(a, v) => { let AdtBody::Enum(vs) = &c.adts[a].decl.body else { return None }; spot(c, c.adts[a].module, vs[v].name.span) }
                Item::Trait(_) | Item::Alias(_) => self.written(it),
            },
            // Lo que solo tiene tipo lleva a donde se declara ese tipo.
            What::Value(t) => { let Ty::Adt(a, _) = c.types.get(t) else { return None }; spot(c, c.adts[*a].module, c.adts[*a].decl.name.span) }
            What::Core(..) | What::Attribute(..) => None,
        }
    }

    /// El texto que explica lo que hay en `at`, y qué trozo ocupa.
    pub fn hover(&mut self, file: u32, at: u32) -> Option<(Span, String)> {
        let (t, w) = self.what(file, at)?;
        let span = Span { start: t.start, end: t.end };
        let text = match w {
            What::Attribute(name, doc) => format!("{}\n{doc}", code(&format!("@{name}(…)"))),
            What::Core(head, doc) => format!("{}\n{doc}", code(head)),
            What::Value(t) => code(&self.c.tname(t)),
            What::Local(l) => {
                let ty = self.typed(file, l.at).filter(|t| *t != NEVER).map_or("?".into(), |t| self.c.tname(t));
                match l.kind {
                    Kind::Let => code(&format!("let {}: {ty}", l.name)),
                    Kind::Var => code(&format!("var {}: {ty}", l.name)),
                    Kind::Loop | Kind::Bound => code(&format!("{}: {ty}", l.name)),
                    Kind::Param(m) => format!("{}\n{}", code(&format!("{}: {} {ty}", l.name, mode_name(m))), match m { Mode::View => "Parámetro: solo lo lee.", Mode::Edit => "Parámetro: puede cambiarlo.", Mode::Move => "Parámetro: se lo queda." }),
                    Kind::Generic(end) => format!("{}\nParámetro de tipo.", code(&one_line(&self.src(file)[l.at.start as usize..end as usize]))),
                }
            }
            // El tipo que tiene aquí, que en un genérico no es el escrito.
            What::Named(n @ Named::Field(a, i)) if let Some(t) = self.typed(file, span) => {
                let AdtBody::Struct(fs) = &self.c.adts[a].decl.body else { return None };
                let doc = self.doc(n);
                format!("{}{}{doc}", code(&format!("{}: {}", fs[i].name.name, self.c.tname(t))), if doc.is_empty() { "" } else { "\n\n" })
            }
            What::Named(n) => self.explain(n),
        };
        Some((span, text))
    }
    fn explain(&mut self, n: Named) -> String {
        let (head, doc, more) = (self.head(n), self.doc(n), match n { Named::Item(Item::Fn(f)) => self.contract(f), _ => String::new() });
        [code(&head), doc, more].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
    }
    /// La declaración, como está escrita.
    fn head(&self, n: Named) -> String {
        let c = &self.c;
        let it = match n {
            Named::Field(a, i) => { let AdtBody::Struct(fs) = &c.adts[a].decl.body else { return String::new() }; return format!("{}: {}", fs[i].name.name, self.cut(c.adts[a].module, fs[i].ty.span.start, fs[i].ty.span.end)); }
            Named::Item(it) => it,
        };
        match it {
            Item::Module(m) => format!("mod {}", c.modules[m].name),
            Item::Fn(f) => {
                let i = &c.fns[f];
                // Sin sus atributos: empieza donde dice `pub`, `gen` o `fn`.
                let src = self.src(c.modules[i.module].file);
                let mut from = i.decl.span.start as usize;
                while src[from..].starts_with('@') { from += src[from..].find(')').map_or(1, |k| k + 1); from += src[from..].len() - src[from..].trim_start().len(); }
                let text = one_line(src.get(from..i.decl.span.end as usize).unwrap_or(""));
                if i.prefix.is_empty() { text } else { format!("// {}\n{text}", i.prefix.trim_end_matches('.')) }
            }
            Item::Adt(a) => {
                let (d, m) = (&c.adts[a].decl, c.adts[a].module);
                let gs = d.generics.last().map_or(String::new(), |g| {
                    let end = g.bounds.iter().map(|b| match b { Bound::Trait(t) => t.span.end, Bound::Call { span, .. } => span.end }).max().unwrap_or(g.name.span.end);
                    format!("<{}>", self.cut(m, d.generics[0].name.span.start, end))
                });
                let ty = |t: &Type| self.cut(m, t.span.start, t.span.end);
                let public = if d.public { "pub " } else { "" };
                match &d.body {
                    AdtBody::Handle(_) => format!("{public}struct {};", d.name.name),
                    AdtBody::Struct(fs) => {
                        let seen: Vec<_> = fs.iter().map(|f| format!("    {}{}: {};\n", if f.public { "pub " } else { "" }, f.name.name, ty(&f.ty))).collect();
                        format!("{public}struct {}{gs} {{\n{}}}", d.name.name, seen.concat())
                    }
                    AdtBody::Enum(vs) => {
                        let seen: Vec<_> = vs.iter().map(|v| format!("    {}{}", v.name.name, if v.payload.is_empty() { String::new() } else { format!("({})", v.payload.iter().map(ty).collect::<Vec<_>>().join(", ")) })).collect();
                        format!("{public}enum {}{gs} {{\n{}\n}}", d.name.name, seen.join(",\n"))
                    }
                }
            }
            Item::Variant(a, v) => {
                let AdtBody::Enum(vs) = &c.adts[a].decl.body else { return String::new() };
                let data: Vec<_> = vs[v].payload.iter().map(|t| self.cut(c.adts[a].module, t.span.start, t.span.end)).collect();
                format!("{}.{}{}", c.adts[a].decl.name.name, vs[v].name.name, if data.is_empty() { String::new() } else { format!("({})", data.join(", ")) })
            }
            Item::Const(k) => {
                let k = &c.consts[k];
                let value = self.cut(k.module, k.value.span.start, k.value.span.end);
                format!("const {}: {} = comptime {}", k.name, c.tname(k.decl_ty), if value.chars().count() > 80 { "…" } else { &value })
            }
            Item::Alias(a) => { let (t, m, _) = &c.aliases[a]; let name = self.written(it).map_or(String::new(), |s| self.src(s.file)[s.at.start as usize..s.at.end as usize].to_owned()); format!("type {name} = {}", self.cut(*m, t.span.start, t.span.end)) }
            Item::Trait(t) => {
                let t = &c.traits[t];
                let mut fs: Vec<_> = t.methods.values().map(|f| (c.fns[*f].decl.span, c.fns[*f].decl.span)).collect();
                fs.sort_by_key(|s| s.0.start);
                let types: String = t.assoc.iter().map(|a| format!("    type {};\n", a.0)).collect();
                format!("trait {} {{\n{types}{}}}", t.name, fs.iter().map(|(s, _)| format!("    {}\n", self.cut(t.module, s.start, s.end).trim_end_matches(';').to_owned() + ";")).collect::<String>())
            }
        }
    }
    fn doc(&self, n: Named) -> String {
        let c = &self.c;
        // Desde el principio de la declaración, que puede llevar atributos en líneas suyas.
        let top = |m: usize, at: u32| { let f = c.modules[m].file; comment(self.src(f), self.ast(f).iter().map(|d| d.0).rfind(|s| *s <= at).unwrap_or(at)) };
        match n {
            Named::Field(a, i) => { let AdtBody::Struct(fs) = &c.adts[a].decl.body else { return String::new() }; comment(self.src(c.modules[c.adts[a].module].file), fs[i].name.span.start) }
            Named::Item(it) => match it {
                Item::Fn(f) => comment(self.src(c.modules[c.fns[f].module].file), c.fns[f].decl.span.start),
                Item::Adt(a) => top(c.adts[a].module, c.adts[a].decl.name.span.start),
                Item::Const(k) => top(c.consts[k].module, c.consts[k].at.start),
                Item::Trait(_) | Item::Alias(_) => self.written(it).map_or(String::new(), |s| comment(self.src(s.file), self.ast(s.file).iter().map(|d| d.0).rfind(|x| *x <= s.at.start).unwrap_or(0))),
                Item::Variant(a, v) => { let AdtBody::Enum(vs) = &c.adts[a].decl.body else { return String::new() }; comment(self.src(c.modules[c.adts[a].module].file), vs[v].name.span.start) }
                Item::Module(m) => self.src(c.modules[m].file).lines().take_while(|l| l.starts_with("//")).map(|l| l.trim_start_matches('/').trim()).collect::<Vec<_>>().join("\n"),
            },
        }
    }
    /// Lo que la función promete, y lo que hace hoy: una cosa es un contrato y la otra, no.
    fn contract(&mut self, f: usize) -> String {
        use crate::own::{ALLOC, BLOCK, IO, Node, mask};
        let i = &self.c.fns[f];
        let (external, body) = (i.decl.external.is_some(), i.decl.body.is_some());
        let none = |bits: u8| [(ALLOC, "no reserva memoria"), (IO, "no lee ni escribe fuera"), (BLOCK, "no espera")].iter().filter(|x| bits & x.0 != 0).map(|x| x.1).collect::<Vec<_>>().join(", ");
        let promised = mask(i.decl.with.as_ref()) & (ALLOC | IO | BLOCK);
        let mut out = vec![];
        if promised != 0 {
            // Nadie puede mirar dentro de una función de C.
            let how = if external && self.c.modules[i.module].foreign { "Contrato supuesto, porque es código de C" } else if !body && !external { "Contrato que cumple quien lo implementa" } else if self.sound { "Contrato comprobado" } else { "Contrato sin comprobar, porque el programa tiene errores" };
            out.push(format!("{how}: {}.", none(promised)));
        }
        if body && self.sound {
            let who = match self.c.instances.get(&(f, vec![])) { Some(k) => Node::Made(*k), None => Node::Fn(f) };
            let does = crate::own::explain(&mut self.c, who);
            let bits = does.iter().fold(0, |b, d| b | d.0);
            let mut lines: Vec<String> = does.iter().map(|d| {
                // Solo el nombre del archivo: la ruta entera no cabe ni hace falta.
                let long = self.c.files.iter().filter_map(|f| Some((f.0.as_str(), f.0.rsplit(['/', '\\']).next()?))).find(|(all, _)| d.1.contains(all));
                format!("- {}", long.map_or_else(|| d.1.clone(), |(all, end)| d.1.replace(all, end)))
            }).collect();
            let rest = !bits & (ALLOC | IO | BLOCK) & !promised;
            let mut seen = HashSet::new();
            lines.retain(|l| seen.insert(l.clone()));
            if rest != 0 { lines.push(format!("- {}", none(rest))); }
            if !lines.is_empty() { out.push(format!("Lo que hace hoy, sin prometerlo:\n{}", lines.join("\n"))); }
        }
        out.join("\n\n")
    }

    // ---- Completar ----

    /// Lo que se puede escribir en `at`, y desde dónde se cambia lo ya escrito.
    pub fn complete(&mut self, file: u32, at: u32) -> Option<(u32, Vec<Offer>)> {
        let (toks, holes) = flat(self.src(file));
        let m = self.module(file)?;
        let inside = holes.iter().filter(|h| h.0 <= at && at <= h.1).max_by_key(|h| h.0).copied();
        // El token donde se escribe, si es un nombre a medias.
        let word = toks.iter().find(|t| t.start < at && at <= t.end && matches!(t.tok, Tok::Name(_) | Tok::Kw(_))).cloned();
        let from = word.as_ref().map_or(at, |t| t.start);
        if word.is_none() && toks.iter().any(|t| t.start < at && at < t.end && matches!(t.tok, Tok::Str(_)) && inside.is_none_or(|h| h.0 <= t.start)) { return None; }
        if word.is_none() && toks.iter().any(|t| at == t.end && matches!(t.tok, Tok::Int(_) | Tok::Float(_))) { return None; }
        let before: Vec<&Token> = toks.iter().filter(|t| t.end <= from && inside.is_none_or(|h| h.0 <= t.start) && !matches!((&t.tok, inside), (Tok::Str(_), Some(h)) if t.end > h.0)).collect();
        // Los huecos de un texto anterior no cuentan: ya está su texto entero.
        let before: Vec<&Token> = before.iter().filter(|t| !holes.iter().any(|h| Some(*h) != inside && h.0 <= t.start && t.end <= h.1 && inside.is_none_or(|i| !(h.0 <= i.0 && i.1 <= h.1)))).copied().collect();
        let prev = before.last();
        let gap = &self.src(file)[prev.map_or(0, |t| t.end as usize).min(from as usize)..from as usize];
        if gap.rsplit('\n').next().unwrap().contains("//") { return None; }
        let sym = |k: usize, s: &str| before.len() > k && matches!(before[before.len() - 1 - k].tok, Tok::Sym(x) if x == s);
        let name = |k: usize| if before.len() > k && let Tok::Name(n) = &before[before.len() - 1 - k].tok { Some(n.as_str()) } else { None };
        // ¿Estamos en un `use`? Se mira hacia atrás hasta la palabra.
        let using = before.iter().rev().take_while(|t| matches!(t.tok, Tok::Name(_) | Tok::Kw("extension" | "self" | "super" | "package" | "use") | Tok::Sym("." | "{" | ","))).any(|t| t.tok == Tok::Kw("use"));
        let mut out = vec![];
        if sym(0, ".") {
            let base = before[..before.len() - 1].last()?;
            let span = Span { start: base.start, end: base.end };
            if name(1) == Some("std") && self.named(file, span).is_none() {
                for (n, src) in crate::stdlib::MODULES.iter().filter(|x| x.0 != "prelude") {
                    if using || self.c.modules.iter().any(|x| x.name == format!("std.{n}")) { out.push(offer(n, MODULE, format!("std.{n}"), src.lines().next().unwrap_or("").trim_start_matches('/').trim().into(), 0, None)); }
                }
                return Some((from, out));
            }
            if let Some(Named::Item(it)) = self.named(file, span) && !matches!(it, Item::Const(_) | Item::Fn(_)) { self.inside(it, m, &mut out); return Some((from, out)); }
            if using && let Some(n) = name(1) && name(3) == Some("std") && let Some((_, src)) = crate::stdlib::MODULES.iter().find(|x| x.0 == n) {
                for (_, d) in parse_soft(0, lex_soft(0, src)) {
                    let (n, kind) = match &d { Decl::Fn(f) if f.public => (&f.name, FUNCTION), Decl::Adt(a) if a.public => (&a.name, STRUCT), Decl::Const { name, public: true, .. } => (name, CONSTANT), Decl::Alias { name, public: true, .. } => (name, STRUCT), _ => continue };
                    out.push(offer(&n.name, kind, String::new(), String::new(), 0, None));
                }
                return Some((from, out));
            }
            // La expresión que acaba ante el punto: la más larga.
            let t = { let notes = self.c.notes.as_ref()?.borrow(); notes.types.iter().filter(|(p, t)| p.0 == file && p.2 == span.end && p.1 <= span.start.max(p.1) && **t != NEVER).min_by_key(|(p, _)| p.1).map(|(_, t)| *t) }?;
            self.members(t, m, &mut out);
            return Some((from, out));
        }
        if using {
            out.push(offer("std", MODULE, "std".into(), "La biblioteca.".into(), 0, None));
            self.items(m, 1, |i| matches!(i, Item::Module(_) | Item::Adt(_)), &mut out);
            for w in ["self", "super", "package", "extension"] { out.push(offer(w, KEYWORD, String::new(), String::new(), 3, None)); }
            return Some((from, out));
        }
        if sym(0, "@") {
            for (n, d) in ATTRIBUTES { out.push(offer(n, KEYWORD, String::new(), (*d).into(), 0, Some(true))); }
            return Some((from, out));
        }
        // `@test(` y `@test(timeout: 5, `
        let open = before.iter().rposition(|t| matches!(t.tok, Tok::Sym("(" | ")" | "{" | "}")));
        if (sym(0, "(") || sym(0, ",")) && let Some(i) = open && i > 1 && before[i].tok == Tok::Sym("(") && before[i - 1].tok == Tok::Name("test".into()) && before[i - 2].tok == Tok::Sym("@") {
            for (n, d) in TEST { out.push(offer(n, FIELD, String::new(), (*d).into(), 0, None)); }
            return Some((from, out));
        }
        // Detrás de `let`, `fn`, `struct`… va un nombre nuevo.
        if prev.is_some_and(|t| matches!(t.tok, Tok::Kw("let" | "var" | "fn" | "struct" | "enum" | "trait" | "const" | "type" | "mod" | "for"))) { return None; }
        if prev.is_some_and(|t| t.tok == Tok::Kw("with")) || prev.is_some_and(|t| matches!(t.tok, Tok::Sym(","))) && matches!(name(1), Some("no_alloc" | "no_io" | "no_block" | "no_suspend")) {
            for (n, d) in [("no_alloc", "No reserva memoria."), ("no_io", "No lee ni escribe fuera."), ("no_block", "No espera."), ("no_suspend", "No se suspende."), ("unrestricted", "No promete nada.")] { out.push(offer(n, KEYWORD, String::new(), d.into(), 0, None)); }
            return Some((from, out));
        }
        let mode = matches!(name(0), Some("view" | "edit" | "move"));
        // `x: view …`, `-> …`, y `x: …` de un campo o una variable, pero no `F(x: …)` ni `value: …`.
        let only_types = mode && sym(1, ":") || sym(0, "->") || sym(0, ":") && name(1) != Some("value") && {
            let line = before.iter().rev().skip(1).take_while(|t| !matches!(t.tok, Tok::Sym("(" | "," | ";" | "{" | "}"))).count();
            let edge = before.len().checked_sub(line + 2).map(|i| &before[i].tok);
            !matches!(edge, Some(Tok::Sym("(" | ",")))
        };
        let locals = self.locals(file, m, at);
        let mut seen = HashSet::new();
        for l in locals.iter().rev() {
            if !seen.insert(l.name.clone()) || l.at.start == from { continue; }
            let generic = matches!(l.kind, Kind::Generic(_));
            if only_types && !generic { continue; }
            let ty = if generic { String::new() } else { self.typed(file, l.at).filter(|t| *t != NEVER).map_or(String::new(), |t| self.c.tname(t)) };
            out.push(offer(&l.name, if generic { PARAMETER } else { VARIABLE }, ty, String::new(), 0, None));
        }
        let keep = |i: Item| !only_types || matches!(i, Item::Adt(_) | Item::Alias(_) | Item::Module(_));
        self.items(m, 1, keep, &mut out);
        if m != PRELUDE { self.items(PRELUDE, 2, keep, &mut out); }
        for (i, (n, head, doc)) in CORE.iter().enumerate() {
            if only_types && i < TYPES { continue; }
            out.push(offer(n, if i < TYPES { FUNCTION } else { STRUCT }, (*head).into(), (*doc).into(), 2, (i < TYPES).then_some(true)));
        }
        let words: &[&str] = if only_types { if mode || sym(0, "->") { &[] } else { &["view", "edit", "move"] } } else { WORDS };
        for w in words { out.push(offer(w, KEYWORD, String::new(), String::new(), 3, None)); }
        out.retain(|o| !(o.order > 0 && o.kind != KEYWORD && seen.contains(&o.name)));
        Some((from, out))
    }
    /// Lo que declara un módulo y se ve desde él, o lo público si es otro.
    fn items(&self, m: usize, order: u32, keep: impl Fn(Item) -> bool, out: &mut Vec<Offer>) {
        let mut all: Vec<_> = self.c.modules[m].items.iter().filter(|(_, (i, p))| keep(*i) && (*p || m != PRELUDE)).map(|(n, (i, _))| (n.clone(), *i)).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        // Un nombre con punto es del compilador: no se puede escribir.
        for (n, i) in all { if !n.contains('.') { self.item(&n, i, order, out); } }
    }
    fn item(&self, n: &str, i: Item, order: u32, out: &mut Vec<Offer>) {
        let c = &self.c;
        let (kind, call) = match i {
            Item::Module(_) => (MODULE, None),
            Item::Fn(f) => (FUNCTION, Some(!c.fns[f].decl.params.is_empty())),
            Item::Adt(a) => (if c.adts[a].is_enum() { ENUM } else { STRUCT }, None),
            Item::Const(_) => (CONSTANT, None),
            Item::Alias(_) => (STRUCT, None),
            Item::Trait(_) => (INTERFACE, None),
            Item::Variant(a, v) => (VARIANT, (!c.adts[a].parts.get(v).is_none_or(Vec::is_empty)).then_some(true)),
        };
        out.push(offer(n, kind, brief(&self.head(Named::Item(i))), self.doc(Named::Item(i)), order, call));
    }
    /// Lo que va detrás de `modulo.`, `Tipo.` o `Trait.`.
    fn inside(&self, it: Item, m: usize, out: &mut Vec<Offer>) {
        let c = &self.c;
        match it {
            Item::Module(k) => {
                let own = c.sees(m, k);
                let mut all: Vec<_> = c.modules[k].items.iter().filter(|(n, (_, p))| (*p || own) && !n.contains('.')).map(|(n, (i, _))| (n.clone(), *i)).collect();
                all.sort_by(|a, b| a.0.cmp(&b.0));
                for (n, i) in all { self.item(&n, i, 0, out); }
            }
            Item::Adt(a) => {
                if let AdtBody::Enum(vs) = &c.adts[a].decl.body { for (v, x) in vs.iter().enumerate() { self.item(&x.name.name, Item::Variant(a, v), 0, out); } }
                for b in &c.methods {
                    if !matches!(c.types.get(b.ty), Ty::Adt(x, _) if *x == a) { continue; }
                    for (n, f) in &b.fns { if c.fns[*f].decl.params.first().is_none_or(|p| p.name.name != "self") && (c.fns[*f].decl.public || c.sees(m, c.fns[*f].module)) { self.item(n, Item::Fn(*f), 0, out); } }
                }
            }
            Item::Trait(t) => for (n, f) in &c.traits[t].methods { self.item(n, Item::Fn(*f), 0, out); },
            _ => {}
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
    }
    /// Campos y métodos de un valor de tipo `t`, vistos desde `m`.
    fn members(&mut self, t: T, m: usize, out: &mut Vec<Offer>) {
        if let Ty::Adt(a, args) = self.c.types.get(t).clone() && let AdtBody::Struct(fs) = &self.c.adts[a].decl.clone().body {
            let own = self.c.sees(m, self.c.adts[a].module);
            for (i, (f, t)) in fs.iter().zip(self.c.parts(a, &args, 0)).enumerate() {
                if f.public || own { out.push(offer(&f.name.name, FIELD, self.c.tname(t), self.doc(Named::Field(a, i)), 0, None)); }
            }
        }
        let mut names: Vec<String> = self.c.methods.iter().filter(|b| b.tr.is_none()).flat_map(|b| b.fns.keys().cloned()).chain(self.c.traits.iter().flat_map(|x| x.methods.keys().cloned())).collect();
        names.sort();
        names.dedup();
        for n in names {
            let found = self.c.own_method(m, t, &n).map(|x| x.1)
                .or_else(|| self.c.extensions(m, t, &n).0.first().map(|x| x.1))
                .or_else(|| self.c.trait_methods(m, t, &n).first().filter(|k| **k != self.c.lang.resource).map(|k| self.c.traits[*k].methods[&n]))
                .or_else(|| {
                    let cap = match n.as_str() { "Format" => Cap::Format, "Equals" => Cap::PartialEq, "Compare" => Cap::Order, "Hash" => Cap::Hash, _ => return None };
                    if !self.c.has_cap(t, cap) { return None; }
                    let k = self.c.cap_trait(cap);
                    Some(self.c.traits[k].methods[&n])
                });
            let Some(f) = found else { continue };
            let i = &self.c.fns[f];
            let shared = self.c.traits.iter().any(|x| x.methods.values().any(|x| *x == f));
            if i.decl.params.first().is_none_or(|p| p.name.name != "self") || !(i.decl.public || shared || self.c.sees(m, i.module)) { continue; }
            let args = i.decl.params.len() > 1;
            // Los del lenguaje se usan casi siempre por su operador: van detrás.
            let order = if shared && i.module == PRELUDE { 2 } else { 1 };
            let n = Named::Item(Item::Fn(f));
            out.push(offer(&self.c.fns[f].decl.name.name.clone(), METHOD, brief(&self.head(n)), self.doc(n), order, Some(args)));
        }
        if self.c.types.is_int(t) {
            for how in ["Try", "Wrapping", "Saturating"] {
                for op in ["Add", "Sub", "Mul"] {
                    let n = self.c.tname(t);
                    let (ret, doc) = match how { "Try" => (format!("Result<{n}, I64>"), "Da un error si no cabe."), "Wrapping" => (n.clone(), "Da la vuelta si no cabe."), _ => (n.clone(), "Se queda en el límite si no cabe.") };
                    out.push(offer(&format!("{how}{op}"), METHOD, format!("fn {how}{op}(self: view, otro: view {n}) -> {ret}"), doc.into(), 2, Some(true)));
                }
            }
        }
    }
}

enum What { Named(Named), Local(Local), Core(&'static str, &'static str), Attribute(&'static str, &'static str), Value(T) }

fn offer(name: &str, kind: u32, detail: String, doc: String, order: u32, call: Option<bool>) -> Offer { Offer { name: name.into(), kind, detail, doc, order, call } }
