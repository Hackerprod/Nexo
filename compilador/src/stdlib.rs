//! Biblioteca incluida en el binario.
pub const MODULES: &[(&str, &str)] = &[
    ("prelude", include_str!("../std/prelude.n")),
    ("alloc", include_str!("../std/alloc.n")),
    ("app", include_str!("../std/app.n")),
    ("arena", include_str!("../std/arena.n")),
    ("atomic", include_str!("../std/atomic.n")),
    ("cli", include_str!("../std/cli.n")),
    ("console", include_str!("../std/console.n")),
    ("core", include_str!("../std/core.n")),
    ("env", include_str!("../std/env.n")),
    ("fs", include_str!("../std/fs.n")),
    ("http", include_str!("../std/http.n")),
    ("json", include_str!("../std/json.n")),
    ("log", include_str!("../std/log.n")),
    ("map", include_str!("../std/map.n")),
    ("math", include_str!("../std/math.n")),
    ("mem", include_str!("../std/mem.n")),
    ("memory", include_str!("../std/memory.n")),
    ("net", include_str!("../std/net.n")),
    ("parse", include_str!("../std/parse.n")),
    ("persistent", include_str!("../std/persistent.n")),
    ("process", include_str!("../std/process.n")),
    ("random", include_str!("../std/random.n")),
    ("raw", include_str!("../std/raw.n")),
    ("reload", include_str!("../std/reload.n")),
    ("shared", include_str!("../std/shared.n")),
    ("table", include_str!("../std/table.n")),
    ("task", include_str!("../std/task.n")),
    ("test", include_str!("../std/test.n")),
    ("text", include_str!("../std/text.n")),
    ("time", include_str!("../std/time.n")),
    ("tls", include_str!("../std/tls.n")),
];

/// `std.raw`, memoria por su dirección, es solo del compilador escrito en Nexo: para los demás no existe. Se construye con `NEXO_INTERNO=1`.
pub fn hidden(name: &str) -> bool { name == "raw" && std::env::var_os("NEXO_INTERNO").is_none() }

/// Qué archivos del programa son de la biblioteca. Un fallo dentro de ellos se señala en quien la llama: lo que
/// está mal es lo que se le pidió.
pub fn library(p: &crate::ir::Program) -> Vec<bool> {
    p.files.iter().map(|(name, src)| MODULES.iter().any(|m| m.0 != "prelude" && src == m.1 && name.strip_prefix("std/").and_then(|n| n.strip_suffix(".n")) == Some(m.0))).collect()
}

/// El módulo que declara algo público con ese nombre.
pub fn publishes(name: &str) -> Option<&'static str> {
    let starts = ["struct", "enum", "trait", "fn"].map(|k| format!("pub {k} {name}"));
    MODULES.iter().filter(|m| m.0 != "prelude").find(|m| m.1.lines().any(|l| starts.iter().any(|s| l.strip_prefix(s.as_str()).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))))).map(|m| m.0)
}
