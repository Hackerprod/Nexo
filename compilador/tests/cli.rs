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
