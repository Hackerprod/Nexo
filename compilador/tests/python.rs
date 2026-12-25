//! `nexo build --python`: el módulo, con cada Python que haya en el equipo, y lo que se rechaza.
//! Los intérpretes se buscan por su nombre. `NEXO_PYTHON` da otros, separados como en `PATH`.
use std::path::{Path, PathBuf};
use std::process::Command;

fn here() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
fn folder(name: &str, from: &str) -> PathBuf {
    let to = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(&to).unwrap();
    if !from.is_empty() { for f in std::fs::read_dir(here().join(from)).unwrap().flatten() { if f.path().is_file() { std::fs::copy(f.path(), to.join(f.file_name())).unwrap(); } } }
    to
}
fn run(dir: &Path, program: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(program).current_dir(dir).args(args).env("PYTHONIOENCODING", "utf-8").env("PYTHONDONTWRITEBYTECODE", "1").output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).replace('\r', "");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}
fn nexo(dir: &Path, args: &[&str]) -> (i32, String, String) { run(dir, Path::new(env!("CARGO_BIN_EXE_nexo")), args) }

/// Los Python de 3.11 en adelante con GIL, uno por versión.
fn pythons() -> Vec<(String, PathBuf)> {
    let mut tries: Vec<(PathBuf, Vec<String>)> = std::env::var_os("NEXO_PYTHON").map_or(vec![], |v| std::env::split_paths(&v).map(|p| (p, vec![])).collect());
    for minor in 11..=15 {
        tries.push((format!("python3.{minor}").into(), vec![]));
        if cfg!(windows) { tries.push(("py".into(), vec![format!("-3.{minor}")])); }
    }
    for n in ["python3", "python"] { tries.push((n.into(), vec![])); }
    let mut found: Vec<(String, PathBuf)> = vec![];
    for (program, args) in tries {
        let ask = "import sys, sysconfig; print('%d.%d' % sys.version_info[:2], int(sys.version_info >= (3, 11) and sys.maxsize > 2**32 and not sysconfig.get_config_var('Py_GIL_DISABLED')), sys.executable)";
        let Ok(o) = Command::new(program).args(args).args(["-c", ask]).output() else { continue };
        let text = String::from_utf8_lossy(&o.stdout).into_owned();
        let mut words = text.trim().splitn(3, ' ');
        if let (Some(v), Some("1"), Some(path)) = (words.next(), words.next(), words.next()) && !found.iter().any(|f| f.0 == v) { found.push((v.into(), path.into())); }
    }
    let list: Vec<_> = found.iter().map(|f| f.0.as_str()).collect();
    eprintln!("Python: {}", if list.is_empty() { "ninguno, así que no se prueba nada de lo que pasa al importar".into() } else { list.join(", ") });
    found
}

#[test]
fn values_cross() {
    let dir = folder("python_cruce", "tests/python");
    let (code, out, error) = nexo(&dir, &["build", "--python", "cruce.n"]);
    assert_eq!((code, error.as_str()), (0, ""));
    assert_eq!(out, format!("módulo `cruce` para Python: cruce.{} y cruce.pyi\n", if cfg!(windows) { "pyd" } else { "abi3.so" }));
    for (v, python) in pythons() {
        let (code, out, error) = run(&dir, &python, &["comprobar.py"]);
        assert!(code == 0 && out.ends_with("todo bien\n"), "Python {v}: {code}\n{out}\n{error}");
    }
}

/// Un fallo para el proceso, y dice dónde en los dos lenguajes.
#[test]
fn a_fault_says_who_called() {
    let dir = folder("python_fallo", "");
    std::fs::write(dir.join("m.n"), "pub fn Dividir(a: view I64, b: view I64) -> I64 with unrestricted { Print(\"va\"); return a / b; }\npub fn Hondo(n: view I64) -> I64 with unrestricted { return 1 + Hondo(n + 1); }\n").unwrap();
    std::fs::write(dir.join("usa.py"), "import sys, threading, m\nif sys.argv[1] == 'a':\n    print('antes')\n    m.Dividir(1, 0)\nif sys.argv[1] == 'b': m.Hondo(0)\nthreading.stack_size(1 << 20)\nt = threading.Thread(target=m.Hondo, args=(0,)); t.start(); t.join()\n").unwrap();
    assert_eq!(nexo(&dir, &["build", "--python", "m.n"]).0, 0);
    for (v, python) in pythons() {
        let (code, out, error) = run(&dir, &python, &["usa.py", "a"]);
        assert_eq!((code, out.as_str()), (101, "antes\nva\n"), "Python {v}: {error}");
        assert!(error.starts_with("fallo: división por cero en m.n:1:") && error.contains("usa.py\", line 4, in <module>\n    m.Dividir(1, 0)") && error.contains("devolver un `Result`"), "Python {v}: {error}");
        for stack in ["b", "c"] {
            let (code, _, error) = run(&dir, &python, &["usa.py", stack]);
            assert!(code == 101 && error.starts_with("fallo: se agotó la pila de llamadas en m.n:2:"), "Python {v}, {stack}: {code} {error}");
        }
    }
}

/// `executor: migrable` reparte también aquí: lo que escriben los hilos sale entero, y si uno falla se dice quién llamó.
#[test]
fn work_is_shared_between_threads() {
    let dir = folder("python_hilos", "tests/python");
    assert_eq!(nexo(&dir, &["build", "--python", "hilos.n"]).0, 0);
    for (v, python) in pythons() {
        let (code, out, error) = run(&dir, &python, &["hilos.py"]);
        assert!(code == 0 && out == "todo bien\n", "Python {v}: {code}\n{out}\n{error}");
        let (code, _, error) = run(&dir, &python, &["hilos.py", "falla"]);
        assert!(code == 101 && error.starts_with("fallo: división por cero en hilos.n:") && error.contains("hilos.Falla()"), "Python {v}: {code}\n{error}");
    }
}

#[test]
fn the_example_runs() {
    let dir = folder("python_ejemplo", "ejemplos/python");
    assert_eq!(nexo(&dir, &["build", "--python", "parecidos.n"]).0, 0);
    let expected = "1\nMontevideo\nNone\nTrue\nerror: `tope` no puede ser negativo, y es -1\nerror: Adler32(): `datos` espera bytes y hay bytearray; pásale una copia, con bytes(x) o x.tobytes()\n";
    for (v, python) in pythons() { assert_eq!(run(&dir, &python, &["usar.py"]), (0, expected.into(), String::new()), "Python {v}"); }
}

#[test]
fn signatures_are_written() {
    let dir = folder("python_firmas", "tests/python");
    let (code, out, _) = nexo(&dir, &["build", "--python", "cruce.n", "-o", "fuera/otro.so", "--json"]);
    assert!(code == 0 && out.starts_with("{\"module\":\"otro\",\"files\":[\"fuera"), "{out}");
    assert!(out.contains("{\"name\":\"Media\",\"params\":\"datos: list[float] | tuple[float, ...]\",\"returns\":\"float\",\"raises\":\"NexoError\",\"nexo\":\"pub fn Media(datos: view List<F64>) -> Result<F64, Fallo> with no_alloc, no_block, no_suspend, no_io\"}"), "{out}");
    let stub = std::fs::read_to_string(dir.join("fuera/otro.pyi")).unwrap();
    for line in [
        "class NexoError(Exception):", "def Sumar(a: int, b: int = 10) -> int:\n    \"\"\"Suma dos enteros.\n    Falla si se desborda.\n",
        "def Saludo(nombre: str, veces: int = 1, from_: bool = False) -> str:", "def Bytes(d: bytes | memoryview) -> bytes:",
        "def Buscar(xs: list[str] | tuple[str, ...], x: str) -> int | None:", "def Decir(x: str | None = None) -> None:",
    ] { assert!(stub.contains(line), "falta {line}\n{stub}"); }
    assert!(!stub.contains("Privada"));
    for (v, python) in pythons() { let r = run(&dir, &python, &["-c", "import ast; ast.parse(open('fuera/otro.pyi', encoding='utf-8').read())"]); assert_eq!(r.0, 0, "Python {v}: {}", r.2); }
}

#[test]
fn what_cannot_cross_is_explained() {
    let dir = folder("python_errores", "");
    let check = |text: &str, says: &[&str]| {
        std::fs::write(dir.join("m.n"), text).unwrap();
        let (code, out, error) = nexo(&dir, &["build", "--python", "m.n"]);
        assert!(code == 1 && out.is_empty() && says.iter().all(|s| error.contains(s)), "{text}\n{error}");
        assert!(!dir.join("m.pyi").exists());
    };
    check("fn F() {}\n", &["NX-E1603", "ninguna función pública", "pon `pub`"]);
    check("pub struct P { x: I64; }\npub fn F(p: view P) with unrestricted {}\n", &["NX-E1603", "m.n:2:18", "`P` no puede venir de Python", "quítale el `pub`"]);
    check("pub struct P { x: I64; }\npub fn F() -> P with unrestricted { return P(1); }\npub fn G(x: edit I64) with unrestricted {}\n", &["m.n:2:15", "`P` no puede ir a Python", "m.n:3:18", "se pasa con `edit`", "2 errores"]);
    check("pub fn F<T: Format>(x: view T) with unrestricted {}\n", &["genérica"]);
    check("pub gen fn F() -> I64 with unrestricted { yield 1; }\n", &["generador"]);
    check("pub enum E { A }\npub fn F() -> Result<I64, E> with unrestricted { return Err(E.A); }\n", &["el error `E`", "@derive(Format)"]);
    check("pub fn F() -> Option<Option<I64>> with unrestricted { return None; }\n", &["no puede ir a Python"]);
    check("pub fn NexoError() with unrestricted {}\n", &["necesita otro nombre"]);
    check("pub fn F() -> I64 with unrestricted { return \"a\"; }\n", &["NX-E0102"]);
    std::fs::write(dir.join("m.n"), "fn F() {}\n").unwrap();
    let (code, out, error) = nexo(&dir, &["build", "--python", "m.n", "--json"]);
    assert!(code == 1 && error.is_empty() && out.starts_with("[{\"code\":\"NX-E1603\""), "{out}{error}");
    for name in ["mi-modulo", "año", "class", "3d"] {
        let (code, _, error) = nexo(&dir, &["build", "--python", "m.n", "-o", name]);
        assert!(code == 2 && error.contains("Python no puede importar"), "{name}: {error}");
    }
}
