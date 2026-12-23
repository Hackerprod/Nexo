//! Biblioteca incluida en el binario.
pub const MODULES: &[(&str, &str)] = &[
    ("prelude", include_str!("../std/prelude.n")),
    ("app", include_str!("../std/app.n")),
    ("cli", include_str!("../std/cli.n")),
    ("console", include_str!("../std/console.n")),
    ("fs", include_str!("../std/fs.n")),
    ("http", include_str!("../std/http.n")),
    ("json", include_str!("../std/json.n")),
    ("map", include_str!("../std/map.n")),
    ("math", include_str!("../std/math.n")),
    ("net", include_str!("../std/net.n")),
    ("parse", include_str!("../std/parse.n")),
    ("random", include_str!("../std/random.n")),
    ("text", include_str!("../std/text.n")),
    ("time", include_str!("../std/time.n")),
];
