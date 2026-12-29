//! `std.cli` con los argumentos de verdad: el intérprete y el ejecutable reciben lo mismo, escriben la ayuda
//! y los errores donde toca y terminan con el mismo código.
use std::path::{Path, PathBuf};
use std::process::Command;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

const PROGRAM: &str = r#"use std.app;
use std.cli;
use std.console;

fn Main() -> Result<(), app.Error> {
    var orden = cli.New("total", "Suma números.");
    edit orden.Path("archivo", "lo que se suma", positional: true, default: Some("ventas.txt"));
    edit orden.Int("veces", short: "n", default: Some(1), min: Some(1));
    edit orden.Flag("detalle", short: "d");
    let args = orden.Parse()?;
    if args.Int("veces") == 7 {
        return Err(cli.Exit(7, "siete"));
    }
    console.Println("{args.Text("archivo")} {args.Int("veces")} {args.Flag("detalle")} {args.Text("archivo").ByteLen()}")?;
    return Ok(());
}
"#;

fn setup(name: &str) -> (PathBuf, PathBuf) { setup_with(name, PROGRAM) }
fn setup_with(name: &str, program: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("total.n");
    std::fs::write(&src, program).unwrap();
    let exe = dir.join(if cfg!(windows) { "total.exe" } else { "total" });
    let built = Command::new(NEXO).arg("build").arg(&src).arg("-o").arg(&exe).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    (src, exe)
}

fn both(src: &Path, exe: &Path, args: &[&std::ffi::OsStr]) -> (String, String, i32) {
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    let interp = Command::new(NEXO).arg("run").arg(src).arg("--").args(args).output().unwrap();
    let native = Command::new(exe).args(args).output().unwrap();
    let a = (text(&interp.stdout), text(&interp.stderr), interp.status.code().unwrap());
    let b = (text(&native.stdout), text(&native.stderr), native.status.code().unwrap());
    assert_eq!(a, b, "el intérprete y el ejecutable no coinciden con {args:?}");
    a
}

/// Cada `cli.Exit` guarda lo suyo: se devuelva el que se devuelva, y venga de la tarea que venga (issue 63).
#[test]
fn every_exit_keeps_its_own() {
    let (src, exe) = setup_with("salidas", r#"use std.app;
use std.cli;
use std.parse;
use std.task;

async fn Falla(espera: view I64, codigo: view I64) -> Result<I64, I64> {
    await task.Sleep(espera);
    return Err(cli.Exit(codigo, "tarea {codigo}"));
}
async fn Tareas(cual: view I64) -> I64 {
    var salen: List<I64> = [];
    region r(capacity: 0, executor: migrable) {
        let una = r.Spawn(Falla(60, 21));
        let otra = r.Spawn(Falla(1, 22));
        for x in await task.All([move una, move otra]) {
            match x {
                Completed(v) => {
                    match v {
                        Ok(_) => {},
                        Err(e) => {
                            edit salen.Push(e);
                        }
                    }
                },
                Cancelled => {}
            }
        }
    }
    return salen[cual];
}
fn Main() -> Result<(), I64> {
    let que = cli.Get(0).Or("");
    let todos = [cli.Exit(3, "uno"), cli.Exit(4, "dos ñ"), cli.Exit(0, "tres"), cli.Exit(5), cli.Exit(0), cli.Exit(255, "x".Repeat(100)), cli.Exit(3, "uno")];
    Drop(app.Fail("otro fallo"));
    let i = parse.I64(cli.Get(1).Or("0")).Or(0);
    if que == "tarea" {
        return Err(task.Run(Tareas(i)));
    }
    if que == "muchos" {
        for k in 0..<1000 {
            Drop(cli.Exit(6, "relleno {k}"));
        }
    }
    if que == "ver" {
        for e in todos {
            Print("{cli.Status(e)} {app.Report(e)}");
        }
        for e in [0, -1, -9300, -93000030000000001, -93003000000000001, -93000032000000001, -9223372036854775807, 93000030000000001] {
            Print(cli.Status(e));
        }
        return Ok(());
    }
    return Err(todos[i]);
}
"#);
    let run = |args: &[&str]| both(&src, &exe, &args.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>());
    let long = format!("error: {}", "x".repeat(100));
    let want = [(3, "", "error: uno"), (4, "", "error: dos ñ"), (0, "tres", ""), (5, "", ""), (0, "", ""), (255, "", long.as_str()), (3, "", "error: uno")];
    let line = |s: &str| if s.is_empty() { String::new() } else { format!("{s}\n") };
    for (i, (code, out, err)) in want.iter().enumerate() {
        assert_eq!(run(&["uno", &i.to_string()]), (line(out), line(err), *code), "el {i}");
    }
    assert_eq!(run(&["ver"]).0, format!("3 error: uno\n4 error: dos ñ\n0 tres\n5 \n0 \n255 {long}\n3 error: uno\n1\n1\n1\n3\n1\n1\n1\n1\n"));
    // El código no se pierde nunca; el mensaje, solo si detrás se hacen cientos.
    assert_eq!(run(&["muchos", "1"]), (String::new(), "el programa termina con su propio código\n".into(), 4));
    assert_eq!(run(&["tarea", "0"]), (String::new(), "error: tarea 21\n".into(), 21));
    assert_eq!(run(&["tarea", "1"]), (String::new(), "error: tarea 22\n".into(), 22));
}

#[test]
fn real_arguments() {
    let (src, exe) = setup("de_verdad");
    let run = |args: &[&str]| {
        let args: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
        both(&src, &exe, &args)
    };
    assert_eq!(run(&[]), ("ventas.txt 1 false 10\n".into(), String::new(), 0));
    assert_eq!(run(&["año.txt", "-dn", "3"]), ("año.txt 3 true 8\n".into(), String::new(), 0));
    let (out, err, code) = run(&["--help"]);
    assert!(out.starts_with("Suma números.\n\nuso: total [opciones] [archivo]\n") && err.is_empty() && code == 0, "{out}");
    let (out, err, code) = run(&["--vece", "2"]);
    assert_eq!((out.as_str(), code), ("", 2));
    assert_eq!(err, "error: no existe la opción `--vece`; ¿querías decir `--veces`?\nuso: total [opciones] [archivo]\nMás ayuda: total --help\n");
    assert_eq!(run(&["-n", "0"]).2, 2);
    assert_eq!(run(&["-n", "7"]), (String::new(), "error: siete\n".into(), 7));
    // Lo que viene detrás de `--` es del programa, también otro `--`.
    assert_eq!(run(&["--", "-d"]).0, "-d 1 false 2\n");
}

#[cfg(unix)]
#[test]
fn arguments_that_are_not_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let (src, exe) = setup("utf8");
    let bad = std::ffi::OsStr::from_bytes(b"a\xff\xf0\x9fb");
    let (out, _, code) = both(&src, &exe, &[bad]);
    assert_eq!((out.as_str(), code), ("a\u{FFFD}\u{FFFD}\u{FFFD}b 1 false 11\n", 0));
}

const PATHS: &str = r#"use std.cli;
use std.fs;

fn Main() -> Result<(), I64> {
    for p in cli.Paths()? {
        Print("{p.Exists()} {p.ToText().IsSome()}");
    }
    var orden = cli.New("copia");
    edit orden.Path("origen", positional: true, exists: true);
    edit orden.Path("destino", short: "o", required: true);
    let args = orden.Parse()?;
    let origen = args.Path("origen");
    let destino = args.Path("destino");
    destino.WriteBytes(origen.ReadBytes()?)?;
    Print("{origen.Name() == destino.Name()} {destino.Size()?} {args.Text("origen").Contains("�")}");
    return Ok(());
}
"#;

/// Un nombre que el sistema admite y no es Unicode llega entero al programa, y sirve para abrir el archivo. En macOS todos lo son: va uno con una
/// letra en dos escalares, que tampoco se puede cambiar por la otra forma de escribirla.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn paths_that_are_not_text() {
    use std::ffi::{OsStr, OsString};
    #[cfg(target_os = "macos")]
    let name = OsString::from("an\u{303}o 🙂.txt");
    #[cfg(target_os = "linux")]
    let name: OsString = std::os::unix::ffi::OsStringExt::from_vec(b"a\xff\xf0\x9fb.txt".to_vec());
    #[cfg(windows)]
    let name: OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xD800, 0x62, 0xDC01, 0x2E, 0x74]);
    let (src, exe) = setup_with("rutas", PATHS);
    let dir = src.parent().unwrap();
    let from = dir.join(&name);
    std::fs::write(&from, "hola").unwrap();
    std::fs::create_dir_all(dir.join("otra")).unwrap();
    let to = dir.join("otra").join(&name);
    let mut option = OsString::from("--destino=");
    option.push(&to);
    let _ = std::fs::remove_file(&to);
    let args: [&OsStr; 2] = [from.as_os_str(), &option];
    let interp = Command::new(NEXO).arg("run").arg(&src).arg("--").args(args).output().unwrap();
    let said = |o: std::process::Output| String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr);
    let want = if cfg!(target_os = "macos") { "true true\nfalse true\ntrue 4 false\n" } else { "true false\nfalse false\ntrue 4 true\n" };
    assert_eq!(said(interp), want);
    assert_eq!(std::fs::read(&to).unwrap(), b"hola");
    std::fs::remove_file(&to).unwrap();
    assert_eq!(said(Command::new(&exe).args(args).output().unwrap()), want);
    assert_eq!(std::fs::read(&to).unwrap(), b"hola");
}
