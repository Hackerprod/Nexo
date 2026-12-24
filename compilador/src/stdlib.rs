//! Biblioteca incluida en el binario.
pub const MODULES: &[(&str, &str)] = &[
    ("prelude", include_str!("../std/prelude.n")),
    ("app", include_str!("../std/app.n")),
    ("arena", include_str!("../std/arena.n")),
    ("cli", include_str!("../std/cli.n")),
    ("console", include_str!("../std/console.n")),
    ("fs", include_str!("../std/fs.n")),
    ("http", include_str!("../std/http.n")),
    ("json", include_str!("../std/json.n")),
    ("log", include_str!("../std/log.n")),
    ("map", include_str!("../std/map.n")),
    ("math", include_str!("../std/math.n")),
    ("memory", include_str!("../std/memory.n")),
    ("net", include_str!("../std/net.n")),
    ("parse", include_str!("../std/parse.n")),
    ("persistent", include_str!("../std/persistent.n")),
    ("random", include_str!("../std/random.n")),
    ("shared", include_str!("../std/shared.n")),
    ("table", include_str!("../std/table.n")),
    ("test", include_str!("../std/test.n")),
    ("text", include_str!("../std/text.n")),
    ("time", include_str!("../std/time.n")),
];

/// Los archivos de la biblioteca cuyos fallos se señalan donde se los llamó: `std.test`, cuyas comprobaciones
/// fallan en la prueba, `std.cli`, que falla cuando el programa declara o pide mal un argumento, `std.log`,
/// y las colecciones que comprueban un índice o un identificador.
pub fn blamed_files(p: &crate::ir::Program) -> Vec<u32> {
    let ours = |name: &str, src: &str| MODULES.iter().any(|(m, text)| ["test", "cli", "log", "arena", "persistent"].contains(m) && name == format!("std/{m}.n") && src == *text);
    p.files.iter().enumerate().filter(|(_, (name, src))| ours(name, src)).map(|(i, _)| i as u32).collect()
}
