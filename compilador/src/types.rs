//! Tipos del comprobador. Los índices coinciden con los de `ir::Program::types`.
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
    Array(T),
    Adt(usize, Vec<T>),
    Closure(usize),
    Gen(u32, T),
    Resource(&'static str),
    /// Parámetro `idx` de la declaración genérica `owner`.
    Param(u32, u32),
    /// Tipo asociado `idx` del trait `tr` para `base`, que todavía es un parámetro.
    Assoc { base: T, tr: u32, args: Vec<T>, idx: u32 },
    /// El de una `region` abierta. Cada una tiene el suyo: así nada suyo encaja fuera. 0: una
    /// cualquiera, dentro de una función que sirve para todas.
    Region(u32),
    /// Valor de un parámetro constante, con su tipo.
    Val(T, i128),
}

pub const NEVER: T = 0;
pub const UNIT: T = 1;
pub const BOOL: T = 2;
pub const I64: T = 3;
pub const U64: T = 4;
pub const F64: T = 5;
pub const STRING: T = 6;

pub struct Types { pub list: Vec<Ty>, map: HashMap<Ty, T>, depth: Vec<u16>, size: Vec<u32> }

const MAX_DEPTH: u16 = 60;
const MAX_SIZE: u32 = 2000;

impl Types {
    pub fn new() -> Self {
        let mut s = Self { list: vec![], map: HashMap::new(), depth: vec![], size: vec![] };
        for t in [Ty::Never, Ty::Unit, Ty::Bool, Ty::Int(IntKind::I64), Ty::Int(IntKind::U64), Ty::F64, Ty::String] { s.add(t); }
        s
    }
    pub fn add(&mut self, t: Ty) -> T {
        if let Some(i) = self.map.get(&t) { return *i; }
        let i = self.list.len() as T;
        let d = |x: &T| self.depth[*x as usize];
        self.depth.push(1 + match &t { Ty::Array(e) | Ty::Gen(_, e) => d(e), Ty::Adt(_, a) => a.iter().map(d).max().unwrap_or(0), Ty::Assoc { base, .. } => d(base), _ => 0 });
        let z = |x: &T| self.size[*x as usize];
        self.size.push(1u32.saturating_add(match &t { Ty::Array(e) | Ty::Gen(_, e) => z(e), Ty::Adt(_, a) => a.iter().map(z).fold(0, u32::saturating_add), Ty::Assoc { base, .. } => z(base), _ => 0 }));
        self.list.push(t.clone());
        self.map.insert(t, i);
        i
    }
    pub fn get(&self, t: T) -> &Ty { &self.list[t as usize] }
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
            Ty::Array(e) => self.mentions(*e, owner),
            Ty::Adt(_, a) => a.iter().any(|x| self.mentions(*x, owner)),
            Ty::Assoc { base, args, .. } => self.mentions(*base, owner) || args.iter().any(|x| self.mentions(*x, owner)),
            _ => false,
        }
    }
    pub fn has_param(&self, t: T) -> bool {
        match self.get(t) {
            Ty::Param(..) | Ty::Assoc { .. } => true,
            Ty::Array(e) => self.has_param(*e),
            Ty::Adt(_, a) => a.iter().any(|x| self.has_param(*x)),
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
            _ if pat == actual => true,
            // No se puede despejar: se comprueba después de sustituir.
            (Ty::Assoc { base, .. }, _) if self.mentions(*base, owner) => true,
            (Ty::Array(a), Ty::Array(b)) => self.unify(*a, *b, owner, sol),
            (Ty::Adt(d, a), Ty::Adt(e, b)) if d == e => a.iter().zip(b).all(|(x, y)| self.unify(*x, *y, owner, sol)),
            _ => false,
        }
    }
}
