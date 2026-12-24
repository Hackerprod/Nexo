//! Funciones externas de `std/*.n` para el intérprete. `rt/nx_std.h` tiene las
//! mismas en C; las dos deben dar el mismo resultado, y `tests/biblioteca.rs` lo
//! comprueba. Una externa que puede fallar devuelve un código (0 = bien) y deja el
//! valor en un parámetro `edit`.
use crate::net;
use std::fs;
use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, BufWriter, IsTerminal, Write};
use std::path::Path;
use std::rc::Rc;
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

/// Códigos de error. `END` no es un fallo: es el final de la entrada.
pub mod code {
    pub const END: i64 = 1;
    /// `app.Fail(mensaje)`.
    pub const APP: i64 = -1;
    /// `cli.Exit` y lo que escribe `cli`: el programa acaba con su propio código.
    pub const EXIT: i64 = -9300;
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

    pub fn describe(code: i64) -> Option<&'static str> {
        Some(match code {
            APP => "error del programa",
            30 => "el número no cabe en su tipo",
            CONSOLE_READ => "no se pudo leer de la consola",
            CONSOLE_WRITE => "no se pudo escribir en la consola",
            PARSE_SYNTAX => "el texto no es un número",
            PARSE_RANGE => "el número no cabe en su tipo",
            -9110 => "el corte se sale del texto",
            -9111 => "el corte parte un carácter",
            NOT_UTF8 => "el contenido no es texto UTF-8",
            NOT_FOUND => "no existe el archivo o la carpeta",
            DENIED => "no hay permiso",
            EXISTS => "ya existe",
            IS_DIR => "es una carpeta, no un archivo",
            NOT_DIR => "no es una carpeta",
            BAD_PATH => "la ruta no es válida",
            DISK_FULL => "no queda espacio en el disco",
            NOT_EMPTY => "la carpeta no está vacía",
            IN_USE => "otro programa está usando el archivo",
            -9211 => "en la carpeta hay un nombre que no es texto Unicode; `fs.Path.New(carpeta)?.ListDir()?` los da todos",
            CLOSED => "el archivo está cerrado o abierto para otra cosa",
            OTHER_FILE => "falló la operación de archivo",
            EXIT => "el programa termina con su propio código",
            -9301 => "falta un argumento",
            -9401 => "JSON mal escrito",
            -9701 => "el registro está lleno",
            -9402 => "JSON no admite números infinitos ni NaN",
            -9403 => "demasiadas listas u objetos anidados",
            -9404 => "el JSON no encaja en el tipo que se pide",
            -9405 => "el JSON es demasiado grande",
            BAD_ADDRESS => "la dirección tiene que ser `equipo:puerto`",
            NO_HOST => "no se encuentra el equipo",
            REFUSED => "nadie atiende en esa dirección",
            TIMEOUT => "se agotó el tiempo de espera",
            CUT => "la conexión se cortó",
            PORT_IN_USE => "el puerto ya está en uso",
            TOO_LONG => "lo recibido pasa del tamaño permitido",
            PORT_DENIED => "el sistema no deja usar esa dirección",
            NOT_LOCAL => "la dirección no es de este equipo",
            UNREACHABLE => "no hay camino hasta el equipo",
            NO_NET => "las pruebas no usan la red; ábrela con `nexo test --net`",
            NO_TLS => "no se encuentra el cifrado del sistema; en Linux hace falta OpenSSL (`libssl.so.3`)",
            CERT_DATE => "el certificado del servidor ha caducado o aún no vale",
            CERT_NAME => "el certificado es de otro equipo, no de este",
            CERT_UNKNOWN => "nadie de confianza firma el certificado del servidor",
            CERT_BAD => "el certificado del servidor no vale",
            TLS_REFUSED => "no hay acuerdo para cifrar la conexión: el otro lado no habla TLS 1.2 o 1.3, o la ha rechazado",
            BAD_IDENTITY => "el certificado o su clave no valen, o no van juntos",
            BAD_ROOTS => "las autoridades de confianza no valen",
            OTHER_NET => "falló la red",
            -9601 => "HTTP mal escrito",
            -9602 => "la URL tiene que ser como `https://equipo/ruta`",
            -9604 => "encabezado no válido",
            -9605 => "demasiados encabezados",
            -9801 => "el canal está cerrado",
            _ => return None,
        })
    }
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
    "text_byte_len" => |a, _| Ext::Int(s(a, 0).len() as i64);
    "text_byte_at" => |a, _| {
        let at = usize::try_from(i(a, 1)).ok();
        Ext::Int(at.and_then(|at| s(a, 0).as_bytes().get(at)).map_or(-1, |b| i64::from(*b)))
    };
    "text_find_byte" => |a, _| {
        let from = usize::try_from(i(a, 2)).unwrap_or(usize::MAX);
        let hit = s(a, 0).as_bytes().get(from..).and_then(|rest| rest.iter().position(|b| i64::from(*b) == i(a, 1)));
        Ext::Int(hit.map_or(-1, |at| (at + from) as i64))
    };
    "text_scalar_len" => |a, _| Ext::Int(s(a, 0).chars().count() as i64);
    "text_is_boundary" => |a, _| {
        Ext::Bool(usize::try_from(i(a, 1)).is_ok_and(|at| s(a, 0).is_char_boundary(at)))
    };
    "text_slice" => |a, _| {
        let range = usize::try_from(i(a, 1)).unwrap_or(usize::MAX)..usize::try_from(i(a, 2)).unwrap_or(0);
        string(s(a, 0).get(range).unwrap_or(""))
    };
    "text_find" => |a, _| {
        let from = usize::try_from(i(a, 2)).unwrap_or(usize::MAX);
        let found = s(a, 0).get(from..).and_then(|rest| rest.find(s(a, 1)));
        Ext::Int(found.map_or(-1, |at| (at + from) as i64))
    };
    "text_find_last" => |a, _| Ext::Int(s(a, 0).rfind(s(a, 1)).map_or(-1, |at| at as i64));
    "text_starts_with" => |a, _| Ext::Bool(s(a, 0).starts_with(s(a, 1)));
    "text_ends_with" => |a, _| Ext::Bool(s(a, 0).ends_with(s(a, 1)));
    "text_append" => |a, _| {
        let other = str_rc(a, 1);
        let Ext::Str(target) = &mut a[0] else { bad("String") };
        Rc::make_mut(target).push_str(&other);
        Ext::Unit
    };
    "text_trim_start" => |a, _| string(s(a, 0).trim_start());
    "text_trim_end" => |a, _| string(s(a, 0).trim_end());
    "text_words" => |a, _| strings(s(a, 0).split_whitespace());
    "text_lines" => |a, _| strings(lines(s(a, 0)));
    "text_split" => |a, _| {
        if s(a, 1).is_empty() { strings([s(a, 0)]) } else { strings(s(a, 0).split(s(a, 1))) }
    };
    "text_join" => |a, _| {
        let Ext::Strs(parts) = &a[0] else { bad("Array<String>") };
        let parts: Vec<&str> = parts.iter().map(|part| part.as_str()).collect();
        string(&parts.join(s(a, 1)))
    };
    "text_replace" => |a, _| {
        if s(a, 1).is_empty() { a[0].clone() } else { string(&s(a, 0).replace(s(a, 1), s(a, 2))) }
    };
    "text_room" => |a, host| {
        let more = usize::try_from(i(a, 1)).unwrap_or(0);
        let Ext::Str(target) = &mut a[0] else { bad("String") };
        if Rc::make_mut(target).try_reserve_exact(more).is_err() { host.out_of_memory(); }
        Ext::Unit
    };
    "text_repeat" => |a, host| {
        let (text, times) = (s(a, 0), usize::try_from(i(a, 1)).unwrap_or(0));
        let mut out = String::new();
        if text.len().checked_mul(times).is_none_or(|n| out.try_reserve_exact(n).is_err()) { host.out_of_memory(); }
        for _ in 0..if text.is_empty() { 0 } else { times } { out.push_str(text); }
        string(&out)
    };
    "text_upper" => |a, _| string(&s(a, 0).chars().map(upper).collect::<String>());
    "text_lower" => |a, _| string(&s(a, 0).chars().map(lower).collect::<String>());
    "text_scalars" => |a, _| Ext::Ints(s(a, 0).chars().map(|c| i64::from(u32::from(c))).collect());
    "text_graphemes" => |a, _| strings(graphemes(s(a, 0)));
    "text_from_scalars" => |a, _| {
        let Ext::Ints(codes) = &a[0] else { bad("Array<I64>") };
        let text: Option<String> =
            codes.iter().map(|c| u32::try_from(*c).ok().and_then(char::from_u32)).collect();
        put(a, 1, text.map(|text| string(&text)).ok_or(code::NOT_UTF8))
    };
    "text_from_bytes" => |a, _| {
        let Ext::Ints(bytes) = &a[0] else { bad("Array<I64>") };
        let bytes: Option<Vec<u8>> = bytes.iter().map(|b| u8::try_from(*b).ok()).collect();
        put(a, 1, bytes.and_then(|b| String::from_utf8(b).ok()).map(|text| string(&text)).ok_or(code::NOT_UTF8))
    };
    "text_to_bytes" => |a, _| Ext::Bytes(s(a, 0).as_bytes().to_vec());
    "text_of_bytes" => |a, _| {
        let Ext::Bytes(bytes) = &a[0] else { bad("Bytes") };
        put(a, 1, std::str::from_utf8(bytes).map(string).map_err(|_| code::NOT_UTF8))
    };
    // Números.
    "parse_i64" => |a, _| { let r = parse_i64(s(a, 0)).map(Ext::Int); put(a, 1, r) };
    "parse_f64" => |a, _| { let r = parse_f64(s(a, 0)).map(Ext::Float); put(a, 1, r) };
    "text_fixed" => |a, _| string(&fixed(f(a, 0), i(a, 1)));
    "f64_bits" => |a, _| Ext::Int(f(a, 0).to_bits() as i64);
    "f64_of_bits" => |a, _| Ext::Float(f64::from_bits(i(a, 0) as u64));
    "math_floor" => |a, _| Ext::Float(f(a, 0).floor());
    "math_ceil" => |a, _| Ext::Float(f(a, 0).ceil());
    "math_round" => |a, _| Ext::Float(f(a, 0).round());
    "math_sqrt" => |a, _| Ext::Float(f(a, 0).sqrt());
    "math_pow" => |a, _| Ext::Float(f(a, 0).powf(f(a, 1)));
    "math_exp" => |a, _| Ext::Float(f(a, 0).exp());
    "math_ln" => |a, _| Ext::Float(f(a, 0).ln());
    "math_sin" => |a, _| Ext::Float(f(a, 0).sin());
    "math_cos" => |a, _| Ext::Float(f(a, 0).cos());
    "math_atan2" => |a, _| Ext::Float(f(a, 0).atan2(f(a, 1)));
    // Errores.
    "app_describe" => |a, _| match code::describe(i(a, 0)) {
        Some(text) => string(text),
        None => string(&format!("error {}", i(a, 0))),
    };
    "app_report" => |a, h| string(&h.report(i(a, 0)));
    "app_fail" => |a, h| h.note(s(a, 0), code::APP);
    "app_note" => |a, h| h.note(s(a, 0), i(a, 1));
    // Ctrl+C y la señal de terminar. 1: desde ahora avisa; 0: vuelve a cerrar el programa; 2: ¿lo han pedido?
    "app_interrupt" => |a, _| Ext::Bool(interrupt(i(a, 0)));
    "app_exit" => |a, h| { h.exit = (i(a, 1), b(a, 2)); h.note(s(a, 0), code::EXIT) };
    "app_exit_status" => |a, h| Ext::Int(h.status(i(a, 0)));
    // Consola, argumentos y reloj.
    "console_write" => |a, h| status(h.print(s(a, 0), b(a, 1)));
    "console_write_error" => |a, h| status(h.print_error(s(a, 0)));
    "console_read_line" => |a, h| match h.read_line() {
        Ok(None) => Ext::Int(code::END),
        Ok(Some(line)) => put(a, 0, Ok(string(&line))),
        Err(failure) => Ext::Int(failure),
    };
    "cli_args" => |_, h| strings(h.args.iter().map(String::as_str));
    // Rutas con marcas: `rt/nx_std.h`, «Rutas que no son texto».
    "path_plain" => |a, _| Ext::Bool(!s(a, 0).contains('\0'));
    "path_text" => |a, _| string(&shown(s(a, 0), b(a, 1)));
    "path_name" => |a, _| Ext::Int(s(a, 0).rfind(|c| c == '/' || cfg!(windows) && c == '\\').map_or(if cfg!(windows) && s(a, 0)[..].as_bytes().get(1) == Some(&b':') { 2 } else { 0 }, |at| at as i64 + 1));
    "path_bytes" => |a, _| Ext::Bytes(native(s(a, 0)).as_encoded_bytes().to_vec());
    "path_of" => |a, _| { let Ext::Bytes(bytes) = &a[0] else { bad("Bytes") }; string(&of_bytes(bytes).unwrap_or_default()) };
    "time_unix_millis" => |_, _| {
        Ext::Int(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))
    };
    // Un número distinto para cada arena.
    "arena_tag" => |_, h| { h.arenas += 1; Ext::Int(h.arenas) };
    // El reparto de tareas: `std/task.n`.
    "task_open" => |_, h| { h.tasks.open(); Ext::Unit };
    "task_close" => |_, h| { h.tasks.close(); Ext::Unit };
    "task_new" => |_, h| Ext::Int(h.tasks.new_task());
    "task_free" => |a, h| { h.tasks.free(i(a, 0)); Ext::Unit };
    "task_next" => |_, h| { let mut tasks = std::mem::take(&mut h.tasks); let id = tasks.next(|| { h.flush(); }); h.tasks = tasks; Ext::Int(id) };
    "task_enter" => |a, h| Ext::Int(h.tasks.enter(i(a, 0)));
    "task_current" => |_, h| Ext::Int(h.tasks.current());
    "task_state" => |a, h| Ext::Int(h.tasks.state(i(a, 0)));
    "task_end" => |a, h| { h.tasks.end(i(a, 0), i(a, 1)); Ext::Unit };
    "task_stop" => |a, h| { h.tasks.stop(i(a, 0)); Ext::Unit };
    "task_stopped" => |a, h| Ext::Bool(h.tasks.stopped(i(a, 0)));
    "task_stopping" => |_, h| { let id = h.tasks.current(); Ext::Bool(h.tasks.stopped(id)) };
    "task_watch" => |a, h| { h.tasks.watch(i(a, 0)); Ext::Unit };
    "task_wake" => |a, h| { h.tasks.wake(i(a, 0)); Ext::Unit };
    // Un solo hilo: `executor: migrable` se hace aquí mismo.
    "task_short" => |_, _| Ext::Bool(false);
    "task_hire" => |_, _| Ext::Unit;
    "task_send" => |a, h| { h.tasks.wake(i(a, 0)); Ext::Unit };
    "task_settle" => |_, _| Ext::Unit;
    "task_alarm" => |a, h| { h.tasks.alarm(i(a, 0)); Ext::Unit };
    "task_clock" => |_, h| Ext::Int(h.tasks.clock());
    "time_ticks" => |_, h| Ext::Int(h.started.elapsed().as_nanos() as i64);
    // Archivos. Cada una abre y cierra dentro de la llamada.
    "fs_read_text" => |a, h| { let r = read_text(s(a, 0)).map(|t| string(&t)); h.noted(a, 0, r, 1) };
    "fs_write_text" => |a, h| h.note_path(s(a, 0), code_of(write_text(s(a, 0), s(a, 1), b(a, 2))));
    "fs_read_bytes" => |a, h| { let r = read_bytes(s(a, 0)).map(Ext::Bytes); h.noted(a, 0, r, 1) };
    "fs_write_bytes" => |a, h| {
        let Ext::Bytes(bytes) = &a[1] else { bad("Bytes") };
        h.note_path(s(a, 0), code_of(write_bytes(s(a, 0), bytes, b(a, 2))))
    };
    "fs_exists" => |a, _| Ext::Bool(exists(s(a, 0)));
    "fs_is_dir" => |a, _| Ext::Bool(is_dir(s(a, 0)));
    "fs_size" => |a, h| { let r = size(s(a, 0)).map(Ext::Int); h.noted(a, 0, r, 1) };
    "fs_list_dir" => |a, h| {
        let r = list_dir(s(a, 0)).map(|names| strings(names.iter().map(String::as_str)));
        h.noted(a, 0, r, 1)
    };
    "fs_create_dir" => |a, h| h.note_path(s(a, 0), code_of(create_dir(s(a, 0))));
    "fs_delete" => |a, h| h.note_path(s(a, 0), code_of(delete(s(a, 0))));
    "fs_delete_dir" => |a, h| h.note_path(s(a, 0), code_of(delete_dir(s(a, 0))));
    "fs_rename" => |a, h| {
        let failed = code_of(rename(s(a, 0), s(a, 1)));
        h.note_path(s(a, if failed == code::EXISTS { 1 } else { 0 }), failed)
    };
    // Archivo abierto: modo 0 leer, 1 escribir, 2 añadir.
    "file_open" => |a, h| match h.open(s(a, 0), i(a, 1)) {
        Ok(id) => { a[2] = Ext::Res(id, 0); Ext::Int(0) }
        Err(failure) => h.note_path(s(a, 0), failure),
    };
    "file_read_line" => |a, h| match h.file_read_line(res(a, 0)) {
        Ok(None) => Ext::Int(code::END),
        Ok(Some(line)) => put(a, 1, Ok(string(&line))),
        Err(failure) => Ext::Int(failure),
    };
    "file_write" => |a, h| status(h.file_write(res(a, 0), s(a, 1), b(a, 2)));
    "file_close" => |a, h| {
        let id = res(a, 0);
        a[0] = Ext::Res(0, 0);
        status(h.close(id))
    };
    // Red. Una conexión que no se pudo abrir es un recurso vacío.
    "net_listen" => |a, h| { let r = h.net().and_then(|()| net::listen(s(a, 0), i(a, 1))); h.socket(a, 2, r) };
    "net_connect" => |a, h| { let r = h.net().and_then(|()| net::connect(s(a, 0), i(a, 1), i(a, 2))); h.socket(a, 3, r) };
    "net_accept" => |a, h| {
        // Lo escrito se ve antes de esperar.
        h.flush();
        let r = h.sockets.get(res(a, 0)).ok_or(code::OTHER_NET).and_then(|l| l.accept(i(a, 1)));
        let r = r.map(|(socket, from)| { a[2] = string(&from); socket });
        h.socket(a, 3, r)
    };
    "net_next" => |a, h| {
        h.flush();
        let r = h.sockets.get(res(a, 0)).ok_or(code::OTHER_NET).and_then(|l| l.next(i(a, 1), i(a, 2), i(a, 3)));
        let r = r.map(|(socket, from)| { a[4] = string(&from); socket });
        h.socket(a, 5, r)
    };
    // Para tareas: nada de esto espera.
    "net_admit" => |a, h| {
        let r = h.sockets.get(res(a, 0)).ok_or(code::OTHER_NET).and_then(|l| l.admit(i(a, 1)));
        let r = r.map(|(socket, from)| { a[2] = string(&from); socket });
        h.socket(a, 3, r)
    };
    // Aquí sí se espera a conectar: el intérprete no tiene otra forma, y el ejecutable, sí.
    "net_dial" => |a, h| { let r = h.net().and_then(|()| net::connect(s(a, 0), i(a, 1), i(a, 2))).and_then(net::Socket::calm); h.socket(a, 3, r) };
    "net_dialed" => |_, _| Ext::Int(0);
    "net_calm" => |a, h| status(h.stream(a).and_then(|c| c.calm()));
    "net_peek" => |a, h| match h.stream(a).and_then(|c| c.peek()) { Ok(more) => Ext::Int(if more { 0 } else { code::END }), Err(e) => Ext::Int(e) };
    "net_drain" => |a, h| match h.stream(a).and_then(|c| c.drain()) { Ok(more) => Ext::Int(i64::from(more)), Err(e) => Ext::Int(e) };
    "net_shut_write" => |a, h| status(h.stream(a).and_then(|c| c.shut_write()));
    "net_watch" => |a, h| {
        match h.sockets.get(res(a, 0)).map(|x| x.raw(b(a, 1))) {
            Some((raw, write, due)) => h.tasks.look(raw, write, due),
            None => { let id = h.tasks.current(); h.tasks.wake(id); }
        }
        Ext::Unit
    };
    "net_port" => |a, h| Ext::Int(h.sockets.get(res(a, 0)).map_or(0, |x| x.port()));
    "net_times" => |a, h| { if let Ok(c) = h.stream(a) { c.set_times(i(a, 1), i(a, 2)); } Ext::Unit };
    "net_read_line" => |a, h| match h.stream(a).and_then(|c| c.read_line(i(a, 1))) {
        Ok(None) => Ext::Int(code::END),
        Ok(Some(line)) => put(a, 2, Ok(string(&line))),
        Err(failure) => Ext::Int(failure),
    };
    "net_take" => |a, h| status(h.stream(a).and_then(|c| c.take(i(a, 1), i(a, 2))));
    "net_taken" => |a, h| { let r = h.stream(a).and_then(|c| c.taken()).map(|t| string(&t)); put(a, 1, r) };
    "net_write" => |a, h| status(h.stream(a).and_then(|c| c.write(s(a, 1).as_bytes())));
    "net_write_bytes" => |a, h| {
        let Ext::Bytes(bytes) = &a[1] else { bad("Bytes") };
        status(h.stream(a).and_then(|c| c.write(bytes)))
    };
    "net_some" => |a, h| match h.stream(a).and_then(|c| c.some(i(a, 1))) {
        Ok(None) => Ext::Int(1),
        Ok(Some(x)) => put(a, 2, Ok(Ext::Bytes(x))),
        Err(e) => Ext::Int(e),
    };
    "net_secure" => |a, h| {
        let Ext::Bytes(roots) = &a[2] else { bad("Bytes") };
        status(h.stream(a).and_then(|c| c.secure(s(a, 1), b(a, 3).then_some(roots))))
    };
    "net_agree" => |a, h| status(h.stream(a).and_then(|c| c.agree()));
    "net_identity" => |a, h| {
        let (Ext::Bytes(certificates), Ext::Bytes(key)) = (&a[1], &a[2]) else { bad("Bytes") };
        status(h.sockets.get(res(a, 0)).ok_or(code::OTHER_NET).and_then(|l| l.identify(certificates, key)))
    };
    "net_finish" => |a, h| { if let Ok(c) = h.stream(a) { c.finish(); } Ext::Unit };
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
        string(&std::env::var("NEXO_MOCK_ENV").ok().and_then(|path| read_text(&path).ok()).unwrap_or_default())
    };
    "mock_next" => |a, h| {
        let queue = &mut h.mock_used[i(a, 0) as usize];
        *queue += 1;
        Ext::Int(*queue - 1)
    };
    "mock_id" => |a, _| Ext::Int(res(a, 0) - 1);
    "mock_log" => |a, h| { let _ = h.print_error(s(a, 0)); Ext::Unit };
}

/// Suelta un recurso. Cerrar uno vacío o ya cerrado no hace nada.
pub fn drop_resource(kind: &str, id: i64, tag: i64, host: &mut Host) {
    match kind {
        "File" => { let _ = host.close(id); }
        "RawSocket" => host.sockets.close(id),
        _ => {
            host.mocks_open.retain(|m| m.0 != id);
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
fn strings<'a>(items: impl IntoIterator<Item = &'a str>) -> Ext {
    Ext::Strs(items.into_iter().map(|item| Rc::new(item.to_owned())).collect())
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
fn status(result: Result<(), i64>) -> Ext {
    Ext::Int(code_of(result))
}

/// `-?[0-9]+`. La sintaxis se decide antes que el rango.
fn parse_i64(text: &str) -> Result<i64, i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(code::PARSE_SYNTAX);
    }
    text.parse().map_err(|_| code::PARSE_RANGE)
}

/// `-?[0-9]+(.[0-9]+)?([eE][+-]?[0-9]+)?`. Fuera de rango si se hace infinito.
fn parse_f64(text: &str) -> Result<f64, i64> {
    fn digits(b: &[u8]) -> usize { b.iter().take_while(|b| b.is_ascii_digit()).count() }
    let whole = text.as_bytes();
    let mut rest = whole.strip_prefix(b"-").unwrap_or(whole);
    let take = |rest: &mut &[u8]| {
        let n = digits(rest);
        *rest = &rest[n..];
        n > 0
    };
    let mut good = take(&mut rest);
    if good && rest.first() == Some(&b'.') {
        rest = &rest[1..];
        good = take(&mut rest);
    }
    if good && matches!(rest.first(), Some(b'e' | b'E')) {
        rest = &rest[1..];
        if matches!(rest.first(), Some(b'+' | b'-')) { rest = &rest[1..]; }
        good = take(&mut rest);
    }
    if !good || !rest.is_empty() { return Err(code::PARSE_SYNTAX); }
    let value: f64 = text.parse().map_err(|_| code::PARSE_SYNTAX)?;
    if value.is_finite() { Ok(value) } else { Err(code::PARSE_RANGE) }
}

/// Decimales fijos, de 0 a 17; redondea el valor exacto, con empate al par, como `printf`.
fn fixed(value: f64, decimals: i64) -> String {
    if value.is_nan() { return "NaN".into(); }
    format!("{:.*}", decimals.clamp(0, 17) as usize, value)
}

/// Corta por LF o CRLF. Un salto final no abre una línea vacía.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n').map(|line| line.strip_suffix('\r').unwrap_or(line))
}

fn shift(c: u32, by: i32) -> char {
    c.checked_add_signed(by)
        .and_then(char::from_u32)
        .expect("tabla cerrada")
}

/// La tabla de Unicode, tal como la lee el C.
pub const GRAPHEMES: &str = include_str!("../rt/nx_graphemes.h");

/// Las letras tal como se ven: un acento, una bandera o una familia de emojis van con lo suyo. Las clases están en `nx_std.h`.
fn graphemes(text: &str) -> Vec<&str> {
    static TABLE: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| {
        let body = GRAPHEMES.split(['{', '}']).nth(1).expect("tabla");
        body.split(',').filter_map(|n| n.trim().parse().ok()).collect()
    });
    let class = |c: char| match u32::from(c) {
        c @ 0xAC00..=0xD7A3 => if (c - 0xAC00).is_multiple_of(28) { 19 } else { 20 },
        c => TABLE[TABLE.partition_point(|x| x >> 5 <= c) - 1] & 31,
    };
    let (mut out, mut start, mut before) = (vec![], 0, 0);
    // Banderas: cuántas mitades van. Dibujo: 1 tras él, 2 tras un ZWJ que lo sigue. Enlace: queda uno abierto.
    let (mut flags, mut picture, mut link) = (0u32, 0, false);
    for (here, c) in text.char_indices() {
        let k = class(c);
        let extend = matches!(k, 4 | 5 | 14 | 15);
        let join = match (before, k) {
            _ if here == 0 => true,
            (1, 2) => true,
            (1..=3, _) | (_, 1..=3) => false,
            (9, 9 | 10 | 19 | 20) | (10 | 19, 10 | 11) | (11 | 20, 11) => true,
            _ => extend || matches!(k, 8 | 17) || matches!(before, 7 | 16) || k == 13 && link || k == 12 && picture == 2 || k == 6 && flags % 2 == 1,
        };
        if !join { out.push(&text[start..here]); start = here; }
        flags = if k == 6 { flags + 1 } else { 0 };
        picture = match (k, picture) { (12, _) => 1, (5, 1) => 2, (_, 1) if extend => 1, _ => 0 };
        link = matches!(k, 14 | 16..=18) || link && matches!(k, 4 | 5);
        before = k;
    }
    if !text.is_empty() { out.push(&text[start..]); }
    out
}

/// Mayúscula uno a uno para latín, griego y cirílico básicos. El resto de Unicode
/// queda igual, y así el C no necesita sus tablas.
fn upper(ch: char) -> char {
    let c = u32::from(ch);
    match c {
        0x61..=0x7A | 0xE0..=0xF6 | 0xF8..=0xFE | 0x430..=0x44F => shift(c, -32),
        0xFF => '\u{178}',
        0x100..=0x12F | 0x132..=0x137 | 0x14A..=0x177 if c % 2 == 1 => shift(c, -1),
        0x139..=0x148 | 0x179..=0x17E if c.is_multiple_of(2) => shift(c, -1),
        0x3AC => '\u{386}',
        0x3AD..=0x3AF => shift(c, -37),
        0x3C2 => '\u{3A3}',
        0x3B1..=0x3CB => shift(c, -32),
        0x3CC => '\u{38C}',
        0x3CD | 0x3CE => shift(c, -63),
        0x450..=0x45F => shift(c, -80),
        _ => ch,
    }
}

fn lower(ch: char) -> char {
    let c = u32::from(ch);
    match c {
        0x41..=0x5A | 0xC0..=0xD6 | 0xD8..=0xDE | 0x410..=0x42F => shift(c, 32),
        0x178 => '\u{FF}',
        0x100..=0x12F | 0x132..=0x137 | 0x14A..=0x177 if c.is_multiple_of(2) => shift(c, 1),
        0x139..=0x148 | 0x179..=0x17E if c % 2 == 1 => shift(c, 1),
        0x386 => '\u{3AC}',
        0x388..=0x38A => shift(c, 37),
        0x391..=0x3A1 | 0x3A3..=0x3AB => shift(c, 32),
        0x38C => '\u{3CC}',
        0x38E | 0x38F => shift(c, 63),
        0x400..=0x40F => shift(c, 80),
        _ => ch,
    }
}

/// Un nombre del sistema como texto, con lo que no es Unicode marcado detrás de un NUL.
pub fn marked(name: &OsStr) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let mut bytes = name.as_bytes();
        let mut out = String::new();
        while !bytes.is_empty() {
            match std::str::from_utf8(bytes) {
                Ok(text) => { out.push_str(text); break; }
                Err(e) => {
                    let (good, rest) = bytes.split_at(e.valid_up_to());
                    out.push_str(std::str::from_utf8(good).unwrap_or_default());
                    out += &format!("\0{:02x}", rest[0]);
                    bytes = &rest[1..];
                }
            }
        }
        out
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        char::decode_utf16(name.encode_wide()).fold(String::new(), |out, c| match c { Ok(c) => out + c.encode_utf8(&mut [0; 4]), Err(e) => out + &format!("\0u{:04x}", e.unpaired_surrogate()) })
    }
}
/// La marca con que empieza un texto: cuántos bytes ocupa y qué lleva.
fn mark(text: &str) -> Option<(usize, u32)> {
    let (from, n, least) = if cfg!(windows) { (2, 6, 0xD800..0xE000) } else { (1, 3, 0x80..0x100) };
    let head = text.get(..n)?;
    if !head.starts_with(if cfg!(windows) { "\0u" } else { "\0" }) || !head[from..].bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) { return None; }
    let what = u32::from_str_radix(&head[from..], 16).ok()?;
    least.contains(&what).then_some((n, what))
}
/// Al revés: como lo quiere el sistema.
pub fn native(text: &str) -> OsString {
    if !text.contains('\0') { return text.into(); }
    let mut rest = text;
    let mut out = vec![];
    while !rest.is_empty() {
        let n = if let Some((n, what)) = mark(rest) {
            #[cfg(windows)]
            out.push(what as u16);
            #[cfg(not(windows))]
            out.push(what as u8);
            n
        } else {
            let n = rest.bytes().skip(1).position(|b| b == 0).map_or(rest.len(), |at| at + 1);
            #[cfg(windows)]
            out.extend(rest[..n].encode_utf16());
            #[cfg(not(windows))]
            out.extend_from_slice(rest[..n].as_bytes());
            n
        };
        rest = &rest[n..];
    }
    #[cfg(windows)]
    { std::os::windows::ffi::OsStringExt::from_wide(&out) }
    #[cfg(unix)]
    { std::os::unix::ffi::OsStringExt::from_vec(out) }
}
/// Para leerlo una persona: cada marca es U+FFFD o, si `exact`, lo que lleva.
fn shown(text: &str, exact: bool) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let n = match mark(rest) {
            Some((n, what)) => { out += &if !exact { "\u{FFFD}".into() } else if n == 3 { format!("\\x{what:02x}") } else { format!("\\u{{{what:04x}}}") }; n }
            None => { out.push(c); c.len_utf8() }
        };
        rest = &rest[n..];
    }
    out
}
/// La ruta que tiene esos bytes, si puede haberla. En Windows son los de UTF-8, con las medias parejas como un carácter más.
fn of_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.contains(&0) { return None; }
    #[cfg(unix)]
    { Some(marked(std::os::unix::ffi::OsStrExt::from_bytes(bytes))) }
    #[cfg(windows)]
    {
        let (mut wide, mut rest) = (vec![], bytes);
        while !rest.is_empty() {
            let good = match std::str::from_utf8(rest) { Ok(_) => rest.len(), Err(e) => e.valid_up_to() };
            wide.extend(std::str::from_utf8(&rest[..good]).ok()?.encode_utf16());
            rest = &rest[good..];
            if let [0xED, b @ 0xA0..=0xBF, c @ 0x80..=0xBF, more @ ..] = rest { wide.push(0xD000 | u16::from(b & 63) << 6 | u16::from(c & 63)); rest = more; } else if !rest.is_empty() { return None; }
        }
        Some(marked(&<OsString as std::os::windows::ffi::OsStringExt>::from_wide(&wide)))
    }
}
/// Un argumento del sistema como texto.
pub fn lossy(arg: &OsStr) -> String { shown(&marked(arg), false) }

/// Consola, argumentos y archivos abiertos del programa que se ejecuta.
pub struct Host {
    input: Box<dyn BufRead>,
    output: Box<dyn Write>,
    errors: Box<dyn Write>,
    /// Hay una persona mirando: cada escritura se ve al momento.
    interactive: bool,
    at_start: bool,
    args: Vec<String>,
    files: Vec<Option<OpenFile>>,
    sockets: Sockets,
    mocks: i64,
    mocks_open: Vec<(i64, i64)>,
    /// Respuestas ya usadas de cada cola simulada.
    mock_used: [i64; 4],
    started: Instant,
    arenas: i64,
    /// Último fallo con su ruta o mensaje, por si `Main` lo devuelve.
    last: (i64, String),
    /// El código de salida y si el mensaje va a la salida normal, de `app_exit`.
    exit: (i64, bool),
    /// Se puede usar la red.
    pub online: bool,
    tasks: crate::tasks::Tasks,
}

enum OpenFile {
    Read { file: BufReader<fs::File>, at_start: bool },
    Write(BufWriter<fs::File>),
}

/// Conexiones abiertas; el número del recurso es su posición más uno.
#[derive(Default)]
struct Sockets(Vec<Option<net::Socket>>);

impl Sockets {
    fn add(&mut self, socket: net::Socket) -> i64 {
        let slot = self.0.iter().position(Option::is_none).unwrap_or(self.0.len());
        if slot == self.0.len() { self.0.push(None); }
        self.0[slot] = Some(socket);
        slot as i64 + 1
    }
    fn get(&mut self, id: i64) -> Option<&mut net::Socket> {
        self.0.get_mut(usize::try_from(id).ok()?.checked_sub(1)?)?.as_mut()
    }
    fn close(&mut self, id: i64) {
        if let Some(slot) = usize::try_from(id).ok().and_then(|id| id.checked_sub(1)).and_then(|i| self.0.get_mut(i)) { *slot = None; }
    }
}

impl Host {
    /// La consola de este proceso.
    pub fn system(args: Vec<String>) -> Self {
        let interactive = io::stdout().is_terminal();
        let output = Box::new(BufWriter::with_capacity(1 << 16, io::stdout()));
        let input = Box::new(BufReader::new(io::stdin()));
        Self { interactive, ..Self::with_streams(input, output, Box::new(io::stderr()), args) }
    }

    pub fn with_streams(
        input: Box<dyn BufRead>,
        output: Box<dyn Write>,
        errors: Box<dyn Write>,
        args: Vec<String>,
    ) -> Self {
        Self {
            input,
            output,
            errors,
            interactive: false,
            at_start: true,
            args,
            files: Vec::new(),
            sockets: Sockets::default(),
            mocks: 0,
            mocks_open: Vec::new(),
            mock_used: [0; 4],
            started: Instant::now(),
            tasks: Default::default(),
            arenas: 0,
            last: (0, String::new()),
            exit: (1, false),
            online: true,
        }
    }

    pub fn print(&mut self, text: &str, line: bool) -> Result<(), i64> {
        let mut write = || {
            self.output.write_all(text.as_bytes())?;
            if line {
                self.output.write_all(b"\n")?;
            }
            if self.interactive {
                self.output.flush()?;
            }
            io::Result::Ok(())
        };
        write().map_err(|_| code::CONSOLE_WRITE)
    }

    /// Escribe una línea en la salida de errores, después de la salida pendiente.
    pub fn print_error(&mut self, text: &str) -> Result<(), i64> {
        // Aunque la salida ya no admita nada, el error se intenta decir.
        let before = self.output.flush();
        self.errors.write_all(format!("{text}\n").as_bytes()).and(before).map_err(|_| code::CONSOLE_WRITE)
    }

    fn net(&self) -> Result<(), i64> { if self.online { Ok(()) } else { Err(code::NO_NET) } }

    /// Guarda lo abierto y deja el código en `a[at]`.
    fn socket(&mut self, a: &mut [Ext], at: usize, made: Result<net::Socket, i64>) -> Ext {
        a[at] = Ext::Int(made.as_ref().err().copied().unwrap_or(0));
        Ext::Res(made.map_or(0, |x| self.sockets.add(x)), 0)
    }
    fn stream(&mut self, a: &[Ext]) -> Result<&mut net::Stream, i64> {
        self.sockets.get(res(a, 0)).and_then(net::Socket::stream).ok_or(code::OTHER_NET)
    }

    fn mock_open(&mut self, tag: i64) -> Ext {
        self.mocks += 1;
        self.mock_event("open", self.mocks, tag);
        self.mocks_open.push((self.mocks, tag));
        Ext::Res(self.mocks, tag)
    }

    /// El programa falló: cierra lo que quedó abierto, del último al primero.
    pub fn close_all(&mut self) {
        while let Some((id, tag)) = self.mocks_open.pop() { self.mock_event("close", id, tag); }
        for id in (1..=self.files.len() as i64).rev() { let _ = self.close(id); }
        self.sockets = Sockets::default();
    }

    /// Falló una entrada de la consola: cierra lo abierto que ninguna variable tiene.
    pub fn close_except(&mut self, keep: &[(&str, i64)]) {
        let kept = |kind: &str, id: i64| keep.contains(&(kind, id));
        for i in (0..self.mocks_open.len()).rev() {
            let (id, tag) = self.mocks_open[i];
            if kept("MockResource", id) || kept("MockBlockingResource", id) { continue; }
            self.mocks_open.remove(i);
            self.mock_event("close", id, tag);
        }
        for id in (1..=self.files.len() as i64).rev() { if !kept("File", id) { let _ = self.close(id); } }
        for id in (1..=self.sockets.0.len() as i64).rev() { if !kept("RawSocket", id) { self.sockets.close(id); } }
    }

    fn mock_event(&mut self, what: &str, id: i64, tag: i64) {
        let _ = self.print_error(&format!("mock-resource:{what}:{}:{tag}", id - 1));
    }

    pub fn read_line(&mut self) -> Result<Option<String>, i64> {
        self.output.flush().map_err(|_| code::CONSOLE_WRITE)?;
        next_line(&mut self.input, &mut self.at_start, code::CONSOLE_READ)
    }

    fn note(&mut self, detail: &str, failed: i64) -> Ext {
        if failed != 0 {
            self.last = (failed, detail.to_owned());
        }
        Ext::Int(failed)
    }
    /// Lo mismo con una ruta: sus marcas no son para leer.
    fn note_path(&mut self, path: &str, failed: i64) -> Ext { if path.contains('\0') { self.note(&shown(path, false), failed) } else { self.note(path, failed) } }
    fn noted(&mut self, a: &mut [Ext], path: usize, result: Result<Ext, i64>, out: usize) -> Ext {
        match result {
            Err(failed) => self.note_path(s(a, path), failed),
            value => put(a, out, value),
        }
    }

    /// Si `failed` es el error de `cli.Exit` y no otro anterior con el mismo código.
    pub fn exits(&self, failed: i64) -> bool { failed == code::EXIT && self.last.0 == failed }

    /// El código con que acaba el programa si `Main` devuelve `Err(failed)`.
    pub fn status(&self, failed: i64) -> i64 { if self.exits(failed) { self.exit.0 } else { 1 } }

    /// `Main` devolvió `Err(failed)`: si es de `cli.Exit`, escribe su mensaje tal cual y da su código.
    pub fn finish(&mut self, failed: i64) -> Option<i32> {
        if !self.exits(failed) { return None; }
        let text = std::mem::take(&mut self.last.1);
        if !text.is_empty() {
            let _ = if self.exit.1 { self.print(&text, true) } else { self.print_error(&text) };
        }
        Some(self.exit.0 as i32)
    }

    /// Lo que sigue a `error: ` cuando `Main` devuelve `Err(failed)`.
    pub fn report(&self, failed: i64) -> String {
        let detail = (self.last.0 == failed).then_some(self.last.1.as_str());
        match (code::describe(failed), detail) {
            (_, Some(message)) if failed == code::APP || failed == code::EXIT => message.to_owned(),
            (Some(text), Some(path)) => format!("{text}: {path} ({failed})"),
            (Some(text), None) => format!("{text} ({failed})"),
            (None, _) => failed.to_string(),
        }
    }

    /// Muestra lo pendiente. `false` si no se pudo escribir.
    /// Como en el ejecutable: el programa acaba aquí.
    fn out_of_memory(&mut self) -> ! {
        self.flush();
        let _ = self.errors.write_all("fallo: no queda memoria\n".as_bytes());
        let _ = self.errors.flush();
        std::process::exit(101)
    }
    pub fn flush(&mut self) -> bool {
        self.output.flush().is_ok()
    }

    fn open(&mut self, path: &str, mode: i64) -> Result<i64, i64> {
        check_file(path)?;
        let file = if mode == 0 {
            let file = fs::File::open(path).map_err(|e| failure(&e))?;
            OpenFile::Read { file: BufReader::new(file), at_start: true }
        } else {
            OpenFile::Write(BufWriter::new(open_to_write(path, mode == 2)?))
        };
        let slot = self.files.iter().position(Option::is_none).unwrap_or(self.files.len());
        if slot == self.files.len() {
            self.files.push(None);
        }
        self.files[slot] = Some(file);
        Ok(slot as i64 + 1)
    }

    fn file(&mut self, id: i64) -> Option<&mut OpenFile> {
        self.files.get_mut(usize::try_from(id).ok()?.checked_sub(1)?)?.as_mut()
    }

    fn file_read_line(&mut self, id: i64) -> Result<Option<String>, i64> {
        match self.file(id) {
            Some(OpenFile::Read { file, at_start }) => next_line(file, at_start, code::OTHER_FILE),
            _ => Err(code::CLOSED),
        }
    }

    fn file_write(&mut self, id: i64, text: &str, line: bool) -> Result<(), i64> {
        let Some(OpenFile::Write(file)) = self.file(id) else {
            return Err(code::CLOSED);
        };
        file.write_all(text.as_bytes())
            .and_then(|()| if line { file.write_all(b"\n") } else { Ok(()) })
            .map_err(|e| failure(&e))
    }

    fn close(&mut self, id: i64) -> Result<(), i64> {
        let slot = usize::try_from(id).ok().and_then(|id| id.checked_sub(1));
        match slot.and_then(|slot| self.files.get_mut(slot)).and_then(Option::take) {
            Some(OpenFile::Write(mut file)) => file.flush().map_err(|e| failure(&e)),
            _ => Ok(()),
        }
    }
}

/// Lee hasta LF y quita el LF o CRLF. Al principio de la entrada quita la marca BOM.
fn next_line(
    input: &mut dyn BufRead,
    at_start: &mut bool,
    on_failure: i64,
) -> Result<Option<String>, i64> {
    let mut line = Vec::new();
    if input.read_until(b'\n', &mut line).map_err(|_| on_failure)? == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
    }
    if std::mem::take(at_start) {
        strip_mark(&mut line);
    }
    String::from_utf8(line).map(Some).map_err(|_| code::NOT_UTF8)
}

fn strip_mark(bytes: &mut Vec<u8>) {
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        bytes.drain(..3);
    }
}

fn read_bytes(path: &str) -> Result<Vec<u8>, i64> {
    check_file(path)?;
    fs::read(native(path)).map_err(|e| failure(&e))
}

fn read_text(path: &str) -> Result<String, i64> {
    let mut bytes = read_bytes(path)?;
    strip_mark(&mut bytes);
    String::from_utf8(bytes).map_err(|_| code::NOT_UTF8)
}

fn open_to_write(path: &str, append: bool) -> Result<fs::File, i64> {
    fs::OpenOptions::new()
        .create(true)
        .write(!append)
        .truncate(!append)
        .append(append)
        .open(native(path))
        .map_err(|e| failure(&e))
}

fn write_text(path: &str, text: &str, append: bool) -> Result<(), i64> { write_bytes(path, text.as_bytes(), append) }

fn write_bytes(path: &str, bytes: &[u8], append: bool) -> Result<(), i64> {
    check_file(path)?;
    open_to_write(path, append)?.write_all(bytes).map_err(|e| failure(&e))
}

fn size(path: &str) -> Result<i64, i64> {
    check_file(path)?;
    fs::metadata(native(path)).map(|data| data.len() as i64).map_err(|e| failure(&e))
}

/// Solo los nombres, ordenados por bytes.
fn list_dir(path: &str) -> Result<Vec<String>, i64> {
    check_path(path)?;
    if exists(path) && !is_dir(path) {
        return Err(code::NOT_DIR);
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(native(path)).map_err(|e| failure(&e))? {
        let name = entry.map_err(|e| failure(&e))?.file_name();
        names.push(marked(&name));
    }
    names.sort_unstable();
    Ok(names)
}

/// Crea también las carpetas de en medio. Si ya existe, está bien.
fn create_dir(path: &str) -> Result<(), i64> {
    check_path(path)?;
    if exists(path) && !is_dir(path) {
        return Err(code::EXISTS);
    }
    // Las de en medio pueden existir ya o ser una unidad: solo cuenta la última.
    let path = native(path);
    let parents: Vec<&Path> = Path::new(&path).ancestors().skip(1).collect();
    for parent in parents.iter().rev() {
        let _ = fs::create_dir(parent);
    }
    match fs::create_dir(&path) {
        Err(e) if !Path::new(&path).is_dir() => Err(failure(&e)),
        _ => Ok(()),
    }
}

fn delete(path: &str) -> Result<(), i64> {
    check_file(path)?;
    fs::remove_file(native(path)).map_err(|e| failure(&e))
}

/// Solo una carpeta vacía.
fn delete_dir(path: &str) -> Result<(), i64> {
    check_path(path)?;
    if exists(path) && !is_dir(path) {
        return Err(code::NOT_DIR);
    }
    fs::remove_dir(native(path)).map_err(|e| failure(&e))
}

/// Nunca pisa un destino que ya existe.
fn rename(from: &str, to: &str) -> Result<(), i64> {
    check_path(from)?;
    check_path(to)?;
    if exists(from) && exists(to) {
        return Err(code::EXISTS);
    }
    fs::rename(native(from), native(to)).map_err(|e| failure(&e))
}

fn exists(path: &str) -> bool {
    check_path(path).is_ok() && Path::new(&native(path)).exists()
}
fn is_dir(path: &str) -> bool {
    check_path(path).is_ok() && Path::new(&native(path)).is_dir()
}
fn check_path(path: &str) -> Result<(), i64> {
    if path.is_empty() || path.match_indices('\0').any(|(at, _)| mark(&path[at..]).is_none()) { Err(code::BAD_PATH) } else { Ok(()) }
}
fn check_file(path: &str) -> Result<(), i64> {
    check_path(path)?;
    if is_dir(path) { Err(code::IS_DIR) } else { Ok(()) }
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
        _ => code::OTHER_FILE,
    }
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
