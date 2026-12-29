//! Proyectos y dependencias locales (F0-D13 §11): `nexo.toml` dice qué paquete es y de qué otros
//! depende, y `nexo.lock`, qué versión de cada uno se usa.
//!
//! Leer el grafo no escribe nada. Solo `settle`, que llaman las órdenes, toca `nexo.lock`.
use crate::ast::{Decl, Ident, Span};
use crate::check::Rejected;
use crate::diag::{Diag, R};
use crate::toml::{self, Kind, Value, quote};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = "nexo.toml";
pub const LOCK: &str = "nexo.lock";
const EXAMPLE: &str = "así: `geometria = { path = \"../geometria\" }`";

/// Un texto del manifiesto y dónde está.
type Said = (String, Span);
struct Dep { alias: Ident, path: Said, version: Option<Said> }
struct Manifest { name: Said, version: Said, root: Said, deps: Vec<Dep> }

/// Un paquete del grafo.
#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// Su carpeta, como la escribiría quien da la orden.
    pub dir: PathBuf,
    /// La misma carpeta, sin enlaces ni otras formas de decirla: es su identidad.
    pub id: PathBuf,
    /// Su archivo principal.
    pub root: PathBuf,
    /// Con qué nombre llama a cada dependencia, y cuál es.
    pub deps: Vec<(String, usize)>,
}
/// El proyecto, que va el primero, y todo lo que usa, directa o indirectamente.
#[derive(Clone, Debug)]
pub struct Graph { pub packages: Vec<Package> }

// ---- Rutas ----

/// Quita los `.` y resuelve los `..` que se pueden.
pub fn clean(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => { out.pop(); }
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::RootDir)) => {}
            c => out.push(c),
        }
    }
    out
}
/// `to` vista desde `from`. Si están en discos distintos, entera.
fn relative(from: &Path, to: &Path) -> PathBuf {
    let whole = |p: &Path| clean(&std::path::absolute(if p.as_os_str().is_empty() { Path::new(".") } else { p }).unwrap_or_else(|_| p.into()));
    let (from, to) = (whole(from), whole(to));
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 { return to; }
    a[same..].iter().map(|_| Component::ParentDir).chain(b[same..].iter().copied()).collect()
}
fn slashes(p: &Path) -> String { let s = p.to_string_lossy().replace('\\', "/"); if s.is_empty() { ".".into() } else { s } }
/// Una carpeta para un mensaje.
fn shown(p: &Path) -> String { if p.as_os_str().is_empty() { ".".into() } else { p.display().to_string() } }

/// La carpeta del proyecto en que está `path`, un archivo o una carpeta: la suya o la primera hacia
/// arriba que tenga un `nexo.toml`.
pub fn find(path: &Path) -> Option<PathBuf> {
    let start = if path.as_os_str().is_empty() || path.is_dir() { path } else { path.parent()? };
    let whole = clean(&std::path::absolute(if start.as_os_str().is_empty() { Path::new(".") } else { start }).ok()?);
    let found = whole.ancestors().find(|d| d.join(MANIFEST).is_file())?;
    Some(if path.is_absolute() { found.into() } else { relative(Path::new(""), found) })
}

// ---- nexo.toml ----

fn name_error(n: &str) -> Option<String> {
    let good = n.starts_with(|c: char| c.is_ascii_lowercase()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if good && n != "std" && !crate::lex::KEYWORDS.contains(&n) { return None; }
    let better: String = n.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Some(if better != n && name_error(&better).is_none() { format!("en minúsculas, con números y `_`: `{better}`") } else if good { format!("`{n}` ya significa algo en Nexo: elige otro") } else { "en minúsculas, con números y `_`, como `mi_juego`".into() })
}
fn is_version(v: &str) -> bool {
    let (numbers, tag) = v.split_once('-').map_or((v, None), |(a, b)| (a, Some(b)));
    let parts: Vec<_> = numbers.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| p.len() < 10 && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && (*p == "0" || !p.starts_with('0')))
        && tag.is_none_or(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')))
}

fn bad(s: Span, msg: impl Into<String>) -> Box<Diag> { Diag::new(0, s.start, s.end, "NX-E0002", msg) }
fn text(k: &Ident, v: &Value) -> R<Said> {
    match &v.kind { Kind::Text(t) => Ok((t.clone(), v.span)), _ => Err(bad(v.span, format!("`{}` es un texto: va entre comillas", k.name))) }
}

impl Manifest {
    fn parse(src: &str) -> R<Self> {
        let tables = toml::parse(src)?;
        if let Some((k, _)) = tables[0].entries.first() { return Err(bad(k.span, format!("`{}` va dentro de `[package]` o de `[dependencies]`", k.name))); }
        let (mut package, mut deps) = (None, vec![]);
        for t in &tables[1..] {
            let names: Vec<_> = t.name.iter().map(|n| n.name.as_str()).collect();
            match names[..] {
                ["package"] if !t.many => package = Some(t),
                ["dependencies"] if !t.many => for (k, v) in &t.entries {
                    let Kind::Table(e) = &v.kind else { return Err(bad(v.span, format!("falta decir en qué carpeta está `{}`", k.name)).help(EXAMPLE)) };
                    deps.push(Self::dep(k, v.span, e)?);
                },
                ["dependencies", _] if !t.many => deps.push(Self::dep(&t.name[1], t.span, &t.entries)?),
                _ => return Err(bad(t.span, format!("no existe la tabla `{}`", names.join("."))).help("las de `nexo.toml` son `[package]` y `[dependencies]`")),
            }
        }
        for (i, d) in deps.iter().enumerate() {
            if deps[..i].iter().any(|x| x.alias.name == d.alias.name) { return Err(bad(d.alias.span, format!("`{}` está dos veces", d.alias.name))); }
        }
        let Some(t) = package else { return Err(bad(Span::default(), "falta la tabla `[package]`").help("con `name = \"mi_programa\"`, `version = \"0.1.0\"` y `root = \"main.n\"`")) };
        let (mut name, mut version, mut root) = (None, None, None);
        for (k, v) in &t.entries {
            *match k.name.as_str() {
                "name" => &mut name,
                "version" => &mut version,
                "root" => &mut root,
                _ => return Err(bad(k.span, format!("`[package]` no lleva `{}`", k.name)).help("lleva `name`, `version` y `root`")),
            } = Some(text(k, v)?);
        }
        let need = |x: Option<Said>, line: &str| x.ok_or_else(|| bad(t.span, format!("falta `{line}` en `[package]`")));
        let (name, version, root) = (need(name, "name = \"mi_programa\"")?, need(version, "version = \"0.1.0\"")?, need(root, "root = \"main.n\"")?);
        if let Some(why) = name_error(&name.0) { return Err(bad(name.1, format!("`{}` no puede ser el nombre de un paquete", name.0)).help(why)); }
        if !is_version(&version.0) { return Err(bad(version.1, format!("`{}` no es una versión", version.0)).help("son tres números, como `1.4.0`")); }
        let inside = Path::new(&root.0).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if !inside || !root.0.ends_with(".n") { return Err(bad(root.1, "`root` es el archivo principal, un `.n` de esta carpeta").help("por ejemplo `root = \"main.n\"`")); }
        Ok(Self { name, version, root, deps })
    }
    fn dep(alias: &Ident, at: Span, entries: &[(Ident, Value)]) -> R<Dep> {
        if let Some(why) = name_error(&alias.name) { return Err(bad(alias.span, format!("`{}` no puede ser el nombre de una dependencia", alias.name)).help(why)); }
        let (mut path, mut version) = (None, None);
        for (k, v) in entries {
            match k.name.as_str() {
                "path" => path = Some(text(k, v)?),
                "version" => version = Some(text(k, v)?),
                _ => return Err(bad(k.span, format!("una dependencia no lleva `{}`", k.name)).help("lleva `path`, y `version` si quieres exigir una")),
            }
        }
        if let Some(v) = &version && !is_version(&v.0) { return Err(bad(v.1, format!("`{}` no es una versión", v.0)).help("aquí se pide una exacta, como `1.4.0`")); }
        let Some(path) = path else { return Err(bad(at, format!("falta decir en qué carpeta está `{}`", alias.name)).help(EXAMPLE)) };
        Ok(Dep { alias: alias.clone(), path, version })
    }
}

/// Un archivo de texto y cómo se enseña su nombre.
struct Source { name: String, text: String }
impl Source {
    fn read(path: &Path) -> Result<Self, Rejected> {
        let name = path.display().to_string();
        match std::fs::read(path).map(String::from_utf8) {
            Ok(Ok(t)) => Ok(Self { name, text: t.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(t) }),
            Ok(Err(_)) => Err((vec![(name, String::new())], vec![*Diag::new(0, 0, 0, "NX-E0004", "no es texto UTF-8")])),
            Err(e) => Err((vec![(name, String::new())], vec![*Diag::new(0, 0, 0, "NX-E0004", format!("no puedo leerlo: {e}"))])),
        }
    }
    fn reject(&self, d: Box<Diag>) -> Rejected { (vec![(self.name.clone(), self.text.clone())], vec![*d]) }
}

/// Solo el archivo principal del proyecto de esa carpeta y el nombre del proyecto.
pub fn main_file(dir: &Path) -> Result<(PathBuf, String), Rejected> {
    let src = Source::read(&dir.join(MANIFEST))?;
    let m = Manifest::parse(&src.text).map_err(|e| src.reject(e))?;
    let root = clean(&dir.join(&m.root.0));
    if !root.is_file() { return Err(src.reject(Diag::new(0, m.root.1.start, m.root.1.end, "NX-E1321", format!("no existe el archivo principal, {}", root.display())))); }
    Ok((root, m.name.0))
}

// ---- El grafo ----

/// El grafo del proyecto de `dir`.
pub fn graph(dir: &Path) -> Result<Graph, Rejected> {
    let src = Source::read(&dir.join(MANIFEST))?;
    let mut g = Graph { packages: vec![] };
    g.add(dir.into(), src, &mut vec![])?;
    Ok(g)
}

impl Graph {
    fn add(&mut self, dir: PathBuf, src: Source, open: &mut Vec<usize>) -> Result<usize, Rejected> {
        let m = Manifest::parse(&src.text).map_err(|e| src.reject(e))?;
        let root = clean(&dir.join(&m.root.0));
        if !root.is_file() { return Err(src.reject(Diag::new(0, m.root.1.start, m.root.1.end, "NX-E1321", format!("no existe el archivo principal, {}", root.display())))); }
        let id = std::fs::canonicalize(if dir.as_os_str().is_empty() { Path::new(".") } else { &dir }).unwrap_or_else(|_| dir.clone());
        let me = self.packages.len();
        self.packages.push(Package { name: m.name.0, version: m.version.0, dir: dir.clone(), id, root, deps: vec![] });
        open.push(me);
        for d in m.deps {
            let fail = |s: Span, code, msg: String, help: String| src.reject(Diag::new(0, s.start, s.end, code, msg).help(help));
            let raw = dir.join(&d.path.0);
            let short = clean(&raw);
            // `a/enlace/..` no siempre es `a`.
            let folder = if short.as_os_str().is_empty() || std::fs::canonicalize(&short).ok() == std::fs::canonicalize(&raw).ok() { short } else { raw };
            let real = if folder.as_os_str().is_empty() { Path::new(".") } else { &folder };
            if !real.is_dir() {
                let help = if real.is_file() { "`path` es la carpeta donde está su `nexo.toml`, no un archivo" } else { "la ruta parte de la carpeta de este `nexo.toml`" };
                return Err(fail(d.path.1, "NX-E1321", format!("no existe la carpeta de `{}`: {}", d.alias.name, shown(&folder)), help.into()));
            }
            if !folder.join(MANIFEST).is_file() {
                return Err(fail(d.path.1, "NX-E1321", format!("en {} no hay ningún `nexo.toml`", shown(&folder)), "para usarla como paquete, créalo allí con su `[package]`".into()));
            }
            let id = std::fs::canonicalize(real).unwrap_or_else(|_| folder.clone());
            if let Some(at) = open.iter().position(|p| self.packages[*p].id == id) {
                let chain: Vec<_> = open[at..].iter().chain([&open[at]]).map(|p| self.packages[*p].name.as_str()).collect();
                let help = if chain.len() == 2 { "un paquete no depende de sí mismo: dentro de él se escribe `package.`" } else { "quita una de esas dependencias, o pasa lo que comparten a otro paquete" };
                return Err(fail(d.alias.span, "NX-E1311", format!("los paquetes se necesitan en círculo: {}", chain.join(" → ")), help.into()));
            }
            let to = match self.packages.iter().position(|p| p.id == id) {
                Some(k) => k,
                None => {
                    let k = self.add(folder.clone(), Source::read(&folder.join(MANIFEST))?, open)?;
                    let p = &self.packages[k];
                    if let Some(other) = self.packages.iter().enumerate().find(|(i, x)| *i != k && x.name == p.name) {
                        let msg = format!("hay dos paquetes que se llaman `{}`: uno en {} y otro en {}", p.name, shown(&other.1.dir), shown(&p.dir));
                        return Err(fail(d.path.1, "NX-E1311", msg, "si son el mismo, apunta siempre a la misma carpeta; si no, cambia el `name` de uno".into()));
                    }
                    k
                }
            };
            let p = &self.packages[to];
            if let Some((want, at)) = &d.version && *want != p.version {
                return Err(fail(*at, "NX-E1311", format!("se pide `{}` {want} y en {} está la {}", p.name, shown(&p.dir), p.version), "cambia la que pides o usa una carpeta que la tenga".into()));
            }
            if let Some(other) = self.packages[me].deps.iter().find(|x| x.1 == to) {
                return Err(fail(d.alias.span, "NX-E1309", format!("`{}` y `{}` son el mismo paquete", other.0, d.alias.name), "deja solo un nombre".into()));
            }
            self.packages[me].deps.push((d.alias.name, to));
        }
        open.pop();
        Ok(me)
    }

    /// Qué línea habría que añadir en `[dependencies]` del paquete `from` para usar `to`.
    pub fn line(from: &Package, to: &Package) -> String { format!("{} = {{ path = {} }}", to.name, quote(&slashes(&relative(&from.dir, &to.dir)))) }

    /// Lo que tendría que decir `nexo.lock`, sin las huellas. El proyecto no se apunta a sí mismo.
    fn wanted(&self) -> Vec<Locked> {
        let mut out: Vec<_> = self.packages[1..].iter().map(|p| {
            let mut deps: Vec<_> = p.deps.iter().map(|d| self.packages[d.1].name.clone()).collect();
            deps.sort();
            Locked { name: p.name.clone(), version: (p.version.clone(), Span::default()), path: slashes(&relative(&self.packages[0].dir, &p.dir)), checksum: String::new(), deps }
        }).collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
    fn package(&self, name: &str) -> &Package { self.packages.iter().find(|p| p.name == name).unwrap() }
}

// ---- nexo.lock ----

struct Locked { name: String, version: Said, path: String, checksum: String, deps: Vec<String> }

fn read_lock(src: &str) -> R<Vec<Locked>> {
    let odd = |s: Span| bad(s, "este archivo no lo escribió Nexo, o alguien lo ha cambiado").help("ejecuta `nexo lock` para volver a hacerlo");
    let tables = toml::parse(src).map_err(|e| odd(Span { start: e.start, end: e.end }))?;
    if !tables[0].entries.iter().any(|(k, v)| k.name == "format" && v.kind == Kind::Int(1)) { return Err(odd(Span::default())); }
    if let Some((k, _)) = tables[0].entries.iter().find(|(k, _)| k.name != "format") { return Err(odd(k.span)); }
    let mut seen = std::collections::HashSet::new();
    tables[1..].iter().map(|t| {
        // Otro nombre, o una tabla suelta, no es un paquete para quien lea esto como TOML.
        if !t.many || t.name.len() != 1 || t.name[0].name != "package" { return Err(odd(t.span)); }
        if let Some((k, _)) = t.entries.iter().find(|(k, _)| !["name", "version", "path", "checksum", "dependencies"].contains(&k.name.as_str())) { return Err(odd(k.span)); }
        let get = |n: &str| t.entries.iter().find(|e| e.0.name == n).map(|e| &e.1);
        let said = |n: &str| match get(n) { Some(Value { kind: Kind::Text(s), span }) => Ok((s.clone(), *span)), _ => Err(odd(t.span)) };
        let deps = match get("dependencies").map(|v| &v.kind) {
            None => vec![],
            Some(Kind::List(l)) => l.iter().map(|v| match &v.kind { Kind::Text(s) => Ok(s.clone()), _ => Err(odd(v.span)) }).collect::<R<_>>()?,
            _ => return Err(odd(t.span)),
        };
        let name = said("name")?;
        if !seen.insert(name.0.clone()) { return Err(odd(name.1)); }
        Ok(Locked { name: name.0, version: said("version")?, path: said("path")?.0, checksum: said("checksum")?.0, deps })
    }).collect()
}
fn write_lock(all: &[Locked]) -> String {
    let mut o = String::from("# Lo escribe Nexo: qué versión de cada dependencia usa este proyecto. Guárdalo con el código.\nformat = 1\n");
    for p in all {
        o += &format!("\n[[package]]\nname = {}\nversion = {}\npath = {}\nchecksum = {}\n", quote(&p.name), quote(&p.version.0), quote(&p.path), quote(&p.checksum));
        if !p.deps.is_empty() { o += &format!("dependencies = [{}]\n", p.deps.iter().map(|d| quote(d)).collect::<Vec<_>>().join(", ")); }
    }
    o
}

/// Lo que ha cambiado en `nexo.lock`, en una línea por paquete.
pub type News = Vec<String>;

/// Compara el proyecto de `dir` con su `nexo.lock`, y lo escribe si faltaba algo.
///
/// Que una dependencia cambie de versión no se acepta solo: hay que pedirlo con `again`. Que cambie
/// su código con la misma versión no se mira aquí, sino en `drift`.
///
/// Lo segundo es por qué no se ha podido escribir, si es así: quien lo ha pedido con `nexo lock` tiene que enterarse.
pub fn settle(dir: &Path, again: bool) -> Result<(News, Option<String>), Rejected> {
    let g = graph(dir)?;
    let path = dir.join(LOCK);
    let mut want = g.wanted();
    let found = path.exists();
    if !found && want.is_empty() { return Ok((vec![], None)); }
    let (mut old, mut news) = (vec![], vec![]);
    if found {
        let src = Source::read(&path)?;
        match read_lock(&src.text) {
            Ok(l) => old = l,
            Err(e) if !again => return Err(src.reject(e)),
            Err(_) => news.push(format!("{LOCK} no se entendía y se ha vuelto a hacer")),
        }
        for w in &want {
            let Some(o) = old.iter().find(|o| o.name == w.name).filter(|o| o.version.0 != w.version.0) else { continue };
            let place = shown(&g.package(&w.name).dir);
            if !again {
                return Err(src.reject(Diag::new(0, o.version.1.start, o.version.1.end, "NX-E1311", format!("`{}` está fijado en la {} y en {place} está la {}", w.name, o.version.0, w.version.0))
                    .help(format!("si quieres la nueva, ejecuta `nexo lock`; si no, deja en {place} la {}", o.version.0))));
            }
        }
    }
    let like = |o: &Locked, w: &Locked| (&o.name, &o.version.0, &o.path, &o.deps) == (&w.name, &w.version.0, &w.path, &w.deps);
    if found && !again && old.len() == want.len() && old.iter().zip(&want).all(|(o, w)| like(o, w)) { return Ok((vec![], None)); }
    for w in &mut want {
        let was = old.iter().find(|o| o.name == w.name);
        w.checksum = match was { Some(o) if !again && like(o, w) => o.checksum.clone(), _ => checksum(g.package(&w.name)) };
        match was {
            None => news.push(format!("{} {}: fijado", w.name, w.version.0)),
            Some(o) if o.version.0 != w.version.0 => news.push(format!("{}: de la {} a la {}", w.name, o.version.0, w.version.0)),
            Some(o) => {
                // Mudarla de carpeta no puede tapar que además sea otro código.
                let mut facts = vec![];
                if o.path != w.path { facts.push(format!("ahora en {}", w.path)); }
                if o.checksum != w.checksum { facts.push("su código ha cambiado".into()); }
                if !facts.is_empty() { news.push(format!("{} {}: {}", w.name, w.version.0, facts.join("; "))); }
            }
        }
    }
    for o in &old { if !want.iter().any(|w| w.name == o.name) { news.push(format!("{} {}: ya no se usa", o.name, o.version.0)); } }
    let text = write_lock(&want);
    let same = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| t.replace('\r', "") == text);
    if same(&path) { return Ok((news, None)); }
    let temp = dir.join(format!(".{LOCK}-{}", std::process::id()));
    let done = std::fs::write(&temp, &text).and_then(|()| std::fs::rename(&temp, &path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&temp);
        // Otra orden puede haberlo escrito a la vez.
        if !same(&path) { return Ok((vec![], Some(format!("no puedo escribir {}: {e}", path.display())))); }
    }
    Ok((news, None))
}

/// Antes de compilar `path`: si es de un proyecto, mira su `nexo.lock` y cuenta lo que cambie en él.
pub fn settled(path: &Path) -> Result<(), Rejected> {
    let Some(dir) = find(path) else { return Ok(()) };
    let (news, unwritten) = settle(&dir, false)?;
    for n in news { eprintln!("nexo.lock: {n}"); }
    if let Some(why) = unwritten { eprintln!("aviso: {why}"); }
    Ok(())
}

/// En qué se diferencia lo que hay de lo fijado, contando el código de cada dependencia.
pub fn drift(dir: &Path) -> Result<News, Rejected> {
    let g = graph(dir)?;
    let want = g.wanted();
    let path = dir.join(LOCK);
    if !path.exists() { return Ok(if want.is_empty() { vec![] } else { vec![format!("falta {}", path.display())] }); }
    let src = Source::read(&path)?;
    let old = read_lock(&src.text).map_err(|e| src.reject(e))?;
    let mut news = vec![];
    for w in &want {
        match old.iter().find(|o| o.name == w.name) {
            None => news.push(format!("{} {}: no está fijado", w.name, w.version.0)),
            Some(o) if o.version.0 != w.version.0 => news.push(format!("{}: fijada la {} y está la {}", w.name, o.version.0, w.version.0)),
            Some(o) => {
                let mut facts = vec![];
                if o.path != w.path { facts.push(format!("fijado en {} y está en {}", o.path, w.path)); }
                if o.checksum != checksum(g.package(&w.name)) { facts.push("su código ha cambiado".into()); }
                if o.deps != w.deps && facts.is_empty() { facts.push("han cambiado sus dependencias".into()); }
                if !facts.is_empty() { news.push(format!("{} {}: {}", w.name, w.version.0, facts.join("; "))); }
            }
        }
    }
    for o in &old { if !want.iter().any(|w| w.name == o.name) { news.push(format!("{} {}: ya no se usa", o.name, o.version.0)); } }
    Ok(news)
}

/// La huella de un paquete: su manifiesto, sus módulos y sus archivos de C. No depende de los saltos
/// de línea, que Git cambia de un sistema a otro.
pub fn checksum(p: &Package) -> String {
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut put = |path: &Path| {
        let Ok(b) = std::fs::read(path) else { return None };
        let mut b = b.strip_prefix(b"\xEF\xBB\xBF").map(<[u8]>::to_vec).unwrap_or(b);
        let last = b.clone();
        let mut i = 0;
        b.retain(|c| { i += 1; !(*c == b'\r' && last.get(i) == Some(&b'\n')) });
        let new = files.insert(slashes(&relative(&p.dir, path)), b.clone()).is_none();
        new.then_some(b)
    };
    put(&p.dir.join(MANIFEST));
    // Igual que `Checker::load_children`: la raíz carga a su lado y los demás, en su carpeta.
    let mut todo = vec![(p.root.clone(), p.root.parent().unwrap_or(Path::new("")).to_path_buf())];
    while let Some((file, dir)) = todo.pop() {
        let Some(b) = put(&file) else { continue };
        let src = String::from_utf8_lossy(&b).into_owned();
        for d in crate::lex::lex(0, &src).and_then(|t| crate::parse::parse(0, t)).unwrap_or_default() {
            let Decl::Mod { name, links, .. } = d else { continue };
            for l in links.iter().filter(|l| l.to_lowercase().ends_with(".c")) { put(&file.with_file_name("").join(l)); }
            todo.push((dir.join(format!("{}.n", name.name)), dir.join(&name.name)));
        }
    }
    let mut all = vec![];
    for (name, b) in &files {
        for part in [name.as_bytes(), b] { all.extend((part.len() as u64).to_le_bytes()); all.extend(part); }
    }
    format!("sha256:{}", sha256(&all))
}

/// SHA-256 (FIPS 180-4), en hexadecimal.
pub fn sha256(data: &[u8]) -> String {
    // Raíces cuadradas y cúbicas de los primeros primos: sus primeros 32 bits decimales.
    let primes: Vec<u64> = (2..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0)).take(64).collect();
    let root = |n: u64, power: u32| {
        // El mayor x con x^power <= n * 2^(32 * power).
        let (mut lo, mut hi) = (0u128, 1u128 << 37);
        let top = u128::from(n) << (32 * power);
        while hi - lo > 1 { let mid = (lo + hi) / 2; if mid.pow(power) <= top { lo = mid; } else { hi = mid; } }
        lo as u32
    };
    let k: Vec<u32> = primes.iter().map(|p| root(*p, 3)).collect();
    let mut h: Vec<u32> = primes[..8].iter().map(|p| root(*p, 2)).collect();
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0); }
    m.extend((data.len() as u64 * 8).to_be_bytes());
    for block in m.chunks(64) {
        let mut w: Vec<u32> = block.chunks(4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).collect();
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
        }
        let mut v = h.clone();
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let t1 = v[7].wrapping_add(s1).wrapping_add((v[4] & v[5]) ^ (!v[4] & v[6])).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let t2 = s0.wrapping_add((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(t2);
        }
        for (a, b) in h.iter_mut().zip(v) { *a = a.wrapping_add(b); }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_is_the_standard_one() {
        assert_eq!(sha256(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256(&[b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }

    #[test]
    fn paths_are_short() {
        for (a, b) in [("a/../b/./c", "b/c"), ("../a/..", ".."), ("./x", "x"), ("a/..", ""), ("../../x", "../../x"), ("/..", "/")] { assert_eq!(clean(Path::new(a)), Path::new(b), "{a}"); }
        for (a, b, r) in [("x/y", "x/z", "../z"), ("", "a/b", "a/b"), ("a/b", "a/b", ""), ("a", "", "..")] { assert_eq!(relative(Path::new(a), Path::new(b)), Path::new(r), "{a} {b}"); }
    }

    #[test]
    fn versions_and_names() {
        for v in ["0.1.0", "1.20.3", "1.0.0-beta.2"] { assert!(is_version(v), "{v}"); }
        for v in ["1.0", "1.0.0.0", "01.0.0", "1.0.x", "v1.0.0", "1.0.0-", ""] { assert!(!is_version(v), "{v}"); }
        assert!(name_error("mi_juego2").is_none());
        assert!(name_error("mi-juego").unwrap().contains("`mi_juego`"));
        for n in ["std", "package", "fn", "2d", "", "ñu"] { assert!(name_error(n).is_some(), "{n}"); }
    }
}
