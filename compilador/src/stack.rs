//! Hilos con pila de sobra: el comprobador es recursivo, y soltar un dato muy hondo también.
use std::io;
use std::sync::{Arc, Mutex};
use std::thread::{Builder, JoinHandle};

/// Lo que se pide, con lo que tiene que quedar libre además; y si no lo hay, con qué se conforma. La menor deja sitio de sobra al código más anidado que se acepta, que cabe en 16 MiB.
/// Solo se reserva: la memoria se gasta al usarla.
const SIZES: [(usize, usize); 3] = [(1 << 30, 1 << 28), (1 << 28, 1 << 28), (1 << 26, 1 << 26)];

/// ¿Queda sitio para lo demás? Con un límite de memoria, una pila que se lo lleva todo no sirve. En Windows pedirla ya la gasta, y no hay `ulimit`.
fn room(rest: usize) -> Option<Vec<u8>> { let mut v = vec![]; if !cfg!(windows) { v.try_reserve_exact(rest).ok()?; } Some(v) }

/// Hace `work` en un hilo con la pila más grande que se pueda.
pub fn deep<X: Send + 'static>(work: impl FnOnce() -> X + Send + 'static) -> io::Result<JoinHandle<X>> {
    // Un intento fallido se queda con lo que se le da.
    let work = Arc::new(Mutex::new(Some(work)));
    let mut last = None;
    for (size, rest) in SIZES {
        let Some(_room) = room(rest) else { continue };
        let mine = work.clone();
        match Builder::new().stack_size(size).spawn(move || { let f = mine.lock().unwrap().take().unwrap(); f() }) {
            Ok(t) => return Ok(t),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or(io::ErrorKind::OutOfMemory.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_does_the_work() {
        let moved = String::from("hecho");
        assert_eq!(super::deep(move || moved + "!").unwrap().join().unwrap(), "hecho!");
    }
}
