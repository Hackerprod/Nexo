//! `nexo test`: qué funciones encuentra, qué dice de cada fallo y cómo aísla cada prueba.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Una carpeta nueva con esos archivos.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pruebas").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// Código, salida sin el tiempo que tardó y salida de errores.
fn nexo(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(dir).arg("test").args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\r', "").replace("red\\", "red/");
    let out: String = text(o.stdout).lines().map(|l| match l.rsplit_once(" (") { Some((l, t)) if t.ends_with(" s)") => format!("{l}\n"), _ => format!("{l}\n") }).collect();
    (o.status.code().unwrap_or(-1), out, text(o.stderr))
}

const SUMA: &str = "use std.test;

fn Suma(a: view I64, b: view I64) -> I64 {
    return a + b;
}

fn TestSuma() {
    Print(\"no se ve\");
    AssertEq(Suma(1, 2), 3);
}

fn TestResta() {
    Print(\"antes\");
    AssertEq(Suma(1, -2), 1);
}

fn TestCondicion() {
    test.Check(Suma(1, 1) == 3, \"uno y uno\");
}

fn TestDevuelve() -> Result<(), I64> {
    return Err(-9201);
}

fn TestIndice() {
    let xs = [1];
    Print(xs[Suma(1, 1)]);
}

fn Testigo() {
    Fail(\"no es una prueba\");
}

fn TestConDato(n: view I64) {
}
";

#[test]
fn failures_say_where_and_why() {
    let dir = folder("fallos", &[("suma.n", SUMA)]);
    let (code, out, err) = nexo(&dir, &["suma.n"]);
    assert_eq!(out, "suma.n
  bien   TestSuma
  FALLA  TestResta
         AssertEq: -1 no es igual a 1
         --> suma.n:14:5
             AssertEq(Suma(1, -2), 1);
         salida:
           antes
  FALLA  TestCondicion
         uno y uno
         --> suma.n:18:5
             test.Check(Suma(1, 1) == 3, \"uno y uno\");
  FALLA  TestDevuelve
         devuelve un error: no existe el archivo o la carpeta (-9201)
         --> suma.n:21:4
             fn TestDevuelve() -> Result<(), I64> {
  FALLA  TestIndice
         índice 2 fuera de rango (longitud 1)
         --> suma.n:27:5
             Print(xs[Suma(1, 1)]);

5 pruebas: 1 bien, 4 fallan
");
    assert!(err.starts_with("aviso: suma.n:34:4: `TestConDato` no se ejecuta"), "{err}");
    assert_eq!(code, 1);
    let (code, out, _) = nexo(&dir, &["--filter", "Suma"]);
    assert_eq!((code, out.as_str()), (0, "suma.n\n  bien   TestSuma\n\n1 prueba: 1 bien\n"));
}

#[test]
fn expected_failures_and_own_limits() {
    let dir = folder("opciones", &[("a.n", "@derive(Format)
enum Fallo { Vacio, Largo(I64) }
fn Div(a: view I64, b: view I64) -> I64 { return a / b; }
@test(fails: \"división por cero\")
fn TestCero() { Print(Div(1, 0)); }
@test(fails: \"Largo(3)\", timeout: 5)
fn TestError() -> Result<(), Fallo> { return Err(Fallo.Largo(3)); }
@test(fails: \"división por cero\")
fn TestOtroMotivo() { Print([1][Div(4, 2)]); }
@test(fails: \"error\")
fn TestOtroError() -> Result<(), Fallo> { return Err(Fallo.Vacio); }
@test(fails: \"nada\")
fn TestNoFalla() { }
@test(fails: \"acaba\", timeout: 0.3)
fn TestLenta() { while true { } }
@test(timeout: 5)
fn TestDeSobra() { }
")]);
    // El límite de cada prueba manda sobre el de la orden, que aquí no daría tiempo a nada.
    let (code, out, err) = nexo(&dir, &["--timeout", "0.3"]);
    let lines: Vec<_> = out.lines().filter(|l| !l.starts_with("          ") && !l.is_empty()).map(str::trim).collect();
    assert_eq!(lines, [
        "a.n", "bien   TestCero", "bien   TestError",
        "FALLA  TestOtroMotivo", "tenía que fallar con `división por cero` y falla con otro motivo: índice 2 fuera de rango (longitud 1)", "--> a.n:9:23",
        "FALLA  TestOtroError", "tenía que fallar con `error` y devuelve un error: Fallo.Vacio", "--> a.n:11:4",
        "FALLA  TestNoFalla", "tenía que fallar con `nada` y acaba bien", "--> a.n:13:4",
        "FALLA  TestLenta", "no acaba en 0.3 s", "--> a.n:15:4",
        "bien   TestDeSobra", "7 pruebas: 3 bien, 4 fallan",
    ], "{out}{err}");
    assert_eq!(code, 1);
    let (_, out, _) = nexo(&dir, &["--json", "--filter", "NoFalla"]);
    assert!(out.contains("\"fails\":\"nada\",\"passed\":false,\"failure\":{\"kind\":\"expected\","), "{out}");
    let (_, out, _) = nexo(&dir, &["--json", "--filter", "Cero"]);
    assert!(out.contains("\"fails\":\"división por cero\",\"passed\":true,\"failure\":null"), "{out}");
    // Con una librería de C son otros procesos, y vale lo mismo.
    let dir = folder("opciones_c", &[
        ("a.n", "@link(\"c.c\") unsafe mod c;\n@test(fails: \"por cero\")\nfn TestCero() { Print(1 / c.Cero()); }\n@test(timeout: 0.3)\nfn TestLenta() { while c.Cero() == 0 { } }\n"),
        ("c.n", "@extern(\"cero\") pub fn Cero() -> I64 with unrestricted;\n"), ("c.c", "long long cero(void) { return 0; }\n"),
    ]);
    let (_, out, err) = nexo(&dir, &["a.n"]);
    assert!(out.contains("bien   TestCero") && out.contains("no acaba en 0.3 s"), "{out}{err}");
}

#[test]
fn functions_that_cannot_run_are_told() {
    let dir = folder("no_pruebas", &[("a.n", "struct Mudo { x: I64; }
fn TestA(n: view I64) { }
fn TestB<T>() { }
fn TestC() -> I64 { return 1; }
fn TestD() -> Result<(), Mudo> { return Ok(()); }
gen fn TestE() -> I64 { yield 1; }
fn TestF() { }
")]);
    let (code, out, err) = nexo(&dir, &["--filter", "TestF"]);
    assert_eq!((code, out.as_str()), (0, "a.n\n  bien   TestF\n\n1 prueba: 1 bien\n"));
    let why: Vec<_> = err.lines().map(|l| l.split(". Una prueba").next().unwrap()).collect();
    assert_eq!(why, [
        "aviso: a.n:2:4: `TestA` no se ejecuta: lleva parámetros que no implementan `test.Fixture`", "aviso: a.n:3:4: `TestB` no se ejecuta: es genérica",
        "aviso: a.n:4:4: `TestC` no se ejecuta: devuelve otra cosa",
        "aviso: a.n:5:4: `TestD` no se ejecuta: su error no se puede imprimir; ponle `@derive(Format)`",
        "aviso: a.n:6:8: `TestE` no se ejecuta: es un generador",
    ]);
}

#[test]
fn json_has_the_same() {
    let dir = folder("json", &[("suma.n", SUMA), ("mal.n", "fn TestX() { AssertEq(1, \"a\"); }")]);
    let (code, out, _) = nexo(&dir, &["--json", "--filter", "TestR"]);
    assert_eq!(code, 1);
    for part in [
        "{\"passed\":0,\"failed\":1,\"ms\":",
        "\"tests\":[{\"name\":\"TestResta\",\"file\":\"suma.n\",\"line\":12,\"column\":4,\"fails\":null,\"passed\":false,\"failure\":{\"kind\":\"failure\",\"message\":\"AssertEq: -1 no es igual a 1\",\"file\":\"suma.n\",\"line\":14,\"column\":5},\"stdout\":\"antes\\n\",\"stderr\":\"\",\"ms\":",
        "\"errors\":[{\"code\":\"NX-E0102\",",
        "\"warnings\":[\"suma.n:34:4: ",
    ] { assert!(out.contains(part), "falta {part}\n{out}"); }
}

#[test]
fn nothing_to_run_is_not_a_success() {
    let dir = folder("nada", &[("a.n", "fn Main() {\n}\n"), ("roto.n", "fn (")]);
    let (code, out, err) = nexo(&dir, &[]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("no hay ninguna prueba"), "{err}");
    assert_eq!(nexo(&dir, &["no_esta.n"]).0, 2);
    assert_eq!(nexo(&dir, &["--timeout", "0"]).0, 2);
    assert_eq!(nexo(&dir, &["--otra"]).0, 2);
    // Un programa con pruebas que no compila cuenta como fallo, y los demás se prueban igual.
    let dir = folder("a_medias", &[("a.n", "fn TestA() { Print(z); }"), ("b.n", "fn TestB() { }")]);
    let (code, out, err) = nexo(&dir, &[]);
    assert_eq!((code, out.as_str()), (1, "b.n\n  bien   TestB\n\n1 prueba: 1 bien, 1 programa no compila\n"));
    assert!(err.contains("NX-E0101"), "{err}");
}

#[test]
fn modules_run_once_from_their_program() {
    let dir = folder("modulos", &[
        ("main.n", "mod red;\nfn Main() { }\nfn TestMain() { }\n"),
        ("otro.n", "mod red;\nfn TestOtro() { }\n"),
        ("red.n", "pub mod http;\nfn TestRed() { }\n"),
        ("red/http.n", "use package.red;\nfn TestHttp() { }\n"),
        (".oculta/x.n", "fn TestOculta() { }\n"),
    ]);
    let names = |args: &[&str]| -> Vec<String> {
        let (code, out, err) = nexo(&dir, args);
        assert_eq!(code, 0, "{out}{err}");
        out.lines().filter_map(|l| l.strip_prefix("  bien   ")).map(str::to_owned).collect()
    };
    assert_eq!(names(&[]), ["TestMain", "red.TestRed", "red.http.TestHttp", "TestOtro"]);
    assert_eq!(names(&["red/http.n"]), ["red.http.TestHttp"]);
    assert_eq!(names(&["red"]), ["red.http.TestHttp"]);
    assert_eq!(names(&["red.n"]), ["red.TestRed", "red.http.TestHttp"]);
    assert_eq!(names(&["otro.n"]), ["TestOtro", "red.TestRed", "red.http.TestHttp"]);
}

#[test]
fn each_test_is_alone() {
    let dir = folder("aisladas", &[("sub/a.n", "use std.app;
use std.console;
use std.fs;
use std.net;
use std.test;
fn TestEscribe() -> Result<(), app.Error> {
    let f = \"{test.TempDir()}/x.txt\";
    fs.WriteText(f, \"hola\")?;
    AssertEq(fs.ReadText(f)?, \"hola\");
    AssertEq(fs.ReadText(\"dato.txt\")?, \"dato\");
    return Ok(());
}
fn TestVacia() -> Result<(), app.Error> {
    AssertEq(Len(fs.ListDir(test.TempDir())?), 0);
    AssertEq(console.ReadLine()?, None);
    return Ok(());
}
fn TestRed() { AssertEq(test.Error(Escuchar()), -9511); }
fn Escuchar() -> Result<I64, app.Error> { let l = net.Listen(\"127.0.0.1:0\")?; return Ok(1); }
fn TestBucle() { Print(\"empieza\"); while true { } }
fn TestPila() { Print(Abajo(0)); }
fn Abajo(n: view I64) -> I64 { return Abajo(n + 1) + 1; }
fn TestDespues() { }
"), ("sub/dato.txt", "dato"), ("m.n", "fn TestMemoria() {\n    var xs: List<String> = [];\n    while true { edit xs.Push(\"x\".Repeat(10000)); }\n}\n")]);
    let (code, out, err) = nexo(&dir, &["sub", "--timeout", "2"]);
    let lines: Vec<_> = out.lines().filter(|l| l.starts_with("  ") && !l.starts_with("   ")).collect();
    assert_eq!(lines, ["  bien   TestEscribe", "  bien   TestVacia", "  bien   TestRed", "  FALLA  TestBucle", "  FALLA  TestPila", "  bien   TestDespues"], "{out}{err}");
    assert!(out.contains("no acaba en 2 s") && out.contains("se agotó la pila de llamadas"), "{out}");
    assert_eq!(code, 1);
    // Con la red abierta, escuchar va bien y la prueba que esperaba el error falla.
    let (_, out, _) = nexo(&dir, &["sub", "--net", "--filter", "TestRed"]);
    assert!(out.contains("se esperaba un error y hay un valor: 1"), "{out}");
    if cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        let (_, out, _) = nexo(&dir, &["m.n", "--memory", "100"]);
        assert!(out.contains("usa más de 100 MB de memoria"), "{out}");
    }
}

#[test]
fn checks_of_the_library() {
    let dir = folder("std_test", &[("a.n", "use std.test;
fn TestBien() {
    test.Check(true);
    test.NotEqual(1, 2);
    test.Near(0.1 + 0.2, 0.3);
    test.Near(10.0, 11.0, 1.5);
    test.Contains(\"hola\", \"ol\");
    let bien: Result<I64, String> = Ok(1);
    let mal: Result<I64, String> = Err(\"no\");
    AssertEq(test.Value(bien), 1);
    AssertEq(test.Error(mal), \"no\");
}
fn TestA() { test.Check(false); }
fn TestB() { test.NotEqual(\"a\", \"a\"); }
fn TestC() { test.Near(1.0, 1.1, 0.01); }
fn TestD() { test.Contains(\"hola\", \"x\"); }
fn TestE() { let r: Result<I64, String> = Err(\"no\"); Print(test.Value(r)); }
fn TestF() { let r: Result<I64, String> = Ok(4); Print(test.Error(r)); }
fn TestG() { test.Near(0.0 / 0.0, 1.0); }
")]);
    let (_, out, err) = nexo(&dir, &[]);
    let why: Vec<_> = out.lines().filter(|l| l.starts_with("         ") && !l.starts_with("          ")).map(str::trim).collect();
    assert_eq!(why, [
        "la condición no se cumple", "--> a.n:13:14",
        "los dos valores son a", "--> a.n:14:14",
        "1.0 y 1.1 se separan más de 0.01", "--> a.n:15:14",
        "no contiene \"x\": hola", "--> a.n:16:14",
        "se esperaba un valor y hay un error: no", "--> a.n:17:60",
        "se esperaba un error y hay un valor: 4", "--> a.n:18:56",
        "NaN y 1.0 se separan más de 1e-9", "--> a.n:19:14",
    ], "{out}{err}");
}

#[test]
fn programs_with_c_libraries_are_tested_too() {
    let dir = folder("con_c", &[
        ("a.n", "@link(\"doble.c\") unsafe mod doble;\nuse std.net;\nuse std.test;\nfn TestDoble() { AssertEq(doble.Doble(4), 8); }\nfn TestMal() {\n    test.Check(doble.Doble(4) == 9);\n}\nfn TestError() -> Result<(), String> { return Err(\"vaya\"); }\nfn TestRed() { AssertEq(net.Listen(\"127.0.0.1:0\").IsOk(), false); }\nfn TestGolpe() { Print(doble.Caer()); }\nfn TestCarpeta() { test.Check(not test.TempDir().IsEmpty()); }\n"),
        ("doble.n", "@extern(\"doble\") pub fn Doble(n: view I64) -> I64 with unrestricted;\n@extern(\"caer\") pub fn Caer() -> I64 with unrestricted;\n"),
        ("doble.c", "#include <stdint.h>\n#include <stdlib.h>\nint64_t doble(int64_t n) { return n * 2; }\nint64_t caer(void) { _Exit(7); }\n"),
    ]);
    let (code, out, err) = nexo(&dir, &["a.n"]);
    let lines: Vec<_> = out.lines().filter(|l| l.starts_with("  ") && !l.contains("a.n:") && !l.starts_with("             ")).map(str::trim).collect();
    assert_eq!(lines, [
        "bien   TestDoble", "FALLA  TestMal", "la condición no se cumple", "FALLA  TestError", "devuelve un error: vaya",
        "bien   TestRed", "FALLA  TestGolpe", lines.get(7).copied().unwrap_or(""), "bien   TestCarpeta",
    ], "{out}{err}");
    assert!(out.contains("se cerró de golpe") && out.contains("--> a.n:6:5"), "{out}");
    assert_eq!(code, 1);
}

#[test]
fn documentation_examples_run() {
    let guide = "# Guía
```nexo
fn Main() {
    Print(1);
    Print(2);
}
```
```salida
1
3
```
```nexo compile_fail NX-E0102
fn Main() { let x: I64 = \"a\"; }
```
```nexo compile_fail NX-E0101
fn Main() { let x: I64 = \"a\"; }
```
```nexo compile_fail NX-E0101
fn Main() { }
```
```nexo compile_fail
fn Main() { }
```
- lista:
  ```nexo
  fn Main() { let y: I64 = \"a\"; }
  ```
```nexo no_run
fn Main() { while true { } }
```
```nexo timeout=0.5
fn Main() { while true { } }
```
```nexo norun
fn Main() { }
```
```nexo
struct SinMain {
    x: I64;
}
```
```nexo
fn Main() { Fail(\"adrede\"); }
```
```
no es nexo
```
";
    let module = "// Suma.\n//\n// ```nexo\n// mod suma;\n// fn Main() { Print(suma.Suma(1, 2)); }\n// ```\n// ```salida\n// 3\n// ```\npub fn Suma(a: view I64, b: view I64) -> I64 with unrestricted { return a + b; }\n";
    let dir = folder("guia", &[("guia.md", guide), ("suma.n", module)]);
    let (code, out, err) = nexo(&dir, &["--doc"]);
    let lines: Vec<_> = out.lines().filter(|l| !l.starts_with("          ") && !l.is_empty()).map(str::trim).collect();
    assert_eq!(lines, [
        "guia.md",
        "FALLA  línea 2", "no escribe la salida del ejemplo: se esperaba `3` y escribe `2`", "--> guia.md:10:1", "salida:",
        "bien   línea 12",
        "FALLA  línea 15", "se esperaba el error NX-E0101 y hay NX-E0102: se esperaba `I64` y hay `String`", "--> guia.md:16:26",
        "FALLA  línea 18", "se esperaba el error NX-E0101 y el ejemplo no tiene ninguno", "--> guia.md:18:1",
        "FALLA  línea 21", "`compile_fail` necesita el código del error que se espera, como `compile_fail NX-E0102`", "--> guia.md:21:1",
        "FALLA  línea 25", "NX-E0102: se esperaba `I64` y hay `String`", "--> guia.md:26:28",
        "bien   línea 28",
        "FALLA  línea 31", "no acaba en 0.5 s", "--> guia.md:31:1",
        "FALLA  línea 34", "no conozco `norun` detrás de ```nexo; valen `compile_fail NX-E…`, `no_run`, `net`, `timeout=SEGUNDOS` y `memory=MB`", "--> guia.md:34:1",
        "bien   línea 37",
        "FALLA  línea 42", "adrede", "--> guia.md:43:13",
        "suma.n", "bien   línea 3",
        "12 pruebas: 4 bien, 8 fallan",
    ], "{out}{err}");
    assert_eq!(code, 1);
}

/// Los ejemplos llevan sus propias pruebas.
#[test]
fn examples_pass_their_tests() {
    let (code, out, err) = nexo(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos"), &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.matches("  bien   ").count() >= 29, "{out}");
}

#[test]
fn parameters_are_prepared() {
    let dir = folder("preparadas", &[("a.n", r#"use std.app;
use std.test;

struct Base { filas: List<I64>; }
impl test.Fixture for Base {
    fn Prepare() -> Result<Base, app.Error> { return Ok(Base([1, 2])); }
}
impl Resource for Base {
    fn Close(self: edit) { Print("recoge {self.filas.Len()}"); }
}
struct Rota { }
impl test.Fixture for Rota {
    fn Prepare() -> Result<Rota, app.Error> { return Err(app.Fail("no hay conexión")); }
}
fn TestCrece(b: edit Base) {
    edit b.filas.Push(3);
    AssertEq(b.filas.Len(), 3);
}
fn TestOtraVez(b: view Base, c: move Base) {
    AssertEq(b.filas.Len() + c.filas.Len(), 4);
}
fn TestRota(r: view Rota) { }
fn TestFalla(b: edit Base) {
    edit b.filas.Push(9);
    Fail("adrede");
}
"#)]);
    let (code, out, _) = nexo(&dir, &[]);
    assert_eq!(code, 1);
    assert_eq!(out, "a.n\n  bien   TestCrece\n  bien   TestOtraVez\n  FALLA  TestRota\n         no se pudo preparar `r`: no hay conexión\n         --> a.n:22:21\n             fn TestRota(r: view Rota) { }\n  FALLA  TestFalla\n         adrede\n         --> a.n:25:5\n             Fail(\"adrede\");\n\n4 pruebas: 2 bien, 2 fallan\n");
    // Cada prueba tiene lo suyo: lo que cambió la primera no lo ve la segunda, y al acabar se recoge.
    let (_, json, _) = nexo(&dir, &["--json", "--filter", "TestCrece"]);
    assert!(json.contains(r#""stdout":"recoge 3\n""#), "{json}");
}

#[test]
fn programs_that_must_not_compile() {
    let dir = folder("no_compilan", &[
        ("bien.n", "// compile_fail NX-E0412\nfn Rapida() with no_alloc { let x = [1]; }\nfn Main() { }\n"),
        ("compila.n", "// compile_fail NX-E0412\nfn Main() { }\n"),
        ("otro.n", "// compile_fail NX-E0412\nfn Main() { let x: I64 = \"a\"; }\n"),
    ]);
    let (code, out, _) = nexo(&dir, &[]);
    assert_eq!(code, 1);
    assert_eq!(out, "bien.n\n  bien   compile_fail NX-E0412\ncompila.n\n  FALLA  compile_fail NX-E0412\n         se esperaba el error NX-E0412 y compila\n         --> compila.n:1:1\n             // compile_fail NX-E0412\notro.n\n  FALLA  compile_fail NX-E0412\n         se esperaba el error NX-E0412 y hay NX-E0102: se esperaba `I64` y hay `String`\n         --> otro.n:2:26\n             fn Main() { let x: I64 = \"a\"; }\n\n3 pruebas: 1 bien, 2 fallan\n");
}

#[test]
fn async_tests_run_their_tasks() {
    let dir = folder("async", &[("a.n", r#"use std.task;
use std.test;

struct Base { n: I64 }
impl test.Fixture for Base {
    fn Prepare() -> Result<Base, I64> { return Ok(Base(3)); }
}
async fn Doble(x: view I64) -> I64 { await task.Sleep(1); return x * 2; }
async fn TestTareas() {
    region r(capacity: 0) {
        let a = r.Spawn(Doble(2));
        let b = r.Spawn(Doble(3));
        match await move a { Completed(n) => { AssertEq(n, 4); }, Cancelled => { Fail("a"); } }
        match await move b { Completed(n) => { AssertEq(n, 5); }, Cancelled => { Fail("b"); } }
    }
}
async fn TestError() -> Result<(), I64> { await task.Yield(); return Err(-9201); }
async fn TestPreparada(b: edit Base) { b.n += await Doble(1); AssertEq(b.n, 5); }
@test(timeout: 1)
async fn TestSinFin() { while true { await task.Sleep(10); } }
async fn TestNadie() { let c = task.NewChannel<I64>(1); await c.Receive(); }
"#)]);
    let (code, out, err) = nexo(&dir, &[]);
    assert_eq!(code, 1, "{out}{err}");
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("  ") && !l.starts_with("             ") && !l.contains("-->")).collect();
    assert_eq!(lines, ["  FALLA  TestTareas", "         AssertEq: 6 no es igual a 5", "  FALLA  TestError", "         devuelve un error: no existe el archivo o la carpeta (-9201)", "  bien   TestPreparada", "  FALLA  TestSinFin", "         no acaba en 1 s", "  FALLA  TestNadie", "         todas las tareas esperan algo y nadie puede despertarlas"]);
}
