//! `nexo fmt --migrate`: pone al día un programa escrito antes de la 0.8, cuando la lista que crece se llamaba
//! `Array<T>` (F0-D16 R06, sin alias) y lo público podía callarse su contrato (F0-D13 §9).
//!
//! No sustituye texto. El comprobador lee el programa como se leía entonces y apunta cada sitio donde se nombra
//! algo que ahora se llama de otra manera, y el analizador, cada contrato que falta; después se compila lo escrito como cualquier programa, y tiene que dar
//! el mismo código. Si no lo da, no se cambia nada.
use crate::ast::{Ident, Span, Type};
use crate::check::{self, Checker, Item, PRELUDE};
use crate::diag::{self, Diag};
use crate::ir::Program;
use crate::notes::Named;
use crate::contracts;
use crate::rename::{self, Trouble};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

/// Por archivo y principio.
pub type Edits = contracts::Edits<(u32, u32)>;

/// Módulo, nombre de antes y nombre de ahora.
const ITEMS: &[(&str, &str, &str)] = &[
    ("prelude", "JoinArrays", "JoinLists"),
    ("memory", "RegionArray", "RegionList"),
    ("memory", "NewArray", "NewList"),
    ("memory", "CopyArray", "CopyList"),
];
/// Los métodos de la biblioteca que han cambiado de nombre.
pub const METHODS: &[(&str, &str)] = &[("ToArray", "ToList"), ("FromArray", "FromList")];
/// La orden, como se dice en los errores.
pub const ORDER: &str = "`nexo fmt --migrate programa.n` lo cambia todo de una vez";

/// Qué decir a quien usa un nombre de antes.
pub fn renamed(n: &str, method: bool) -> Option<String> {
    let new = if method { METHODS.iter().find(|x| x.0 == n)?.1 } else { ITEMS.iter().find(|x| x.1 == n)?.2 };
    Some(format!("ahora se llama `{new}`; {ORDER}"))
}

impl Checker {
    /// ¿Es este `Array` la lista de antes? Entonces lo apunta.
    pub fn was_list(&self, m: usize, n: &Ident) -> bool {
        let Some(x) = self.old.as_ref().filter(|_| !self.from_library(m)) else { return false };
        // Lo que escribe el compilador por su cuenta no está así en ningún archivo.
        let file = self.modules[m].file;
        if self.files[file as usize].1.get(n.span.start as usize..n.span.end as usize) == Some("Array") { x.borrow_mut().insert((file, n.span.start), (n.span.end, "List".into())); }
        true
    }
    /// `Array<I64>` ya no dice nada por sí solo (D16 R09).
    pub fn no_length(&self, m: usize, s: Span, args: &[Type]) -> Box<Diag> {
        let text = &self.files[self.modules[m].file as usize].1;
        let e = args.first().and_then(|a| text.get(a.span.start as usize..a.span.end as usize)).unwrap_or("T");
        self.diag(m, s, "NX-E0111", "a este `Array` le falta `length`: un `Array` tiene un tamaño fijo")
            .help(format!("ponle cuántos elementos lleva: `Array<{e}, length: 4>`. La lista que crece es `List<{e}>`: en un programa de antes de la 0.8 lo son todas, y {ORDER}"))
    }
    pub fn from_library(&self, m: usize) -> bool { m == PRELUDE || self.modules[m].name.starts_with("std.") }
    /// Al leer un programa de antes, los nombres de entonces también valen.
    pub fn learn_old(&mut self) {
        if self.old.is_none() { return; }
        for (m, old, new) in ITEMS {
            let Some(k) = (0..self.modules.len()).find(|k| if *m == "prelude" { *k == PRELUDE } else { self.modules[*k].name == format!("std.{m}") }) else { continue };
            let it = self.modules[k].items[*new];
            self.modules[k].items.insert((*old).to_owned(), it);
        }
    }
    pub fn learn_old_methods(&self, m: usize, fns: &mut HashMap<String, usize>) {
        if self.old.is_none() || !self.from_library(m) { return; }
        for (old, new) in METHODS { if let Some(f) = fns.get(*new).copied() { fns.insert((*old).to_owned(), f); } }
    }
    /// Todo lo que hay que cambiar en el programa, ya comprobado.
    fn old_places(&self) -> Edits {
        let mut out = self.old.as_ref().unwrap().borrow().clone();
        for ((f, start, end), n) in &self.notes.as_ref().unwrap().borrow().names {
            let (text, Named::Item(it)) = (&self.files[*f as usize].1[*start as usize..*end as usize], *n) else { continue };
            let home = match it { Item::Fn(f) => self.fns[f].module, Item::Adt(a) => self.adts[a].module, _ => continue };
            if !self.from_library(home) { continue; }
            let method = matches!(it, Item::Fn(f) if self.block_of(f).is_some());
            let new = if method { METHODS.iter().find(|x| x.0 == text).map(|x| x.1) } else { ITEMS.iter().find(|x| x.1 == text).map(|x| x.2) };
            if let Some(new) = new { out.insert((*f, *start), (*end, new.into())); }
        }
        // Un contrato que no promete nada: el programa hace lo mismo.
        for (m, g) in self.gaps.iter().rev() { contracts::fill(&mut out, self.modules[*m].file, std::slice::from_ref(g)); }
        out
    }
}

/// Lo que hay que escribir en cada archivo.
#[derive(Default)]
pub struct Plan { /** Ruta, texto que había, texto nuevo y en cuántos sitios cambia. */ pub files: Vec<(PathBuf, String, String, usize)>, /** Qué lo impide. */ pub blocked: Vec<String> }

struct Old { program: Program, edits: Edits, /** Nombre, texto, ruta y si se puede tocar. */ files: Vec<(String, String, PathBuf, bool)>, /** El programa ya tiene un tipo `List`. */ taken: Option<String> }

fn read_old(root: &str, given: &BTreeSet<PathBuf>) -> Result<Old, Box<check::Rejected>> {
    let fail = |e: std::io::Error| Box::new((vec![(root.to_owned(), String::new())], vec![*Diag::new(0, 0, 0, "NX-E1321", format!("no puedo leerlo: {e}"))]));
    let src = std::fs::read_to_string(root).map_err(fail)?;
    let mut c = Checker::new();
    (c.old, c.notes) = (Some(Default::default()), Some(Default::default()));
    let r = c.run(root, &src, check::Want::Check);
    let good = r.is_ok() && c.errors.is_empty();
    let mut old = Old { program: Program { types: vec![], funcs: vec![], main: 0, report: 0, foreign: vec![], links: vec![], files: vec![], threads: false, names: vec![], upgrades: vec![] }, edits: Edits::new(), files: vec![], taken: None };
    if good {
        old.edits = c.old_places();
        old.files = c.files.iter().enumerate().map(|(i, (name, text))| {
            let of = c.modules.iter().position(|m| m.file == i as u32);
            let path = rename::whole(name);
            let ours = of.is_some_and(|m| !c.from_library(m) && (c.package(m) == check::ROOT || given.contains(&path)));
            (name.clone(), text.clone(), path, ours)
        }).collect();
        old.taken = (0..c.modules.len()).filter(|m| !c.from_library(*m)).find_map(|m| match c.item(m, "List") { Some((Item::Adt(_) | Item::Alias(_) | Item::Module(_), _)) => Some(c.files[c.modules[m].file as usize].0.clone()), _ => None });
    }
    old.program = c.program(r).map_err(Box::new)?;
    Ok(old)
}

/// Los textos nuevos de un programa, o por qué no se puede.
fn update(root: &str, old: &Old) -> Result<Vec<(PathBuf, String, String, usize)>, String> {
    let (mut out, mut open) = (vec![], HashMap::new());
    for (i, (name, text, path, ours)) in old.files.iter().enumerate() {
        let edits: Vec<_> = old.edits.range((i as u32, 0)..=(i as u32, u32::MAX)).collect();
        if edits.is_empty() { continue; }
        if !ours { return Err(format!("{name} es de otro paquete y también es de antes: da su carpeta en la misma orden, o ponlo al día antes")); }
        let new = contracts::apply(text, edits.iter().map(|(k, e)| (k.1, *e)));
        open.insert(PathBuf::from(name), new.clone());
        out.push((path.clone(), text.clone(), new, edits.len()));
    }
    if out.is_empty() { return Ok(out); }
    let src = open.get(&PathBuf::from(root)).cloned().unwrap_or_else(|| old.files[old.files.iter().position(|f| f.0 == root).unwrap()].1.clone());
    let taken = |why: String| match &old.taken { Some(f) => format!("en {f} ya hay un `List`, y taparía a la lista del lenguaje: ponle otro nombre antes"), None => why };
    match check::compile_noted(root, &src, false, Rc::new(open), |_| ()) {
        Err((files, errors)) => { let d = &errors[0]; let (name, text) = &files[d.file as usize]; Err(taken(format!("{}, en {name}:{}", d.msg, diag::position(text, d.start).0))) }
        Ok((new, ())) if !rename::same(&old.program, &new) => Err(taken("cambiaría lo que hace el programa".into())),
        Ok(_) => Ok(out),
    }
}

/// Pone al día los programas que forman `files`. Si uno no se puede, no se escribe ninguno: comparten módulos.
pub fn plan(files: &[PathBuf]) -> Result<Plan, Vec<Trouble>> {
    let given: BTreeSet<PathBuf> = files.iter().map(|f| rename::whole(&f.to_string_lossy())).collect();
    let inner: BTreeSet<PathBuf> = given.iter().flat_map(|f| rename::declares(f).into_iter().map(|n| rename::child(f, &n)).collect::<Vec<_>>()).collect();
    let (mut plan, mut bad) = (Plan::default(), vec![]);
    for f in files {
        let path = rename::whole(&f.to_string_lossy());
        if inner.contains(&path) { continue; }
        if let Some(of) = rename::parents(&path).into_iter().next() { bad.push(Trouble::Part { module: path, of }); continue; }
        let root = f.to_string_lossy().into_owned();
        match read_old(&root, &given) {
            Err(e) => bad.push(Trouble::Errors(e)),
            Ok(old) => match update(&root, &old) {
                Err(why) => plan.blocked.push(format!("{root}: {why}")),
                // El mismo módulo en dos programas cambia igual en los dos.
                Ok(new) => for x in new { if !plan.files.iter().any(|y| y.0 == x.0) { plan.files.push(x); } },
            },
        }
    }
    if bad.is_empty() { Ok(plan) } else { Err(bad) }
}
