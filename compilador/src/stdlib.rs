//! Biblioteca incluida en el binario.
pub const MODULES: &[(&str, &str)] = &[
    ("prelude", include_str!("../std/prelude.n")),
];
