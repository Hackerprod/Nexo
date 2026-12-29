//! Generador nativo: IR -> un único `.c` autocontenido.
//!
//! El intérprete es la referencia de comportamiento. Cada función de Nexo es una función
//! de C, cada local una variable y cada instrucción unas pocas sentencias; optimizar es
//! trabajo del compilador de C. Mover un valor vacía su origen, así que soltarlo después
//! no hace nada y no hacen falta banderas.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt::Write;

use crate::cost::Mark;
use crate::interp::short_name;
use crate::ir::*;

mod fast;
mod foreign;
mod alive;
pub mod hot;
mod lent;
mod texts;
mod python;
mod raw;
pub mod units;

const CORE: &str = concat!(include_str!("../rt/nx_core.h"), include_str!("../rt/nx_raw.h"));
const STD: &str = concat!(include_str!("../rt/nx_std.h"), include_str!("../rt/nx_task.h"), include_str!("../rt/nx_tls.h"), include_str!("../rt/nx_net.h"), include_str!("../rt/nx_process.h"), include_str!("../rt/nx_vm.h"));

/// De `nx_vm.h`: lo que solo está si alguien lo pide.
const ALL: &[&str] = &["nx_app_interrupt", "nx_drop_RawProcess", "nx_drop_RawSocket", "nx_net_identity", "nx_net_secure", "nx_net_watch", "nx_process_own", "nx_task_new", "nx_task_send"];

/// Código C completo del programa.
pub fn generate(program: &Program) -> String { write(program, Start::Main, true, &[], None) }

/// Lo mismo, para un ejecutable que se puede cambiar en marcha. `id`: con qué nombre se encuentra lo que hace falta para eso.
pub fn generate_hot(program: &Program, id: &str) -> String { write(program, Start::Main, true, &[], Some(id)) }

/// Código C de un módulo de Python.
pub fn generate_python(program: &Program, module: &crate::python::Module) -> String { write(program, Start::Python(module), true, &[], None) }

/// Lo mismo, y al ejecutarse comprueba en cada instrucción lo que `cost.rs` dice de ella: si una
/// no cumple, el programa acaba con código 99.
pub fn generate_audited(program: &Program, marks: &[Vec<Mark>]) -> String { write(program, Start::Main, true, marks, None) }

/// Un ejecutable con varias entradas: la variable `NEXO_TEST` dice cuál. Sin `online` no abre conexiones.
pub fn generate_tests(program: &Program, entries: &[F], online: bool) -> String { write(program, Start::Tests(entries), online, &[], None) }

/// Por dónde se entra en el código generado.
enum Start<'a> { Main, Tests(&'a [F]), Python(&'a crate::python::Module) }

/// Una función de C: su nombre, cómo se declara y lo que va detrás de la declaración.
/// Una función corta, que conviene meter en quien la llama: con las comprobaciones de cada suma, el compilador de C la ve más grande de lo que es.
fn small(i: F, f: &Func) -> bool { f.code.len() <= SMALL && f.generator.is_none() && !f.code.iter().any(|x| matches!(x, Inst::Call(_, g, _) if *g == i)) }
const SMALL: usize = 40;

struct Function { name: String, signature: String, body: String }

/// Todo lo que sale de un programa, por trozos.
struct Pieces {
    files: String,
    /// `typedef` de cada tipo, con los nombres que declara, y dónde está su definición en `type_list`.
    forwards: Vec<(Vec<String>, String)>,
    types: HashMap<String, usize>,
    type_list: Vec<String>,
    /// Lo que se comprueba de los tipos al compilar el C.
    checks: String,
    strings: Vec<(String, String)>,
    /// Lo de las librerías de C: cada nombre y su declaración.
    foreign: Vec<(String, String)>,
    helpers: Vec<Function>,
    funcs: Vec<Function>,
    /// Funciones de `nx_std.h` que se usan.
    externs: BTreeSet<String>,
    entry: String,
}

impl Pieces {
    /// Si el programa reparte tareas entre hilos, la biblioteca se prepara para ellos; y si es el intérprete, para pararlos (rt/nx_vm.h).
    fn threads(&self) -> &'static str { if self.externs.contains("nx_spot_hold") { "#define NX_THREADS\n#define NX_VM\n" } else if self.externs.contains("nx_task_send") { "#define NX_THREADS\n" } else { "" } }
    fn define(&mut self, name: String, text: String) { self.types.insert(name, self.type_list.len()); self.type_list.push(text); }
}

fn pieces<'p>(program: &'p Program, start: Start, marks: &'p [Vec<Mark>], quick: bool, hot: Option<std::sync::Arc<hot::Plan>>) -> Pieces {
    let mut g = Gen::new(program);
    g.quick = quick;
    g.marks = marks;
    g.hot = hot;
    let funcs = g.functions();
    let entry = match start {
        Start::Main => g.entry(program.main),
        Start::Python(m) => g.python(m),
        Start::Tests(list) => {
            let cases: String = list.iter().enumerate().map(|(i, f)| format!("case {i}:{{{}}}", g.entry(*f))).collect();
            format!("const char* n=getenv(\"NEXO_TEST\");switch(n?atoi(n):-1){{{cases}}}return 2;")
        }
    };
    g.finish(funcs, entry)
}

fn write(program: &Program, start: Start, online: bool, marks: &[Vec<Mark>], hot: Option<&str>) -> String {
    let _t = crate::times::part("escribir C");
    let python = if let Start::Python(m) = start { Some(m) } else { None };
    let plan = hot.map(|_| std::sync::Arc::new(hot::Plan::new(program)));
    let p = pieces(program, start, marks, std::env::var("NEXO_BUCLES").as_deref() != Ok("0"), plan.clone());
    // Con `-O2`, gcc solo hace de varios en varios los bucles donde sabe cuántas vueltas hay; clang y Visual C++ los hacen siempre.
    let mut out = String::from("#if defined(__GNUC__)&&!defined(__clang__)&&defined(__OPTIMIZE__)\n#pragma GCC optimize(\"tree-vectorize\",\"vect-cost-model=dynamic\")\n#endif\n") + &p.files;
    if hot.is_some() { out = out.replacen("nx_files[]", "nx_files0[]", 1) + hot::BEFORE + "static const char* const* nx_files=nx_files0;\n"; }
    if let Ok(n) = std::env::var("NEXO_BUCLES") && n != "0" && n.parse::<u8>().is_ok() { let _ = writeln!(out, "#define NX_TURNS {n}\n#define NX_FEW(n) 1"); }
    if !marks.is_empty() { out.push_str("#define NX_AUDIT\n"); }
    out.push_str(p.threads());
    if let Some(m) = python { let _ = writeln!(out, "#define NX_PYTHON\n#define NX_PY_NAME \"{}\"", m.name); }
    out.push_str(CORE);
    if python.is_some() { out.push_str(python::RUNTIME); }
    out.push_str("static NX_LOCAL nx_u64 nx_caller;\n");
    if let Some(plan) = &plan { out += &hot::slots(program, plan, "static "); }
    for name in &p.externs { let _ = writeln!(out, "#define NX_USE_{}", name.trim_start_matches("nx_")); }
    if !online { out.push_str("#define NX_OFFLINE\n"); }
    for (_, f) in &p.forwards { out.push_str(f); }
    for t in &p.type_list { out.push_str(t); }
    out.push_str(&p.checks);
    out.push_str(STD);
    let small: Vec<bool> = program.funcs.iter().enumerate().map(|(i, f)| small(i as F, f)).collect();
    // Las funciones del programa van primero, en su orden.
    let word = |i: usize| if small.get(i) == Some(&true) { "static inline" } else { "static" };
    for f in &p.helpers { let _ = writeln!(out, "static {};", f.signature); }
    for (i, f) in p.funcs.iter().enumerate() { let _ = writeln!(out, "{} {};", word(i), f.signature); }
    for (_, f) in p.foreign.iter().chain(&p.strings) { out.push_str(f); }
    for f in &p.helpers { let _ = write!(out, "static {}{}", f.signature, f.body); }
    for (i, f) in p.funcs.iter().enumerate() { let _ = write!(out, "{} {}{}", word(i), f.signature, f.body); }
    if let (Some(plan), Some(id)) = (&plan, hot) { out += &hot::table(program, plan, id, "static "); out += &hot::host(program, &p.externs); }
    if python.is_some() { out.push_str(&p.entry); } else { let _ = writeln!(out, "static int nx_program(void){{{}{}}}", if hot.is_some() { hot::START } else { "" }, p.entry); }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Helper { Copy, Drop, Eq, Cmp, Hash, Format }

/// Los huecos para los marcos de las funciones `async` que se quedan en quien las llama.
fn cells(f: &Func) -> String {
    let mut all: std::collections::BTreeMap<u32, BTreeSet<F>> = Default::default();
    for i in &f.code { if let Inst::MakeFuture(_, g, _, Some(k)) = i { all.entry(*k).or_default().insert(*g); } }
    all.iter().map(|(k, gs)| format!("union{{{}}}u{k};", gs.iter().map(|g| format!("G{g} g{g};")).collect::<String>())).collect()
}

/// Instrucciones a las que se puede llegar. El resto no se traduce: tras un
/// `return` puede quedar código cuyos tipos ya no significan nada.
fn live(code: &[Inst]) -> Vec<bool> {
    let (mut live, mut todo) = (vec![false; code.len()], vec![0]);
    while let Some(mut i) = todo.pop() {
        while i < code.len() && !std::mem::replace(&mut live[i], true) {
            match code[i] {
                Inst::Jump(to) => i = to as usize,
                Inst::Br(_, yes, no) => { todo.push(no as usize); i = yes as usize; }
                Inst::Ret(_) | Inst::Fault(_) => break,
                _ => i += 1,
            }
        }
    }
    live
}

/// Los locales que hay que dejar vacíos al entrar en la función. A los demás se les da un valor antes de mirarlos, se
/// llegue por donde se llegue: de su primera a su última mención no entra ningún salto de fuera. Vaciarlos por si acaso
/// multiplicaba lo que tarda el compilador de C en una función larga.
fn unset(f: &Func, live: &[bool]) -> Vec<bool> {
    let n = f.code.len();
    let mut span: Vec<Option<(usize, usize, bool)>> = vec![None; f.locals.len()];
    // Desde dónde se salta a cada instrucción: lo más atrás y lo más adelante.
    let mut from = vec![(u32::MAX, 0u32); n + 1];
    for (i, ins) in f.code.iter().enumerate().filter(|(i, _)| live[*i]) {
        let mut seen = |l: L, set: bool| { let s = &mut span[l as usize]; match s { Some(s) => s.1 = i, None => *s = Some((i, i, set)) } };
        ins.places(&mut |p, _| seen(p.base, matches!(ins, Inst::Store(q, _) if q.proj.is_empty() && std::ptr::eq(p, q))));
        if let Inst::Drop(p) = ins { seen(p.base, false); for s in &p.proj { if let Proj::Index(Opnd::Local(l)) | Proj::At(Opnd::Local(l)) = s { seen(*l, false); } } }
        if let Some(l) = ins.dst() { seen(l, true); }
        let mut jump = |to: u32| { let t = &mut from[to as usize]; *t = (t.0.min(i as u32), t.1.max(i as u32)); };
        match ins { Inst::Jump(to) => jump(*to), Inst::Br(_, yes, no) => { jump(*yes); jump(*no); } _ => {} }
    }
    // `table[k][i]`: lo mismo para las 2^k instrucciones que empiezan en `i`.
    let mut table = vec![from];
    while 2 << (table.len() - 1) <= n + 1 {
        let (last, half) = (table.last().unwrap(), 1 << (table.len() - 1));
        table.push((0..last.len() - half).map(|i| (last[i].0.min(last[i + half].0), last[i].1.max(last[i + half].1))).collect());
    }
    let entries = |a: usize, b: usize| { let k = (b - a).ilog2() as usize; let (x, y) = (table[k][a], table[k][b - (1 << k)]); (x.0.min(y.0), x.1.max(y.1)) };
    span.into_iter().map(|s| {
        let Some((first, mut last, set)) = s else { return false };
        while set && last > first {
            let (low, high) = entries(first + 1, last + 1);
            if (low as usize) < first { return true; }
            if high as usize <= last { break; }
            last = high as usize;
        }
        !set
    }).collect()
}

/// Las sumas y restas que solo buscan un índice, con la instrucción que lo usa. Se comprueba una vez, junto con el
/// límite de la lista: comprobar además la suma a cada vuelta impide al compilador de C recorrer la lista deprisa.
/// Entre las dos no hay más que cuentas y lecturas: si alguna falla, antes se mira si ya había fallado la suma.
fn postponed(p: &Program, f: &Func, targets: &[u32]) -> Vec<Option<usize>> {
    let int = |l: L| !f.locals[l as usize].is_ref && matches!(p.types[f.locals[l as usize].ty as usize], TyDef::Int(IntKind::I64));
    let mut out = vec![None; f.code.len()];
    for (i, ins) in f.code.iter().enumerate() {
        let Inst::Bin(d, Bin::Add | Bin::Sub, a, b, _) = ins else { continue };
        let fixed = |o: &Opnd| match o { Opnd::Local(l) => l != d && int(*l), Opnd::Const(_) => true };
        if !int(*d) || !fixed(a) || !fixed(b) { continue; }
        for (j, next) in f.code.iter().enumerate().skip(i + 1).take(24) {
            if targets[j] > 0 { break; }
            let place = match next { Inst::Copy(_, p) | Inst::Take(_, p) | Inst::Store(p, _) | Inst::Ref(_, p) | Inst::Peek(_, p) => Some(p), _ => None };
            if place.is_some_and(|p| p.proj.iter().any(|s| matches!(s, Proj::At(_)))) { break; }
            if place.is_some_and(|p| p.proj.contains(&Proj::Index(Opnd::Local(*d)))) { out[i] = Some(j); break; }
            let scalar = |l: L| !f.locals[l as usize].is_ref && !p.needs_drop(f.locals[l as usize].ty);
            let to = match next {
                Inst::Const(l, _) | Inst::Copy(l, _) if scalar(*l) => *l,
                Inst::Bin(l, op, ..) if scalar(*l) && !matches!(op, Bin::Div | Bin::Rem) => *l,
                _ => break,
            };
            if to == *d || [a, b].contains(&&Opnd::Local(to)) { break; }
        }
    }
    out
}

/// `if c then a else b` con dos valores que ya están: se escribe `c ? a : b`, y así el compilador de C no hace dos caminos
/// donde no hay forma de acertar cuál. Da el destino, la condición, los dos valores y dónde sigue.
fn choice<'f>(p: &Program, f: &'f Func, live: &[bool], incoming: &[u32], i: usize) -> Option<(L, &'f Opnd, Opnd, Opnd, usize)> {
    let Inst::Br(c, yes, no) = &f.code[i] else { return None };
    let (yes, no) = (*yes as usize, *no as usize);
    let ready = |l: L| !f.locals[l as usize].is_ref && !p.needs_drop(f.locals[l as usize].ty) && matches!(p.types[f.locals[l as usize].ty as usize], TyDef::Int(_) | TyDef::Bool | TyDef::F32 | TyDef::F64);
    let set = |k: usize| match f.code.get(k)? {
        Inst::Const(d, v) if ready(*d) => Some((*d, Opnd::Const(v.clone()))),
        Inst::Copy(d, x) if x.proj.is_empty() && ready(*d) && ready(x.base) => Some((*d, Opnd::Local(x.base))),
        Inst::Store(d, x) if d.proj.is_empty() && ready(d.base) && matches!(x, Opnd::Const(_)) | matches!(x, Opnd::Local(l) if ready(*l)) => Some((d.base, x.clone())),
        _ => None,
    };
    let ((d, a), (e, b)) = (set(yes)?, set(no)?);
    let Some(Inst::Jump(end)) = f.code.get(yes + 1) else { return None };
    let end = *end as usize;
    // Entre el segundo y el final solo puede quedar código al que no se llega; y nadie más entra en medio.
    if yes != i + 1 || no != yes + 2 || d != e || end <= no || !(no + 1..end).all(|k| !live[k] || matches!(f.code[k], Inst::Jump(t) if t as usize == end)) { return None; }
    if incoming[yes..end].iter().sum::<u32>() != 2 { return None; }
    Some((d, c, a, b, end))
}

/// Los locales donde `Gather` monta un struct, y `Wrap` un enum: cada uno necesita su sitio.
fn gathered(f: &Func) -> BTreeSet<L> { f.code.iter().filter_map(|i| if let Inst::Gather(l, _) | Inst::Wrap(l, ..) = i { Some(*l) } else { None }).collect() }

struct Gen<'p> {
    p: &'p Program,
    /// Nombre en C de cada tipo.
    names: Vec<String>,
    wanted: HashSet<(Helper, T)>,
    pending: Vec<(Helper, T)>,
    externs: BTreeSet<String>,
    strings: Vec<(String, String)>,
    string_ids: HashMap<String, usize>,
    /// Las listas constantes ya escritas.
    tables: HashSet<F>,
    lines: Vec<Vec<usize>>,
    /// Los archivos de la biblioteca, y dónde está quien llamó a la función que se escribe, si es de ella.
    library: Vec<bool>,
    from: &'static str,
    /// Sentencias de la función en curso, y si sus locales viven en un marco.
    o: String,
    func: F,
    framed: bool,
    /// Las sumas que se comprueban al usar su índice (`postponed`), y las que esperan: el local, cuándo ha podido
    /// salirse sin que lo note el límite de la lista, y la comprobación.
    postponed: Vec<Option<usize>>,
    /// Listas que solo apuntan a los elementos de otra (`lent.rs`).
    lent: HashSet<L>,
    /// Lecturas de una letra que se sabe que caen dentro (`texts::sure`).
    sure: HashSet<usize>,
    /// Locales que no se escriben: donde se usan se pone de dónde salen (`lent::onward`).
    onward: HashMap<L, &'p Place>,
    /// Los textos que no cambian (`texts.rs`): en cada función, y los de la que se escribe.
    steady: Vec<Vec<bool>>,
    texts: BTreeSet<L>,
    /// Si los bucles que cuentan llevan delante su copia rápida (`fast.rs`), y la que se escribe ahora: sus listas a mano y sus etiquetas.
    quick: bool,
    near: Vec<(fast::Place2, String)>,
    copied: Option<fast::Copied>,
    /// Los bucles de pocas vueltas de la función (`fast::few`).
    few: BTreeMap<usize, usize>,
    waiting: Vec<(L, String, String)>,
    marks: &'p [Vec<Mark>],
    /// Dónde se mira si hay código nuevo (`hot.rs`), y las funciones que siguen con locales de otra.
    hot: Option<std::sync::Arc<hot::Plan>>,
    copies: Option<&'p hot::Copies>,
    /// A qué locales puede apuntar cada uno de la función en curso, si ha hecho falta.
    roots: Option<Vec<BTreeSet<L>>>,
}

fn mangle(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if c.is_alphanumeric() {
            let _ = write!(out, "u{:x}", c as u32);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// Literal de C con cualquier contenido, solo en ASCII.
fn c_string(text: &str) -> String {
    let mut out = String::from("\"");
    for b in text.bytes() {
        match b {
            b'"' | b'\\' | b'?' => { out.push('\\'); out.push(b as char) }
            0x20..0x7f => out.push(b as char),
            _ => { let _ = write!(out, "\\{b:03o}"); }
        }
    }
    out.push('"');
    out
}

/// Un `nx_str` constante. Si es corto, ya dentro del propio valor: así compararlo con otro corto son tres números.
fn literal(text: &str) -> String {
    if text.len() > 23 { return format!("{{{},{},0}}", c_string(text), text.len()); }
    let mut all = [0u8; 24];
    all[..text.len()].copy_from_slice(text.as_bytes());
    all[23] = 128 | text.len() as u8;
    let word = |i: usize| u64::from_le_bytes(all[i * 8..i * 8 + 8].try_into().unwrap());
    format!("{{(const char*)UINT64_C({}),(nx_i64)UINT64_C({}),(nx_strbuf*)UINT64_C({})}}", word(0), word(1), word(2))
}

fn int_c(k: IntKind) -> &'static str {
    match k {
        IntKind::I8 => "int8_t", IntKind::I16 => "int16_t", IntKind::I32 => "int32_t", IntKind::I64 => "nx_i64",
        IntKind::U8 => "uint8_t", IntKind::U16 => "uint16_t", IntKind::U32 => "uint32_t", IntKind::U64 => "nx_u64",
    }
}

fn int_literal(k: IntKind, v: i128) -> String {
    match k {
        IntKind::I64 if v == i64::MIN as i128 => "INT64_MIN".into(),
        IntKind::I64 => format!("INT64_C({v})"),
        IntKind::U64 => format!("UINT64_C({v})"),
        IntKind::U32 => format!("{v}u"),
        IntKind::I32 if v == i32::MIN as i128 => "INT32_MIN".into(),
        _ => format!("({}){v}", int_c(k)),
    }
}

/// Un operando ya escrito y, si se movió, el local que hay que vaciar después.
struct Val { text: String, moved: Option<L> }

impl<'p> Gen<'p> {
    fn new(p: &'p Program) -> Self {
        let mut g = Self {
            p, names: vec![], wanted: HashSet::new(), pending: vec![], externs: BTreeSet::new(),
            strings: vec![], string_ids: HashMap::new(), tables: HashSet::new(), lines: vec![], library: crate::stdlib::library(p), from: "nx_caller",
            o: String::new(), func: 0, framed: false, postponed: vec![], lent: HashSet::new(), onward: HashMap::new(), sure: HashSet::new(), steady: vec![], texts: BTreeSet::new(), few: BTreeMap::new(), quick: false, near: vec![], copied: None, waiting: vec![], marks: &[], hot: None, copies: None, roots: None,
        };
        let mut used = HashSet::new();
        for t in 0..p.types.len() {
            let name = match &p.types[t] {
                TyDef::Unit => "nx_unit".into(),
                TyDef::Bool => "nx_bool".into(),
                TyDef::Int(k) => int_c(*k).into(),
                TyDef::F32 => "float".into(),
                TyDef::F64 => "double".into(),
                TyDef::String => "nx_str".into(),
                TyDef::Resource(_) => "nx_res".into(),
                TyDef::Handle { .. } => "nx_ptr".into(),
                TyDef::Region => "nx_region".into(),
                // Con nombre fijo en nx_core.h porque los usa la biblioteca.
                TyDef::List(e) if p.types[*e as usize] == TyDef::String => "nx_strs".into(),
                TyDef::List(e) if p.types[*e as usize] == TyDef::Int(IntKind::I64) => "nx_i64s".into(),
                TyDef::List(e) if p.types[*e as usize] == TyDef::Int(IntKind::U8) => "nx_u8s".into(),
                TyDef::Slice(e) if p.types[*e as usize] == TyDef::Int(IntKind::U8) => "nx_part".into(),
                TyDef::Gen { func, .. } => format!("G{func}*"),
                TyDef::Shared(_) => format!("P{t}"),
                TyDef::Future(_) => "nx_future*".into(),
                TyDef::Common(e) | TyDef::Held(e) => format!("Q{e}"),
                _ => {
                    let base = format!("nx_t_{}", mangle(&g.text(t as T)));
                    if used.insert(base.clone()) { base } else { format!("{base}_{t}") }
                }
            };
            g.names.push(name);
        }
        for (_, text) in &p.files {
            g.lines.push(std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect());
        }
        g
    }

    fn text(&self, t: T) -> String {
        match &self.p.types[t as usize] {
            TyDef::Unit => "Unit".into(),
            TyDef::Bool => "Bool".into(),
            TyDef::Int(k) => k.name().into(),
            TyDef::F32 => "F32".into(),
            TyDef::F64 => "F64".into(),
            TyDef::String => "String".into(),
            TyDef::List(e) => format!("List<{}>", self.text(*e)),
            TyDef::Slice(e) => format!("Slice<{}>", self.text(*e)),
            TyDef::Array(e, n) => format!("Array<{}, length: {n}>", self.text(*e)),
            TyDef::Struct { name, .. } | TyDef::Enum { name, .. } => name.clone(),
            TyDef::Closure { func, .. } => format!("Closure{func}"),
            TyDef::Gen { func, .. } => format!("Gen{func}"),
            TyDef::Resource(name) | TyDef::Handle { name, .. } => name.clone(),
            TyDef::Region => "Region".into(),
            TyDef::Regional(a) => format!("Region{}", self.text(*a)),
            TyDef::Raw(e) => format!("RawAllocation<{}>", self.text(*e)),
            TyDef::Shared(e) => format!("Shared<{}>", self.text(*e)),
            TyDef::Future(e) => format!("Future<{}>", self.text(*e)),
            TyDef::Common(e) => format!("Mutex<{}>", self.text(*e)),
            TyDef::Held(e) => format!("Held<{}>", self.text(*e)),
        }
    }
    fn def(&self, t: T) -> &'p TyDef { &self.p.types[t as usize] }
    fn c(&self, t: T) -> &str { &self.names[t as usize] }
    fn droppable(&self, t: T) -> bool { self.p.needs_drop(t) }

    /// Si es de la biblioteca: lo que falla ahí se señala en quien la llama.
    fn inside(&self, loc: Loc) -> bool { self.library.get(loc.file as usize) == Some(&true) }
    /// Posición empaquetada: archivo, línea y columna.
    fn at(&self, loc: Loc) -> String {
        if self.inside(loc) { return self.from.into(); }
        let file = loc.file as usize;
        let (Some(lines), Some((_, text))) = (self.lines.get(file), self.p.files.get(file)) else {
            return "0".into();
        };
        let start = (loc.start as usize).min(text.len());
        let line = lines.partition_point(|&at| at <= start);
        let column = text.get(lines[line - 1]..start).map_or(0, |s| s.chars().count()) + 1;
        format!("UINT64_C({})", (file as u64) << 48 | (line as u64 & 0xFFF_FFFF) << 20 | (column as u64).min(0xF_FFFF))
    }

    fn string(&mut self, text: &str) -> String {
        if text.is_empty() { return "nx_str_lit(\"\")".into(); }
        let next = self.string_ids.len();
        let id = *self.string_ids.entry(text.to_owned()).or_insert(next);
        if id == next {
            // MSVC limita la longitud de los literales; los largos van byte a byte.
            if text.len() > 8000 {
                let bytes: Vec<_> = text.bytes().map(|b| (b as i8).to_string()).collect();
                self.strings.push((format!("s{id}"), format!("static const char d{id}[]={{{}}};\nstatic const nx_str s{id}={{d{id},{},0}};\n", bytes.join(","), text.len())));
            } else {
                self.strings.push((format!("s{id}"), format!("static const nx_str s{id}={};\n", literal(text))));
            }
        }
        format!("s{id}")
    }

    /// La lista de una constante, en los datos del ejecutable.
    /// El valor de una constante, en los datos del ejecutable: su código, que solo monta valores, escrito como un inicializador.
    fn table(&mut self, g: F) -> String {
        let name = format!("sk{g}");
        if self.tables.insert(g) {
            let f = &self.p.funcs[g as usize];
            let mut made = vec![Vec::new(); f.locals.len()];
            for i in &f.code {
                let (l, ops, tys): (_, _, Vec<T>) = match i {
                    Inst::MakeList(l, ops) => (*l, ops.as_slice(), vec![self.element(f.locals[*l as usize].ty); ops.len()]),
                    Inst::Push(p, o) => (p.base, std::slice::from_ref(o), vec![self.element(f.locals[p.base as usize].ty)]),
                    Inst::MakeStruct(l, ops) => (*l, ops.as_slice(), match self.def(f.locals[*l as usize].ty) {
                        TyDef::Struct { fields, .. } => fields.iter().map(|f| f.1).collect(),
                        TyDef::Array(e, _) => vec![*e; ops.len()],
                        _ => unreachable!("constante sin calcular"),
                    }),
                    Inst::MakeEnum(l, v, ops) => {
                        let TyDef::Enum { variants, .. } = self.def(f.locals[*l as usize].ty) else { unreachable!("constante sin calcular") };
                        (*l, ops.as_slice(), variants[*v as usize].1.clone())
                    }
                    Inst::Ret(o) => {
                        let value = self.still(f, &made, o, f.ret);
                        self.strings.push((name.clone(), format!("static const {} {name}={value};\n", self.c(f.ret))));
                        break;
                    }
                    _ => unreachable!("constante sin calcular"),
                };
                let parts: Vec<String> = ops.iter().zip(tys).map(|(o, t)| self.still(f, &made, o, t)).collect();
                match i {
                    Inst::Push(..) => made[l as usize].extend(parts),
                    Inst::MakeEnum(_, v, _) if parts.is_empty() => made[l as usize] = vec![format!(".tag={v}")],
                    Inst::MakeEnum(_, v, _) => made[l as usize] = vec![format!(".tag={v},.u.v{v}={{{}}}", parts.join(","))],
                    _ => made[l as usize] = parts,
                }
            }
        }
        name
    }
    fn element(&self, t: T) -> T { if let TyDef::List(e) = self.def(t) { *e } else { unreachable!("constante sin calcular") } }
    /// Un operando de una constante, como inicializador.
    fn still(&mut self, f: &Func, made: &[Vec<String>], o: &Opnd, t: T) -> String {
        let parts = match o {
            Opnd::Const(Const::Str(s)) => return literal(s),
            Opnd::Const(c) => return self.constant(c, t),
            Opnd::Local(l) => &made[*l as usize],
        };
        let (n, all) = (parts.len(), if parts.is_empty() { "0".into() } else { parts.join(",") });
        match self.def(f.locals[if let Opnd::Local(l) = o { *l as usize } else { 0 }].ty) {
            TyDef::List(_) if n == 0 => "{0,0,0}".into(),
            TyDef::List(e) => { let item = self.c(*e); format!("{{({item}*)(const {item}[]){{{all}}},{n},{n}}}") }
            TyDef::Array(..) if n > 0 => format!("{{{{{all}}}}}"),
            _ => format!("{{{all}}}"),
        }
    }

    // ---- Operaciones por tipo ----

    fn helper(&mut self, h: Helper, t: T) -> String {
        if self.wanted.insert((h, t)) { self.pending.push((h, t)); }
        let kind = match h {
            Helper::Copy => "copy", Helper::Drop => "drop", Helper::Eq => "eq",
            Helper::Cmp => "cmp", Helper::Hash => "hash", Helper::Format => "fmt",
        };
        format!("nx_{kind}_{t}")
    }
    /// Expresión: copia propia del valor en `at` (un lugar).
    fn copy(&mut self, t: T, at: &str) -> String {
        if !self.droppable(t) { return at.into(); }
        if matches!(self.def(t), TyDef::String) { return format!("nx_str_copy(&{at})"); }
        format!("{}(&{at})", self.helper(Helper::Copy, t))
    }
    fn drop(&mut self, t: T, at: &str) -> String {
        if !self.droppable(t) { return String::new(); }
        if matches!(self.def(t), TyDef::String) { return format!("nx_str_drop(&{at});"); }
        format!("{}(&{at});", self.helper(Helper::Drop, t))
    }
    /// Deja el lugar de forma que soltarlo no haga nada.
    fn clear(&self, t: T, at: &str) -> String {
        if !self.droppable(t) { return String::new(); }
        match self.def(t) {
            TyDef::String => format!("{at}.b=0;"),
            TyDef::List(_) | TyDef::Raw(_) => format!("{at}.p=0;{at}.n={at}.c=0;"),
            TyDef::Array(..) => format!("memset(&{at},0,sizeof({at}));"),
            TyDef::Regional(_) => format!("{at}.f0.p=0;{at}.f0.n={at}.f0.c=0;"),
            TyDef::Struct { fields, close, .. } => fields.iter().enumerate()
                .map(|(i, (_, t))| self.clear(*t, &format!("{at}.f{i}"))).collect::<String>() + &if *close { format!("{at}.vivo=0;") } else { String::new() },
            TyDef::Enum { close, .. } => format!("{at}.tag=NX_VACIO;") + &if *close { format!("{at}.vivo=0;") } else { String::new() },
            TyDef::Closure { caps, .. } => caps.iter().enumerate().filter(|(_, c)| c.1 == CapMode::Own)
                .map(|(i, c)| self.clear(c.2, &format!("{at}.c{i}"))).collect(),
            TyDef::Resource(_) => format!("{at}.id=0;"),
            _ => format!("{at}=0;"),
        }
    }
    fn eq(&mut self, t: T, a: &str, b: &str) -> String {
        match self.def(t) {
            TyDef::Unit => "1".into(),
            TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64 | TyDef::Gen { .. } | TyDef::Handle { .. } => format!("({a}=={b})"),
            TyDef::Resource(_) => format!("({a}.id=={b}.id)"),
            TyDef::String => format!("nx_str_eq(&{a},&{b})"),
            _ => format!("{}(&{a},&{b})", self.helper(Helper::Eq, t)),
        }
    }
    fn cmp(&mut self, t: T, a: &str, b: &str) -> String {
        match self.def(t) {
            TyDef::Unit => "0".into(),
            TyDef::String => format!("nx_str_cmp(&{a},&{b})"),
            TyDef::List(_) | TyDef::Slice(_) | TyDef::Array(..) | TyDef::Shared(_) | TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Closure { .. } => {
                format!("{}(&{a},&{b})", self.helper(Helper::Cmp, t))
            }
            _ => format!("({a}<{b}?-1:{a}>{b})"),
        }
    }
    fn hash(&mut self, t: T, at: &str) -> String {
        match self.def(t) {
            TyDef::Unit => String::new(),
            TyDef::Int(k) if k.signed() => format!("h=nx_hash_u64(h,(nx_u64)(nx_i64){at});"),
            TyDef::Bool | TyDef::Int(_) => format!("h=nx_hash_u64(h,(nx_u64){at});"),
            TyDef::F32 | TyDef::F64 => format!("h=nx_hash_f64(h,{at});"),
            TyDef::String => format!("h=nx_hash_str(h,&{at});"),
            _ => format!("h={}(h,&{at});", self.helper(Helper::Hash, t)),
        }
    }
    /// Añade el texto del valor al constructor `b` (un puntero).
    fn format(&mut self, t: T, at: &str, b: &str) -> String {
        match self.def(t) {
            TyDef::Unit => format!("nx_sb_put({b},\"()\",2);"),
            TyDef::Bool => format!("nx_sb_cstr({b},{at}?\"true\":\"false\");"),
            TyDef::Int(IntKind::U64) => format!("nx_sb_u64({b},{at});"),
            TyDef::Int(_) => format!("nx_sb_i64({b},{at});"),
            TyDef::F32 => format!("nx_sb_f32({b},{at});"),
            TyDef::F64 => format!("nx_sb_f64({b},{at});"),
            TyDef::String => format!("nx_sb_put({b},nx_str_p(&{at}),nx_str_n(&{at}));"),
            TyDef::Closure { .. } => format!("nx_sb_cstr({b},\"<closure>\");"),
            TyDef::Gen { .. } => format!("nx_sb_cstr({b},\"<generador>\");"),
            TyDef::Resource(_) | TyDef::Handle { .. } => format!("nx_sb_cstr({b},\"<recurso>\");"),
            _ => format!("{}({b},&{at});", self.helper(Helper::Format, t)),
        }
    }

    fn helper_code(&mut self) -> Vec<Function> {
        let mut out = vec![];
        while let Some((h, t)) = self.pending.pop() {
            let name = self.helper(h, t);
            let c = self.c(t).to_owned();
            let (signature, body) = match h {
                Helper::Copy => (format!("{c} {name}(const {c}* a)"), self.copy_body(t, &c)),
                Helper::Drop => (format!("void {name}({c}* a)"), self.drop_body(t)),
                Helper::Eq => (format!("nx_bool {name}(const {c}* a,const {c}* b)"), self.eq_body(t)),
                Helper::Cmp => (format!("int {name}(const {c}* a,const {c}* b)"), self.cmp_body(t)),
                Helper::Hash => (format!("nx_u64 {name}(nx_u64 h,const {c}* a)"), self.hash_body(t)),
                Helper::Format => (format!("void {name}(nx_sb* b,const {c}* a)"), self.format_body(t)),
            };
            out.push(Function { name, signature, body: format!("{{{body}}}\n") });
        }
        out
    }

    /// `f(índice de variante, índice de payload, tipo, lugar relativo)` por cada payload.
    fn cases(&mut self, variants: &[(String, Vec<T>)], mut f: impl FnMut(&mut Self, usize, usize, T, &str) -> String) -> String {
        let mut out = String::new();
        for (v, (_, payload)) in variants.iter().enumerate() {
            let body: String = payload.iter().enumerate()
                .map(|(i, t)| f(self, v, i, *t, &format!("u.v{v}.f{i}"))).collect();
            if !body.is_empty() { let _ = write!(out, "case {v}:{body}break;"); }
        }
        out
    }
    fn copy_body(&mut self, t: T, c: &str) -> String {
        match self.def(t) {
            TyDef::List(e) => {
                let ec = self.c(*e).to_owned();
                let fill = if self.droppable(*e) {
                    let each = self.copy(*e, "a->p[i]");
                    format!("nx_i64 i;for(i=0;i<a->n;i++)r.p[i]={each};")
                } else {
                    format!("memcpy(r.p,a->p,(size_t)a->n*sizeof({ec}));")
                };
                format!("{c} r;r.p=0;r.n=r.c=a->n;if(a->n){{r.p=({ec}*)nx_alloc(nx_bytes(a->n,sizeof({ec})));{fill}}}return r;")
            }
            TyDef::Array(e, n) => { let each = self.copy(*e, "a->a[i]"); format!("{c} r;nx_i64 i;for(i=0;i<{n};i++)r.a[i]={each};return r;") }
            TyDef::Struct { fields, .. } => {
                let mut body = format!("{c} r=*a;");
                for (i, (_, t)) in fields.iter().enumerate() {
                    if self.droppable(*t) { let v = self.copy(*t, &format!("a->f{i}")); let _ = write!(body, "r.f{i}={v};"); }
                }
                body + "return r;"
            }
            TyDef::Enum { variants, .. } => {
                let cases = self.cases(variants, |g, _, _, t, at| {
                    if g.droppable(t) { format!("r.{at}={};", g.copy(t, &format!("a->{at}"))) } else { String::new() }
                });
                format!("{c} r=*a;switch(a->tag){{{cases}default:break;}}return r;")
            }
            TyDef::Closure { caps, .. } => {
                let mut body = format!("{c} r=*a;");
                for (i, (_, mode, t)) in caps.iter().enumerate() {
                    if *mode == CapMode::Own && self.droppable(*t) { let v = self.copy(*t, &format!("a->c{i}")); let _ = write!(body, "r.c{i}={v};"); }
                }
                body + "return r;"
            }
            TyDef::Shared(_) | TyDef::Common(_) => "if(*a)NX_HOLD((*a)->rc);return *a;".into(),
            other => unreachable!("copia de {other:?}"),
        }
    }
    fn drop_body(&mut self, t: T) -> String {
        match self.def(t) {
            TyDef::List(e) => {
                let each = self.drop(*e, "a->p[i]");
                let each = if each.is_empty() { each } else { format!("nx_i64 i;for(i=a->n;i-->0;){{{each}}}") };
                format!("{each}nx_free(a->p);")
            }
            TyDef::Array(e, n) => format!("nx_i64 i;for(i={n};i-->0;){{{}}}", self.drop(*e, "a->a[i]")),
            // La memoria es de la región.
            TyDef::Regional(a) => {
                let TyDef::List(e) = self.def(*a) else { unreachable!("región") };
                let each = self.drop(*e, "a->f0.p[i]");
                if each.is_empty() { "(void)a;".into() } else { format!("nx_i64 i;for(i=a->f0.n;i-->0;){{{each}}}") }
            }
            TyDef::Raw(e) => self.raw_drop(*e),
            TyDef::Region => "nx_region_close(*a);".into(),
            // Lo suelta la función que lo hizo: solo ella sabe qué tiene dentro.
            TyDef::Future(_) => "nx_future* p=*a;if(p){*a=0;p->drop(p);}".into(),
            TyDef::Common(e) => format!("K{e}* s=*a;if(s&&NX_LEAVE(s->rc)){{{}nx_free(s);}}", self.drop(*e, "s->v")),
            TyDef::Held(_) => "if(*a)nx_unlock(&(*a)->busy);".into(),
            TyDef::Shared(e) => format!("S{t}* s=*a;if(s&&NX_LEAVE(s->rc)){{{}nx_free(s);}}", self.drop(*e, "s->v")),
            TyDef::Struct { fields, .. } => fields.iter().enumerate().rev()
                .map(|(i, (_, t))| self.drop(*t, &format!("a->f{i}"))).collect(),
            TyDef::Enum { variants, .. } => {
                let mut cases = String::new();
                for (v, (_, payload)) in variants.iter().enumerate() {
                    let body: String = payload.iter().enumerate().rev().map(|(i, t)| self.drop(*t, &format!("a->u.v{v}.f{i}"))).collect();
                    if !body.is_empty() { let _ = write!(cases, "case {v}:{body}break;"); }
                }
                format!("switch(a->tag){{{cases}default:break;}}")
            }
            TyDef::Closure { caps, .. } => caps.iter().enumerate().rev().filter(|(_, c)| c.1 == CapMode::Own)
                .map(|(i, c)| self.drop(c.2, &format!("a->c{i}"))).collect(),
            TyDef::Resource(name) => {
                self.externs.insert(format!("nx_drop_{name}"));
                format!("if(a->id)nx_drop_{name}(*a);")
            }
            TyDef::Handle { .. } => format!("nx_ptr p=*a;if(p){{*a=0;nx_c_go();nxd_{t}(p);nx_c_drop(p);}}"),
            TyDef::Gen { func, .. } => {
                let mut body = format!("G{func}* s=*a;if(!s)return;");
                for (i, local) in self.p.funcs[*func as usize].locals.iter().enumerate().rev() {
                    if local.is_ref { continue; }
                    // Quien lo tenía lo encontrará vacío.
                    if self.lent_from(*func, i as L) { body += &self.drop(local.ty, &format!("(*s->l{i})")); body += &self.clear(local.ty, &format!("(*s->l{i})")); continue; }
                    body += &self.drop(local.ty, &format!("s->l{i}"));
                }
                body + if self.p.funcs[*func as usize].task.is_some() { "if(!s->head.kept)nx_free(s);" } else { "nx_free(s);" }
            }
            other => unreachable!("liberación de {other:?}"),
        }
    }
    fn eq_body(&mut self, t: T) -> String {
        match self.def(t) {
            TyDef::List(e) | TyDef::Slice(e) if matches!(self.def(*e), TyDef::Int(_) | TyDef::Bool) => format!("return a->n==b->n&&(!a->n||memcmp(a->p,b->p,(size_t)a->n*sizeof({}))==0);", self.c(*e)),
            TyDef::List(e) | TyDef::Slice(e) => {
                let each = self.eq(*e, "a->p[i]", "b->p[i]");
                format!("nx_i64 i;if(a->n!=b->n)return 0;for(i=0;i<a->n;i++)if(!{each})return 0;return 1;")
            }
            TyDef::Array(e, n) => { let each = self.eq(*e, "a->a[i]", "b->a[i]"); format!("nx_i64 i;for(i=0;i<{n};i++)if(!{each})return 0;return 1;") }
            TyDef::Struct { fields, .. } => fields.iter().enumerate()
                .map(|(i, (_, t))| format!("if(!{})return 0;", self.eq(*t, &format!("a->f{i}"), &format!("b->f{i}")))).collect::<String>() + "return 1;",
            TyDef::Enum { variants, .. } => {
                let cases = self.cases(variants, |g, _, _, t, at| format!("if(!{})return 0;", g.eq(t, &format!("a->{at}"), &format!("b->{at}"))));
                format!("if(a->tag!=b->tag)return 0;switch(a->tag){{{cases}default:break;}}return 1;")
            }
            TyDef::Closure { caps, .. } => caps.iter().enumerate().map(|(i, (_, mode, t))| {
                let (a, b) = (format!("a->c{i}"), format!("b->c{i}"));
                if *mode == CapMode::Ref { format!("if({a}!={b})return 0;") } else { format!("if(!{})return 0;", self.eq(*t, &a, &b)) }
            }).collect::<String>() + "return 1;",
            TyDef::Shared(e) => format!("return {};", self.eq(*e, "(*a)->v", "(*b)->v")),
            other => unreachable!("igualdad de {other:?}"),
        }
    }
    fn cmp_body(&mut self, t: T) -> String {
        match self.def(t) {
            TyDef::List(e) | TyDef::Slice(e) => {
                let each = self.cmp(*e, "a->p[i]", "b->p[i]");
                format!("nx_i64 i,n=a->n<b->n?a->n:b->n;for(i=0;i<n;i++){{int c={each};if(c)return c;}}return a->n<b->n?-1:a->n>b->n;")
            }
            TyDef::Array(e, n) => { let each = self.cmp(*e, "a->a[i]", "b->a[i]"); format!("nx_i64 i;for(i=0;i<{n};i++){{int c={each};if(c)return c;}}return 0;") }
            TyDef::Struct { fields, .. } => fields.iter().enumerate().fold("int c;".to_owned(), |out, (i, (_, t))| {
                out + &format!("c={};if(c)return c;", self.cmp(*t, &format!("a->f{i}"), &format!("b->f{i}")))
            }) + "return 0;",
            TyDef::Enum { variants, .. } => {
                let cases = self.cases(variants, |g, _, _, t, at| format!("c={};if(c)return c;", g.cmp(t, &format!("a->{at}"), &format!("b->{at}"))));
                format!("int c;if(a->tag!=b->tag)return a->tag<b->tag?-1:1;switch(a->tag){{{cases}default:break;}}return 0;")
            }
            TyDef::Shared(e) => format!("return {};", self.cmp(*e, "(*a)->v", "(*b)->v")),
            other => unreachable!("orden de {other:?}"),
        }
    }
    fn hash_body(&mut self, t: T) -> String {
        match self.def(t) {
            TyDef::List(e) | TyDef::Slice(e) if *self.def(*e) == TyDef::Int(IntKind::U8) => "return nx_hash_bytes(h,(const char*)a->p,a->n);".into(),
            TyDef::List(e) | TyDef::Slice(e) => {
                let each = self.hash(*e, "a->p[i]");
                format!("nx_i64 i;h=nx_hash_u64(h,(nx_u64)a->n);for(i=0;i<a->n;i++){{{each}}}return h;")
            }
            TyDef::Array(e, n) => { let each = self.hash(*e, "a->a[i]"); format!("nx_i64 i;h=nx_hash_u64(h,(nx_u64){n});for(i=0;i<{n};i++){{{each}}}return h;") }
            TyDef::Struct { fields, .. } => fields.iter().enumerate()
                .map(|(i, (_, t))| self.hash(*t, &format!("a->f{i}"))).collect::<String>() + "return h;",
            TyDef::Enum { variants, .. } => {
                let cases = self.cases(variants, |g, _, _, t, at| g.hash(t, &format!("a->{at}")));
                format!("h=nx_hash_u64(h,a->tag);switch(a->tag){{{cases}default:break;}}return h;")
            }
            TyDef::Shared(e) => self.hash(*e, "(*a)->v") + "return h;",
            other => unreachable!("hash de {other:?}"),
        }
    }
    fn format_body(&mut self, t: T) -> String {
        match self.def(t) {
            TyDef::List(e) | TyDef::Slice(e) => {
                let each = self.format(*e, "a->p[i]", "b");
                format!("nx_i64 i;nx_sb_char(b,'[');for(i=0;i<a->n;i++){{if(i)nx_sb_put(b,\", \",2);{each}}}nx_sb_char(b,']');")
            }
            TyDef::Array(e, n) => { let each = self.format(*e, "a->a[i]", "b"); format!("nx_i64 i;nx_sb_char(b,'[');for(i=0;i<{n};i++){{if(i)nx_sb_put(b,\", \",2);{each}}}nx_sb_char(b,']');") }
            TyDef::Struct { name, fields, .. } => {
                let mut body = format!("nx_sb_cstr(b,{});", c_string(&format!("{}(", short_name(name))));
                for (i, (field, t)) in fields.iter().enumerate() {
                    let label = format!("{}{field}: ", if i == 0 { "" } else { ", " });
                    let value = self.format(*t, &format!("a->f{i}"), "b");
                    let _ = write!(body, "nx_sb_cstr(b,{});{value}", c_string(&label));
                }
                body + "nx_sb_char(b,')');"
            }
            TyDef::Enum { name, variants, .. } => {
                let short = short_name(name);
                let prefix = if matches!(short, "Option" | "Result" | "TaskOutcome") { String::new() } else { format!("{short}.") };
                let mut cases = String::new();
                for (v, (variant, payload)) in variants.iter().enumerate() {
                    let open = format!("{prefix}{variant}{}", if payload.is_empty() { "" } else { "(" });
                    let _ = write!(cases, "case {v}:nx_sb_cstr(b,{});", c_string(&open));
                    for (i, t) in payload.iter().enumerate() {
                        if i > 0 { cases += "nx_sb_put(b,\", \",2);"; }
                        cases += &self.format(*t, &format!("a->u.v{v}.f{i}"), "b");
                    }
                    cases += if payload.is_empty() { "break;" } else { "nx_sb_char(b,')');break;" };
                }
                format!("switch(a->tag){{{cases}default:break;}}")
            }
            TyDef::Shared(e) => self.format(*e, "(*a)->v", "b"),
            other => unreachable!("formato de {other:?}"),
        }
    }

    // ---- Declaraciones ----

    fn type_code(&self, to: &mut Pieces) {
        let mut locks = BTreeSet::new();
        for t in 0..self.p.types.len() {
            match &self.p.types[t] {
                TyDef::List(_) | TyDef::Slice(_) if matches!(self.names[t].as_str(), "nx_strs" | "nx_i64s" | "nx_u8s" | "nx_part") => {}
                TyDef::List(_) | TyDef::Raw(_) | TyDef::Slice(_) | TyDef::Array(..) | TyDef::Regional(_) | TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Closure { .. } => {
                    let c = &self.names[t];
                    to.forwards.push((vec![c.clone()], format!("typedef struct {c} {c};\n")));
                }
                TyDef::Shared(_) => to.forwards.push((vec![format!("S{t}"), format!("P{t}")], format!("typedef struct S{t} S{t};typedef S{t}* P{t};\n"))),
                TyDef::Common(e) | TyDef::Held(e) if locks.insert(*e) => to.forwards.push((vec![format!("K{e}"), format!("Q{e}")], format!("typedef struct K{e} K{e};typedef K{e}* Q{e};\n"))),
                _ => {}
            }
        }
        for (i, f) in self.p.funcs.iter().enumerate() {
            if f.generator.is_some() { to.forwards.push((vec![format!("G{i}")], format!("typedef struct G{i} G{i};\n"))); }
        }
        let mut done = vec![false; self.p.types.len()];
        for t in 0..self.p.types.len() { self.define(t as T, &mut done, to); }
        for (t, d) in self.p.types.iter().enumerate() { if let TyDef::Shared(e) = d { to.define(format!("S{t}"), format!("struct S{t}{{nx_i64 rc;{} v;}};\n", self.c(*e))); } }
        for e in locks { to.define(format!("K{e}"), format!("struct K{e}{{nx_i64 rc;nx_busy busy;{} v;}};\n", self.c(e))); }
        // Lo que cabe en una región se cuenta igual al interpretar.
        for t in &self.p.types {
            if let TyDef::Regional(a) = t && let TyDef::List(e) = self.def(*a) { let _ = writeln!(to.checks, "NX_SAME_SIZE(sizeof({}),{});", self.c(*e), layout(&self.p.types, *e).0); }
        }
        let mut done = vec![false; self.p.funcs.len()];
        for i in 0..self.p.funcs.len() { self.frame(i, &mut done, to); }
    }
    /// Define el marco de una función después de los que lleva dentro.
    fn frame(&self, i: usize, done: &mut [bool], to: &mut Pieces) {
        let f = &self.p.funcs[i];
        if f.generator.is_none() || std::mem::replace(&mut done[i], true) { return; }
        for i in &f.code { if let Inst::MakeFuture(_, g, _, Some(_)) = i { self.frame(*g as usize, done, to); } }
        let mut out = format!("struct G{i}{{{}int at;", if f.task.is_some() { "nx_future head;" } else { "" });
        for (l, local) in f.locals.iter().enumerate() {
            let _ = write!(out, "{}{}{} l{l};", self.c(local.ty), if local.is_ref { "*" } else { "" }, if self.lent_from(i as F, l as L) { "*" } else { "" });
        }
        for l in gathered(f) { let _ = write!(out, "{} b{l};", self.c(f.locals[l as usize].ty)); }
        if self.copies.and_then(|c| c.get(&(i as F))).is_some_and(|c| c.into.is_some()) { for (l, d) in f.locals.iter().enumerate() { let _ = write!(out, "{}{} y{l};", self.c(d.ty), if d.is_ref { "*" } else { "" }); } }
        to.define(format!("G{i}"), out + &cells(f) + "};\n");
    }
    /// Define un tipo después de los que contiene por valor.
    fn define(&self, t: T, done: &mut [bool], to: &mut Pieces) {
        if std::mem::replace(&mut done[t as usize], true) { return; }
        let mut fields = String::new();
        match self.def(t) {
            TyDef::List(_) | TyDef::Slice(_) if matches!(self.c(t), "nx_strs" | "nx_i64s" | "nx_u8s" | "nx_part") => return,
            TyDef::List(e) | TyDef::Raw(e) => { let _ = write!(fields, "{}* p;nx_i64 n,c;", self.c(*e)); }
            TyDef::Slice(e) => { let _ = write!(fields, "{}* p;nx_i64 n;", self.c(*e)); }
            // C no tiene arrays de cero.
            TyDef::Array(e, n) => { self.define(*e, done, to); let _ = write!(fields, "{} a[{}];", self.c(*e), n.max(&1)); }
            TyDef::Regional(a) => {
                self.define(*a, done, to);
                let _ = write!(fields, "{} f0;nx_region r;", self.c(*a));
            }
            TyDef::Struct { fields: list, close, .. } => {
                if *close { fields += "nx_bool vivo;"; }
                for (i, (_, t)) in list.iter().enumerate() {
                    self.define(*t, done, to);
                    let _ = write!(fields, "{} f{i};", self.c(*t));
                }
            }
            TyDef::Enum { variants, close, .. } => {
                if *close { fields += "nx_bool vivo;"; }
                fields += if variants.len() < 255 { "uint8_t tag;" } else { "uint32_t tag;" };
                let mut union = String::new();
                for (v, (_, payload)) in variants.iter().enumerate() {
                    if payload.is_empty() { continue; }
                    union += "struct{";
                    for (i, t) in payload.iter().enumerate() {
                        self.define(*t, done, to);
                        let _ = write!(union, "{} f{i};", self.c(*t));
                    }
                    let _ = write!(union, "}}v{v};");
                }
                if !union.is_empty() { let _ = write!(fields, "union{{{union}}}u;"); }
            }
            TyDef::Closure { caps, .. } => {
                for (i, (_, mode, t)) in caps.iter().enumerate() {
                    if *mode == CapMode::Own { self.define(*t, done, to); }
                    let _ = write!(fields, "{}{} c{i};", self.c(*t), if *mode == CapMode::Ref { "*" } else { "" });
                }
            }
            _ => return,
        }
        if fields.is_empty() { fields += "char nada;"; }
        to.define(self.c(t).to_owned(), format!("struct {}{{{fields}}};\n", self.c(t)));
    }

    fn fname(&self, f: F) -> String {
        let mut name = mangle(&self.p.funcs[f as usize].name);
        name.truncate(48);
        format!("f{f}_{name}")
    }
    fn signature(&self, f: F) -> String {
        let func = &self.p.funcs[f as usize];
        if func.task.is_some() { return format!("nx_bool {}(void* z)", self.fname(f)); }
        if let Some(item) = func.generator {
            return format!("nx_bool {}(G{f}* s,{}* out)", self.fname(f), self.c(item));
        }
        if self.copies.is_some_and(|c| c.contains_key(&f)) { return format!("void {}(void** z,void* o)", self.fname(f)); }
        let params: Vec<_> = func.locals[..func.params as usize].iter().enumerate()
            .map(|(i, l)| format!("{}{} l{i}", self.c(l.ty), if l.is_ref { "*" } else { "" })).collect();
        let params = if params.is_empty() { "void".into() } else { params.join(",") };
        format!("{} {}({params})", self.c(func.ret), self.fname(f))
    }

    /// Llama a `f` y da el código de salida del programa.
    fn entry(&mut self, f: F) -> String {
        let (name, ret) = (self.fname(f), self.p.funcs[f as usize].ret);
        match self.def(ret) {
            TyDef::Enum { variants, .. } => {
                let error = variants.get(1).and_then(|(_, payload)| payload.first().copied());
                let finish = match error.map(|t| self.def(t)) {
                    Some(TyDef::Int(IntKind::I64)) => "{int s=r.tag?nx_app_finish(r.u.v1.f0):-1;if(s>=0)return s;}",
                    _ => "",
                };
                let text = error.map_or(String::new(), |t| {
                    let text = self.error_text(t, "r.u.v1.f0", "&b");
                    if matches!(self.def(t), TyDef::String) { text + "nx_str_drop(&r.u.v1.f0);" } else { text }
                });
                format!(
                    "{} r={name}();nx_sb b={{0}};if(r.tag==0)return 0;{finish}nx_sb_cstr(&b,\"error: \");{text}nx_sb_char(&b,'\\n');nx_err_bytes(b.b->data,b.b->used);nx_free(b.b);return 1;",
                    self.c(ret)
                )
            }
            _ => format!("{name}();return 0;"),
        }
    }

    /// Añade a `b` el texto de un error que sale del programa.
    fn error_text(&mut self, t: T, at: &str, b: &str) -> String {
        match self.def(t) {
            // Un código de la biblioteca se escribe con su explicación.
            TyDef::Int(IntKind::I64) => format!("{{nx_str t={}({at});nx_sb_put({b},nx_str_p(&t),nx_str_n(&t));nx_str_drop(&t);}}", self.fname(self.p.report)),
            _ => self.format(t, at, b),
        }
    }

    // ---- Funciones ----

    /// Todas, y detrás, quien suelta el marco de cada función `async`.
    fn functions(&mut self) -> Vec<Function> {
        let mut funcs = vec![];
        for f in 0..self.p.funcs.len() {
            let (name, signature) = (self.fname(f as F), self.signature(f as F));
            let mut body = String::new();
            self.function(f as F, &mut body);
            funcs.push(Function { name, signature, body });
        }
        for (f, func) in self.p.funcs.iter().enumerate() {
            let Some(t) = func.task else { continue };
            funcs.push(Function { name: format!("e{f}"), signature: format!("void e{f}(void* z)"), body: format!("{{G{f}* s=(G{f}*)z;{}(&s);}}\n", self.fname(t.closer.expect("quien lo suelta"))) });
        }
        funcs
    }
    fn finish(&mut self, mut funcs: Vec<Function>, entry: String) -> Pieces {
        let foreign = self.foreign_code(&mut funcs);
        let helpers = self.helper_code();
        // El intérprete puede llamar a todo.
        if self.externs.contains("nx_spot_find") { self.externs.extend(ALL.iter().map(|n| n.to_string())); }
        let mut files = String::from("static const char* const nx_files[]={");
        for (name, _) in &self.p.files { let _ = write!(files, "{},", c_string(name)); }
        files.push_str("0};\n");
        let mut out = Pieces { files, forwards: vec![], types: HashMap::new(), type_list: vec![], checks: String::new(), strings: std::mem::take(&mut self.strings), foreign, helpers, funcs, externs: std::mem::take(&mut self.externs), entry };
        self.type_code(&mut out);
        out
    }
    /// ¿Es de otra función este local? Entonces aquí solo está dónde.
    fn lent_from(&self, f: F, l: L) -> bool { self.copies.and_then(|c| c.get(&f)).is_some_and(|c| c.into.is_some() || c.from.iter().any(|x| x.1 == l)) }

    fn function(&mut self, f: F, out: &mut String) {
        let func = &self.p.funcs[f as usize];
        let direct = if self.quick && self.marks.is_empty() { fast::direct(self.p, func) } else { None };
        self.func = f;
        self.roots = None;
        self.framed = func.generator.is_some();
        self.o.clear();
        // Desde cuántos sitios se salta a cada instrucción.
        let mut targets = vec![0u32; func.code.len() + 1];
        let mut calls = false;
        let live = live(&func.code);
        for (ins, _) in func.code.iter().zip(&live).filter(|(_, live)| **live) {
            match ins {
                Inst::Jump(to) => targets[*to as usize] += 1,
                Inst::Br(_, yes, no) => { targets[*yes as usize] += 1; targets[*no as usize] += 1; }
                Inst::Call(..) | Inst::Next(..) | Inst::Poll(..) => calls = true,
                _ => {}
            }
        }
        self.postponed = if self.framed { vec![None; func.code.len()] } else { postponed(self.p, func, &targets) };
        // Al comprobar los costes, cada copia que se cuenta tiene que hacerse.
        self.lent = if self.marks.is_empty() { lent::lent(self.p, func, &targets, &|g| self.hot.as_ref().is_some_and(|h| h.long(g))) } else { HashSet::new() };
        self.onward = if self.marks.is_empty() && !self.copies.is_some_and(|c| c.contains_key(&f)) { lent::onward(self.p, func, &targets) } else { HashMap::new() };
        self.texts.clear();
        self.sure.clear();
        if self.quick && self.marks.is_empty() && !self.framed && !self.copies.is_some_and(|c| c.contains_key(&f)) && !self.stops(f) {
            if self.steady.is_empty() { let all = texts::steady(self.p, &|g| self.hot.as_ref().is_some_and(|h| h.looks(g))); self.steady = all; }
            let used = |l: L| func.code.iter().zip(&live).any(|(ins, live)| *live && matches!(ins, Inst::CallExt(_, name, args) if texts::direct(name).is_some() && args.first() == Some(&Arg::Ref(Place::local(l)))));
            self.texts = (0..func.params).filter(|l| self.steady[f as usize][*l as usize] && used(*l)).collect();
            self.sure = texts::sure(self.p, func, &live, &targets, &self.texts);
        }
        out.push_str("{\n");
        let whole = self.copies.and_then(|c| c.get(&f)).and_then(|c| c.into.as_ref());
        // A una copia se entra por en medio.
        for i in whole.into_iter().flatten() { targets[*i] += 1; }
        if func.task.is_some() { let _ = writeln!(out, " G{f}* s=(G{f}*)z;"); }
        if self.turns(f) { out.push_str(" nx_bool nx_did=1;\n"); }
        self.from = if func.locs.first().is_some_and(|l| self.inside(*l)) { out.push_str(" const nx_u64 nx_from=nx_caller;\n"); "nx_from" } else { "nx_caller" };
        if let Some(into) = whole && !self.framed {
            out.push_str(" z=(void**)z[0];");
            for (i, l) in func.locals.iter().enumerate() { let c = format!("{}{}", self.c(l.ty), if l.is_ref { "*" } else { "" }); let _ = write!(out, " {c} y{i}={{0}};{c}* l{i}=z[{i}]?({c}*)z[{i}]:&y{i};"); }
            for l in gathered(func) { let _ = write!(out, " {} b{l};", self.c(func.locals[l as usize].ty)); }
            out.push_str(&cells(func));
            let _ = write!(out, "switch((int)(intptr_t)z[{}]){{", func.locals.len() + 1);
            for i in into { let _ = write!(out, "case {i}:goto B{i};"); }
            out.push_str("default:break;}\n");
        } else if !self.framed {
            let unset = unset(func, &live);
            for (i, l) in func.locals.iter().enumerate().skip(func.params as usize) {
                if let Some(k) = self.copies.and_then(|c| c.get(&f)).and_then(|c| c.from.iter().find(|x| x.1 as usize == i)) { let c = self.c(l.ty); let r = if l.is_ref { "*" } else { "" }; let _ = write!(out, " {c}*{r} l{i}=({c}*{r})z[{}];", k.0); continue; }
                let zero = if unset[i] && !l.is_ref && self.droppable(l.ty) { "={0}" } else { "" };
                let _ = write!(out, " {}{} l{i}{zero};", self.c(l.ty), if l.is_ref { "*" } else { "" });
            }
            for l in gathered(func) { let _ = write!(out, " {} b{l};", self.c(func.locals[l as usize].ty)); }
            out.push_str(&cells(func));
            out.push('\n');
        }
        let enter = self.enter(f);
        out.push_str(&enter);
        if calls {
            let at = self.at(func.locs.first().copied().unwrap_or_default());
            let _ = writeln!(out, " if(NX_UNLIKELY(nx_sp()<nx_stack_limit))nx_fail({at},\"se agotó la pila de llamadas\");");
        }
        if self.framed {
            out.push_str(" switch(s->at){case 0:break;");
            for (i, ins) in func.code.iter().enumerate() {
                if live[i] && matches!(ins, Inst::Yield(_)) { let _ = write!(out, "case {}:goto Y{i};", i + 1); }
            }
            for i in whole.into_iter().flatten() { let _ = write!(out, "case {}:goto B{i};", -2 - *i as i64); }
            out.push_str("default:return 0;}\n");
        }
        for l in &self.texts { let _ = writeln!(out, " const char* const t{l}=nx_str_p(l{l});const nx_i64 m{l}=nx_str_n(l{l});"); }
        self.few = if self.quick && self.marks.is_empty() && !self.framed { fast::few(direct.as_ref().unwrap_or(func), &live) } else { BTreeMap::new() };
        let (few, ends) = (self.few.clone(), self.few.values().copied().collect::<BTreeSet<_>>());
        let mut skip = 0;
        for (i, ins) in func.code.iter().enumerate() {
            if !live[i] || i < skip { continue; }
            self.quick_loop(direct.as_ref().unwrap_or(func), &live, &targets, i);
            if few.contains_key(&i) { self.o.push_str(" NX_WHOLE for(;;){"); }
            if targets[i] > 0 { let _ = writeln!(self.o, "B{i}:;"); self.turn(i); }
            if ends.contains(&i) { self.o.push_str(" }\n"); continue; }
            self.o.push(' ');
            let loc = func.locs.get(i).copied().unwrap_or_default();
            if let Some((d, c, yes, no, end)) = choice(self.p, func, &live, &targets, i) {
                let t = func.locals[d as usize].ty;
                let c = self.val(c, crate::types::BOOL).text;
                let (yes, no) = (self.val(&yes, t).text, self.val(&no, t).text);
                let _ = writeln!(self.o, "{}=NX_EITHER({c})?{yes}:{no};", self.base(d));
                skip = end;
                continue;
            }
            // Una función que se rellena después (una constante) ya no es la que se midió.
            let mark = self.marks.get(f as usize).filter(|m| m.len() == func.code.len()).map_or(Mark::Any, |m| m[i]);
            if mark != Mark::Any { self.o += "{nx_u64 z=nx_allocs;"; }
            if self.hot.as_ref().is_some_and(|h| h.does(f, i)) { self.o += "nx_did=1;"; }
            self.inst(i, ins, loc);
            let (bad, what) = match mark {
                Mark::Any => (String::new(), ""),
                Mark::Never => ("nx_allocs!=z".into(), "aquí no se reserva"),
                Mark::Always => ("nx_allocs==z".into(), "aquí se reserva siempre"),
                Mark::AtMost(n) => (format!("nx_allocs-z>{n}"), "aquí se hacen menos reservas"),
            };
            if mark != Mark::Any { let at = self.at(loc); let _ = write!(self.o, "if({bad})nx_audit({at},{},nx_allocs-z);}}", c_string(what)); }
            self.o.push('\n');
        }
        if targets[func.code.len()] > 0 { let _ = writeln!(self.o, "B{}:;", func.code.len()); }
        out.push_str(&self.o);
        out.push_str(" NX_UNREACHABLE();\n}\n");
    }

    fn local(&self, l: L) -> &'p Local { &self.p.funcs[self.func as usize].locals[l as usize] }
    fn var(&self, l: L) -> String {
        let at = if self.framed { format!("s->l{l}") } else { format!("l{l}") };
        if self.lent_from(self.func, l) { format!("(*{at})") } else { at }
    }
    /// Lugar que nombra un local, siguiendo su puntero si es una referencia.
    fn base(&self, l: L) -> String {
        if let Some(from) = self.onward.get(&l) { return self.var(from.base) + &from.proj.iter().map(|x| if let Proj::Field(i) = x { format!(".f{i}") } else { unreachable!("un campo") }).collect::<String>(); }
        if self.local(l).is_ref { format!("(*{})", self.var(l)) } else { self.var(l) }
    }

    fn constant(&mut self, c: &Const, t: T) -> String {
        match (c, self.def(t)) {
            (Const::Unit, _) => "0".into(),
            (Const::Bool(b), _) => u8::from(*b).to_string(),
            (Const::Int(v), TyDef::Int(k)) => int_literal(*k, *v),
            (Const::Int(v), TyDef::F32) => float_literal(*v as f32 as f64, true),
            (Const::Int(v), _) => float_literal(*v as f64, false),
            (Const::Float(v), TyDef::F32) => float_literal(*v, true),
            (Const::Float(v), _) => float_literal(*v, false),
            (Const::Str(s), _) => self.string(s),
        }
    }
    fn val(&mut self, o: &Opnd, t: T) -> Val {
        match o {
            Opnd::Const(c) => Val { text: self.constant(c, t), moved: None },
            Opnd::Local(l) => {
                let moved = !self.local(*l).is_ref && self.droppable(self.local(*l).ty);
                Val { text: self.base(*l), moved: moved.then_some(*l) }
            }
        }
    }
    fn emptied(&self, v: &Val) -> String {
        v.moved.map_or(String::new(), |l| self.clear(self.local(l).ty, &self.var(l)))
    }
    fn label(&self, to: u32) -> String { self.copied.as_ref().map_or_else(|| format!("B{to}"), |c| c.label(to)) }
    fn follows(&self, index: usize, to: u32) -> bool { self.copied.as_ref().map_or(to as usize == index + 1, |c| c.next(index, to)) }
    /// Escribe las comprobaciones de límites y devuelve el lugar y su tipo.
    fn place(&mut self, p: &Place, at: &str) -> (String, T) {
        let (mut text, mut t) = (self.base(p.base), self.local(p.base).ty);
        for (k, step) in p.proj.iter().enumerate() {
            match (step, self.def(t)) {
                (Proj::Field(i), TyDef::Struct { fields, .. }) => { let _ = write!(text, ".f{i}"); t = fields[*i as usize].1; }
                (Proj::Field(i), TyDef::Closure { caps, .. }) => {
                    let (_, mode, ty) = &caps[*i as usize];
                    text = if *mode == CapMode::Ref { format!("(*{text}.c{i})") } else { format!("{text}.c{i}") };
                    t = *ty;
                }
                (Proj::Field(i), TyDef::Gen { func, .. }) => { text = if self.lent_from(*func, *i) { format!("(*{text}->l{i})") } else { format!("{text}->l{i}") }; t = self.p.funcs[*func as usize].locals[*i as usize].ty; }
                (Proj::Payload(v, i), TyDef::Enum { variants, .. }) => { let _ = write!(text, ".u.v{v}.f{i}"); t = variants[*v as usize].1[*i as usize]; }
                (Proj::Field(0), TyDef::Regional(a)) => { text += ".f0"; t = *a; }
                (Proj::Field(0), TyDef::Shared(e) | TyDef::Held(e) | TyDef::Common(e)) => { text += "->v"; t = *e; }
                (Proj::Index(o) | Proj::At(o), d @ (TyDef::List(e) | TyDef::Raw(e) | TyDef::Slice(e) | TyDef::Array(e, _))) => {
                    let (items, len) = match d { TyDef::Array(_, n) => ("a", n.to_string()), _ => ("p", format!("{text}.n")) };
                    let (index, big) = match o {
                        Opnd::Const(Const::Int(v)) => (int_literal(IntKind::I64, *v), false),
                        Opnd::Const(c) => unreachable!("índice {c:?}"),
                        Opnd::Local(l) => (self.base(*l), matches!(self.def(self.local(*l).ty), TyDef::Int(IntKind::U64))),
                    };
                    if matches!(self.def(t), TyDef::Raw(_)) { text = self.raw_at(step, o, at, &text, &index); t = *e; continue; }
                    if matches!(step, Proj::Index(_)) {
                        let sum = self.waiting.iter().find(|w| *o == Opnd::Local(w.0)).map_or("", |w| w.1.as_str());
                        let fail = self.fail(format!("nx_fail_index({at},(nx_i64)({index}),{},{len});", u8::from(big)));
                        let _ = write!(self.o, "if(NX_UNLIKELY({sum}(nx_u64)({index})>=(nx_u64){len})){fail}");
                        self.waiting.retain(|w| *o != Opnd::Local(w.0));
                    }
                    if let Some(from) = if self.near.is_empty() { None } else { self.at_hand(p.base, &p.proj[..k]) } { text = format!("{from}[{index}]"); } else { let _ = write!(text, ".{items}[{index}]"); }
                    t = *e;
                }
                (step, ty) => unreachable!("proyección {step:?} de {ty:?}"),
            }
        }
        (text, t)
    }
    /// Argumentos de una llamada y lo que hay que vaciar después de hacerla.
    fn args(&mut self, args: &[Arg], types: &[T], at: &str) -> (Vec<String>, String) {
        let (mut list, mut after) = (vec![], String::new());
        for (i, arg) in args.iter().enumerate() {
            match arg {
                Arg::Val(o) => {
                    let t = types.get(i).copied().unwrap_or_else(|| self.opnd_type(o));
                    let v = self.val(o, t);
                    after += &self.emptied(&v);
                    list.push(v.text);
                }
                Arg::Ref(p) => { let (place, _) = self.place(p, at); list.push(format!("&{place}")); }
            }
        }
        (list, after)
    }
    /// Tipo de un operando sin destino que lo diga: solo las llamadas externas.
    fn opnd_type(&self, o: &Opnd) -> T {
        let find = |want: fn(&TyDef) -> bool| self.p.types.iter().position(want).unwrap_or(0) as T;
        match o {
            Opnd::Local(l) => self.local(*l).ty,
            Opnd::Const(Const::Unit) => find(|t| matches!(t, TyDef::Unit)),
            Opnd::Const(Const::Bool(_)) => find(|t| matches!(t, TyDef::Bool)),
            Opnd::Const(Const::Int(_)) => find(|t| matches!(t, TyDef::Int(IntKind::I64))),
            Opnd::Const(Const::Float(_)) => find(|t| matches!(t, TyDef::F64)),
            Opnd::Const(Const::Str(_)) => find(|t| matches!(t, TyDef::String)),
        }
    }

    fn inst(&mut self, index: usize, ins: &Inst, loc: Loc) {
        let at = self.at(loc);
        let at = at.as_str();
        // `d` es el destino, ya vacío.
        let dest = |g: &Self, l: &L| (g.base(*l), g.local(*l).ty);
        let text = match ins {
            Inst::Const(l, c) => { let (d, t) = dest(self, l); format!("{d}={};", self.constant(c, t)) }
            Inst::Copy(l, _) if self.onward.contains_key(l) => String::new(),
            Inst::Copy(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                format!("{d}={};", self.copy(t, &p))
            }
            Inst::Take(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                format!("{d}={p};{}", self.clear(t, &p))
            }
            Inst::Store(p, o) => {
                let (p, t) = self.place(p, at);
                let v = self.val(o, t);
                format!("{p}={};{}", v.text, self.emptied(&v))
            }
            Inst::Ref(l, p) => {
                let (p, t) = self.place(p, at);
                // La vista exclusiva de una tabla es la tabla, con otro nombre de tipo.
                let to = self.local(*l).ty;
                let cast = if to == t { String::new() } else { format!("({}*)", self.c(to)) };
                format!("{}={cast}&{p};", self.var(*l))
            }
            Inst::Slice(l, p, a, n) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                let from = if matches!(self.def(t), TyDef::Array(..)) { "a" } else { "p" };
                let first = if matches!(a, Opnd::Const(Const::Int(0))) { format!("{p}.{from}") } else { format!("{p}.{from}+{}", self.val(a, crate::types::I64).text) };
                format!("{d}.p={first};{d}.n={};", self.val(n, crate::types::I64).text)
            }
            Inst::Static(l, g) => { let list = self.table(*g); format!("{}=({}*)&{list};", self.var(*l), self.c(self.p.funcs[*g as usize].ret).to_owned()) }
            Inst::Peek(l, p) => { let (p, _) = self.place(p, at); format!("{}={p};", self.var(*l)) }
            Inst::Gather(l, parts) => {
                let b = if self.framed { format!("s->b{l}") } else { format!("b{l}") };
                let set: String = parts.iter().enumerate().map(|(i, p)| format!("{b}.f{i}={};", self.place(p, at).0)).collect();
                format!("{set}{}=&{b};", self.var(*l))
            }
            Inst::Wrap(l, k, p) => {
                let b = if self.framed { format!("s->b{l}") } else { format!("b{l}") };
                let (p, _) = self.place(p, at);
                format!("{b}.tag={k};{b}.u.v{k}.f0={p};{}=&{b};", self.var(*l))
            }
            Inst::Scatter(parts, l) => { let b = self.base(*l); parts.iter().enumerate().map(|(i, p)| format!("{}={b}.f{i};", self.place(p, at).0)).collect() }
            Inst::OpenRegion(l, o) => { let (d, _) = dest(self, l); let t = self.opnd_type(o); format!("{d}=nx_region_open({at},{});", self.val(o, t).text) }
            Inst::MakeRegional(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}.f0.p=0;{d}.f0.n={d}.f0.c=0;{d}.r={p};") }
            Inst::Room(l, p, n) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                let nt = self.opnd_type(n);
                let n = self.val(n, nt).text;
                format!("{d}={};", self.room(t, &p, &n))
            }
            Inst::Left(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}=(nx_i64)nx_region_left({p});") }
            Inst::Raw(l, op, p, v) => self.raw(*l, *op, p.as_ref(), v, at),
            Inst::Drop(p) if self.lent.contains(&p.base) => String::new(),
            Inst::Drop(p) => {
                let (p, t) = self.place(p, at);
                self.drop(t, &p) + &self.clear(t, &p)
            }
            Inst::Bin(l, op, a, b, t) => {
                let (d, _) = dest(self, l);
                let (x, y) = (self.val(a, *t).text, self.val(b, *t).text);
                let text = self.binary(&d, *op, &x, &y, b, *t, at);
                if self.postponed[index].is_some() {
                    // Si se sale, casi siempre da un índice negativo. Solo dos negativos pueden dar uno que parezca bueno,
                    // y dos negativos sin salirse tampoco dan un índice.
                    let (sign, not) = if *op == Bin::Add { ("+", "") } else { ("-", "~") };
                    self.waiting.push((*l, format!("(({x})&{not}({y}))<0||"), text));
                    format!("{d}=(nx_i64)((nx_u64)({x}){sign}(nx_u64)({y}));")
                } else {
                    text
                }
            }
            Inst::Un(l, Un::Not, a, t) => { let (d, _) = dest(self, l); format!("{d}=!{};", self.val(a, *t).text) }
            Inst::Un(l, Un::Neg, a, t) => {
                let (d, _) = dest(self, l);
                let x = self.val(a, *t).text;
                match self.def(*t) {
                    TyDef::Int(k) => format!("if(NX_UNLIKELY(nx_sub_{}(0,{x},&{d})))nx_fail({at},\"desbordamiento al negar\");", k.name()),
                    _ => format!("{d}=-{x};"),
                }
            }
            Inst::Cast(l, a, from) => {
                let (d, to) = dest(self, l);
                let x = self.val(a, *from).text;
                self.cast(&d, to, &x, *from, at)
            }
            Inst::Trunc(l, a, from) => {
                let (d, to) = dest(self, l);
                let x = self.val(a, *from).text;
                format!("{d}=({}){x};", self.c(to))
            }
            Inst::Eq(l, a, b) => {
                let (d, _) = dest(self, l);
                let ((a, t), (b, _)) = (self.place(a, at), self.place(b, at));
                format!("{d}={};", self.eq(t, &a, &b))
            }
            Inst::Cmp(l, a, b) => {
                let (d, _) = dest(self, l);
                let ((a, t), (b, _)) = (self.place(a, at), self.place(b, at));
                format!("{d}={};", self.cmp(t, &a, &b))
            }
            Inst::Hash(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                format!("{{nx_u64 h=NX_HASH_SEED;{}{d}=nx_hash_end(h);}}", self.hash(t, &p))
            }
            Inst::Format(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                match self.def(t) {
                    TyDef::String => format!("{d}=nx_str_copy(&{p});"),
                    TyDef::Bool => format!("{d}={p}?(nx_str)NX_STR(\"true\"):(nx_str)NX_STR(\"false\");"),
                    TyDef::Int(IntKind::U64) => format!("{d}=nx_str_u64({p});"),
                    TyDef::Int(_) => format!("{d}=nx_str_i64({p});"),
                    _ => format!("{{nx_sb b={{0}};{}{d}=nx_sb_done(&b);}}", self.format(t, &p, "&b")),
                }
            }
            Inst::Concat(l, parts) => {
                let (d, _) = dest(self, l);
                let list: Vec<_> = parts.iter().map(|p| format!("&{}", self.place(p, at).0)).collect();
                if list.is_empty() {
                    format!("{d}=nx_str_lit(\"\");")
                } else {
                    let slots: String = list.iter().enumerate().map(|(i, p)| format!("a[{i}]={p};")).collect();
                    format!("{{const nx_str* a[{}];{slots}{d}=nx_str_concat({},a);}}", list.len(), list.len())
                }
            }
            Inst::MakeStruct(l, ops) if let TyDef::Shared(e) = self.def(self.local(*l).ty) => {
                let (d, t) = dest(self, l);
                format!("{d}=(S{t}*)nx_alloc(sizeof(S{t}));{d}->rc=1;") + &self.fill([(format!("{d}->v"), &ops[0], *e)].into_iter())
            }
            Inst::MakeStruct(l, ops) if let TyDef::Common(e) = self.def(self.local(*l).ty) => {
                let (d, _) = dest(self, l);
                format!("{d}=(K{e}*)nx_zalloc(sizeof(K{e}));{d}->rc=1;") + &self.fill([(format!("{d}->v"), &ops[0], *e)].into_iter())
            }
            Inst::MakeStruct(l, ops) if let TyDef::Array(e, _) = self.def(self.local(*l).ty) => {
                let (d, _) = dest(self, l);
                if ops.is_empty() { format!("memset(&{d},0,sizeof({d}));") } else { self.fill(ops.iter().enumerate().map(|(i, o)| (format!("{d}.a[{i}]"), o, *e))) }
            }
            Inst::MakeStruct(l, ops) => {
                let (d, t) = dest(self, l);
                let TyDef::Struct { fields, close, .. } = self.def(t) else { unreachable!("MakeStruct") };
                (if *close { format!("{d}.vivo=1;") } else { String::new() }) + &self.fill(ops.iter().zip(fields.iter().map(|f| f.1)).enumerate().map(|(i, (o, t))| (format!("{d}.f{i}"), o, t)))
            }
            Inst::MakeEnum(l, v, ops) => {
                let (d, t) = dest(self, l);
                let TyDef::Enum { variants, close, .. } = self.def(t) else { unreachable!("MakeEnum") };
                format!("{d}.tag={v};{}", if *close { format!("{d}.vivo=1;") } else { String::new() }) + &self.fill(ops.iter().zip(variants[*v as usize].1.iter().copied()).enumerate()
                    .map(|(i, (o, t))| (format!("{d}.u.v{v}.f{i}"), o, t)))
            }
            Inst::MakeList(l, ops) => {
                let (d, t) = dest(self, l);
                let TyDef::List(e) = self.def(t) else { unreachable!("MakeList") };
                let (n, c) = (ops.len(), self.c(*e).to_owned());
                if n > 8 && ops.iter().all(|o| matches!(o, Opnd::Const(c) if !matches!(c, Const::Str(_)))) {
                    // Muchos números: se copian de una vez.
                    let list: Vec<String> = ops.iter().map(|o| self.val(o, *e).text).collect();
                    format!("{{static const {c} from[]={{{}}};{d}.p=({c}*)nx_alloc(sizeof from);memcpy({d}.p,from,sizeof from);{d}.n={d}.c={n};}}", list.join(","))
                } else {
                    let room = if n == 0 { "0".into() } else { format!("({c}*)nx_alloc({n}*sizeof({c}))") };
                    format!("{d}.p={room};{d}.n={d}.c={n};") + &self.fill(ops.iter().enumerate().map(|(i, o)| (format!("{d}.p[{i}]"), o, *e)))
                }
            }
            Inst::MakeClosure(l, args) => {
                let (d, t) = dest(self, l);
                let TyDef::Closure { caps, .. } = self.def(t) else { unreachable!("MakeClosure") };
                let types: Vec<_> = caps.iter().map(|c| c.2).collect();
                let (list, after) = self.args(args, &types, at);
                list.iter().enumerate().map(|(i, a)| format!("{d}.c{i}={a};")).collect::<String>() + &after
            }
            Inst::MakeGen(l, args) => {
                let (d, t) = dest(self, l);
                let TyDef::Gen { func, .. } = self.def(t) else { unreachable!("MakeGen") };
                let types: Vec<_> = self.p.funcs[*func as usize].locals.iter().map(|l| l.ty).collect();
                let (list, after) = self.args(args, &types, at);
                format!("{d}=(G{func}*)nx_zalloc(sizeof(G{func}));")
                    + &list.iter().enumerate().map(|(i, a)| format!("{d}->l{i}={a};")).collect::<String>() + &after
            }
            Inst::Live(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                match self.def(t) {
                    TyDef::Struct { close: true, .. } | TyDef::Enum { close: true, .. } => format!("{d}={p}.vivo;"),
                    TyDef::Gen { .. } | TyDef::Future(_) => format!("{d}={p}!=0;"),
                    _ => format!("{d}=1;"),
                }
            }
            Inst::Tag(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}={p}.tag;") }
            Inst::Call(l, ..) | Inst::CallExt(l, ..) if self.sure.contains(&index) => {
                let (d, t) = dest(self, l);
                let (s, i) = texts::letter(self.p, ins).expect("una letra");
                format!("{d}=({})(unsigned char)t{s}[{}];", self.c(t), self.base(i))
            }
            Inst::Call(l, f, args) => {
                let (d, _) = dest(self, l);
                let types: Vec<_> = self.p.funcs[*f as usize].locals.iter().map(|l| l.ty).collect();
                let (list, after) = self.args(args, &types, at);
                let from = if self.p.funcs[*f as usize].locs.first().is_some_and(|l| self.inside(*l)) { format!("nx_caller={at};") } else { String::new() };
                format!("{from}{d}={}({});{after}", self.fname(*f), list.join(","))
            }
            Inst::CallExt(l, name, args) => {
                let (d, t) = dest(self, l);
                self.externs.insert(format!("nx_{name}"));
                if let Some(Arg::Ref(q)) = args.first() && q.proj.is_empty() && self.texts.contains(&q.base) && let Some(to) = texts::direct(name) {
                    let (rest, _) = self.args(&args[1..], &[], at);
                    if rest.is_empty() { return self.o.push_str(&format!("{d}=m{};", q.base)); }
                    return self.o.push_str(&format!("{d}={to}(t{0},m{0},{1});", q.base, rest.join(",")));
                }
                if name.starts_with("task_") { self.externs.insert("nx_task_new".into()); }
                let (list, after) = self.args(args, &[], at);
                let call = format!("nx_{name}({});", list.join(","));
                let call = if matches!(self.def(t), TyDef::Unit) { format!("{call}{d}=0;") } else { format!("{d}={call}") };
                // Las demás no fallan: devuelven un código.
                let from = if ["net_", "task_"].iter().any(|x| name.starts_with(x)) { format!("nx_here={at};") } else { String::new() };
                format!("{from}{call}{after}")
            }
            Inst::MakeFuture(l, f, args, cell) => {
                let (d, _) = dest(self, l);
                let func = &self.p.funcs[*f as usize];
                let types: Vec<_> = func.locals.iter().map(|l| l.ty).collect();
                let (list, after) = self.args(args, &types, at);
                let set: String = list.iter().enumerate().map(|(i, a)| format!("g->l{i}={a};")).collect();
                // Los huecos los prepara quien los usa.
                let first = func.code.iter().filter_map(|i| if let Inst::MakeFuture(.., k) = i { *k } else { None }).min();
                let size = first.map_or(format!("sizeof(G{f})"), |k| format!("offsetof(G{f},u{k})"));
                let new = match cell {
                    Some(k) => format!("&{}u{k}.g{f};memset(g,0,{});g->head.kept=1", if self.framed { "s->" } else { "" }, size),
                    None if first.is_some() => format!("(G{f}*)nx_alloc(sizeof(G{f}));memset(g,0,{size})"),
                    None => format!("(G{f}*)nx_zalloc(sizeof(G{f}))"),
                };
                format!("{{G{f}* g={new};g->head.run={};g->head.drop=e{f};g->head.out=&g->l{};{set}{after}{d}=&g->head;}}", self.fname(*f), func.task.expect("async").result)
            }
            Inst::Poll(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}={p}->run({p});") }
            Inst::Finish(l, p) => {
                let (d, t) = dest(self, l);
                let (p, _) = self.place(p, at);
                let take = if matches!(self.def(t), TyDef::Unit) { format!("{d}=0;") } else { format!("{d}=*({}*){p}->out;", self.c(t)) };
                format!("{take}if(!{p}->kept)nx_free({p});{p}=0;")
            }
            Inst::Keep(id, o) => {
                self.externs.extend(["nx_task_new".into(), "nx_task_keep".into()]);
                let (id, t) = (self.val(id, 0).text, self.opnd_type(o));
                let v = self.val(o, t);
                format!("nx_task_keep({id},{});{}", v.text, self.emptied(&v))
            }
            Inst::Fetch(l, id) => { self.externs.extend(["nx_task_new".into(), "nx_task_fetch".into()]); let (d, _) = dest(self, l); format!("{d}=nx_task_fetch({});", self.val(id, 0).text) }
            Inst::Runs(..) => String::new(),
            Inst::Lock(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("nx_lock(&{p}->busy,{at});{d}={p};") }
            Inst::Last(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}=NX_LEAVE({p}->rc);if({d}){p}->rc=1;else {p}=0;") }
            Inst::CallC(l, i, args) => self.call_c(*l, *i, args, at),
            Inst::Next(l, p) => {
                let (d, _) = dest(self, l);
                let (p, t) = self.place(p, at);
                let TyDef::Gen { func, .. } = self.def(t) else { unreachable!("Next") };
                format!("{d}.tag={}({p},&{d}.u.v1.f0);", self.fname(*func))
            }
            Inst::Unique(p) => {
                let (p, t) = self.place(p, at);
                let TyDef::Shared(e) = self.def(t) else { unreachable!("Unique") };
                let own = self.copy(*e, &format!("{p}->v"));
                { let drop = self.drop(t, &p); format!("if(!NX_ALONE({p}->rc)){{S{t}* u=(S{t}*)nx_alloc(sizeof(S{t}));u->rc=1;u->v={own};{drop}{p}=u;}}") }
            }
            Inst::Alone(l, p) => { let (d, _) = dest(self, l); let (p, _) = self.place(p, at); format!("{d}=NX_ALONE({p}->rc);") }
            Inst::Len(l, p) => { let (d, _) = dest(self, l); let (p, t) = self.place(p, at); if let TyDef::Array(_, n) = self.def(t) { format!("{d}={n};") } else { format!("{d}={p}.n;") } }
            Inst::Push(p, o) => {
                let (p, t) = self.place(p, at);
                if let TyDef::Regional(a) = self.def(t) {
                    let TyDef::List(e) = self.def(*a) else { unreachable!("Push") };
                    let v = self.val(o, *e);
                    let (room, after) = (self.room(t, &p, "1"), self.emptied(&v));
                    self.o += &format!("if(NX_UNLIKELY({p}.f0.n=={p}.f0.c)&&!{room})nx_fail_region({at},{p}.r);{p}.f0.p[{p}.f0.n++]={};{after}", v.text);
                    return;
                }
                let TyDef::List(e) = self.def(t) else { unreachable!("Push") };
                let (v, c) = (self.val(o, *e), self.c(*e));
                format!("if(NX_UNLIKELY({p}.n=={p}.c)){p}.p=({c}*)nx_array_grow({p}.p,&{p}.c,sizeof({c}));{p}.p[{p}.n++]={};{}", v.text, self.emptied(&v))
            }
            Inst::Extend(p, q) if self.lent.contains(&p.base) => format!("{0}.p={1}.p;{0}.n={1}.n;{0}.c=0;", self.base(p.base), self.base(q.base)),
            Inst::Extend(p, q) => {
                let ((p, t), (q, _)) = (self.place(p, at), self.place(q, at));
                let (p, list, room) = match self.def(t) {
                    TyDef::Regional(a) => (format!("{p}.f0"), *a, format!("if(!{})nx_fail_region({at},{p}.r);", self.room(t, &p, &format!("{q}.n")))),
                    _ => (p.clone(), t, format!("if({q}.n>{p}.c-{p}.n)")),
                };
                let TyDef::List(e) = self.def(list) else { unreachable!("Extend") };
                let c = self.c(*e).to_owned();
                let room = if list == t { format!("{room}{p}.p=({c}*)nx_array_room({p}.p,&{p}.c,{p}.n,{q}.n,sizeof({c}));") } else { room };
                if self.droppable(*e) {
                    let each = self.copy(*e, &format!("{q}.p[i]"));
                    format!("{{nx_i64 i;{room}for(i=0;i<{q}.n;i++)({p}.p+{p}.n)[i]={each};{p}.n+={q}.n;}}")
                } else {
                    format!("if({q}.n){{{room}memcpy({p}.p+{p}.n,{q}.p,(size_t){q}.n*sizeof({c}));{p}.n+={q}.n;}}")
                }
            }
            Inst::Pop(l, p) => {
                let (d, _) = dest(self, l);
                let (p, _) = self.place(p, at);
                format!("if({p}.n){{{d}.tag=1;{d}.u.v1.f0={p}.p[--{p}.n];}}else {d}.tag=0;")
            }
            Inst::Print(p) => {
                let (p, t) = self.place(p, at);
                match self.def(t) {
                    TyDef::String => format!("nx_out_bytes(nx_str_p(&{p}),nx_str_n(&{p}));nx_out_end();"),
                    TyDef::Int(k) if *k != IntKind::U64 => format!("nx_out_i64({p});nx_out_end();"),
                    _ => self.format(t, &p, "NX_LINE") + "nx_out_end();",
                }
            }
            Inst::Jump(to) => if self.follows(index, *to) { String::new() } else { format!("goto {};", self.label(*to)) },
            Inst::Br(c, yes, no) => {
                let c = match c { Opnd::Local(l) => self.base(*l), Opnd::Const(Const::Bool(b)) => u8::from(*b).to_string(), Opnd::Const(c) => unreachable!("condición {c:?}") };
                let (to, other) = (self.label(*yes), self.label(*no));
                if self.follows(index, *no) { format!("if({c})goto {to};") }
                else if self.follows(index, *yes) { format!("if(!{c})goto {other};") }
                else { format!("if({c})goto {to};goto {other};") }
            }
            Inst::Ret(_) if self.framed => "s->at=-1;return 0;".into(),
            Inst::Ret(o) => { let t = self.p.funcs[self.func as usize].ret; let v = self.val(o, t).text; self.leave(&v) }
            Inst::Yield(_) if self.p.funcs[self.func as usize].task.is_some() => format!("s->at={};return 1;Y{index}:;", index + 1),
            Inst::Yield(o) => {
                let t = self.p.funcs[self.func as usize].generator.unwrap_or(0);
                let v = self.val(o, t);
                format!("*out={};{}s->at={};return 1;Y{index}:;", v.text, self.emptied(&v), index + 1)
            }
            Inst::Fault(o) => {
                let t = self.opnd_type(o);
                format!("{{nx_str m={};nx_fail_str({at},&m);}}", self.val(o, t).text)
            }
        };
        self.o += &if self.hot.is_some() { self.during(index, text) } else { text };
    }

    /// Expresión: ¿caben `n` elementos más en la lista regional `p`?
    fn room(&self, t: T, p: &str, n: &str) -> String {
        // Una lista normal siempre encuentra sitio, o se acaba la memoria.
        if let TyDef::List(e) = self.def(t) { let c = self.c(*e); return format!("({n}>{p}.c-{p}.n?({p}.p=({c}*)nx_array_room({p}.p,&{p}.c,{p}.n,{n},sizeof({c})),1):1)"); }
        let TyDef::Regional(a) = self.def(t) else { unreachable!("región") };
        let TyDef::List(e) = self.def(*a) else { unreachable!("región") };
        format!("nx_region_room({p}.r,(void**)&{p}.f0.p,&{p}.f0.c,{p}.f0.n,{n},sizeof({}))", self.c(*e))
    }

    fn fill<'a>(&mut self, items: impl Iterator<Item = (String, &'a Opnd, T)>) -> String {
        let (mut set, mut after) = (String::new(), String::new());
        for (at, o, t) in items {
            let v = self.val(o, t);
            let _ = write!(set, "{at}={};", v.text);
            after += &self.emptied(&v);
        }
        set + &after
    }

    #[allow(clippy::too_many_arguments)]
    /// Un fallo, después de los que tenían que haberse visto antes.
    fn fail(&self, last: String) -> String {
        if self.waiting.is_empty() { return last; }
        format!("{{{}{last}}}", self.waiting.iter().map(|w| w.2.as_str()).collect::<String>())
    }
    fn binary(&mut self, d: &str, op: Bin, x: &str, y: &str, right: &Opnd, t: T, at: &str) -> String {
        let sign = match op {
            Bin::Lt => "<", Bin::Le => "<=", Bin::Gt => ">", Bin::Ge => ">=", Bin::Eq => "==", Bin::Ne => "!=",
            Bin::WrapAdd | Bin::WrapSub | Bin::WrapMul | Bin::OverAdd | Bin::OverSub | Bin::OverMul => "",
            Bin::And => "&", Bin::Or => "|", Bin::Xor => "^", Bin::Shl => "<<", Bin::Shr => ">>",
            Bin::Add => "+", Bin::Sub => "-", Bin::Mul => "*", Bin::Div => "/", Bin::Rem => "%",
        };
        if matches!(op, Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge | Bin::Eq | Bin::Ne) { return format!("{d}={x}{sign}{y};"); }
        let TyDef::Int(k) = self.def(t) else {
            return match (op, self.def(t)) {
                (Bin::Rem, TyDef::F32) => format!("{d}=fmodf({x},{y});"),
                (Bin::Rem, _) => format!("{d}=fmod({x},{y});"),
                // MSVC rechaza dividir por un cero literal aunque sea decimal.
                (Bin::Div, _) if matches!(right, Opnd::Const(_)) => format!("{{{} by={y};{d}={x}/by;}}", self.c(t)),
                _ => format!("{d}={x}{sign}{y};"),
            };
        };
        let checked = |name: &str, verb: &str| format!("if(NX_UNLIKELY(nx_{name}_{}({x},{y},&{d}))){}", k.name(), self.fail(format!("nx_fail({at},\"desbordamiento al {verb}\");")));
        let known = match right { Opnd::Const(Const::Int(v)) => Some(*v), _ => None };
        if known == Some(0) && matches!(op, Bin::Div | Bin::Rem) { return format!("nx_fail({at},\"división por cero\");"); }
        let zero = if known.is_some_and(|v| v != 0) { String::new() } else { format!("if(NX_UNLIKELY({y}==0))nx_fail({at},\"división por cero\");") };
        let minus = k.signed() && known.is_none_or(|v| v == -1);
        let (c, n) = (int_c(*k), k.name());
        match op {
            // C calcula en `int` lo que es más corto que él: el tipo recorta lo que sobra.
            Bin::And | Bin::Or | Bin::Xor | Bin::Shl | Bin::Shr => format!("{d}=({c})({x}{sign}{y});"),
            // Sin signo la vuelta es la que se quiere; con signo, C no la promete. Escrito así, y no con la función que mira si se sale,
            // el compilador de C reconoce antes de qué cuenta se trata.
            Bin::WrapAdd | Bin::WrapSub | Bin::WrapMul => {
                let wide = if k.bits() == 64 { "nx_u64" } else { "uint32_t" };
                format!("{d}=({c})(({wide})({x}){}({wide})({y}));", match op { Bin::WrapAdd => "+", Bin::WrapSub => "-", _ => "*" })
            }
            Bin::OverAdd => format!("{{{c} r;{d}=nx_add_{n}({x},{y},&r);}}"),
            Bin::OverSub => format!("{{{c} r;{d}=nx_sub_{n}({x},{y},&r);}}"),
            Bin::OverMul => format!("{{{c} r;{d}=nx_mul_{n}({x},{y},&r);}}"),
            Bin::Add => checked("add", "sumar"),
            Bin::Sub => checked("sub", "restar"),
            Bin::Mul => checked("mul", "multiplicar"),
            Bin::Div => {
                let edge = if minus { format!("if(NX_UNLIKELY({y}==-1&&{x}=={}))nx_fail({at},\"desbordamiento al dividir\");", int_literal(*k, k.range().0)) } else { String::new() };
                format!("{zero}{edge}{d}={x}/{y};")
            }
            _ if minus => format!("{zero}{d}={y}==-1?0:{x}%{y};"),
            _ => format!("{zero}{d}={x}%{y};"),
        }
    }

    fn cast(&mut self, d: &str, to: T, x: &str, from: T, at: &str) -> String {
        match (self.def(from), self.def(to)) {
            (TyDef::Int(a), TyDef::Int(b)) => {
                let ((alo, ahi), (blo, bhi)) = (a.range(), b.range());
                let mut bad = vec![];
                if alo < blo { bad.push(format!("{x}<{}", int_literal(*a, blo))); }
                if ahi > bhi { bad.push(format!("{x}>{}", int_literal(*a, bhi))); }
                let check = if bad.is_empty() { String::new() } else {
                    format!("if(NX_UNLIKELY({}))nx_fail_cast_i({at},(nx_i64){x},{},\"{}\");", bad.join("||"), u8::from(*a == IntKind::U64), b.name())
                };
                format!("{check}{d}=({}){x};", int_c(*b))
            }
            (TyDef::F32 | TyDef::F64, TyDef::Int(k)) => {
                let (lo, hi) = k.range();
                let single = u8::from(matches!(self.def(from), TyDef::F32));
                format!(
                    "{{double v=trunc((double){x});if(NX_UNLIKELY(!(v>={}&&v<{})))nx_fail_cast_f({at},{x},{single},\"{}\");{d}=({})v;}}",
                    float_literal(lo as f64, false), float_literal((hi + 1) as f64, false), k.name(), int_c(*k)
                )
            }
            _ => format!("{d}=({}){x};", self.c(to)),
        }
    }
}

fn float_literal(v: f64, single: bool) -> String {
    let c = if single { "float" } else { "double" };
    if v.is_nan() { return format!("(({c})NAN)"); }
    let sign = if v.is_sign_negative() { "-" } else { "" };
    let size = v.abs();
    if size.is_infinite() || single && (size as f32).is_infinite() { return format!("(({c}){sign}INFINITY)"); }
    if single { format!("({sign}{:e}f)", size as f32) } else { format!("({sign}{size:e})") }
}
