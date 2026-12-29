//! Funciones externas de `std/*.n` para el intérprete. `rt/nx_std.h` tiene las
//! mismas en C; las dos deben dar el mismo resultado, y `tests/biblioteca.rs` lo
//! comprueba. Una externa que puede fallar devuelve un código (0 = bien) y deja el
//! valor en un parámetro `edit`.
use crate::net;
use crate::share::Rc;
use std::fs;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read as _, BufRead, BufReader, BufWriter, IsTerminal, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Valor que cruza entre el intérprete y una externa.
#[derive(Clone, Debug, PartialEq)]
pub enum Ext {
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    Strs(Vec<Rc<String>>),
    Ints(Vec<i64>),
    Bytes(Vec<u8>),
    /// Recurso: número (0 = vacío) y etiqueta.
    Res(i64, i64),
}

/// Un parámetro `edit` se cambia dentro de `args`; quien llama lo escribe de vuelta.
pub type ExtFn = fn(&mut [Ext], &mut Host) -> Ext;

/// Códigos de error. `GONE` no es un fallo: otro hilo se llevó esa línea.
pub mod code {
    pub const GONE: i64 = 1;
    /// `app.Fail(mensaje)`.
    pub const APP: i64 = -1;
    /// `cli.Exit` y lo que escribe `cli`: el programa acaba con su propio código.
    pub const CONSOLE_READ: i64 = -9001;
    pub const CONSOLE_WRITE: i64 = -9002;
    pub const PARSE_SYNTAX: i64 = -9101;
    pub const PARSE_RANGE: i64 = -9102;
    pub const NOT_UTF8: i64 = -9120;
    pub const NOT_FOUND: i64 = -9201;
    pub const DENIED: i64 = -9202;
    pub const EXISTS: i64 = -9203;
    pub const IS_DIR: i64 = -9204;
    pub const NOT_DIR: i64 = -9205;
    pub const BAD_PATH: i64 = -9206;
    pub const DISK_FULL: i64 = -9207;
    pub const NOT_EMPTY: i64 = -9208;
    pub const IN_USE: i64 = -9209;
    pub const CLOSED: i64 = -9210;
    pub const OTHER_FILE: i64 = -9299;
    /// No hay nada que esperar aquí: se vuelve a llamar igual cuando se pueda.
    pub const LATER: i64 = -9500;
    pub const BAD_ADDRESS: i64 = -9501;
    pub const NO_HOST: i64 = -9502;
    pub const REFUSED: i64 = -9503;
    pub const TIMEOUT: i64 = -9504;
    pub const CUT: i64 = -9505;
    pub const PORT_IN_USE: i64 = -9506;
    pub const TOO_LONG: i64 = -9507;
    pub const PORT_DENIED: i64 = -9508;
    pub const NOT_LOCAL: i64 = -9509;
    pub const UNREACHABLE: i64 = -9510;
    /// Las pruebas no usan la red si no se pide.
    pub const NO_NET: i64 = -9511;
    pub const NO_TLS: i64 = -9520;
    pub const CERT_DATE: i64 = -9521;
    pub const CERT_NAME: i64 = -9522;
    pub const CERT_UNKNOWN: i64 = -9523;
    pub const CERT_BAD: i64 = -9524;
    pub const TLS_REFUSED: i64 = -9525;
    pub const BAD_IDENTITY: i64 = -9526;
    pub const BAD_ROOTS: i64 = -9527;
    pub const OTHER_NET: i64 = -9599;
}

macro_rules! externs {
    ($($name:literal => $body:expr;)*) => {
        pub fn lookup(name: &str) -> Option<ExtFn> {
            Some(match name { $($name => $body,)* _ => return None })
        }
        pub const NAMES: &[&str] = &[$($name),*];
    };
}

externs! {
    // Texto. Los índices son bytes; std/text.n comprueba rangos y fronteras.
    "text_is_utf8" => |a, _| { let Ext::Bytes(bytes) = &a[0] else { bad("Bytes") }; Ext::Bool(std::str::from_utf8(bytes).is_ok()) };
    "text_byte_len" => |a, _| Ext::Int(s(a, 0).len() as i64);
    "text_byte_at" => |a, _| {
        let at = usize::try_from(i(a, 1)).ok();
        Ext::Int(at.and_then(|at| s(a, 0).as_bytes().get(at)).map_or(-1, |b| i64::from(*b)))
    };
    // Ocho bytes como un número, con el primero abajo. Los que caen fuera son ceros.
    "text_word_at" => |a, _| {
        let mut word = [0; 8];
        let rest = usize::try_from(i(a, 1)).ok().and_then(|at| s(a, 0).as_bytes().get(at..)).unwrap_or(&[]);
        let n = rest.len().min(8);
        word[..n].copy_from_slice(&rest[..n]);
        Ext::Int(i64::from_le_bytes(word))
    };
    "text_find_byte" => |a, _| {
        let from = usize::try_from(i(a, 2)).unwrap_or(usize::MAX);
        let all = s(a, 0).as_bytes();
        let end = usize::try_from(i(a, 3)).unwrap_or(0).min(all.len());
        let hit = u8::try_from(i(a, 1)).ok().and_then(|byte| seek(all.get(from..end)?, byte));
        Ext::Int(hit.map_or(-1, |at| (at + from) as i64))
    };
    // Los cortos van en el valor en un ejecutable: aquí, como si fueran.
    "text_held" => |a, _| { let Ext::Str(s) = &a[0] else { bad("String") }; Ext::Int(if s.capacity() <= 23 { 0 } else { s.capacity() as i64 }) };
    "text_slice" => |a, _| {
        let range = usize::try_from(i(a, 1)).unwrap_or(usize::MAX)..usize::try_from(i(a, 2)).unwrap_or(0);
        string(s(a, 0).get(range).unwrap_or(""))
    };
    "text_append" => |a, _| {
        let other = str_rc(a, 1);
        let Ext::Str(target) = &mut a[0] else { bad("String") };
        Rc::make_mut(target).push_str(&other);
        Ext::Unit
    };
    "text_room" => |a, host| {
        let more = usize::try_from(i(a, 1)).unwrap_or(0);
        let Ext::Str(target) = &mut a[0] else { bad("String") };
        if Rc::make_mut(target).try_reserve_exact(more).is_err() { host.out_of_memory(); }
        Ext::Unit
    };
    "text_to_bytes" => |a, _| Ext::Bytes(s(a, 0).as_bytes().to_vec());
    "bytes_append" => |a, _| {
        let (text, from, to) = (str_rc(a, 1), i(a, 2) as usize, i(a, 3) as usize);
        let Ext::Bytes(out) = &mut a[0] else { bad("Bytes") };
        out.extend_from_slice(&text.as_bytes()[from..to]);
        Ext::Unit
    };
    "text_add_bytes" => |a, _| {
        let [Ext::Str(target), Ext::Bytes(bytes)] = a else { bad("String y Bytes") };
        let Ok(part) = std::str::from_utf8(bytes) else { return Ext::Bool(false) };
        Rc::make_mut(target).push_str(part);
        Ext::Bool(true)
    };
    "spot_find" => |_, _| unreachable!("memoria por su dirección");
    "spot_call" => |_, _| unreachable!("memoria por su dirección");
    "spot_try" => |_, _| unreachable!("memoria por su dirección");
    "spot_said" => |_, _| unreachable!("memoria por su dirección");
    "spot_late" => |_, _| unreachable!("memoria por su dirección");
    "spot_left" => |_, _| unreachable!("memoria por su dirección");
    "spot_add" => |_, _| unreachable!("memoria por su dirección");
    "spot_offline" => |_, _| unreachable!("memoria por su dirección");
    "spot_commit" => |_, _| unreachable!("memoria por su dirección");
    "spot_reserve" => |_, _| unreachable!("memoria por su dirección");
    "spot_unreserve" => |_, _| unreachable!("memoria por su dirección");
    "spot_args" => |_, _| unreachable!("memoria por su dirección");
    "spot_host" => |_, _| unreachable!("memoria por su dirección");
    "spot_mark" => |_, _| unreachable!("memoria por su dirección");
    "spot_place" => |_, _| unreachable!("memoria por su dirección");
    "spot_enter" => |_, _| unreachable!("memoria por su dirección");
    "spot_part" => |_, _| Ext::Int(-1); // sin contar el tiempo de cada parte
    "spot_carried" => |_, _| Ext::Str(Rc::new(String::new()));
    "spot_spent" => |_, _| unreachable!("memoria por su dirección");
    "spot_cut" => |_, _| unreachable!("memoria por su dirección");
    "spot_spare" => |_, _| unreachable!("memoria por su dirección");
    "spot_shut" => |_, _| unreachable!("memoria por su dirección");
    "spot_held" => |_, _| unreachable!("memoria por su dirección");
    "spot_sit" => |_, _| unreachable!("memoria por su dirección");
    "spot_ring" => |_, _| unreachable!("memoria por su dirección");
    "spot_see" => |_, _| unreachable!("memoria por su dirección");
    "spot_show" => |_, _| unreachable!("memoria por su dirección");
    "spot_stop" => |_, _| unreachable!("memoria por su dirección");
    "spot_go" => |_, _| unreachable!("memoria por su dirección");
    "spot_stopping" => |_, _| unreachable!("memoria por su dirección");
    "spot_hold" => |_, _| unreachable!("memoria por su dirección");
    "spot_seat" => |_, _| unreachable!("memoria por su dirección");
    "spot_work" => |_, _| unreachable!("memoria por su dirección");
    "spot_nap" => |_, _| unreachable!("memoria por su dirección");
    "spot_alone" => |_, _| unreachable!("memoria por su dirección");
    "spot_quit" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_i8" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_i8" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_u8" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_u8" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_i16" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_i16" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_u16" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_u16" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_i32" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_i32" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_u32" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_u32" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_i64" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_i64" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_u64" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_u64" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_f32" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_f32" => |_, _| unreachable!("memoria por su dirección");
    "spot_get_f64" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_f64" => |_, _| unreachable!("memoria por su dirección");
    "spot_at" => |_, _| unreachable!("memoria por su dirección");
    "spot_copy" => |_, _| unreachable!("memoria por su dirección");
    "spot_zero" => |_, _| unreachable!("memoria por su dirección");
    "spot_new" => |_, _| unreachable!("memoria por su dirección");
    "spot_grow" => |_, _| unreachable!("memoria por su dirección");
    "spot_free" => |_, _| unreachable!("memoria por su dirección");
    "spot_text" => |_, _| unreachable!("memoria por su dirección");
    "spot_put_text" => |_, _| unreachable!("memoria por su dirección");
    "spot_drop_text" => |_, _| unreachable!("memoria por su dirección");
    "spot_hold_text" => |_, _| unreachable!("memoria por su dirección");
    "spot_same_text" => |_, _| unreachable!("memoria por su dirección");
    "spot_text_len" => |_, _| unreachable!("memoria por su dirección");
    "spot_text_data" => |_, _| unreachable!("memoria por su dirección");
    // Números.
    "f64_bits" => |a, _| Ext::Int(f(a, 0).to_bits() as i64);
    "f64_of_bits" => |a, _| Ext::Float(f64::from_bits(i(a, 0) as u64));
    // Aquí un F32 va dentro de un F64, y su NaN se pasa a mano: una conversión no promete conservarlo.
    "f32_bits" => |a, _| {
        let (x, all) = (f(a, 0), f(a, 0).to_bits());
        Ext::Int(i64::from(if x.is_nan() { ((all >> 32) as u32 & 1 << 31) | 0x7fc0_0000 | (all >> 29) as u32 & 0x3f_ffff } else { (x as f32).to_bits() }))
    };
    "f32_of_bits" => |a, _| {
        let bits = i(a, 0) as u32;
        let nan = bits & 0x7fff_ffff > 0x7f80_0000;
        Ext::Float(if nan { f64::from_bits(u64::from(bits >> 31) << 63 | 0x7ff8 << 48 | u64::from(bits & 0x3f_ffff) << 29) } else { f64::from(f32::from_bits(bits)) })
    };
    "float_unsign" => |a, _| {
        let Ext::Float(x) = &mut a[0] else { bad("F64 o F32") };
        *x = f64::from_bits(x.to_bits() & !(1 << 63));
        Ext::Unit
    };
    "u64_high" => |a, _| Ext::Int((u128::from(i(a, 0) as u64) * u128::from(i(a, 1) as u64) >> 64) as i64);
    "u64_leading" => |a, _| Ext::Int(i64::from((i(a, 0) as u64).leading_zeros()));
    "u64_trailing" => |a, _| Ext::Int(i64::from((i(a, 0) as u64).trailing_zeros()));
    "math_sqrt" => |a, _| Ext::Float(f(a, 0).sqrt());
    // Errores.
    "app_last" => |_, h| Ext::Int(h.tasks.last.0);
    "app_detail" => |_, h| string(&h.tasks.last.1);
    "system_windows" => |_, _| Ext::Bool(cfg!(windows));
    "app_note" => |a, h| h.note(s(a, 0), i(a, 1));
    // Ctrl+C y la señal de terminar. 1: desde ahora avisa; 0: vuelve a cerrar el programa; 2: ¿lo han pedido?
    "app_interrupt" => |a, _| Ext::Bool(interrupt(i(a, 0)));
    "app_exit" => |a, h| Ext::Int(hold(&h.world.exits).put(s(a, 0), i(a, 1), b(a, 2)));
    "app_exit_status" => |a, _| Ext::Int(Exits::what(i(a, 0)).map_or(-1, |w| w.0));
    "app_exit_text" => |a, h| string(&hold(&h.world.exits).text(i(a, 0)));
    // Consola, argumentos y reloj.
    "console_write" => |a, h| { let r = h.print(s(a, 0), b(a, 1)); h.world.says(r) };
    "console_write_bytes" => |a, h| { let Ext::Bytes(bytes) = &a[0] else { bad("Bytes") }; let r = h.world.write(bytes, false); h.world.says(r) };
    "console_flush" => |_, h| { let r = if h.flush() { Ok(()) } else { Err(code::CONSOLE_WRITE) }; h.world.says(r) };
    "console_write_error" => |a, h| { let r = h.print_error(s(a, 0)); h.world.says(r) };
    // La entrada: `rt/nx_std.h`, «Lo que se ha leído y aún no se ha pedido».
    "console_find" => |a, h| {
        let (start, at, before) = hold(&h.world.input).find(i(a, 0) as u8, i(a, 1));
        (a[2], a[3]) = (Ext::Int(start), Ext::Int(before));
        Ext::Int(at)
    };
    "console_fill" => |a, h| Ext::Int(h.world.fill(i(a, 0)));
    "console_take" => |a, h| {
        let Some(bytes) = hold(&h.world.input).take(i(a, 1), i(a, 2), i(a, 3)) else { return Ext::Int(code::GONE) };
        let Ok(text) = String::from_utf8(bytes) else { return Ext::Int(code::NOT_UTF8) };
        let Ext::Str(out) = &mut a[0] else { bad("String") };
        if out.is_empty() { *out = Rc::new(text); } else { Rc::make_mut(out).push_str(&text); }
        Ext::Int(0)
    };
    "console_take_bytes" => |a, h| {
        let mut input = hold(&h.world.input);
        let (start, count) = (input.base + input.at as i64, (input.bytes.len() - input.at).min(usize::try_from(i(a, 1)).unwrap_or(0)));
        let got = if count == 0 { -1 - input.end() } else { count as i64 };
        a[0] = Ext::Bytes(input.take(start, count as i64, 0).unwrap_or_default());
        Ext::Int(got)
    };
    "cli_arg" => |a, h| {
        let Some(arg) = usize::try_from(i(a, 0)).ok().and_then(|at| h.world.args.get(at)) else { return Ext::Bool(false) };
        a[1] = Ext::Bytes(arg.as_encoded_bytes().to_vec());
        Ext::Bool(true)
    };
    // Rutas con marcas: `rt/nx_std.h`, «Rutas que no son texto».
    "time_unix_millis" => |_, _| {
        Ext::Int(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))
    };
    // Un número distinto para cada arena.
    "arena_tag" => |_, h| Ext::Int(h.world.arenas.fetch_add(1, Relaxed) + 1);
    // El reparto de tareas: `std/task.n`.
    "task_open" => |_, h| { h.tasks.open(); Ext::Unit };
    "task_close" => |_, h| { h.tasks.close(); Ext::Unit };
    "task_new" => |_, h| Ext::Int(h.tasks.new_task());
    "task_free" => |a, h| { h.tasks.free(i(a, 0)); Ext::Unit };
    "task_next" => |_, h| { let world = h.world.clone(); Ext::Int(h.tasks.next(|| { world.flush(); })) };
    "task_enter" => |a, h| Ext::Int(h.tasks.enter(i(a, 0)));
    "task_current" => |_, h| Ext::Int(h.tasks.current());
    "task_state" => |a, h| Ext::Int(h.tasks.state(i(a, 0)));
    "task_end" => |a, h| { h.tasks.end(i(a, 0), i(a, 1)); Ext::Unit };
    "task_stop" => |a, h| { h.tasks.stop(i(a, 0)); Ext::Unit };
    "task_stopped" => |a, h| Ext::Bool(h.tasks.stopped(i(a, 0)));
    "task_stopping" => |_, h| { let id = h.tasks.current(); Ext::Bool(h.tasks.stopped(id)) };
    "task_watch" => |a, h| { h.tasks.watch(i(a, 0)); Ext::Unit };
    "task_wake" => |a, h| { h.tasks.wake(i(a, 0)); Ext::Unit };
    "task_short" => |_, h| Ext::Bool(h.tasks.short());
    // Crear un hilo es cosa del intérprete, que es quien lo ejecuta: `Machine::hire`.
    "task_hire" => |_, _| Ext::Unit;
    "task_send" => |a, h| { h.tasks.send(i(a, 0)); Ext::Unit };
    "task_settle" => |a, h| { let world = h.world.clone(); Ext::Int(h.tasks.settle(i(a, 0), || { world.flush(); })) };
    "task_alarm" => |a, h| { h.tasks.alarm(i(a, 0)); Ext::Unit };
    "task_clock" => |_, h| Ext::Int(h.tasks.clock());
    "time_ticks" => |_, h| Ext::Int(h.world.started.elapsed().as_nanos() as i64);
    "time_cpu_ticks" => |_, _| Ext::Int(cpu());
    // Archivos. Cada una abre y cierra dentro de la llamada.
    "fs_kind" => |a, _| Ext::Int(match path(a, 0).and_then(|p| fs::metadata(p).map_err(|e| failure(&e))) {
        Ok(data) => { a[1] = Ext::Int(data.len() as i64); if data.is_dir() { 2 } else { 1 } }
        Err(failed) => failed,
    });
    "fs_make_dir" => |a, _| on_path(a, |p| fs::create_dir(p));
    "fs_remove" => |a, _| on_path(a, |p| fs::remove_file(p));
    "fs_remove_dir" => |a, _| on_path(a, |p| fs::remove_dir(p));
    "fs_move" => |a, _| { let to = path(a, 1); status(to.and_then(|to| fs::rename(path(a, 0)?, to).map_err(|e| failure(&e)))) };
    "fs_lock" => |a, _| Ext::Bool(path(a, 0).is_ok_and(|p| lock(&p, b(a, 1)).unwrap_or(false)));
    // Modo 0 leer, 1 escribir desde el principio, 2 añadir.
    "file_open" => |a, h| {
        let mode = i(a, 1);
        let mut options = fs::OpenOptions::new();
        if mode == 0 { options.read(true); } else { options.create(true).write(mode == 1).truncate(mode == 1).append(mode == 2); }
        let r = path(a, 0).and_then(|p| options.open(p).map_err(|e| failure(&e)));
        a[2] = Ext::Int(r.as_ref().err().copied().unwrap_or(0));
        Ext::Res(r.map_or(0, |f| h.world.open.add(Open::File(f))), 0)
    };
    "file_read" => |a, h| {
        let mut bytes = vec![];
        if bytes.try_reserve_exact(i(a, 1).max(1) as usize).is_err() { h.out_of_memory(); }
        bytes.resize(i(a, 1).max(1) as usize, 0);
        let Some(open) = h.world.open.get(res(a, 0)) else { return Ext::Int(code::CLOSED) };
        let Open::File(f) = &mut *hold(&open) else { return Ext::Int(code::CLOSED) };
        match again(|| f.read(&mut bytes)) {
            Ok(got) => { bytes.truncate(got); a[2] = Ext::Bytes(bytes); Ext::Int(got as i64) }
            Err(e) => Ext::Int(failure(&e)),
        }
    };
    "file_write" => |a, h| { let Ext::Bytes(bytes) = &a[1] else { bad("Bytes") }; h.put(res(a, 0), bytes, 0) };
    "file_finish" => |a, h| {
        let Some(open) = h.world.open.take(res(a, 0)) else { return Ext::Int(code::CLOSED) };
        a[0] = Ext::Res(0, 0);
        // Es de quien lo cierra: nadie más lo tiene.
        let Some(Open::File(f)) = Arc::into_inner(open).map(|x| x.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)) else { return Ext::Int(0) };
        Ext::Int(finish(f).map_or_else(|e| failure(&e), |()| 0))
    };
    "file_write_text" => |a, h| h.put(res(a, 0), s(a, 1).as_bytes(), i(a, 2));
    "dir_open" => |a, h| {
        let r = path(a, 0).and_then(|p| fs::read_dir(p).map_err(|e| failure(&e)));
        a[1] = Ext::Int(r.as_ref().err().copied().unwrap_or(0));
        Ext::Res(r.map_or(0, |d| h.world.open.add(Open::Dir(d))), 0)
    };
    "dir_next" => |a, h| {
        let Some(open) = h.world.open.get(res(a, 0)) else { return Ext::Int(code::CLOSED) };
        let Open::Dir(d) = &mut *hold(&open) else { return Ext::Int(code::CLOSED) };
        match d.next() {
            Some(Ok(entry)) => { a[1] = Ext::Bytes(entry.file_name().as_encoded_bytes().to_vec()); Ext::Int(1) }
            Some(Err(e)) => Ext::Int(failure(&e)),
            None => Ext::Int(0),
        }
    };
    "fs_real" => |a, _| { let r = path(a, 0).and_then(|p| fs::canonicalize(p).map_err(|e| failure(&e))); put(a, 1, r.map(|p| bytes_of(p.as_os_str()))) };
    "fs_time" => |a, _| {
        let r = path(a, 0).and_then(|p| fs::metadata(p).and_then(|m| m.modified()).map_err(|e| failure(&e)));
        put(a, 1, r.map(|t| Ext::Int(match t.duration_since(UNIX_EPOCH) { Ok(d) => d.as_nanos() as i64, Err(e) => -(e.duration().as_nanos() as i64) })))
    };
    "fs_rights" => |a, _| { let to = path(a, 1); status(to.and_then(|to| { let from = path(a, 0)?; fs::metadata(from).and_then(|m| fs::set_permissions(to, m.permissions())).map_err(|e| failure(&e)) })) };
    // Entorno.
    "env_get" => |a, _| {
        let Some(value) = path(a, 0).ok().and_then(std::env::var_os) else { return Ext::Bool(false) };
        a[1] = bytes_of(&value);
        Ext::Bool(true)
    };
    "env_folder" => |a, _| { let r = std::env::current_dir().map_err(|e| failure(&e)); put(a, 0, r.map(|p| bytes_of(p.as_os_str()))) };
    "env_program" => |a, _| { let r = std::env::current_exe().map_err(|e| failure(&e)); put(a, 0, r.map(|p| bytes_of(p.as_os_str()))) };
    "console_terminal" => |a, _| Ext::Bool(match i(a, 0) { 0 => io::stdin().is_terminal(), 1 => io::stdout().is_terminal(), _ => io::stderr().is_terminal() });
    // Otros programas.
    "process_start" => |a, h| {
        h.flush();
        let r = launch(a);
        a[4] = Ext::Int(r.as_ref().err().copied().unwrap_or(0));
        Ext::Res(r.map_or(0, |p| h.world.open.add(Open::Process(p))), 0)
    };
    "process_id" => |a, h| Ext::Int(h.process(a, |p| Ok(p.id())));
    "process_own" => |_, _| Ext::Int(i64::from(std::process::id()));
    "process_wait" => |a, h| {
        h.flush();
        let mut code = 0;
        let r = h.process(a, |p| Ok(match p.wait(i(a, 1))? { Some(c) => { code = c; 0 } None => 1 }));
        if r == 0 { a[2] = Ext::Int(code); }
        Ext::Int(r)
    };
    "process_read" => |a, h| {
        let mut part = vec![];
        let r = h.process(a, |p| { let (which, got) = p.read(i(a, 1))?; part = got; Ok(which) });
        if r == 1 || r == 2 { a[2] = Ext::Bytes(part); }
        Ext::Int(r)
    };
    "process_stop" => |a, h| Ext::Int(h.process(a, |p| p.stop().map(|()| 0)));
    // Red. Una conexión que no se pudo abrir es un recurso vacío.
    "net_find" => |a, h| { let r = h.net().and_then(|()| net::find(s(a, 0))).map(|x| string(&(s(a, 1).to_owned() + &x))); put(a, 1, r) };
    "net_listen" => |a, h| { let r = h.net().and_then(|()| net::listen(s(a, 0), i(a, 1))); h.socket(a, 2, r) };
    "net_open" => |a, h| { let r = h.net().and_then(|()| net::open(s(a, 0), i(a, 1), i(a, 2))); h.socket(a, 3, r) };
    "net_opened" => |_, _| Ext::Int(0);
    "net_accept" => |a, h| {
        let r = h.world.with(a, |l| l.accept());
        let r = r.map(|(socket, from)| { a[1] = string(&from); socket });
        h.socket(a, 2, r)
    };
    "net_port" => |a, h| Ext::Int(h.world.with(a, |x| Ok(x.port())).unwrap_or(0));
    "net_wait" => |a, h| {
        h.flush();
        let Ok(raw) = h.world.with(a, |x| Ok(x.raw(b(a, 1)))) else { return Ext::Int(code::OTHER_NET) };
        Ext::Int(if net::poll(&[raw], Some(millis(i(a, 2))))[0] { 0 } else { code::LATER })
    };
    "net_handle" => |a, h| Ext::Int(h.world.with(a, |x| Ok(x.raw(false).0 as i64)).unwrap_or(-1));
    "net_any" => |a, h| {
        h.flush();
        let Ext::Ints(list) = &a[0] else { bad("List<I64>") };
        let all: Vec<_> = list.iter().map(|x| (*x as net::Raw, false)).collect();
        let ready = net::poll(&all, (i(a, 1) >= 0).then(|| millis(i(a, 1))));
        Ext::Int(ready.iter().position(|x| *x).map_or(code::LATER, |x| x as i64))
    };
    "net_watch" => |a, h| {
        match h.world.with(a, |x| Ok(x.raw(b(a, 1)))) {
            Ok((raw, write)) => h.tasks.look(raw, write, (i(a, 2) >= 0).then(|| Instant::now() + millis(i(a, 2)))),
            Err(_) => { let id = h.tasks.current(); h.tasks.wake(id); }
        }
        Ext::Unit
    };
    "net_receive" => |a, h| {
        let Ext::Bytes(mut out) = std::mem::replace(&mut a[2], Ext::Unit) else { bad("Bytes") };
        out.truncate(usize::try_from(i(a, 1)).unwrap_or(0));
        let r = h.world.stream(a, |c| c.receive(&mut out));
        a[2] = Ext::Bytes(out);
        Ext::Int(r.unwrap_or_else(|e| e))
    };
    "net_send" => |a, h| {
        let Ext::Bytes(bytes) = &a[1] else { bad("Bytes") };
        Ext::Int(h.world.stream(a, |c| c.send(bytes, 0)).unwrap_or_else(|e| e))
    };
    "net_send_text" => |a, h| Ext::Int(h.world.stream(a, |c| c.send(s(a, 1).as_bytes(), i(a, 2))).unwrap_or_else(|e| e));
    "net_shut_write" => |a, h| status(h.world.stream(a, |c| c.shut_write()));
    "net_secure" => |a, h| {
        let Ext::Bytes(roots) = &a[2] else { bad("Bytes") };
        status(h.world.stream(a, |c| c.secure(s(a, 1), b(a, 3).then_some(roots))))
    };
    "net_agree" => |a, h| status(h.world.stream(a, |c| c.agree()));
    "net_identity" => |a, h| {
        let (Ext::Bytes(certificates), Ext::Bytes(key)) = (&a[1], &a[2]) else { bad("Bytes") };
        status(h.world.with(a, |l| l.identify(certificates, key)))
    };
    // Carpeta de la prueba en curso, o nada fuera de `nexo test`.
    "test_dir" => |_, _| string(&std::env::var("NEXO_TEST_DIR").unwrap_or_default());
    // Recursos simulados: solo dejan constancia en la salida de errores.
    "mock_open" => |a, h| h.mock_open(i(a, 0));
    "mock_blocking_open" => |a, h| h.mock_open(i(a, 0));
    "mock_inspect" => |a, h| {
        let Ext::Res(id, tag) = a[0] else { bad("MockResource") };
        h.mock_event("inspect", id, tag);
        Ext::Unit
    };
    "mock_env" => |_, _| {
        string(&std::env::var("NEXO_MOCK_ENV").ok().and_then(|path| fs::read_to_string(path).ok()).unwrap_or_default())
    };
    "mock_next" => |a, h| {
        let queue = &mut hold(&h.world.mocks).used[i(a, 0) as usize];
        *queue += 1;
        Ext::Int(*queue - 1)
    };
    "mock_id" => |a, _| Ext::Int(res(a, 0) - 1);
    "mock_print" => |a, h| { let _ = h.print(&i(a, 0).to_string(), true); Ext::Unit };
    "mock_log" => |a, h| { let _ = h.print_error(s(a, 0)); Ext::Unit };
}

/// Suelta un recurso. Cerrar uno vacío o ya cerrado no hace nada.
pub fn drop_resource(kind: &str, id: i64, tag: i64, host: &mut Host) {
    match kind {
        "RawFile" | "RawDir" | "RawProcess" => host.world.open.close(id),
        "RawSocket" => host.world.sockets.close(id),
        _ => {
            hold(&host.world.mocks).open.retain(|m| m.0 != id);
            host.mock_event("close", id, tag);
        }
    }
}

fn bad(what: &str) -> ! {
    panic!("externa llamada con otro tipo; esperaba {what}")
}
fn s(a: &[Ext], at: usize) -> &str {
    match &a[at] { Ext::Str(v) => v, _ => bad("String") }
}
fn str_rc(a: &[Ext], at: usize) -> Rc<String> {
    match &a[at] { Ext::Str(v) => v.clone(), _ => bad("String") }
}
fn i(a: &[Ext], at: usize) -> i64 {
    match a[at] { Ext::Int(v) => v, _ => bad("I64") }
}
fn f(a: &[Ext], at: usize) -> f64 {
    match a[at] { Ext::Float(v) => v, _ => bad("F64") }
}
fn b(a: &[Ext], at: usize) -> bool {
    match a[at] { Ext::Bool(v) => v, _ => bad("Bool") }
}
fn res(a: &[Ext], at: usize) -> i64 {
    match a[at] { Ext::Res(v, _) => v, _ => bad("Resource") }
}
fn string(text: &str) -> Ext {
    Ext::Str(Rc::new(text.to_owned()))
}
fn put(a: &mut [Ext], at: usize, result: Result<Ext, i64>) -> Ext {
    match result {
        Ok(value) => { a[at] = value; Ext::Int(0) }
        Err(failure) => Ext::Int(failure),
    }
}
fn code_of(result: Result<(), i64>) -> i64 {
    result.err().unwrap_or(0)
}
fn millis(x: i64) -> std::time::Duration { std::time::Duration::from_millis(x.max(0) as u64) }
fn status(result: Result<(), i64>) -> Ext {
    Ext::Int(code_of(result))
}

/// La ruta del argumento `at`, que llega con los bytes que tiene para el sistema. En Windows son UTF-8, con las medias parejas
/// de UTF-16 como si fueran un carácter.
fn path(a: &[Ext], at: usize) -> Result<OsString, i64> {
    let Ext::Bytes(bytes) = &a[at] else { bad("Bytes") };
    if bytes.is_empty() || bytes.contains(&0) { return Err(code::BAD_PATH); }
    name_of(bytes)
}
fn bytes_of(x: &OsStr) -> Ext { Ext::Bytes(x.as_encoded_bytes().to_vec()) }
/// Lanza lo que dicen los cuatro primeros argumentos: las palabras y las variables, cada una acabada en NUL, la carpeta y las tres vías.
fn launch(a: &[Ext]) -> Result<crate::process::Process, i64> {
    let list = |at: usize| -> Result<Vec<OsString>, i64> { let Ext::Bytes(b) = &a[at] else { bad("Bytes") }; b.split_inclusive(|x| *x == 0).map(|w| name_of(w.strip_suffix(&[0]).unwrap_or(w))).collect() };
    let words = list(0)?;
    if words.is_empty() { return Err(code::BAD_PATH); }
    let vars = {
        let Ext::Bytes(b) = &a[1] else { bad("Bytes") };
        let mut out = vec![];
        for w in b.split_inclusive(|x| *x == 0).map(|w| w.strip_suffix(&[0]).unwrap_or(w)) {
            let Some(at) = w.iter().skip(1).position(|x| *x == b'=') else { continue };
            out.push((name_of(&w[..=at])?, name_of(&w[at + 2..])?));
        }
        out
    };
    let dir = if matches!(&a[2], Ext::Bytes(b) if b.is_empty()) { None } else { Some(path(a, 2)?) };
    crate::process::start(&words, &vars, dir, i(a, 3)).map_err(|e| failure(&e))
}
fn name_of(bytes: &[u8]) -> Result<OsString, i64> {
    #[cfg(unix)]
    { Ok(std::os::unix::ffi::OsStringExt::from_vec(bytes.to_vec())) }
    #[cfg(windows)]
    {
        let (mut wide, mut rest) = (vec![], bytes);
        while !rest.is_empty() {
            let good = match std::str::from_utf8(rest) { Ok(_) => rest.len(), Err(e) => e.valid_up_to() };
            wide.extend(std::str::from_utf8(&rest[..good]).unwrap_or_default().encode_utf16());
            rest = &rest[good..];
            if let [0xED, b @ 0xA0..=0xBF, c @ 0x80..=0xBF, more @ ..] = rest { wide.push(0xD000 | u16::from(b & 63) << 6 | u16::from(c & 63)); rest = more; } else if !rest.is_empty() { return Err(code::BAD_PATH); }
        }
        Ok(std::os::windows::ffi::OsStringExt::from_wide(&wide))
    }
}
fn on_path(a: &[Ext], what: impl FnOnce(OsString) -> io::Result<()>) -> Ext { status(path(a, 0).and_then(|p| what(p).map_err(|e| failure(&e)))) }
/// Una señal corta la llamada: se repite.
fn again<T>(mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop { match what() { Err(e) if e.kind() == io::ErrorKind::Interrupted => {} r => return r } }
}
/// Pone o quita «solo lectura». Dice si ha cambiado.
fn lock(path: &OsStr, lock: bool) -> io::Result<bool> {
    let mut rights = fs::metadata(path)?.permissions();
    if rights.readonly() == lock { return Ok(false); }
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(lock);
    fs::set_permissions(path, rights)?;
    Ok(true)
}
/// Un argumento del sistema como texto.
pub fn lossy(arg: &OsStr) -> String { arg.to_string_lossy().into_owned() }

/// Cierra `x` para los demás hilos. Uno que falló con él cerrado no lo deja a medias: aquí nada falla por el camino.
fn hold<X>(x: &Mutex<X>) -> MutexGuard<'_, X> { x.lock().unwrap_or_else(PoisonError::into_inner) }

/// Lo que un hilo del programa sabe del exterior: su reparto de tareas y, compartido con los demás, el mundo.
pub struct Host {
    world: Arc<World>,
    /// Es la consola de este proceso, y no la de una prueba.
    pub system: bool,
    /// Se puede usar la red.
    pub online: bool,
    pub tasks: crate::tasks::Tasks,
}

/// Consola, argumentos y archivos abiertos del programa que se ejecuta. Lo usan todos sus hilos, cada cosa con su cerrojo.
struct World {
    input: Mutex<Input>,
    /// De donde sale, para quien lee: mientras espera, los demás pueden pedir lo que ya se ha leído.
    from: Mutex<Box<dyn BufRead + Send>>,
    output: Mutex<Output>,
    /// Hay una persona mirando: cada escritura se ve al momento.
    /// Al otro lado de la salida ya no hay nadie; algo no salió, por eso o por otra cosa; y el programa ya lo sabe.
    cut: std::sync::atomic::AtomicBool,
    lost: std::sync::atomic::AtomicBool,
    cut_said: std::sync::atomic::AtomicBool,
    interactive: bool,
    args: Vec<OsString>,
    open: Table<Open>,
    sockets: Table<net::Socket>,
    mocks: Mutex<Mocks>,
    exits: Mutex<Exits>,
    started: Instant,
    arenas: AtomicI64,
}
/// Los errores de `cli.Exit`: cada uno es distinto y lleva dentro con qué código sale. Como `nx_app_exit` en rt/nx_std.h.
#[derive(Default)]
struct Exits { made: i64, kept: std::collections::HashMap<i64, (i64, String)> }
impl Exits {
    const ID: i64 = 1_000_000_000;
    const KEPT: i64 = 256;
    fn put(&mut self, text: &str, status: i64, out: bool) -> i64 {
        let mut id = 0;
        if !text.is_empty() {
            id = self.made % (Self::ID - 1) + 1;
            self.made += 1;
            self.kept.insert(id % Self::KEPT, (id, text.to_owned()));
        }
        -((93_000_000 + status * 10 + out as i64) * Self::ID + id)
    }
    /// Con qué código sale y si el mensaje va a la salida normal.
    fn what(code: i64) -> Option<(i64, bool)> {
        let what = code.checked_neg().filter(|c| *c > 0)? / Self::ID - 93_000_000;
        ((0..2560).contains(&what) && what % 10 < 2).then_some((what / 10, what % 10 == 1))
    }
    fn text(&self, code: i64) -> String {
        let id = -(code % Self::ID);
        if Self::what(code).is_none() || id == 0 { return String::new(); }
        self.kept.get(&(id % Self::KEPT)).filter(|k| k.0 == id).map_or("el programa termina con su propio código".into(), |k| k.1.clone())
    }
}
/// Dónde está el primer `byte`: con lo que tiene la biblioteca de Rust para saltárselo, que mira muchos a la vez.
fn seek(mut rest: &[u8], byte: u8) -> Option<usize> {
    let all = rest;
    let n = rest.skip_until(byte).ok()?;
    (n > 0 && all[n - 1] == byte).then(|| n - 1)
}
/// Lo leído que aún no se ha pedido, `bytes[at..]`. Cada byte se nombra por su sitio en toda la entrada; `base` es el del primero.
#[derive(Default)]
struct Input { bytes: Vec<u8>, at: usize, base: i64 }
impl Input {
    fn end(&self) -> i64 { self.base + self.bytes.len() as i64 }
    fn find(&self, byte: u8, seen: i64) -> (i64, i64, i64) {
        let start = self.base + self.at as i64;
        let from = (seen.clamp(start, self.end()) - self.base) as usize;
        let Some(k) = seek(&self.bytes[from..], byte) else { return (start, -1 - self.end(), -1) };
        (start, self.base + (from + k) as i64, if from + k > self.at { i64::from(self.bytes[from + k - 1]) } else { -1 })
    }
    fn take(&mut self, from: i64, count: i64, skip: i64) -> Option<Vec<u8>> {
        let (count, skip) = (usize::try_from(count).ok()?, usize::try_from(skip).ok()?);
        if self.base + self.at as i64 != from { return None; }
        let out = self.bytes.get(self.at..self.at + count + skip)?[..count].to_vec();
        self.at += count + skip;
        Some(out)
    }
}
struct Output { normal: Box<dyn Write + Send>, errors: Box<dyn Write + Send> }
/// Recursos simulados. `used`: respuestas ya usadas de cada cola.
#[derive(Default)]
struct Mocks { count: i64, open: Vec<(i64, i64)>, used: [i64; 4] }

enum Open { File(fs::File), Dir(fs::ReadDir), Process(crate::process::Process) }

/// Cosas abiertas; el número del recurso es su posición más uno. Cada una tiene su cerrojo, así que usar una no para a las demás.
struct Table<X>(Mutex<Vec<Option<Arc<Mutex<X>>>>>);
impl<X> Table<X> {
    fn add(&self, x: X) -> i64 {
        let mut all = hold(&self.0);
        let slot = all.iter().position(Option::is_none).unwrap_or(all.len());
        if slot == all.len() { all.push(None); }
        all[slot] = Some(Arc::new(Mutex::new(x)));
        slot as i64 + 1
    }
    fn get(&self, id: i64) -> Option<Arc<Mutex<X>>> { hold(&self.0).get(usize::try_from(id).ok()?.checked_sub(1)?)?.clone() }
    fn take(&self, id: i64) -> Option<Arc<Mutex<X>>> { hold(&self.0).get_mut(usize::try_from(id).ok()?.checked_sub(1)?)?.take() }
    fn close(&self, id: i64) { drop(self.take(id)); }
    fn clear(&self) { let all = std::mem::take(&mut *hold(&self.0)); drop(all); }
    fn len(&self) -> i64 { hold(&self.0).len() as i64 }
}

impl World {
    fn print(&self, text: &str, line: bool) -> Result<(), i64> { self.write(text.as_bytes(), line) }
    fn write(&self, bytes: &[u8], line: bool) -> Result<(), i64> {
        let out = &mut hold(&self.output).normal;
        let mut write = || {
            out.write_all(bytes)?;
            if line { out.write_all(b"\n")?; }
            if self.interactive { out.flush()?; }
            io::Result::Ok(())
        };
        self.whole(write())
    }
    fn print_error(&self, text: &str) -> Result<(), i64> {
        let mut out = hold(&self.output);
        // Aunque la salida ya no admita nada, el error se intenta decir.
        let before = self.whole(out.normal.flush());
        out.errors.write_all(format!("{text}\n").as_bytes()).map_err(|_| code::CONSOLE_WRITE).and(before)
    }
    fn flush(&self) -> bool { let r = hold(&self.output).normal.flush(); self.whole(r).is_ok() }
    /// Si algo no salió, ya no sale entero: se dice siempre desde ahí, como en un ejecutable.
    fn whole(&self, r: io::Result<()>) -> Result<(), i64> {
        if let Err(e) = r { self.lost.store(true, Relaxed); if e.kind() == io::ErrorKind::BrokenPipe { self.cut.store(true, Relaxed); } }
        if self.lost.load(Relaxed) { Err(code::CONSOLE_WRITE) } else { Ok(()) }
    }
    /// Lo que contesta `std.console`.
    fn says(&self, r: Result<(), i64>) -> Ext { if r.is_err() { self.cut_said.store(true, Relaxed); } status(r) }
    /// Usa la conexión, o el puerto, del primer argumento.
    fn with<T>(&self, a: &[Ext], what: impl FnOnce(&mut net::Socket) -> Result<T, i64>) -> Result<T, i64> {
        let x = self.sockets.get(res(a, 0)).ok_or(code::OTHER_NET)?;
        what(&mut hold(&x))
    }
    fn stream<T>(&self, a: &[Ext], what: impl FnOnce(&mut net::Stream) -> Result<T, i64>) -> Result<T, i64> {
        self.with(a, |x| what(x.stream().ok_or(code::OTHER_NET)?))
    }
}

impl World {
    /// Espera a que haya algo leído después de `seen`: hasta dónde, o el mismo `seen` si se acabó la entrada.
    fn fill(&self, seen: i64) -> i64 {
        if !self.flush() { self.cut_said.store(true, Relaxed); return code::CONSOLE_WRITE; }
        let mut from = hold(&self.from);
        let end = hold(&self.input).end();
        if end > seen { return end; }
        let more = loop { match from.fill_buf() { Ok(b) => break b, Err(e) if e.kind() == io::ErrorKind::Interrupted => {} Err(_) => return code::CONSOLE_READ } };
        let n = more.len();
        let mut input = hold(&self.input);
        input.base += input.at as i64;
        let at = std::mem::take(&mut input.at);
        input.bytes.drain(..at);
        input.bytes.extend_from_slice(more);
        from.consume(n);
        input.end()
    }
}

impl Host {
    /// La consola de este proceso.
    pub fn system(args: Vec<OsString>) -> Self {
        let output = Box::new(BufWriter::with_capacity(1 << 16, io::stdout()));
        let input = Box::new(BufReader::new(io::stdin()));
        Self { system: true, ..Self::new(input, output, Box::new(io::stderr()), args, io::stdout().is_terminal()) }
    }
    pub fn with_streams(input: Box<dyn BufRead + Send>, output: Box<dyn Write + Send>, errors: Box<dyn Write + Send>, args: Vec<OsString>) -> Self {
        Self::new(input, output, errors, args, false)
    }
    fn new(from: Box<dyn BufRead + Send>, normal: Box<dyn Write + Send>, errors: Box<dyn Write + Send>, args: Vec<OsString>, interactive: bool) -> Self {
        let world = World {
            input: Mutex::default(),
            from: Mutex::new(from),
            output: Mutex::new(Output { normal, errors }),
            interactive,
            cut: false.into(),
            lost: false.into(),
            cut_said: false.into(),
            args,
            open: Table(Mutex::default()),
            sockets: Table(Mutex::default()),
            mocks: Mutex::default(),
            exits: Mutex::default(),
            started: Instant::now(),
            arenas: AtomicI64::new(0),
        };
        Self { world: Arc::new(world), system: false, online: true, tasks: Default::default() }
    }
    /// El mismo mundo, para el hilo `home` del programa.
    pub fn child(&self, home: i64) -> Self { Self { world: self.world.clone(), system: self.system, online: self.online, tasks: self.tasks.child(home) } }

    pub fn print(&mut self, text: &str, line: bool) -> Result<(), i64> { self.world.print(text, line) }
    /// Escribe una línea en la salida de errores, después de la salida pendiente.
    pub fn print_error(&mut self, text: &str) -> Result<(), i64> { self.world.print_error(text) }

    fn net(&self) -> Result<(), i64> { if self.online { Ok(()) } else { Err(code::NO_NET) } }

    /// Guarda lo abierto y deja el código en `a[at]`.
    fn socket(&mut self, a: &mut [Ext], at: usize, made: Result<net::Socket, i64>) -> Ext {
        a[at] = Ext::Int(made.as_ref().err().copied().unwrap_or(0));
        Ext::Res(made.map_or(0, |x| self.world.sockets.add(x)), 0)
    }

    fn mock_open(&mut self, tag: i64) -> Ext {
        let id = { let mut m = hold(&self.world.mocks); m.count += 1; let id = m.count; m.open.push((id, tag)); id };
        self.mock_event("open", id, tag);
        Ext::Res(id, tag)
    }

    /// El programa falló: cierra lo que quedó abierto, del último al primero.
    pub fn close_all(&mut self) {
        while let Some((id, tag)) = { let m = hold(&self.world.mocks).open.pop(); m } { self.mock_event("close", id, tag); }
        self.world.open.clear();
        self.world.sockets.clear();
    }

    /// Falló una entrada de la consola: cierra lo abierto que ninguna variable tiene.
    pub fn close_except(&mut self, keep: &[(&str, i64)]) {
        let kept = |kind: &str, id: i64| keep.contains(&(kind, id));
        let open = hold(&self.world.mocks).open.clone();
        for (id, tag) in open.into_iter().rev() {
            if kept("MockResource", id) || kept("MockBlockingResource", id) { continue; }
            hold(&self.world.mocks).open.retain(|m| m.0 != id);
            self.mock_event("close", id, tag);
        }
        for id in (1..=self.world.open.len()).rev() { if !kept("RawFile", id) && !kept("RawDir", id) && !kept("RawProcess", id) { self.world.open.close(id); } }
        for id in (1..=self.world.sockets.len()).rev() { if !kept("RawSocket", id) { self.world.sockets.close(id); } }
    }

    fn mock_event(&mut self, what: &str, id: i64, tag: i64) {
        let _ = self.print_error(&format!("mock-resource:{what}:{}:{tag}", id - 1));
    }

    /// Una línea para la consola interactiva, que lee de donde lee su programa: igual que `std/console.n`.
    pub fn read_line(&mut self) -> Result<Option<String>, i64> {
        let mut seen = 0;
        loop {
            let (start, at, before) = hold(&self.world.input).find(b'\n', seen);
            let (mut end, skip) = if before == 13 { (at - 1, 2) } else { (at, i64::from(at >= 0)) };
            if at < 0 {
                end = -1 - at;
                let more = self.world.fill(end);
                if more < 0 { return Err(more); }
                if more > end { seen = end; continue; }
                if end == start { return Ok(None); }
            }
            let Some(mut line) = hold(&self.world.input).take(start, end - start, skip) else { continue };
            if start == 0 && line.starts_with(b"\xEF\xBB\xBF") { line.drain(..3); }
            return String::from_utf8(line).map(Some).map_err(|_| code::NOT_UTF8);
        }
    }

    fn note(&mut self, detail: &str, failed: i64) -> Ext {
        if failed != 0 { self.tasks.last = (failed, detail.to_owned()); }
        Ext::Int(failed)
    }

    /// Si `failed` es un error de `cli.Exit`.
    pub fn exits(&self, failed: i64) -> bool { Exits::what(failed).is_some() }

    /// `Main` devolvió `Err(failed)`: si es de `cli.Exit`, escribe su mensaje tal cual y da su código.
    pub fn finish(&mut self, failed: i64) -> Option<i32> {
        let (status, out) = Exits::what(failed)?;
        let text = hold(&self.world.exits).text(failed);
        if !text.is_empty() {
            let _ = if out { self.print(&text, true) } else { self.print_error(&text) };
        }
        Some(status as i32)
    }

    /// Como en el ejecutable: el programa acaba aquí.
    pub(crate) fn out_of_memory(&mut self) -> ! {
        let mut out = hold(&self.world.output);
        let _ = out.normal.flush();
        let _ = out.errors.write_all("fallo: no queda memoria\n".as_bytes());
        let _ = out.errors.flush();
        std::process::exit(101)
    }
    /// Muestra lo pendiente. `false` si no se pudo escribir.
    pub fn flush(&mut self) -> bool { self.world.flush() }
    /// Un `Print` no ha podido salir porque al otro lado ya no hay nadie: acaba el programa como lo habría acabado el sistema, si
    /// `std.console` no se lo ha dicho ya. `rt/nx_core.h`, `nx_cut_end`.
    pub fn nobody(&self) {
        #[cfg(unix)]
        if self.system && self.world.cut.load(Relaxed) && !self.world.cut_said.load(Relaxed) {
            const SIGPIPE: i32 = 13;
            unsafe extern "C" { fn raise(which: i32) -> i32; }
            // SAFETY: 0 es lo que hace el sistema, que es acabar el proceso.
            unsafe { signal(SIGPIPE, 0); raise(SIGPIPE); }
        }
    }

    /// Usa el programa lanzado que va en el primer argumento: lo que dé, o el fallo.
    fn process(&mut self, a: &[Ext], what: impl FnOnce(&mut crate::process::Process) -> io::Result<i64>) -> i64 {
        let Some(open) = self.world.open.get(res(a, 0)) else { return code::CLOSED };
        let Open::Process(p) = &mut *hold(&open) else { return code::CLOSED };
        what(p).unwrap_or_else(|e| failure(&e))
    }

    /// Escribe desde `from` lo que el sistema admita de una vez: cuántos bytes, o el fallo.
    fn put(&mut self, id: i64, bytes: &[u8], from: i64) -> Ext {
        let Some(open) = self.world.open.get(id) else { return Ext::Int(code::CLOSED) };
        let Open::File(f) = &mut *hold(&open) else { return Ext::Int(code::CLOSED) };
        let Some(rest) = usize::try_from(from).ok().and_then(|from| bytes.get(from..)).filter(|r| !r.is_empty()) else { return Ext::Int(0) };
        Ext::Int(match again(|| f.write(rest)) { Ok(0) => code::DISK_FULL, Ok(put) => put as i64, Err(e) => failure(&e) })
    }
}

#[cfg(windows)]
fn failure(error: &io::Error) -> i64 {
    match error.raw_os_error() {
        Some(2 | 3 | 53 | 67) => code::NOT_FOUND,
        Some(5 | 19) => code::DENIED,
        Some(32 | 33) => code::IN_USE,
        Some(39 | 112) => code::DISK_FULL,
        Some(80 | 183) => code::EXISTS,
        Some(123 | 161 | 206) => code::BAD_PATH,
        Some(145) => code::NOT_EMPTY,
        Some(267) => code::NOT_DIR,
        // La biblioteca de Rust busca ella el programa que se lanza, y si no está no hay número del sistema.
        None if error.kind() == io::ErrorKind::NotFound => code::NOT_FOUND,
        _ => code::OTHER_FILE,
    }
}

#[cfg(not(windows))]
fn failure(error: &io::Error) -> i64 {
    use io::ErrorKind as E;
    match error.kind() {
        // Una ruta que atraviesa un archivo no nombra nada; Windows dice lo mismo.
        E::NotFound | E::NotADirectory => code::NOT_FOUND,
        E::PermissionDenied | E::ReadOnlyFilesystem => code::DENIED,
        E::AlreadyExists => code::EXISTS,
        E::IsADirectory => code::IS_DIR,
        E::InvalidFilename => code::BAD_PATH,
        E::StorageFull | E::QuotaExceeded => code::DISK_FULL,
        E::DirectoryNotEmpty => code::NOT_EMPTY,
        E::ResourceBusy | E::ExecutableFileBusy => code::IN_USE,
        // EILSEQ: en macOS un nombre tiene que ser UTF-8.
        _ if error.raw_os_error() == Some(if cfg!(target_os = "macos") { 92 } else { 84 }) => code::BAD_PATH,
        _ => code::OTHER_FILE,
    }
}

/// Nanosegundos de procesador gastados por este proceso, con lo del sistema y con todos sus hilos.
#[cfg(unix)]
fn cpu() -> i64 {
    #[repr(C)]
    struct Time { s: i64, ns: std::ffi::c_long }
    unsafe extern "C" { fn clock_gettime(which: i32, out: *mut Time) -> i32; }
    let mut t = Time { s: 0, ns: 0 };
    // SAFETY: escribe un `timespec`, que en los sistemas de 64 bits son esos dos números.
    if unsafe { clock_gettime(if cfg!(target_os = "macos") { 12 } else { 2 }, &mut t) } != 0 { return 0; }
    t.s * 1_000_000_000 + t.ns as i64
}
#[cfg(windows)]
fn cpu() -> i64 {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetCurrentProcess() -> isize; fn GetProcessTimes(p: isize, made: *mut u64, gone: *mut u64, os: *mut u64, own: *mut u64) -> i32; }
    let mut t = [0u64; 4];
    let [made, gone, os, own] = &mut t;
    // SAFETY: escribe cuatro `FILETIME`: dos números de 32 bits, con el bajo delante.
    if unsafe { GetProcessTimes(GetCurrentProcess(), made, gone, os, own) } == 0 { return 0; }
    (t[2] + t[3]) as i64 * 100
}
/// Cierra, y dice si ha fallado: lo que se escribió tarde y no se pudo, que algunos sistemas de archivos solo dicen aquí.
#[cfg(unix)]
fn finish(f: fs::File) -> io::Result<()> {
    use std::os::fd::IntoRawFd;
    unsafe extern "C" { fn close(f: i32) -> i32; }
    // SAFETY: es de aquí y nadie más lo tiene. Si falla también queda cerrado: no se repite.
    if unsafe { close(f.into_raw_fd()) } != 0 { let e = io::Error::last_os_error(); if e.kind() != io::ErrorKind::Interrupted { return Err(e); } }
    Ok(())
}
#[cfg(windows)]
fn finish(f: fs::File) -> io::Result<()> {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" { fn CloseHandle(h: *mut std::ffi::c_void) -> i32; }
    // SAFETY: es de aquí y nadie más lo tiene.
    if unsafe { CloseHandle(f.into_raw_handle().cast()) } == 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}

static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(unix)]
unsafe extern "C" { fn signal(which: i32, what: usize) -> usize; }
#[cfg(unix)]
extern "C" fn asked(which: i32) {
    ASKED.store(true, std::sync::atomic::Ordering::SeqCst);
    // La segunda vez cierra sin esperar.
    // SAFETY: `signal` se puede llamar dentro de una señal; 0 es lo que hace el sistema.
    unsafe { signal(which, 0); }
}
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" { fn SetConsoleCtrlHandler(what: extern "system" fn(u32) -> i32, add: i32) -> i32; }
#[cfg(windows)]
extern "system" fn asked(_: u32) -> i32 { i32::from(!ASKED.swap(true, std::sync::atomic::Ordering::SeqCst)) }

fn interrupt(what: i64) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    if what == 2 { return ASKED.load(SeqCst); }
    if what == 1 { ASKED.store(false, SeqCst); }
    // SAFETY: la función no toca más que un átomo. 2 es SIGINT y 15, SIGTERM.
    #[cfg(unix)]
    unsafe { for which in [2, 15] { signal(which, if what == 1 { asked as extern "C" fn(i32) as usize } else { 0 }); } }
    #[cfg(windows)]
    unsafe { SetConsoleCtrlHandler(asked, i32::from(what == 1)); }
    false
}
