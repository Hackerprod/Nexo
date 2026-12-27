//! Un programa grande en varios `.c`, para compilarlos a la vez y volver a compilar solo los que cambian.
//!
//! Cada función va al del archivo en que está escrita, y una de la biblioteca, al de quien la usa primero. Uno más,
//! el principal, lleva la biblioteca de C y el arranque. Lo que escribe `cgen.rs` es lo mismo que en un solo `.c`; aquí
//! se reparte: a cada uno se le copia lo que nombra y no es una función (tipos, textos, ayudas de un tipo), y de las
//! funciones de los demás solo la declaración.
//!
//! El texto de cada uno es la clave de lo ya compilado (`cache.rs`), así que no puede cambiar porque cambie otra cosa
//! del programa. Los números que `cgen.rs` pone en los nombres sí cambian: las funciones se llaman aquí por su archivo
//! y su nombre, y lo demás, por el orden en que sale.
use super::*;

/// Lo que se escribe por separado, con los nombres que declara.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Id { Forward(usize), Type(usize), Text(usize), Foreign(usize), Helper(usize), Func(usize), Extern(usize) }

pub(super) struct Split<'a> {
    pub pieces: &'a Pieces,
    /// Nombre escrito por `cgen.rs` -> qué es.
    pub names: HashMap<&'a str, Id>,
    /// Cómo se llama aquí cada función.
    pub stable: Vec<String>,
    pub externs: Vec<String>,
    /// Dónde se mira si hay código nuevo (`hot.rs`).
    pub hot: Option<&'a hot::Plan>,
    pub program: &'a Program,
}

/// Todos los `.c`, el principal delante. `None`: es pequeño y va mejor en uno.
pub fn units(p: &Program, limit: usize, hot: Option<&str>) -> Option<Vec<String>> {
    let _t = crate::times::part("escribir C");
    let plan = hot.map(|_| std::sync::Arc::new(hot::Plan::new(p)));
    let pieces = pieces(p, Start::Main, &[], false, plan.clone());
    let size: Vec<usize> = pieces.funcs.iter().map(|f| f.body.len()).collect();
    let total: usize = size.iter().sum();
    if total < 2 * limit { return None; }
    let mut homes = homes(p);
    let mut stable = stable_names(p, &homes);
    let (names, externs) = known(&pieces)?;
    // Lo que C llama para llegar a una closure, y lo que suelta un marco, van con su función.
    let mut used = HashSet::new();
    for f in &pieces.funcs[p.funcs.len()..] {
        let mut of = None;
        words(&f.body, |w, _| if let (None, Some(Id::Func(i))) = (of, names.get(w)) { of = Some(*i); });
        homes.push(of.map_or(0, |i| homes[i]));
        let mut name = format!("nt_{}", of.map_or(&f.name, |i| &stable[i]));
        while !used.insert(name.clone()) { name.push('_'); }
        stable.push(name);
    }
    let split = Split { pieces: &pieces, names, stable, externs, hot: plan.as_deref(), program: p };

    // A qué unidad va cada función. No depende del tamaño de los demás archivos mientras el programa no
    // llegue al doble: si dependiera, un cambio en uno los movería a todos.
    let mut by_file = vec![0usize; p.files.len()];
    for (f, s) in size.iter().enumerate() { by_file[home(&homes, f)] += s; }
    let groups = (total / limit).next_power_of_two() as u64;
    let mut parts: std::collections::BTreeMap<(u64, u64), Vec<usize>> = Default::default();
    for f in 0..pieces.funcs.len() {
        let file = home(&homes, f);
        let key = fnv(relative(p, file).as_bytes());
        let own = by_file[file] / limit;
        let part = if own < 2 { (0, key % groups) } else { (key, fnv(split.stable[f].as_bytes()) % own.next_power_of_two() as u64) };
        parts.entry(part).or_default().push(f);
    }
    let parts: Vec<Vec<usize>> = parts.into_values().collect();
    let (next, out) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![String::new(); parts.len() + 1]));
    std::thread::scope(|s| for _ in 0..threads().min(parts.len() + 1) { s.spawn(|| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if i > parts.len() { return; }
        let text = if i == 0 { split.main() } else { split.part(&parts[i - 1]) };
        out.lock().unwrap()[i] = text;
    }); });
    let mut out = out.into_inner().unwrap();
    // Aparte, porque el nombre cambia con cada letra del programa.
    if let (Some(plan), Some(id)) = (&plan, hot) {
        let list: String = plan.slots.iter().map(|f| hot::slot(p, *f, "extern ")).collect();
        let mut w = Writer { split: &split, out: format!("#define NX_UNIT\n{}{}{}\n{}", hot::BEFORE, pieces.threads(), split.files(true), CORE), names: HashMap::new(), lent: HashSet::new() };
        w.line(&(list + &hot::table(p, plan, id, "")), "");
        out.push(w.out);
    }
    Some(out)
}

/// Qué es cada nombre, y cómo se declara cada función de la biblioteca de C.
pub(super) fn known(pieces: &Pieces) -> Option<(HashMap<&str, Id>, Vec<String>)> {
    let mut names: HashMap<&str, Id> = HashMap::new();
    for (i, (name, _)) in pieces.forwards.iter().enumerate() { for n in name { names.insert(n, Id::Forward(i)); } }
    for (i, (name, _)) in pieces.strings.iter().enumerate() { names.insert(name, Id::Text(i)); }
    for (i, h) in pieces.helpers.iter().enumerate() { names.insert(&h.name, Id::Helper(i)); }
    for (i, (name, _)) in pieces.foreign.iter().enumerate() { names.insert(name, Id::Foreign(i)); }
    for (i, f) in pieces.funcs.iter().enumerate() { names.insert(&f.name, Id::Func(i)); }
    let mut externs = vec![];
    for n in &pieces.externs { externs.push(declaration(n)?); }
    for (i, n) in pieces.externs.iter().enumerate() { names.insert(n, Id::Extern(i)); }
    Some((names, externs))
}

pub fn threads() -> usize { std::thread::available_parallelism().map_or(2, usize::from) }

fn home(homes: &[u32], f: usize) -> usize { homes[f] as usize }
fn fnv(bytes: &[u8]) -> u64 { bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)) }

/// Un archivo, visto desde la carpeta del principal: así da igual desde dónde se compile.
fn relative(p: &Program, file: usize) -> &str {
    let main = p.funcs.get(p.main as usize).and_then(|f| f.locs.first()).map_or("", |l| &p.files[l.file as usize].0);
    let dir = &main[..main.rfind(['/', '\\']).map_or(0, |i| i + 1)];
    let name = &p.files[file].0;
    name.strip_prefix(dir).unwrap_or(name)
}

/// El archivo de cada función; el de una de la biblioteca es el de quien la llama primero.
fn homes(p: &Program) -> Vec<u32> {
    let ours: Vec<bool> = p.files.iter().map(|(name, _)| !name.starts_with("std/")).collect();
    let mut homes: Vec<Option<u32>> = p.funcs.iter().map(|f| f.locs.first().map(|l| l.file).filter(|f| ours[*f as usize])).collect();
    let mut todo: VecDeque<usize> = (0..homes.len()).filter(|f| homes[*f].is_some()).collect();
    while let Some(f) = todo.pop_front() {
        let made = |l: L| match p.types[p.funcs[f].locals[l as usize].ty as usize] { TyDef::Gen { func, .. } | TyDef::Closure { func, .. } => Some(func), _ => None };
        for i in &p.funcs[f].code {
            let to = match i { Inst::Call(_, g, _) | Inst::MakeFuture(_, g, ..) => Some(*g), Inst::MakeGen(l, _) | Inst::MakeClosure(l, _) => made(*l), _ => None };
            if let Some(g) = to && homes[g as usize].is_none() { homes[g as usize] = homes[f]; todo.push_back(g as usize); }
        }
    }
    homes.into_iter().map(|h| h.unwrap_or(0)).collect()
}

/// Un nombre para cada función que no depende de las de otros archivos.
fn stable_names(p: &Program, homes: &[u32]) -> Vec<String> {
    let (mut times, mut used) = (HashMap::<String, usize>::new(), HashSet::new());
    p.funcs.iter().enumerate().map(|(i, f)| {
        // `closure#12`: el número es el orden en todo el programa.
        let name: String = f.name.split('#').enumerate().map(|(k, s)| if k == 0 { s } else { s.trim_start_matches(|c: char| c.is_ascii_digit()) }).collect();
        let key = format!("{}\n{name}", relative(p, homes[i] as usize));
        let n = times.entry(key.clone()).or_default();
        *n += 1;
        let mut short = mangle(&name);
        short.truncate(48);
        let mut out = format!("nf_{short}_{:016x}", fnv(format!("{key}\n{n}").as_bytes()));
        while !used.insert(out.clone()) { out.push('_'); }
        out
    }).collect()
}

/// Cómo declara la biblioteca de C una de sus funciones, sin `static`.
pub(super) fn declaration(name: &str) -> Option<String> {
    let call = format!("{name}(");
    STD.lines().find_map(|l| {
        let l = l.strip_prefix("static ")?;
        let l = l.strip_prefix("inline ").unwrap_or(l);
        let at = l.find(&call).filter(|at| l[..*at].ends_with([' ', '*']) && !l[..*at].contains(['(', '=']))?;
        Some(l[..at + l[at..].find(')')? + 1].to_owned())
    })
}

impl Split<'_> {
    /// Lo que se copia en la unidad que lleva esas funciones y, si es la principal, ese texto.
    fn emit(&self, funcs: &[usize], extra: &str) -> String {
        let own: HashSet<usize> = funcs.iter().copied().collect();
        let (mut need, mut todo) = (BTreeSet::new(), vec![]);
        let ask = |text: &str, need: &mut BTreeSet<Id>, todo: &mut Vec<Id>| words(text, |w, _| if let Some(id) = self.names.get(w) && need.insert(*id) { todo.push(*id); });
        for f in funcs { let f = &self.pieces.funcs[*f]; ask(&f.signature, &mut need, &mut todo); ask(&f.body, &mut need, &mut todo); }
        ask(extra, &mut need, &mut todo);
        while let Some(id) = todo.pop() {
            match id {
                Id::Forward(i) => { if let Some(t) = self.pieces.forwards[i].0.iter().find_map(|n| self.pieces.types.get(n)) { need.insert(Id::Type(*t)); ask(&self.pieces.type_list[*t], &mut need, &mut todo); } }
                Id::Text(i) => ask(&self.pieces.strings[i].1, &mut need, &mut todo),
                Id::Foreign(i) => ask(&self.pieces.foreign[i].1, &mut need, &mut todo),
                Id::Helper(i) => { let h = &self.pieces.helpers[i]; ask(&h.signature, &mut need, &mut todo); ask(&h.body, &mut need, &mut todo); }
                Id::Func(i) => ask(&self.pieces.funcs[i].signature, &mut need, &mut todo),
                Id::Type(_) | Id::Extern(_) => {}
            }
        }
        let mut w = Writer { split: self, out: String::new(), names: HashMap::new(), lent: HashSet::new() };
        for id in &need {
            match id {
                Id::Forward(i) => w.line(&self.pieces.forwards[*i].1, ""),
                Id::Type(i) => w.line(&self.pieces.type_list[*i], ""),
                Id::Text(i) => w.line(&self.pieces.strings[*i].1, ""),
                Id::Foreign(i) => w.line(&self.pieces.foreign[*i].1, ""),
                Id::Helper(i) => w.line(&format!("static {}", self.pieces.helpers[*i].signature), ";"),
                Id::Func(i) => w.line(&self.pieces.funcs[*i].signature, ";"),
                Id::Extern(i) => w.line(&self.externs[*i], ";"),
            }
        }
        for id in &need { if let Id::Helper(i) = id { let h = &self.pieces.helpers[*i]; w.line(&format!("static {}", h.signature), ""); w.line(&h.body, ""); } }
        for f in own.iter().copied().collect::<BTreeSet<_>>() {
            if self.hot.is_some_and(|h| h.looks(f as F)) { w.line(&format!("nx_hot_slot NX_SLOT({});", self.pieces.funcs[f].name), ""); }
            let f = &self.pieces.funcs[f]; w.line(&f.signature, ""); w.line(&f.body, ""); }
        w.line(extra, "");
        w.out
    }
    /// Cómo se ve la lista de archivos.
    fn files(&self, there: bool) -> String {
        match (self.hot.is_some(), there) {
            (true, true) => "extern const char* const* nx_files;".into(),
            (true, false) => format!("{}const char* const* nx_files=nx_files0;\n", self.pieces.files.replacen("nx_files[]", "nx_files0[]", 1)),
            (false, true) => "extern const char* const nx_files[];".into(),
            (false, false) => self.pieces.files.replacen("static ", "", 1),
        }
    }
    fn part(&self, funcs: &[usize]) -> String {
        format!("#define NX_UNIT\n{}{}{}\n#include <stdbool.h>\n{CORE}extern NX_LOCAL nx_u64 nx_caller;\n{}", if self.hot.is_some() { hot::BEFORE } else { "" }, self.pieces.threads(), self.files(true), self.emit(funcs, ""))
    }
    fn main(&self) -> String {
        let mut out = format!("#define NX_UNITS\n{}{}{}{CORE}NX_LOCAL nx_u64 nx_caller;\n", if self.hot.is_some() { hot::BEFORE } else { "" }, self.pieces.threads(), self.files(false));
        for n in &self.pieces.externs { let _ = writeln!(out, "#define NX_USE_{}", n.trim_start_matches("nx_")); }
        // Lo que llaman las demás deja de ser solo de esta.
        for l in STD.split_inclusive('\n') {
            let shared = l.starts_with("static ") && l.find('(').is_some_and(|at| self.pieces.externs.contains(l[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap()));
            let l = if shared { let l = &l["static ".len()..]; l.strip_prefix("inline ").unwrap_or(l) } else { l };
            out.push_str(l);
        }
        if self.hot.is_some() { out += "extern nx_hot_slot* const nx_hot_all[];extern const nx_hot_run nx_hot_mine[];extern const char nx_hot_id[];\n"; }
        // Con lo demás, para que antes vaya declarado lo que nombra de las librerías de C.
        let host = if self.hot.is_some() { hot::host(self.program, &self.pieces.externs) } else { String::new() };
        out + &self.emit(&[], &format!("{host}{}static int nx_program(void){{{}{}}}", self.pieces.checks, if self.hot.is_some() { hot::START } else { "" }, self.pieces.entry))
    }
}

/// Escribe trozos de C cambiando los nombres del programa por los de esta unidad.
pub(super) struct Writer<'a> { pub split: &'a Split<'a>, pub out: String, pub names: HashMap<String, usize>, /** De la biblioteca de C, las que presta el ejecutable (`hot.rs`). */ pub lent: HashSet<usize> }
impl Writer<'_> {
    pub fn line(&mut self, text: &str, end: &str) {
        let mut from = 0;
        words(text, |w, at| {
            let Some(id) = self.split.names.get(w) else { return };
            self.out.push_str(&text[from..at]);
            from = at + w.len();
            match id {
                Id::Func(i) => self.out.push_str(&self.split.stable[*i]),
                Id::Extern(i) if self.lent.contains(i) => { self.out.push_str("nxh_"); self.out.push_str(&w[3..]); }
                Id::Extern(_) | Id::Foreign(_) => self.out.push_str(w),
                _ => { let next = self.names.len(); let n = *self.names.entry(w.to_owned()).or_insert(next); let _ = write!(self.out, "nu_{n}"); }
            }
        });
        self.out.push_str(&text[from..]);
        self.out.push_str(end);
        if !self.out.ends_with('\n') { self.out.push('\n'); }
    }
}

/// Cada palabra de un texto en C que pueda ser un nombre nuestro, y dónde empieza. Lo que va entre comillas no cuenta.
pub(super) fn words<'t>(text: &'t str, mut each: impl FnMut(&'t str, usize)) {
    let b = text.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'\'') => { i += 1; while i < b.len() && b[i] != q { i += 1 + usize::from(b[i] == b'\\'); } i += 1; }
            c if word(c) => {
                let from = i;
                while i < b.len() && word(b[i]) { i += 1; }
                if matches!(c, b'n' | b'e' | b'f' | b's' | b'd' | b'G' | b'K' | b'P' | b'Q' | b'S') && i - from > 1 { each(&text[from..i], from); }
            }
            _ => i += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Una función de la biblioteca de C que aquí no se encuentre dejaría los programas que la usan en un solo `.c`.
    #[test]
    fn every_library_function_is_found() {
        let declared = crate::stdlib::MODULES.iter().flat_map(|m| m.1.split("@extern(\"").skip(1)).map(|r| r.split('"').next().unwrap())
            // Las que son una instrucción del lenguaje intermedio no se llaman.
            .filter(|n| !include_str!("../lower.rs").contains(&format!("(\"{n}\", [")) && crate::raw::op(n).is_none());
        let missing: Vec<_> = declared.chain(["drop_RawFile", "drop_RawDir", "drop_RawSocket", "drop_RawProcess", "drop_MockResource"]).filter(|n| declaration(&format!("nx_{n}")).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    /// Una variable `static` de `nx_core.h` sería otra en cada `.c`.
    #[test]
    fn the_state_of_the_core_is_shared() {
        for l in CORE.lines().filter(|l| l.trim_start().starts_with("static ") && !l.contains("const") && !l.contains("typedef")) {
            assert!(l.contains('('), "ponle NX_STATE en vez de `static`: {l}");
        }
    }
}
