//! Lo que el comprobador apunta para el editor: a qué se refiere cada nombre escrito y de qué
//! tipo es cada cosa. Un genérico se mira con sus parámetros sin resolver, que es como está escrito.
use crate::ast::Span;
use crate::check::Item;
use crate::ir::T;
use std::collections::HashMap;

/// Archivo, principio y final.
pub type Place = (u32, u32, u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Item(Item),
    /// Tipo y campo.
    Field(usize, usize),
}

#[derive(Default)]
pub struct Notes {
    pub names: HashMap<Place, Named>,
    pub types: HashMap<Place, T>,
}

impl Notes {
    // La primera vez manda: la definición se mira antes que sus usos con tipos concretos.
    pub fn name(&mut self, file: u32, s: Span, n: Named) { self.names.entry((file, s.start, s.end)).or_insert(n); }
    pub fn ty(&mut self, file: u32, s: Span, t: T) { self.types.entry((file, s.start, s.end)).or_insert(t); }
}
