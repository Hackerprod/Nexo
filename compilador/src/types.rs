//! Tipos del comprobador. Los índices coinciden con los de `ir::Program::types`.
use crate::ast::{Mode, With};
use crate::check::RBound;
use crate::ir::{IntKind, T};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    /// Expresión que no termina normalmente.
    Never,
    Unit,
    Bool,
    Int(IntKind),
    F32,
    F64,
    String,
    List(T),
    Adt(usize, Vec<T>),
    Closure(usize),
    Gen(u32, T),
    /// Una llamada a una función `async` que dará un `T`. `true`: tiene prestado algo de quien la hizo. Con contrato, `(Future<T> with { … })`,
    /// es una cualquiera que lo cumpla; sin él no se sabe qué hace, si no es la que se acaba de llamar aquí.
    Future(T, bool, Option<Pledge>),
    Resource(&'static str),
    /// Un `Mutex` abierto con `with … as`, hasta el final del bloque.
    Held(T),
    /// Parámetro `idx` de la declaración genérica `owner`.
    Param(u32, u32),
    /// Tipo asociado `idx` del trait `tr` para `base`, que todavía es un parámetro.
    Assoc { base: T, tr: u32, args: Vec<T>, idx: u32 },
    /// El de una `region` abierta. Cada una tiene el suyo: así nada suyo encaja fuera. 0: una
    /// cualquiera, dentro de una función que sirve para todas.
    Region(u32),
    /// Valor de un parámetro constante, con su tipo.
    Val(T, i128),
    /// `dyn (…)`: un valor de cualquier tipo que cumpla estas cotas (`dynamic.rs`).
    Dyn(Vec<RBound>),
}

/// Los efectos que un trabajo `async` promete no tener al prepararlo, al avanzar, al cancelarlo y al soltarlo sin empezar (D12 §4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pledge { pub create: u8, pub resume: u8, pub cancel: u8, pub drop: u8 }
impl Pledge {
    pub fn of(w: &With) -> Self {
        let of = |n: &str| w.ops.iter().find(|o| o.0.name == n).map_or(0, |o| crate::own::bits(&o.1));
        Self { create: of("create"), resume: of("resume"), cancel: of("cancel"), drop: of("drop") }
    }
    pub fn each(self) -> [(&'static str, u8); 4] { [("create", self.create), ("resume", self.resume), ("cancel", self.cancel), ("drop", self.drop)] }
    /// Como se escribe, con las cuatro.
    pub fn text(self) -> String { format!("with {{{}}}", self.each().map(|(n, m)| format!("{n}({})", crate::own::words(crate::own::ALL & !m))).join(", ")) }
}

pub const NEVER: T = 0;
pub const UNIT: T = 1;
pub const BOOL: T = 2;
pub const I64: T = 3;
pub const U64: T = 4;
pub const F64: T = 5;
pub const STRING: T = 6;

pub struct Types { /** `Slice`, del preámbulo. */ pub slice: Option<usize>, pub list: Vec<Ty>, map: HashMap<Ty, T>, depth: Vec<u16>, size: Vec<u32> }

const MAX_DEPTH: u16 = 60;
const MAX_SIZE: u32 = 2000;

impl Types {
    pub fn new() -> Self {
        let mut s = Self { slice: None, list: vec![], map: HashMap::new(), depth: vec![], size: vec![] };
        for t in [Ty::Never, Ty::Unit, Ty::Bool, Ty::Int(IntKind::I64), Ty::Int(IntKind::U64), Ty::F64, Ty::String] { s.add(t); }
        s
    }
    pub fn add(&mut self, t: Ty) -> T {
        if let Some(i) = self.map.get(&t) { return *i; }
        let i = self.list.len() as T;
        let d = |x: &T| self.depth[*x as usize];
        self.depth.push(1 + match &t { Ty::List(e) | Ty::Gen(_, e) | Ty::Future(e, ..) | Ty::Held(e) => d(e), Ty::Adt(_, a) => a.iter().map(d).max().unwrap_or(0), Ty::Assoc { base, .. } => d(base), Ty::Dyn(b) => b.iter().flat_map(RBound::types).map(|x| d(&x)).max().unwrap_or(0), _ => 0 });
        let z = |x: &T| self.size[*x as usize];
        self.size.push(1u32.saturating_add(match &t { Ty::List(e) | Ty::Gen(_, e) | Ty::Future(e, ..) | Ty::Held(e) => z(e), Ty::Adt(_, a) => a.iter().map(z).fold(0, u32::saturating_add), Ty::Assoc { base, .. } => z(base), Ty::Dyn(b) => b.iter().flat_map(RBound::types).map(|x| z(&x)).fold(0, u32::saturating_add), _ => 0 }));
        self.list.push(t.clone());
        self.map.insert(t, i);
        i
    }
    pub fn get(&self, t: T) -> &Ty { &self.list[t as usize] }
    pub fn is_slice(&self, t: T) -> bool { matches!(self.get(t), Ty::Adt(a, _) if Some(*a) == self.slice) }
    /// Tipo que crece sin fin al desplegarse.
    pub fn too_deep(&self, t: T) -> bool { self.depth[t as usize] > MAX_DEPTH || self.size[t as usize] > MAX_SIZE }
    /// Demasiado largo para enseñarlo en un mensaje.
    pub fn is_huge(&self, t: T) -> bool { self.size[t as usize] > 40 }
    /// Se pasa y se lee por valor.
    pub fn scalar(&self, t: T) -> bool {
        matches!(self.get(t), Ty::Never | Ty::Unit | Ty::Bool | Ty::Int(_) | Ty::F32 | Ty::F64)
    }
    pub fn is_int(&self, t: T) -> bool { matches!(self.get(t), Ty::Int(_)) }
    pub fn is_float(&self, t: T) -> bool { matches!(self.get(t), Ty::F32 | Ty::F64) }
    pub fn is_num(&self, t: T) -> bool { self.is_int(t) || self.is_float(t) }

    fn mentions(&self, t: T, owner: u32) -> bool {
        match self.get(t) {
            Ty::Param(o, _) => *o == owner,
            Ty::List(e) | Ty::Future(e, ..) | Ty::Held(e) => self.mentions(*e, owner),
            Ty::Adt(_, a) => a.iter().any(|x| self.mentions(*x, owner)),
            Ty::Assoc { base, args, .. } => self.mentions(*base, owner) || args.iter().any(|x| self.mentions(*x, owner)),
            Ty::Dyn(b) => b.iter().flat_map(RBound::types).any(|x| self.mentions(x, owner)),
            _ => false,
        }
    }
    pub fn has_param(&self, t: T) -> bool {
        match self.get(t) {
            Ty::Param(..) | Ty::Assoc { .. } => true,
            Ty::List(e) | Ty::Future(e, ..) | Ty::Held(e) => self.has_param(*e),
            Ty::Adt(_, a) => a.iter().any(|x| self.has_param(*x)),
            Ty::Dyn(b) => b.iter().flat_map(RBound::types).any(|x| self.has_param(x)),
            _ => false,
        }
    }
    /// Resuelve los parámetros de `owner` que aparecen en `pat` comparándolo con `actual`.
    pub fn unify(&self, pat: T, actual: T, owner: u32, sol: &mut [Option<T>]) -> bool {
        match (self.get(pat), self.get(actual)) {
            (Ty::Param(o, i), _) if *o == owner => {
                let slot = &mut sol[*i as usize];
                match slot { Some(s) => *s == actual, None => { *slot = Some(actual); true } }
            }
            // Una función genérica que se llama a sí misma: el parámetro sale igual, y también hay que apuntarlo.
            _ if pat == actual && !self.mentions(pat, owner) => true,
            // No se puede despejar: se comprueba después de sustituir.
            (Ty::Assoc { base, .. }, _) if self.mentions(*base, owner) => true,
            (Ty::List(a), Ty::List(b)) => self.unify(*a, *b, owner, sol),
            (Ty::Future(a, ..), Ty::Future(b, ..)) => self.unify(*a, *b, owner, sol),
            (Ty::Adt(d, a), Ty::Adt(e, b)) if d == e => a.iter().zip(b).all(|(x, y)| self.unify(*x, *y, owner, sol)),
            (Ty::Dyn(a), Ty::Dyn(b)) if a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same_shape(y)) => {
                a.iter().flat_map(RBound::types).zip(b.iter().flat_map(RBound::types)).all(|(x, y)| self.unify(x, y, owner, sol))
            }
            _ => false,
        }
    }
}

impl RBound {
    /// Los tipos que nombra, siempre en el mismo orden.
    pub fn types(&self) -> Vec<T> {
        match self {
            Self::Cap(_) => vec![],
            Self::Trait(_, a, eqs) => a.iter().copied().chain(eqs.iter().map(|e| e.1)).collect(),
            Self::Call { params, ret, .. } => params.iter().map(|p| p.1).chain([*ret]).collect(),
        }
    }
    /// La misma cota con otros tipos. `None` si alguno falta.
    pub fn map(&self, f: &mut dyn FnMut(T) -> Option<T>) -> Option<Self> {
        Some(match self {
            Self::Cap(c) => Self::Cap(*c),
            Self::Trait(t, a, eqs) => Self::Trait(*t, a.iter().map(|x| f(*x)).collect::<Option<_>>()?, eqs.iter().map(|(i, x)| Some((*i, f(*x)?))).collect::<Option<_>>()?),
            Self::Call { calls, params, ret, mask, rest, flow } => Self::Call { flow: flow.clone(), mask: *mask, rest: *rest, calls: *calls, params: params.iter().map(|(m, t)| Some((*m, f(*t)?))).collect::<Option<_>>()?, ret: f(*ret)? },
        })
    }
    fn same_shape(&self, o: &Self) -> bool {
        match (self, o) {
            (Self::Cap(a), Self::Cap(b)) => a == b,
            (Self::Trait(a, x, e), Self::Trait(b, y, g)) => a == b && x.len() == y.len() && e.iter().map(|e| e.0).eq(g.iter().map(|e| e.0)),
            (Self::Call { calls: a, params: x, mask: m, flow: f, .. }, Self::Call { calls: b, params: y, mask: n, flow: g, .. }) => {
                let modes = |p: &[(Mode, T)]| p.iter().map(|p| p.0).collect::<Vec<_>>();
                a == b && m == n && f == g && modes(x) == modes(y)
            }
            _ => false,
        }
    }
}
