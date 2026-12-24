//! Memoria sin iniciar: `RawAllocation` de `std.mem` (D16, C03 a C05).
//!
//! Un bloque tiene un número fijo de sitios, y de cada uno se sabe si guarda un valor. Todo lo que se hace con él se
//! comprueba, también en un ejecutable optimizado: meter un valor donde ya hay uno, sacarlo o mirarlo donde no lo hay
//! y devolver un bloque con valores dentro son fallos. Aquí está lo que ven los dos motores; el C es `rt/nx_raw.h`.
use crate::ir::RawOp;
use std::cell::Cell;

/// La operación que hay detrás de una función `@extern` de `std/mem.n`.
pub fn op(name: &str) -> Option<RawOp> {
    Some(match name {
        "mem_none" => RawOp::Empty,
        "mem_reserve" => RawOp::Reserve,
        "mem_resize" => RawOp::Resize,
        "mem_free" => RawOp::Release,
        "mem_capacity" => RawOp::Capacity,
        "mem_is_live" => RawOp::IsLive,
        "mem_filled" => RawOp::Filled,
        "mem_init" => RawOp::Init,
        "mem_take" => RawOp::Take,
        "mem_source" => RawOp::Source,
        "mem_mark" => RawOp::Mark,
        "mem_size" => RawOp::Size,
        "mem_align" => RawOp::Align,
        _ => return None,
    })
}

/// Un bloque del intérprete. `hold` ocupa la misma memoria que ocuparía en un ejecutable, así que se acaba a la vez.
#[derive(Default)]
pub struct Block<V> { slots: Vec<V>, live: Vec<bool>, count: i64, pub cap: i64, pub source: i64, lead: Cell<usize>, hold: Vec<u8> }

impl<V: Default> Block<V> {
    /// Sitio para `cap` valores de `each` bytes. `false`: no lo hay.
    pub fn reserve(&mut self, cap: i64, each: u64) -> bool {
        if cap as u64 > (i64::MAX as u64 / 2) / each { return false; }
        let Ok(()) = self.hold.try_reserve_exact(cap as usize * each as usize) else { return false };
        self.cap = cap;
        true
    }
    /// Pasa a tener `cap` sitios. `Err`: un valor quedaría fuera.
    pub fn resize(&mut self, cap: i64, each: u64) -> Result<bool, String> {
        if let Some(k) = self.live.iter().rposition(|x| *x) && k as i64 >= cap { return Err(format!("el sitio {k} tiene un valor y no cabe en {cap}")); }
        self.hold = vec![];
        let old = self.cap;
        if cap == 0 { (self.cap, self.source) = (0, 0); return Ok(true); }
        if self.reserve(cap, each) { return Ok(true); }
        self.reserve(old, each);
        Ok(false)
    }
    pub fn is_live(&self, i: i64) -> bool { usize::try_from(i).ok().and_then(|i| self.live.get(i)) == Some(&true) }
    /// Cuántos sitios con valor hay seguidos desde el primero.
    pub fn filled(&self) -> i64 {
        let mut n = self.lead.get();
        while self.live.get(n) == Some(&true) { n += 1; }
        self.lead.set(n);
        n as i64
    }
    pub fn count(&self) -> i64 { self.count }
    pub fn get(&mut self, i: i64) -> Result<&mut V, String> {
        if self.is_live(i) { Ok(&mut self.slots[i as usize]) } else { Err(self.empty(i)) }
    }
    /// Un sitio que ya se sabe que tiene valor, aunque se esté cambiando.
    pub fn init(&mut self, i: i64, v: V) -> Result<(), String> {
        if i < 0 || i >= self.cap { return Err(self.empty(i)); }
        if self.is_live(i) { return Err(format!("el sitio {i} ya tiene un valor")); }
        let k = i as usize;
        if k >= self.slots.len() { self.slots.resize_with(k + 1, V::default); self.live.resize(k + 1, false); }
        self.slots[k] = v;
        self.live[k] = true;
        self.count += 1;
        Ok(())
    }
    pub fn take(&mut self, i: i64) -> Result<V, String> {
        if !self.is_live(i) { return Err(self.empty(i)); }
        let k = i as usize;
        self.live[k] = false;
        self.count -= 1;
        self.lead.set(self.lead.get().min(k));
        Ok(std::mem::take(&mut self.slots[k]))
    }
    fn empty(&self, i: i64) -> String {
        if i < 0 || i >= self.cap { format!("sitio {i} fuera del bloque (capacidad {})", self.cap) } else { format!("el sitio {i} está vacío") }
    }
    pub fn each(&mut self) -> impl DoubleEndedIterator<Item = &mut V> { self.slots.iter_mut().zip(&self.live).filter(|x| *x.1).map(|x| x.0) }
}
