//! Cambiar un tipo con valores vivos (F0-D17 §7, H3): qué tipos cambian de un programa al siguiente, cómo se convierte un valor de cada uno, y
//! dónde sigue cada función que los usa. Aquí no se toca ningún valor: eso lo hacen `interp/alive.rs` y `rt/nx_alive.h`.
//!
//! Un tipo se reconoce por su nombre entero. Lo que lleva dentro uno que cambia (una lista suya, una función con una variable suya) cambia con él: es
//! lo `touched`. Lo demás conserva su número y no se entera.
use crate::hot::{Entry, closes, link_at, needed, parts};
use crate::ir::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Cómo pasa un valor de un tipo al que hay ahora con su nombre.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// Como estaba; puede cambiar lo que lleva dentro.
    Same,
    /// De qué campo de antes sale cada uno, y cuáles sobran.
    Fields(Vec<usize>, Vec<usize>),
    /// Cuál es ahora cada variante; `Err`, por qué no hay ninguna.
    Tags(Vec<Result<u32, String>>),
    /// La función de un `reload.Upgrade`.
    Upgrade(F),
    /// No se puede, y por qué.
    No(String),
}

/// Dónde está parada una función.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum At { /** Sin empezar. */ Start, /** A punto de hacer esa instrucción. */ Here, /** En mitad de la instrucción anterior a esa. */ After }

/// Por dónde sigue en la función nueva.
#[derive(Clone, Debug)]
pub enum Way { /** Donde estaba, con los mismos locales. */ Same, To(Entry) }

/// Qué locales importan todavía desde un punto.
#[derive(Default)]
pub struct Alive { pub reads: HashSet<L>, pub drops: HashSet<L> }
impl Alive { pub fn has(&self, l: L) -> bool { self.reads.contains(&l) || self.drops.contains(&l) } }

pub struct Plan {
    pub old: Arc<Program>,
    pub new: Arc<Program>,
    pub past: BTreeMap<F, F>,
    /// El número que tiene ahora cada tipo de antes.
    pub now: Vec<T>,
    /// ¿Lleva dentro algo que cambia? Por el número de antes.
    pub touched: Vec<bool>,
    /// De los que cambian y tienen nombre.
    pub how: HashMap<T, How>,
    /// Los que alguien ha cambiado, para decirlo.
    pub names: Vec<String>,
    ways: Mutex<HashMap<(F, usize, At), Arc<Result<Way, String>>>>,
    alive: Mutex<HashMap<(F, usize), Arc<Alive>>>,
}

pub fn short(name: &str) -> &str { let end = name.find('<').unwrap_or(name.len()); name[..end].rsplit('.').next().unwrap_or(name) }

/// Los datos de una variante que cambian de nombre o de orden: pasarlos por su sitio los confundiría. Ponerles nombre, o quitárselo, no cambia nada.
fn renamed(from: Option<&Vec<String>>, to: Option<&Vec<String>>) -> Option<String> {
    let (from, to) = (from?, to?);
    if from.is_empty() || to.is_empty() { return None; }
    from.iter().zip(to).find(|(a, b)| a != b).map(|(a, b)| format!("donde iba `{a}` va `{b}`"))
}

/// Los tipos que llevan dentro alguno de `seeds`.
pub fn spread(p: &Program, seeds: HashSet<T>) -> Vec<bool> {
    let mut on: Vec<bool> = (0..p.types.len()).map(|t| seeds.contains(&(t as T))).collect();
    loop {
        let mut again = false;
        for (t, d) in p.types.iter().enumerate() {
            if on[t] { continue; }
            let mut any = false;
            parts(&mut d.clone(), &mut |x| any |= on[*x as usize]);
            if let TyDef::Gen { func, .. } = d { any |= p.funcs[*func as usize].locals.iter().any(|l| on[l.ty as usize]); }
            if any { on[t] = true; again = true; }
        }
        if !again { return on; }
    }
}

impl Plan {
    pub fn new(old: Arc<Program>, new: Arc<Program>, past: BTreeMap<F, F>, now: Vec<T>, touched: Vec<bool>, names: Vec<String>, written: &dyn Fn(&str) -> String) -> Self {
        let mut plan = Plan { old, new, past, now, touched, how: HashMap::new(), names, ways: Mutex::default(), alive: Mutex::default() };
        let mut how = HashMap::new();
        for t in 0..plan.old.types.len() as T {
            if !plan.touched[t as usize] || !matches!(plan.old.types[t as usize], TyDef::Struct { .. } | TyDef::Enum { .. }) || plan.now[t as usize] == t { continue; }
            how.insert(t, plan.find(t, written));
        }
        plan.how = how;
        plan
    }
    fn find(&self, t: T, written: &dyn Fn(&str) -> String) -> How {
        let to = self.now[t as usize];
        // La clave de un `Map` está donde dice su hash.
        if let TyDef::Struct { name, fields, .. } = &self.old.types[t as usize] && name == "Pair" && self.old.names[t as usize].starts_with("std.") && self.touched[fields[0].1 as usize] {
            return How::No("es la clave de un `Map`, y su sitio depende de lo que lleva".into());
        }
        let auto = match (&self.old.types[t as usize], &self.new.types[to as usize]) {
            (TyDef::Struct { fields: a, .. }, TyDef::Struct { fields: b, .. }) => {
                let from: Result<Vec<usize>, String> = b.iter().map(|(n, x)| match a.iter().position(|f| f.0 == *n) {
                    Some(i) if self.now[a[i].1 as usize] == *x => Ok(i),
                    Some(_) => Err(format!("`{n}` tiene otro tipo")),
                    None => Err(format!("`{n}` es un campo nuevo")),
                }).collect();
                match from {
                    Ok(from) if from.len() == a.len() && from.iter().enumerate().all(|(i, k)| i == *k) => return How::Same,
                    Ok(from) => {
                        let gone: Vec<usize> = (0..a.len()).filter(|i| !from.contains(i)).collect();
                        let bad = gone.iter().find_map(|i| { let (n, t) = &a[*i]; if self.own_close(*t) { Some(format!("sobra `{n}`, y se cierra con código de su tipo")) } else if self.touched[*t as usize] && closes(&self.old.types, *t) { Some(format!("sobra `{n}`, que hay que cerrar, y su tipo también cambia: hazlo en dos veces")) } else { None } });
                        match bad { Some(e) => Err(e), None => Ok(How::Fields(from, gone)) }
                    }
                    Err(e) => Err(e),
                }
            }
            (TyDef::Enum { variants: a, labels: from, .. }, TyDef::Enum { variants: b, labels: to, .. }) => {
                let tags: Vec<Result<u32, String>> = a.iter().enumerate().map(|(i, (n, x))| {
                    let Some(k) = b.iter().position(|v| v.0 == *n) else { return Err(format!("la variante `{n}` ya no está")) };
                    if x.len() != b[k].1.len() || x.iter().zip(&b[k].1).any(|(x, y)| self.now[*x as usize] != *y) { return Err(format!("la variante `{n}` lleva otra cosa")); }
                    if let Some(e) = renamed(from.get(i), to.get(k)) { return Err(format!("en la variante `{n}`, {e}")); }
                    Ok(k as u32)
                }).collect();
                if tags.iter().enumerate().all(|(i, k)| *k == Ok(i as u32)) { return How::Same; }
                match tags.iter().find_map(|k| k.as_ref().err()) { Some(e) => Err(e.clone()), None => Ok(How::Tags(tags)) }
            }
            _ => Err("es otra clase de tipo".into()),
        };
        // Lo que alguien ha escrito a propósito manda.
        let mut unlike = None;
        for (from, _, f) in self.new.upgrades.iter().filter(|u| u.1 == to) {
            match self.alike(t, *from, &mut HashSet::new()) {
                Ok(()) => return match self.fit(t, to) { Ok(()) => How::Upgrade(*f), Err(e) => How::No(e) },
                Err(e) => unlike = Some(format!("`{}` no es igual al `{}` que está en marcha: {e}", short(&self.new.names[*from as usize]), short(&self.old.names[t as usize]))),
            }
        }
        let why = match auto { Ok(h) => return h, Err(e) => unlike.unwrap_or(e) };
        // Con una variante de menos, los valores de las demás sí pasan.
        if let (TyDef::Enum { variants: a, labels: from, .. }, TyDef::Enum { variants: b, labels: to, .. }) = (&self.old.types[t as usize], &self.new.types[to as usize]) {
            let ask = self.ask(t, written);
            return How::Tags(a.iter().enumerate().map(|(i, (n, x))| match b.iter().position(|v| v.0 == *n) {
                Some(k) if let Some(e) = renamed(from.get(i), to.get(k)) => Err(format!("en la variante `{n}`, {e}{ask}")),
                Some(k) if x.len() == b[k].1.len() && x.iter().zip(&b[k].1).all(|(x, y)| self.now[*x as usize] == *y) => Ok(k as u32),
                Some(_) => Err(format!("la variante `{n}` lleva otra cosa{ask}")),
                None => Err(format!("la variante `{n}` ya no está{ask}")),
            }).collect());
        }
        How::No(format!("{why}{}", self.ask(t, written)))
    }
    /// Lo que hay que escribir para que se pueda. `written`: cómo estaba escrito un tipo.
    fn ask(&self, t: T, written: &dyn Fn(&str) -> String) -> String {
        // También los que lleva dentro y cambian, con el nombre de antes.
        let (mut all, mut left, mut seen) = (vec![], vec![t], HashSet::new());
        while let Some(t) = left.pop() {
            if !self.touched[t as usize] || !seen.insert(t) { continue; }
            let d = &self.old.types[t as usize];
            let name = short(&self.old.names[t as usize]).to_owned();
            if matches!(d, TyDef::Struct { .. } | TyDef::Enum { .. }) && !self.old.names[t as usize].starts_with("std.") && !all.contains(&name) { all.push(name); }
            parts(&mut d.clone(), &mut |x| left.push(*x));
        }
        let Some(n) = all.first().cloned() else { return String::new() };
        let old = |text: &str| {
            let (mut out, mut word) = (String::new(), String::new());
            for c in text.chars().chain(['\n']) {
                if c.is_alphanumeric() || c == '_' { word.push(c); continue; }
                out += &word;
                if all.contains(&word) { out += "V1"; }
                word.clear();
                out.push(c);
            }
            out.trim_end().to_owned()
        };
        let before: String = all.iter().map(|n| format!("    {}\n", old(&written(n)))).collect();
        format!(". Di cómo se pasa del de antes al de ahora, con `use std.reload`:\n{before}    impl reload.Upgrade<{n}V1> for {n} {{\n        fn Upgrade(old: view {n}V1) -> Result<{n}, String> with no_block, no_suspend, no_io {{ return Ok({n}(…)); }}\n    }}")
    }
    /// ¿Tiene dentro algo que puede tener otro a la vez?
    pub fn shares(&self, t: T) -> bool { self.inside(&self.old, t, &|d| matches!(d, TyDef::Shared(_) | TyDef::Common(_))) }
    /// ¿Lo cierra código de su tipo, o una tarea a medias?
    fn own_close(&self, t: T) -> bool { self.inside(&self.old, t, &|d| matches!(d, TyDef::Struct { close: true, .. } | TyDef::Enum { close: true, .. } | TyDef::Gen { .. } | TyDef::Future(_) | TyDef::Handle { .. })) }
    /// ¿Lleva dentro un tipo así?
    fn inside(&self, p: &Program, t: T, what: &dyn Fn(&TyDef) -> bool) -> bool {
        let (mut seen, mut left) = (HashSet::new(), vec![t]);
        while let Some(t) = left.pop() {
            if !seen.insert(t) { continue; }
            let d = &p.types[t as usize];
            if what(d) { return true; }
            parts(&mut d.clone(), &mut |x| left.push(*x));
        }
        false
    }
    /// ¿Se puede pasar por un `Upgrade`? El valor de antes sigue entero hasta el final, así que durante un momento hay dos.
    fn fit(&self, t: T, to: T) -> Result<(), String> {
        if closes(&self.old.types, t) { return Err("lleva dentro algo que hay que cerrar, y no puede haber dos: con `reload.Upgrade` no se puede; quita, añade una variante o cambia de orden, que se hace solo".into()); }
        let view = |d: &TyDef| matches!(d, TyDef::Slice(_)) || matches!(d, TyDef::Closure { caps, .. } if caps.iter().any(|c| c.1 == CapMode::Ref));
        if self.inside(&self.old, t, &view) || self.inside(&self.new, to, &view) { return Err("lleva dentro algo prestado de otro valor".into()); }
        let mut left = vec![t];
        let mut seen = HashSet::new();
        while let Some(t) = left.pop() {
            if !seen.insert(t) { continue; }
            let d = &self.old.types[t as usize];
            if let TyDef::Shared(x) | TyDef::Common(x) | TyDef::Raw(x) | TyDef::Regional(x) = d && self.touched[*x as usize] { return Err("comparte con otros un valor que también cambia: cambia primero uno y después el otro".into()); }
            parts(&mut d.clone(), &mut |x| left.push(*x));
        }
        Ok(())
    }
    /// ¿Es `n`, del programa nuevo, igual que `o`, el que está en marcha? El nombre puede ser otro si `o` cambia.
    fn alike(&self, o: T, n: T, seen: &mut HashSet<(T, T)>) -> Result<(), String> {
        if !self.touched[o as usize] { return if self.now[o as usize] == n { Ok(()) } else { Err("lleva otro tipo".into()) }; }
        if !seen.insert((o, n)) { return Ok(()); }
        match (&self.old.types[o as usize], &self.new.types[n as usize]) {
            (TyDef::Struct { name: a, fields: x, close: c }, TyDef::Struct { name: b, fields: y, close: d }) => {
                if a != b && self.old.names[o as usize].starts_with("std.") { return Err(format!("lleva `{b}` en vez de `{a}`")); }
                if c != d { return Err("uno se cierra solo y el otro no".into()); }
                for (i, f) in x.iter().enumerate() {
                    let Some(g) = y.get(i) else { return Err(format!("le falta `{}`", f.0)) };
                    if f.0 != g.0 { return Err(format!("donde tiene `{}` va `{}`", g.0, f.0)); }
                    self.alike(f.1, g.1, seen).map_err(|e| format!("en `{}`, {e}", f.0))?;
                }
                if y.len() > x.len() { return Err(format!("le sobra `{}`", y[x.len()].0)); }
                Ok(())
            }
            (TyDef::Enum { name: a, variants: x, labels: from, close: c }, TyDef::Enum { name: b, variants: y, labels: to, close: d }) => {
                if a != b && self.old.names[o as usize].starts_with("std.") { return Err(format!("lleva `{b}` en vez de `{a}`")); }
                if c != d || x.len() != y.len() { return Err("no tiene las mismas variantes".into()); }
                for (i, (f, g)) in x.iter().zip(y).enumerate() {
                    if f.0 != g.0 || f.1.len() != g.1.len() { return Err(format!("donde tiene `{}` va `{}`", g.0, f.0)); }
                    if let Some(e) = renamed(to.get(i), from.get(i)) { return Err(format!("en `{}`, {e}", f.0)); }
                    for (a, b) in f.1.iter().zip(&g.1) { self.alike(*a, *b, seen).map_err(|e| format!("en `{}`, {e}", f.0))?; }
                }
                Ok(())
            }
            (TyDef::List(a), TyDef::List(b)) | (TyDef::Shared(a), TyDef::Shared(b)) | (TyDef::Common(a), TyDef::Common(b)) => self.alike(*a, *b, seen),
            (TyDef::Array(a, m), TyDef::Array(b, n)) if m == n => self.alike(*a, *b, seen),
            _ => Err("lleva otro tipo".into()),
        }
    }

    pub fn uses(&self, f: F) -> bool { self.old.funcs[f as usize].locals.iter().any(|l| self.touched[l.ty as usize]) }
    /// Qué locales de `f` importan desde `pc`.
    pub fn alive(&self, f: F, pc: usize) -> Arc<Alive> {
        let mut all = self.alive.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        all.entry((f, pc)).or_insert_with(|| { let (reads, drops) = needed(&self.old.funcs[f as usize], &[pc]).remove(&pc).expect("el punto"); Arc::new(Alive { reads, drops }) }).clone()
    }
    /// Dónde sigue `f`, que está parada en `pc`, en la función de ahora.
    pub fn way(&self, f: F, pc: usize, at: At) -> Arc<Result<Way, String>> {
        let mut all = self.ways.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        all.entry((f, pc, at)).or_insert_with(|| Arc::new(self.look(f, pc, at))).clone()
    }
    /// ¿Van paso a paso igual, con los mismos locales?
    pub fn aligned(&self, old: &Func, new: &Func) -> bool {
        let kind = |a: &Local, b: &Local| self.now[a.ty as usize] == b.ty && a.is_ref == b.is_ref;
        old.locals.len() == new.locals.len() && old.code.len() == new.code.len() && old.locals.iter().zip(&new.locals).all(|(a, b)| kind(a, b)) && old.code.iter().zip(&new.code).all(|(a, b)| same_step(a, b))
    }
    fn look(&self, f: F, pc: usize, at: At) -> Result<Way, String> {
        let Some(to) = self.past.get(&f) else { return Err("ya no está en el programa nuevo, o es otra".into()) };
        // El código de antes, llamando ya a lo de ahora.
        let (old, new) = (&self.new.funcs[f as usize], &self.new.funcs[*to as usize]);
        if self.aligned(old, new) { return Ok(Way::Same); }
        link_at(old, new, &|t| self.now[t as usize], pc, at).map(Way::To)
    }
}

/// ¿Hacen lo mismo con los mismos locales y saltan a lo mismo? Puede cambiar con qué constante, qué operación o qué campo.
fn same_step(a: &Inst, b: &Inst) -> bool {
    if std::mem::discriminant(a) != std::mem::discriminant(b) || a.dst() != b.dst() { return false; }
    let uses = |x: &Inst| { let mut v = vec![]; x.places(&mut |p, only| v.push((p.base, p.proj.len(), only))); if let Inst::Drop(p) = x { v.push((p.base, p.proj.len(), true)); } v };
    if uses(a) != uses(b) { return false; }
    match (a, b) {
        (Inst::Jump(x), Inst::Jump(y)) => x == y,
        (Inst::Br(_, x, y), Inst::Br(_, z, w)) => (x, y) == (z, w),
        (Inst::Call(_, f, _), Inst::Call(_, g, _)) | (Inst::MakeFuture(_, f, ..), Inst::MakeFuture(_, g, ..)) => f == g,
        (Inst::CallExt(_, f, _), Inst::CallExt(_, g, _)) => f == g,
        (Inst::CallC(_, f, _), Inst::CallC(_, g, _)) => f == g,
        _ => true,
    }
}
