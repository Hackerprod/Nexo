//! Lo que comparten varias pruebas.
use std::path::{Path, PathBuf};
use std::process::Command;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let q = to.join(p.file_name().unwrap());
        if p.is_dir() { copy(&p, &q); } else { std::fs::copy(&p, q).unwrap(); }
    }
}

/// Una copia de `folder`, en la carpeta temporal `name`, con sus programas de antes de la 0.8 puestos al día por
/// `nexo fmt --migrate`, como haría su autor. Los originales son del prototipo o de otra versión y no se tocan.
pub fn migrated(folder: &Path, name: &str) -> PathBuf {
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name).join(folder.file_name().unwrap());
    let _ = std::fs::remove_dir_all(&to);
    copy(folder, &to);
    // El compilador en Nexo no lo hace: con él en el sitio del de Rust, `NEXO_MIGRA` dice quién.
    let who = std::env::var_os("NEXO_MIGRA").unwrap_or_else(|| env!("CARGO_BIN_EXE_nexo").into());
    let order = |more: &[&str]| Command::new(&who).args(["fmt", "--migrate", "."]).args(more).current_dir(&to).output().unwrap();
    let o = order(&[]);
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    // Una vez puestos al día, no queda nada por cambiar.
    let o = order(&["--check"]);
    assert!(o.status.success() && o.stdout.is_empty(), "{}", String::from_utf8_lossy(&o.stdout));
    to
}
