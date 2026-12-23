//! One row per library function. The checker, the interpreter and the native
//! generator all read this table; see `docs/BIBLIOTECA.md`.

/// Shape of a parameter or result. `T`, `K` and `V` are the arguments of the
/// receiver `Array<T>` or `Map<K,V>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sig {
    Unit,
    Bool,
    I64,
    Text,
    T,
    K,
    V,
    List(&'static Sig),
    Map,
    Opt(&'static Sig),
    /// `Result<_, I64>`: every library error is a code.
    Res(&'static Sig),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    View,
    Edit,
    Move,
}

/// Capability an element type needs for the method to exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    /// `T` supports `==`.
    Equal,
    /// `T` is I64 or String.
    Order,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: &'static str,
    pub mode: Mode,
    pub sig: Sig,
}

/// `Module("fs")` is called `fs.Name(..)` after `use std.fs;`. `Method` takes
/// the first parameter as its receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Module(&'static str),
    Method,
    /// `Map()` builds an empty map from the expected type.
    Constructor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub alloc: bool,
    pub io: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct LibFn {
    pub id: LibId,
    pub place: Place,
    pub name: &'static str,
    pub params: &'static [Param],
    pub result: Sig,
    pub effects: Effects,
    pub need: Need,
    /// C symbol. For `Array` and `Map` it is a prefix: `nx_list_insert` is
    /// emitted as `nx_list_insert_<N>` by `NX_LIST(N, E)`.
    pub symbol: &'static str,
}

impl LibFn {
    /// Methods of `Array` and `Map` work on values of any type, so the
    /// interpreter applies them to its own values instead of `stdlib::call`.
    pub fn is_generic(&self) -> bool {
        self.place == Place::Constructor
            || (self.place == Place::Method
                && matches!(self.params[0].sig, Sig::List(Sig::T) | Sig::Map))
    }
}

const fn v(name: &'static str, sig: Sig) -> Param {
    Param {
        name,
        mode: Mode::View,
        sig,
    }
}
const fn e(name: &'static str, sig: Sig) -> Param {
    Param {
        name,
        mode: Mode::Edit,
        sig,
    }
}
const fn m(name: &'static str, sig: Sig) -> Param {
    Param {
        name,
        mode: Mode::Move,
        sig,
    }
}

const PURE: Effects = Effects {
    alloc: false,
    io: false,
};
const ALLOC: Effects = Effects {
    alloc: true,
    io: false,
};
const IO: Effects = Effects {
    alloc: false,
    io: true,
};
const ALLOC_IO: Effects = Effects {
    alloc: true,
    io: true,
};

const TEXTS: Sig = Sig::List(&Sig::Text);
const INTS: Sig = Sig::List(&Sig::I64);
const ITEMS: Sig = Sig::List(&Sig::T);
const RES_UNIT: Sig = Sig::Res(&Sig::Unit);
const RES_TEXT: Sig = Sig::Res(&Sig::Text);

macro_rules! table {
    ($( $id:ident $place:expr, $name:literal, [$($param:expr),*] => $result:expr, $effects:expr, $need:ident, $symbol:literal; )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u16)]
        pub enum LibId { $($id),* }

        pub const LIBRARY: &[LibFn] = &[
            $(LibFn {
                id: LibId::$id,
                place: $place,
                name: $name,
                params: &[$($param),*],
                result: $result,
                effects: $effects,
                need: Need::$need,
                symbol: $symbol,
            }),*
        ];
    };
}

use Place::{Constructor, Method, Module};
use Sig::{Bool, I64, K, List, Map, Opt, Res, T, Text, Unit, V};

table! {
    // std.console
    ConsolePrintln Module("console"), "Println", [v("s", Text)] => RES_UNIT, IO, Nothing, "nx_console_println";
    ConsolePrint Module("console"), "Print", [v("s", Text)] => RES_UNIT, IO, Nothing, "nx_console_print";
    ConsolePrintError Module("console"), "PrintError", [v("s", Text)] => RES_UNIT, IO, Nothing, "nx_console_print_error";
    ConsoleReadLine Module("console"), "ReadLine", [] => Res(&Opt(&Text)), ALLOC_IO, Nothing, "nx_console_read_line";
    // std.cli
    CliArgs Module("cli"), "Args", [] => TEXTS, ALLOC_IO, Nothing, "nx_cli_args";
    CliGet Module("cli"), "Get", [v("index", I64)] => Opt(&Text), ALLOC_IO, Nothing, "nx_cli_get";
    CliRequire Module("cli"), "Require", [v("index", I64)] => RES_TEXT, ALLOC_IO, Nothing, "nx_cli_require";
    CliPositional Module("cli"), "Positional", [v("index", I64), v("default", Text)] => RES_TEXT, ALLOC_IO, Nothing, "nx_cli_positional";
    // std.fs
    FsReadText Module("fs"), "ReadText", [v("path", Text)] => RES_TEXT, ALLOC_IO, Nothing, "nx_fs_read_text";
    FsReadLines Module("fs"), "ReadLines", [v("path", Text)] => Res(&TEXTS), ALLOC_IO, Nothing, "nx_fs_read_lines";
    FsWriteText Module("fs"), "WriteText", [v("path", Text), v("text", Text)] => RES_UNIT, IO, Nothing, "nx_fs_write_text";
    FsAppendText Module("fs"), "AppendText", [v("path", Text), v("text", Text)] => RES_UNIT, IO, Nothing, "nx_fs_append_text";
    FsExists Module("fs"), "Exists", [v("path", Text)] => Bool, IO, Nothing, "nx_fs_exists";
    FsIsDir Module("fs"), "IsDir", [v("path", Text)] => Bool, IO, Nothing, "nx_fs_is_dir";
    FsSize Module("fs"), "Size", [v("path", Text)] => Res(&I64), IO, Nothing, "nx_fs_size";
    FsListDir Module("fs"), "ListDir", [v("path", Text)] => Res(&TEXTS), ALLOC_IO, Nothing, "nx_fs_list_dir";
    FsCreateDir Module("fs"), "CreateDir", [v("path", Text)] => RES_UNIT, IO, Nothing, "nx_fs_create_dir";
    FsDelete Module("fs"), "Delete", [v("path", Text)] => RES_UNIT, IO, Nothing, "nx_fs_delete";
    FsDeleteDir Module("fs"), "DeleteDir", [v("path", Text)] => RES_UNIT, IO, Nothing, "nx_fs_delete_dir";
    FsRename Module("fs"), "Rename", [v("from", Text), v("to", Text)] => RES_UNIT, IO, Nothing, "nx_fs_rename";
    // std.parse, std.text, std.app
    ParseI64 Module("parse"), "I64", [v("s", Text)] => Res(&I64), PURE, Nothing, "nx_parse_i64";
    TextFromI64 Module("text"), "FromI64", [v("n", I64)] => Text, ALLOC, Nothing, "nx_text_from_i64";
    TextFromScalars Module("text"), "FromScalars", [v("codes", INTS)] => RES_TEXT, ALLOC, Nothing, "nx_text_from_scalars";
    TextJoin Module("text"), "Join", [v("parts", TEXTS), v("separator", Text)] => Text, ALLOC, Nothing, "nx_text_join";
    AppDescribe Module("app"), "Describe", [v("error", I64)] => Text, ALLOC, Nothing, "nx_app_describe";
    // String
    TextByteLen Method, "ByteLen", [v("self", Text)] => I64, PURE, Nothing, "nx_text_byte_len";
    TextScalarLen Method, "ScalarLen", [v("self", Text)] => I64, PURE, Nothing, "nx_text_scalar_len";
    TextIsEmpty Method, "IsEmpty", [v("self", Text)] => Bool, PURE, Nothing, "nx_text_is_empty";
    TextConcat Method, "Concat", [v("self", Text), v("other", Text)] => Text, ALLOC, Nothing, "nx_text_concat";
    TextAppend Method, "Append", [e("self", Text), v("other", Text)] => Unit, ALLOC, Nothing, "nx_text_append";
    TextSliceBytes Method, "SliceBytes", [v("self", Text), v("start", I64), v("end", I64)] => RES_TEXT, ALLOC, Nothing, "nx_text_slice_bytes";
    TextScalars Method, "Scalars", [v("self", Text)] => INTS, ALLOC, Nothing, "nx_text_scalars";
    TextLines Method, "Lines", [v("self", Text)] => TEXTS, ALLOC, Nothing, "nx_text_lines";
    TextWords Method, "Words", [v("self", Text)] => TEXTS, ALLOC, Nothing, "nx_text_words";
    TextSplit Method, "Split", [v("self", Text), v("separator", Text)] => TEXTS, ALLOC, Nothing, "nx_text_split";
    TextTrim Method, "Trim", [v("self", Text)] => Text, ALLOC, Nothing, "nx_text_trim";
    TextTrimStart Method, "TrimStart", [v("self", Text)] => Text, ALLOC, Nothing, "nx_text_trim_start";
    TextTrimEnd Method, "TrimEnd", [v("self", Text)] => Text, ALLOC, Nothing, "nx_text_trim_end";
    TextContains Method, "Contains", [v("self", Text), v("part", Text)] => Bool, PURE, Nothing, "nx_text_contains";
    TextStartsWith Method, "StartsWith", [v("self", Text), v("part", Text)] => Bool, PURE, Nothing, "nx_text_starts_with";
    TextEndsWith Method, "EndsWith", [v("self", Text), v("part", Text)] => Bool, PURE, Nothing, "nx_text_ends_with";
    TextIndexOf Method, "IndexOf", [v("self", Text), v("part", Text)] => Opt(&I64), PURE, Nothing, "nx_text_index_of";
    TextReplace Method, "Replace", [v("self", Text), v("from", Text), v("to", Text)] => Text, ALLOC, Nothing, "nx_text_replace";
    TextRepeat Method, "Repeat", [v("self", Text), v("count", I64)] => Text, ALLOC, Nothing, "nx_text_repeat";
    TextPadStart Method, "PadStart", [v("self", Text), v("width", I64)] => Text, ALLOC, Nothing, "nx_text_pad_start";
    TextPadEnd Method, "PadEnd", [v("self", Text), v("width", I64)] => Text, ALLOC, Nothing, "nx_text_pad_end";
    TextToUpper Method, "ToUpper", [v("self", Text)] => Text, ALLOC, Nothing, "nx_text_to_upper";
    TextToLower Method, "ToLower", [v("self", Text)] => Text, ALLOC, Nothing, "nx_text_to_lower";
    // Array<T>
    ListLen Method, "Len", [v("self", ITEMS)] => I64, PURE, Nothing, "nx_list_len";
    ListIsEmpty Method, "IsEmpty", [v("self", ITEMS)] => Bool, PURE, Nothing, "nx_list_is_empty";
    ListPush Method, "Push", [e("self", ITEMS), m("value", T)] => Unit, ALLOC, Nothing, "nx_list_push";
    ListPop Method, "Pop", [e("self", ITEMS)] => Opt(&T), PURE, Nothing, "nx_list_pop";
    ListGet Method, "Get", [v("self", ITEMS), v("index", I64)] => Opt(&T), ALLOC, Nothing, "nx_list_get";
    ListInsert Method, "Insert", [e("self", ITEMS), v("index", I64), m("value", T)] => Bool, ALLOC, Nothing, "nx_list_insert";
    ListRemoveAt Method, "RemoveAt", [e("self", ITEMS), v("index", I64)] => Opt(&T), PURE, Nothing, "nx_list_remove_at";
    ListClear Method, "Clear", [e("self", ITEMS)] => Unit, PURE, Nothing, "nx_list_clear";
    ListReverse Method, "Reverse", [e("self", ITEMS)] => Unit, PURE, Nothing, "nx_list_reverse";
    ListSort Method, "Sort", [e("self", ITEMS)] => Unit, ALLOC, Order, "nx_list_sort";
    ListContains Method, "Contains", [v("self", ITEMS), v("value", T)] => Bool, PURE, Equal, "nx_list_contains";
    ListIndexOf Method, "IndexOf", [v("self", ITEMS), v("value", T)] => Opt(&I64), PURE, Equal, "nx_list_index_of";
    // Map<K,V>
    MapNew Constructor, "Map", [] => Map, ALLOC, Nothing, "nx_map_new";
    MapLen Method, "Len", [v("self", Map)] => I64, PURE, Nothing, "nx_map_len";
    MapIsEmpty Method, "IsEmpty", [v("self", Map)] => Bool, PURE, Nothing, "nx_map_is_empty";
    MapSet Method, "Set", [e("self", Map), m("key", K), m("value", V)] => Unit, ALLOC, Nothing, "nx_map_set";
    MapGet Method, "Get", [v("self", Map), v("key", K)] => Opt(&V), ALLOC, Nothing, "nx_map_get";
    MapGetOr Method, "GetOr", [v("self", Map), v("key", K), v("default", V)] => V, ALLOC, Nothing, "nx_map_get_or";
    MapHas Method, "Has", [v("self", Map), v("key", K)] => Bool, PURE, Nothing, "nx_map_has";
    MapRemove Method, "Remove", [e("self", Map), v("key", K)] => Opt(&V), PURE, Nothing, "nx_map_remove";
    MapKeys Method, "Keys", [v("self", Map)] => List(&K), ALLOC, Nothing, "nx_map_keys";
    MapValues Method, "Values", [v("self", Map)] => List(&V), ALLOC, Nothing, "nx_map_values";
    MapClear Method, "Clear", [e("self", Map)] => Unit, PURE, Nothing, "nx_map_clear";
}

pub fn entry(id: LibId) -> &'static LibFn {
    &LIBRARY[id as usize]
}

/// `module` is the last segment of `std.<module>`.
pub fn module_function(module: &str, name: &str) -> Option<&'static LibFn> {
    LIBRARY
        .iter()
        .find(|f| matches!(f.place, Module(m) if m == module) && f.name == name)
}

pub fn is_module(module: &str) -> bool {
    LIBRARY
        .iter()
        .any(|f| matches!(f.place, Module(m) if m == module))
}

/// `receiver` is `Sig::Text`, `Sig::List(&Sig::T)` or `Sig::Map`.
pub fn method(receiver: Sig, name: &str) -> Option<&'static LibFn> {
    LIBRARY
        .iter()
        .find(|f| f.place == Method && f.params[0].sig == receiver && f.name == name)
}
