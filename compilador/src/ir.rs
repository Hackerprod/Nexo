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
//!   List del último al primero. Solo se nota con recursos.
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
    List(T),
    /// Tantos valores seguidos, dentro del propio valor. Lo crea `MakeStruct` con todos, o con ninguno: entonces nacen vacíos.
    Array(T, u64),
    /// Vista de elementos de otro: dónde está el primero y cuántos hay. No es dueña de nada.
    Slice(T),
    /// `close`: tiene limpieza propia, así que hay que saber si ya se entregó.
    Struct { name: String, fields: Vec<(String, T)>, close: bool },
    /// `Option` es {None, Some(v: T)} y `Result` es {Ok(v: T), Err(v: E)}: sin trato especial.
    /// `labels`: cómo se llaman los datos de cada variante, si alguna los nombra.
    Enum { name: String, variants: Vec<(String, Vec<T>)>, labels: Vec<Vec<String>>, close: bool },
    /// Entorno de una closure: `Field(i)` es la captura i. Si es `CapMode::Ref`, la captura
    /// guarda un puntero y `Field(i)` designa directamente el lugar apuntado. La función
    /// recibe el entorno como primer parámetro (`is_ref`) y se llama con `Call` normal.
    Closure { func: F, caps: Vec<(String, CapMode, T)> },
    /// Marco de un generador creado con `MakeGen`; `Next` lo reanuda.
    Gen { func: F, item: T },
    /// Llamada a una función `async` que todavía no ha acabado: su marco, sin decir de qué función es.
    /// Da un valor de este tipo.
    Future(T),
    /// Un valor en memoria aparte que varios tienen y cualquiera cambia: `Lock` lo abre.
    Common(T),
    /// Un `Common` abierto: `Field(0)` es el valor. Soltarlo lo cierra.
    Held(T),
    /// Recurso opaco (dos I64: número y etiqueta; número 0 = vacío) con destructor por nombre.
    Resource(String),
    /// Bloque de memoria de una `region`. Soltarlo lo devuelve entero.
    Region,
    /// Lista que guarda sus elementos en una región: `Field(0)` es una lista normal (el tipo
    /// dado) que solo se puede leer, cambiar elemento a elemento o acortar. Crece con `Push`
    /// sobre el valor entero. Soltarla suelta sus elementos; la memoria la recupera la región.
    Regional(T),
    /// Bloque de memoria con un número fijo de sitios (`std.mem`): `Index` nombra uno que tiene valor, y falla si no
    /// lo tiene. Soltarlo suelta los valores que queden.
    Raw(T),
    /// Un valor en memoria aparte con la cuenta de cuántos lo tienen: `Field(0)` es el valor. Copiarlo
    /// solo suma uno, y nadie lo cambia sin `Unique` antes.
    Shared(T),
    /// Puntero de una librería de C. Con `close`, soltarlo llama a esa función.
    Handle { name: String, close: Option<String> },
}

#[derive(Clone, Debug)]
pub enum Const {
    Unit,
    Bool(bool),
    /// Cabe en el tipo del destino.
    Int(i128),
    /// Se redondea al tipo del destino.
    Float(f64),
    Str(String),
}
/// Por sus bits: un NaN es igual a sí mismo.
impl PartialEq for Const {
    fn eq(&self, other: &Self) -> bool {
        use Const::*;
        match (self, other) {
            (Unit, Unit) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a.to_bits() == b.to_bits(),
            (Str(a), Str(b)) => a == b,
            _ => false,
        }
    }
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
    /// Campo de un struct, captura de una closure, variable de un generador parado, o valor de un `Held` o de un `Common`.
    Field(u32),
    /// Comprueba límites; fuera de rango es un fallo.
    Index(Opnd),
    /// Lo mismo, cuando ya se sabe que está dentro.
    At(Opnd),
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
    /// Bit a bit, solo en enteros sin signo. En `Shl` y `Shr` el segundo es menor que los bits del
    /// tipo: ya se comprobó.
    And, Or, Xor, Shl, Shr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Un { Neg, Not }

/// Lo que se hace con un `TyDef::Raw`. Los operandos van en ese orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawOp {
    /// Uno sin sitios. No lleva lugar.
    Empty,
    /// Da sitio para tantos valores, alineado a tanto, a uno que no lo tiene. Bool: había memoria.
    Reserve,
    /// Pasa a tener tantos sitios, con los valores donde estaban. Bool: había memoria. Fallo si alguno queda fuera.
    Resize,
    /// Devuelve la memoria y lo deja vacío. Fallo si queda algún valor.
    Release,
    Capacity,
    /// De una lista: sitio para tantos valores más. Bool: lo había o se ha podido pedir; si no, queda como estaba.
    TryRoom,
    /// ¿Tiene valor el sitio? Falso si no existe.
    IsLive,
    /// Cuántos con valor hay seguidos desde el primero.
    Filled,
    /// Mete el segundo en el sitio que dice el primero. Fallo si ya tenía valor.
    Init,
    /// Saca el valor de un sitio. Fallo si no tiene.
    Take,
    /// Comprueba que desde el primero hasta el segundo, sin incluirlo, todos los sitios tienen valor. Fallo si no.
    Span,
    /// El número que le puso quien lo dio con `Mark`; si no, 0.
    Source,
    Mark,
    /// Bytes y alineación del tipo del lugar, que no se mira.
    Size,
    Align,
    /// Dónde empieza ese campo del struct del lugar, que no se mira.
    Offset(u32),
    /// Deja el bloque aparte, sin dueño, y el lugar vacío. I64: por dónde se le encuentra.
    Disown,
    /// Cuántas veces ha vuelto a tener dueño lo que hay ahí (I64). Va con el anterior: así se sabe si es el mismo bloque.
    Age,
    /// Vuelve a dar al lugar, que está vacío, el bloque de los dos anteriores. Fallo si ya no está o alguien lo mira.
    Adopt,
    /// El lugar, que está vacío, pasa a ver ese bloque sin ser suyo; `true`: para cambiarlo, y entonces nadie más lo ve.
    /// Después va `Return`, con el mismo dato.
    Lend(bool),
    Return(bool),
    /// Con un entero de 32 o 64 bits que pueden usar varios hilos. El lugar es el entero. Secuenciales entre sí.
    AtomLoad,
    AtomStore,
    /// Si vale el primero, pasa a valer el segundo. Da lo que valía.
    AtomCas,
    /// Suma o resta y da lo que valía. Fallo si se desborda.
    AtomAdd,
    AtomSub,
    /// No lleva lugar.
    Fence,
}
impl RawOp {
    /// Del lugar solo interesa el tipo.
    pub fn of_type(self) -> bool { matches!(self, RawOp::Size | RawOp::Align | RawOp::Offset(_)) }
}
/// Dónde empieza el campo `i` de un struct.
pub fn offset(types: &[TyDef], t: T, i: u32) -> u64 {
    let TyDef::Struct { fields, close, .. } = &types[t as usize] else { unreachable!("campo de lo que no es un struct") };
    let mut at = u64::from(*close);
    for (k, f) in fields.iter().enumerate() {
        let (s, a) = layout(types, f.1);
        at = at.next_multiple_of(a);
        if k == i as usize { break; }
        at += s;
    }
    at
}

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
    /// El local, de tipo List y sin nombre, pasa a ser otra vista de esa lista. No la posee:
    /// nunca se suelta, y mientras se use nadie alarga ni acorta la original.
    Peek(L, Place),
    /// Vista de `n` elementos de una lista, un `Array` u otra vista, desde uno dado. Los límites ya se comprobaron.
    Slice(L, Place, Opnd, Opnd),
    /// El local `is_ref` pasa a apuntar a un struct montado con esos campos, que siguen siendo de
    /// quien eran: no se suelta. Vale hasta la próxima vez que se ejecute.
    Gather(L, Vec<Place>),
    /// El local `is_ref` pasa a apuntar a un enum montado con esa variante, cuyo único dato sigue
    /// siendo de quien era: solo se lee, y no se suelta. Vale hasta la próxima vez que se ejecute.
    Wrap(L, u32, Place),
    /// Devuelve a su sitio los campos que montó `Gather`, con los cambios.
    Scatter(Vec<Place>, L),
    Drop(Place),
    /// Operandos escalares del mismo tipo (el del primero); `Lt`… dan Bool.
    Bin(L, Bin, Opnd, Opnd, T),
    Un(L, Un, Opnd, T),
    /// Conversión numérica de `T` origen al tipo del destino. De decimal a entero trunca.
    /// Si el resultado no cabe en un entero, fallo.
    Cast(L, Opnd, T),
    /// De un entero a otro quedándose con los bits bajos que quepan: no falla.
    Trunc(L, Opnd, T),
    /// Igualdad estructural.
    Eq(L, Place, Place),
    /// Orden estructural: deja -1, 0 o 1 (I64). String por bytes, List lexicográfico,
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
    MakeList(L, Vec<Opnd>),
    MakeClosure(L, Vec<Arg>),
    MakeGen(L, Vec<Arg>),
    /// Marco de una función `async` con sus parámetros. No ejecuta nada. El último dato, que pone `frames.rs`: en qué hueco de quien
    /// la llama va, o que se reserva.
    MakeFuture(L, F, Vec<Arg>, Option<u32>),
    /// Avanza un futuro hasta que se pare o acabe. El destino, Bool, dice si se paró.
    Poll(L, Place),
    /// Saca el resultado de un futuro que acabó y libera su marco.
    Finish(L, Place),
    /// Guarda un futuro (el segundo) en la tarea con ese número, o lo vuelve a sacar.
    Keep(Opnd, Opnd),
    Fetch(L, Opnd),
    /// Aquí se ejecuta el cuerpo de esta función `async`, o el de una que no se sabe, y con `true`
    /// además hay que esperarla. Lo último, qué efectos puede tener si no se sabe cuál es. No hace nada: es para los contratos.
    Runs(Option<F>, bool, u8),
    /// Abre un `Common`: el destino es un `Held`, que no cuenta como otro que lo tiene. Fallo si ya
    /// estaba abierto aquí.
    Lock(L, Place),
    /// Deja de tener un `Common`. Bool: era el último, y entonces sigue en su sitio para soltarlo.
    Last(L, Place),
    /// ¿El lugar tiene un valor? Falso solo si se movió o se soltó. En un tipo sin `close`
    /// puede decir que sí aunque esté vacío, y entonces sus partes también lo están.
    Live(L, Place),
    /// Etiqueta de variante, como I64.
    Tag(L, Place),
    Call(L, F, Vec<Arg>),
    /// El local `is_ref` pasa a apuntar a la lista de esa constante, que no cambia ni se suelta.
    Static(L, F),
    /// Función de biblioteca implementada fuera de Nexo (`@extern`).
    CallExt(L, String, Vec<Arg>),
    /// Función de una librería de C: índice en `Program::foreign`. Solo en nativo.
    CallC(L, u32, Vec<Arg>),
    /// Reanuda un generador: el destino es Option<item>.
    Next(L, Place),
    Len(L, Place),
    /// En una lista de una región falla si no queda sitio.
    Push(Place, Opnd),
    /// Añade al final de la lista (el primero) una copia de cada elemento de la vista (el segundo), de una vez.
    Extend(Place, Place),
    /// Abre una región de esos bytes (I64). Fallo si es negativo.
    OpenRegion(L, Opnd),
    /// Lista vacía en la región.
    MakeRegional(L, Place),
    /// Busca sitio en su región para tantos elementos más (I64): dice si lo hay.
    Room(L, Place, Opnd),
    /// Una operación con un bloque de memoria.
    Raw(L, RawOp, Option<Place>, Vec<Opnd>),
    /// Deja un `Shared` sin nadie más: si lo tienen otros, pasa a ser una copia propia.
    Unique(Place),
    /// ¿Lo tiene solo este? Bool.
    Alone(L, Place),
    /// Bytes libres de una región, como I64.
    Left(L, Place),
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
    /// Si es `async`. También es un generador, que entrega `()` cada vez que se para.
    pub task: Option<Task>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    /// El local donde deja su resultado.
    pub result: L,
    /// Quien suelta su marco, si dentro hay algo con limpieza propia (`hooks.rs`).
    pub closer: Option<F>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub types: Vec<TyDef>,
    pub funcs: Vec<Func>,
    /// `Main`, sin parámetros; devuelve Unit o Result<(), E>.
    pub main: F,
    /// `ReportOf` de `std/prelude.n`: el texto de un código de error que sale del programa.
    pub report: F,
    pub foreign: Vec<Foreign>,
    pub links: Vec<Link>,
    /// (nombre, texto) por índice de `Loc::file`.
    pub files: Vec<(String, String)>,
    /// Reparte tareas entre varios hilos.
    pub threads: bool,
    /// El nombre entero de cada tipo declarado, con su módulo; vacío en los demás. Con él se sabe cuál es en otra versión del programa.
    pub names: Vec<String>,
    /// Los `reload.Upgrade`: de qué tipo, a cuál y la función.
    pub upgrades: Vec<(T, T, F)>,
}

/// Función de C ya con tipos concretos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign { pub symbol: String, pub params: Vec<(Mode, T)>, pub ret: T, pub free: Option<String>, /** Los efectos que su contrato dice que no tiene. */ pub mask: u8 }

/// Librería pedida con `@link`, y la carpeta del archivo que la pide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link { pub name: String, pub dir: std::path::PathBuf }

impl Program {
    /// ¿Hay que soltar los valores de este tipo?
    pub fn needs_drop(&self, t: T) -> bool { needs_drop(&self.types, t) }
}

pub fn needs_drop(types: &[TyDef], t: T) -> bool {
    match &types[t as usize] {
        TyDef::Unit | TyDef::Bool | TyDef::Int(_) | TyDef::F32 | TyDef::F64 | TyDef::Slice(_) => false,
        TyDef::Handle { close, .. } => close.is_some(),
        // Un array rompe los ciclos de tipos recursivos, así que esto siempre termina.
        TyDef::String | TyDef::List(_) | TyDef::Resource(_) | TyDef::Gen { .. } | TyDef::Region | TyDef::Regional(_) | TyDef::Raw(_) | TyDef::Shared(_) | TyDef::Future(_) | TyDef::Common(_) | TyDef::Held(_) => true,
        TyDef::Array(e, _) => needs_drop(types, *e),
        TyDef::Struct { fields, close, .. } => *close || fields.iter().any(|(_, t)| needs_drop(types, *t)),
        TyDef::Enum { variants, close, .. } => {
            *close || variants.iter().any(|(_, p)| p.iter().any(|t| needs_drop(types, *t)))
        }
        TyDef::Closure { caps, .. } => {
            caps.iter().any(|(_, m, t)| *m == CapMode::Own && needs_drop(types, *t))
        }
    }
}

/// Tamaño y alineación en memoria, iguales en todos los destinos de 64 bits. El C generado
/// comprueba al compilar que son los suyos.
pub fn layout(types: &[TyDef], t: T) -> (u64, u64) {
    let all = |ts: &mut dyn Iterator<Item = (u64, u64)>| {
        let (mut size, mut align) = (0u64, 1);
        for (s, a) in ts { size = size.next_multiple_of(a) + s; align = align.max(a); }
        (size.next_multiple_of(align), align)
    };
    match &types[t as usize] {
        TyDef::Unit | TyDef::Bool => (1, 1),
        TyDef::Int(k) => (u64::from(k.bits() / 8), u64::from(k.bits() / 8)),
        TyDef::F32 => (4, 4),
        TyDef::F64 | TyDef::Gen { .. } | TyDef::Handle { .. } | TyDef::Region | TyDef::Shared(_) | TyDef::Future(_) | TyDef::Common(_) | TyDef::Held(_) => (8, 8),
        TyDef::String | TyDef::List(_) | TyDef::Raw(_) => (24, 8),
        TyDef::Array(e, n) => { let (s, a) = layout(types, *e); (s * n.max(&1), a) }
        TyDef::Regional(_) => (32, 8),
        TyDef::Resource(_) | TyDef::Slice(_) => (16, 8),
        TyDef::Struct { fields, close, .. } => {
            if fields.is_empty() && !close { return (1, 1); }
            all(&mut close.then_some((1, 1)).into_iter().chain(fields.iter().map(|f| layout(types, f.1))))
        }
        TyDef::Enum { variants, close, .. } => {
            let tag = if variants.len() < 255 { (1, 1) } else { (4, 4) };
            let (mut size, mut align) = (0, 1);
            for (_, p) in variants { let (s, a) = all(&mut p.iter().map(|t| layout(types, *t))); size = size.max(s); align = align.max(a); }
            let body = (size > 0).then(|| (size.next_multiple_of(align), align));
            all(&mut close.then_some((1, 1)).into_iter().chain([tag]).chain(body))
        }
        TyDef::Closure { caps, .. } => {
            if caps.is_empty() { return (1, 1); }
            all(&mut caps.iter().map(|(_, m, t)| if *m == CapMode::Ref { (8, 8) } else { layout(types, *t) }))
        }
    }
}

impl Place {
    fn visit(&self, f: &mut dyn FnMut(&Place, bool)) { f(self, false); self.indexes(f); }
    fn indexes(&self, f: &mut dyn FnMut(&Place, bool)) { for p in &self.proj { if let Proj::Index(o) | Proj::At(o) = p { o.visit(f); } } }
}
impl Opnd {
    fn visit(&self, f: &mut dyn FnMut(&Place, bool)) { if let Opnd::Local(l) = self { f(&Place::local(*l), false); } }
}
impl Inst {
    /// Local que la instrucción escribe entero.
    pub fn dst(&self) -> Option<L> {
        use Inst::*;
        match self {
            Const(l, _) | Copy(l, _) | Take(l, _) | Ref(l, _) | Bin(l, ..) | Un(l, ..) | Cast(l, ..) | Trunc(l, ..) | Eq(l, ..) | Cmp(l, ..)
            | Hash(l, _) | Format(l, _) | Concat(l, _) | MakeStruct(l, _) | MakeEnum(l, ..) | MakeList(l, _) | MakeClosure(l, _)
            | Static(l, _) | Peek(l, _) | Raw(l, ..) | Slice(l, ..) | Gather(l, _) | Wrap(l, ..) | OpenRegion(l, _) | MakeRegional(l, _) | Room(l, ..) | Left(l, _) | MakeFuture(l, ..) | Poll(l, _) | Finish(l, _) | Fetch(l, _) | Lock(l, _) | Last(l, _) | MakeGen(l, _) | Live(l, _) | Alone(l, _) | Tag(l, _) | Call(l, ..) | CallExt(l, ..) | CallC(l, ..) | Next(l, _) | Len(l, _) | Pop(l, _) => Some(*l),
            Store(p, _) if p.proj.is_empty() => Some(p.base),
            _ => None,
        }
    }
    /// Locales que entrega como operando: si su tipo tiene `needs_drop`, quedan vacíos.
    pub fn moves(&self, f: &mut dyn FnMut(L)) {
        use Inst::*;
        let f = &mut |p: &Place, _: bool| f(p.base);
        match self {
            Store(_, o) | Cast(_, o, _) | Trunc(_, o, _) | Ret(o) | Yield(o) | Fault(o) | Push(_, o) | OpenRegion(_, o) | Room(_, _, o) | Fetch(_, o) => o.visit(f),
            Keep(a, b) | Slice(_, _, a, b) => { a.visit(f); b.visit(f); }
            Raw(_, _, _, v) | MakeStruct(_, v) | MakeEnum(_, _, v) | MakeList(_, v) => for o in v { o.visit(f); },
            MakeClosure(_, a) | MakeGen(_, a) | MakeFuture(_, _, a, _) | Call(_, _, a) | CallExt(_, _, a) | CallC(_, _, a) => for a in a { if let Arg::Val(o) = a { o.visit(f); } },
            _ => {}
        }
    }
    /// Lugares que usa; el segundo dato dice si solo escribe en él. No cuenta `Drop`, que
    /// vale para un lugar vacío.
    pub fn places(&self, f: &mut dyn FnMut(&Place, bool)) {
        use Inst::*;
        let args = |a: &[Arg], f: &mut dyn FnMut(&Place, bool)| for a in a { match a { Arg::Val(o) => o.visit(f), Arg::Ref(p) => p.visit(f) } };
        match self {
            Const(..) | Static(..) | Drop(_) | Jump(_) | Runs(..) => {}
            Keep(a, b) => { a.visit(f); b.visit(f); }
            Wrap(_, _, p) | Peek(_, p) | MakeRegional(_, p) | Left(_, p) | Copy(_, p) | Take(_, p) | Ref(_, p) | Hash(_, p) | Format(_, p) | Live(_, p) | Tag(_, p) | Next(_, p) | Len(_, p) | Pop(_, p) | Print(p) | Unique(p) | Alone(_, p) | Poll(_, p) | Finish(_, p) | Lock(_, p) | Last(_, p) => p.visit(f),
            Store(p, o) => { f(p, true); p.indexes(f); o.visit(f); }
            Bin(_, _, a, b, _) => { a.visit(f); b.visit(f); }
            Un(_, _, o, _) | Cast(_, o, _) | Trunc(_, o, _) | Br(o, ..) | Ret(o) | Yield(o) | Fault(o) => o.visit(f),
            Eq(_, a, b) | Cmp(_, a, b) | Extend(a, b) => { a.visit(f); b.visit(f); }
            Gather(_, v) | Concat(_, v) => for p in v { p.visit(f); },
            MakeStruct(_, v) | MakeEnum(_, _, v) | MakeList(_, v) => for o in v { o.visit(f); },
            MakeClosure(_, a) | MakeGen(_, a) | MakeFuture(_, _, a, _) | Call(_, _, a) | CallExt(_, _, a) | CallC(_, _, a) => args(a, f),
            Slice(_, p, a, b) => { p.visit(f); a.visit(f); b.visit(f); }
            Push(p, o) | Room(_, p, o) => { p.visit(f); o.visit(f); }
            Scatter(v, l) => { for p in v { f(p, true); p.indexes(f); } f(&Place::local(*l), false); }
            OpenRegion(_, o) | Fetch(_, o) => o.visit(f),
            Raw(_, op, p, v) => { if let Some(p) = p && !op.of_type() { p.visit(f); } for o in v { o.visit(f); } }
        }
    }
}
