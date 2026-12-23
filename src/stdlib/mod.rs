//! Library shared by the interpreter and the native generator.
pub mod table;
pub use table::{Effects, LIBRARY, LibFn, LibId, Mode, Need, Param, Place, Sig};
