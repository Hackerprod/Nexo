//! `--times`: cuánto tarda cada parte de una compilación, y la memoria que llegó a usar.
//! Cada momento cuenta en una sola parte, la última que se abrió; al cerrarla sigue la de antes.
use std::cell::RefCell;
use std::fmt::Write;
use std::time::{Duration, Instant};

struct Clock { now: &'static str, since: Instant, parts: Vec<(&'static str, Duration)> }
thread_local! { static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) }; }

impl Clock {
    fn turn(&mut self, to: &'static str) -> &'static str {
        let (from, time) = (self.now, self.since.elapsed());
        match self.parts.iter_mut().find(|p| p.0 == from) { Some(p) => p.1 += time, None => self.parts.push((from, time)) }
        (self.now, self.since) = (to, Instant::now());
        from
    }
}

/// Desde ahora se cuenta, en este hilo.
pub fn start() { CLOCK.set(Some(Clock { now: "arrancar", since: Instant::now(), parts: vec![] })); }

/// Una parte abierta. Se cierra sola.
#[must_use]
pub struct Part(Option<&'static str>);
pub fn part(name: &'static str) -> Part { Part(CLOCK.with_borrow_mut(|c| c.as_mut().map(|c| c.turn(name)))) }
impl Drop for Part { fn drop(&mut self) { if let Some(before) = self.0 { CLOCK.with_borrow_mut(|c| if let Some(c) = c { c.turn(before); }) } } }
/// ¿Se está contando?
pub fn on() -> bool { CLOCK.with_borrow(Option::is_some) }

/// Una línea por parte, `nombre: 12.3 ms`; luego el total y la memoria.
pub fn report() -> String {
    let Some(mut c) = CLOCK.take() else { return String::new() };
    c.turn("");
    let mut out = String::new();
    let mut line = |name: &str, d: Duration| { let _ = writeln!(out, "  {name}: {:.1} ms", d.as_secs_f64() * 1e3); };
    for (name, time) in &c.parts { if *time >= Duration::from_micros(50) { line(name, *time); } }
    line("total", c.parts.iter().map(|p| p.1).sum());
    let (own, others) = memory();
    if own > 0 { let _ = writeln!(out, "  memoria de nexo: {} MB", own >> 20); }
    // Lo que se lanza empieza con el tamaño de quien lo lanza: si no lo pasó, no se sabe cuánto ocupó.
    if others > own { let _ = writeln!(out, "  memoria del compilador de C: {} MB", others >> 20); }
    out
}

/// Lo más que ocupó este proceso, y el mayor de los que lanzó. 0: no se sabe.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn memory() -> (u64, u64) {
    // struct rusage: dos `timeval` y catorce `long`; el primero es `ru_maxrss`, en KiB, y en macOS en bytes.
    const UNIT: u64 = if cfg!(target_os = "macos") { 1 } else { 1024 };
    unsafe extern "C" { fn getrusage(who: i32, usage: *mut i64) -> i32; }
    let peak = |who| { let mut u = [0i64; 18]; if unsafe { getrusage(who, u.as_mut_ptr()) } == 0 { u[4] as u64 * UNIT } else { 0 } };
    (peak(0), peak(-1))
}
#[cfg(windows)]
fn memory() -> (u64, u64) {
    unsafe extern "system" { fn GetCurrentProcess() -> *mut std::ffi::c_void; }
    (process(unsafe { GetCurrentProcess() }).map_or(0, |(_, peak)| peak), 0)
}
/// La memoria reservada por un proceso abierto, y lo más que ocupó.
#[cfg(windows)]
pub fn process(handle: *mut std::ffi::c_void) -> Option<(u64, u64)> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters { size: u32, faults: u32, peak_set: usize, set: usize, quotas: [usize; 4], used: usize, peak: usize }
    #[link(name = "kernel32")]
    unsafe extern "system" { fn K32GetProcessMemoryInfo(process: *mut std::ffi::c_void, out: *mut Counters, size: u32) -> i32; }
    let size = size_of::<Counters>() as u32;
    let mut out = Counters { size, ..Default::default() };
    // SAFETY: `out` mide lo que se dice, y un proceso que no vale solo da un error.
    let ok = unsafe { K32GetProcessMemoryInfo(handle, &mut out, size) };
    (ok != 0).then_some((out.used as u64, out.peak_set as u64))
}
/// La memoria que macOS le cuenta a un proceso, la misma que enseña el Monitor de Actividad.
#[cfg(target_os = "macos")]
pub fn process(id: u32) -> Option<u64> {
    // struct rusage_info_v0: 16 bytes de identidad y diez números de 64 bits; el octavo es `ri_phys_footprint`.
    unsafe extern "C" { fn proc_pid_rusage(pid: i32, flavor: i32, out: *mut u64) -> i32; }
    let mut out = [0u64; 12];
    // SAFETY: `out` mide lo que la versión 0, que es la que se pide.
    (unsafe { proc_pid_rusage(id as i32, 0, out.as_mut_ptr()) } == 0).then_some(out[9])
}
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn memory() -> (u64, u64) { (0, 0) }
