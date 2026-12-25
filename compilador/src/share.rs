//! Un valor que tienen varios, con su cuenta. Es el `Rc` de siempre, y vale también entre hilos: en cuanto este proceso ejecuta un
//! programa que reparte tareas entre ellos, las cuentas pasan a ser atómicas y ya no dejan de serlo. Los demás programas no lo pagan.
//! `rt/nx_core.h` hace lo mismo con `NX_THREADS`, y ahí se decide al compilar.
use std::ops::Deref;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*, fence};

static MANY: AtomicBool = AtomicBool::new(false);
/// Desde ahora puede haber varios hilos. Lo que ya existe lo tiene solo este, y al crear otro lo ve como está.
pub fn many() { MANY.store(true, SeqCst); }

struct Inner<X> { count: AtomicUsize, value: X }
pub struct Rc<X>(NonNull<Inner<X>>);
// SAFETY: como `Arc`. Con más de un hilo, la cuenta solo se toca con operaciones atómicas.
unsafe impl<X: Send + Sync> Send for Rc<X> {}
unsafe impl<X: Send + Sync> Sync for Rc<X> {}

impl<X> Rc<X> {
    pub fn new(value: X) -> Self { Rc(NonNull::from(Box::leak(Box::new(Inner { count: AtomicUsize::new(1), value })))) }
    // SAFETY: vive mientras quede alguien, y este es uno.
    fn inner(&self) -> &Inner<X> { unsafe { self.0.as_ref() } }
    pub fn strong_count(x: &Self) -> usize { x.inner().count.load(Acquire) }
    pub fn get_mut(x: &mut Self) -> Option<&mut X> {
        // SAFETY: no lo tiene nadie más, y `x` está prestado entero.
        (Self::strong_count(x) == 1).then(|| unsafe { &mut x.0.as_mut().value })
    }
    /// ¿Era el último? Quien lo sea tiene que soltar el valor.
    fn leave(&self) -> bool {
        let count = &self.inner().count;
        if !MANY.load(Relaxed) { let n = count.load(Relaxed) - 1; count.store(n, Relaxed); return n == 0; }
        if count.fetch_sub(1, Release) != 1 { return false; }
        fence(Acquire);
        true
    }
    /// El valor, si nadie más lo tiene.
    pub fn into_inner(x: Self) -> Option<X> {
        let last = x.leave();
        let at = x.0;
        std::mem::forget(x);
        // SAFETY: era el último: salió de `Box::leak` y nadie más llega a él.
        last.then(|| unsafe { Box::from_raw(at.as_ptr()) }.value)
    }
}
impl<X: Clone> Rc<X> {
    pub fn make_mut(x: &mut Self) -> &mut X {
        if Self::strong_count(x) != 1 { *x = Rc::new(X::clone(x)); }
        // SAFETY: es el único.
        unsafe { &mut x.0.as_mut().value }
    }
}
impl<X> Deref for Rc<X> { type Target = X; #[inline(always)] fn deref(&self) -> &X { &self.inner().value } }
impl<X> Clone for Rc<X> {
    #[inline(always)]
    fn clone(&self) -> Self {
        let count = &self.inner().count;
        if MANY.load(Relaxed) { count.fetch_add(1, Relaxed); } else { count.store(count.load(Relaxed) + 1, Relaxed); }
        Rc(self.0)
    }
}
impl<X> Drop for Rc<X> {
    #[inline(always)]
    // SAFETY: era el último: salió de `Box::leak` y nadie más llega a él.
    fn drop(&mut self) { if self.leave() { drop(unsafe { Box::from_raw(self.0.as_ptr()) }); } }
}
impl<X: Default> Default for Rc<X> { fn default() -> Self { Rc::new(X::default()) } }
impl<X: PartialEq> PartialEq for Rc<X> { fn eq(&self, other: &Self) -> bool { self.0 == other.0 || **self == **other } }
impl<X: std::fmt::Debug> std::fmt::Debug for Rc<X> { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { (**self).fmt(f) } }
impl<X: std::fmt::Display> std::fmt::Display for Rc<X> { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { (**self).fmt(f) } }
