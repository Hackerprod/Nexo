//! Las órdenes de `nexo` tal como se escriben: qué hacen, qué dicen y con qué código acaban. Casos que encontraron otros usándolo.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ordenes").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files { let p = dir.join(file); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); }
    dir
}
/// Código, salida y salida de errores.
fn said(c: &mut Command) -> (i32, String, String) {
    let o = c.stdin(Stdio::null()).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).replace('\r', "").replace('\\', "/");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}
fn nexo(dir: &Path, args: &[&str]) -> (i32, String, String) { said(Command::new(NEXO).current_dir(dir).args(args)) }

#[test]
fn each_command_explains_itself() {
    let dir = folder("ayuda", &[]);
    for (order, has) in [("build", ["--cc", "--emit-c", "--no-hot"]), ("check", ["--costs", "--trust", "--json"]), ("run", ["--no-hot", "--json", "ejecuta"]), ("test", ["--timeout", "--filter", "--doc"])] {
        let (code, out, err) = nexo(&dir, &[order, "--help"]);
        assert_eq!((code, err.as_str()), (0, ""), "{order}");
        for h in has { assert!(out.contains(h), "{order} no dice {h}:\n{out}"); }
        // Lo de las demás no va.
        assert_eq!(out.lines().filter(|l| l.starts_with("  nexo ")).count(), 1, "{out}");
        for same in [&[order, "-h"][..], &["help", order]] { assert_eq!(nexo(&dir, same), (0, out.clone(), String::new()), "{same:?}"); }
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    assert!(nexo(&dir, &["--help"]).1.contains("nexo repl"));
    assert_eq!(nexo(&dir, &["build", "--ayuda"]).0, 2);
    assert_eq!(nexo(&dir, &["help", "nada"]).0, 2);
    // Detrás del programa es suya.
    std::fs::write(dir.join("a.n"), "use std.cli;\nfn Main() { Print(cli.Args()); }\n").unwrap();
    assert_eq!(nexo(&dir, &["run", "a.n", "--help"]).1, "[--help]\n");
    assert_eq!(nexo(&dir, &["run", "a.n", "--", "-h"]).1, "[-h]\n");
}

#[test]
fn a_project_runs_with_arguments_and_no_path() {
    let dir = folder("argumentos", &[
        ("p/nexo.toml", "[package]\nname = \"demo\"\nversion = \"1.0.0\"\nroot = \"src/app.n\"\n"),
        ("p/src/app.n", "use std.cli;\nfn Main() { Print(cli.Args()); }\n"),
    ]);
    let p = dir.join("p");
    for hot in [&[][..], &["--no-hot"]] {
        for (more, want) in [(&["--", "hola"][..], "[hola]\n"), (&["--", "-x", "--"], "[-x, --]\n"), (&["--"], "[]\n"), (&[], "[]\n"), (&[".", "--", "hola"], "[hola]\n"), (&[".", "hola"], "[hola]\n"), (&["src/app.n", "--", "-x"], "[-x]\n")] {
            let args = [&["run"][..], hot, more].concat();
            assert_eq!(nexo(&p, &args), (0, want.into(), String::new()), "{args:?}");
        }
    }
    let (code, _, err) = nexo(&dir, &["run", "--", "hola"]);
    assert!(code == 2 && err.contains("no hay ningún nexo.toml"), "{err}");
    let (code, _, err) = nexo(&p, &["run", "--nada"]);
    assert!(code == 2 && err.contains("opción desconocida: --nada"), "{err}");
}

/// Un compilador de C que no va no es un fallo de Nexo.
#[cfg(unix)]
#[test]
fn a_broken_c_compiler_is_not_blamed_on_nexo() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("compilador", &[("main.n", "fn Main() { Print(42); }\n"), ("cc-malo", "#!/bin/sh\nexec cc \"$@\" -include falta_esta_cabecera.h\n"), ("cc-escogido", "#!/bin/sh\ncase \"$*\" in *programa.c*|*parte*) echo 'no me gusta' >&2; exit 1;; esac\nexec cc \"$@\"\n")]);
    for f in ["cc-malo", "cc-escogido"] { std::fs::set_permissions(dir.join(f), std::fs::Permissions::from_mode(0o755)).unwrap(); }
    let bad = dir.join("cc-malo").display().to_string();
    // En un `.c` y en varios.
    for (unit, debug) in [("", &[][..]), ("1", &["--debug"])] {
        let mut c = Command::new(NEXO);
        c.current_dir(&dir).args(["build", "--no-hot", "main.n", "-o", "x", "--cc", &bad]).args(debug);
        if !unit.is_empty() { c.env("NEXO_UNIT", unit); }
        let (code, _, err) = said(&mut c);
        assert_eq!(code, 2);
        assert!(err.contains("falta_esta_cabecera.h") && err.contains("no es por el código de Nexo") && err.contains("El código está en") && !err.contains("error de Nexo"), "{err}");
    }
    let (code, _, err) = nexo(&dir, &["build", "--no-hot", "main.n", "-o", "x", "--cc", &dir.join("cc-escogido").display().to_string()]);
    assert!(code == 2 && err.contains("no me gusta") && err.contains("Lo más probable es un error de Nexo"), "{err}");
}

/// `--stack`: un programa pequeño cabe donde hay poco sitio, y agotar la pila se dice igual.
#[test]
fn the_stack_can_be_smaller() {
    let dir = folder("pila", &[("main.n", "use std.cli;\nfn Baja(n: view I64) -> I64 { if n == 0 { return 0; } return 1 + Baja(n - 1); }\nfn Main() { Print(\"{Baja(100)} {1.5} {cli.Args()}\"); if cli.Args().Len() > 0 { Print(Baja(1000000000)); } }\n")]);
    for size in ["512K", "16"] {
        for more in [&["--no-hot"][..], &["--debug"]] {
            let (code, _, err) = nexo(&dir, &[&["build", "main.n", "-o", "x.exe", "--stack", size][..], more].concat());
            assert_eq!(code, 0, "{err}");
            assert_eq!(said(&mut Command::new(dir.join("x.exe"))), (0, "100 1.5 []\n".into(), String::new()));
            let (code, _, err) = said(Command::new(dir.join("x.exe")).arg("mucho"));
            assert!(code == 101 && err.contains("se agotó la pila de llamadas"), "{size} {code} {err}");
        }
        if cfg!(target_os = "linux") {
            nexo(&dir, &["build", "main.n", "-o", "x.exe", "--stack", size, "--no-hot"]);
            assert_eq!(said(Command::new("sh").current_dir(&dir).args(["-c", "ulimit -v 65536; ./x.exe"])).1, "100 1.5 []\n");
        }
    }
    for bad in ["0", "1K", "abc", "-5", "99999999999999999999", "20G", "", "ñ"] { assert_eq!(nexo(&dir, &["build", "main.n", "--stack", bad]).0, 2, "{bad}"); }
    assert_eq!(nexo(&dir, &["build", "main.n", "--stack"]).0, 2);
    assert!(nexo(&dir, &["build", "main.n", "--stack", "16", "--emit-c"]).1.starts_with("#define NX_STACK_BYTES 16777216\n"));
}

/// `--cpu`: el de este equipo sirve, y uno que no existe se dice sin culpar a Nexo.
#[test]
fn a_processor_can_be_chosen() {
    let dir = folder("procesador", &[("main.n", "fn Main() { var xs = [0.1, 0.2, 0.3, 0.4]; for i in 0..<Len(xs) { xs[i] += xs[i] * 3.0; } Print(xs); }\n")]);
    let plain = nexo(&dir, &["run", "--no-hot", "main.n"]);
    if !cfg!(windows) {
        let (code, _, err) = nexo(&dir, &["build", "main.n", "-o", "x.exe", "--cpu", "native"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(said(&mut Command::new(dir.join("x.exe"))), plain);
    }
    let (code, _, err) = nexo(&dir, &["build", "main.n", "-o", "x.exe", "--cpu", "no-existe"]);
    assert!(code == 2 && !err.contains("error de Nexo"), "{err}");
    for bad in ["-O0", "a b", "", "x;y"] { assert_eq!(nexo(&dir, &["build", "main.n", "--cpu", bad]).0, 2, "{bad}"); }
}

/// `@test` vale en una prueba que recibe algo preparado, y sus límites se cumplen.
#[test]
fn a_prepared_test_can_have_its_own_limits() {
    let head = "use std.test;\nuse std.app;\nstruct Caso { n: I64; }\nimpl test.Fixture for Caso { fn Prepare() -> Result<Caso, app.Error> { return Ok(Caso(1)); } }\nstruct Otro { n: I64; }\nfn Main() {}\n";
    let dir = folder("pruebas", &[
        ("bien.n", &format!("{head}@test(timeout: 5)\nfn TestCaso(c: view Caso) {{ AssertEq(c.n, 1); }}\n@test(fails: \"prueba\")\nfn TestFalla(c: view Caso) {{ Fail(\"prueba {{c.n}}\"); }}\n@test(memory: 200)\nfn TestMemoria(c: view Caso) {{ AssertEq(c.n, 1); }}\n")),
        ("lenta.n", &format!("{head}@test(timeout: 1)\nfn TestLenta(c: view Caso) {{ while c.n == 1 {{ }} }}\n")),
        ("mal.n", &format!("{head}@test(timeout: 5)\nfn TestOtro(c: view Otro) {{ AssertEq(c.n, 1); }}\n")),
        ("nombres.n", "fn Test() { Fail(\"no\"); }\nfn Testar() { Fail(\"no\"); }\nfn Test3() {}\nfn TestValido() {}\nfn Main() {}\n"),
        ("ninguna.n", "fn Test() { Fail(\"no\"); }\nfn Testar() { Fail(\"no\"); }\nfn Main() {}\n"),
    ]);
    assert_eq!(nexo(&dir, &["check", "bien.n"]).0, 0);
    let (code, out, err) = nexo(&dir, &["test", "bien.n"]);
    assert!(code == 0 && out.contains("3 pruebas: 3 bien"), "{out}{err}");
    let (code, out, _) = nexo(&dir, &["test", "lenta.n"]);
    assert!(code == 1 && out.contains("FALLA"), "{out}");
    let (code, _, err) = nexo(&dir, &["check", "mal.n"]);
    assert!(code == 1 && err.contains("NX-E0002") && err.contains("test.Fixture"), "{err}");
    let (code, out, _) = nexo(&dir, &["test", "nombres.n"]);
    assert!(code == 0 && out.contains("2 pruebas: 2 bien"), "{out}");
    let (code, _, err) = nexo(&dir, &["test", "ninguna.n"]);
    assert!(code == 2 && err.contains("`Testar` no lo son") && err.contains("test.Fixture"), "{err}");
}

const TOML: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n\n[dependencies]\nui = { path = \"../ui\" }\n";
const UI: [(&str, &str); 4] = [
    ("ui/nexo.toml", "[package]\nname = \"ui\"\nversion = \"0.1.0\"\nroot = \"ui.n\"\n"),
    ("ui/ui.n", "pub fn Ancho() -> I64 with no_alloc, no_io, no_block, no_suspend { return 20; }\n"),
    ("app/nexo.toml", TOML),
    ("app/main.n", "use ui;\nfn Main() { Print(ui.Ancho()); }\n"),
];

/// Cambiar de carpeta una dependencia no tapa que su código sea otro.
#[test]
fn a_moved_package_with_new_code_says_both() {
    let dir = folder("mudanza", &UI);
    let app = dir.join("app");
    assert_eq!(nexo(&app, &["lock"]).0, 0);
    let first = std::fs::read_to_string(app.join("nexo.lock")).unwrap();
    std::fs::create_dir_all(dir.join("otra/ui")).unwrap();
    for f in ["nexo.toml", "ui.n"] { std::fs::copy(dir.join("ui").join(f), dir.join("otra/ui").join(f)).unwrap(); }
    std::fs::write(app.join("nexo.toml"), TOML.replace("../ui", "../otra/ui")).unwrap();
    assert_eq!(nexo(&app, &["lock", "--check"]), (1, "ui 0.1.0: fijado en ../ui y está en ../otra/ui\n".into(), String::new()));
    std::fs::write(dir.join("otra/ui/ui.n"), "pub fn Ancho() -> I64 with no_alloc, no_io, no_block, no_suspend { return 21; }\n").unwrap();
    assert_eq!(nexo(&app, &["lock", "--check"]), (1, "ui 0.1.0: fijado en ../ui y está en ../otra/ui; su código ha cambiado\n".into(), String::new()));
    assert_eq!(std::fs::read_to_string(app.join("nexo.lock")).unwrap(), first);
    assert_eq!(nexo(&app, &["lock"]), (0, "ui 0.1.0: ahora en ../otra/ui; su código ha cambiado\n".into(), String::new()));
    assert_eq!(nexo(&app, &["lock", "--check"]).0, 0);
    std::fs::write(dir.join("otra/ui/ui.n"), "pub fn Ancho() -> I64 with no_alloc, no_io, no_block, no_suspend { return 22; }\n").unwrap();
    assert_eq!(nexo(&app, &["lock"]).1, "ui 0.1.0: su código ha cambiado\n");
}

/// `nexo lock` que no puede escribir falla, y no estropea lo que había.
#[cfg(unix)]
#[test]
fn a_lock_that_cannot_be_written_fails() {
    let dir = folder("bloqueo", &UI);
    let app = dir.join("app");
    let lock = app.join("nexo.lock");
    // Sin sitio para escribir ni un byte: así falla también para el administrador.
    let full = |args: &str| said(Command::new("sh").current_dir(&app).args(["-c", &format!("trap '' XFSZ; ulimit -f 0; exec \"$0\" {args}"), NEXO]));
    let (code, out, err) = full("lock");
    assert!(code == 1 && out.is_empty() && err.starts_with("error: no puedo escribir nexo.lock"), "{code} {out} {err}");
    assert!(!lock.exists());
    assert_eq!(nexo(&app, &["lock"]).0, 0);
    let first = std::fs::read(&lock).unwrap();
    assert_eq!(full("lock"), (0, "todo está como en nexo.lock\n".into(), String::new()), "ya estaba como debe");
    std::fs::write(dir.join("ui/ui.n"), "pub fn Ancho() -> I64 with no_alloc, no_io, no_block, no_suspend { return 21; }\n").unwrap();
    let (code, out, err) = full("lock");
    assert!(code == 1 && out.is_empty() && err.starts_with("error: no puedo escribir nexo.lock"), "{code} {out} {err}");
    assert_eq!(std::fs::read(&lock).unwrap(), first);
    assert_eq!(std::fs::read_dir(&app).unwrap().count(), 3, "no deja archivos a medias");
    // Una orden que solo lo usa avisa y sigue.
    std::fs::remove_file(&lock).unwrap();
    let (code, out, err) = full("run");
    assert!(code == 0 && out == "21\n" && err.starts_with("aviso: no puedo escribir nexo.lock"), "{code} {out} {err}");
}

/// Un trozo guardado no guarda el texto grande del que sale: aquí serían más de 5 GB, y hay 1.
#[cfg(target_os = "linux")]
#[test]
fn small_texts_do_not_keep_big_ones() {
    let dir = folder("retener", &[("main.n", r#"fn Clave(i: view I64, largo: view I64) -> String {
    return "{i}-{"p".Repeat(largo)}".SliceBytes(0, largo).Or("");
}

fn Main() {
    let cola = "x".Repeat(33554432);
    var hay: List<String> = [];
    var bien: List<String> = [];
    for i in 0..<40 {
        // De cero a unos cuantos más de lo que cabe dentro del valor.
        let clave = Clave(i, i);
        edit bien.Push(clave);
        edit bien.Push(clave);
        edit bien.Push(clave);
        edit bien.Push(clave);
        let todo = "{clave}{cola}";
        edit hay.Push(todo.Replace(cola, ""));
        edit hay.Push(todo.SliceBytes(0, clave.ByteLen()).Or("").Compact());
        edit bien.Push(clave);
        var trozo = todo.SliceBytes(0, clave.ByteLen()).Or("");
        trozo = trozo.Compact();
        edit hay.Push(trozo);
        var poco = "";
        edit poco.Append(todo.RemoveSuffix(cola).Compact());
        edit hay.Push(poco);
        edit hay.Push(if i % 13 == 0 then todo.Replace("x", "").Compact() else clave);
    }
    AssertEq(hay, bien);
    // Uno que ya es compacto se comparte: tampoco cabrían las copias.
    let uno = "y".Repeat(67108864).Compact();
    var iguales: List<String> = [];
    for i in 0..<64 {
        edit iguales.Push(uno.Compact());
    }
    AssertEq(iguales[63].ByteLen(), 67108864);
    Print("bien");
}
"#)]);
    let (code, _, err) = nexo(&dir, &["build", "--no-hot", "main.n", "-o", "x", "--stack", "16"]);
    assert_eq!(code, 0, "{err}");
    let tight = |what: &str| said(Command::new("sh").current_dir(&dir).args(["-c", &format!("ulimit -v {what}")]));
    assert_eq!(tight("1000000; ./x"), (0, "bien\n".into(), String::new()));
}

/// Qué textos comparten la memoria de otro es lo que dice la guía. Se mira por dentro, en el C de una copia: ninguna función lo dice (issue 44).
#[cfg(unix)]
#[test]
fn texts_share_what_the_guide_says() {
    let dir = folder("compartir", &[("main.n", r#"fn Mira(caso: view String, todo: view String, uno: view String) {
    Print("{caso} {todo.ByteLen()} {uno.ByteLen()}");
}

fn Pasa(x: view String) -> String {
    return x;
}

fn Main() {
    let palabra = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".Repeat(2);
    let todo = " {palabra} {palabra}\n{palabra},{palabra} {"x".Repeat(5000)}".Repeat(4);
    let grande = "GRANDE".Repeat(5000);
    Mira("igual asignar", todo, Pasa(todo));
    Mira("igual mayusculas", grande, grande.ToUpper());
    Mira("igual trim", todo, todo.Trim());
    Mira("igual trimstart", todo, todo.TrimStart());
    Mira("igual slice", todo, todo.SliceBytes(1, 25).Or(""));
    Mira("igual prefijo", todo, todo.RemovePrefix(" "));
    Mira("igual sufijo", todo, todo.RemoveSuffix("x"));
    Mira("igual split", todo, todo.Split(",")[1]);
    Mira("igual lines", todo, todo.Lines()[1]);
    Mira("igual words", todo, todo.Words()[1]);
    Mira("dentro slice", todo, todo.SliceBytes(1, 24).Or(""));
    Mira("dentro compact", todo, todo.SliceBytes(1, 24).Or("").Compact());
    Mira("justo compact", todo, todo.SliceBytes(1, 25).Or("").Compact());
    Mira("justo compact largo", todo, todo.SliceBytes(1, 2000).Or("").Compact());
    Mira("justo replace", todo, todo.Replace("x", ""));
    Mira("propio repeat", palabra, palabra.Repeat(3));
    Mira("propio padstart", palabra, palabra.PadStart(100));
    Mira("propio minusculas", grande, grande.ToLower());
    Mira("propio totext", todo, todo.ToBytes().ToText().Or(""));
    Mira("propio union", todo, "{palabra}{todo}");
}
"#)]);
    let (code, _, err) = nexo(&dir, &["build", "--no-hot", "--emit-c", "main.n", "-o", "x.c"]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(dir.join("x.c")).unwrap();
    let at = text.match_indices("_Mira(").find_map(|(i, _)| { let line = &text[i..i + text[i..].find('\n')?]; line.ends_with("){").then(|| i + line.len()) }).unwrap();
    let probe = r#"
 { nx_strbuf *a = nx_str_buf(l1), *b = nx_str_buf(l2); nx_i64 n = nx_str_n(l2);
   fprintf(stderr, "%.*s %s\n", (int)nx_str_n(l0), nx_str_p(l0), nx_str_in(l2) ? "dentro" : !b ? "literal" : b == a ? "igual" : b->cap <= n * 2 + 64 ? "justo" : "propio"); }"#;
    std::fs::write(dir.join("x.c"), format!("{}{probe}{}", &text[..at], &text[at..])).unwrap();
    let exe = dir.join("x");
    let made = Command::new("cc").args(["-std=gnu11", "-w", "-O1", "-fno-strict-aliasing", "-ffp-contract=off", "-pthread"]).arg(dir.join("x.c")).arg("-o").arg(&exe).args(["-lm", "-ldl"]).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let (code, _, said) = said(&mut Command::new(&exe));
    assert_eq!(code, 0, "{said}");
    assert_eq!(said.lines().count(), 20, "{said}");
    for line in said.lines() {
        let (want, got) = (line.split(' ').next().unwrap(), line.rsplit(' ').next().unwrap());
        assert!(want == got || want == "propio" && got == "justo", "{line}");
    }
}

/// Con un límite de memoria `nexo` pide menos pila, y si ni así puede empezar lo dice, sin que se note en lo que no compila nada (issue 67).
#[cfg(target_os = "linux")]
#[test]
fn it_starts_with_little_room() {
    let dir = folder("poco_sitio", &[("nexo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n\n[dependencies]\nui = { path = \"ui\" }\n"),
        ("main.n", "use ui;\n\nfn Main() {\n    Print(ui.Uno());\n}\n"),
        ("ui/nexo.toml", "[package]\nname = \"ui\"\nversion = \"0.1.0\"\nroot = \"ui.n\"\n"),
        ("ui/ui.n", "pub fn Uno() -> I64 with no_alloc, no_io, no_block, no_suspend {\n    return 1;\n}\n")]);
    let tight = |limit: u32, args: &str| said(Command::new("sh").current_dir(&dir).args(["-c", &format!("ulimit -v {limit}; exec \"$0\" {args}"), env!("CARGO_BIN_EXE_nexo")]));
    for limit in [600_000, 1 << 20, 3 << 19] {
        let _ = std::fs::remove_file(dir.join("nexo.lock"));
        let (code, out, err) = tight(limit, "lock --check");
        assert_eq!((code, err.as_str()), (1, ""), "{limit}: {out}");
        assert_eq!(tight(limit, "lock").0, 0);
        assert_eq!(tight(limit, "lock --check"), (0, "todo está como en nexo.lock\n".into(), String::new()), "{limit}");
        assert_eq!(tight(limit, "run"), (0, "1\n".into(), String::new()), "{limit}");
        assert_eq!(tight(limit, "run --no-hot"), (0, "1\n".into(), String::new()), "{limit}");
    }
    assert_eq!(tight(60_000, "--version"), (0, format!("nexo {}\n", env!("CARGO_PKG_VERSION")), String::new()));
    assert_eq!(tight(60_000, "help check").0, 0);
    let (code, out, err) = tight(60_000, "lock --check");
    // El de Rust lo dice y no empieza; el de Nexo tiene bastante.
    assert!(code == 0 && err.is_empty() || code == 2 && out.is_empty() && err.starts_with("error: no queda memoria para empezar") && !err.contains("panicked"), "{code} {out}{err}");
}

/// `TryReserve` con un límite de verdad: da el error, no pierde nada, y el programa sigue (issue 70).
#[cfg(target_os = "linux")]
#[test]
fn a_list_that_does_not_fit_is_an_error() {
    let dir = folder("sin_sitio", &[("main.n", r#"struct Pieza {
    nombre: String;
    lado: F64;
}

fn Main() {
    var datos: Bytes = [1, 2, 3];
    Print("{edit datos.TryReserve(67108864)} {datos} {datos.Capacity() < 1000}");
    var piezas: List<Pieza> = [Pieza("una pieza con un nombre largo", 1.5)];
    Print("{edit piezas.TryReserve(4000000)} {piezas[0].nombre}");
    Print("{edit datos.TryReserve(1048576)} {datos.Capacity() >= 1048579}");
    edit datos.Push(4);
    Print(datos);
}
"#)]);
    assert_eq!(nexo(&dir, &["build", "--no-hot", "main.n", "-o", "x", "--stack", "8"]).0, 0);
    let out = "Err(-9901) [1, 2, 3] true\nErr(-9901) una pieza con un nombre largo\nOk(()) true\n[1, 2, 3, 4]\n";
    assert_eq!(said(Command::new("sh").current_dir(&dir).args(["-c", "ulimit -v 49152; ./x"])), (0, out.into(), String::new()));
    assert!(nexo(&dir, &["run", "main.n"]).1.starts_with("Ok(()) [1, 2, 3] false\n"));
}

/// De qué código salió, sin que importe desde dónde se pregunta (issue 72).
#[test]
fn the_revision_goes_inside() {
    let dir = folder("revision", &[]);
    let short = (0, format!("nexo {}\n", env!("CARGO_PKG_VERSION")), String::new());
    assert_eq!(nexo(&dir, &["version"]), short);
    assert_eq!(nexo(&dir, &["--version"]), short);
    let (code, out, _) = nexo(&dir, &["version", "--verbose"]);
    let lines: Vec<_> = out.lines().collect();
    assert!(code == 0 && lines.len() == 3 && format!("{}\n", lines[0]) == short.1, "{out}");
    let revision = lines[1].strip_prefix("revisión: ").unwrap();
    assert!(revision == "desconocida" || std::env::var("NEXO_REVISION").is_ok() || revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()), "{out}");
    assert!(["no", "sí", "no se sabe"].map(|x| format!("cambios sin guardar: {x}")).contains(&lines[2].to_owned()), "{out}");
    let (code, json, _) = nexo(&dir, &["version", "--json"]);
    assert!(code == 0 && json.contains(&if revision == "desconocida" { "\"revision\":null".into() } else { format!("\"revision\":\"{revision}\"") }), "{json}");
    assert_eq!(nexo(&dir, &["version", "--otra"]).0, 2);
}

/// El mismo código en dos carpetas da el mismo C y el mismo ejecutable, aunque se pida con la ruta entera, y un fallo dice su sitio (issue 64).
#[test]
fn it_builds_the_same_anywhere() {
    let files = [("app/nexo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n\n[dependencies]\nui = { path = \"../ui\" }\n"),
        ("app/main.n", "use std.cli;\nuse ui;\n\nfn Main() {\n    Print(ui.Parte(cli.Get(0).Or(\"xx\").ByteLen() - 2));\n}\n"),
        ("ui/nexo.toml", "[package]\nname = \"ui\"\nversion = \"0.1.0\"\nroot = \"ui.n\"\n"),
        ("ui/ui.n", "pub fn Parte(n: view I64) -> I64 with unrestricted {\n    return 12 / n;\n}\n")];
    let mut made = vec![];
    for name in ["raiz_uno", "raiz ñ dos"] {
        let dir = folder(name, &files);
        let main = dir.join("app/main.n");
        let map = format!("{}=codigo", dir.display());
        let build = |more: &[&str]| { let r = nexo(&dir, &[&["build", main.to_str().unwrap(), "--map-path", &map], more].concat()); assert_eq!(r.0, 0, "{}", r.2); };
        build(&["--emit-c", "-o", "x.c"]);
        build(&["--no-hot", "-o", "x.exe"]);
        let (code, exe) = (std::fs::read_to_string(dir.join("x.c")).unwrap(), std::fs::read(dir.join("x.exe")).unwrap());
        assert!(code.contains("\"codigo/app/main.n\"") && code.contains("\"codigo/ui/ui.n\"") && !code.contains(name), "{}", &code[code.find("nx_files[]").unwrap()..][..300]);
        assert!(!exe.windows(name.len()).any(|w| w == name.as_bytes()), "{name}");
        let (status, _, err) = said(&mut Command::new(dir.join("x.exe")));
        assert!(status == 101 && err.contains("codigo/ui/ui.n:2:"), "{err}");
        made.push((code, exe));
        let (status, _, err) = nexo(&dir, &["build", "app/main.n", "--map-path", &map]);
        assert!(status == 2 && err.contains("--no-hot"), "{err}");
    }
    assert!(made[0].0 == made[1].0);
    // Los enlazadores de Windows y de macOS apuntan la hora o la carpeta por su cuenta.
    if cfg!(target_os = "linux") { assert!(made[0].1 == made[1].1); }
}

/// Una letra se lee sin mirar otra vez si cabe solo cuando ya se ha mirado. Si no, falla en la misma línea interpretado que compilado (issue 41).
#[test]
fn a_letter_out_of_the_text_always_fails() {
    // Lo que hay en el bucle, y si acaba bien.
    let cases = [
        ("while at < s.ByteLen() { n += I64(s.ByteAt(at)); at += 1; }", true),
        ("while s.ByteAt(at) != 90 and at < s.ByteLen() { at += 1; }", false),
        ("while at <= s.ByteLen() { n += I64(s.ByteAt(at)); at += 1; }", false),
        ("while at < s.ByteLen() { at += 1; n += I64(s.ByteAt(at)); }", false),
        ("while at < s.ByteLen() + 1 { n += I64(s.ByteAt(at)); at += 1; }", false),
        ("at = -1; while at < s.ByteLen() { n += I64(s.ByteAt(at)); at += 1; }", false),
        ("while at < s.ByteLen() { n += I64(s.ByteAt(at)); at -= 1; }", false),
        ("at = 3; while at < s.ByteLen() { n += I64(s.ByteAt(at)); at = at.WrappingAdd(9223372036854775807); }", false),
        ("while at < s.ByteLen() { n += I64(s.ByteAt(at)); at = at + 9223372036854775807; }", false),
        ("while at < s.ByteLen() { Mueve(edit at); n += I64(s.ByteAt(at)); }", false),
        ("while at < otro.ByteLen() { n += I64(s.ByteAt(at)); at += 1; }", false),
        ("while at < s.ByteLen() or n == 1 { n += I64(s.ByteAt(at)); at += 1; if at == s.ByteLen() { n = 1; } }", false),
        ("if at < s.ByteLen() { at = s.ByteLen(); } n += I64(s.ByteAt(at));", false),
        ("var sigue = fn [edit at]() { at += 9; }; if s.ByteLen() > 0 { edit sigue(); } Drop(sigue); n += I64(s.ByteAt(at));", false),
        ("for i in 0..<s.ByteLen() { s = s.SliceBytes(0, 2).Or(\"\"); n += I64(s.ByteAt(i)); }", false),
        ("at = 2; while at < s.ByteLen() { Acorta(edit s); n += I64(s.ByteAt(at)); at += 1; }", false),
    ];
    let dir = folder("letras", &[]);
    std::thread::scope(|t| for (n, (body, good)) in cases.iter().enumerate() {
        let dir = &dir;
        t.spawn(move || {
            let changes = body.contains("s = ") || body.contains("edit s)");
            let name = format!("l{n}.n");
            std::fs::write(dir.join(&name), format!("fn Mueve(at: edit I64) {{\n    at += 4;\n}}\nfn Acorta(s: edit String) {{\n    s = \"a\";\n}}\nfn Lee(s: {} String, otro: view String) -> I64 {{\n    var n = 0;\n    var at = 0;\n    {body}\n    return n + at;\n}}\nfn Main() {{\n    var s = \"abcd\";\n    Print(Lee({}, \"abcdefgh\"));\n}}\n", if changes { "edit" } else { "view" }, if changes { "edit s" } else { "s" })).unwrap();
            let run = nexo(dir, &["run", "--no-hot", &name]);
            assert_eq!(run.0, if *good { 0 } else { 101 }, "{body}: {run:?}");
            for hot in [&["build"][..], &["build", "--no-hot"]] {
                let exe = format!("l{n}{}.exe", hot.len());
                let made = nexo(dir, &[hot, &[&name, "-o", &exe]].concat());
                assert_eq!(made.0, 0, "{body}: {}", made.2);
                assert_eq!(said(Command::new(dir.join(exe)).current_dir(dir)), run, "{body}");
            }
        });
    });
}

#[path = "generadores/letras.rs"]
mod letras;
/// Lo mismo con funciones al azar: dan lo mismo o fallan en el mismo sitio.
#[test]
fn random_letters_are_read_the_same() {
    let (seed, programs) = (std::env::var("NEXO_SEMILLA").ok().and_then(|x| x.parse().ok()).unwrap_or(1), std::env::var("NEXO_PROGRAMAS").ok().and_then(|x| x.parse().ok()).unwrap_or(3u64));
    let dir = folder("letras-azar", &[]);
    std::thread::scope(|t| for n in seed..seed + programs {
        let dir = &dir;
        t.spawn(move || {
            const FUNCS: usize = 60;
            let name = format!("a{n}.n");
            std::fs::write(dir.join(&name), letras::Letters::program(n, FUNCS)).unwrap();
            let made = nexo(dir, &["build", "--no-hot", &name, "-o", &format!("a{n}.exe")]);
            assert_eq!(made.0, 0, "semilla {n}: {}", made.2);
            let exe = dir.join(format!("a{n}.exe"));
            let mut ends = [0, 0];
            for f in 0..FUNCS {
                for (s, other) in [("", "abc"), ("banana", "ab"), ("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "zzzzzzzz")] {
                    let args = [&f.to_string(), s, other];
                    let run = nexo(dir, &[&["run", "--no-hot", &name][..], &args].concat());
                    assert_eq!(said(Command::new(&exe).current_dir(dir).args(args)), run, "semilla {n}, F{f} con {s:?}");
                    ends[usize::from(run.0 != 0)] += 1;
                }
            }
            // Que haya de los dos.
            assert!(ends[0] > 20 && ends[1] > 20, "{ends:?}");
        });
    });
}
