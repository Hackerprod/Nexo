//! Nexo: compilador e intérprete. Ver `ARQUITECTURA.md`.
pub mod ast;
pub mod cgen;
#[cfg(test)]
mod cgen_tests;
pub mod check;
mod constants;
pub mod derive;
pub mod doc;
pub mod diag;
pub mod fmt;
pub mod foreign;
mod hooks;
pub mod interp;
pub mod ir;
pub mod lex;
pub mod lower;
pub mod naming;
pub mod net;
pub mod own;
pub mod parse;
pub mod repl;
pub mod rt;
mod split;
pub mod session;
pub mod stdlib;
pub mod testing;
pub mod toolchain;
pub mod types;
