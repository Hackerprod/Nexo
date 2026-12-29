//! Memoria sin iniciar: `RawAllocation` de `std.mem` (D16, C03 a C05).
//!
//! Un bloque tiene un número fijo de sitios, y de cada uno se sabe si guarda un valor. Todo lo que se hace con él se
//! comprueba, también en un ejecutable optimizado: meter un valor donde ya hay uno, sacarlo o mirarlo donde no lo hay
//! y devolver un bloque con valores dentro son fallos. Aquí está lo que ven los dos motores; el C es `rt/nx_raw.h`.
use crate::ir::RawOp;
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// La operación que hay detrás de una función `@extern` de `std/mem.n`.
pub fn op(name: &str) -> Option<RawOp> {
    Some(match name {
        "mem_none" => RawOp::Empty,
        "mem_reserve" => RawOp::Reserve,
        "mem_resize" => RawOp::Resize,
        "mem_free" => RawOp::Release,
        "mem_capacity" => RawOp::Capacity,
        "mem_try_room" => RawOp::TryRoom,
        "mem_is_live" => RawOp::IsLive,
        "mem_filled" => RawOp::Filled,
        "mem_init" => RawOp::Init,
        "mem_take" => RawOp::Take,
        "mem_source" => RawOp::Source,
        "mem_mark" => RawOp::Mark,
        "mem_size" => RawOp::Size,
        "mem_align" => RawOp::Align,
        "mem_offset" => RawOp::Offset(0),
        "mem_disown" => RawOp::Disown,
        "mem_age" => RawOp::Age,
        "mem_adopt" => RawOp::Adopt,
        "mem_look" => RawOp::Lend(false),
        "mem_open" => RawOp::Lend(true),
        "mem_looked" => RawOp::Return(false),
        "mem_opened" => RawOp::Return(true),
        "atomic_load" => RawOp::AtomLoad,
        "atomic_store" => RawOp::AtomStore,
        "atomic_cas" => RawOp::AtomCas,
        "atomic_add" => RawOp::AtomAdd,
        "atomic_sub" => RawOp::AtomSub,
        "atomic_fence" => RawOp::Fence,
        _ => return None,
    })
}

/// Un bloque del intérprete: el suyo, o uno sin dueño que está viendo.
pub struct Block<V> { own: Inner<V>, seen: Option<NonNull<Inner<V>>> }
impl<V> Default for Block<V> { fn default() -> Self { Block { own: Inner::default(), seen: None } } }
impl<V> Deref for Block<V> {
    type Target = Inner<V>;
    // SAFETY: los de `Loose` no se mueven ni se sueltan mientras alguien los ve, y solo los cambia quien los ve solo.
    fn deref(&self) -> &Inner<V> { match self.seen { Some(p) => unsafe { p.as_ref() }, None => &self.own } }
}
impl<V> DerefMut for Block<V> { fn deref_mut(&mut self) -> &mut Inner<V> { match self.seen { Some(mut p) => unsafe { p.as_mut() }, None => &mut self.own } } }

/// Los bloques sin dueño. Un sitio que queda libre se vuelve a usar con otra edad, y así un número viejo no llega a él.
pub struct Loose<V> { all: Vec<Entry<V>>, free: Vec<usize> }
struct Entry<V> { block: Box<Inner<V>>, age: i64, open: i64, here: bool }
impl<V> Default for Loose<V> { fn default() -> Self { Loose { all: vec![], free: vec![] } } }
pub const GONE: &str = "este bloque ya volvió a tener dueño";
pub const ALONE: &str = "este bloque lo está cambiando alguien";
pub const SEEN: &str = "este bloque lo está mirando alguien";
impl<V> Loose<V> {
    pub fn add(&mut self, b: &mut Block<V>) -> i64 {
        let block = Box::new(std::mem::take(&mut b.own));
        let i = self.free.pop().unwrap_or_else(|| { self.all.push(Entry { block: Box::default(), age: 0, open: 0, here: false }); self.all.len() - 1 });
        let e = &mut self.all[i];
        (e.block, e.here) = (block, true);
        i as i64
    }
    pub fn age(&self, i: i64) -> i64 { self.all[i as usize].age }
    fn at(&mut self, i: i64, age: i64) -> Result<&mut Entry<V>, String> {
        match usize::try_from(i).ok().and_then(|i| self.all.get_mut(i)) { Some(e) if e.here && e.age == age => Ok(e), _ => Err(GONE.into()) }
    }
    pub fn adopt(&mut self, b: &mut Block<V>, i: i64, age: i64) -> Result<(), String> {
        let e = self.at(i, age)?;
        if e.open != 0 { return Err(if e.open < 0 { ALONE } else { SEEN }.into()); }
        b.own = std::mem::take(&mut *e.block);
        (e.age, e.here) = (e.age + 1, false);
        self.free.push(i as usize);
        Ok(())
    }
    pub fn lend(&mut self, b: &mut Block<V>, i: i64, age: i64, edit: bool) -> Result<(), String> {
        let e = self.at(i, age)?;
        if e.open < 0 { return Err(ALONE.into()); }
        if edit && e.open > 0 { return Err(SEEN.into()); }
        e.open = if edit { -1 } else { e.open + 1 };
        // Quien lo cambia se lo lleva mientras tanto, y puede hasta poner otro en su lugar.
        if edit { b.own = std::mem::take(&mut *e.block); } else { b.seen = Some(NonNull::from(&mut *e.block)); }
        Ok(())
    }
    pub fn back(&mut self, b: &mut Block<V>, i: i64, edit: bool) {
        let e = &mut self.all[i as usize];
        if edit { *e.block = std::mem::take(&mut b.own); }
        b.seen = None;
        e.open = if edit { 0 } else { e.open - 1 };
    }
}

/// `hold` ocupa la misma memoria que ocuparía en un ejecutable, así que se acaba a la vez.
pub struct Inner<V> { slots: Vec<V>, live: Vec<bool>, count: i64, pub cap: i64, pub source: i64, lead: AtomicUsize, hold: Vec<u8> }
impl<V> Default for Inner<V> { fn default() -> Self { Inner { slots: vec![], live: vec![], count: 0, cap: 0, source: 0, lead: AtomicUsize::new(0), hold: vec![] } } }

impl<V: Default> Inner<V> {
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
        let mut n = self.lead.load(Relaxed);
        while self.live.get(n) == Some(&true) { n += 1; }
        self.lead.store(n, Relaxed);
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
        let lead = self.lead.get_mut();
        *lead = (*lead).min(k);
        Ok(std::mem::take(&mut self.slots[k]))
    }
    /// ¿Tienen valor todos los sitios de `a` a `z`, sin incluirlo?
    pub fn span(&self, a: i64, z: i64) -> Result<(), String> {
        if a < 0 || z < a || z > self.cap { return Err(format!("porción {a}..<{z} fuera del bloque (capacidad {})", self.cap)); }
        match (a..z).find(|i| !self.is_live(*i)) { Some(i) => Err(self.empty(i)), None => Ok(()) }
    }
    pub fn first(&mut self) -> *mut V { self.slots.as_mut_ptr() }
    fn empty(&self, i: i64) -> String {
        if i < 0 || i >= self.cap { format!("sitio {i} fuera del bloque (capacidad {})", self.cap) } else { format!("el sitio {i} está vacío") }
    }
    pub fn each(&mut self) -> impl DoubleEndedIterator<Item = &mut V> { self.slots.iter_mut().zip(&self.live).filter(|x| *x.1).map(|x| x.0) }
}
