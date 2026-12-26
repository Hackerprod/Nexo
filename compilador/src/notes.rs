//! Lo que el comprobador apunta, si se le pide: a qué se refiere cada nombre escrito. Un genérico
//! se mira con sus parámetros sin resolver, que es como está escrito.
use crate::ast::Span;
use crate::check::Item;
use std::collections::HashMap;

/// Archivo, principio y final.
pub type Place = (u32, u32, u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Item(Item),
    /// Tipo y campo.
    Field(usize, usize),
    /// Tipo, variante y dato.
    Data(usize, usize, usize),
}

/// De estos últimos solo se guarda el archivo y el principio.
#[derive(Default)]
pub struct Notes {
    pub names: HashMap<Place, Named>,
    /// `F(nombre: x)`: función y parámetro.
    pub labels: HashMap<(u32, u32), (usize, usize)>,
    /// `Bloque<tamano: 4>`: dueño (`Checker::owners`) y parámetro.
    pub generics: HashMap<(u32, u32), (u32, usize)>,
    /// `T.Item`, `Trait<Item: I64>`: trait y tipo asociado.
    pub assocs: HashMap<(u32, u32), (usize, usize)>,
}

impl Notes {
    // La primera vez manda: la definición se mira antes que sus usos con tipos concretos.
    pub fn name(&mut self, file: u32, s: Span, n: Named) { self.names.entry((file, s.start, s.end)).or_insert(n); }
}
