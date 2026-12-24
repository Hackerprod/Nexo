//! `nexo run` y el ejecutable de `nexo build` deben dar la misma salida, los mismos errores
//! y el mismo código en todos los programas del repositorio que compilan.
//! La carpeta `datos` que haya al lado se copia donde corre cada programa.
//! Junto a `x.n` puede haber `x.env.json` (entorno simulado), `x.in` (entrada), `x.args` (uno por línea) `x.out` y `x.err` (lo esperado).
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

mod ayuda;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let old = ayuda::migrated(&root.join("../corpus/objetivo"), "corpus-comparar");
    let mut found: Vec<_> = [root.join("../corpus/pass"), old, root.join("ejemplos"), root.join("tests/programas")].iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        // Un ejemplo de varios archivos es una carpeta con su `main.n`.
        .flat_map(|dir| dir.flatten().map(|e| e.path()).map(|p| if p.join("main.n").exists() { p.join("main.n") } else { p }))
        .filter(|p| p.extension().is_some_and(|e| e == "n"))
        // Uno pide entrada (su copia con `.in` está en tests/programas), otro usa azar y otro es un servidor.
        .filter(|p| !p.ends_with("21_aplicacion_registros.n") && !p.ends_with("adivina.n") && !p.ends_with("cache.n"))
        // Los módulos no se ejecutan solos y un servidor no acaba nunca: esos van en `red.rs`.
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("fn Main") && !s.contains("http.Serve("))).collect();
    found.sort();
    found
}

fn execute(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

/// `None` si no compila; si compila, lo que no coincide.
fn compare(source: &Path, folder: &Path) -> Option<Result<(), String>> {
    let check = Command::new(NEXO).arg("check").arg(source).output().unwrap();
    if !check.status.success() {
        // Solo el corpus del prototipo puede tener programas que aún no compilan.
        if source.to_string_lossy().contains("corpus") { return None; }
        return Some(Err(String::from_utf8_lossy(&check.stderr).into_owned()));
    }
    let side = |ext: &str| std::fs::read(source.with_extension(ext)).ok();
    let input = side("in").unwrap_or_default();
    let args = String::from_utf8(side("args").unwrap_or_default()).unwrap();
    // `{dir}` es la carpeta del programa.
    let args: Vec<_> = args.lines().map(|a| a.replace("{dir}", &source.parent().unwrap().to_string_lossy())).collect();
    let stem = source.file_stem().unwrap().to_string_lossy();
    let stem = if stem == "main" { source.parent().unwrap().file_name().unwrap().to_string_lossy() } else { stem };
    let exe = folder.join(&*stem).with_extension("exe");
    let build = Command::new(NEXO).arg("build").arg(source).arg("-o").arg(&exe).output().unwrap();
    if !build.status.success() { return Some(Err(String::from_utf8_lossy(&build.stderr).chars().take(2000).collect())); }
    // Cada motor en su carpeta, porque los programas pueden escribir archivos.
    let mocks = source.with_extension("env.json");
    let ran = |name: &str, command: &mut Command| {
        if mocks.exists() { command.env("NEXO_MOCK_ENV", &mocks); }
        let place = folder.join(format!("{stem}-{name}"));
        let _ = std::fs::remove_dir_all(&place);
        std::fs::create_dir_all(&place).unwrap();
        for file in std::fs::read_dir(source.with_file_name("datos")).into_iter().flatten().flatten() {
            std::fs::copy(file.path(), place.join(file.file_name())).unwrap();
        }
        execute(command.current_dir(place), &input)
    };
    let a = ran("run", Command::new(NEXO).arg("run").arg(source).args(&args));
    let b = ran("exe", Command::new(&exe).args(&args));
    // Un programa que usa el azar o el reloj no repite ni consigo mismo: solo se mira el código.
    let again = ran("run", Command::new(NEXO).arg("run").arg(source).args(&args));
    if again.stdout != a.stdout && a.status.code() == b.status.code() { return Some(Ok(())); }
    let show = |o: &Output| format!("código {:?}\n{}--\n{}", o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if (a.status.code(), &a.stdout, &a.stderr) != (b.status.code(), &b.stdout, &b.stderr) {
        return Some(Err(format!("intérprete: {}\nejecutable: {}", show(&a), show(&b))));
    }
    let clean = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace('\r', "");
    // Los errores esperados nombran el programa sin su carpeta.
    let parent = format!("{}{}", source.parent().unwrap().display(), std::path::MAIN_SEPARATOR);
    if let Some(e) = side("err") && clean(&e) != clean(&a.stderr).replace(&parent, "") { return Some(Err(format!("no son los errores esperados: {}", show(&a)))); }
    match side("out") {
        Some(out) if clean(&out) != clean(&a.stdout) => Some(Err(format!("no es la salida esperada: {}", show(&a)))),
        _ => Some(Ok(())),
    }
}

#[test]
fn interpreter_and_executable_agree() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("comparar");
    std::fs::create_dir_all(&folder).unwrap();
    let sources = sources();
    let (next, results) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some(source) = sources.get(next.fetch_add(1, Ordering::Relaxed)) {
                let result = compare(source, &folder);
                results.lock().unwrap().push((source.file_name().unwrap().to_string_lossy().into_owned(), result));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by(|a, b| a.0.cmp(&b.0));
    let skipped: Vec<_> = results.iter().filter(|r| r.1.is_none()).map(|r| r.0.as_str()).collect();
    let failed: Vec<_> = results.iter().filter_map(|(name, r)| Some(format!("== {name}\n{}", r.as_ref()?.as_ref().err()?))).collect();
    eprintln!("{} iguales, {} distintos, {} no compilan: {}", results.len() - skipped.len() - failed.len(), failed.len(), skipped.len(), skipped.join(" "));
    assert!(skipped.is_empty(), "no compilan: {}", skipped.join(" "));
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Lo mismo con índices calculados a punto de salirse: el ejecutable comprueba la suma junto con el límite.
#[test]
fn indexes_fail_the_same_way() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/escala/indices.n");
    let exe = Path::new(env!("CARGO_TARGET_TMPDIR")).join("indices.exe");
    let build = Command::new(NEXO).arg("build").arg(&source).arg("-o").arg(&exe).output().unwrap();
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
    const EDGE: [i64; 12] = [i64::MIN, i64::MIN + 1, i64::MIN + 2, i64::MAX, i64::MAX - 1, 1 << 62, -(1 << 62), -1, 0, 1, 2, 3];
    // Con `NEXO_INDICES=1` se prueban todos en vez de una muestra.
    let step = std::env::var("NEXO_INDICES").ok().and_then(|n| n.parse().ok()).unwrap_or(61);
    let all: Vec<_> = (0..9 * 12usize.pow(3)).step_by(step).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some(&k) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                let args = [(k % 9) as i64, EDGE[k / 9 % 12], EDGE[k / 108 % 12], EDGE[k / 1296]].map(|n| n.to_string());
                let a = Command::new(NEXO).arg("run").arg(&source).args(&args).output().unwrap();
                let b = Command::new(&exe).args(&args).output().unwrap();
                assert_eq!((a.status.code(), &a.stdout, &a.stderr), (b.status.code(), &b.stdout, &b.stderr), "{args:?}\n{}\n{}", String::from_utf8_lossy(&a.stderr), String::from_utf8_lossy(&b.stderr));
            });
        }
    });
}
