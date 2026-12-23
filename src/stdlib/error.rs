//! Library error codes and their text.
pub const OVERFLOW: i64 = 30;
pub const MOCK_EMPTY: i64 = -9000;
pub const CONSOLE_READ: i64 = -9001;
pub const CONSOLE_WRITE: i64 = -9002;
pub const PARSE_SYNTAX: i64 = -9101;
pub const PARSE_RANGE: i64 = -9102;
pub const SLICE_RANGE: i64 = -9110;
pub const SLICE_BOUNDARY: i64 = -9111;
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
pub const OTHER_FILE: i64 = -9299;
pub const MISSING_ARGUMENT: i64 = -9301;

fn known(code: i64) -> Option<&'static str> {
    Some(match code {
        OVERFLOW => "el resultado no cabe en I64",
        MOCK_EMPTY => "el entorno simulado no tiene respuesta",
        CONSOLE_READ => "no se pudo leer de la consola",
        CONSOLE_WRITE => "no se pudo escribir en la consola",
        PARSE_SYNTAX => "el texto no es un número entero",
        PARSE_RANGE => "el número no cabe en I64",
        SLICE_RANGE => "el corte se sale del texto",
        SLICE_BOUNDARY => "el corte parte un carácter",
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
        OTHER_FILE => "falló la operación de archivo",
        MISSING_ARGUMENT => "falta un argumento",
        _ => return None,
    })
}

pub fn describe(code: i64) -> String {
    known(code).map_or_else(|| format!("error {code}"), str::to_owned)
}

/// Line written to standard error when `Main` returns `Err(code)`.
pub fn report(code: i64, last: Option<&(i64, String)>) -> String {
    match (known(code), last) {
        (Some(text), Some((failed, path))) if *failed == code => {
            format!("error {code}: {text}: {path}")
        }
        (Some(text), _) => format!("error {code}: {text}"),
        (None, _) => format!("error {code}"),
    }
}
