//! Representación interna de Nexo: monomórfica, plana, de tres direcciones.
//!
//! Reglas que cualquier consumidor (intérprete, generador nativo) puede dar por ciertas:
//!
//! * Todos los tipos son concretos. No hay genéricos ni inferencia pendiente.
//! * Todos los locales empiezan VACÍOS (en C: todo ceros). Un valor vacío se puede
//!   soltar sin efecto.
//! * Mover un valor (`Inst::Take`, `Opnd::Local` de un tipo con `needs_drop`, o
//!   `Arg::Val`) deja el origen vacío. `Drop` suelta el valor y deja el lugar vacío.
//!   Por eso no existen banderas de propiedad: soltar dos veces no hace nada.
//! * `Store` escribe sobre un lugar vacío: el bajador ya emitió el `Drop` antes.
//! * El destino `L` de cualquier instrucción está vacío o es de un tipo sin `Drop`.
//! * Un local `is_ref` es un puntero a un lugar vivo. Usarlo como base de un `Place`
//!   lo desreferencia. Nunca se suelta ni se mueve; el comprobador garantiza que el
//!   lugar apuntado no se mueve ni cambia de sitio mientras se usa.
//! * Los enteros desbordan con fallo (`Fault`), igual que índices fuera de rango y la
//!   división por cero. Un fallo termina el programa con código 101.
//! * Un struct con `close` tiene limpieza propia. Quien la llama es código de la IR
//!   (`hooks.rs`); aquí solo hace falta saber si el valor sigue ahí (`Inst::Live`).
//! * Orden de destrucción: campos y payloads en orden inverso al declarado, elementos de
//!   Array del último al primero. Solo se nota con recursos.
//! * Los saltos son índices dentro de `Func::code`.

use crate::ast::Mode;

pub type L = u32;
pub type T = u32;
pub type F = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntKind { I8, I16, I32, I64, U8, U16, U32, U64 }

impl IntKind {
    pub fn signed(self) -> bool { matches!(self, Self::I8 | Self::I16 | Self::I32 | Self::I64) }
    pub fn bits(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 8,
            Self::I16 | Self::U16 => 16,
            Self::I32 | Self::U32 => 32,
            Self::I64 | Self::U64 => 64,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::I8 => "I8", Self::I16 => "I16", Self::I32 => "I32", Self::I64 => "I64",
            Self::U8 => "U8", Self::U16 => "U16", Self::U32 => "U32", Self::U64 => "U64",
        }
    }
    pub fn range(self) -> (i128, i128) {
        let b = self.bits();
        if self.signed() { (-(1i128 << (b - 1)), (1i128 << (b - 1)) - 1) } else { (0, (1i128 << b) - 1) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CapMode {
    /// La captura guarda su propio valor (`copy` o `move`).
    Own,
    /// La captura guarda un puntero al local de fuera (`view` o `edit`).
    Ref,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TyDef {
    Unit,
    Bool,
    Int(IntKind),
    F32,
    F64,
    /// UTF-8 inmutable. La copia puede compartir memoria.
    String,
    /// Vector dinámico con valores en línea. La copia es profunda.
    Array(T),
    /// `close`: tiene limpieza propia, así que hay que saber si ya se entregó.
    Struct { name: String, fields: Vec<(String, T)>, close: bool },
    /// `Option` es {None, Some(T)} y `Result` es {Ok(T), Err(E)}: sin trato especial.
    Enum { name: String, variants: Vec<(String, Vec<T>)>, close: bool },
    /// Entorno de una closure: `Field(i)` es la captura i. Si es `CapMode::Ref`, la captura
    /// guarda un puntero y `Field(i)` designa directamente el lugar apuntado. La función
    /// recibe el entorno como primer parámetro (`is_ref`) y se llama con `Call` normal.
    Closure { func: F, caps: Vec<(String, CapMode, T)> },
    /// Marco de un generador creado con `MakeGen`; `Next` lo reanuda.
    Gen { func: F, item: T },
    /// Recurso opaco (dos I64: número y etiqueta; número 0 = vacío) con destructor por nombre.
    Resource(String),
    /// Puntero de una librería de C. Con `close`, soltarlo llama a esa función.
    Handle { name: String, close: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Unit,
    Bool(bool),
    /// Cabe en el tipo del destino.
    Int(i128),
    /// Se redondea al tipo del destino.
    Float(f64),
    Str(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Opnd {
    /// Valor del local. Si su tipo tiene `needs_drop`, lo mueve y lo deja vacío.
    /// Si el local es `is_ref`, lee el escalar apuntado.
    Local(L),
    Const(Const),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Proj {
    /// Campo de un struct, captura de una closure o variable de un generador parado.
    Field(u32),
    /// Comprueba límites; fuera de rango es un fallo.
    Index(Opnd),
    /// Campo `1` de la variante `0`. El código ya comprobó la etiqueta.
    Payload(u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub base: L, pub proj: Vec<Proj> }

impl Place {
    pub fn local(base: L) -> Self { Self { base, proj: vec![] } }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Val(Opnd),
    /// Puntero al lugar; el parámetro correspondiente es `is_ref`.
    Ref(Place),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bin {
    Add, Sub, Mul, Div, Rem, Lt, Le, Gt, Ge, Eq, Ne,
    /// Enteros que dan la vuelta en vez de fallar.
    WrapAdd, WrapSub, WrapMul,
    /// ¿Se sale el resultado? Dan Bool.
    OverAdd, OverSub, OverMul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Un { Neg, Not }

#[derive(Clone, Debug, PartialEq)]
pub enum Inst {
    Const(L, Const),
    /// Copia (profunda) de un lugar. Vale para escalares.
    Copy(L, Place),
    /// Mueve desde un lugar y lo deja vacío.
    Take(L, Place),
    /// Escribe el valor en un lugar vacío o escalar.
    Store(Place, Opnd),
    /// El local `is_ref` pasa a apuntar al lugar.
    Ref(L, Place),
    Drop(Place),
    /// Operandos escalares del mismo tipo (el del primero); `Lt`… dan Bool.
    Bin(L, Bin, Opnd, Opnd, T),
    Un(L, Un, Opnd, T),
    /// Conversión numérica de `T` origen al tipo del destino. De decimal a entero trunca.
    /// Si el resultado no cabe en un entero, fallo.
    Cast(L, Opnd, T),
    /// Igualdad estructural.
    Eq(L, Place, Place),
    /// Orden estructural: deja -1, 0 o 1 (I64). String por bytes, Array lexicográfico,
    /// Struct por campos, Enum por variante y luego payload.
    Cmp(L, Place, Place),
    /// Hash estructural (U64); la fórmula está en `ARQUITECTURA.md`.
    Hash(L, Place),
    /// Texto de un valor.
    Format(L, Place),
    /// Concatena String en orden, sin moverlos.
    Concat(L, Vec<Place>),
    MakeStruct(L, Vec<Opnd>),
    MakeEnum(L, u32, Vec<Opnd>),
    MakeArray(L, Vec<Opnd>),
    MakeClosure(L, Vec<Arg>),
    MakeGen(L, Vec<Arg>),
    /// ¿El lugar tiene un valor? Falso solo si se movió o se soltó. En un tipo sin `close`
    /// puede decir que sí aunque esté vacío, y entonces sus partes también lo están.
    Live(L, Place),
    /// Etiqueta de variante, como I64.
    Tag(L, Place),
    Call(L, F, Vec<Arg>),
    /// Función de biblioteca implementada fuera de Nexo (`@extern`).
    CallExt(L, String, Vec<Arg>),
    /// Función de una librería de C: índice en `Program::foreign`. Solo en nativo.
    CallC(L, u32, Vec<Arg>),
    /// Reanuda un generador: el destino es Option<item>.
    Next(L, Place),
    Len(L, Place),
    Push(Place, Opnd),
    /// Option<elemento>.
    Pop(L, Place),
    /// Escribe `Format` del valor y un salto de línea en la salida.
    Print(Place),
    Jump(u32),
    Br(Opnd, u32, u32),
    Ret(Opnd),
    /// Solo en generadores. Al reanudar se sigue en la instrucción siguiente.
    Yield(Opnd),
    /// Fallo explícito con un mensaje String (Fail, AssertEq…).
    Fault(Opnd),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loc { pub file: u32, pub start: u32, pub end: u32 }

#[derive(Clone, Debug)]
pub struct Local { pub ty: T, pub is_ref: bool, pub name: Option<String> }

#[derive(Clone, Debug)]
pub struct Func {
    /// Nombre legible y único, p. ej. `Main` o `Map<String, I64>.Insert`.
    pub name: String,
    /// Los parámetros son los locales `0..params`. En una closure el 0 es su entorno.
    pub params: u32,
    pub ret: T,
    pub locals: Vec<Local>,
    pub code: Vec<Inst>,
    /// Posición en la fuente de cada instrucción (misma longitud que `code`).
    pub locs: Vec<Loc>,
    /// `Some(item)` si es un generador: se crea con MakeGen y sus params van al marco.
    pub generator: Option<T>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub types: Vec<TyDef>,
    pub funcs: Vec<Func>,
    /// `Main`, sin parámetros; devuelve Unit o Result<(), E>.
    pub main: F,
    pub foreign: Vec<Foreign>,
    pub links: Vec<Link>,
    /// (nombre, texto) por índice de `Loc::file`.
    pub files: Vec<(String, String)>,
}

/// Función de C ya con tipos concretos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign { pub symbol: String, pub params: Vec<(Mode, T)>, pub ret: T, pub free: Option<String> }

/// Librería pedida con `@link`, y la carpeta del archivo que la pide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link { pub name: String, pub dir: std::path::PathBuf }

impl Program {
    /// ¿Hay que soltar los valores de este tipo?
    pub fn needs_drop(&self, t: T) -> bool { needs_drop(&self.types, t) }
}

pub fn needs_drop(types: &[TyDef], t: T) -> bool {
    match &types[t as usize] {
        TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64 => false,
        TyDef::Handle { close, .. } => close.is_some(),
        // Un array rompe los ciclos de tipos recursivos, así que esto siempre termina.
        TyDef::String | TyDef::Array(_) | TyDef::Resource(_) | TyDef::Gen { .. } => true,
        TyDef::Struct { fields, close, .. } => *close || fields.iter().any(|(_, t)| needs_drop(types, *t)),
        TyDef::Enum { variants, close, .. } => {
            *close || variants.iter().any(|(_, p)| p.iter().any(|t| needs_drop(types, *t)))
        }
        TyDef::Closure { caps, .. } => {
            caps.iter().any(|(_, m, t)| *m == CapMode::Own && needs_drop(types, *t))
        }
    }
}

impl Place {
    fn visit(&self, f: &mut dyn FnMut(&Place, bool)) { f(self, false); self.indexes(f); }
    fn indexes(&self, f: &mut dyn FnMut(&Place, bool)) { for p in &self.proj { if let Proj::Index(o) = p { o.visit(f); } } }
}
impl Opnd {
    fn visit(&self, f: &mut dyn FnMut(&Place, bool)) { if let Opnd::Local(l) = self { f(&Place::local(*l), false); } }
}
impl Inst {
    /// Local que la instrucción escribe entero.
    pub fn dst(&self) -> Option<L> {
        use Inst::*;
        match self {
            Const(l, _) | Copy(l, _) | Take(l, _) | Ref(l, _) | Bin(l, ..) | Un(l, ..) | Cast(l, ..) | Eq(l, ..) | Cmp(l, ..)
            | Hash(l, _) | Format(l, _) | Concat(l, _) | MakeStruct(l, _) | MakeEnum(l, ..) | MakeArray(l, _) | MakeClosure(l, _)
            | MakeGen(l, _) | Live(l, _) | Tag(l, _) | Call(l, ..) | CallExt(l, ..) | CallC(l, ..) | Next(l, _) | Len(l, _) | Pop(l, _) => Some(*l),
            Store(p, _) if p.proj.is_empty() => Some(p.base),
            _ => None,
        }
    }
    /// Locales que entrega como operando: si su tipo tiene `needs_drop`, quedan vacíos.
    pub fn moves(&self, f: &mut dyn FnMut(L)) {
        use Inst::*;
        let f = &mut |p: &Place, _: bool| f(p.base);
        match self {
            Store(_, o) | Cast(_, o, _) | Ret(o) | Yield(o) | Fault(o) | Push(_, o) => o.visit(f),
            MakeStruct(_, v) | MakeEnum(_, _, v) | MakeArray(_, v) => for o in v { o.visit(f); },
            MakeClosure(_, a) | MakeGen(_, a) | Call(_, _, a) | CallExt(_, _, a) | CallC(_, _, a) => for a in a { if let Arg::Val(o) = a { o.visit(f); } },
            _ => {}
        }
    }
    /// Lugares que usa; el segundo dato dice si solo escribe en él. No cuenta `Drop`, que
    /// vale para un lugar vacío.
    pub fn places(&self, f: &mut dyn FnMut(&Place, bool)) {
        use Inst::*;
        let args = |a: &[Arg], f: &mut dyn FnMut(&Place, bool)| for a in a { match a { Arg::Val(o) => o.visit(f), Arg::Ref(p) => p.visit(f) } };
        match self {
            Const(..) | Drop(_) | Jump(_) => {}
            Copy(_, p) | Take(_, p) | Ref(_, p) | Hash(_, p) | Format(_, p) | Live(_, p) | Tag(_, p) | Next(_, p) | Len(_, p) | Pop(_, p) | Print(p) => p.visit(f),
            Store(p, o) => { f(p, true); p.indexes(f); o.visit(f); }
            Bin(_, _, a, b, _) => { a.visit(f); b.visit(f); }
            Un(_, _, o, _) | Cast(_, o, _) | Br(o, ..) | Ret(o) | Yield(o) | Fault(o) => o.visit(f),
            Eq(_, a, b) | Cmp(_, a, b) => { a.visit(f); b.visit(f); }
            Concat(_, v) => for p in v { p.visit(f); },
            MakeStruct(_, v) | MakeEnum(_, _, v) | MakeArray(_, v) => for o in v { o.visit(f); },
            MakeClosure(_, a) | MakeGen(_, a) | Call(_, _, a) | CallExt(_, _, a) | CallC(_, _, a) => args(a, f),
            Push(p, o) => { p.visit(f); o.visit(f); }
        }
    }
}
