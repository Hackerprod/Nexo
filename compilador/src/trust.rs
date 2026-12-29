//! `nexo check --trust`: lo que se da por bueno sin comprobar (D16 R15). Sale de lo ya comprobado, cada función con su firma y su
//! IR, y no de buscar `unsafe` en el texto: por eso nada queda oculto detrás de un genérico, una closure o un nombre reexportado.
//!
//! Hay tres clases de función en las que se confía:
//!
//! * **runtime**: una de la biblioteca hecha fuera de Nexo. Se cree que hace lo que dice su firma.
//! * **c**: una de una librería de C. Se cree su firma y también su contrato.
//! * **trusted**: Nexo de un `unsafe mod`, o de la biblioteca con bloques de `std.mem`. Se comprueba como todo lo demás; se
//!   confía en que usa bien la memoria que pide a mano.
//!
//! El compilador, el runtime y el compilador de C son la base de todas y no se cuentan una a una.
use crate::ast::AdtBody;
use crate::check::{Checker, PRELUDE, ROOT, Rejected, Want};
use crate::diag::{Diag, json_list, position, quote};
use crate::ir::{F, Inst, Loc, RawOp};
use crate::own::{self, ALLOC, BLOCK, IO, Node, REGION, SUSPEND};
use crate::types::Ty;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

/// Por qué una función de la biblioteca no está escrita en Nexo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class { Memory, State, System, Pending, Crypto }
use Class::*;
impl Class {
    pub const ALL: [Class; 5] = [Memory, State, System, Pending, Crypto];
    fn name(self) -> &'static str { match self { Memory => "memory", State => "state", System => "system", Pending => "pending", Crypto => "crypto" } }
    fn title(self) -> &'static str { match self { Memory => "Memoria", State => "Estado", System => "Sistema", Pending => "Se puede partir", Crypto => "Cifrado" } }
    fn says(self) -> &'static str {
        match self {
            Memory => "Tocan por dentro un valor o una tarea. No hacen cuentas",
            State => "Guardan algo que dura más que quien lo apunta",
            System => "Una llamada al sistema, y se quedan",
            Pending => "Lo que falta: el planificador de tareas",
            Crypto => "Las del sistema",
        }
    }
}

/// Las que hay, su clase y su motivo. Las declara `std/*.n`; `tests/confianza.rs` falla si falta o sobra alguna.
pub const LEAVES: &[(&str, Class, &str)] = &[
    ("arena_tag", Memory, "Suma uno a un número que comparten todos los hilos"),
    ("atomic_add", Memory, "Suma a un entero que comparten varios hilos: hoja C07"),
    ("atomic_cas", Memory, "Cambia un entero que comparten varios hilos, si no ha cambiado: hoja C07"),
    ("atomic_fence", Memory, "Ordena lo escrito antes y después: hoja C07"),
    ("atomic_load", Memory, "Lee un entero que comparten varios hilos: hoja C07 de D16"),
    ("atomic_store", Memory, "Escribe un entero que comparten varios hilos: hoja C07"),
    ("atomic_sub", Memory, "Resta a un entero que comparten varios hilos: hoja C07"),
    ("bytes_append", Memory, "Copia de una vez un trozo de un texto al final de una lista de bytes, que crece si hace falta"),
    ("f32_bits", Memory, "Los bits de un F32: hoja `ScalarBits` de D16"),
    ("f32_of_bits", Memory, "El F32 que tiene esos bits: hoja `ScalarBits` de D16"),
    ("f64_bits", Memory, "Los bits de un decimal: hoja `ScalarBits` de D16"),
    ("f64_of_bits", Memory, "El decimal que tiene esos bits: hoja `ScalarBits` de D16"),
    ("float_unsign", Memory, "Apaga el bit del signo de un F64 o un F32"),
    ("list_append", Memory, "Copia de una vez al final de una lista lo que mira una vista, con el sitio justo"),
    ("list_room", Memory, "Guarda sitio de una vez para lo que se vaya a añadir a una lista"),
    ("math_sqrt", Memory, "Una instrucción del procesador: hoja `FloatOp` de D16. Las demás de `std.math` ya son Nexo"),
    ("mem_adopt", Memory, "Vuelve a dar un solo dueño a un bloque que tenía varios"),
    ("mem_age", Memory, "La edad de la entrada de un bloque de varios dueños, para notar un nombre caducado"),
    ("mem_align", Memory, "La alineación de un tipo: hoja C03"),
    ("mem_try_room", Memory, "Amplía el sitio de una lista, o la deja como estaba y lo dice si no queda memoria"),
    ("mem_capacity", Memory, "Lee para cuántos valores tiene sitio un bloque o una lista"),
    ("mem_disown", Memory, "Pasa un bloque a tener varios dueños: guarda su entrada en una tabla"),
    ("mem_filled", Memory, "Cuántos sitios seguidos del bloque tienen valor"),
    ("mem_free", Memory, "Devuelve la memoria: hoja C04"),
    ("mem_init", Memory, "Mete un valor en un sitio: hoja C05"),
    ("mem_is_live", Memory, "Lee si un sitio tiene valor: hoja C05"),
    ("mem_look", Memory, "Presta para mirar un bloque de varios dueños"),
    ("mem_looked", Memory, "Devuelve el bloque que se prestó para mirar"),
    ("mem_mark", Memory, "Apunta en el bloque quién lo dio"),
    ("mem_none", Memory, "Un bloque de memoria sin sitios"),
    ("mem_offset", Memory, "Dónde empieza un campo: hoja C03"),
    ("mem_open", Memory, "Presta para cambiarlo un bloque de varios dueños"),
    ("mem_opened", Memory, "Devuelve el bloque que se prestó para cambiarlo"),
    ("mem_reserve", Memory, "Pide memoria: hoja C04 de D16"),
    ("mem_resize", Memory, "Amplía o reduce un bloque: hoja C04"),
    ("mem_size", Memory, "Lo que ocupa un tipo: hoja C03"),
    ("mem_source", Memory, "Lee quién dio el bloque"),
    ("mem_take", Memory, "Saca el valor de un sitio: hoja C05"),
    ("region_array", Memory, "Una lista dentro de una región"),
    ("region_left", Memory, "Lee los bytes libres de la región"),
    ("region_room", Memory, "Reserva dentro de la región"),
    ("shared_alone", Memory, "Lee cuántos tienen el valor compartido"),
    ("spot_call", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_carried", Memory, "Da un archivo de los que el compilador lleva dentro"),
    ("spot_cut", Memory, "Atiende a Ctrl+C en la consola interactiva, para el compilador"),
    ("spot_find", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_shut", Memory, "Cierra lo que dejó abierto una entrada de la consola que falló, para el compilador"),
    ("spot_sit", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_ring", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_see", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_show", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_spare", Memory, "Apunta un recurso que sigue abierto al fallar una entrada de la consola, para el compilador"),
    ("spot_stop", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_go", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_stopping", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_hold", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_seat", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_work", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_nap", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_alone", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_quit", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_said", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_try", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_late", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_left", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_add", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_offline", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_commit", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_reserve", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_unreserve", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_args", Memory, "Lo de fuera por su número, para el intérprete"),
    ("spot_enter", Memory, "Cambia la carpeta en que corre el compilador"),
    ("spot_held", Memory, "La memoria que ocupa un proceso, para el compilador"),
    ("spot_host", Memory, "En qué sistema y procesador corre el compilador"),
    ("spot_mark", Memory, "La fecha de un archivo, los permisos de una carpeta, o si es de solo lectura o un enlace, para el compilador"),
    ("spot_part", Memory, "Cuenta lo que tarda cada parte de una compilación, para el compilador"),
    ("spot_spent", Memory, "Cuenta lo que tarda cada parte de una compilación, para el compilador"),
    ("spot_place", Memory, "Pone un archivo en el sitio de otro, para el compilador"),
    ("spot_at", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_copy", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_drop_text", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_free", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_f32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_f64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_i16", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_i32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_i64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_i8", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_u16", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_u32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_u64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_get_u8", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_grow", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_hold_text", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_new", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_f32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_f64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_i16", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_i32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_i64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_i8", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_text", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_u16", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_u32", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_u64", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_put_u8", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_same_text", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_text", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_text_data", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_text_len", Memory, "Memoria por su dirección, para el intérprete"),
    ("spot_zero", Memory, "Memoria por su dirección, para el intérprete"),
    ("task_advance", Memory, "Avanza una función `async`: es del lenguaje"),
    ("task_fetch", Memory, "Saca el trabajo que guardó una tarea"),
    ("task_finish", Memory, "Saca el resultado de un trabajo que acabó: es del lenguaje"),
    ("task_keep", Memory, "Guarda un trabajo sin saber de qué tipo es"),
    ("task_pause", Memory, "Donde se para: es del lenguaje"),
    ("text_add_bytes", Memory, "Copia un trozo de una lista al final de un texto, y mira que sea UTF-8 mientras lee"),
    ("text_append", Memory, "Escribe detrás del texto. En un ejecutable de un solo hilo, en el sitio que le sobra a su memoria, aunque la comparta con otros textos: ellos siguen viendo lo suyo. Con varios hilos o en `nexo run`, solo si no la comparte. Si no cabe, lo pasa a otra con el doble. A un texto vacío le basta con compartir la memoria del otro, si no le sobra mucha"),
    ("text_byte_at", Memory, "Lee un byte del texto"),
    ("text_byte_len", Memory, "Lee un campo del valor"),
    ("text_find_byte", Memory, "Buscar un byte. En Nexo se puede, pero byte a byte es bastante más lento que `memchr`, y todo lo que busca texto pasa por aquí"),
    ("text_is_utf8", Memory, "Mira si unos bytes son UTF-8, de 32 en 32 mientras son ASCII"),
    ("text_held", Memory, "Lee cuánta memoria mantiene ocupada un texto"),
    ("text_room", Memory, "Amplía el sitio que le sobra a un texto"),
    ("text_slice", Memory, "Un trozo del texto. En un ejecutable, uno de más de 23 bytes comparte la memoria del texto entero y la mantiene ocupada mientras exista (`Compact` da un texto cuya memoria no pasa del doble de lo suyo y 64 bytes, y puede ser la misma si ya era así); uno más corto se copia dentro de su valor. En `nexo run` se copian todos, aunque se solapen"),
    ("text_to_bytes", Memory, "Copia de un texto a una lista"),
    ("text_word_at", Memory, "Lee ocho bytes del texto de una vez: con ella se buscan y se leen números y JSON en Nexo"),
    ("u64_high", Memory, "La mitad alta de un producto de 64 bits por 64: una instrucción del procesador"),
    ("u64_leading", Memory, "Cuántos ceros tiene delante: una instrucción del procesador"),
    ("u64_trailing", Memory, "Cuántos tiene detrás: una instrucción del procesador"),
    ("app_detail", State, "Lee el mensaje del último fallo de este hilo"),
    ("app_exit", State, "Hace el error que lleva el código con que acaba el programa, y guarda su mensaje"),
    ("app_exit_status", State, "Lee ese código de un error, o -1 si no es de esos"),
    ("app_exit_text", State, "Lee el mensaje de ese error"),
    ("app_last", State, "Lee el código del último fallo de este hilo"),
    ("app_note", State, "Apunta el último fallo de este hilo: `Main` lo devuelve cuando el que lo apuntó ya acabó"),
    ("mock_id", State, "Numera los recursos de mentira de las pruebas del lenguaje"),
    ("mock_print", State, "Escribe el número de una petición de mentira"),
    ("mock_log", State, "Apunta lo que hacen los recursos de mentira de las pruebas del lenguaje"),
    ("mock_next", State, "Recursos de mentira para las pruebas del lenguaje"),
    ("console_find", State, "Busca un byte en lo que se ha leído de la consola y nadie ha pedido todavía"),
    ("console_take_bytes", State, "Se lleva los siguientes bytes de lo leído, tal como están"),
    ("console_take", State, "Pasa a un texto unos bytes de los que se han leído de la consola, y mira que sean UTF-8"),
    ("app_interrupt", System, "Ctrl+C y la señal de terminar"),
    ("cli_arg", System, "Un argumento de los que se dieron al programa, en bytes"),
    ("console_fill", System, "Lee un trozo de la consola"),
    ("console_terminal", System, "Si lo que se escribe o se lee es una terminal"),
    ("console_write_bytes", System, "Escribir bytes, con el mismo búfer"),
    ("console_flush", System, "Vaciar ese búfer"),
    ("console_write", System, "Escribir, con el mismo búfer que `Print`"),
    ("console_write_error", System, "Escribir en la salida de errores"),
    ("dir_next", System, "El siguiente nombre de una carpeta abierta"),
    ("dir_open", System, "Abre una carpeta para leer sus nombres"),
    ("env_folder", System, "La carpeta en que corre el programa"),
    ("env_get", System, "Una variable del entorno, en bytes"),
    ("env_program", System, "El archivo de este programa"),
    ("file_finish", System, "Cierra un archivo y dice si eso ha fallado"),
    ("file_open", System, "Abre un archivo"),
    ("file_read", System, "Lee un trozo"),
    ("file_write", System, "Escribe un trozo de una lista"),
    ("file_write_text", System, "Escribe un trozo de un texto, sin copiarlo antes a una lista"),
    ("fs_kind", System, "Si una ruta es archivo o carpeta, y lo que ocupa"),
    ("fs_lock", System, "Pone o quita el «solo lectura»: en Windows hay que quitarlo antes de borrar"),
    ("fs_make_dir", System, "Crea una carpeta"),
    ("fs_move", System, "Cambia un nombre, si el nuevo está libre"),
    ("fs_real", System, "La ruta entera de algo que existe, sin enlaces"),
    ("fs_remove", System, "Borra un archivo"),
    ("fs_remove_dir", System, "Quita una carpeta vacía"),
    ("fs_rights", System, "Da a un archivo los permisos de otro"),
    ("fs_time", System, "Cuándo cambió un archivo"),
    ("mock_env", System, "Lee una variable del entorno, para esas pruebas"),
    ("net_accept", System, "Recoge una conexión que ha llegado, y desde dónde"),
    ("net_any", System, "Espera a que se pueda leer o escribir en una de varias conexiones"),
    ("net_find", System, "Las direcciones de un equipo por su nombre"),
    ("net_handle", System, "El número con que el sistema conoce una conexión, para `net_any`"),
    ("net_listen", System, "Abre un puerto en una dirección"),
    ("net_open", System, "Empieza a conectar con una dirección"),
    ("net_opened", System, "Si ya conectó con una dirección, o por qué no"),
    ("net_port", System, "Pregunta el puerto que tocó al abrirlo"),
    ("net_receive", System, "Lo que haya llegado. Si va cifrada, ya descifrado"),
    ("net_send", System, "Envía lo que quepa de una lista. Si va cifrada, lo cifra antes"),
    ("net_send_text", System, "Envía lo que quepa de un texto, sin copiarlo antes a una lista"),
    ("net_shut_write", System, "Avisa de que no se escribe más"),
    ("net_wait", System, "Espera a que se pueda leer o escribir en una conexión"),
    ("process_id", System, "El número que da el sistema a un programa"),
    ("process_own", System, "El número que da el sistema a este programa"),
    ("process_read", System, "Espera un tiempo a que un programa escriba algo, y lo lee"),
    ("process_start", System, "Lanza un programa"),
    ("process_stop", System, "Corta un programa"),
    ("process_wait", System, "Espera a que un programa acabe"),
    ("system_windows", System, "En qué sistema está. Lo usan las rutas"),
    ("task_clock", System, "El mismo reloj que usa la espera de tareas"),
    ("test_dir", System, "La carpeta que `nexo test` da a cada prueba"),
    ("time_cpu_ticks", System, "Cuánto procesador ha gastado el programa"),
    ("time_ticks", System, "El reloj que no retrocede"),
    ("time_unix_millis", System, "La hora"),
    ("net_watch", Pending, "Apunta en el planificador qué conexión espera una tarea. Va con `task_open`"),
    ("task_alarm", Pending, "El planificador, igual que `task_open`"),
    ("task_close", Pending, "El planificador, igual que `task_open`"),
    ("task_current", Pending, "El planificador, igual que `task_open`"),
    ("task_end", Pending, "El planificador, igual que `task_open`"),
    ("task_enter", Pending, "El planificador, igual que `task_open`"),
    ("task_free", Pending, "El planificador, igual que `task_open`"),
    ("task_hire", Pending, "Crear un hilo es del sistema. Darle trabajo puede ser Nexo"),
    ("task_new", Pending, "El planificador, igual que `task_open`"),
    ("task_next", Pending, "Elegir a quién le toca puede ser Nexo. Dormir hasta que pase algo es del sistema"),
    ("task_open", Pending, "El planificador: turnos, estados y despertadores no piden nada al sistema y pueden ser Nexo"),
    ("task_send", Pending, "Pasar una tarea a otro hilo es una operación atómica. Elegir a cuál puede ser Nexo"),
    ("task_settle", Pending, "Esperar a otro hilo es del sistema. El resto puede ser Nexo"),
    ("task_short", Pending, "Mirar cuántos procesadores hay es del sistema. Decidir si conviene otro hilo puede ser Nexo"),
    ("task_state", Pending, "El planificador, igual que `task_open`"),
    ("task_stop", Pending, "El planificador, igual que `task_open`"),
    ("task_stopped", Pending, "El planificador, igual que `task_open`"),
    ("task_wake", Pending, "El planificador, igual que `task_open`"),
    ("task_watch", Pending, "El planificador, igual que `task_open`"),
    ("net_agree", Crypto, "El saludo de una conexión cifrada: Schannel en Windows y OpenSSL en Linux y macOS"),
    ("net_identity", Crypto, "Prepara el certificado de un servidor. Leer los archivos de certificados ya es Nexo"),
    ("net_secure", Crypto, "Schannel en Windows y OpenSSL en Linux y macOS"),
];

/// Las que pone el propio lenguaje: no las declara nadie.
pub const LANGUAGE: &[(&str, Class, &str)] = &[
    ("mem_span", Memory, "Mira que unos sitios seguidos de un bloque tengan valor, antes de prestarlos como un `Slice`"),
    ("mock_blocking_open", State, "Abre un recurso de mentira que tarda: `MockBlockingOpen`, de las pruebas del lenguaje"),
    ("mock_inspect", State, "Mira un recurso de mentira: `MockInspect`, de las pruebas del lenguaje"),
    ("mock_open", State, "Abre un recurso de mentira: `MockOpen`, de las pruebas del lenguaje"),
    ("task_stopping", Pending, "Si han parado la tarea en marcha: lo mira cada `await`. Va con `task_open`"),
];

/// Lo que se apunta mientras se comprueba: a quién llama cada función, tal como está escrito, también dentro de una closure o de
/// un genérico que nadie usa. Lo que no se escribe, como copiar o soltar un valor, sale después de la IR.
#[derive(Default)]
pub struct Asked { pub here: Option<usize>, calls: HashSet<(usize, usize)> }
impl Asked { pub fn note(&mut self, f: usize) { if let Some(h) = self.here { self.calls.insert((h, f)); } } }

/// Cómo se llama, fuera de Nexo, lo que hace una instrucción.
pub fn outside(i: &Inst) -> Option<&str> {
    let same = |a: RawOp, b: RawOp| a == b || matches!((a, b), (RawOp::Offset(_), RawOp::Offset(_)));
    match i {
        Inst::CallExt(_, n, _) => Some(n),
        Inst::Raw(_, RawOp::Span, ..) => Some("mem_span"),
        Inst::Raw(_, op, ..) => LEAVES.iter().map(|l| l.0).find(|n| crate::raw::op(n).is_some_and(|x| same(x, *op))),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind { Runtime, C, Trusted }
impl Kind { fn name(self) -> &'static str { match self { Self::Runtime => "runtime", Self::C => "c", Self::Trusted => "trusted" } } }

/// Una función en la que se confía.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: Kind,
    /// El nombre de lo que hay fuera de Nexo.
    pub symbol: Option<String>,
    /// En `Report::modules`.
    pub module: usize,
    pub at: Loc,
    pub public: bool,
    pub signature: String,
    /// Lo que puede hacer, y lo que promete su firma. En una de C, lo primero sale de lo segundo.
    pub effects: u8,
    pub promises: Vec<String>,
    /// En una de C: quién libera el texto que da.
    pub frees: Option<String>,
    /// Lo que hace por su cuenta el compilador con ella: copiar o soltar un tipo.
    pub hooks: Vec<(&'static str, String)>,
    pub class: Option<Class>,
    pub why: &'static str,
    /// Las siguientes en las que se confía, pasando por las que no lo necesitan.
    pub reaches: Vec<String>,
    /// Quién la llama en el programa y en sus paquetes.
    pub used_by: Vec<String>,
    /// ¿Puede llegar a ella algo del programa?
    pub used: bool,
}
/// Un módulo con alguna de esas funciones.
#[derive(Clone, Debug)]
pub struct Module {
    pub name: String,
    pub file: u32,
    /// De la biblioteca, que no necesita `unsafe mod`.
    pub std: bool,
    /// Dónde está su `unsafe mod`.
    pub said: Option<Loc>,
    pub libraries: Vec<String>,
    /// Del programa, y no de un paquete que usa.
    pub own: bool,
    /// Nombre, versión y suma de su contenido.
    pub package: Option<(String, String, String)>,
}
#[derive(Default)]
pub struct Report { pub modules: Vec<Module>, pub symbols: Vec<Symbol>, pub files: Vec<(String, String)> }

/// Comprueba un programa y cuenta en qué se confía. `nexo run` y `nexo build` hacen lo mismo con él.
pub fn compile(path: &str, src: &str) -> (Result<crate::ir::Program, Rejected>, Report) {
    let mut c = Checker::new();
    c.trust = Some(Asked::default());
    let r = c.run(path, src, Want::Check);
    let seen = if r.is_ok() && c.errors.is_empty() { report(&mut c, false) } else { Report::default() };
    (c.program(r), seen)
}
/// La biblioteca entera.
pub fn library() -> Report {
    let mut c = Checker::new();
    c.trust = Some(Asked::default());
    let decls = c.load_library().unwrap();
    c.define(decls).unwrap();
    c.finish(Want::Check).unwrap();
    report(&mut c, true)
}

/// A qué funciones llama cada una: las que nombra, y las que pone el compilador. Detrás de las escritas van las de `LANGUAGE`, y al final, `Main`.
fn graph(c: &Checker) -> Vec<BTreeSet<usize>> {
    let (n, asked) = (c.fns.len(), c.trust.as_ref().unwrap());
    let mut out = vec![BTreeSet::new(); n + LANGUAGE.len()];
    for (f, g) in &asked.calls { out[*f].insert(*g); }
    let mut names: HashMap<&str, usize> = LANGUAGE.iter().enumerate().map(|(k, l)| (l.0, n + k)).collect();
    for (f, i) in c.fns.iter().enumerate() { if let Some(x) = &i.decl.external && !c.modules[i.module].foreign { names.entry(x).or_insert(f); } }
    let made: HashMap<F, usize> = c.instances.iter().map(|((f, _), i)| (*i, *f)).collect();
    // El cuerpo de una closure es de quien la escribe, no de quien la llama.
    let closures: HashSet<F> = c.closures.iter().map(|x| x.func).collect();
    let next = |k: F, found: &mut BTreeSet<usize>| -> Vec<F> {
        let Some(Some(f)) = c.funcs.get(k as usize) else { return vec![] };
        let of = |l: u32| c.types.get(f.locals[l as usize].ty);
        let mut to: Vec<F> = f.task.and_then(|t| t.closer).into_iter().collect();
        for i in &f.code {
            if let Some(g) = outside(i).and_then(|x| names.get(x)) { found.insert(*g); }
            match i {
                Inst::Call(_, g, _) if !closures.contains(g) => to.push(*g),
                Inst::MakeFuture(_, g, ..) | Inst::Static(_, g) => to.push(*g),
                Inst::MakeClosure(l, _) => if let Ty::Closure(x) = of(*l) { to.push(c.closures[*x].func); },
                Inst::MakeGen(l, _) => if let Ty::Gen(g, _) = of(*l) { to.push(*g); },
                _ => {}
            }
        }
        to
    };
    // Lo que hace el compilador no es de nadie: se sigue hasta la siguiente función escrita.
    let written = |from: F| {
        let (mut seen, mut work, mut found) = (HashSet::from([from]), vec![], BTreeSet::new());
        work.extend(next(from, &mut found));
        while let Some(k) = work.pop() {
            if !seen.insert(k) { continue; }
            match made.get(&k) { Some(g) => { found.insert(*g); } None => work.extend(next(k, &mut found)) }
        }
        found
    };
    for (i, f) in &made { let more = written(*i); out[*f].extend(more); }
    // Al final, por dónde entra el programa.
    out.push(c.entry.map_or_else(BTreeSet::new, written));
    out
}

/// Lo que puede hacer una función de fuera de Nexo. Unas cuantas son instrucciones de la IR, con los efectos que tienen allí.
fn effects(c: &Checker, f: usize) -> u8 {
    let i = &c.fns[f];
    match i.decl.external.as_deref() {
        Some(_) if c.modules[i.module].foreign => (ALLOC | IO | BLOCK) & !own::mask(i.decl.with.as_ref()),
        Some("region_array" | "region_room") => REGION,
        Some("region_left" | "shared_alone" | "task_fetch" | "task_finish" | "task_keep") => 0,
        Some("task_pause") => SUSPEND,
        Some("task_advance") => own::ANY | SUSPEND,
        Some(n) => own::outside(c, n, i.sig.ret),
        None => unreachable!(),
    }
}

/// Lo que va delante del cuerpo, en una línea.
fn signature(c: &Checker, f: usize) -> String {
    let i = &c.fns[f];
    let text = &c.files[c.modules[i.module].file as usize].1;
    let end = i.decl.body.as_ref().map_or(i.decl.span.end, |b| b.span.start);
    text[i.decl.span.start as usize..end as usize].split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(';').to_owned()
}

fn report(c: &mut Checker, every: bool) -> Report {
    let to = graph(c);
    let (n, all) = (c.fns.len(), c.fns.len() + LANGUAGE.len());
    let std = |c: &Checker, f: usize| f >= n || c.modules[c.fns[f].module].name.starts_with("std.");
    let kind = |c: &Checker, f: usize| {
        if f >= n { return Some(Kind::Runtime); }
        let (i, m) = (&c.fns[f], &c.modules[c.fns[f].module]);
        if i.decl.external.is_some() { return Some(if m.foreign { Kind::C } else { Kind::Runtime }); }
        (i.decl.body.is_some() && (m.foreign || std(c, f) && to[f].iter().any(|g| *g < n && c.is_trusted(*g)))).then_some(Kind::Trusted)
    };
    let kinds: Vec<_> = (0..all).map(|f| kind(c, f)).collect();
    // Hasta dónde llega el programa.
    let mut used: HashSet<usize> = HashSet::new();
    let mut work: Vec<usize> = if every { (0..all).collect() } else { (0..n).filter(|f| !std(c, *f)).chain(to[all].iter().copied()).collect() };
    while let Some(f) = work.pop() { if used.insert(f) { work.extend(&to[f]); } }
    let name = |c: &Checker, f: usize| {
        if f >= n { return LANGUAGE[f - n].0.to_owned(); }
        let i = &c.fns[f];
        let module = c.modules[i.module].name.as_str();
        let own = module.strip_prefix("package").map(|m| m.strip_prefix('.').unwrap_or(m));
        let module = own.unwrap_or(module);
        format!("{module}{}{}{}", if module.is_empty() { "" } else { "." }, i.prefix, i.decl.name.name)
    };
    let mut by: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for f in 0..n { if every || !std(c, f) { for g in &to[f] { if kinds[*g].is_some() && *g != f { by.entry(*g).or_default().push(name(c, f)); } } } }
    let mut hooks: HashMap<usize, Vec<(&'static str, String)>> = HashMap::new();
    for a in &c.adts { if let Some(s) = a.storage { hooks.entry(s.copy).or_default().push(("copy", a.decl.name.name.clone())); hooks.entry(s.drop).or_default().push(("drop", a.decl.name.name.clone())); } }
    let nodes: Vec<Node> = (0..c.fns.len()).map(Node::Fn).collect();
    let does: Vec<u8> = own::done_by(c, &nodes).into_iter().enumerate().map(|(f, e)| if c.fns[f].decl.external.is_some() { effects(c, f) } else { e }).collect();

    let mut out = Report { files: c.files.clone(), ..Report::default() };
    let mut places: BTreeMap<usize, usize> = BTreeMap::new();
    let mut sums: HashMap<usize, String> = HashMap::new();
    // Un módulo de confianza se enseña aunque no tenga ninguna función.
    let mut module = |c: &Checker, out: &mut Report, m: usize| *places.entry(m).or_insert_with(|| {
        let x = &c.modules[m];
        let root = c.package(m);
        let package = c.modules[root].home.as_ref().filter(|_| root != PRELUDE).map(|p| (p.name.clone(), p.version.clone(), sums.entry(root).or_insert_with(|| crate::package::checksum(p)).clone()));
        let (said, libraries) = x.said.clone().map_or((None, vec![]), |(file, s, l)| (Some(Loc { file, start: s.start, end: s.end }), l));
        out.modules.push(Module { name: x.name.strip_prefix("package.").unwrap_or(&x.name).to_owned(), file: x.file, std: x.name.starts_with("std."), own: root == ROOT, said, libraries, package });
        out.modules.len() - 1
    });
    for m in 0..c.modules.len() { if c.modules[m].foreign { module(c, &mut out, m); } }
    for f in 0..c.fns.len() {
        let Some(kind) = kinds[f] else { continue };
        if std(c, f) && !used.contains(&f) { continue; }
        let i = &c.fns[f];
        let symbol = i.decl.external.clone();
        let leaf = symbol.as_deref().filter(|_| kind == Kind::Runtime).and_then(|n| LEAVES.iter().find(|l| l.0 == n));
        let (mut seen, mut work, mut reaches) = (HashSet::from([f]), to[f].iter().copied().collect::<Vec<_>>(), BTreeSet::new());
        while let Some(g) = work.pop() {
            if !seen.insert(g) { continue; }
            if kinds[g].is_some() { reaches.insert(name(c, g)); } else { work.extend(&to[g]); }
        }
        let at = Loc { file: c.modules[i.module].file, start: i.decl.name.span.start, end: i.decl.name.span.end };
        let mut used_by = by.remove(&f).unwrap_or_default();
        used_by.sort();
        used_by.dedup();
        let new = Symbol {
            name: name(c, f), kind, symbol, module: module(c, &mut out, i.module), at, public: i.decl.public.all(), signature: signature(c, f), effects: does[f],
            promises: i.decl.with.as_ref().map_or(vec![], |w| w.items.iter().map(|n| n.name.clone()).collect()), frees: i.decl.free.clone(),
            hooks: hooks.remove(&f).unwrap_or_default(), class: leaf.map(|l| l.1), why: leaf.map_or("", |l| l.2), reaches: reaches.into_iter().collect(), used_by, used: used.contains(&f),
        };
        out.symbols.push(new);
    }
    for (k, l) in LANGUAGE.iter().enumerate().filter(|l| used.contains(&(n + l.0))) {
        let (own, module, effects) = (l.0.to_owned(), module(c, &mut out, PRELUDE), own::outside(c, l.0, crate::types::BOOL));
        out.symbols.push(Symbol {
            name: own.clone(), kind: Kind::Runtime, symbol: Some(own), module, at: Loc::default(), public: false, signature: String::new(),
            effects, promises: vec![], frees: None, hooks: vec![], class: Some(l.1), why: l.2, reaches: vec![], used_by: by.remove(&(n + k)).unwrap_or_default(), used: true,
        });
    }
    // Un tipo que cierra una función de C la llama sin que nadie la nombre.
    for a in &c.adts {
        let AdtBody::Handle(Some(close)) = &a.decl.body else { continue };
        let s = a.decl.name.span;
        let m = module(c, &mut out, a.module);
        let path = &out.modules[m].name;
        let name = format!("{path}.{}", a.decl.name.name);
        out.symbols.push(Symbol {
            kind: Kind::C, symbol: Some(close.clone()), module: m, at: Loc { file: c.modules[a.module].file, start: s.start, end: s.end }, public: a.decl.public.all(), signature: format!("@close(\"{close}\") struct {}", a.decl.name.name),
            effects: ALLOC | IO | BLOCK, promises: vec![], frees: None, hooks: vec![("drop", a.decl.name.name.clone())], class: None, why: "", reaches: vec![], used_by: vec![], used: true, name,
        });
    }
    out.symbols.sort_by_key(|s| (out.modules[s.module].std, !out.modules[s.module].own, out.modules[s.module].file, s.at.start));
    out
}

const EACH: [(u8, &str, &str); 5] = [(ALLOC, "alloc", "reserva memoria"), (REGION, "region", "ocupa sitio en una región"), (IO, "io", "entra o sale del programa"), (BLOCK, "block", "puede esperar"), (SUSPEND, "suspend", "se para a mitad")];

fn list(v: impl IntoIterator<Item = String>) -> String { format!("[{}]", v.into_iter().collect::<Vec<_>>().join(",")) }
fn strings<S: AsRef<str>>(v: &[S]) -> String { list(v.iter().map(|s| quote(s.as_ref()))) }
fn or_null(s: Option<&str>) -> String { s.map_or("null".into(), quote) }

type Files = [(String, String)];
fn place(files: &Files, at: &Loc) -> String {
    let (f, text) = &files[at.file as usize];
    let (l, c, _) = position(text, at.start);
    format!("\"file\":{},\"line\":{l},\"column\":{c},\"start\":{},\"end\":{}", quote(f), at.start, at.end)
}

/// Para programas.
pub fn json(files: &Files, errors: &[Diag], r: &Report) -> String {
    let modules = r.modules.iter().map(|m| format!(
        "{{\"name\":{},\"file\":{},\"library\":{},\"declared\":{},\"links\":{},\"package\":{}}}",
        quote(&m.name), quote(&r.files[m.file as usize].0), m.std, m.said.as_ref().map_or("null".into(), |s| format!("{{{}}}", place(&r.files, s))), strings(&m.libraries),
        m.package.as_ref().map_or("null".into(), |(n, v, s)| format!("{{\"name\":{},\"version\":{},\"checksum\":{}}}", quote(n), quote(v), quote(s)))));
    let functions = r.symbols.iter().map(|s| format!(
        "{{\"name\":{},\"kind\":{},\"symbol\":{},\"module\":{},{},\"public\":{},\"signature\":{},\"effects\":{},\"promises\":{},\"frees_with\":{},\"hooks\":{},\"class\":{},\"why\":{},\"reaches\":{},\"used\":{},\"used_by\":{}}}",
        quote(&s.name), quote(s.kind.name()), or_null(s.symbol.as_deref()), quote(&r.modules[s.module].name), place(&r.files, &s.at), s.public, quote(&s.signature),
        list(EACH.iter().filter(|e| s.effects & e.0 != 0).map(|e| quote(e.1))), strings(&s.promises), or_null(s.frees.as_deref()),
        list(s.hooks.iter().map(|(does, t)| format!("{{\"does\":{},\"type\":{}}}", quote(does), quote(t)))), or_null(s.class.map(Class::name)), or_null(Some(s.why).filter(|w| !w.is_empty())),
        strings(&s.reaches), s.used, strings(&s.used_by)));
    format!("{{\"nexo\":{},\"errors\":{},\"modules\":{},\"functions\":{}}}", quote(env!("CARGO_PKG_VERSION")), json_list(files, errors), list(modules), list(functions))
}

fn ticks<S: AsRef<str>>(v: &[S]) -> String { v.iter().map(|s| format!("`{}`", s.as_ref().strip_prefix("std.prelude.").unwrap_or(s.as_ref()))).collect::<Vec<_>>().join(", ") }

/// Para personas: lo del programa, función por función, y de la biblioteca, lo que usa.
pub fn render(r: &Report) -> String {
    let mut o = String::new();
    let mut order: Vec<_> = r.modules.iter().enumerate().filter(|m| !m.1.std).collect();
    order.sort_by_key(|m| (!m.1.own, m.1.file));
    for (k, m) in order {
        let (file, text) = &r.files[m.file as usize];
        let from = m.package.as_ref().filter(|_| !m.own).map_or(String::new(), |p| format!(", del paquete `{}` {}", p.0, p.1));
        let with = match m.libraries.len() { 0 => String::new(), 1 => format!(", con la librería de C {}", ticks(&m.libraries)), _ => format!(", con las librerías de C {}", ticks(&m.libraries)) };
        let _ = writeln!(o, "{file}: módulo de confianza{from}{with}");
        let mut any = false;
        for s in r.symbols.iter().filter(|s| s.module == k) {
            any = true;
            let name = s.name.strip_prefix(&m.name).and_then(|n| n.strip_prefix('.')).unwrap_or(&s.name);
            let _ = write!(o, "  {}: `{name}` ", position(text, s.at.start).0);
            let _ = match (&s.symbol, s.kind) {
                (Some(c), _) if s.hooks.is_empty() => if s.promises.is_empty() || s.promises == ["unrestricted"] { write!(o, "llama a `{c}`, de C, que no promete nada") } else { write!(o, "llama a `{c}`, de C; se cree que cumple {}", ticks(&s.promises)) },
                (Some(c), _) => write!(o, "se cierra con `{c}`, de C"),
                (None, _) if s.reaches.is_empty() => write!(o, "es Nexo, y no usa nada sin comprobar"),
                (None, _) => write!(o, "es Nexo, y usa {}", ticks(&s.reaches)),
            };
            if s.kind == Kind::Trusted { for (does, t) in &s.hooks { let _ = write!(o, "; {} un `{t}`", if *does == "copy" { "copia" } else { "suelta" }); } }
            o.push('\n');
            if !s.used_by.is_empty() { let _ = writeln!(o, "      la {} {}", if s.used_by.len() == 1 { "llama" } else { "llaman" }, ticks(&s.used_by)); }
        }
        if !any { o += "  no declara ninguna función\n"; }
        o.push('\n');
    }
    if !r.modules.iter().any(|m| !m.std) { o += "El programa no tiene módulos de confianza ni librerías de C.\n\n"; }
    o += "De la biblioteca, lo que puede llegar a usar:\n";
    for c in Class::ALL {
        let names: BTreeSet<_> = r.symbols.iter().filter(|s| s.class == Some(c)).filter_map(|s| s.symbol.clone()).collect();
        if names.is_empty() { continue; }
        let _ = writeln!(o, "  {}, {}: {}", c.title(), names.len(), ticks(&names.into_iter().collect::<Vec<_>>()));
    }
    let low: Vec<_> = r.symbols.iter().filter(|s| r.modules[s.module].std && s.kind == Kind::Trusted).map(|s| s.name.clone()).collect();
    if !low.is_empty() { let _ = writeln!(o, "  Nexo con bloques de `std.mem`, {}: {}", low.len(), ticks(&low)); }
    o
}

/// Las tablas de `CONTRATO.md`, a partir de la biblioteca entera.
pub fn tables(r: &Report) -> String {
    let leaves: Vec<_> = r.symbols.iter().filter(|s| s.kind == Kind::Runtime).collect();
    let mut all: BTreeMap<(Option<Class>, &str), Vec<&Symbol>> = BTreeMap::new();
    for s in &leaves { all.entry((s.class, s.symbol.as_deref().unwrap())).or_default().push(s); }
    let mut o = format!("Hay {} funciones externas distintas, en {} declaraciones.\n\n| Clase | Cuántas | Qué son |\n|---|---|---|\n", all.len(), leaves.len());
    for c in Class::ALL { let _ = writeln!(o, "| {} | {} | {} |", c.title(), all.keys().filter(|k| k.0 == Some(c)).count(), c.says()); }
    o += "\n| Función | Módulos | Clase | Qué puede hacer | Por qué |\n|---|---|---|---|---|\n";
    for ((class, name), list) in &all {
        let modules: BTreeSet<_> = list.iter().map(|s| r.modules[s.module].name.trim_start_matches("std.")).collect();
        let bits = list.iter().fold(0, |b, s| b | s.effects);
        let does: Vec<_> = EACH.iter().filter(|e| bits & e.0 != 0).map(|e| e.2).collect();
        let _ = writeln!(o, "| `{name}` | {} | {} | {} | {} |", modules.into_iter().collect::<Vec<_>>().join(", "), class.map_or("sin clase", Class::title), if does.is_empty() { "nada más".into() } else { does.join(", ") }, list[0].why);
    }
    let _ = writeln!(o, "\nEstas otras son Nexo, y usan bloques de `std.mem`: se comprueban como todo lo demás, y se confía en que los usan bien.\n\n| Módulo | Funciones | Operaciones de `std.mem` |\n|---|---|---|");
    for (k, m) in r.modules.iter().enumerate().filter(|m| m.1.std) {
        let own: Vec<_> = r.symbols.iter().filter(|s| s.module == k && s.kind == Kind::Trusted).collect();
        if own.is_empty() { continue; }
        let names: Vec<_> = own.iter().map(|s| s.name.strip_prefix(&m.name).unwrap().trim_start_matches('.').to_owned()).collect();
        let ops: BTreeSet<_> = own.iter().flat_map(|s| &s.reaches).filter_map(|n| n.strip_prefix("std.mem.")).map(str::to_owned).collect();
        let _ = writeln!(o, "| `{}` | {} | {} |", m.name, ticks(&names), ticks(&ops.into_iter().collect::<Vec<_>>()));
    }
    o
}
