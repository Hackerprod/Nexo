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

/// El archivo de `std.test`, si el programa lo usa.
pub fn test_file(p: &crate::ir::Program) -> Option<u32> {
    let (_, text) = MODULES.iter().find(|m| m.0 == "test")?;
    p.files.iter().position(|(name, src)| name == "std/test.n" && src == text).map(|i| i as u32)
}
