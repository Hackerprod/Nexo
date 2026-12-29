//! `nexo build --python`: qué funciones ve Python, con qué tipos, y el `.pyi` que las describe.
//!
//! | Nexo                 | Python                                                      |
//! |----------------------|-------------------------------------------------------------|
//! | `Bool`, enteros      | `bool`, `int`; fuera de rango, `OverflowError`              |
//! | `F64`, `F32`         | `float`                                                     |
//! | `String`             | `str`                                                       |
//! | `List<U8>`          | `bytes`, o una `memoryview` sobre un `bytes`                |
//! | `List<T>`           | `list`; al entrar vale también una `tuple`                  |
//! | `Option<T>`          | `T` o `None`                                                |
//! | `Result<T, E>`       | `T`; un `Err` lanza la excepción `NexoError` del módulo     |
//!
//! Todo se copia al cruzar. La parte de C está en `cgen/python.rs` y `rt/nx_python.h`.
use crate::ast::Mode;
use crate::check::{self, Cap, Checker, Item, Rejected, Want};
use crate::diag::{Diag, quote};
use crate::ir::{Const, F, Inst, IntKind, Opnd, Program, T, TyDef};
use crate::types::*;
use std::fmt::Write;

/// Una función que Python puede llamar.
pub struct Export {
    pub name: String,
    pub func: F,
    pub params: Vec<Param>,
    /// Para un `Err` cuyo tipo decide cómo se escribe: la función que da su texto.
    pub error: Option<F>,
    pub signature: String,
    pub doc: String,
}
pub struct Param { pub name: String, pub mode: Mode, /** Función que da su valor por defecto. */ pub default: Option<F> }

pub struct Module { pub name: String, pub doc: String, pub exports: Vec<Export> }

/// Lo que se decide al comprobar: las funciones elegidas y, al final, la que da el texto de su error.
#[derive(Default)]
pub struct Chosen { pub fns: Vec<(String, usize)>, pub errors: Vec<Option<F>> }

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except",
    "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];
/// Como manda PEP 8, un nombre que en Python es una palabra reservada lleva `_` detrás.
fn name(n: &str) -> String { if KEYWORDS.contains(&n) { format!("{n}_") } else { n.into() } }

/// Por qué no puede llamarse así un módulo de Python.
pub fn bad_module(n: &str) -> Option<String> {
    let good = !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if good && !KEYWORDS.contains(&n) { return None; }
    Some(format!("Python no puede importar un módulo que se llame `{n}`: usa letras sin acentos, números y `_`. Elige otro nombre con `-o`"))
}

/// Compila `path` como módulo: exporta las funciones públicas de su archivo principal.
pub fn compile(path: &str, src: &str, module: &str) -> Result<(Program, Module), Rejected> {
    let mut c = Checker::new();
    c.python = Some(Chosen::default());
    let r = c.run(path, src, Want::Check);
    let mut m = Module { name: module.into(), doc: String::new(), exports: vec![] };
    if r.is_ok() && c.errors.is_empty() {
        let chosen = c.python.take().unwrap();
        m.doc = crate::docs::intro(&c);
        for ((n, f), error) in chosen.fns.into_iter().zip(chosen.errors) {
            let (signature, doc) = crate::docs::of_function(&c, f);
            let params = c.fns[f].sig.params.iter().enumerate().map(|(i, p)| Param { name: name(&p.name), mode: p.mode, default: c.defaults.get(&(f, i)).and_then(|k| c.consts[*k].func) }).collect();
            m.exports.push(Export { name: name(&n), func: c.instances[&(f, vec![])], params, error, signature, doc });
        }
    }
    c.program(r).map(|p| (p, m))
}

impl Checker {
    /// Las funciones públicas del archivo principal, también las que vuelve a publicar. Se llama en
    /// cuanto hay firmas: los errores salen con los demás.
    pub(crate) fn choose_exports(&mut self) {
        let mut fns: Vec<_> = self.modules[check::ROOT].items.iter().filter_map(|(n, i)| if let (Item::Fn(f), crate::ast::Vis::All) = i { Some((n.clone(), *f)) } else { None }).collect();
        fns.sort_by_key(|x| x.1);
        for (_, f) in &fns { if let Err(e) = self.exportable(*f) { self.errors.push(*e); } }
        if fns.is_empty() {
            self.errors.push(*Diag::new(self.modules[check::ROOT].file, 0, 0, "NX-E1603", "este archivo no tiene ninguna función pública que llevar a Python").help("pon `pub` delante de cada `fn` que quieras llamar desde Python"));
        }
        self.python = Some(Chosen { fns, errors: vec![] });
    }
    /// El texto de los errores que tienen su propio `Format`. Los demás los escribe el C.
    pub(crate) fn export_errors(&mut self) {
        let Some(mut chosen) = self.python.take() else { return };
        for (_, f) in &chosen.fns {
            let error = match self.types.get(self.fns[*f].sig.ret).clone() { Ty::Adt(a, args) if a == self.result && args[1] != I64 && args[1] != STRING => Some(self.text_of(args[1])), _ => None };
            chosen.errors.push(error);
        }
        self.python = Some(chosen);
    }

    fn exportable(&mut self, f: usize) -> Result<(), Box<Diag>> {
        let (sig, d, m) = (self.fns[f].sig.clone(), self.fns[f].decl.clone(), self.fns[f].module);
        let fail = |c: &Self, s, what: String| Err(c.diag(m, s, "NX-E1603", what));
        let quit = |r: Result<(), Box<Diag>>| r.map_err(|e| e.help(format!("si `{}` no es para Python, quítale el `pub`; si solo la usa otro código de Nexo, ponla en otro módulo", d.name.name)));
        if d.name.name == "NexoError" { return fail(self, d.name.span, "`NexoError` es en Python la excepción del módulo: la función necesita otro nombre".into()); }
        if d.is_async { return quit(fail(self, d.name.span, "Python no puede llamar a una función `async`".into())); }
        if d.is_gen { return quit(fail(self, d.name.span, "Python no puede llamar a un generador".into())); }
        if !d.generics.is_empty() { return quit(fail(self, d.name.span, "Python no puede llamar a una función genérica: no sabría con qué tipos".into())); }
        for (p, w) in sig.params.iter().zip(&d.params) {
            let s = w.ty.as_ref().map_or(w.name.span, |t| t.span);
            if p.mode == Mode::Edit { return fail(self, s, format!("`{}` se pasa con `edit`, y Nexo no cambia los valores de Python", p.name)).map_err(|e| e.help("devuelve el valor nuevo")); }
            if !self.crosses_python(p.ty) { let t = self.tname(p.ty); return quit(fail(self, s, format!("`{t}` no puede venir de Python"))); }
        }
        let s = d.ret.as_ref().map_or(d.name.span, |t| t.span);
        let good = match self.types.get(sig.ret).clone() {
            Ty::Adt(a, args) if a == self.result => {
                if !self.has_cap(args[1], Cap::Format) { let t = self.tname(args[1]); return fail(self, s, format!("el error `{t}` no se puede escribir en la excepción de Python")).map_err(|e| e.help("ponle `@derive(Format)`")); }
                args[0]
            }
            _ => sig.ret,
        };
        if good != UNIT && !self.crosses_python(good) { let t = self.tname(good); return quit(fail(self, s, format!("`{t}` no puede ir a Python"))); }
        Ok(())
    }
    fn crosses_python(&self, t: T) -> bool {
        match self.types.get(t) {
            Ty::Bool | Ty::Int(_) | Ty::F32 | Ty::F64 | Ty::String => true,
            Ty::List(e) => self.crosses_python(*e),
            // `None` dentro de otra `Option` no se distinguiría.
            Ty::Adt(a, args) if *a == self.option => !matches!(self.types.get(args[0]), Ty::Adt(b, _) if *b == self.option) && self.crosses_python(args[0]),
            _ => false,
        }
    }
}

/// `x` dentro de `Option<x>` o de `Result<x, _>`.
pub(crate) fn inner(p: &Program, t: T, of: &str) -> Option<T> {
    match &p.types[t as usize] { TyDef::Enum { name, variants, .. } if crate::interp::short_name(name) == of => variants[usize::from(of == "Option")].1.first().copied(), _ => None }
}

impl Module {
    /// El valor por defecto escrito en Python; `...` si no es uno sencillo.
    fn default(p: &Program, f: F) -> String {
        match p.funcs[f as usize].code.as_slice() {
            [Inst::Ret(Opnd::Const(c))] => match c {
                Const::Bool(b) => if *b { "True" } else { "False" }.into(),
                Const::Int(v) => v.to_string(),
                Const::Float(v) if v.is_finite() => format!("{v:?}"),
                Const::Str(s) => quote(s),
                _ => "...".into(),
            },
            [Inst::MakeEnum(_, 0, _), Inst::Ret(_)] => "None".into(),
            _ => "...".into(),
        }
    }
    fn params(&self, p: &Program, e: &Export, types: bool) -> String {
        let f = &p.funcs[e.func as usize];
        e.params.iter().zip(&f.locals).map(|(x, l)| {
            let mut s = x.name.clone();
            if types { let _ = write!(s, ": {}", hint(p, l.ty, true)); }
            if let Some(d) = x.default { let _ = write!(s, "{}{}", if types { " = " } else { "=" }, Self::default(p, d)); }
            s
        }).collect::<Vec<_>>().join(", ")
    }
    /// Lo que enseña `help(modulo.Funcion)`. La primera parte es la firma, como la lee `inspect`.
    pub(crate) fn text(&self, p: &Program, e: &Export) -> String { format!("{}({})\n--\n\n{}", e.name, self.params(p, e, false), e.about()) }

    /// El `.pyi`: las firmas para editores, `mypy` y agentes.
    pub fn stub(&self, p: &Program) -> String {
        let doc = |s: &str, by: &str| format!("\"\"\"{}\"\"\"", s.replace('\\', "\\\\").replace("\"\"\"", "\\\"\\\"\\\"").replace('\n', &format!("\n{by}")).replace(&format!("\n{by}\n"), "\n\n"));
        let mut o = String::from("# Lo escribe `nexo build --python`. No lo cambies a mano.\n");
        if !self.doc.is_empty() { o += &doc(&format!("{}\n", self.doc), ""); o.push('\n'); }
        o += "\nclass NexoError(Exception):\n    \"\"\"Una función de Nexo devolvió `Err`.\"\"\"\n";
        for e in &self.exports {
            let ret = p.funcs[e.func as usize].ret;
            let _ = write!(o, "\ndef {}({}) -> {}:\n    {}\n", e.name, self.params(p, e, true), hint(p, inner(p, ret, "Result").unwrap_or(ret), false), doc(&format!("{}\n", e.about()), "    "));
        }
        o
    }
    pub fn json(&self, p: &Program, files: &[String]) -> String {
        let list = |v: Vec<String>| v.join(",");
        format!(
            "{{\"module\":{},\"files\":[{}],\"functions\":[{}]}}", quote(&self.name), list(files.iter().map(|f| quote(f)).collect()),
            list(self.exports.iter().map(|e| {
                let ret = p.funcs[e.func as usize].ret;
                let ok = inner(p, ret, "Result");
                format!("{{\"name\":{},\"params\":{},\"returns\":{},\"raises\":{},\"nexo\":{}}}", quote(&e.name), quote(&self.params(p, e, true)), quote(&hint(p, ok.unwrap_or(ret), false)), if ok.is_some() { "\"NexoError\"" } else { "null" }, quote(&e.signature))
            }).collect())
        )
    }
}
impl Export {
    fn about(&self) -> String { if self.doc.is_empty() { format!("En Nexo: {}", self.signature) } else { format!("{}\n\nEn Nexo: {}", self.doc, self.signature) } }
}

/// El tipo en Python. `enters`: lo que se acepta, que es más de lo que se da.
fn hint(p: &Program, t: T, enters: bool) -> String {
    if let Some(x) = inner(p, t, "Option") { return format!("{} | None", hint(p, x, enters)); }
    match &p.types[t as usize] {
        TyDef::Unit => "None".into(),
        TyDef::Bool => "bool".into(),
        TyDef::Int(_) => "int".into(),
        TyDef::F32 | TyDef::F64 => "float".into(),
        TyDef::String => "str".into(),
        TyDef::List(e) if p.types[*e as usize] == TyDef::Int(IntKind::U8) => if enters { "bytes | memoryview" } else { "bytes" }.into(),
        TyDef::List(e) => { let x = hint(p, *e, enters); if enters { format!("list[{x}] | tuple[{x}, ...]") } else { format!("list[{x}]") } }
        _ => unreachable!("tipo de Python"),
    }
}
