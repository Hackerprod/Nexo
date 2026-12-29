//! Módulos, declaraciones, firmas e instancias. La bajada de cuerpos está en `lower.rs`.
use crate::ast::*;
use crate::loans::{Excess, Flow, Origin};
use crate::own::{At, Draft, Node, Promise};
use crate::diag::{Diag, R};
use crate::ir::{self, CapMode, F, IntKind, T, TyDef};
use crate::times::part;
use crate::types::*;
use crate::notes::{Named, Notes};
use crate::package::{self, Graph, Package};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item { Module(usize), Fn(usize), Adt(usize), Const(usize), Alias(usize), Trait(usize), Variant(usize, usize) }

pub struct Module {
    pub name: String,
    pub parent: Option<usize>,
    pub file: u32,
    /// nombre -> (elemento, es público)
    pub items: HashMap<String, (Item, Vis)>,
    uses: Vec<(Vis, UseItem)>,
    /// `unsafe mod`: puede declarar funciones de C.
    pub foreign: bool,
    /// Dónde se dice que lo es, y con qué librerías.
    pub said: Option<(u32, Span, Vec<String>)>,
    /// Una entrada de la consola. Su `parent` es la anterior, y ve todo lo suyo.
    pub cell: bool,
    /// Los nombres que declara esa entrada.
    wrote: Vec<String>,
    /// En la raíz de un paquete: cómo llama a los que declara en su `nexo.toml`.
    pub deps: Vec<(String, usize)>,
    /// Y qué paquete es, si tiene `nexo.toml`.
    pub home: Option<Rc<Package>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cap { Format, PartialEq, Eq, Order, Hash, Copy }
impl Cap {
    fn by_name(n: &str) -> Option<Self> {
        Some(match n {
            "Format" => Self::Format,
            "PartialEq" => Self::PartialEq,
            "Eq" => Self::Eq,
            "Order" => Self::Order,
            "Hash" => Self::Hash,
            "Copy" => Self::Copy,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self { Self::Format => "Format", Self::PartialEq => "PartialEq", Self::Eq => "Eq", Self::Order => "Order", Self::Hash => "Hash", Self::Copy => "Copy" }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RBound {
    Cap(Cap),
    /// Trait, sus argumentos y los tipos asociados que la cota fija.
    Trait(usize, Vec<T>, Vec<(u32, T)>),
    /// `mask`: los efectos que promete no tener. `flow`: de quién son los préstamos que da o se queda; el
    /// 0 es la propia función, y detrás van sus parámetros.
    Call { calls: Calls, params: Vec<(Mode, T)>, ret: T, mask: u8, rest: Rest, flow: Flow },
}

/// Lo mismo que `mask`, de las otras operaciones de una función guardada: crearla, copiarla y soltarla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rest { pub create: u8, pub copy: u8, pub drop: u8 }
impl Rest {
    pub fn of(w: Option<&With>) -> Self {
        let of = |n: &str| w.and_then(|w| w.ops.iter().find(|o| o.0.name == n)).map_or(0, |o| crate::own::bits(&o.1));
        Self { create: of("create"), copy: of("copy"), drop: of("drop") }
    }
}

/// Parámetros genéricos de una declaración: nombres y cotas. Su índice en
/// `Checker::owners` es el `owner` de `Ty::Param`.
#[derive(Default, Clone)]
pub struct Owner {
    pub names: Vec<String>,
    pub bounds: Vec<Vec<RBound>>,
    /// Tipo de los parámetros que son un valor constante.
    pub kinds: Vec<Option<T>>,
    /// Otros nombres de tipo que se ven: los asociados del trait o del `impl`.
    pub extra: Vec<(String, T)>,
}

pub struct PSig { pub name: String, pub mode: Mode, pub ty: T, pub default: Option<Expr> }
/// `flow`: lo que dice su firma de los préstamos, por el número de cada parámetro.
pub struct Sig { pub params: Vec<PSig>, pub ret: T, pub flow: Flow }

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
    pub storage: Option<Storage>,
}
/// Lo que dijo `@storage`, ya resuelto, con los parámetros del struct.
#[derive(Clone, Copy)]
pub struct Storage {
    pub element: T,
    /// Las funciones que lo copian y lo sueltan.
    pub copy: usize,
    pub drop: usize,
}
impl AdtInfo {
    pub fn is_enum(&self) -> bool { matches!(self.decl.body, AdtBody::Enum(_)) }
}

/// Una declaración que se ve fuera de su módulo: quién la ve, y si se alcanza desde otro paquete. `own`: sus parámetros de tipo.
struct Seen { module: usize, public: Vis, out: bool, own: Vec<String> }

pub struct TraitInfo {
    pub name: String,
    pub module: usize,
    public: Vis,
    pub owner: u32,
    pub methods: HashMap<String, usize>,
    /// Tipos asociados y sus cotas, escritas sobre `owner`.
    pub assoc: Vec<(String, Vec<RBound>)>,
}

/// Métodos de `extend` o `impl` para un tipo (con parámetros de `owner`).
pub struct Methods { pub owner: u32, pub ty: T, pub module: usize, pub tr: Option<(usize, Vec<T>)>, pub assoc: Vec<T>, pub fns: HashMap<String, usize>, pub at: Span }

/// Lo más que puede llevar dentro un valor (`Checker::weight`).
const MAX_WEIGHT: u32 = 100_000;

/// La forma por fuera del tipo de un bloque: solo puede valer para un tipo con la misma, o si es `Any`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape { Any, List, Dyn, Adt(usize), Only(T) }

/// Dónde está cada método, para no recorrer todo el programa en cada llamada.
#[derive(Default)]
struct Index {
    /// Trait (`None`: un `extend`) -> forma del tipo -> bloques, en orden.
    blocks: HashMap<Option<usize>, HashMap<Shape, Vec<usize>>>,
    /// De qué bloque, o de qué trait, es una función.
    block_of: HashMap<usize, usize>,
    trait_of: HashMap<usize, usize>,
    /// Los traits que declaran un método con ese nombre, en orden.
    named: HashMap<String, Vec<usize>>,
}

/// Traits que el lenguaje conoce por su nombre en el preámbulo.
#[derive(Default)]
pub struct Lang { pub iterator: usize, pub suspend: usize, pub resource: usize, pub neg: usize, pub index: usize, pub ops: Vec<usize>, pub caps: Vec<(usize, Cap)> }

/// Lo que el lenguaje conoce de `std.table` y `std.memory`, si el programa los usa.
#[derive(Clone, Copy, Default)]
pub struct Special {
    pub table: Option<usize>,
    /// `UniqueTableView`: la tabla, mientras una guarda la tiene entera.
    pub view: Option<usize>,
    pub soa: Option<usize>,
    pub layout: Option<usize>,
    /// `RegionList`.
    pub regional: Option<usize>,
    /// `RawHandle`.
    pub loose: Option<usize>,
    pub region: Option<usize>,
    /// `Shared`: por fuera, un struct con el campo `Value`.
    pub shared: Option<usize>,
    /// `RawAllocation`, de `std.mem`.
    pub raw: Option<usize>,
    /// De `std.task`: `Mutex`, el grupo de tareas de una región, `TaskHandle` y `TaskOutcome`.
    pub common: Option<usize>,
    pub group: Option<usize>,
    pub handle: Option<usize>,
    pub outcome: Option<usize>,
    /// Del preámbulo: `Array`, con sus elementos dentro del propio valor, y `Slice`, que mira los de otro.
    pub array: Option<usize>,
    pub slice: Option<usize>,
}
impl Special { pub fn has(&self, a: usize) -> bool { [self.table, self.view, self.regional].contains(&Some(a)) } }

/// Qué implementación da un trait a un tipo.
#[derive(Clone, Debug)]
pub enum Conf {
    /// `Checker::methods[i]` con sus parámetros resueltos.
    Impl(usize, Vec<T>),
    /// Una cota lo promete.
    Bound(Vec<T>),
    /// Lo da el lenguaje: sus tipos asociados.
    Builtin(Vec<T>),
}

/// A quién llama un método escrito en código genérico. Se decide una vez, con las cotas, y
/// vale igual para cada tipo concreto.
#[derive(Clone, Debug)]
pub enum Chosen { Trait(usize, Vec<T>), Own(usize) }

pub struct ConstInfo {
    pub decl_ty: T,
    pub value: Rc<Expr>,
    pub module: usize,
    pub name: String,
    pub at: Span,
    /// La función que la calcula. `None`: es un literal y se escribe donde se usa.
    pub func: Option<F>,
}

pub struct ClosureInfo {
    pub params: Vec<(Mode, T)>,
    pub ret: T,
    pub caps: Vec<(String, CapMode, T)>,
    /// `Edit`: cambia lo que capturó. `Once`: al llamarla se lleva lo suyo, y ya no queda nada que soltar.
    pub calls: Calls,
    /// Crearla copia algo que reserva.
    pub heavy: bool,
    pub func: F,
    /// La función que hace el trabajo del `Future` que devuelve, si se sabe, y los tipos de lo que lleva.
    pub makes: Option<(F, Node, Vec<T>)>,
    /// De quién son los préstamos que da o se queda al llamarla: 0 es ella misma.
    pub flow: Flow,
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
    /// Valores por defecto que hay que calcular: función y parámetro.
    pub defaults: HashMap<(usize, usize), usize>,
    pub aliases: Vec<(Rc<Type>, usize, Option<T>)>,
    /// Lo que se puede nombrar desde otro paquete.
    reach: HashSet<Item>,
    pub methods: Vec<Methods>,
    pub closures: Vec<ClosureInfo>,
    pub funcs: Vec<Option<ir::Func>>,
    pub instances: HashMap<(usize, Vec<T>), F>,
    queue: VecDeque<(usize, Vec<T>, F)>,
    pub errors: Vec<Diag>,
    pub option: usize,
    pub result: usize,
    alias_stack: Vec<usize>,
    /// Funciones con `with …`, para comprobar sus efectos al final.
    /// Promesas por comprobar cuando se conozcan todas las funciones.
    pub promises: Vec<Promise>,
    /// Lo que hace cada función genérica según su definición, y cada closure escrita en una.
    pub drafts: HashMap<Node, Draft>,
    /// Para `nexo check --trust`: a qué funciones de fuera de Nexo llama cada una, y la que se está mirando.
    pub trust: Option<crate::trust::Asked>,
    pub foreign: Vec<ir::Foreign>,
    links: Vec<ir::Link>,
    pub lang: Lang,
    /// Extensiones que cada módulo activó: de qué módulo y para qué tipo.
    active: Vec<Vec<(usize, T)>>,
    pub chosen: HashMap<(u32, u32, u32), Chosen>,
    /// La función con cuyos nombres se escribió cada llamada a un método dentro de un genérico.
    pub spoken: HashMap<(u32, u32, u32), usize>,
    pub needs: Vec<(usize, Vec<T>)>,
    pub given: Vec<(usize, Vec<T>)>,
    /// Con qué puede operar cada operador escrito en código genérico, según sus cotas.
    pub operands: HashMap<(u32, u32, u32), Vec<Vec<T>>>,
    /// Preguntas «¿cumple este trait?» en curso, para no repetirlas sin fin.
    goals: Vec<(T, usize, Vec<T>)>,
    /// Funciones genéricas con errores: sus instancias no los repiten.
    broken: HashSet<usize>,
    pub hooks: crate::hooks::Hooks,
    pub dyns: crate::dynamic::Dyns,
    /// Lo que una guarda hace con valores cuyo tipo puede decidir cómo.
    pub looks: Vec<(crate::hooks::Hook, T, ir::Loc)>,
    /// Por dónde empieza el programa, si no es `Main`.
    pub entry: Option<F>,
    pub special: Special,
    /// Alguna región reparte sus tareas entre hilos: avisar a una puede ser mandarle un recado.
    pub threads: bool,
    /// Los `reload.Upgrade` del programa: de qué tipo, a cuál y su función.
    pub upgrades: Vec<(T, T, F)>,
    /// Lo que han escrito los `@derive`.
    pub derived: Vec<crate::derive::Expansion>,
    /// Ya se repartieron las tablas en columnas: los campos de una son esos.
    pub physical: bool,
    /// El nombre de cada región abierta en el programa, por su número.
    pub regions: Vec<String>,
    index: Index,
    /// Cuántas partes tiene por dentro cada tipo propio (`weight`).
    weights: HashMap<T, u32>,
    /// Si un valor de ese tipo puede tener algo prestado (`loans.rs`).
    pub lends: HashMap<(T, bool), bool>,
    /// Las instancias pedidas desde que se empezó a apuntar.
    fresh: Option<Vec<(usize, Vec<T>)>>,
    /// La región más interior del cuerpo que se está bajando: es la de un tipo que no dice la suya.
    pub region_here: Option<T>,
    /// Lo que `cancel` y `drop` prometen de una función `async`, hasta saber quién suelta su marco.
    pub late: HashMap<F, Vec<(u8, At)>>,
    /// Algún módulo usa funciones `async`: hace falta `std.task`.
    tasks: bool,
    tests: Vec<Test>,
    not_tests: Vec<NotTest>,
    /// Pruebas `async` o con parámetros que se preparan con `test.Fixture`: las que se piden escribir, y las que se encontraron.
    fixtures: Vec<String>,
    wanting: Vec<String>,
    /// El texto de un archivo que alguien tiene abierto, si no es el del disco.
    pub(crate) open: Open,
    /// Lo que se apunta de cada nombre, si alguien lo pide.
    pub notes: Option<RefCell<Notes>>,
    /// Se lee un programa de antes de la 0.8 para ponerlo al día: qué hay que cambiar en él (`migrate.rs`).
    pub old: Option<RefCell<crate::migrate::Edits>>,
    /// Los contratos que faltan en cada módulo.
    pub gaps: Vec<(usize, crate::parse::Gap)>,
    /// El texto es un ejemplo escrito dentro de `path`, y no ese archivo.
    example: bool,
    /// Las dependencias cargadas, y la raíz de cada uno.
    pub packages: Vec<(Rc<Package>, usize)>,
    /// Se compila un módulo de Python: qué funciones exporta.
    pub python: Option<crate::python::Chosen>,
}
/// Textos que valen en vez de los del disco.
pub type Open = Rc<HashMap<std::path::PathBuf, String>>;

/// Una prueba: función `Test…` de un módulo del programa, sin parámetros.
pub struct Test {
    /// Con su módulo delante si no es el principal: `red.http.TestLeer`.
    pub name: String,
    pub at: ir::Loc,
    pub func: F,
    pub spec: Option<TestSpec>,
}

/// Una función `Test…` que no se puede ejecutar como prueba, y por qué.
pub struct NotTest { pub name: String, pub at: ir::Loc, pub why: &'static str }

/// Lo que se quiere del programa.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Want { Main, Check, Tests }

/// Un programa con sus pruebas, y las funciones que lo parecen y no lo son.
pub struct Tested { pub program: ir::Program, pub tests: Vec<Test>, pub not_tests: Vec<NotTest>, wanting: Vec<String> }

/// El nombre dice qué es una prueba: `Test` y detrás una mayúscula o un número.
pub fn names_test(name: &str) -> bool { name.strip_prefix("Test").is_some_and(|r| r.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())) }

pub struct TyEnv<'a> { pub module: usize, pub names: &'a [(String, T)] }

/// Lo de `std.task` que se ve sin importarlo. Con solo nombrarlo se carga.
const TASK_NAMES: &[&str] = &["TaskHandle", "TaskOutcome"];
/// ¿Usa tareas? Entonces lleva `std.task`, lo importe o no.
fn names_tasks(toks: &[crate::lex::Token]) -> bool { toks.iter().any(|t| match &t.tok { crate::lex::Tok::Kw(k) => *k == "async", crate::lex::Tok::Name(n) => TASK_NAMES.contains(&n.as_str()), _ => false }) }
pub const PRELUDE: usize = 0;
/// El archivo principal.
pub const ROOT: usize = 1;
/// Lo primero que se escribió en el módulo más nuevo: solo la consola tiene varios.
fn newest<X>(all: impl IntoIterator<Item = (usize, X)>) -> Option<X> {
    let mut best: Option<(usize, X)> = None;
    for (m, x) in all { if best.as_ref().is_none_or(|b| m > b.0) { best = Some((m, x)); } }
    best.map(|b| b.1)
}
/// Los archivos (nombre y texto) y los errores que hay en ellos.
pub type Rejected = (Vec<(String, String)>, Vec<Diag>);

/// Carga el programa cuya raíz es `path` y lo baja a IR.
pub fn compile(path: &str, src: &str, need_main: bool) -> Result<ir::Program, Rejected> {
    build(path, src, if need_main { Want::Main } else { Want::Check }, Open::default()).map(|t| t.program)
}
/// Como `compile`, leyendo también la raíz.
pub fn compile_fresh(path: &str) -> Result<ir::Program, Rejected> {
    let src = std::fs::read(path).ok().and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| (vec![(path.to_owned(), String::new())], vec![*crate::diag::Diag::new(0, 0, 0, "NX-E0001", "no se puede leer, o no es texto UTF-8")]))?;
    crate::package::settled(std::path::Path::new(path))?;
    compile(path, &src, true)
}
/// Como `compile`, con los textos de `open` en vez de los del disco.
pub fn compile_from(path: &str, src: &str, open: Open) -> Result<ir::Program, Rejected> { build(path, src, Want::Main, open).map(|t| t.program) }
/// Como `compile`, con los textos de `open` en vez de los del disco. A `look` le
/// da el programa ya comprobado y a qué se refiere cada nombre.
pub fn compile_noted<X>(path: &str, src: &str, need_main: bool, open: Open, look: impl FnOnce(&Checker) -> X) -> Result<(ir::Program, X), Rejected> {
    let mut c = Checker::new();
    c.open = open;
    c.notes = Some(RefCell::default());
    let r = c.run(path, src, if need_main { Want::Main } else { Want::Check });
    let seen = if r.is_ok() && c.errors.is_empty() { Some(look(&c)) } else { None };
    // Los errores que solo salen al final no dejan programa.
    c.program(r).map(|p| (p, seen.unwrap()))
}

/// Como `compile`, para un ejemplo escrito dentro de `path`: ve su proyecto desde fuera.
pub fn compile_example(path: &str, src: &str, need_main: bool) -> Result<ir::Program, Rejected> {
    let mut c = Checker::new();
    c.example = true;
    let r = c.run(path, src, if need_main { Want::Main } else { Want::Check });
    c.program(r)
}

/// Como `compile`, y cuenta además lo que cuesta cada función. También lo cuenta si lo único que
/// falla es una promesa: es cuando más falta hace.
pub fn compile_costs(path: &str, src: &str, need_main: bool) -> (Result<ir::Program, Rejected>, Option<crate::cost::Report>) {
    let mut c = Checker::new();
    let r = c.run(path, src, if need_main { Want::Main } else { Want::Check });
    let seen = if r.is_ok() && c.errors.is_empty() { Some(crate::cost::report(&mut c)) } else { None };
    (c.program(r), seen)
}

/// Como `compile` sin pedir `Main`, y enseña lo que han escrito los `@derive`, también si algo falla.
pub fn compile_derived(path: &str, src: &str) -> (Result<ir::Program, Rejected>, Vec<(String, String)>, Vec<crate::derive::Expansion>) {
    let mut c = Checker::new();
    let r = c.run(path, src, Want::Check);
    let (files, seen) = (c.files.clone(), std::mem::take(&mut c.derived));
    (c.program(r), files, seen)
}

/// Como `compile` sin pedir `Main`, y busca las pruebas.
pub fn compile_tests(path: &str, src: &str) -> Result<Tested, Rejected> {
    let first = build(path, src, Want::Tests, Open::default())?;
    if first.wanting.is_empty() { return Ok(first); }
    // Hay pruebas `async`, o con parámetros que se pueden preparar: se escribe para cada una la función que la llama.
    let mut c = Checker::new();
    c.fixtures = first.wanting;
    let r = c.run(path, src, Want::Tests);
    let (tests, not_tests) = (std::mem::take(&mut c.tests), std::mem::take(&mut c.not_tests));
    Ok(Tested { program: c.program(r)?, tests, not_tests, wanting: vec![] })
}

fn build(path: &str, src: &str, want: Want, open: Open) -> Result<Tested, Rejected> {
    let mut c = Checker::new();
    c.open = open;
    let r = c.run(path, src, want);
    let (tests, not_tests, wanting) = (std::mem::take(&mut c.tests), std::mem::take(&mut c.not_tests), std::mem::take(&mut c.wanting));
    Ok(Tested { program: c.program(r)?, tests, not_tests, wanting })
}

type Decls = Vec<(usize, Decl)>;

impl Checker {
    /// Apunta a qué se refiere un nombre.
    pub fn note(&self, file: u32, s: Span, n: Named) { if let Some(x) = &self.notes { x.borrow_mut().name(file, s, n); } }
    pub fn new() -> Self { Self {
        files: vec![], modules: vec![], types: Types::new(), owners: vec![], fns: vec![], adts: vec![], traits: vec![],
        consts: vec![], defaults: HashMap::new(), aliases: vec![], reach: HashSet::new(), methods: vec![], closures: vec![], funcs: vec![], instances: HashMap::new(),
        queue: VecDeque::new(), errors: vec![], option: 0, result: 0, alias_stack: vec![], promises: vec![], drafts: HashMap::new(), trust: None, foreign: vec![], links: vec![],
        lang: Lang::default(), active: vec![], chosen: HashMap::new(), spoken: HashMap::new(), needs: vec![], given: vec![], operands: HashMap::new(), goals: vec![], broken: HashSet::new(), hooks: Default::default(), dyns: Default::default(), looks: vec![], entry: None, special: Special::default(), threads: false, upgrades: vec![], derived: vec![], physical: false, regions: vec![], index: Index::default(), weights: HashMap::new(), lends: HashMap::new(), fresh: None, region_here: None, late: HashMap::new(), tasks: false, tests: vec![], not_tests: vec![], fixtures: vec![], wanting: vec![], open: Open::default(), notes: None, old: None, example: false, packages: vec![], python: None, gaps: vec![],
    } }
    /// Toda la biblioteca, sin ningún programa.
    pub fn library() -> Self {
        let mut c = Self::new();
        let decls = c.load_library().unwrap();
        c.define(decls).unwrap();
        c
    }
    /// Carga la biblioteca entera y nada más.
    pub fn load_library(&mut self) -> R<Vec<(usize, Decl)>> {
        let mut decls = vec![];
        for (n, _) in crate::stdlib::MODULES { self.load_std(n, &mut decls)?; }
        Ok(decls)
    }
    /// El programa ya comprobado, o sus errores.
    pub fn program(mut self, r: R<()>) -> Result<ir::Program, Rejected> {
        if let Err(e) = r { self.errors.push(*e); }
        // Un contrato que falta no impide mirar lo demás. A un programa de antes se lo pone `migrate.rs`.
        let gaps = if self.old.is_some() { vec![] } else { self.missing_contracts() };
        self.errors.extend(gaps);
        if !self.errors.is_empty() {
            let mut seen = HashSet::new();
            self.errors.retain(|e| seen.insert((e.file, e.start, e.end, e.msg.clone())));
            self.errors.sort_by_key(|e| (e.file, e.start));
            return Err((self.files, self.errors));
        }
        let main = self.entry.or_else(|| self.main_fn());
        let t = part("promesas");
        let bad = crate::own::check_effects(&mut self);
        drop(t);
        let _t = part("tipos y constantes");
        if !bad.is_empty() { return Err((self.files, bad)); }
        let Some((Item::Fn(report), _)) = self.modules[PRELUDE].items.get("ReportOf").copied() else { unreachable!("falta ReportOf en el preámbulo") };
        let report = self.instances[&(report, vec![])];
        let types = self.lower_types();
        let names = types.iter().enumerate().map(|(i, d)| if matches!(d, TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Handle { .. }) { self.full_name(i as T) } else { String::new() }).collect();
        let c = self;
        let list: Vec<_> = c.consts.iter().filter_map(|k| Some(crate::constants::Pending { func: k.func?, name: k.name.clone(), file: c.modules[k.module].file, at: k.at, value: k.value.span })).collect();
        let mut p = ir::Program { types, funcs: c.funcs.into_iter().map(Option::unwrap).collect(), main: main.unwrap_or(0), report, foreign: c.foreign, links: c.links, files: c.files, threads: c.threads, names, upgrades: c.upgrades };
        let bad = crate::constants::evaluate(&mut p, &list);
        if !bad.is_empty() { return Err((p.files, bad)); }
        Ok(p)
    }
    /// Los contratos que faltan, y si lo demás está bien, lo que cada función cumple hoy.
    fn missing_contracts(&mut self) -> Vec<Diag> {
        let gaps = std::mem::take(&mut self.gaps);
        if gaps.is_empty() { return vec![]; }
        let kept = if self.errors.is_empty() { crate::own::kept(self) } else { HashMap::new() };
        gaps.iter().map(|(m, g)| g.diag(self.modules[*m].file, kept.get(&(*m, g.span.start)).map(String::as_str))).collect()
    }
    fn main_fn(&mut self) -> Option<F> {
        let root = self.root();
        match self.modules[root].items.get("Main") { Some((Item::Fn(f), _)) => self.instances.get(&(*f, vec![])).copied(), _ => None }
    }
    fn root(&self) -> usize { ROOT }
    /// ¿Calcula una constante de datos: listas, structs y enums de números y textos? Esa se puede leer donde está.
    pub fn is_table(&mut self, f: F) -> bool {
        let Some(t) = self.consts.iter().find(|k| k.func == Some(f)).map(|k| k.decl_ty) else { return false };
        !self.types.scalar(t) && t != STRING && self.still(t, &mut HashSet::new())
    }
    /// ¿Cabe entero en los datos del ejecutable? Todo lo suyo es un número, un texto o más de lo mismo, y soltarlo no hace nada más.
    fn still(&mut self, t: T, seen: &mut HashSet<T>) -> bool {
        if self.types.scalar(t) || t == STRING || !seen.insert(t) { return true; }
        let (a, args) = match self.types.get(t).clone() { Ty::List(e) => return self.still(e, seen), Ty::Adt(a, args) => (a, args), _ => return false };
        let s = &self.special;
        if [s.slice, s.shared, s.raw, s.loose, s.common, s.region].contains(&Some(a)) || s.has(a) { return false; }
        if Some(a) == s.array { return self.still(args[0], seen); }
        if self.closes(t) || matches!(self.adts[a].decl.body, AdtBody::Handle(_)) { return false; }
        (0..self.adts[a].parts.len()).all(|v| self.parts(a, &args, v).into_iter().all(|p| self.still(p, seen)))
    }

    pub fn run(&mut self, path: &str, src: &str, want: Want) -> R<()> {
        let need_main = want == Want::Main;
        let mut decls: Decls = vec![];
        self.load_std("prelude", &mut decls)?;
        let root = self.new_module("package".into(), None, path, src, &mut decls)?;
        if let Some(dir) = package::find(std::path::Path::new(path)) {
            let g = package::graph(&dir).map_err(|e| self.adopt(e))?;
            self.load_packages(root, path, &g, &mut decls)?;
        }
        self.load_children(root, path, &mut decls)?;
        if let Some(e) = self.errors.pop() { return Err(Box::new(e)); }
        self.define(decls)?;
        if need_main {
            let Some((Item::Fn(m), _)) = self.modules[root].items.get("Main") else {
                return Err(Diag::new(self.modules[root].file, 0, 0, "NX-E0112", "falta la función de entrada `fn Main()`"));
            };
            let m = *m;
            let (sig, d) = (self.fns[m].sig.clone(), self.fns[m].decl.clone());
            let ok = match self.types.get(sig.ret).clone() {
                Ty::Unit => true,
                Ty::Adt(a, args) => a == self.result && args[0] == UNIT && self.has_cap(args[1], Cap::Format),
                _ => false,
            };
            if d.is_async { return Err(self.diag(root, d.name.span, "NX-E0112", "`Main` no puede ser `async`").help("ponle otro nombre, como `Programa`, y ejecútala desde aquí: `fn Main() { task.Run(Programa()); }`, con `use std.task`")); }
            if !sig.params.is_empty() || !ok || d.is_gen || !d.generics.is_empty() {
                return Err(self.diag(root, d.name.span, "NX-E0112", "`Main` no lleva parámetros y devuelve `()` o `Result<(), E>`, con E imprimible"));
            }
        }
        self.finish(want)
    }
    /// Comprueba las declaraciones de todos los módulos cargados.
    pub fn define(&mut self, mut decls: Decls) -> R<()> {
        self.physical = false;
        self.dyns.ready = false;
        let t = part("escribir lo derivado");
        let written = crate::derive::expand(&mut decls, |m| { let f = self.modules[m].file; (f, self.files[f as usize].1.clone()) })?;
        self.derived.extend(written);
        if !self.fixtures.is_empty() {
            let wanted = self.fixtures.clone();
            crate::derive::fixtures(&mut decls, &wanted, |m| { let f = self.modules[m].file; (f, self.files[f as usize].1.clone()) }, |m| self.test_prefix(m))?;
        }
        drop(t);
        let _t = part("nombres y firmas");
        self.load_used_std(&mut decls)?;
        self.collect(decls)?;
        if self.python.is_some() { self.choose_exports(); }
        self.default_values()?;
        // Python pide cada valor por defecto con una función, también si es un literal.
        let asked: HashSet<usize> = self.defaults.iter().filter(|(k, _)| self.exports(k.0)).map(|x| *x.1).collect();
        for k in 0..self.consts.len() {
            if crate::lower::is_literal(&self.consts[k].value) && !asked.contains(&k) { continue; }
            let f = self.funcs.len();
            self.funcs.push(None);
            self.consts[k].func = Some(f as F);
        }
        for k in 0..self.consts.len() {
            if let Err(e) = crate::lower::lower_const(self, k) { self.errors.push(*e); }
        }
        // Cada función se comprueba una vez con sus parámetros de tipo sin resolver.
        let _t = part("comprobar lo genérico");
        for f in 0..self.fns.len() {
            let generic = !self.owners[self.fns[f].owner as usize].names.is_empty();
            let args = self.own_params(f);
            if self.fns[f].decl.body.is_none() { continue; }
            if generic { self.check_generic(f, args); } else { self.instance(f, args); }
        }
        self.settle_needs();
        Ok(())
    }
    /// Baja lo que falta y deja cada función como se ejecuta.
    pub fn finish(&mut self, want: Want) -> R<()> {
        let _t = part("rematar funciones");
        self.drain()?;
        if self.errors.is_empty() { self.find_upgrades()?; }
        for (h, t, at) in std::mem::take(&mut self.looks) {
            if let Some(f) = self.hook(h, t) { self.promises.push(Promise { who: Node::Made(f), mask: u8::MAX, at: At::Guard(at) }); }
        }
        if (want == Want::Main || self.trust.is_some()) && self.errors.is_empty() && let Some(m) = self.main_fn() { self.entry = self.wrap_main(m); }
        if self.errors.is_empty() { self.check_specs(); }
        if self.errors.is_empty() { self.export_errors(); }
        if want == Want::Tests && self.errors.is_empty() { self.find_tests(); }
        // Las funciones que se hacen aquí pueden pedir otras instancias, y esas, más.
        self.physical = true;
        let mut i = 0;
        loop {
            while i < self.funcs.len() {
                if self.errors.is_empty() {
                    self.split_tables(i);
                    if let Some(mut f) = self.funcs[i].take() {
                        crate::hooks::prune(self, &mut f);
                        self.funcs[i] = Some(f);
                    }
                    self.apply_hooks(i);
                    self.drain()?;
                }
                i += 1;
            }
            // Lo que mira qué lleva un `dyn` se hace cuando no quedan tipos por aparecer.
            if !self.errors.is_empty() || !(self.build_dispatch() | self.make_closers()) { break; }
            self.drain()?;
        }
        if self.errors.is_empty() { self.check_dyn_size(); }
        self.promise_traits();
        self.erase_regions();
        if self.errors.is_empty() && self.funcs.iter().flatten().any(|f| f.task.is_some()) {
            let types = self.lower_types();
            crate::frames::settle(self, &types);
        }
        Ok(())
    }
    /// Por qué una función no se puede ejecutar como prueba, si es así. Con `params`, los parámetros no importan.
    fn unfit_with(&mut self, f: usize, params: bool) -> Option<&'static str> {
        let (sig, d) = (self.fns[f].sig.clone(), self.fns[f].decl.clone());
        if d.is_gen { return Some("es un generador"); }
        if !d.generics.is_empty() { return Some("es genérica"); }
        if !params && !sig.params.is_empty() { return Some("lleva parámetros que no implementan `test.Fixture`"); }
        match self.types.get(sig.ret).clone() {
            Ty::Unit => None,
            Ty::Adt(a, args) if a == self.result && args[0] == UNIT => (!self.has_cap(args[1], Cap::Format)).then_some("su error no se puede imprimir; ponle `@derive(Format)`"),
            _ => Some("devuelve otra cosa"),
        }
    }
    /// Si la función lleva parámetros y cada uno es de un tipo con `test.Fixture`.
    fn prepares(&mut self, f: usize) -> bool {
        let sig = self.fns[f].sig.clone();
        if sig.params.is_empty() { return false; }
        let Some(tr) = self.traits.iter().position(|t| t.name == "Fixture" && self.modules[t.module].name == "std.test") else { return false };
        sig.params.iter().all(|p| self.find_impl(p.ty, tr, &[]).is_some())
    }
    /// El módulo de un módulo del programa, como se escribe delante del nombre de una prueba: `""` o `"red."`.
    fn test_prefix(&self, m: usize) -> Option<String> {
        if self.package(m) != self.root() { return None; }
        let path = self.modules[m].name.strip_prefix("package")?;
        Some(path.strip_prefix('.').map_or(String::new(), |p| format!("{p}.")))
    }
    /// `@test` solo dice algo de una función que `nexo test` vaya a ejecutar.
    fn check_specs(&mut self) {
        for f in 0..self.fns.len() {
            let (m, d) = (self.fns[f].module, self.fns[f].decl.clone());
            let Some(t) = &d.test else { continue };
            let name = &d.name.name;
            let e = if !names_test(name) {
                self.diag(m, t.span, "NX-E0002", format!("`@test` va delante de una prueba, y `{name}` no lo es")).help("el nombre de una prueba es `Test` y otra palabra, como `TestSuma`")
            } else if let Some(why) = { let prepared = self.prepares(f); self.unfit_with(f, prepared) } {
                self.diag(m, t.span, "NX-E0002", format!("`{name}` no puede ser una prueba: {why}")).help("una prueba no lleva parámetros, o solo de tipos con `test.Fixture`, y devuelve `()` o `Result<(), E>`")
            } else { continue };
            self.errors.push(*e);
        }
    }
    fn find_tests(&mut self) {
        for f in 0..self.fns.len() {
            let (m, d) = (self.fns[f].module, self.fns[f].decl.clone());
            let name = &d.name.name;
            // La función que prepara los parámetros de otra no es una prueba más.
            if !names_test(name) || name.contains('·') { continue; }
            // Los métodos, la biblioteca y las dependencias no cuentan.
            if self.package(m) != self.root() { continue; }
            let path = self.modules[m].name.strip_prefix("package").unwrap();
            if !matches!(self.modules[m].items.get(name), Some((Item::Fn(g), _)) if *g == f) || d.body.is_none() { continue; }
            let name = format!("{}{name}", path.strip_prefix('.').map_or(String::new(), |p| format!("{p}.")));
            let at = ir::Loc { file: self.modules[m].file, start: d.name.span.start, end: d.name.span.end };
            let prepared = self.prepares(f);
            if let Some(why) = self.unfit_with(f, prepared) { self.not_tests.push(NotTest { name, at, why }); continue; }
            let mut func = self.instances[&(f, vec![])];
            // Una `async` necesita quien la haga: `task.Run`, con el mismo tiempo máximo que las demás.
            if prepared || d.is_async {
                match self.modules[m].items.get(&crate::derive::fixture_wrapper(&d.name.name)) {
                    Some((Item::Fn(w), _)) => { let w = *w; func = self.instance(w, vec![]); self.drain().ok(); }
                    _ => { self.wanting.push(name); continue; }
                }
            }
            let func = self.wrap_main(func).unwrap_or(func);
            self.tests.push(Test { name, at, func, spec: d.test.clone() });
        }
    }
    /// El método de un `impl` cumple lo que promete el del trait.
    fn promise_traits(&mut self) {
        // Los tipos concretos con los que se usa cada función.
        let mut uses: HashMap<usize, Vec<F>> = HashMap::new();
        for ((f, args), i) in &self.instances { if !args.is_empty() { uses.entry(*f).or_default().push(*i); } }
        for i in 0..self.methods.len() {
            let Some((tr, _)) = self.methods[i].tr else { continue };
            for (n, tf) in self.traits[tr].methods.clone() {
                let mask = crate::own::mask(self.fns[tf].decl.with.as_ref());
                let Some(f) = self.methods[i].fns.get(&n).copied().filter(|_| mask != 0) else { continue };
                let at = At::Span(self.modules[self.fns[f].module].file, self.fns[f].decl.name.span);
                // La definición, y cada tipo concreto con el que se usa.
                let made: Vec<_> = uses.get(&f).into_iter().flatten().map(|i| Node::Made(*i)).collect();
                for who in std::iter::once(Node::Fn(f)).chain(made) { self.promises.push(Promise { who, mask, at: at.clone() }); }
            }
        }
    }
    fn drain(&mut self) -> R<()> {
        let _t = part("comprobar funciones");
        let physical = std::mem::replace(&mut self.physical, false);
        let r = self.drain_queue();
        self.physical = physical;
        r
    }
    fn drain_queue(&mut self) -> R<()> {
        while let Some((f, args, id)) = self.queue.pop_front() {
            if self.funcs.len() > 60_000 {
                return Err(self.diag(self.fns[f].module, self.fns[f].decl.name.span, "NX-E0003", "demasiadas instancias de funciones genéricas: ¿se llama a sí misma con tipos cada vez mayores?"));
            }
            if self.broken.contains(&f) { continue; }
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

    /// ¿La llama Python?
    fn exports(&self, f: usize) -> bool { self.python.as_ref().is_some_and(|p| p.fns.iter().any(|x| x.1 == f)) }
    /// Un valor por defecto es una constante sin nombre: no depende de quien llama.
    fn default_values(&mut self) -> R<()> {
        for f in 0..self.fns.len() {
            let (sig, m) = (self.fns[f].sig.clone(), self.fns[f].module);
            for (i, p) in sig.params.iter().enumerate() {
                let Some(d) = &p.default else { continue };
                if crate::lower::is_literal(d) && !self.exports(f) { continue; }
                if self.types.has_param(p.ty) { return Err(self.diag(m, d.span, "NX-E1316", "un valor por defecto de tipo genérico tiene que ser un literal")); }
                self.defaults.insert((f, i), self.consts.len());
                self.consts.push(ConstInfo { decl_ty: p.ty, value: Rc::new(d.clone()), module: m, name: p.name.clone(), at: d.span, func: None });
            }
        }
        Ok(())
    }

    fn check_generic(&mut self, f: usize, args: Vec<T>) {
        let (n, q, c) = (self.funcs.len(), std::mem::take(&mut self.queue), self.closures.len());
        self.fresh = Some(vec![]);
        self.funcs.push(None);
        if let Err(e) = crate::lower::lower_fn(self, f, &args, n as F) { self.errors.push(*e); self.broken.insert(f); }
        self.funcs.truncate(n);
        for x in &mut self.closures[c..] { x.func = F::MAX; }
        self.queue = q;
        for k in self.fresh.take().unwrap() { self.instances.remove(&k); }
    }

    /// Las llamadas de un cuerpo genérico con tipos ya sabidos se miran por la función concreta, que es la que será.
    fn settle_needs(&mut self) {
        if self.needs.is_empty() { return; }
        let made: Vec<_> = std::mem::take(&mut self.needs).into_iter().map(|(f, ts)| if self.broken.contains(&f) { Node::Fn(f) } else { Node::Made(self.instance(f, ts)) }).collect();
        for d in self.drafts.values_mut() { for (n, _) in &mut d.calls { if let Node::Needs(i) = n { *n = made[*i]; } } }
    }
    /// ¿Es un tipo sin closures ni regiones? Esas nacen en un cuerpo concreto y no se pueden pedir de antemano.
    pub fn portable(&self, t: T) -> bool {
        match self.types.get(t) {
            Ty::Closure(_) | Ty::Region(_) | Ty::Gen(..) | Ty::Future(_, true, _) => false,
            Ty::List(x) | Ty::Future(x, ..) => self.portable(*x),
            Ty::Adt(_, a) => a.iter().all(|x| self.portable(*x)),
            _ => true,
        }
    }
    pub fn own_params(&mut self, f: usize) -> Vec<T> {
        let o = self.fns[f].owner;
        (0..self.owners[o as usize].names.len()).map(|i| self.types.add(Ty::Param(o, i as u32))).collect()
    }

    // ---- Carga ----

    fn new_module(&mut self, name: String, parent: Option<usize>, path: &str, src: &str, decls: &mut Decls) -> R<usize> {
        let _t = part("leer y analizar");
        // PowerShell y algunos editores de Windows ponen esta marca al guardar en UTF-8. No es parte
        // del texto: sin ella, las columnas cuentan como en el editor.
        let src = src.strip_prefix('\u{feff}').unwrap_or(src);
        let file = self.files.len() as u32;
        self.files.push((path.to_owned(), src.to_owned()));
        let id = self.modules.len();
        self.modules.push(Module { name, parent, file, items: HashMap::new(), uses: vec![], foreign: false, said: None, cell: false, wrote: vec![], deps: vec![], home: None });
        if src.len() > u32::MAX as usize / 2 { return Err(Diag::new(file, 0, 0, "NX-E0003", "archivo demasiado grande")); }
        // Los errores de escritura salen todos, los de todos los módulos.
        match crate::lex::lex_all(file, src) {
            Ok(toks) => {
                self.tasks |= names_tasks(&toks);
                let (ds, bad, gaps) = crate::parse::parse_all(file, toks); self.errors.extend(bad); self.gaps.extend(gaps.into_iter().map(|g| (id, g))); decls.extend(ds.into_iter().map(|d| (id, d))); }
            Err(bad) => self.errors.extend(bad),
        }
        Ok(id)
    }

    /// Una entrada de la consola, detrás de `parent`. Sus declaraciones aún no están en su módulo.
    pub fn new_cell(&mut self, name: String, parent: Option<usize>, path: &str, src: &str) -> R<(usize, crate::parse::Entry)> {
        let id = self.new_module(name, parent, path, "", &mut vec![])?;
        self.modules[id].cell = true;
        let file = self.modules[id].file;
        let src = src.strip_prefix('\u{feff}').unwrap_or(src);
        self.files[file as usize].1 = src.to_owned();
        if src.len() > u32::MAX as usize / 2 { return Err(Diag::new(file, 0, 0, "NX-E0003", "entrada demasiado grande")); }
        let toks = crate::lex::lex(file, src)?;
        self.tasks |= names_tasks(&toks);
        let e = crate::parse::parse_entry(file, toks)?;
        self.modules[id].wrote = e.decls.iter().filter_map(|d| d.name().map(str::to_owned)).collect();
        Ok((id, e))
    }
    /// ¿Declaró ya `n` esta entrada o una anterior?
    pub fn wrote(&self, m: usize, n: &str) -> bool { self.scopes(m).any(|k| self.modules[k].wrote.iter().any(|x| x == n)) }

    pub fn load_children(&mut self, m: usize, path: &str, decls: &mut Decls) -> R<()> {
        let p = std::path::Path::new(path);
        // La raíz carga `red.n` a su lado; `red.n` carga `red/http.n`.
        let dir = if self.modules[m].parent.is_none() || self.modules[m].cell { p.parent().map(Into::into).unwrap_or_default() } else { p.with_extension("") };
        // Las de cada módulo van seguidas, y los módulos, por su número.
        let mods: Vec<_> = decls[decls.partition_point(|d| d.0 < m)..].iter().take_while(|d| d.0 == m).filter_map(|(i, d)| match d { Decl::Mod { name, public, foreign, links } if *i == m => Some((name.clone(), *public, *foreign, links.clone())), _ => None }).collect();
        for (i, (name, ..)) in mods.iter().enumerate() {
            if mods[..i].iter().any(|x| x.0.name == name.name) { return Err(self.diag(m, name.span, "NX-E1321", format!("el módulo `{}` ya está declarado", name.name)).help("basta con un `mod`; para usarlo desde otro sitio, impórtalo con `use`")); }
        }
        for (name, public, foreign, links) in mods {
            let file = dir.join(format!("{}.n", name.name));
            let Some(src) = self.read(&file) else {
                return Err(self.diag(m, name.span, "NX-E1321", format!("no encuentro el archivo del módulo: {}", file.display())));
            };
            let full = format!("{}.{}", self.modules[m].name, name.name);
            let child = self.new_module(full, Some(m), &file.to_string_lossy(), &src, decls)?;
            self.modules[child].foreign = foreign;
            if foreign { self.modules[child].said = Some((self.modules[m].file, name.span, links.clone())); }
            self.note(self.modules[m].file, name.span, Named::Item(Item::Module(child)));
            for name in links {
                let link = ir::Link { name, dir: p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new(".")).into() };
                if !self.links.contains(&link) { self.links.push(link); }
            }
            self.add_item(m, &name, Item::Module(child), public)?;
            self.load_children(child, &file.to_string_lossy(), decls)?;
        }
        Ok(())
    }

    /// El texto de un archivo, o el que tenga quien lo está cambiando.
    fn read(&self, file: &std::path::Path) -> Option<String> { self.open.get(file).cloned().or_else(|| std::fs::read_to_string(file).ok()) }

    /// Un error de un archivo que no es un módulo.
    pub fn adopt(&mut self, (files, errors): Rejected) -> Box<Diag> {
        let base = self.files.len() as u32;
        self.files.extend(files);
        let mut e = Box::new(errors.into_iter().next().unwrap());
        e.file += base;
        e
    }

    /// Carga las dependencias del paquete en que está el módulo raíz `m`. Van todas, se usen o no: un
    /// `impl` cuenta aunque nadie importe su módulo (F0-D13 §11).
    pub fn load_packages(&mut self, m: usize, path: &str, g: &Graph, decls: &mut Decls) -> R<()> {
        let mut roots = vec![None; g.packages.len()];
        // Primero lo que no depende de nadie: un choque se señala en quien llega después.
        let mut order: Vec<usize> = vec![];
        while order.len() + 1 < g.packages.len() {
            order.extend((1..g.packages.len()).find(|i| !order.contains(i) && g.packages[*i].deps.iter().all(|d| order.contains(&d.1))));
        }
        for i in order { roots[i] = Some(self.load_package(&g.packages[i], decls)?); }
        // Otro programa de la misma carpeta, un ejemplo o una entrada de la consola usan el proyecto por
        // su nombre, como cualquiera. Solo se carga si lo nombran.
        let me = &g.packages[0];
        let file = &self.files[self.modules[m].file as usize].1;
        let asks = crate::lex::lex(0, file).is_ok_and(|ts| ts.iter().any(|t| matches!(&t.tok, crate::lex::Tok::Name(n) if *n == me.name)));
        let itself = !self.example && std::fs::canonicalize(path).is_ok_and(|a| std::fs::canonicalize(&me.root).is_ok_and(|b| a == b));
        if asks && !itself { roots[0] = Some(self.load_package(me, decls)?); }
        for (i, p) in g.packages.iter().enumerate() {
            let Some(r) = roots[i] else { continue };
            self.modules[r].deps = p.deps.iter().map(|(n, k)| (n.clone(), roots[*k].unwrap())).collect();
        }
        self.modules[m].deps = me.deps.iter().map(|(n, k)| (n.clone(), roots[*k].unwrap())).collect();
        if let Some(r) = roots[0] && !self.modules[m].deps.iter().any(|d| d.0 == me.name) { self.modules[m].deps.push((me.name.clone(), r)); }
        self.modules[m].home = Some(Rc::new(me.clone()));
        Ok(())
    }
    fn load_package(&mut self, p: &Package, decls: &mut Decls) -> R<usize> {
        if let Some((_, r)) = self.packages.iter().find(|x| x.0.id == p.id) { return Ok(*r); }
        let path = p.root.to_string_lossy();
        if let Some((other, _)) = self.packages.iter().find(|x| x.0.id != p.id && x.0.name == p.name) {
            return Err(self.adopt((vec![(path.to_string(), String::new())], vec![*Diag::new(0, 0, 0, "NX-E1311", format!("ya hay otro paquete `{}`, el de {}", p.name, other.dir.display()))])));
        }
        let Some(src) = self.read(&p.root) else {
            return Err(self.adopt((vec![(path.to_string(), String::new())], vec![*Diag::new(0, 0, 0, "NX-E0004", "no es texto UTF-8")])));
        };
        let r = self.new_module(p.name.clone(), None, &path, &src, decls)?;
        let p = Rc::new(p.clone());
        self.modules[r].home = Some(p.clone());
        self.packages.push((p, r));
        self.load_children(r, &path, decls)?;
        Ok(r)
    }

    fn std_module(&self, name: &str) -> Option<usize> { self.modules.iter().position(|m| m.name == format!("std.{name}")) }

    pub fn load_std(&mut self, name: &str, decls: &mut Decls) -> R<Option<usize>> {
        if let Some(m) = self.std_module(name) { return Ok(Some(m)); }
        let Some((_, src)) = crate::stdlib::MODULES.iter().find(|(n, _)| *n == name && !crate::stdlib::hidden(n)) else { return Ok(None) };
        self.new_module(format!("std.{name}"), None, &format!("std/{name}.n"), src, decls).map(Some)
    }

    fn load_used_std(&mut self, decls: &mut Decls) -> R<()> {
        if self.tasks { self.load_std("task", decls)?; }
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
                        let names: Vec<_> = crate::stdlib::MODULES.iter().map(|x| x.0).filter(|x| *x != "prelude" && !crate::stdlib::hidden(x)).collect();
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

    fn add_item(&mut self, m: usize, n: &Ident, it: Item, public: Vis) -> R<()> {
        if let Some((_, k)) = self.modules[m].deps.iter().find(|d| d.0 == n.name) && it != Item::Module(*k) {
            return Err(self.diag(m, n.span, "NX-E1309", format!("`{}` ya es el nombre de una dependencia", n.name)).help("cambia uno de los dos: el de la dependencia lo eliges tú en `nexo.toml`"));
        }
        if self.modules[m].items.insert(n.name.clone(), (it, public)).is_some() {
            return Err(self.diag(m, n.span, "NX-E0104", format!("`{}` ya está declarado en este módulo", n.name)));
        }
        Ok(())
    }

    // ---- Declaraciones ----

    fn new_owner(&mut self, names: Vec<String>) -> u32 {
        let bounds = names.iter().map(|_| vec![]).collect();
        let kinds = vec![None; names.len()];
        self.owners.push(Owner { names, bounds, kinds, extra: vec![] });
        self.owners.len() as u32 - 1
    }
    /// `tamano: I64`: una cota que es un número o Bool hace del parámetro un valor constante.
    fn const_kind(&mut self, m: usize, g: &Generic) -> Option<T> {
        let [Bound::Trait(Type { kind: TypeKind::Path(p, a), .. })] = g.bounds.as_slice() else { return None };
        if p.len() != 1 || !a.is_empty() || self.item(m, &p[0].name).is_some() { return None; }
        let t = builtin(&p[0].name).filter(|t| matches!(t, Ty::Int(_) | Ty::Bool))?;
        Some(self.types.add(t))
    }
    fn set_kinds(&mut self, owner: u32, from: usize, gs: &[Generic], m: usize) {
        for (i, g) in gs.iter().enumerate() { let k = self.const_kind(m, g); self.owners[owner as usize].kinds[from + i] = k; }
    }
    pub fn env_of(&mut self, owner: u32) -> Vec<(String, T)> {
        let names = self.owners[owner as usize].names.clone();
        let extra = self.owners[owner as usize].extra.clone();
        extra.into_iter().chain(names.into_iter().enumerate().map(|(i, n)| (n, self.types.add(Ty::Param(owner, i as u32))))).collect()
    }
    /// Cambia los parámetros de `owner` por `args`. `None` si alguno falta.
    pub fn subst(&mut self, t: T, owner: u32, args: &[Option<T>]) -> Option<T> {
        Some(match self.types.get(t).clone() {
            Ty::Param(o, i) if o == owner => args.get(i as usize).copied().flatten()?,
            Ty::List(e) => { let e = self.subst(e, owner, args)?; self.types.add(Ty::List(e)) }
            Ty::Future(e, h, p) => { let e = self.subst(e, owner, args)?; self.types.add(Ty::Future(e, h, p)) }
            Ty::Adt(d, a) => {
                let a = a.iter().map(|x| self.subst(*x, owner, args)).collect::<Option<Vec<_>>>()?;
                self.types.add(Ty::Adt(d, a))
            }
            Ty::Assoc { base, tr, args: a, idx } => {
                let base = self.subst(base, owner, args)?;
                let a = a.iter().map(|x| self.subst(*x, owner, args)).collect::<Option<Vec<_>>>()?;
                self.assoc(base, tr as usize, a, idx)
            }
            Ty::Dyn(bs) => { let bs = bs.iter().map(|b| b.map(&mut |x| self.subst(x, owner, args))).collect::<Option<_>>()?; self.mk_dyn(bs) }
            _ => t,
        })
    }
    /// El tipo asociado `idx` de `tr` para `base`: el que eligió su `impl` o el que fija una cota.
    pub fn assoc(&mut self, base: T, tr: usize, args: Vec<T>, idx: u32) -> T {
        for b in self.bounds_of(base) {
            if let RBound::Trait(x, a, eqs) = b && x == tr && a == args && let Some(e) = eqs.iter().find(|e| e.0 == idx) { return e.1; }
        }
        match self.conforms(base, tr, &args) {
            Some(Conf::Impl(i, sol)) if (idx as usize) < self.methods[i].assoc.len() => {
                let (t, o) = (self.methods[i].assoc[idx as usize], self.methods[i].owner);
                let sol: Vec<_> = sol.into_iter().map(Some).collect();
                self.subst(t, o, &sol).unwrap_or(t)
            }
            Some(Conf::Builtin(a)) => a[idx as usize],
            _ => self.types.add(Ty::Assoc { base, tr: tr as u32, args, idx }),
        }
    }
    /// Lo que se sabe de un tipo sin resolver, o de un `dyn`: sus cotas.
    pub fn bounds_of(&mut self, t: T) -> Vec<RBound> {
        match self.types.get(t).clone() {
            Ty::Param(o, i) => self.owners[o as usize].bounds[i as usize].clone(),
            Ty::Assoc { base, tr, args, idx } => {
                let o = self.traits[tr as usize].owner;
                let full: Vec<_> = std::iter::once(base).chain(args).map(Some).collect();
                let bs = self.traits[tr as usize].assoc[idx as usize].1.clone();
                bs.iter().map(|b| self.subst_bound(b, o, &full)).collect()
            }
            Ty::Dyn(bs) => bs,
            _ => vec![],
        }
    }

    fn collect(&mut self, decls: Decls) -> R<()> {
        let mut fns = vec![];
        let mut consts = vec![];
        let mut blocks = vec![];
        let mut traits = vec![];
        let mut extensions = vec![];
        let mut kinds = vec![];
        let all = decls.clone();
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
                    kinds.push((owner, 0, a.generics.clone(), m));
                    let mut derives = vec![];
                    for x in &a.derives {
                        match Cap::by_name(&x.name) {
                            Some(Cap::Copy) => return Err(self.diag(m, x.span, "NX-E0110", "`Copy` no se deriva: lo tiene todo valor cuyas partes se pueden copiar").help("quítalo de la lista")),
                            Some(c) if derives.contains(&c) => return Err(self.diag(m, x.span, "NX-E1404", format!("`{}` está dos veces", x.name))),
                            Some(c) => derives.push(c),
                            _ => return Err(self.diag(m, x.span, "NX-E1404", format!("no se puede derivar `{}`", x.name)).help(match x.name.as_str() {
                                "Clone" => "quítalo: los valores se copian solos al asignarlos, `let b = a;`",
                                "Debug" | "Display" | "Show" => "para imprimirlo es `Format`",
                                "Ord" | "PartialOrd" => "para ordenarlo es `Order`",
                                _ => "se derivan Format, PartialEq, Eq, Order, Hash, JsonEncode y JsonDecode",
                            })),
                        }
                    }
                    self.add_item(m, &a.name, Item::Adt(self.adts.len()), a.public)?;
                    self.adts.push(AdtInfo { decl: Rc::new(a), module: m, owner, parts: vec![], derives, storage: None });
                }
                Decl::Const { name, public, ty, value } => {
                    self.add_item(m, &name, Item::Const(self.consts.len()), public)?;
                    self.consts.push(ConstInfo { decl_ty: UNIT, value: Rc::new(value), module: m, name: name.name, at: name.span, func: None });
                    consts.push(ty);
                }
                Decl::Alias { name, public, ty } => {
                    self.add_item(m, &name, Item::Alias(self.aliases.len()), public)?;
                    self.aliases.push((Rc::new(ty), m, None));
                }
                Decl::Trait { name, public, generics, assoc, methods } => {
                    self.add_item(m, &name, Item::Trait(self.traits.len()), public)?;
                    let mut names = vec!["Self".to_owned()];
                    names.extend(generics.iter().map(|g| g.name.name.clone()));
                    let owner = self.new_owner(names);
                    kinds.push((owner, 1, generics.clone(), m));
                    self.traits.push(TraitInfo { name: name.name, module: m, public, owner, methods: HashMap::new(), assoc: assoc.iter().map(|a| (a.name.name.clone(), vec![])).collect() });
                    traits.push((self.traits.len() - 1, generics, assoc, methods));
                }
                Decl::Impl { generics, tr, ty, assoc, methods } => blocks.push((m, Some((generics, tr, assoc)), ty, methods)),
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
            for (i, v) in vs.iter().enumerate() { self.modules[PRELUDE].items.insert(v.name.name.clone(), (Item::Variant(a, i), Vis::All)); }
        }
        // Los nombres que el lenguaje da a las tareas se ven siempre, como `Option`.
        if let Some(t) = self.std_module("task") {
            for n in TASK_NAMES { if let Some(it) = self.modules[t].items.get(*n).copied() { self.modules[PRELUDE].items.insert((*n).to_owned(), it); } }
            if let Some((Item::Adt(a), _)) = self.modules[t].items.get("TaskOutcome").copied() { for (i, n) in ["Completed", "Cancelled"].into_iter().enumerate() { self.modules[PRELUDE].items.insert(n.into(), (Item::Variant(a, i), Vis::All)); } }
        }
        self.learn_old();
        self.resolve_uses()?;
        for (o, from, gs, m) in kinds { self.set_kinds(o, from, &gs, m); }
        self.lang = self.find_lang();
        self.special = self.find_special();
        self.types.slice = self.special.slice;
        self.reach = self.reachable();
        for (m, d) in &all { self.check_public(*m, d)?; }
        for i in 0..self.aliases.len() {
            let (t, m, _) = self.aliases[i].clone();
            if let Err(mut e) = self.ty(&t, &TyEnv { module: m, names: &[] }) {
                if e.code == "NX-E1323" { (e.file, e.start, e.end) = (self.modules[m].file, t.span.start, t.span.end); }
                return Err(e);
            }
        }
        // Cotas y campos de los tipos.
        for a in 0..self.adts.len() {
            let (d, m, o) = (self.adts[a].decl.clone(), self.adts[a].module, self.adts[a].owner);
            let env = self.env_of(o);
            self.set_bounds(o, 0, &d.generics, m, &env)?;
            let e = TyEnv { module: m, names: &env };
            let mut parts = vec![];
            match &d.body {
                AdtBody::Struct(fs) => parts.push(fs.iter().map(|f| { self.ty(&f.ty, &e) }).collect::<R<Vec<_>>>()?),
                AdtBody::Handle(_) => parts.push(vec![]),
                AdtBody::Enum(vs) => for v in vs { parts.push(v.payload.iter().map(|t| { self.ty(t, &e) }).collect::<R<Vec<_>>>()?); }
            }
            self.adts[a].parts = parts;
            if let Some(x) = &d.storage { self.adts[a].storage = Some(self.find_storage(x, &e)?); }
        }
        self.check_layouts()?;
        for a in 0..self.adts.len() { self.check_growth(a)?; }
        for (i, ty) in consts.iter().enumerate() {
            let m = self.consts[i].module;
            self.consts[i].decl_ty = self.ty(ty, &TyEnv { module: m, names: &[] })?;
        }
        // Las firmas pueden fijar tipos asociados: antes hacen falta las cotas de los traits.
        for (t, generics, assoc, _) in &traits {
            let (m, o) = (self.traits[*t].module, self.traits[*t].owner);
            let env = self.env_of(o);
            let args: Vec<T> = env[1..].iter().map(|x| x.1).collect();
            let extra: Vec<_> = assoc.iter().enumerate().map(|(i, a)| (a.name.name.clone(), self.types.add(Ty::Assoc { base: env[0].1, tr: *t as u32, args: args.clone(), idx: i as u32 }))).collect();
            self.owners[o as usize].extra = extra;
            let env = self.env_of(o);
            self.set_bounds(o, 1, generics, m, &env)?;
            self.owners[o as usize].bounds[0].push(RBound::Trait(*t, args, vec![]));
            for (i, a) in assoc.iter().enumerate() {
                let bs = a.bounds.iter().map(|b| self.bound(b, &TyEnv { module: m, names: &env })).collect::<R<_>>()?;
                self.traits[*t].assoc[i].1 = bs;
            }
        }
        for id in fns { self.finish_fn(id, &[], None)?; }
        for (t, _, _, methods) in traits {
            let (m, o) = (self.traits[t].module, self.traits[t].owner);
            let me = self.types.add(Ty::Param(o, 0));
            let prefix = format!("{}.", self.traits[t].name);
            for f in methods {
                let id = self.placeholder_fn(m, f, prefix.clone());
                let n = self.fns[id].decl.name.name.clone();
                self.finish_fn(id, &[o], Some(me))?;
                self.index.trait_of.insert(id, t);
                self.index.named.entry(n.clone()).or_default().push(t);
                self.traits[t].methods.insert(n, id);
            }
        }
        let mut late = vec![];
        for (m, tr, ty, methods) in blocks {
            // `extend Caja<A, B>`: los argumentos que no son tipos conocidos son parámetros.
            let mut names = vec![];
            let mut generics = vec![];
            match &tr {
                Some((g, ..)) => { names.extend(g.iter().map(|x| x.name.name.clone())); generics = g.clone(); }
                None => if let TypeKind::Path(_, args) = &ty.kind {
                    for a in args {
                        if let TypeKind::Path(p, sub) = &a.kind && p.len() == 1 && sub.is_empty() && !self.is_type_name(m, &p[0].name) { names.push(p[0].name.clone()); }
                    }
                }
            }
            let o = self.new_owner(names);
            self.set_kinds(o, 0, &generics, m);
            if tr.is_none() { self.header_kinds(o, m, &ty); }
            let env = self.env_of(o);
            self.set_bounds(o, 0, &generics, m, &env)?;
            let e = TyEnv { module: m, names: &env };
            let t = self.ty(&ty, &e)?;
            if self.is_dyn(t) { return Err(self.diag(m, ty.span, "NX-E1503", format!("no se añaden métodos a `{}`: hace lo que promete su trait", self.tname(t))).help("pon el método en el trait, con cuerpo si vale para todos, o escribe una función que reciba `view dyn …`")); }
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
            let mut chosen = vec![];
            let tr2 = match &tr {
                Some((_, tr, assoc)) => {
                    let (id, args, eqs) = self.trait_ref(tr, &e)?;
                    if !eqs.is_empty() { return Err(self.diag(m, tr.span, "NX-E1502", "el tipo asociado se elige dentro del `impl`").help("escribe `type Nombre = Tipo;` entre las llaves")); }
                    chosen = self.impl_assoc(id, assoc, &e, ty.span)?;
                    self.owners[o as usize].extra = self.traits[id].assoc.iter().map(|a| a.0.clone()).zip(chosen.iter().copied()).collect();
                    Some((id, args))
                }
                None => None,
            };
            let mut fns = HashMap::new();
            let prefix = format!("{}.", self.tname(t));
            for f in methods {
                let id = self.placeholder_fn(m, f, prefix.clone());
                let n = self.fns[id].decl.name.clone();
                self.finish_fn(id, &[o], Some(t))?;
                if tr2.is_none() {
                    for other in self.rivals(None, t).into_iter().map(|i| &self.methods[i]) {
                        if other.module == m && other.fns.contains_key(&n.name) && self.overlap(other.ty, t) {
                            return Err(self.diag(m, n.span, "NX-E1322", format!("`{}` ya tiene un método `{}`", self.tname(t), n.name)));
                        }
                    }
                }
                fns.insert(n.name, id);
            }
            self.learn_old_methods(m, &mut fns);
            if let Some((tid, targs)) = &tr2 {
                let tid = *tid;
                let ts = tr.as_ref().unwrap().1.span;
                self.check_orphan(tid, t, m, ts)?;
                if [self.special.layout, self.special.region].contains(&Some(tid)) && m != self.traits[tid].module { return Err(self.diag(m, ts, "NX-E0110", format!("`{}` no se implementa: sus tipos los pone el lenguaje", self.traits[tid].name))); }
                if tid == self.lang.suspend { return Err(self.diag(m, ts, "NX-E0110", "`SuspendSafe` no se implementa: lo tiene todo valor que no preste nada para cambiarlo")); }
                if tid == self.cap_trait(Cap::Copy) { return Err(self.diag(m, ts, "NX-E0110", "`Copy` no se implementa: lo tiene todo valor cuyas partes se pueden copiar")); }
                if tid == self.lang.resource && !matches!(self.types.get(t), Ty::Adt(a, _) if !matches!(self.adts[*a].decl.body, AdtBody::Handle(_))) {
                    return Err(self.diag(m, ty.span, "NX-E1502", "solo un `struct` o un `enum` tiene limpieza propia").help("guarda el valor dentro de un struct e implementa `Resource` para él"));
                }
                if tid == self.lang.resource && let Ty::Adt(a, args) = self.types.get(t).clone() {
                    // En la consola puede haber ya valores de ese tipo, hechos sin limpieza.
                    if self.modules[m].cell && self.adts[a].module != m { return Err(self.diag(m, ty.span, "NX-E1502", format!("`{}` ya existe, y su limpieza se decide al declararlo", self.tname(t))).help("escribe otra vez el tipo y su `impl Resource` en la misma entrada")); }
                    // Vale para todo valor del tipo: si no, unos se cerrarían y otros no.
                    let (ao, full) = (self.adts[a].owner, args.iter().map(|x| Some(*x)).collect::<Vec<_>>());
                    let mut free = true;
                    for (i, x) in args.iter().enumerate() {
                        let Ty::Param(po, k) = *self.types.get(*x) else { free = false; break };
                        let given: Vec<_> = self.owners[ao as usize].bounds[i].clone().iter().map(|b| format!("{:?}", self.subst_bound(b, ao, &full))).collect();
                        free &= po == o && !args[..i].contains(x) && self.owners[o as usize].bounds[k as usize].iter().all(|b| given.contains(&format!("{b:?}")));
                    }
                    if !free { return Err(self.diag(m, ty.span, "NX-E1502", format!("la limpieza vale para todo `{}`, sin condiciones", self.adts[a].decl.name.name)).help("pon la condición en la declaración del tipo, como en `struct Caja<T: Format>`")); }
                }
                if let Some(c) = self.lang.caps.iter().find(|c| c.0 == tid).map(|c| c.1) && matches!(self.types.get(t), Ty::Adt(a, _) if self.adts[*a].derives.contains(&c)) {
                    return Err(self.diag(m, ty.span, "NX-E1313", format!("`{}` ya deriva `{}`", self.tname(t), c.name())).help(format!("quita `{}` de su `@derive`", c.name())));
                }
                for other in self.rivals(Some(tid), t).into_iter().map(|i| &self.methods[i]) {
                    if other.tr.as_ref().is_some_and(|x| x.0 == tid && x.1.iter().zip(targs).all(|(a, b)| self.overlap(*a, *b))) && self.overlap(other.ty, t) {
                        return Err(self.diag(m, ty.span, "NX-E1313", format!("`{}` ya implementa `{}`", self.tname(t), self.traits[tid].name)).help(format!("el otro `impl` está en {}", self.place(other.module, other.at))));
                    }
                }
                late.push((self.methods.len(), m, ty.span, tr.as_ref().unwrap().2.iter().map(|a| (a.name.name.clone(), a.ty.as_ref().unwrap().span)).collect::<Vec<_>>()));
            }
            let (i, shape) = (self.methods.len(), self.shape(t));
            self.index.blocks.entry(tr2.as_ref().map(|x| x.0)).or_default().entry(shape).or_default().push(i);
            self.index.block_of.extend(fns.values().map(|f| (*f, i)));
            self.methods.push(Methods { owner: o, ty: t, module: m, tr: tr2, assoc: chosen, fns, at: ty.span });
        }
        self.active = vec![vec![]; self.modules.len()];
        for (m, p) in extensions {
            // `modulo.Tipo`: las extensiones que `modulo` declara para `Tipo`.
            let (last, before) = p.split_last().unwrap();
            let from = match before { [] => m, _ => match self.resolve_path(m, before)? { Item::Module(k) => k, _ => return Err(self.diag(m, before.last().unwrap().span, "NX-E0101", "aquí va un módulo").help("`use extension modulo.Tipo;`")) } };
            let own = if last.name == "List" || last.name == "Array" && self.was_list(m, last) { Some(Ty::List(UNIT)) } else { builtin(&last.name) };
            let t = match own {
                Some(t) => self.types.add(t),
                None => match self.named_in(from, last, m)? {
                    Item::Adt(a) => { let o = self.adts[a].owner; let ps = (0..self.owners[o as usize].names.len()).map(|i| self.types.add(Ty::Param(o, i as u32))).collect(); self.types.add(Ty::Adt(a, ps)) }
                    _ => return Err(self.diag(m, last.span, "NX-E0102", format!("`{}` no es un tipo", last.name))),
                },
            };
            if !self.methods.iter().any(|x| x.tr.is_none() && x.module == from && self.same_head(x.ty, t)) {
                return Err(self.diag(m, last.span, "NX-E0101", format!("`{}` no tiene ningún `extend` para `{}`", self.called(m, from), last.name)));
            }
            self.active[m].push((from, t));
        }
        for (i, m, span, spans) in late { self.check_impl(i, m, span, &spans)?; }
        // Lo que se preguntó antes de conocer todos los tipos no vale.
        self.lends.clear();
        self.check_dyns()?;
        for a in 0..self.adts.len() {
            self.check_storage(a)?;
            let (d, m) = (self.adts[a].decl.clone(), self.adts[a].module);
            if let (AdtBody::Struct(fs), true) = (&d.body, d.decoded) {
                // Un campo con `@json(skip)` no está en el JSON, y al leer algo tiene que valer.
                for (f, t) in fs.iter().zip(self.adts[a].parts[0].clone()) {
                    if f.in_json().is_some() || matches!(self.types.get(t), Ty::Adt(o, _) if *o == self.option) { continue; }
                    return Err(self.diag(m, f.ty.span, "NX-E1404", format!("`{}` se deja fuera del JSON y no se sabe qué vale al leerlo", f.name.name)).help(format!("hazlo `Option<{}>`, que al leer es `None`; o quita `JsonDecode` de `{}` y escribe su `impl` a mano", self.tname(t), d.name.name)));
                }
            }
            let types: Vec<(T, Span)> = match &d.body {
                AdtBody::Struct(fs) => self.adts[a].parts[0].iter().copied().zip(fs.iter().map(|f| f.ty.span)).collect(),
                AdtBody::Handle(_) => vec![],
                AdtBody::Enum(vs) => self.adts[a].parts.concat().into_iter().zip(vs.iter().flat_map(|v| v.payload.iter().map(|t| t.span))).collect(),
            };
            if self.adts[a].derives.contains(&Cap::Eq) && !self.adts[a].derives.contains(&Cap::PartialEq) {
                let s = d.derives.iter().find(|x| x.name == "Eq").unwrap().span;
                return Err(self.diag(m, s, "NX-E1403", "`Eq` pide también `PartialEq`").help("escribe `@derive(PartialEq, Eq)`"));
            }
            for (t, s) in types {
                for c in self.adts[a].derives.clone() {
                    if !self.types.has_param(t) && !self.has_cap(t, c) {
                        return Err(self.diag(m, s, "NX-E1403", format!("no se puede derivar {}: `{}` no lo tiene", c.name(), self.tname(t))));
                    }
                }
            }
        }
        Ok(())
    }

    /// ¿Pueden coincidir dos tipos con parámetros? Aproximación por la cabeza del tipo.
    fn overlap(&self, a: T, b: T) -> bool {
        match (self.types.get(a), self.types.get(b)) {
            (Ty::Param(..), _) | (_, Ty::Param(..)) => true,
            (Ty::List(x), Ty::List(y)) => self.overlap(*x, *y),
            (Ty::Adt(d, x), Ty::Adt(e, y)) => d == e && x.iter().zip(y).all(|(x, y)| self.overlap(*x, *y)),
            _ => a == b,
        }
    }

    fn check_impl(&mut self, i: usize, m: usize, span: Span, spans: &[(String, Span)]) -> R<()> {
        let (tid, targs) = self.methods[i].tr.clone().unwrap();
        for (k, t) in self.methods[i].assoc.clone().into_iter().enumerate() {
            let (n, bs) = self.traits[tid].assoc[k].clone();
            let full: Vec<_> = std::iter::once(self.methods[i].ty).chain(targs.iter().copied()).map(Some).collect();
            let o = self.traits[tid].owner;
            for b in bs {
                let b = self.subst_bound(&b, o, &full);
                if self.satisfies(t, &b) { continue; }
                let s = spans.iter().find(|x| x.0 == n).map_or(span, |x| x.1);
                let what = match &b { RBound::Cap(c) => c.name().to_owned(), RBound::Trait(tr, ..) => self.traits[*tr].name.clone(), RBound::Call { .. } => "la llamada que pide".into() };
                return Err(self.diag(m, s, "NX-E1501", format!("`{}` no cumple `{what}`, que `{}` pide para su tipo `{n}`", self.tname(t), self.traits[tid].name)));
            }
        }
        let mut want: Vec<_> = self.traits[tid].methods.iter().map(|(n, f)| (n.clone(), *f)).collect();
        want.sort();
        for (n, tf) in &want {
            let Some(f) = self.methods[i].fns.get(n).copied() else {
                if self.fns[*tf].decl.body.is_some() { continue; }
                return Err(self.diag(m, span, "NX-E1502", format!("falta el método `{n}` que pide `{}`", self.traits[tid].name)));
            };
            // El método tiene sus propios parámetros de tipo: primero van los del `impl`.
            let own = self.own_params(f);
            let io = self.methods[i].owner;
            let mine: Vec<_> = own.iter().map(|t| Some(*t)).collect();
            let mut args = vec![];
            let of = self.methods[i].ty;
            for t in std::iter::once(of).chain(targs.iter().copied()) { args.push(self.subst(t, io, &mine)); }
            args.extend(own[self.owners[self.methods[i].owner as usize].names.len()..].iter().map(|t| Some(*t)));
            let (a, b) = (self.fns[*tf].sig.clone(), self.fns[f].sig.clone());
            let o = self.fns[*tf].owner;
            let same = a.params.len() == b.params.len()
                && a.params.iter().zip(&b.params).all(|(x, y)| x.mode == y.mode && self.subst(x.ty, o, &args) == Some(y.ty))
                && self.subst(a.ret, o, &args) == Some(b.ret) && self.fns[*tf].decl.is_async == self.fns[f].decl.is_async;
            if !same {
                let modes: Vec<_> = a.params.iter().map(|p| {
                    let t = self.subst(p.ty, o, &args).unwrap_or(p.ty);
                    if p.name == "self" { format!("self: {}", mode_name(p.mode)) } else { format!("{}: {} {}", p.name, mode_name(p.mode), self.tname(t)) }
                }).collect();
                let ret = self.subst(a.ret, o, &args).unwrap_or(a.ret);
                let ret = if ret == UNIT { String::new() } else { format!(" -> {}", self.tname(ret)) };
                return Err(self.diag(self.fns[f].module, self.fns[f].decl.name.span, "NX-E1502", format!("la firma de `{n}` no coincide con la de `{}`", self.traits[tid].name)).help(format!("tiene que ser `{}fn {n}({}){ret}`; los nombres de los parámetros pueden cambiar", if self.fns[*tf].decl.is_async { "async " } else { "" }, modes.join(", "))));
            }
        }
        for (n, tf) in &want {
            let Some(f) = self.methods[i].fns.get(n).copied() else { continue };
            let (mine, theirs) = (self.fn_flow(f), self.fn_flow(*tf));
            let Some(x) = mine.excess(&theirs) else { continue };
            let (sig, tr) = (self.fns[f].sig.clone(), self.traits[tid].name.clone());
            let name = |i: u32| sig.params[i as usize].name.clone();
            let says = match x { Excess::From(o) => format!("from({})", name(o)), Excess::Later(o) => format!("result_from({})", name(o)), Excess::Retains(o, d) => format!("retains({}, in: {})", name(o), name(d)) };
            return Err(self.diag(self.fns[f].module, self.fns[f].decl.name.span, "NX-E1502", format!("`{n}` dice `{says}`, y el `{n}` de `{tr}` no: quien lo llame por el trait no lo sabría")).help(format!("escribe `{says}` también en el trait, o quítalo de aquí")));
        }
        for (n, f) in &self.methods[i].fns {
            if !want.iter().any(|w| w.0 == *n) {
                return Err(self.diag(m, self.fns[*f].decl.name.span, "NX-E1502", format!("`{}` no tiene un método `{n}`", self.traits[tid].name)));
            }
        }
        Ok(())
    }

    fn is_type_name(&self, m: usize, n: &str) -> bool {
        builtin(n).is_some() || ["List", "Array", "Future"].contains(&n) || matches!(self.lookup(m, n), Some((Item::Adt(_) | Item::Alias(_) | Item::Module(_), _)))
    }

    fn placeholder_fn(&mut self, m: usize, d: FnDecl, prefix: String) -> usize {
        self.fns.push(FnInfo { decl: Rc::new(d), module: m, owner: 0, sig: Rc::new(Sig { params: vec![], ret: UNIT, flow: Flow::default() }), prefix });
        self.fns.len() - 1
    }

    /// Calcula la firma. `outer` son los dueños de los parámetros del bloque que la contiene.
    fn finish_fn(&mut self, id: usize, outer: &[u32], self_ty: Option<T>) -> R<()> {
        let (d, m) = (self.fns[id].decl.clone(), self.fns[id].module);
        let mut names = vec![];
        let mut bounds = vec![];
        let mut outer_owner = None;
        let (mut kinds, mut extra) = (vec![], vec![]);
        for o in outer {
            names.extend(self.owners[*o as usize].names.clone());
            bounds.extend(self.owners[*o as usize].bounds.clone());
            kinds.extend(self.owners[*o as usize].kinds.clone());
            extra.extend(self.owners[*o as usize].extra.clone());
            outer_owner = Some(*o);
        }
        let k = names.len();
        names.extend(d.generics.iter().map(|g| g.name.name.clone()));
        let owner = self.new_owner(names);
        self.owners[owner as usize].kinds[..k].clone_from_slice(&kinds);
        self.set_kinds(owner, k, &d.generics, m);
        let outer_args: Vec<_> = (0..k).map(|i| Some(self.types.add(Ty::Param(owner, i as u32)))).collect();
        for (n, t) in extra { let t = self.subst(t, outer_owner.unwrap(), &outer_args).unwrap(); self.owners[owner as usize].extra.push((n, t)); }
        let env = self.env_of(owner);
        let own = &env[env.len() - self.owners[owner as usize].names.len()..];
        for (i, bs) in bounds.iter().enumerate() {
            self.owners[owner as usize].bounds[i] = bs.iter().map(|b| self.subst_bound(b, outer_owner.unwrap(), &outer_args)).collect();
        }
        self.set_bounds(owner, k, &d.generics, m, &env)?;
        for g in &d.wheres {
            let Some(i) = own[..k].iter().position(|x| x.0 == g.name.name) else {
                return Err(self.diag(m, g.name.span, "NX-E0101", format!("`{}` no es un parámetro de tipo", g.name.name)));
            };
            self.set_bounds(owner, i, std::slice::from_ref(g), m, &env)?;
        }
        let self_ty = self_ty.map(|t| match outer_owner { Some(o) => self.subst(t, o, &outer_args).unwrap(), None => t });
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
                return Err(self.diag(m, p.name.span, "NX-E1110", "un generador guarda sus parámetros: usa `move` para los valores que no son números ni Bool"));
            }
            if self.is_slice(ty) {
                let at = p.ty.as_ref().map_or(p.name.span, |t| t.span);
                if p.mode == Mode::Move { return Err(self.diag(m, at, "NX-E1104", "una vista no se entrega: mira elementos que son de otro").help(format!("recíbela con `view` para leerlos o con `edit` para cambiarlos: `{}: view {}`", p.name.name, self.tname(ty)))); }
                if let Some(x) = &p.default && !matches!(&x.kind, ExprKind::List(v) if v.is_empty()) { return Err(self.diag(m, x.span, "NX-E1104", "el valor por defecto de una vista solo puede ser `[]`").help("no hay de quién mirar otros elementos: usa `List<…>`")); }
            }
            params.push(PSig { name: p.name.name.clone(), mode: p.mode, ty, default: p.default.clone() });
        }
        let mut ret = match &d.ret { Some(t) => self.ty(t, &e)?, None => UNIT };
        let who: Vec<_> = params.iter().map(|p| (Some(p.name.as_str()), p.mode)).collect();
        let flow = self.flow(&d.origins, &who, d.is_async || self.gives_future(ret), m)?;
        if d.is_gen && let Some(n) = d.origins.names().next() { return Err(self.diag(m, n.span, "NX-E1110", "un generador no lleva préstamos: guarda sus parámetros").help("quita la cláusula")); }
        // Un `Future` que se queda con algo no es del mismo tipo que uno que no depende de nadie.
        if flow.from.is_some() && !d.is_async { ret = self.holding(ret); }
        if d.is_gen && self.lends(ret, false) { return Err(self.diag(m, d.ret.as_ref().map_or(d.name.span, |t| t.span), "NX-E1110", format!("un generador no da `{}`: lo que mira podría ser suyo, y él acaba antes", self.tname(ret))).help("da una copia, como con `s.ToList()`")); }
        if d.is_gen && d.ret.is_none() {
            return Err(self.diag(m, d.name.span, "NX-E1110", "un generador declara lo que produce: `gen fn F() -> I64`"));
        }
        if d.external.is_some() == d.body.is_some() && (d.external.is_some() || self.traits.iter().all(|t| Some(t.owner) != outer_owner)) {
            return Err(self.diag(m, d.name.span, "NX-E0002", if d.body.is_some() { "una función `@extern` no lleva cuerpo" } else { "falta el cuerpo de la función" }));
        }
        if d.external.is_some() { self.check_foreign(m, &d, &params, ret)?; }
        let f = &mut self.fns[id];
        f.owner = owner;
        f.sig = Rc::new(Sig { params, ret, flow });
        Ok(())
    }

    fn set_bounds(&mut self, owner: u32, from: usize, gs: &[Generic], m: usize, env: &[(String, T)]) -> R<()> {
        for (i, g) in gs.iter().enumerate() {
            let mut out = vec![];
            if self.owners[owner as usize].kinds[from + i].is_some() { continue; }
            for b in &g.bounds { out.push(self.bound(b, &TyEnv { module: m, names: env })?); }
            self.owners[owner as usize].bounds[from + i].extend(out);
        }
        Ok(())
    }
    pub fn call_bound(&self, o: u32, i: u32) -> Option<RBound> {
        self.owners[o as usize].bounds[i as usize].iter().find(|b| matches!(b, RBound::Call { .. })).cloned()
    }
    /// Argumentos de una declaración genérica en su orden, y los que llevan un nombre que no es suyo.
    /// De una función pueden faltar al final las regiones: las dicen los argumentos.
    pub fn generic_args(&mut self, owner: u32, skip: usize, args: &[Type], e: &TyEnv, span: Span, what: &str) -> R<(Vec<T>, Vec<(Ident, Type)>)> {
        let (names, kinds) = { let o = &self.owners[owner as usize]; (o.names[skip..].to_vec(), o.kinds[skip..].to_vec()) };
        let mut slot = vec![None; names.len()];
        let mut left = vec![];
        for a in args {
            let (i, v) = match &a.kind {
                TypeKind::Named(n, v) => match names.iter().position(|x| *x == n.name) {
                    Some(i) if kinds[i].is_some() || self.special.table.is_some_and(|t| self.adts[t].owner == owner) && n.name == "layout" => {
                        if let Some(x) = &self.notes { x.borrow_mut().generics.entry((self.modules[e.module].file, n.span.start)).or_insert((owner, skip + i)); }
                        (i, &**v)
                    }
                    Some(_) => return Err(self.diag(e.module, n.span, "NX-E0102", format!("`{}` es un tipo: se escribe sin su nombre", n.name))),
                    None => { left.push((n.clone(), (**v).clone())); continue; }
                },
                _ => match slot.iter().position(Option::is_none) {
                    Some(i) => (i, a),
                    None => return Err(self.diag(e.module, span, "NX-E0102", format!("`{what}` lleva {} argumentos de tipo y hay más", names.len()))),
                },
            };
            if slot[i].is_some() { return Err(self.diag(e.module, a.span, "NX-E0102", format!("`{}` se da dos veces", names[i]))); }
            slot[i] = Some(match kinds[i] { Some(k) => self.const_arg(v, k, e, &names[i])?, None => self.ty(v, e)? });
        }
        let mut have = slot.iter().flatten().count();
        let rest = have < names.len() && slot[..have].iter().all(Option::is_some) && self.owners[owner as usize].bounds[skip + have..].iter().all(|b| b.iter().any(|b| matches!(b, RBound::Trait(t, ..) if Some(*t) == self.special.region)));
        // Dentro de una región, un tipo que cuelga de una es de esa si no dice otra cosa.
        if rest && let Some(r) = self.region_here && self.adts.iter().any(|a| a.owner == owner) { for s in &mut slot[have..] { *s = Some(r); } have = names.len(); }
        if have < names.len() && !(rest && self.adts.iter().all(|a| a.owner != owner)) { return Err(self.diag(e.module, span, "NX-E0102", format!("`{what}` lleva {} argumentos de tipo y hay {have}", names.len()))); }
        Ok((slot.into_iter().flatten().collect(), left))
    }
    /// El valor de un parámetro constante de tipo `kind`.
    fn const_arg(&mut self, t: &Type, kind: T, e: &TyEnv, name: &str) -> R<T> {
        let wrong = |s: &Self| Err(s.diag(e.module, t.span, "NX-E0102", format!("`{name}` es un valor de tipo `{}`", s.tname(kind))).help(format!("por ejemplo `{name}: {}`", if kind == BOOL { "true" } else { "4" })));
        match (&t.kind, self.types.get(kind).clone()) {
            (TypeKind::Int(n), Ty::Int(k)) => {
                if *n < k.range().0 || *n > k.range().1 { return Err(self.diag(e.module, t.span, "NX-E0107", format!("{n} no cabe en `{}`", k.name()))); }
                Ok(self.types.add(Ty::Val(kind, *n)))
            }
            (TypeKind::Bool(b), Ty::Bool) => Ok(self.types.add(Ty::Val(kind, i128::from(*b)))),
            (TypeKind::Path(p, a), _) if p.len() == 1 && a.is_empty() => match e.names.iter().rev().find(|x| x.0 == p[0].name).map(|x| (x.1, self.types.get(x.1).clone())) {
                Some((t, Ty::Param(o, i))) if self.owners[o as usize].kinds[i as usize] == Some(kind) => Ok(t),
                None if matches!(self.lookup(e.module, &p[0].name), Some((Item::Const(_), _))) => Err(self.diag(e.module, t.span, "NX-E0006", "usar una constante con nombre como argumento de tipo todavía no está disponible").help("escribe su valor")),
                _ => wrong(self),
            },
            _ => wrong(self),
        }
    }
    /// En `extend Bloque<T, tamano>`, los nombres toman la clase del parámetro que ocupan.
    fn header_kinds(&mut self, o: u32, m: usize, ty: &Type) {
        let TypeKind::Path(p, args) = &ty.kind else { return };
        let Ok(Item::Adt(a)) = self.resolve_path(m, p) else { return };
        let kinds = self.owners[self.adts[a].owner as usize].kinds.clone();
        for (x, k) in args.iter().zip(kinds) {
            if let TypeKind::Path(n, _) = &x.kind && let Some(i) = self.owners[o as usize].names.iter().position(|y| *y == n[0].name) { self.owners[o as usize].kinds[i] = k; }
        }
    }
    #[allow(clippy::type_complexity)]
    fn trait_ref(&mut self, t: &Type, e: &TyEnv) -> R<(usize, Vec<T>, Vec<(u32, T)>)> {
        if let TypeKind::Path(p, args) = &t.kind && let Item::Trait(id) = self.resolve_path(e.module, p)? {
            let name = self.traits[id].name.clone();
            let (args, named) = self.generic_args(self.traits[id].owner, 1, args, e, t.span, &name)?;
            let mut eqs = vec![];
            for (n, v) in named {
                let Some(i) = self.traits[id].assoc.iter().position(|a| a.0 == n.name) else { return Err(self.diag(e.module, n.span, "NX-E1402", format!("`{name}` no tiene un tipo asociado `{}`", n.name))); };
                self.note_assoc(e.module, &n, id, i);
                if eqs.iter().any(|x: &(u32, T)| x.0 == i as u32) { return Err(self.diag(e.module, n.span, "NX-E0102", format!("`{}` se da dos veces", n.name))); }
                let v = self.ty(&v, e)?;
                eqs.push((i as u32, v));
            }
            return Ok((id, args, eqs));
        }
        Err(self.diag(e.module, t.span, "NX-E0101", "se esperaba un trait"))
    }
    fn find_lang(&self) -> Lang {
        let id = |n: &str| match self.modules[PRELUDE].items.get(n) { Some((Item::Trait(t), _)) => *t, _ => unreachable!("falta el trait {n} en el preámbulo") };
        let caps = [Cap::Format, Cap::PartialEq, Cap::Eq, Cap::Order, Cap::Hash, Cap::Copy];
        Lang { iterator: id("Iterator"), suspend: id("SuspendSafe"), resource: id("Resource"), neg: id("Neg"), index: id("Index"), ops: ["Add", "Sub", "Mul", "Div", "Rem"].map(id).to_vec(), caps: caps.map(|c| (id(c.name()), c)).to_vec() }
    }
    fn prelude_type(&self, n: &str) -> Option<usize> { match self.modules[PRELUDE].items.get(n) { Some((Item::Adt(a), _)) => Some(*a), _ => None } }
    /// El tipo de los elementos de algo que se recorre y se indexa: una lista, un `Array` o un `Slice`.
    pub fn items(&self, t: T) -> Option<T> {
        match self.types.get(t) { Ty::List(e) => Some(*e), Ty::Adt(a, x) if [self.special.array, self.special.slice].contains(&Some(*a)) => Some(x[0]), _ => None }
    }
    pub fn is_slice(&self, t: T) -> bool { self.types.is_slice(t) }
    pub fn slice(&mut self, t: T) -> T { let a = self.special.slice.expect("Slice"); self.types.add(Ty::Adt(a, vec![t])) }
    /// ¿Tiene `Slice` un método con este nombre?
    pub fn views(&self, n: &str) -> bool { self.methods.iter().any(|x| x.tr.is_none() && self.is_slice(x.ty) && x.fns.contains_key(n)) }
    /// De un `Array`: el tipo de sus elementos y cuántos lleva, si ya se sabe.
    pub fn array_of(&self, t: T) -> Option<(T, Option<i128>)> {
        match self.types.get(t) { Ty::Adt(a, x) if Some(*a) == self.special.array => Some((x[0], match self.types.get(x[1]) { Ty::Val(_, n) => Some(*n), _ => None })), _ => None }
    }
    fn find_special(&self) -> Special {
        let of = |m: &str, n: &str| self.std_module(m).and_then(|m| self.modules[m].items.get(n)).map(|x| x.0);
        let adt = |m: &str, n: &str| match of(m, n) { Some(Item::Adt(a)) => Some(a), _ => None };
        let tr = |m: &str, n: &str| match of(m, n) { Some(Item::Trait(t)) => Some(t), _ => None };
        Special {
            table: adt("table", "Table"), view: adt("table", "UniqueTableView"), soa: adt("table", "Soa"), layout: tr("table", "TableLayout"),
            regional: adt("memory", "RegionList"), region: tr("memory", "Region"), shared: adt("shared", "Shared"), raw: adt("mem", "RawAllocation"), loose: adt("mem", "RawHandle"),
            common: adt("task", "Mutex"), group: adt("task", "Group"), handle: adt("task", "TaskHandle"), outcome: adt("task", "TaskOutcome"),
            array: self.prelude_type("Array"), slice: self.prelude_type("Slice"),
        }
    }
    pub fn cap_trait(&self, c: Cap) -> usize { self.lang.caps.iter().find(|x| x.1 == c).unwrap().0 }
    fn impl_assoc(&mut self, id: usize, given: &[Assoc], e: &TyEnv, span: Span) -> R<Vec<T>> {
        let want: Vec<_> = self.traits[id].assoc.iter().map(|a| a.0.clone()).collect();
        if let Some(a) = given.iter().find(|a| !want.contains(&a.name.name)) {
            return Err(self.diag(e.module, a.name.span, "NX-E1502", format!("`{}` no tiene un tipo asociado `{}`", self.traits[id].name, a.name.name)));
        }
        let mut out = vec![];
        for n in want {
            let Some(a) = given.iter().find(|a| a.name.name == n) else { return Err(self.diag(e.module, span, "NX-E1502", format!("falta elegir el tipo `{n}` que pide `{}`", self.traits[id].name)).help(format!("escribe `type {n} = …;` dentro del `impl`"))); };
            out.push(self.ty(a.ty.as_ref().unwrap(), e)?);
        }
        Ok(out)
    }
    /// Paquete de un módulo: su raíz. Toda la biblioteca es uno solo.
    pub fn package(&self, mut m: usize) -> usize {
        while let Some(p) = self.modules[m].parent { m = p; }
        if self.modules[m].name.starts_with("std.") { PRELUDE } else { m }
    }
    /// Un paquete implementa sus traits, o cualquiera para un tipo que él declara.
    fn check_orphan(&self, tr: usize, t: T, m: usize, span: Span) -> R<()> {
        let mine = self.package(m);
        if self.package(self.traits[tr].module) == mine { return Ok(()); }
        if let Ty::Adt(a, _) = self.types.get(t) && self.package(self.adts[*a].module) == mine { return Ok(()); }
        Err(self.diag(m, span, "NX-E1312", format!("ni `{}` ni `{}` son de este paquete", self.traits[tr].name, self.tname(t))).help("envuelve el valor en un struct tuyo e implementa el trait para él"))
    }
    /// Lo que dicen las cláusulas de una firma. `who`: cómo se llama y se recibe cada parámetro. `later`: da un trabajo `async`.
    pub fn flow(&self, p: &Provenance, who: &[(Option<&str>, Mode)], later: bool, m: usize) -> R<Flow> {
        let find = |n: &Ident| who.iter().position(|w| w.0 == Some(n.name.as_str())).map(|i| i as u32).ok_or_else(|| {
            let d = self.diag(m, n.span, "NX-E0101", format!("no hay ningún parámetro `{}`", n.name));
            let all: Vec<_> = who.iter().filter_map(|w| w.0).map(|n| format!("`{n}`")).collect();
            if all.is_empty() { d.help("ponles nombre a los parámetros para poder decir cuál es: `(v: move T)`") } else { d.help(format!("aquí se nombra un parámetro: {}", all.join(", "))) }
        });
        let all = |l: &[Ident]| -> R<Vec<Origin>> { let mut v = l.iter().map(|n| Ok(Origin { who: find(n)?, deep: true })).collect::<R<Vec<_>>>()?; v.sort_unstable(); v.dedup(); Ok(v) };
        let mut out = Flow { from: p.from.as_deref().map(all).transpose()?, later: p.later.as_deref().map(all).transpose()?, retains: vec![] };
        if !later && let Some(n) = p.later.iter().flatten().next() {
            return Err(self.diag(m, n.span, "NX-E0102", "`result_from` habla de lo que da un trabajo `async` al acabar, y aquí no hay ninguno").help(format!("de lo que se devuelve directamente se dice `from({})`", n.name)));
        }
        for (what, to) in &p.retains {
            let (o, d) = (Origin { who: find(what)?, deep: true }, find(to)?);
            if who[d as usize].1 != Mode::Edit { return Err(self.diag(m, to.span, "NX-E1320", format!("`{}` no se recibe con `edit`: no se le puede guardar nada", to.name)).help(format!("quita `retains`, o recíbelo con `edit`: `{}: edit …`", to.name))); }
            out.retains.push((o, d));
        }
        Ok(out)
    }
    /// ¿Hay un trabajo `async` en lo que se devuelve?
    fn gives_future(&self, t: T) -> bool {
        match self.types.get(t) { Ty::Future(..) => true, Ty::List(e) => self.gives_future(*e), Ty::Adt(_, a) => a.iter().any(|x| self.gives_future(*x)), _ => false }
    }
    /// El mismo tipo, con sus trabajos `async` pudiendo tener algo prestado.
    fn holding(&mut self, t: T) -> T {
        let t = match self.types.get(t).clone() {
            Ty::Future(e, _, p) => { let e = self.holding(e); Ty::Future(e, true, p) }
            Ty::List(e) => { let e = self.holding(e); Ty::List(e) }
            Ty::Adt(a, x) => { let x = x.into_iter().map(|x| self.holding(x)).collect(); Ty::Adt(a, x) }
            _ => return t,
        };
        self.types.add(t)
    }
    fn bound(&mut self, b: &Bound, e: &TyEnv) -> R<RBound> {
        Ok(match b {
            Bound::Call { calls, params, names, ret, origins, with, .. } => {
                let ps = params.iter().map(|(m, t)| Ok((*m, self.ty(t, e)?))).collect::<R<Vec<_>>>()?;
                let mut to = self.ty(ret, e)?;
                let me = if *calls == Calls::Edit { Mode::Edit } else { Mode::View };
                let who: Vec<_> = std::iter::once((Some("self"), me)).chain(names.iter().zip(params).map(|(n, p)| (n.as_ref().map(|n| n.name.as_str()), p.0))).collect();
                let flow = self.flow(origins, &who, self.gives_future(to), e.module)?;
                if flow.from.is_some() { to = self.holding(to); }
                RBound::Call { mask: crate::own::mask(with.as_ref()), rest: Rest::of(with.as_ref()), calls: *calls, params: ps, ret: to, flow }
            }
            Bound::Trait(t) => {
                let (id, args, eqs) = self.trait_ref(t, e)?;
                match self.lang.caps.iter().find(|c| c.0 == id) { Some(c) => RBound::Cap(c.1), None => RBound::Trait(id, args, eqs) }
            }
        })
    }
    pub fn subst_bound(&mut self, b: &RBound, o: u32, args: &[Option<T>]) -> RBound {
        b.map(&mut |t| Some(self.subst(t, o, args).unwrap_or(t))).unwrap()
    }

    // ---- Nombres ----

    fn resolve_uses(&mut self) -> R<()> {
        let mut pending: Vec<(usize, Vis, UseItem)> = vec![];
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
                        if let Some(x) = self.modules[m].items.get(&u.alias.name) {
                            let same = x.0 == it;
                            return Err(self.diag(m, u.alias.span, "NX-E1309", format!("`{}` ya {}", u.alias.name, if same { "está importado" } else { "nombra otra cosa en este módulo" })).help(if same { "quita la línea repetida" } else { "dale otro nombre: `use ruta.Nombre as OtroNombre;`" }));
                        }
                        self.check_reexport(m, p, &u.path, it)?;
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

    /// Un `pub use` no enseña más de lo que ya enseña el original, ni saca nada de un `pub(package) mod`.
    fn check_reexport(&self, m: usize, p: Vis, path: &[Ident], it: Item) -> R<()> {
        let n = path.last().unwrap();
        let fail = |text: String, help: &str| Err(self.diag(m, n.span, "NX-E1308", text).help(help));
        match self.level(m, path) {
            old if p > old => match (old, p) {
                (Vis::Package, _) => return fail(format!("`{}` solo se ve en este paquete: `pub use` no puede hacerlo público", n.name), "usa `pub(package) use`, o declara el original con `pub`"),
                (_, Vis::Package) => return fail(format!("`{}` es privado: `pub(package) use` no puede abrirlo a todo el paquete", n.name), "declara el original con `pub(package)`"),
                _ => return fail(format!("`{}` es privado: `pub use` no puede hacerlo público", n.name), "declara el original con `pub`"),
            },
            _ if !p.all() => return Ok(()),
            _ => {}
        }
        if let Some(k) = self.home(it).and_then(|h| self.fence(h)) {
            return fail(format!("`{}` está en `{}`, que solo se ve en este paquete: `pub use` no puede sacarlo de ahí", n.name, self.called(m, k)), "para publicarlo, ponlo en un módulo declarado con `mod`, sin `pub(package)`, y publícalo desde fuera de él con `pub use`");
        }
        Ok(())
    }
    /// Quién ve lo que nombra la ruta, sin contar los módulos por los que pasa.
    fn level(&self, m: usize, path: &[Ident]) -> Vis {
        let (n, before) = path.split_last().unwrap();
        if before.is_empty() { return self.lookup(m, &n.name).map_or(Vis::All, |x| x.1); }
        if before.len() == 1 && before[0].name == "std" { return Vis::All; }
        match self.resolve_path(m, before) { Ok(Item::Module(k)) => self.item(k, &n.name).map_or(Vis::All, |x| x.1), _ => Vis::All }
    }
    /// El módulo que lo declara.
    fn home(&self, it: Item) -> Option<usize> {
        match it {
            Item::Module(k) => self.modules[k].parent,
            Item::Fn(f) => Some(self.fns[f].module),
            Item::Adt(a) | Item::Variant(a, _) => Some(self.adts[a].module),
            Item::Const(k) => Some(self.consts[k].module),
            Item::Alias(a) => Some(self.aliases[a].1),
            Item::Trait(t) => Some(self.traits[t].module),
        }
    }
    /// Cómo se declaró ese módulo; una raíz no se declara en ninguna parte.
    fn declared(&self, k: usize) -> Vis {
        let own = |p: usize| self.modules[p].items.get(self.modules[k].name.rsplit('.').next().unwrap()).map_or(Vis::All, |x| x.1);
        if self.modules[k].cell { Vis::All } else { self.modules[k].parent.map_or(Vis::All, own) }
    }
    /// El `pub(package) mod` más de fuera que contiene ese módulo, o que es él.
    fn fence(&self, m: usize) -> Option<usize> { self.chain(m).filter(|k| self.declared(*k) == Vis::Package).last() }
    fn chain(&self, m: usize) -> impl Iterator<Item = usize> { std::iter::successors(Some(m), |k| self.modules[*k].parent.filter(|_| !self.modules[*k].cell)) }

    /// Lo que se puede nombrar desde otro paquete: por alguna ruta donde todo es público, contando los `pub use`.
    fn reachable(&self) -> HashSet<Item> {
        let mut todo: Vec<usize> = (0..self.modules.len()).filter(|k| self.modules[*k].parent.is_none() || self.modules[*k].cell).collect();
        let mut out = HashSet::new();
        while let Some(m) = todo.pop() {
            for (it, public) in self.modules[m].items.values() {
                if public.all() && out.insert(*it) && let Item::Module(k) = it { todo.push(*k); }
            }
        }
        out
    }
    /// Algo que se ve no puede nombrar algo que se ve menos.
    fn check_exported(&self, x: &Seen, t: &Type) -> R<()> {
        let TypeKind::Path(p, args) = &t.kind else {
            if let TypeKind::Named(_, v) | TypeKind::Work(v, _) = &t.kind { return self.check_exported(x, v); }
            if let TypeKind::Dyn(bs) = &t.kind { return self.check_bounds(x, bs); }
            return Ok(());
        };
        // Un parámetro de tipo tapa a un tipo del mismo nombre.
        if p.len() == 1 && x.own.contains(&p[0].name) { return Ok(()); }
        self.check_named(x, p)?;
        args.iter().try_for_each(|a| self.check_exported(x, a))
    }
    fn check_named(&self, x: &Seen, p: &[Ident]) -> R<()> {
        let Some(it) = self.known(x.module, p) else { return Ok(()) };
        let n = p.last().unwrap();
        let level = match it {
            Item::Adt(a) => self.adts[a].decl.public,
            Item::Trait(t) => self.traits[t].public,
            // Otro nombre de un tipo: si no se ve, cuenta el tipo, que es lo que verá quien lo use.
            Item::Alias(a) => {
                let (t, home, _) = &self.aliases[a];
                if self.level(x.module, p) >= x.public && (!x.out || self.reach.contains(&it)) { return Ok(()); }
                let inner = Seen { module: *home, own: vec![], public: x.public, out: x.out };
                return self.check_exported(&inner, t).map_err(|e| { let mut e = e; (e.file, e.start, e.end) = (self.modules[x.module].file, n.span.start, n.span.end); e });
            }
            _ => return Ok(()),
        };
        let fail = |text: String, help: String| Err(self.diag(x.module, n.span, "NX-E1310", text).help(help));
        let n = &n.name;
        if level < x.public {
            return match (level, x.public) {
                (Vis::Package, _) => fail(format!("`{n}` solo se ve en este paquete y esta declaración es pública"), format!("declara `{n}` con `pub`, o esta con `pub(package)`")),
                (_, Vis::Package) => fail(format!("`{n}` es privado y esta declaración se ve en todo el paquete"), format!("declara `{n}` con `pub(package)`, o quítalo de aquí")),
                _ => fail(format!("`{n}` es privado y esta declaración es pública"), format!("declara `{n}` con `pub`, o quita el `pub` de aquí")),
            };
        }
        if !x.out || self.reach.contains(&it) { return Ok(()); }
        // El módulo que lo tapa.
        let home = self.home(it).unwrap();
        let Some(k) = self.fence(home).or_else(|| self.chain(home).find(|k| !self.declared(*k).all())) else { return Ok(()) };
        let at = self.called(x.module, k);
        if self.declared(k) == Vis::Package { return fail(format!("`{n}` está en `{at}`, que solo se ve en este paquete, y esta declaración es pública"), "usa un tipo público, o declara esta con `pub(package)`".into()); }
        fail(format!("`{n}` está en `{at}`, que es privado: fuera del paquete nadie puede nombrarlo, y esta declaración es pública"), format!("publícalo con `pub use {}.{};`, o declara el módulo con `pub`", self.called(x.module, home), self.called_item(home, it)))
    }
    /// Un requisito es parte de lo que lo pide.
    fn check_bounds(&self, x: &Seen, bs: &[Bound]) -> R<()> {
        for b in bs {
            match b {
                Bound::Trait(t) => self.check_exported(x, t)?,
                Bound::Call { params, ret, .. } => params.iter().map(|p| &p.1).chain([ret]).try_for_each(|t| self.check_exported(x, t))?,
            }
        }
        Ok(())
    }
    fn called_item(&self, m: usize, it: Item) -> String { self.modules[m].items.iter().filter(|x| x.1.0 == it).map(|x| x.0.clone()).min().unwrap_or_default() }
    /// Quién ve el tipo que nombra `t`, y si se alcanza desde otro paquete.
    fn shown(&self, m: usize, t: &Type) -> (Vis, bool) {
        if let TypeKind::Work(t, _) = &t.kind { return self.shown(m, t); }
        let TypeKind::Path(p, args) = &t.kind else { return (Vis::All, true) };
        let own = match self.known(m, p) { Some(it @ Item::Adt(a)) => (self.adts[a].decl.public, self.reach.contains(&it)), Some(it @ Item::Trait(t)) => (self.traits[t].public, self.reach.contains(&it)), _ => (Vis::All, true) };
        args.iter().map(|a| self.shown(m, a)).fold(own, |a, b| (a.0.min(b.0), a.1 && b.1))
    }
    fn check_public(&self, m: usize, d: &Decl) -> R<()> {
        // Dentro de un `pub(package) mod`, `pub` no pasa del paquete.
        let cap = if self.fence(m).is_some() { Vis::Package } else { Vis::All };
        // Un módulo que no se alcanza no enseña lo que añade a los tipos de otro.
        let open = self.modules[m].parent.is_none() || self.modules[m].cell || self.reach.contains(&Item::Module(m));
        let seen = |public: Vis, out: bool, own: &[String]| Seen { module: m, public: public.min(cap), out: out && public.all(), own: own.to_vec() };
        let reached = |n: &Ident| self.modules[m].items.get(&n.name).is_some_and(|x| self.reach.contains(&x.0));
        let names = |gs: &'_ [Generic]| gs.iter().map(|g| g.name.name.clone()).collect::<Vec<_>>();
        let sig = |f: &FnDecl, public: Vis, out: bool, more: &[String]| {
            if !public.shared() { return Ok(()); }
            let mut own = names(&f.generics);
            own.extend_from_slice(more);
            let x = seen(public, out, &own);
            f.params.iter().filter_map(|p| p.ty.as_ref()).chain(&f.ret).try_for_each(|t| self.check_exported(&x, t))?;
            f.generics.iter().chain(&f.wheres).try_for_each(|g| self.check_bounds(&x, &g.bounds))
        };
        match d {
            Decl::Fn(f) => sig(f, f.public, reached(&f.name), &[]),
            // Lo que un `impl` elige para un trait que se ve, se ve igual.
            Decl::Impl { generics, tr, ty, assoc, .. } => {
                let ((a, b), (c, d)) = (self.shown(m, ty), self.shown(m, &Type { kind: match &tr.kind { TypeKind::Path(p, _) => TypeKind::Path(p.clone(), vec![]), k => k.clone() }, span: tr.span }));
                let public = a.min(c);
                if !public.shared() { return Ok(()); }
                let own = names(generics);
                let x = seen(public, b && d, &own);
                if let TypeKind::Path(_, args) = &tr.kind { args.iter().try_for_each(|a| self.check_exported(&x, a))?; }
                assoc.iter().filter_map(|a| a.ty.as_ref()).try_for_each(|t| self.check_exported(&x, t))
            }
            Decl::Adt(a) if a.public.shared() => {
                let own = names(&a.generics);
                let out = reached(&a.name);
                let whole = seen(a.public, out, &own);
                a.generics.iter().try_for_each(|g| self.check_bounds(&whole, &g.bounds))?;
                match &a.body {
                    AdtBody::Struct(fs) => fs.iter().filter(|f| f.public.shared()).try_for_each(|f| self.check_exported(&seen(a.public.min(f.public), out, &own), &f.ty)),
                    AdtBody::Enum(vs) => vs.iter().flat_map(|v| &v.payload).try_for_each(|t| self.check_exported(&whole, t)),
                    AdtBody::Handle(_) => Ok(()),
                }
            }
            Decl::Const { name, public, ty, .. } | Decl::Alias { name, public, ty } if public.shared() => self.check_exported(&seen(*public, reached(name), &[]), ty),
            Decl::Trait { name, public, generics, methods, assoc } if public.shared() => {
                let own = names(generics);
                let x = seen(*public, reached(name), &own);
                generics.iter().map(|g| &g.bounds).chain(assoc.iter().map(|a| &a.bounds)).try_for_each(|b| self.check_bounds(&x, b))?;
                methods.iter().try_for_each(|f| sig(f, *public, reached(name), &own))
            }
            Decl::Extend { ty, methods } => {
                let (public, out) = match &ty.kind { TypeKind::Path(p, _) => self.shown(m, &Type { kind: TypeKind::Path(p.clone(), vec![]), span: ty.span }), _ => (Vis::All, true) };
                let mine = matches!(&ty.kind, TypeKind::Path(p, _) if matches!(self.known(m, p), Some(Item::Adt(a)) if self.adts[a].module == m));
                let own: Vec<String> = match &ty.kind { TypeKind::Path(_, args) => args.iter().filter_map(|a| if let TypeKind::Path(p, _) = &a.kind && p.len() == 1 && self.known(m, p).is_none() { Some(p[0].name.clone()) } else { None }).collect(), _ => vec![] };
                methods.iter().try_for_each(|f| sig(f, public.min(f.public), out && (mine || open), &own))
            }
            _ => Ok(()),
        }
    }

    /// El módulo y, en la consola, las entradas anteriores: de la más nueva a la más vieja.
    fn scopes(&self, m: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(m), |k| self.modules[*k].parent.filter(|_| self.modules[*k].cell))
    }
    /// Lo que `m` llama `n`, sin contar lo que todo programa ve.
    pub fn item(&self, m: usize, n: &str) -> Option<(Item, Vis)> { self.scopes(m).find_map(|k| self.modules[k].items.get(n).copied()) }
    /// Todas las entradas de la consola son un mismo módulo repartido en el tiempo.
    fn same_module(&self, a: usize, b: usize) -> bool { a == b || self.modules[a].cell && self.modules[b].cell }
    /// ¿Se escribió `k` después que `m`? Entonces `m` sigue como estaba y no lo ve.
    fn later(&self, m: usize, k: usize) -> bool {
        let cell = |x: usize| std::iter::successors(Some(x), |x| self.modules[*x].parent).find(|x| self.modules[*x].cell);
        matches!((cell(m), cell(k)), (Some(m), Some(k)) if k > m)
    }
    pub fn lookup(&self, m: usize, n: &str) -> Option<(Item, Vis)> {
        // Lo privado del preámbulo es de la biblioteca.
        self.item(m, n).or_else(|| self.modules[PRELUDE].items.get(n).copied().filter(|x| x.1.all() || self.package(m) == PRELUDE))
    }
    fn inside(&self, mut m: usize, outer: usize) -> bool {
        loop {
            if m == outer { return true; }
            match self.modules[m].parent { Some(p) => m = p, None => return false }
        }
    }
    /// ¿Puede el código de `from` ver los campos privados de un tipo de `m`?
    pub fn sees(&self, from: usize, m: usize) -> bool { self.inside(from, m) }
    /// ¿Ve `from` algo del módulo `m` que lleva `public`?
    pub fn open_to(&self, public: Vis, from: usize, m: usize) -> bool { public.all() || public == Vis::Package && self.package(from) == self.package(m) || self.inside(from, m) }

    pub fn head(&self, m: usize, n: &str) -> Option<Item> {
        match n {
            "self" => Some(Item::Module(m)),
            "super" => self.modules[m].parent.map(Item::Module),
            "package" => Some(Item::Module(self.top(m))),
            _ => self.lookup(m, n).map(|x| x.0).or_else(|| self.dependency(m, n).map(Item::Module)),
        }
    }
    /// La raíz del módulo: la de su paquete, o su entrada en la consola.
    fn top(&self, mut m: usize) -> usize {
        while let Some(p) = self.modules[m].parent.filter(|_| !self.modules[m].cell) { m = p; }
        m
    }
    /// Cómo se nombra el módulo `k` desde `m`.
    pub fn called(&self, m: usize, k: usize) -> String {
        let (from, to) = (self.top(m), self.top(k));
        let name = &self.modules[k].name;
        if self.modules[to].cell { return name.clone(); }
        let first = if from == to { "package" } else { match self.modules[from].deps.iter().find(|d| d.1 == to) { Some(d) => &d.0, None => return name.clone() } };
        format!("{first}{}", &name[self.modules[to].name.len()..])
    }
    /// `archivo:línea`.
    pub fn place(&self, m: usize, s: Span) -> String {
        let (name, text) = &self.files[self.modules[m].file as usize];
        format!("{name}:{}", crate::diag::position(text, s.start).0)
    }
    /// La dependencia que el paquete de `m` llama `n`.
    fn dependency(&self, m: usize, n: &str) -> Option<usize> { self.modules[self.top(m)].deps.iter().find(|d| d.0 == n).map(|d| d.1) }
    /// Un paso de ruta: `item.n`.
    pub fn step(&self, from: usize, it: Item, n: &Ident) -> R<Option<Item>> {
        Ok(match it {
            Item::Module(k) => match self.item(k, &n.name) {
                Some((i, public)) => {
                    if !self.open_to(public, from, k) {
                        let mine = self.package(k) == self.package(from);
                        let text = if public == Vis::Package { format!("`{}` solo se ve dentro de su paquete, `{}`", n.name, self.called(from, self.top(k))) } else { format!("`{}` es privado de `{}`", n.name, self.called(from, k)) };
                        return Err(self.diag(from, n.span, "NX-E1308", text).help(if mine { "decláralo con `pub(package)`, o con `pub` si es también para otros paquetes" } else { "es de otro paquete: usa lo que publica, que está en `nexo doc`" }));
                    }
                    Some(i)
                }
                None => {
                    let d = self.diag(from, n.span, "NX-E0101", format!("`{}` no tiene `{}`", self.called(from, k), n.name));
                    if let Some((_, Vis::All)) = self.modules[PRELUDE].items.get(&n.name) { return Err(d.help(format!("`{}` está siempre a mano: no hace falta `use`", n.name))); }
                    if self.modules[k].name.starts_with("std.") && let Some(h) = crate::migrate::renamed(&n.name, false) { return Err(d.help(h)); }
                    let mut has: Vec<_> = self.modules[k].items.iter().filter(|(_, (_, public))| self.open_to(*public, from, k)).map(|(n, _)| n.clone()).collect();
                    has.sort();
                    return Err(crate::diag::offer(d, &n.name, &has));
                }
            },
            Item::Adt(a) => match &self.adts[a].decl.body {
                AdtBody::Enum(vs) => vs.iter().position(|v| v.name.name == n.name).map(|i| Item::Variant(a, i)),
                AdtBody::Struct(_) | AdtBody::Handle(_) => None,
            },
            _ => None,
        })
    }
    /// Lo que nombra `p`, si es algo declarado: un tipo del lenguaje o un genérico no lo es, y pensar la ayuda de ese error, que
    /// aquí nadie lee, era casi la mitad de lo que se tarda en empezar.
    fn known(&self, m: usize, p: &[Ident]) -> Option<Item> {
        if p[0].name != "std" && self.head(m, &p[0].name).is_none() { return None; }
        self.follow(m, p, false).ok()
    }
    pub fn resolve_path(&self, m: usize, p: &[Ident]) -> R<Item> { self.follow(m, p, true) }
    /// `tell`: apuntar qué nombra cada parte. No, si solo se pregunta: un `List` puede ser el del lenguaje aunque el módulo tenga una función que se llame así.
    fn follow(&self, m: usize, p: &[Ident], tell: bool) -> R<Item> {
        let mut start = 1;
        let mut it = if p[0].name == "std" && self.lookup(m, "std").is_none() && p.len() > 1 {
            start = 2;
            match self.std_module(&p[1].name) { Some(k) => Item::Module(k), None => return Err(self.diag(m, p[1].span, "NX-E0101", format!("importa antes `std.{}`", p[1].name))) }
        } else {
            match self.head(m, &p[0].name) {
                Some(i) => i,
                None => {
                    let e = self.unknown(m, &p[0]);
                    let module = p.len() > 1 && e.help.is_none() && p[0].name.starts_with(|c: char| c.is_ascii_lowercase());
                    return Err(if module { e.help(format!("un archivo tuyo se declara con `mod {};`, y otro proyecto, en las dependencias de `nexo.toml`", p[0].name)) } else { e });
                }
            }
        };
        if tell { self.note(self.modules[m].file, p[start - 1].span, Named::Item(it)); }
        for n in &p[start..] {
            it = match self.step(m, it, n)? { Some(i) => { if tell { self.note(self.modules[m].file, n.span, Named::Item(i)); } i } None => return Err(self.diag(m, n.span, "NX-E0101", format!("no existe `{}` ahí", n.name))) };
        }
        Ok(it)
    }
    /// Lo que `from` llama `n`, cuando está escrito en `m`.
    fn named_in(&mut self, from: usize, n: &Ident, m: usize) -> R<Item> {
        let notes = self.notes.take();
        let it = self.resolve_path(from, std::slice::from_ref(n));
        self.notes = notes;
        let it = it.map_err(|mut e| { e.file = self.modules[m].file; e })?;
        self.note(self.modules[m].file, n.span, Named::Item(it));
        Ok(it)
    }
    /// Las funciones que se llaman por el nombre del tipo, `Tipo.Nuevo()`, para nombrarlas en un error.
    pub fn statics_of(&self, m: usize, a: usize) -> Vec<String> {
        let mut out: Vec<String> = self.methods.iter().filter(|x| x.tr.is_none() && matches!(self.types.get(x.ty), Ty::Adt(b, _) if *b == a)).flat_map(|x| x.fns.keys().cloned())
            .filter(|n| self.static_method(m, a, n).is_some_and(|f| self.open_to(self.fns[f.0].decl.public, m, self.adts[a].module))).collect();
        out.sort();
        out.dedup();
        out
    }
    /// Los métodos de `t` que se pueden llamar desde `m`, para nombrarlos en un error.
    pub fn methods_of(&mut self, m: usize, t: T) -> Vec<String> {
        let mut out = vec![];
        for i in 0..self.methods.len() {
            let k = self.methods[i].module;
            if self.methods[i].tr.is_some() || self.later(m, k) || !self.inherent(i) && !self.same_module(k, m) && !self.active[m].iter().any(|(x, h)| *x == k && self.same_head(*h, self.methods[i].ty)) { continue; }
            for (n, f) in self.methods[i].fns.clone() {
                if self.open_to(self.fns[f].decl.public, m, k) && self.fns[f].decl.params.first().is_some_and(|p| p.name.name == "self") && self.method_in(i, t, &n).is_some() { out.push(n); }
            }
        }
        for tr in 0..self.traits.len() {
            let own = self.package(self.traits[tr].module) != PRELUDE || matches!(self.types.get(t), Ty::Param(..) | Ty::Assoc { .. });
            if own && tr != self.lang.resource && self.open_to(self.traits[tr].public, m, self.traits[tr].module) && !self.trait_args(t, tr).is_empty() { out.extend(self.traits[tr].methods.keys().cloned()); }
        }
        out.sort();
        out.dedup();
        out
    }
    pub fn unknown(&self, m: usize, n: &Ident) -> Box<Diag> {
        let d = self.diag(m, n.span, "NX-E0101", format!("no existe `{}`", n.name));
        // Un paquete que está en el programa pero que este no ha pedido, o él mismo.
        if let Some(own) = self.modules[self.top(m)].home.clone() {
            if own.name == n.name { return d.help(format!("`{}` es este paquete: dentro de él se escribe `package`", n.name)); }
            if let Some((p, r)) = self.packages.iter().find(|p| p.0.name == n.name) {
                if let Some(a) = self.modules[self.top(m)].deps.iter().find(|a| a.1 == *r) { return d.help(format!("en este proyecto se llama `{}`", a.0)); }
                return Diag::new(d.file, d.start, d.end, "NX-E1311", format!("`{}` no está entre las dependencias de `{}`", p.name, own.name)).help(format!("añade a `[dependencies]` de {}: `{}`", own.dir.join(package::MANIFEST).display(), Graph::line(&own, p))); }
        }
        if let Some(h) = crate::migrate::renamed(&n.name, false) { return d.help(h); }
        if n.name == "super" { return d.help("este archivo se está abriendo como el principal, y encima no tiene ninguno: dale a `nexo` el programa que lo carga con `mod`"); }
        if crate::stdlib::MODULES.iter().any(|x| x.0 == n.name && !crate::stdlib::hidden(x.0)) { return d.help(format!("falta `use std.{}` al principio del archivo", n.name)); }
        match n.name.as_str() {
            "String" | "I64" => d,
            "print" | "println" => d.help("para escribir: `Print(x)`, o `console.Println(texto)` con `use std.console`"),
            "i64" | "int" | "Int" => d.help("el entero de 64 bits es `I64`"),
            "bool" => d.help("es `Bool`"),
            "str" | "string" => d.help("es `String`"),
            "len" => d.help("es `Len(x)`"),
            "Drop" | "Dispose" | "Closeable" | "Disposable" => d.help("lo que se hace al acabar un valor: `impl Resource for Tipo { fn Close(self: edit) { … } }`"),
            "Display" | "Debug" | "ToString" | "Show" => d.help("para que se imprima: `@derive(Format)` delante del tipo, o `impl Format for Tipo { fn Format(self: view) -> String { … } }`"),
            "Ord" | "PartialOrd" | "Comparable" => d.help("lo que se puede ordenar es `Order`"),
            "Clone" => d.help("no hace falta: los valores se copian solos, y lo que se puede copiar es `Copy`"),
            "List" => d.help("una lista vacía es `[]`, con su tipo: `var xs: List<I64> = [];`; para llenarla, `for _ in 0..<n { edit xs.Push(0); }`"),
            "Span" => d.help("una vista de una parte es `Slice<T>`: `xs: view Slice<T>`"),
            "Vec" | "vec" => d.help("una lista es `List<T>`, y se escribe `[1, 2, 3]`"),
            "HashMap" | "Dict" | "Dictionary" | "BTreeMap" => d.help("es `Map<K, V>`, que se crea con `map.New()` y `use std.map`"),
            "Box" | "Rc" | "Arc" => d.help("no existe: un tipo que se contiene a sí mismo lo hace dentro de una lista, `List<Nodo>`, o con `std.arena`"),
            "float" | "double" | "f64" | "Float" => d.help("es `F64`"),
            "Self" => d.help("`Self` solo existe dentro de un `trait`; en un `impl` o un `extend` escribe el nombre del tipo"),
            "null" | "nil" => d.help("la ausencia de valor es `None`, de tipo `Option<T>`"),
            _ => match self.scopes(m).flat_map(|k| self.modules[k].items.keys()).chain(self.modules[PRELUDE].items.iter().filter(|x| x.1.1.all()).map(|x| x.0)).find(|k| k.eq_ignore_ascii_case(&n.name)) {
                Some(k) => d.help(format!("¿querías decir `{k}`?")),
                None => match self.modules[m].parent.filter(|p| self.modules[*p].items.contains_key(&n.name)) {
                    // Un módulo no ve lo de quien lo carga.
                    Some(_) => d.help(format!("está en el módulo que carga a este: `use super.{};`", n.name)),
                    None if n.name.len() == 1 && n.name.starts_with(|c: char| c.is_ascii_uppercase()) => d.help(format!("si es un parámetro de tipo, decláralo: `fn F<{0}>(…)`, `struct S<{0}>` o `impl<{0}> Trait for S<{0}>`", n.name)),
                    None => match crate::stdlib::publishes(&n.name) {
                        Some(k) => d.help(format!("está en la biblioteca: `{k}.{}`, con `use std.{k}`", n.name)),
                        None => d,
                    },
                },
            },
        }
    }

    // ---- Tipos ----

    pub fn ty(&mut self, t: &Type, e: &TyEnv) -> R<T> {
        let (p, args) = match &t.kind {
            TypeKind::Unit => return Ok(UNIT),
            TypeKind::Path(p, a) => (p, a),
            TypeKind::Int(_) | TypeKind::Bool(_) => return Err(self.diag(e.module, t.span, "NX-E0102", "aquí va un tipo, no un valor")),
            TypeKind::Dyn(bs) => {
                let bs = bs.iter().map(|b| self.bound(b, e)).collect::<R<Vec<_>>>()?;
                self.use_dyn(bs.clone(), e.module, t.span)?;
                return Ok(self.mk_dyn(bs));
            }
            TypeKind::Work(t, w) => {
                let t = self.ty(t, e)?;
                let Ty::Future(x, held, _) = *self.types.get(t) else { return Err(self.diag(e.module, w.span, "NX-E0102", format!("este contrato es el de un trabajo `async`, y esto es `{}`", self.tname(t)))) };
                return Ok(self.types.add(Ty::Future(x, held, Some(Pledge::of(w)))));
            }
            TypeKind::Named(n, _) => return Err(self.diag(e.module, n.span, "NX-E0102", format!("aquí no hay ningún parámetro `{}`", n.name))),
        };
        let none = |s: &Self| if args.is_empty() { Ok(()) } else {
            Err(s.diag(e.module, t.span, "NX-E0102", format!("`{}` lleva 0 argumentos de tipo y hay {}", p.last().unwrap().name, args.len())))
        };
        let n = p[0].name.as_str();
        if let Some((_, x)) = e.names.iter().rev().find(|x| x.0 == n) {
            none(self)?;
            let mut x = *x;
            if let Ty::Param(o, i) = *self.types.get(x) && self.owners[o as usize].kinds[i as usize].is_some() { return Err(self.diag(e.module, t.span, "NX-E0102", format!("`{n}` es un valor constante, no un tipo"))); }
            for a in &p[1..] { x = self.project(x, a, e.module)?; }
            return Ok(x);
        }
        if p.len() == 1 && n == "Array" && args.len() < 2 && !args.iter().any(|a| matches!(a.kind, TypeKind::Named(..))) && matches!(self.lookup(e.module, n), Some((Item::Adt(a), _)) if Some(a) == self.special.array) {
            if args.is_empty() || !self.was_list(e.module, &p[0]) { return Err(self.no_length(e.module, t.span, args)); }
            let x = self.ty(&args[0], e)?;
            return Ok(self.types.add(Ty::List(x)));
        }
        if p.len() == 1 && !matches!(self.item(e.module, n), Some((Item::Adt(_) | Item::Alias(_) | Item::Module(_), _))) {
            if let Some(b) = builtin(n) { none(self)?; return Ok(self.types.add(b)); }
            if n == "List" {
                if args.len() != 1 { return Err(self.diag(e.module, t.span, "NX-E0102", format!("`List` lleva 1 argumento de tipo y hay {}", args.len()))); }
                let x = self.ty(&args[0], e)?;
                return Ok(self.types.add(Ty::List(x)));
            }
            if n == "Future" {
                if args.len() != 1 { return Err(self.diag(e.module, t.span, "NX-E0102", format!("`Future` lleva 1 argumento de tipo, lo que dará, y hay {}", args.len()))); }
                let x = self.ty(&args[0], e)?;
                return Ok(self.types.add(Ty::Future(x, false, None)));
            }
        }
        match self.resolve_path(e.module, p)? {
            Item::Adt(a) => {
                let (v, left) = self.generic_args(self.adts[a].owner, 0, args, e, t.span, &p.last().unwrap().name)?;
                if let Some((n, _)) = left.first() { return Err(self.diag(e.module, n.span, "NX-E0102", format!("`{}` no tiene un parámetro `{}`", p.last().unwrap().name, n.name))); }
                let made = self.types.add(Ty::Adt(a, v));
                if let Some((_, Some(n))) = self.array_of(made) {
                    let at = args.last().map_or(t.span, |x| x.span);
                    if n < 0 { return Err(self.diag(e.module, at, "NX-E0107", format!("un `Array` no puede llevar {n} elementos")).help("`length` es 0 o más")); }
                    if n > i128::from(MAX_WEIGHT) { return Err(self.diag(e.module, at, "NX-E0003", format!("un `Array` de {n} elementos es demasiado grande: van dentro del propio valor, y caben {MAX_WEIGHT}")).help("usa una lista, `List<…>`, que va aparte en memoria")); }
                }
                Ok(made)
            }
            Item::Alias(i) => {
                none(self)?;
                if let Some(t) = self.aliases[i].2 { return Ok(t); }
                if self.alias_stack.contains(&i) { return Err(self.diag(e.module, t.span, "NX-E1323", "este alias se define con él mismo")); }
                self.alias_stack.push(i);
                let (ty, m, _) = self.aliases[i].clone();
                let r = self.ty(&ty, &TyEnv { module: m, names: &[] });
                self.alias_stack.pop();
                self.aliases[i].2 = Some(*r.as_ref().map_err(Clone::clone)?);
                r
            }
            Item::Trait(_) => Err(self.diag(e.module, t.span, "NX-E0102", format!("`{}` es un trait, no un tipo", p.last().unwrap().name)).help(format!("para recibir cualquier tipo que lo cumpla: `fn F<T: {0}>(x: view T)`; para guardar juntos valores de tipos distintos: `dyn {0}`", p.last().unwrap().name))),
            _ => Err(self.diag(e.module, t.span, "NX-E0102", format!("`{}` no es un tipo", p.last().unwrap().name))),
        }
    }
    fn note_assoc(&self, m: usize, n: &Ident, tr: usize, i: usize) { if let Some(x) = &self.notes { x.borrow_mut().assocs.entry((self.modules[m].file, n.span.start)).or_insert((tr, i)); } }
    /// `F.Item`: el tipo asociado de un trait que `F` promete.
    fn project(&mut self, base: T, n: &Ident, m: usize) -> R<T> {
        let mut found = vec![];
        for b in self.bounds_of(base) {
            if let RBound::Trait(tr, args, _) = b && let Some(i) = self.traits[tr].assoc.iter().position(|a| a.0 == n.name) && !found.contains(&(tr, args.clone(), i)) { found.push((tr, args, i)); }
        }
        match found.len() {
            1 => { let (tr, args, i) = found.pop().unwrap(); self.note_assoc(m, n, tr, i); Ok(self.assoc(base, tr, args, i as u32)) }
            0 => Err(self.diag(m, n.span, "NX-E1402", format!("`{}` no tiene un tipo asociado `{}`", self.tname(base), n.name)).help(format!("pide en su cota un trait que lo declare: `{}: Trait`", self.tname(base)))),
            _ => Err(self.diag(m, n.span, "NX-E1314", format!("dos cotas de `{}` tienen un tipo asociado `{}`", self.tname(base), n.name))),
        }
    }

    /// Un tipo no puede contenerse a sí mismo sin una lista por medio.
    fn check_layouts(&mut self) -> R<()> {
        // `true`: ya mirado; `false`: se está mirando, así que volver a él es contenerse.
        fn walk(c: &mut Checker, t: T, state: &mut HashMap<T, bool>) -> R<()> {
            let Ty::Adt(b, args) = c.types.get(t).clone() else { return Ok(()) };
            // Guarda un puntero, como una lista.
            if [c.special.shared, c.special.common].contains(&Some(b)) { return Ok(()); }
            let done = state.get(&t).copied();
            if done == Some(true) { return Ok(()); }
            if done == Some(false) || c.types.too_deep(t) {
                let d = &c.adts[b];
                return Err(c.diag(d.module, d.decl.name.span, "NX-E1323", format!("`{}` se contiene a sí mismo y tendría tamaño infinito", d.decl.name.name)).help("pon la parte recursiva dentro de un `List<…>`, o de un `shared.Shared<…>` si lo van a compartir varias copias"));
            }
            state.insert(t, false);
            for v in 0..c.adts[b].parts.len() { for p in c.parts(b, &args, v) { walk(c, p, state)?; } }
            state.insert(t, true);
            Ok(())
        }
        let mut state = HashMap::new();
        for a in 0..self.adts.len() {
            let own: Vec<T> = self.env_of(self.adts[a].owner).into_iter().map(|x| x.1).collect();
            let t = self.types.add(Ty::Adt(a, own));
            walk(self, t, &mut state)?;
            if self.weight(t) > MAX_WEIGHT {
                let d = &self.adts[a];
                return Err(self.diag(d.module, d.decl.name.span, "NX-E0003", format!("`{}` es demasiado grande: cada valor llevaría dentro más de {MAX_WEIGHT} campos", d.decl.name.name)).help("pon alguna parte dentro de un `List<…>`, que va aparte en memoria"));
            }
        }
        Ok(())
    }

    /// `struct L<T> { x: List<L<L<T>>> }` necesitaría infinitos tipos distintos.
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
                Ty::List(e) => vec![e],
                Ty::Adt(b, args) => (0..self.adts[b].parts.len()).flat_map(|v| self.parts(b, &args, v)).collect(),
                _ => vec![],
            };
            for n in next { if seen.insert(n) { work.push(n); } }
        }
        Ok(())
    }

    /// Tipos de los campos (struct) o de los datos de la variante `v`, ya sustituidos.
    pub fn parts(&mut self, a: usize, args: &[T], v: usize) -> Vec<T> {
        if self.physical && self.special.table.is_some() {
            let t = self.types.add(Ty::Adt(a, args.to_vec()));
            if let Some(tys) = self.columns(t) { return tys.into_iter().map(|t| self.list(t)).collect(); }
        }
        let o = self.adts[a].owner;
        let full: Vec<_> = args.iter().map(|x| Some(*x)).collect();
        self.adts[a].parts[v].clone().into_iter().map(|t| self.subst(t, o, &full).unwrap()).collect()
    }
    /// Cuántas partes sueltas tiene un valor, contando las de sus campos. Lo que va aparte en memoria es una.
    fn weight(&mut self, t: T) -> u32 {
        let Ty::Adt(a, args) = self.types.get(t).clone() else { return 1 };
        if [self.special.shared, self.special.common, self.special.regional, self.special.raw].contains(&Some(a)) || self.types.too_deep(t) { return 1; }
        if let Some(w) = self.weights.get(&t) { return *w; }
        let mut w = 1u32;
        for v in 0..self.adts[a].parts.len() { for p in self.parts(a, &args, v) { w = w.saturating_add(self.weight(p)); } }
        if let Some((_, Some(n))) = self.array_of(t) { w = (w - 1).saturating_mul(u32::try_from(n).unwrap_or(u32::MAX)).max(1); }
        self.weights.insert(t, w);
        w
    }
    /// Un tipo que no se puede usar: crece sin fin, o cada nivel dobla el anterior y no cabría en memoria.
    pub fn oversized(&mut self, t: T) -> bool { self.types.too_deep(t) || self.weight(t) > MAX_WEIGHT }
    pub fn mk_option(&mut self, t: T) -> T { let o = self.option; self.types.add(Ty::Adt(o, vec![t])) }
    pub fn list(&mut self, t: T) -> T { self.types.add(Ty::List(t)) }

    pub fn has_cap(&mut self, t: T, c: Cap) -> bool { self.cap(t, c, &mut HashSet::new()) }
    pub(crate) fn cap(&mut self, t: T, c: Cap, seen: &mut HashSet<T>) -> bool {
        // Un valor así no llega a existir: `local` lo rechaza.
        if self.oversized(t) { return true; }
        match self.types.get(t).clone() {
            Ty::Never | Ty::Unit | Ty::Bool | Ty::Int(_) | Ty::String => true,
            Ty::F32 | Ty::F64 => c != Cap::Eq,
            Ty::List(e) => !seen.insert(t) || self.cap(e, c, seen),
            Ty::Adt(a, args) => {
                if !seen.insert(t) { return true; }
                if let AdtBody::Handle(close) = &self.adts[a].decl.body { return close.is_none() && matches!(c, Cap::Copy | Cap::PartialEq); }
                if c == Cap::Copy && let Some(x) = self.adts[a].storage { return self.storage_copies(a, x, &args, seen); }
                // Copiarlo da otra puerta al mismo valor.
                if c == Cap::Copy && Some(a) == self.special.common { return true; }
                // Dos vistas pueden mirar lo mismo.
                if c == Cap::Copy && self.is_slice(t) { return true; }
                if c == Cap::Copy && (self.closes(t) || [self.special.view, self.special.regional, self.special.raw].contains(&Some(a))) { return false; }
                if c != Cap::Copy && !self.adts[a].derives.contains(&c) { let tr = self.cap_trait(c); return self.conforms(t, tr, &[]).is_some(); }
                (0..self.adts[a].parts.len()).all(|v| self.parts(a, &args, v).into_iter().all(|p| self.cap(p, c, seen)))
            }
            Ty::Closure(i) => c == Cap::Copy && self.closures[i].calls != Calls::Edit && self.closures[i].caps.clone().into_iter().all(|(_, m, t)| m == CapMode::Own && self.cap(t, c, seen)),
            Ty::Gen(..) | Ty::Future(..) | Ty::Held(_) | Ty::Resource(_) | Ty::Region(_) => false,
            Ty::Val(..) => true,
            Ty::Param(..) | Ty::Assoc { .. } | Ty::Dyn(_) => self.bounds_of(t).iter().any(|b| matches!(b, RBound::Cap(x) if *x == c)),
        }
    }
    /// El tipo de dentro que impide la capacidad.
    pub fn lacks(&mut self, t: T, c: Cap) -> T {
        let inner = match self.types.get(t).clone() {
            Ty::List(e) => vec![e],
            Ty::Adt(a, args) if c == Cap::Copy && let Some(x) = self.adts[a].storage => vec![self.of_storage(a, x.element, &args)],
            Ty::Adt(a, args) if self.adts[a].derives.contains(&c) => (0..self.adts[a].parts.len()).flat_map(|v| self.parts(a, &args, v)).collect(),
            _ => vec![],
        };
        match inner.into_iter().find(|p| *p != t && !self.has_cap(*p, c)) { Some(p) => self.lacks(p, c), None => t }
    }
    pub fn copyable(&mut self, t: T) -> bool { self.has_cap(t, Cap::Copy) }
    /// ¿Tiene un valor de este tipo algo prestado?
    pub fn has_refs(&mut self, t: T) -> bool { self.lends(t, false) }

    /// Una región de las que cumplen `which` y de la que cuelga un valor de tipo `t`.
    pub fn region_in(&self, t: T, which: &dyn Fn(u32) -> bool) -> Option<u32> {
        if self.regions.is_empty() { return None; }
        let any = |mut ts: &mut dyn Iterator<Item = T>| Iterator::find_map(&mut ts, |t| self.region_in(t, which));
        match self.types.get(t) {
            Ty::Region(k) => which(*k).then_some(*k),
            Ty::List(e) | Ty::Gen(_, e) | Ty::Future(e, ..) | Ty::Held(e) => self.region_in(*e, which),
            Ty::Adt(_, a) => any(&mut a.iter().copied()),
            Ty::Dyn(b) => any(&mut b.iter().flat_map(RBound::types)),
            Ty::Closure(i) => { let c = &self.closures[*i]; any(&mut c.caps.iter().map(|c| c.2).chain(c.params.iter().map(|p| p.1)).chain([c.ret])) }
            _ => None,
        }
    }
    /// ¿Lleva dentro la closure `c`, o la tiene prestada?
    pub fn carries(&self, t: T, c: usize) -> bool {
        match self.types.get(t) {
            Ty::Closure(i) => *i == c || self.closures[*i].caps.iter().any(|x| self.carries(x.2, c)),
            Ty::List(e) | Ty::Future(e, ..) => self.carries(*e, c),
            Ty::Adt(_, a) => a.iter().any(|x| self.carries(*x, c)),
            _ => false,
        }
    }
    /// El mismo tipo, sin decir de qué región.
    pub fn erased(&mut self, t: T) -> T {
        match self.types.get(t).clone() {
            Ty::Region(_) => self.types.add(Ty::Region(0)),
            Ty::List(e) => { let e = self.erased(e); self.types.add(Ty::List(e)) }
            Ty::Gen(f, e) => { let e = self.erased(e); self.types.add(Ty::Gen(f, e)) }
            Ty::Future(e, _, p) => { let e = self.erased(e); self.types.add(Ty::Future(e, false, p)) }
            Ty::Held(e) => { let e = self.erased(e); self.types.add(Ty::Held(e)) }
            Ty::Adt(a, args) => { let args = args.into_iter().map(|t| self.erased(t)).collect(); self.types.add(Ty::Adt(a, args)) }
            Ty::Dyn(bs) => { let bs = bs.iter().map(|b| b.map(&mut |t| Some(self.erased(t))).unwrap()).collect(); self.mk_dyn(bs) }
            _ => t,
        }
    }
    /// La región solo cuenta al comprobar. Para ejecutar, dos listas de lo mismo son del mismo tipo.
    fn erase_regions(&mut self) {
        if self.regions.is_empty() { return; }
        for k in 0..self.funcs.len() {
            let Some(mut f) = self.funcs[k].take() else { continue };
            for l in &mut f.locals { l.ty = self.erased(l.ty); }
            f.ret = self.erased(f.ret);
            f.generator = f.generator.map(|t| self.erased(t));
            self.funcs[k] = Some(f);
        }
        for k in 0..self.closures.len() {
            let (mut caps, mut params, ret) = (std::mem::take(&mut self.closures[k].caps), std::mem::take(&mut self.closures[k].params), self.closures[k].ret);
            for c in &mut caps { c.2 = self.erased(c.2); }
            for p in &mut params { p.1 = self.erased(p.1); }
            let ret = self.erased(ret);
            let c = &mut self.closures[k];
            (c.caps, c.params, c.ret) = (caps, params, ret);
        }
    }

    pub fn satisfies(&mut self, t: T, b: &RBound) -> bool {
        match b {
            RBound::Cap(c) => self.has_cap(t, *c),
            RBound::Trait(id, args, eqs) => self.conforms(t, *id, args).is_some() && eqs.iter().all(|(i, want)| self.assoc(t, *id, args.clone(), *i) == *want),
            RBound::Call { calls, params, ret, flow, .. } => match self.callable(t) {
                Some((p, r, m)) => p == *params && self.gives(r, *ret) && m <= *calls && self.call_flow(t).excess(flow).is_none(),
                None => false,
            },
        }
    }
    /// Cómo cumple `t` un trait, si lo cumple.
    pub fn conforms(&mut self, t: T, tr: usize, targs: &[T]) -> Option<Conf> {
        for b in self.bounds_of(t) {
            if let RBound::Trait(x, a, _) = b && x == tr && a == targs { return Some(Conf::Bound(a)); }
        }
        if Some(tr) == self.special.region && matches!(self.types.get(t), Ty::Region(_)) { return Some(Conf::Builtin(vec![])); }
        if tr == self.lang.iterator && let Ty::Gen(_, item) = *self.types.get(t) { return Some(Conf::Builtin(vec![item])); }
        if tr == self.lang.suspend { return (!self.has_refs(t)).then(|| Conf::Builtin(vec![])); }
        if self.types.is_num(t) && (tr == self.lang.neg || targs == [t] && self.lang.ops.contains(&tr)) {
            let sign = !matches!(self.types.get(t), Ty::Int(k) if !k.signed());
            if (tr != self.lang.neg || sign) && !(self.types.is_float(t) && tr == self.lang.ops[4]) { return Some(Conf::Builtin(vec![t])); }
        }
        let goal = (t, tr, targs.to_vec());
        if self.goals.contains(&goal) { return None; }
        self.goals.push(goal);
        let r = self.find_impl(t, tr, targs);
        self.goals.pop();
        r.map(|(i, sol)| Conf::Impl(i, sol))
    }
    fn find_impl(&mut self, t: T, tr: usize, targs: &[T]) -> Option<(usize, Vec<T>)> {
        for i in self.blocks(Some(tr), t) {
            let Some((_, a)) = &self.methods[i].tr else { continue };
            let o = self.methods[i].owner;
            let mut sol = vec![None; self.owners[o as usize].names.len()];
            let a = a.clone();
            if self.types.unify(self.methods[i].ty, t, o, &mut sol) && a.iter().zip(targs).all(|(p, q)| self.types.unify(*p, *q, o, &mut sol)) && self.bounds_ok(o, &mut sol) {
                return Some((i, sol.into_iter().map(|x| x.unwrap_or(UNIT)).collect()));
            }
        }
        None
    }
    /// Los argumentos con los que `t` cumple un trait genérico: `Vec2` con `Mul` da `[[F64]]`.
    pub fn trait_args(&mut self, t: T, tr: usize) -> Vec<Vec<T>> {
        let mut out: Vec<Vec<T>> = self.bounds_of(t).into_iter().filter_map(|b| match b { RBound::Trait(x, a, _) if x == tr => Some(a), _ => None }).collect();
        let own = if self.lang.ops.contains(&tr) { vec![t] } else { vec![] };
        if matches!(self.conforms(t, tr, &own), Some(Conf::Builtin(_))) { out.push(own); }
        for i in self.blocks(Some(tr), t) {
            let Some((_, a)) = self.methods[i].tr.clone() else { continue };
            let o = self.methods[i].owner;
            let mut sol = vec![None; self.owners[o as usize].names.len()];
            if !self.types.unify(self.methods[i].ty, t, o, &mut sol) || !self.bounds_ok(o, &mut sol) { continue; }
            if let Some(a) = a.iter().map(|a| self.subst(*a, o, &sol)).collect::<Option<Vec<_>>>() { out.push(a); }
        }
        out
    }
    fn bounds_ok(&mut self, o: u32, sol: &mut [Option<T>]) -> bool {
        self.solve_from_bounds(o, sol);
        let bs = self.owners[o as usize].bounds.clone();
        bs.iter().zip(sol.iter()).all(|(bs, t)| t.is_none() || bs.iter().all(|b| { let b = self.subst_bound(b, o, sol); self.satisfies(t.unwrap(), &b) }))
    }
    /// De un parámetro ya resuelto salen otros: lo que devuelve una función o su tipo asociado.
    pub fn solve_from_bounds(&mut self, o: u32, sol: &mut [Option<T>]) {
        if sol.iter().all(Option::is_some) { return; }
        for i in 0..sol.len() {
            let Some(t) = sol[i] else { continue };
            for b in self.owners[o as usize].bounds[i].clone() {
                match b {
                    RBound::Call { params, ret, .. } => if let Some((ps, r, _)) = self.callable(t) && ps.len() == params.len() {
                        for (a, b) in params.iter().zip(&ps) { self.types.unify(a.1, b.1, o, sol); }
                        self.types.unify(ret, r, o, sol);
                    },
                    RBound::Trait(tr, args, eqs) => {
                        let Some(args) = args.iter().map(|a| self.subst(*a, o, sol)).collect::<Option<Vec<_>>>() else { continue };
                        for (k, e) in eqs {
                            let have = self.assoc(t, tr, args.clone(), k);
                            self.types.unify(e, have, o, sol);
                        }
                    }
                    RBound::Cap(_) => {}
                }
            }
        }
    }
    /// Parámetros, resultado y cómo se llama.
    pub fn callable(&mut self, t: T) -> Option<(Vec<(Mode, T)>, T, Calls)> {
        if let Ty::Closure(i) = self.types.get(t) { let c = &self.closures[*i]; return Some((c.params.clone(), c.ret, c.calls)); }
        self.bounds_of(t).into_iter().find_map(|b| match b { RBound::Call { calls, params, ret, .. } => Some((params, ret, calls)), _ => None })
    }
    /// ¿Vale `r` donde se espera `want`? Un trabajo que no depende de nadie vale por uno que podría. Lo que prometa se mira al final.
    pub fn gives(&self, r: T, want: T) -> bool { r == want || matches!((self.types.get(r), self.types.get(want)), (Ty::Future(a, x, _), Ty::Future(b, y, _)) if a == b && (*y || !*x)) }
    /// De quién son los préstamos que da o se queda llamar a `t`.
    pub fn call_flow(&mut self, t: T) -> Flow {
        if let Ty::Closure(i) = self.types.get(t) { return self.closures[*i].flow.clone(); }
        self.bounds_of(t).into_iter().find_map(|b| match b { RBound::Call { flow, .. } => Some(flow), _ => None }).unwrap_or_default()
    }
    /// Lo que promete la cota de una función recibida de crearla, copiarla y soltarla.
    pub fn call_rest(&mut self, t: T) -> Rest { self.bounds_of(t).into_iter().find_map(|b| match b { RBound::Call { rest, .. } => Some(rest), _ => None }).unwrap_or_default() }
    /// Lo que promete llamar a `t`, si es una función recibida.
    pub fn call_mask(&mut self, t: T) -> Option<u8> { self.bounds_of(t).into_iter().find_map(|b| match b { RBound::Call { mask, .. } => Some(mask), _ => None }) }

    /// Un método de `extend`: `(bloque, función, argumentos genéricos ya fijados)`.
    /// `m`: desde dónde se mira. En la consola gana el último que ya estaba escrito.
    pub fn own_method(&mut self, m: usize, t: T, n: &str) -> Option<(usize, usize, Vec<Option<T>>)> {
        let all: Vec<_> = self.blocks(None, t).into_iter().filter(|i| self.inherent(*i) && !self.later(m, self.methods[*i].module)).collect();
        let found: Vec<_> = all.into_iter().filter_map(|i| self.method_in(i, t, n).map(|(f, s)| (self.methods[i].module, (i, f, s)))).collect();
        newest(found)
    }
    fn shape(&self, t: T) -> Shape {
        match self.types.get(t) { Ty::Param(..) | Ty::Assoc { .. } => Shape::Any, Ty::List(_) => Shape::List, Ty::Dyn(_) => Shape::Dyn, Ty::Adt(a, _) => Shape::Adt(*a), _ => Shape::Only(t) }
    }
    /// Los bloques de un trait, o los `extend`, que pueden valer para `t`. En el orden en que se escribieron.
    fn blocks(&self, tr: Option<usize>, t: T) -> Vec<usize> {
        let Some(all) = self.index.blocks.get(&tr) else { return vec![] };
        let shape = self.shape(t);
        let mut out = all.get(&Shape::Any).cloned().unwrap_or_default();
        if shape != Shape::Any && let Some(more) = all.get(&shape) { out.extend(more); out.sort_unstable(); }
        out
    }
    /// Los que pueden chocar con otro bloque para `t`.
    fn rivals(&self, tr: Option<usize>, t: T) -> Vec<usize> {
        if self.shape(t) != Shape::Any { return self.blocks(tr, t); }
        let mut out: Vec<_> = self.index.blocks.get(&tr).into_iter().flat_map(HashMap::values).flatten().copied().collect();
        out.sort_unstable();
        out
    }
    /// El trait que declara esta función.
    pub fn trait_of(&self, f: usize) -> Option<usize> { self.index.trait_of.get(&f).copied() }
    /// El `extend` o `impl` en que está escrita.
    pub fn block_of(&self, f: usize) -> Option<usize> { self.index.block_of.get(&f).copied() }
    /// ¿Está el `extend` junto a su tipo? Entonces vale en todas partes.
    fn inherent(&self, i: usize) -> bool {
        let m = &self.methods[i];
        m.tr.is_none() && self.same_module(m.module, match self.types.get(m.ty) { Ty::Adt(a, _) => self.adts[*a].module, _ => PRELUDE })
    }
    /// Extensiones de otros módulos con ese método: las que `m` ve, y las que no.
    #[allow(clippy::type_complexity)]
    pub fn extensions(&mut self, m: usize, t: T, n: &str) -> (Vec<(usize, usize, Vec<Option<T>>)>, Vec<usize>) {
        let (mut on, mut off) = (vec![], vec![]);
        for i in self.blocks(None, t) {
            if self.inherent(i) || self.later(m, self.methods[i].module) { continue; }
            let Some((f, s)) = self.method_in(i, t, n) else { continue };
            let from = self.methods[i].module;
            // En la consola, escribir otra vez el mismo método lo sustituye.
            if self.modules[from].cell && self.modules[m].cell { on.retain(|x: &(usize, _, _)| !self.modules[self.methods[x.0].module].cell); }
            if self.same_module(from, m) || self.scopes(m).flat_map(|k| &self.active[k]).any(|(k, x)| *k == from && self.same_head(*x, self.methods[i].ty)) { on.push((i, f, s)); } else { off.push(i); }
        }
        (on, off)
    }
    /// En la consola, un trait que otro posterior con su nombre ha tapado.
    fn hidden(&self, m: usize, tr: usize) -> bool {
        let t = &self.traits[tr];
        self.modules[t.module].cell && self.modules[m].cell && matches!(self.item(m, &t.name), Some((Item::Trait(x), _)) if x > tr)
    }
    fn same_head(&self, a: T, b: T) -> bool {
        match (self.types.get(a), self.types.get(b)) { (Ty::Adt(x, _), Ty::Adt(y, _)) => x == y, (Ty::List(_), Ty::List(_)) => true, _ => a == b }
    }
    pub fn method_in(&mut self, i: usize, t: T, n: &str) -> Option<(usize, Vec<Option<T>>)> {
        let f = self.methods[i].fns.get(n).copied()?;
        if self.methods[i].tr.is_some() { return None; }
        let o = self.methods[i].owner;
        let mut sol = vec![None; self.owners[o as usize].names.len()];
        self.types.unify(self.methods[i].ty, t, o, &mut sol).then(|| (f, self.pad(f, sol)))
    }
    /// Los traits que dan a `t` un método `n`.
    /// `m`: desde dónde se mira; un trait privado de otro módulo no cuenta.
    pub fn trait_methods(&mut self, m: usize, t: T, n: &str) -> Vec<usize> {
        let bs = self.bounds_of(t);
        let from: Vec<usize> = bs.iter().filter_map(|b| match b { RBound::Trait(tr, ..) if self.traits[*tr].methods.contains_key(n) => Some(*tr), _ => None }).collect();
        if !from.is_empty() { return from; }
        self.index.named.get(n).cloned().unwrap_or_default().into_iter().filter(|tr| !self.later(m, self.traits[*tr].module) && !self.hidden(m, *tr) && self.open_to(self.traits[*tr].public, m, self.traits[*tr].module)).collect::<Vec<_>>().into_iter().filter(|tr| !self.trait_args(t, *tr).is_empty()).collect()
    }
    /// La función que da `tr` para `t`: la de su `impl` o la del propio trait.
    pub fn trait_fn(&mut self, t: T, tr: usize, targs: &[T], n: &str) -> Option<(usize, Vec<Option<T>>)> {
        let tf = self.traits[tr].methods.get(n).copied()?;
        if let Conf::Impl(i, sol) = self.conforms(t, tr, targs)? && let Some(f) = self.methods[i].fns.get(n).copied() { return Some((f, self.pad(f, sol.into_iter().map(Some).collect()))); }
        Some((tf, self.pad(tf, std::iter::once(t).chain(targs.iter().copied()).map(Some).collect())))
    }
    fn pad(&self, f: usize, mut sol: Vec<Option<T>>) -> Vec<Option<T>> {
        sol.resize(self.owners[self.fns[f].owner as usize].names.len(), None);
        sol
    }

    /// Función sin `self` declarada en un `extend` del tipo `a`: `Tipo.Crear()`.
    /// El tipo propio, dentro de `t`, al que le falta un trait de los que escribe `@derive`.
    pub fn derivable(&mut self, t: T, tr: usize) -> Option<String> {
        if !crate::derive::HERE.contains(&self.traits[tr].name.as_str()) || self.modules[self.traits[tr].module].name != "std.json" { return None; }
        match self.types.get(t).clone() {
            Ty::Adt(a, args) => {
                let d = &self.adts[a];
                let (name, own) = (d.decl.name.name.clone(), !matches!(d.decl.body, AdtBody::Handle(_)) && d.module != PRELUDE && !self.modules[d.module].name.starts_with("std."));
                if own && self.trait_args(t, tr).is_empty() { return Some(name); }
                args.iter().find_map(|x| self.derivable(*x, tr))
            }
            Ty::List(x) => self.derivable(x, tr),
            _ => None,
        }
    }
    /// El tipo de `at` es el de un campo que `@derive` no sabe pasar a JSON: ¿se podría dejar fuera?
    pub fn skippable(&self, file: u32, at: Span, t: T, tr: usize) -> Option<String> {
        if !crate::derive::HERE.contains(&self.traits[tr].name.as_str()) || self.modules[self.traits[tr].module].name != "std.json" { return None; }
        let (a, _) = self.adts.iter().filter(|a| self.modules[a.module].file == file).find_map(|a| match &a.decl.body { AdtBody::Struct(fs) => Some((a, fs.iter().find(|f| f.ty.span == at)?)), _ => None })?;
        let option = matches!(self.types.get(t), Ty::Adt(o, _) if *o == self.option);
        Some(if a.decl.decoded && !option { format!("`@json(skip)` encima del campo lo deja fuera, si es un `Option<{}>`", self.tname(t)) } else { "`@json(skip)` encima del campo lo deja fuera".into() })
    }
    /// Las funciones que crean un `a` y se ven desde `m`: `Tipo.New(…)`, o `modulo.New(…)` si están sueltas.
    pub fn makers(&self, m: usize, a: usize) -> Vec<String> {
        let mut out: Vec<String> = self.methods.iter().filter(|x| x.tr.is_none() && !self.later(m, x.module) && matches!(self.types.get(x.ty), Ty::Adt(b, _) if *b == a)).flat_map(|x| x.fns.iter().map(move |f| (x.module, f)))
            .filter(|(k, (_, f))| { let f = &self.fns[**f]; self.open_to(f.decl.public, m, *k) && matches!(self.types.get(f.sig.ret), Ty::Adt(b, _) if *b == a) && f.decl.params.first().is_none_or(|p| p.name.name != "self") })
            .map(|(_, (n, f))| format!("`{}.{n}({})`", self.adts[a].decl.name.name, self.fns[*f].decl.params.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>().join(", "))).collect();
        let home = self.adts[a].module;
        out.extend(self.modules[home].items.iter().filter_map(|(n, (i, _))| match i {
            Item::Fn(f) if self.fns[*f].module == home && self.open_to(self.fns[*f].decl.public, m, home) && matches!(self.types.get(self.fns[*f].sig.ret), Ty::Adt(b, _) if *b == a) =>
                Some(format!("`{}({})`", if home == m { n.clone() } else { format!("{}.{n}", self.called(m, home)) }, self.fns[*f].decl.params.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>().join(", "))),
            _ => None,
        }));
        out.sort();
        out.dedup();
        out
    }
    pub fn static_method(&self, from: usize, a: usize, n: &str) -> Option<(usize, u32, T)> {
        newest(self.methods.iter().filter(|m| !self.later(from, m.module)).filter_map(|m| match self.types.get(m.ty) {
            Ty::Adt(b, _) if *b == a => m.fns.get(n).filter(|f| self.fns[**f].decl.params.first().is_none_or(|p| p.name.name != "self")).map(|f| (m.module, (*f, m.owner, m.ty))),
            _ => None,
        }))
    }

    pub fn instance(&mut self, f: usize, mut args: Vec<T>) -> F {
        // Una función vale para todas las regiones. Una closure, en cambio, dice de cuál es.
        if !self.regions.is_empty() && args.iter().all(|t| !matches!(self.types.get(*t), Ty::Closure(_)) || self.region_in(*t, &|_| true).is_none()) {
            for t in &mut args { *t = self.erased(*t); }
        }
        if let Some(i) = self.instances.get(&(f, args.clone())) { return *i; }
        let id = self.funcs.len() as F;
        self.funcs.push(None);
        self.instances.insert((f, args.clone()), id);
        if let Some(l) = &mut self.fresh { l.push((f, args.clone())); }
        self.queue.push_back((f, args, id));
        id
    }

    /// Los nombres de dos tipos distintos; si se llaman igual, con su módulo.
    pub fn apart(&self, a: T, b: T) -> (String, String) {
        let (x, y) = (self.tname(a), self.tname(b));
        let full = |t: T, n: String| if let Ty::Adt(k, _) = self.types.get(t) { format!("{}.{n}", self.modules[self.adts[*k].module].name) } else { n };
        if x == y { (full(a, x), full(b, y)) } else { (x, y) }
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
            Ty::List(e) => format!("List<{}>", self.tname(*e)),
            Ty::Adt(a, args) => {
                let n = &self.adts[*a].decl.name.name;
                let o = &self.owners[self.adts[*a].owner as usize];
                let show = |i: usize, x: T| if o.kinds[i].is_some() || Some(*a) == self.special.table && i == 1 && !matches!(self.types.get(x), Ty::Param(..)) { format!("{}: {}", o.names[i], self.tname(x)) } else { self.tname(x) };
                if args.is_empty() { n.clone() } else { format!("{n}<{}>", args.iter().enumerate().map(|(i, x)| show(i, *x)).collect::<Vec<_>>().join(", ")) }
            }
            Ty::Closure(i) => {
                let c = &self.closures[*i];
                let p: Vec<_> = c.params.iter().map(|(m, t)| format!("{} {}", mode_name(*m), self.tname(*t))).collect();
                format!("fn({}) -> {}", p.join(", "), self.tname(c.ret))
            }
            Ty::Gen(_, i) => format!("generador de {}", self.tname(*i)),
            Ty::Future(e, _, None) => format!("Future<{}>", self.tname(*e)),
            Ty::Future(e, _, Some(p)) => format!("(Future<{}> {})", self.tname(*e), p.text()),
            Ty::Held(e) => self.tname(*e),
            Ty::Resource(n) => (*n).into(),
            Ty::Region(0) => "una región".into(),
            Ty::Region(k) => self.regions[*k as usize - 1].clone(),
            Ty::Param(o, i) => self.owners[*o as usize].names[*i as usize].clone(),
            Ty::Assoc { base, tr, idx, .. } => format!("{}.{}", self.tname(*base), self.traits[*tr as usize].assoc[*idx as usize].0),
            Ty::Val(k, v) => if *k == BOOL { (*v != 0).to_string() } else { v.to_string() },
            Ty::Dyn(b) => self.dyn_name(b),
        }
    }

    /// El nombre de un tipo con sus módulos: no hay dos iguales. Una closure, por su función.
    fn full_name(&self, t: T) -> String {
        match self.types.get(t) {
            _ if self.types.is_huge(t) => format!("enorme#{t}"),
            Ty::Adt(a, args) => {
                let a = &self.adts[*a];
                let args = if args.is_empty() { String::new() } else { format!("<{}>", args.iter().map(|x| self.full_name(*x)).collect::<Vec<_>>().join(", ")) };
                format!("{}.{}{args}", self.modules[a.module].name, a.decl.name.name)
            }
            Ty::List(e) => format!("List<{}>", self.full_name(*e)),
            Ty::Closure(c) => format!("closure#{}", self.closures[*c].func),
            Ty::Gen(f, _) => format!("gen#{f}"),
            Ty::Future(e, _, None) => format!("Future<{}>", self.full_name(*e)),
            Ty::Future(e, _, Some(p)) => format!("(Future<{}> {})", self.full_name(*e), p.text()),
            _ => self.tname(t),
        }
    }
    /// Una instancia de cada `reload.Upgrade` para los tipos que usa el programa.
    fn find_upgrades(&mut self) -> R<()> {
        let Some(tr) = self.std_module("reload").and_then(|m| match self.modules[m].items.get("Upgrade") { Some((Item::Trait(t), _)) => Some(*t), _ => None }) else { return Ok(()) };
        let all: Vec<_> = self.methods.iter().filter_map(|m| { let (x, a) = m.tr.as_ref()?; (*x == tr).then(|| Some((m.ty, *a.first()?, m.owner, *m.fns.get("Upgrade")?)))? }).collect();
        for (to, from, o, f) in all {
            let n = self.owners[o as usize].names.len();
            for t in if n == 0 { vec![to] } else { (0..self.types.list.len() as T).filter(|t| !self.types.has_param(*t)).collect() } {
                let mut sol = vec![None; n];
                if !self.types.unify(to, t, o, &mut sol) || !self.bounds_ok(o, &mut sol) { continue; }
                let (Some(from), Some(args)) = (self.subst(from, o, &sol), sol.into_iter().collect::<Option<Vec<_>>>()) else { continue };
                let f = self.instance(f, args);
                self.upgrades.push((from, t, f));
            }
        }
        self.drain()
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
                Ty::Never | Ty::Unit | Ty::Param(..) | Ty::Assoc { .. } | Ty::Val(..) => TyDef::Unit,
                Ty::Bool => TyDef::Bool,
                Ty::Int(k) => TyDef::Int(k),
                Ty::F32 => TyDef::F32,
                Ty::F64 => TyDef::F64,
                Ty::String => TyDef::String,
                Ty::List(e) => TyDef::List(e),
                Ty::Region(_) => TyDef::Region,
                Ty::Adt(a, args) if Some(a) == self.special.regional => TyDef::Regional(self.list(args[0])),
                Ty::Adt(..) if let Some((e, n)) = self.array_of(i as T) => TyDef::Array(e, n.map_or(0, |n| n as u64)),
                Ty::Adt(_, args) if self.is_slice(i as T) => TyDef::Slice(args[0]),
                Ty::Adt(a, args) if Some(a) == self.special.raw => TyDef::Raw(args[0]),
                Ty::Adt(a, args) if Some(a) == self.special.shared => TyDef::Shared(args[0]),
                Ty::Adt(a, args) if Some(a) == self.special.common => TyDef::Common(args[0]),
                Ty::Future(e, ..) => TyDef::Future(e),
                Ty::Held(e) => TyDef::Held(e),
                Ty::Adt(a, args) if let Some(cols) = self.columns(i as T) => {
                    let Ty::Adt(row, _) = *self.types.get(args[0]) else { unreachable!() };
                    let AdtBody::Struct(fs) = &self.adts[row].decl.clone().body else { unreachable!() };
                    TyDef::Struct { name: self.adts[a].decl.name.name.clone(), fields: fs.iter().map(|f| f.name.name.clone()).zip(cols.into_iter().map(|t| self.list(t))).collect(), close: false }
                }
                Ty::Adt(a, args) => {
                    let d = self.adts[a].decl.clone();
                    let name = d.name.name.clone();
                    match &d.body {
                        AdtBody::Struct(fs) => TyDef::Struct { name, fields: fs.iter().map(|f| f.name.name.clone()).zip(self.parts(a, &args, 0)).collect(), close: self.closes(i as T) },
                        AdtBody::Handle(close) => TyDef::Handle { name, close: close.clone() },
                        AdtBody::Enum(vs) => TyDef::Enum { name, variants: vs.iter().enumerate().map(|(v, x)| (x.name.name.clone(), self.parts(a, &args, v))).collect(), labels: if vs.iter().all(|x| x.labels.is_empty()) { vec![] } else { vs.iter().map(|x| x.labels.iter().map(|n| n.name.clone()).collect()).collect() }, close: self.closes(i as T) },
                    }
                }
                Ty::Closure(c) => {
                    let c = &self.closures[c];
                    if (c.func as usize) < self.funcs.len() { TyDef::Closure { func: c.func, caps: c.caps.clone() } } else { TyDef::Unit }
                }
                Ty::Gen(f, item) => if (f as usize) < self.funcs.len() { TyDef::Gen { func: f, item } } else { TyDef::Unit },
                Ty::Resource(n) => TyDef::Resource(n.into()),
                Ty::Dyn(_) => {
                    let vs = self.variants(i as T);
                    // Un enum sin variantes no existe, y puede que nadie cree uno.
                    let variants = if vs.is_empty() { vec![("nada".into(), vec![])] } else { vs.iter().map(|v| (self.tname(*v), vec![*v])).collect() };
                    TyDef::Enum { name: self.tname(i as T), variants, labels: vec![], close: false }
                }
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
                TyDef::List(e) | TyDef::Slice(e) | TyDef::Array(e, _) | TyDef::Gen { item: e, .. } | TyDef::Regional(e) | TyDef::Raw(e) | TyDef::Shared(e) | TyDef::Future(e) | TyDef::Common(e) | TyDef::Held(e) => stack.push(*e),
                TyDef::Struct { fields, .. } => stack.extend(fields.iter().map(|f| f.1)),
                TyDef::Enum { variants, .. } => stack.extend(variants.iter().flat_map(|v| v.1.iter().copied())),
                TyDef::Closure { caps, .. } => stack.extend(caps.iter().map(|c| c.2)),
                _ => {}
            }
        }
        for (d, u) in out.iter_mut().zip(used) { if !u && matches!(d, TyDef::List(_) | TyDef::Slice(_) | TyDef::Array(..) | TyDef::Struct { .. } | TyDef::Enum { .. } | TyDef::Closure { .. } | TyDef::Gen { .. } | TyDef::Regional(_) | TyDef::Raw(_) | TyDef::Shared(_) | TyDef::Future(_) | TyDef::Common(_) | TyDef::Held(_)) { *d = TyDef::Unit; } }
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
        // Los envuelve la biblioteca: `net.Connection`, `net.Listener`, y las funciones de `std.fs`.
        "RawSocket" => Ty::Resource("RawSocket"), "RawFile" => Ty::Resource("RawFile"), "RawDir" => Ty::Resource("RawDir"), "RawProcess" => Ty::Resource("RawProcess"),
        _ => return None,
    })
}
pub fn mode_name(m: Mode) -> &'static str { match m { Mode::View => "view", Mode::Edit => "edit", Mode::Move => "move" } }
