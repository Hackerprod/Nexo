//! Un programa que usa una librería de C: compilada con él, estática y dinámica.
use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let to = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/c")).unwrap().flatten() {
        std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
    }
    to
}
fn nexo(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(dir).args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\r', "");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}
fn expected() -> String { include_str!("c/usa_panel.out").replace('\r', "") }

#[test]
fn source_library_runs() {
    let dir = folder("c_fuente");
    assert_eq!(nexo(&dir, &["run", "usa_panel.n"]), (0, expected(), String::new()));
}

#[test]
#[cfg(unix)]
fn compiled_libraries_run() {
    let dir = folder("c_compilada");
    let shared = if cfg!(target_os = "macos") { "libvista.dylib" } else { "libvista.so" };
    let program = std::fs::read_to_string(dir.join("usa_panel.n")).unwrap().replace("panel.c", "vista");
    std::fs::write(dir.join("usa_panel.n"), program).unwrap();
    let sh = |line: &str| assert!(Command::new("sh").current_dir(&dir).args(["-c", line]).status().unwrap().success(), "{line}");
    sh(&format!("cc -shared -fPIC -o {shared} panel.c"));
    assert_eq!(nexo(&dir, &["run", "usa_panel.n"]), (0, expected(), String::new()));
    // El ejecutable la encuentra desde cualquier carpeta, y también si los dos se llevan juntos a otra.
    assert_eq!(nexo(&dir, &["build", "usa_panel.n", "-o", "junto/salida"]).0, 0);
    let from_root = || String::from_utf8(Command::new(dir.join("junto/salida")).current_dir("/").output().unwrap().stdout).unwrap();
    assert_eq!(from_root(), expected());
    sh(&format!("mv {shared} junto"));
    assert_eq!(from_root(), expected());
    sh("mkdir otra && cc -c panel.c -o panel.o && ar rcs otra/libvista.a panel.o");
    assert_eq!(nexo(&dir, &["build", "usa_panel.n", "-L", "otra", "-o", "salida"]).0, 0);
    let o = Command::new(dir.join("salida")).output().unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), expected());
}

#[test]
fn mistakes_are_explained() {
    let dir = folder("c_errores");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    let check = |main: &str, lib: &str, code: &str| {
        write("m.n", main);
        write("lib.n", lib);
        let (exit, _, error) = nexo(&dir, &["check", "m.n"]);
        assert!(exit == 1 && error.contains(code), "{main}\n{lib}\n{error}");
    };
    let main = "unsafe mod lib;\nfn Main() {}\n";
    check("@extern(\"puts\") fn P(s: view String) -> I32;\nfn Main() {}\n", "", "NX-E1601");
    check("struct Nodo;\nfn Main() {}\n", "", "NX-E1601");
    check("mod lib;\nfn Main() {}\n", "@extern(\"puts\") fn P(s: view String) -> I32;", "NX-E1601");
    check(main, "@extern(\"f\") fn F(s: edit String);", "NX-E1602");
    check(main, "@extern(\"f\") fn F(s: view List<String>);", "NX-E1602");
    check(main, "@extern(\"f\") fn F() -> List<U8>;", "NX-E1602");
    check(main, "@extern(\"f\") fn F<A>(a: view A);", "NX-E1602");
    check(main, "@extern(\"f\") fn F<A: Call(view String) -> String with { call(unrestricted) }>(a: move A);", "NX-E1602");
    check("unsafe mod lib;\nfn Main() { let n = lib.Nodo(); }\n", "pub struct Nodo;", "NX-E1601");
    check(main, "@extern(\"f(); g\") fn F();", "NX-E1602");
    // De una función de C se sabe lo que diga su contrato.
    let sure = "unsafe mod lib;\nfn Cuenta() -> I32 with no_io, no_alloc { return lib.F(); }\nfn Main() {}\n";
    check(sure, "@extern(\"f\") pub fn F() -> I32 with no_io;", "NX-E0412");
    check(sure, "@extern(\"f\") pub fn F() -> I32 with unrestricted;", "NX-E0415");
    write("lib.n", "@extern(\"f\") pub fn F() -> I32 with no_io, no_alloc;");
    assert_eq!(nexo(&dir, &["check", "m.n"]).0, 0);
    // Un recurso de C no se copia, y lo que C guarda no puede prestar variables.
    let panel = "@close(\"cerrar\") pub struct P;\n@extern(\"abrir\") pub fn Abrir() -> P with unrestricted;\nextend P { @extern(\"avisa\") pub fn Avisa<F: CallMut() -> () with { create(unrestricted), copy(unrestricted), call(unrestricted), drop(unrestricted) }>(self: edit, f: move F) with unrestricted; }";
    check("unsafe mod lib;\nfn Main() { let p = lib.Abrir(); let q = p; }\n", panel, "NX-E0201");
    check("unsafe mod lib;\nfn Main() { var p = lib.Abrir(); var n = 0; edit p.Avisa(fn [edit n]() { n += 1; }); }\n", panel, "NX-E1104");
}

#[test]
fn missing_function_and_null_are_reported() {
    let dir = folder("c_faltan");
    std::fs::write(dir.join("m.n"), "@link(\"panel.c\") unsafe mod lib;\nfn Main() { Print(lib.F(1)); }\n").unwrap();
    std::fs::write(dir.join("lib.n"), "@extern(\"no_existe\") pub fn F(x: view I32) -> I32 with unrestricted;").unwrap();
    let (exit, _, error) = nexo(&dir, &["build", "m.n"]);
    assert!(exit == 2 && error.contains("no están en las librerías de C (panel.c): no_existe"), "{error}");
    std::fs::write(dir.join("m.n"), "@link(\"panel.c\") unsafe mod panel;\nfn Main() { let p = panel.AbrirSiempre(\"\"); }\n").unwrap();
    let (exit, _, error) = nexo(&dir, &["run", "m.n"]);
    assert!(exit == 101 && error.contains("fallo: `panel_abrir` devolvió un puntero nulo") && error.contains("m.n:2:"), "{error}");
}

/// Funciones que las cabeceras del sistema ya declaran, con otros tipos.
#[test]
fn system_functions_run() {
    let dir = folder("c_sistema");
    let link = if cfg!(windows) { "ws2_32" } else { "m" };
    std::fs::write(dir.join("m.n"), format!("@link(\"{link}\") unsafe mod sis;\nfn Main() {{ sis.Puts(\"hola\"); Print(sis.Largo(\"año\")); Print(sis.Raiz(9.0)); Print(sis.Red(1)); Print(sis.Entorno(\"NO_ESTA_X\").IsNone()); }}\n")).unwrap();
    std::fs::write(dir.join("sis.n"), "@extern(\"puts\") pub fn Puts(s: view String) -> I32 with unrestricted;\n@extern(\"strlen\") pub fn Largo(s: view String) -> U64 with unrestricted;\n@extern(\"sqrt\") pub fn Raiz(x: view F64) -> F64 with unrestricted;\n@extern(\"htons\") pub fn Red(x: view U16) -> U16 with unrestricted;\n@extern(\"getenv\") pub fn Entorno(s: view String) -> Option<String> with unrestricted;\n").unwrap();
    assert_eq!(nexo(&dir, &["run", "m.n"]), (0, "hola\n4\n3.0\n256\ntrue\n".into(), String::new()));
}
