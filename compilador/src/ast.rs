//! Árbol sintáctico de la sintaxis oficial (F0-D15).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span { pub start: u32, pub end: u32 }

#[derive(Clone, Debug)]
pub struct Ident { pub name: String, pub span: Span }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode { View, Edit, Move }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapKind { View, Copy, Edit, Move }

#[derive(Clone, Debug)]
pub enum TypeKind {
    Unit,
    /// Ruta con puntos y argumentos.
    Path(Vec<Ident>, Vec<Type>),
    /// Solo como argumento: `Item: I64` o `tamano: 4`.
    Named(Ident, Box<Type>),
    /// Valor de un parámetro constante.
    Int(i128),
    Bool(bool),
    /// `dyn Trait` o `dyn (A and B)`.
    Dyn(Vec<Bound>),
    /// `(Future<T> with { … })`: un trabajo `async` cualquiera que cumpla ese contrato.
    Work(Box<Type>, With),
}
#[derive(Clone, Debug)]
pub struct Type { pub kind: TypeKind, pub span: Span }

/// Cómo se llama una función guardada, de menos a más: cuantas veces se quiera, con `edit`, o una sola y con `move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Calls { Many, Edit, Once }
impl Calls { pub fn name(self) -> &'static str { ["Call", "CallMut", "CallOnce"][self as usize] } }

#[derive(Clone, Debug)]
pub enum Bound {
    Trait(Type),
    Call { calls: Calls, params: Vec<(Mode, Type)>, /** Cómo se llama cada parámetro, si se dice. */ names: Vec<Option<Ident>>, ret: Type, origins: Provenance, with: Option<With>, span: Span },
}
#[derive(Clone, Debug)]
pub struct Generic { pub name: Ident, pub bounds: Vec<Bound> }

/// `type Item: Cota;` en un trait, o `type Item = Tipo;` en un `impl`.
#[derive(Clone, Debug)]
pub struct Assoc { pub name: Ident, pub bounds: Vec<Bound>, pub ty: Option<Type> }

#[derive(Clone, Debug)]
pub struct Param { pub name: Ident, pub mode: Mode, pub ty: Option<Type>, pub default: Option<Expr> }

/// Quién ve una declaración, además de su módulo y los que cuelgan de él. De menos a más.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Vis { #[default] Own, /** `pub(package)`: todo su paquete. */ Package, /** `pub`: también los demás paquetes. */ All }
impl Vis {
    pub fn all(self) -> bool { self == Vis::All }
    /// ¿Se ve fuera de su módulo?
    pub fn shared(self) -> bool { self != Vis::Own }
}
impl std::fmt::Display for Vis { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Vis.{self:?}") } }

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: Ident,
    pub public: Vis,
    pub is_gen: bool,
    /// Llamarla no ejecuta nada: da un `Future` que alguien tiene que esperar con `await`.
    pub is_async: bool,
    pub generics: Vec<Generic>,
    /// Si el primero se llama `self`, su tipo es `None`.
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub origins: Provenance,
    pub with: Option<With>,
    pub body: Option<Block>,
    /// `where` sobre parámetros del bloque que lo contiene.
    pub wheres: Vec<Generic>,
    pub external: Option<String>,
    /// `@free("simbolo")`: función de C que libera el texto devuelto.
    pub free: Option<String>,
    pub test: Option<TestSpec>,
    pub span: Span,
}

/// De quién son los préstamos que lleva lo que sale de una llamada (D13 §6). `None`: no se dice.
#[derive(Clone, Debug, Default)]
pub struct Provenance {
    /// `from(x)`: los del resultado.
    pub from: Option<Vec<Ident>>,
    /// `result_from(x)`: los de lo que da un trabajo `async` al acabar.
    pub later: Option<Vec<Ident>>,
    /// `retains(x, in: y)`: `y` se queda con los de `x`.
    pub retains: Vec<(Ident, Ident)>,
}
impl Provenance {
    pub fn is_empty(&self) -> bool { self.from.is_none() && self.later.is_none() && self.retains.is_empty() }
    pub fn names(&self) -> impl Iterator<Item = &Ident> { self.from.iter().chain(&self.later).flatten().chain(self.retains.iter().flat_map(|(a, b)| [a, b])) }
}

/// `@test(fails: "motivo", timeout: 5, memory: 200)`: lo que el nombre de una prueba no dice.
#[derive(Clone, Debug)]
pub struct TestSpec {
    /// Tiene que fallar, y con un motivo que lleve este texto.
    pub fails: Option<String>,
    /// Segundos.
    pub timeout: Option<f64>,
    /// Megabytes.
    pub memory: Option<u64>,
    pub span: Span,
}

/// Lo que se promete no hacer al llamar, o al ejecutarse si es `async`. `ops`: lo que promete cada
/// operación de un futuro, si se escribió con llaves; la de `resume` está también en `items`.
#[derive(Clone, Debug)]
pub struct With { pub items: Vec<Ident>, pub ops: Vec<(Ident, Vec<Ident>)>, pub span: Span }

#[derive(Clone, Debug)]
pub struct Field { pub name: Ident, pub public: Vis, pub ty: Type, pub json: Option<JsonField> }
/// `@json(name: "full_name")` o `@json(skip)` encima de un campo. `None`: se deja fuera.
#[derive(Clone, Debug)]
pub struct JsonField { pub name: Option<Ident>, pub span: Span }
impl Field {
    /// Cómo se llama en JSON; `None`, si no está.
    pub fn in_json(&self) -> Option<&str> { self.json.as_ref().map_or(Some(&self.name.name), |j| j.name.as_ref().map(|n| n.name.as_str())) }
}
#[derive(Clone, Debug)]
pub struct Variant { pub name: Ident, pub payload: Vec<Type>, /** Cómo se llama cada dato: todos, o ninguno. */ pub labels: Vec<Ident> }

#[derive(Clone, Debug)]
pub enum AdtBody {
    Struct(Vec<Field>),
    Enum(Vec<Variant>),
    /// `struct Nodo;`: puntero de una librería de C. Con `@close("simbolo")` es un recurso.
    Handle(Option<String>),
}

/// `@storage(element: T, copy: Copiar, drop: Soltar)`: el struct guarda valores de `element` en
/// memoria pedida a mano, y dice cómo se copia y cómo se suelta (D16 R12).
#[derive(Clone, Debug)]
pub struct StorageAttr { pub element: Type, pub copy: Vec<Ident>, pub drop: Vec<Ident>, pub at: Span }

#[derive(Clone, Debug)]
pub struct AdtDecl { pub name: Ident, pub public: Vis, pub generics: Vec<Generic>, pub derives: Vec<Ident>, /** Un `@derive(JsonDecode)` lo rehace, y con él sus campos con `@json(skip)`. */ pub decoded: bool, pub storage: Option<StorageAttr>, pub body: AdtBody }

#[derive(Clone, Debug)]
pub struct UseItem { pub path: Vec<Ident>, pub alias: Ident }

#[derive(Clone, Debug)]
pub enum Decl {
    Fn(FnDecl),
    Adt(AdtDecl),
    Const { name: Ident, public: Vis, ty: Type, value: Expr },
    Alias { name: Ident, public: Vis, ty: Type },
    Trait { name: Ident, public: Vis, generics: Vec<Generic>, assoc: Vec<Assoc>, methods: Vec<FnDecl> },
    Impl { generics: Vec<Generic>, tr: Type, ty: Type, assoc: Vec<Assoc>, methods: Vec<FnDecl> },
    Extend { ty: Type, methods: Vec<FnDecl> },
    /// `@link("librería") unsafe mod m;`: solo ahí se declaran funciones de C.
    Mod { name: Ident, public: Vis, foreign: bool, links: Vec<String> },
    Use { public: Vis, items: Vec<UseItem> },
    UseExtension(Vec<Ident>),
}

impl Decl {
    pub fn name(&self) -> Option<&str> {
        match self {
            Decl::Fn(f) => Some(&f.name.name),
            Decl::Adt(a) => Some(&a.name.name),
            Decl::Const { name, .. } | Decl::Alias { name, .. } | Decl::Trait { name, .. } => Some(&name.name),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Block { pub stmts: Vec<Stmt>, pub span: Span }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp { Add, Sub, Mul, Div, Rem, Lt, Le, Gt, Ge, Eq, Ne, And, Or }

#[derive(Clone, Debug)]
pub struct Arg { pub label: Option<Ident>, pub value: Expr }

#[derive(Clone, Debug)]
pub enum StrPart { Text(String), Hole(Expr) }

#[derive(Clone, Debug)]
pub struct Closure {
    /// `None`: presta por lectura lo que use.
    pub captures: Option<Vec<(CapKind, Ident)>>,
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub origins: Provenance,
    pub with: Option<With>,
    pub is_async: bool,
    pub body: Block,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i128),
    Float(f64),
    Bool(bool),
    Unit,
    Str(Vec<StrPart>),
    /// `self`, `super` y `package` llegan aquí como nombres.
    Name(String),
    /// Nombre con argumentos de tipo: `F<I64>`.
    Generic(Box<Expr>, Vec<Type>),
    List(Vec<Expr>),
    Field(Box<Expr>, Ident),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Arg>),
    /// `edit e` / `move e`.
    Access(Mode, Box<Expr>),
    Try(Box<Expr>),
    Await(Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    /// Con el lugar del signo.
    Bin(BinOp, Box<Expr>, Box<Expr>, Span),
    Range { lo: Box<Expr>, hi: Box<Expr>, inclusive: bool },
    /// Las ramas simples llegan como bloque con `value:`.
    If(Box<Expr>, Block, Block),
    Match(Box<Expr>, Vec<Arm>),
    Closure(Box<Closure>),
}
#[derive(Clone, Debug)]
pub struct Expr { pub kind: ExprKind, pub span: Span }

#[derive(Clone, Debug)]
pub struct Arm { pub pat: Pattern, pub guard: Option<Expr>, pub body: Block, pub span: Span }

#[derive(Clone, Debug)]
pub enum PatKind {
    Str(String),
    Any,
    Int(i128),
    Bool(bool),
    /// Un nombre suelto: variable, o variante sin datos si resuelve a una.
    Bind(Mode, Ident),
    Ctor(Vec<Ident>, Vec<Pattern>),
    Unit,
    /// `A(x) or B(x)`: cualquiera de estos, dos o más.
    Or(Vec<Pattern>),
}
#[derive(Clone, Debug)]
pub struct Pattern { pub kind: PatKind, pub span: Span }

#[derive(Clone, Debug)]
pub enum StmtKind {
    Let { mutable: bool, name: Ident, ty: Option<Type>, value: Expr },
    Assign(Expr, Expr),
    Compound(BinOp, Expr, Expr, Span),
    Return(Option<Expr>),
    Value(Expr),
    Yield(Expr),
    If(Expr, Block, Option<Block>),
    While(Expr, Block),
    For { edit: bool, name: Ident, iter: Expr, body: Block },
    Break,
    Continue,
    Match(Expr, Vec<Arm>),
    /// `region r(capacity: bytes, executor: local) { … }`
    Region { name: Ident, capacity: Expr, executor: Option<Ident>, body: Block },
    /// `with x.Preparar() as y { … }`
    Guard { value: Expr, name: Ident, body: Block },
    Block(Block),
    Expr(Expr),
}
#[derive(Clone, Debug)]
pub struct Stmt { pub kind: StmtKind, pub span: Span }
