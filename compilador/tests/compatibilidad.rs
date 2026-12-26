//! Los programas que una versión publicada ya aceptaba siguen dando exactamente lo mismo.
//!
//! `tests/compatibilidad/<versión>/x.salida` es lo que escribió aquella versión: el código, la
//! salida y, detrás de `--- errores`, la de errores. No se vuelve a generar. Los programas que
//! incumplían el contrato y ahora se rechazan no están aquí: van en `NOVEDADES.md`.
//!
//! Los de antes de la 0.8 llaman `Array` a la lista: primero los pone al día `nexo fmt --migrate`, como haría su
//! autor, y así se comprueba también esa orden.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

mod ayuda;

#[test]
fn old_programs_still_do_the_same() {
    let (mut count, mut wrong) = (0, vec![]);
    for version in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compatibilidad")).unwrap() {
        let folder = ayuda::migrated(&version.unwrap().path(), "compatibilidad");
        for e in std::fs::read_dir(&folder).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_none_or(|x| x != "n") { continue; }
            let name = path.file_name().unwrap();
            let mut run = Command::new(env!("CARGO_BIN_EXE_nexo"));
            run.arg("run").arg(name).current_dir(&folder).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mocks = path.with_extension("env.json");
            if mocks.exists() { run.env("NEXO_MOCK_ENV", mocks); }
            let mut child = run.spawn().unwrap();
            let _ = child.stdin.take().unwrap().write_all(&std::fs::read(path.with_extension("in")).unwrap_or_default());
            let o = child.wait_with_output().unwrap();
            let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
            let got = format!("codigo {}\n{}--- errores\n{}", o.status.code().unwrap_or(-1), text(&o.stdout), text(&o.stderr));
            // Un nombre más corto delante mueve la columna de un fallo, no su línea.
            let loose = |s: &str| s.lines().map(|l| match l.rsplit_once(':') { Some((a, n)) if l.starts_with("fallo:") && n.parse::<u32>().is_ok() => a, _ => l }.to_owned() + "\n").collect::<String>();
            let mut want = text(&std::fs::read(path.with_extension("salida")).unwrap());
            // En macOS ningún nombre de archivo deja de ser UTF-8, y eso es lo que tiene que decir.
            if cfg!(target_os = "macos") && name == "d10_rutas_del_sistema.n" {
                want = "codigo 1\nes texto: false true\n--- errores\nerror: la ruta no es válida: ruta-de-prueba/x\u{fffd}\u{fffd}\u{fffd}.t (-9206)\n".into();
            }
            if loose(&got) != loose(&want) { wrong.push(format!("{}:\n{got}", path.display())); }
            count += 1;
        }
    }
    assert!(count >= 205, "solo hay {count}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
