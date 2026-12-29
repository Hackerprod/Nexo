//! Apunta de qué revisión sale este `nexo`, para `nexo version --verbose`. Sin Git, o fuera de su repositorio, queda sin saber y se
//! compila igual. `NEXO_REVISION` la dice a mano, para quien compila desde un archivo comprimido.
use std::process::Command;

/// Lo que acaba dentro del ejecutable.
const INSIDE: [&str; 6] = ["src", "std", "rt", "build.rs", "Cargo.toml", "Cargo.lock"];

fn git(args: &[&str]) -> Option<String> {
    let r = Command::new("git").args(args).output().ok()?;
    r.status.success().then(|| String::from_utf8_lossy(&r.stdout).trim().to_owned())
}

fn main() {
    println!("cargo::rerun-if-env-changed=NEXO_REVISION");
    for x in INSIDE { println!("cargo::rerun-if-changed={x}"); }
    let said = std::env::var("NEXO_REVISION").ok().filter(|r| !r.is_empty() && r.len() < 200 && r.chars().all(|c| c.is_ascii_graphic()));
    let (revision, dirty) = match said {
        Some(r) => (r, "unknown"),
        // El código puede estar suelto dentro de otro repositorio: entonces esa revisión no es la suya.
        None => match git(&["ls-files", "--error-unmatch", "Cargo.toml", "src/main.rs"]).and_then(|_| git(&["rev-parse", "HEAD"])) {
            Some(r) => {
                for f in ["HEAD", "logs/HEAD"] { if let Some(p) = git(&["rev-parse", "--git-path", f]).filter(|p| std::path::Path::new(p).exists()) { println!("cargo::rerun-if-changed={p}"); } }
                let mut ask = vec!["--no-optional-locks", "status", "--porcelain", "--"];
                ask.extend(INSIDE);
                (r, match git(&ask) { Some(s) if s.is_empty() => "no", Some(_) => "yes", None => "unknown" })
            }
            None => ("unknown".to_owned(), "unknown"),
        },
    };
    println!("cargo::rustc-env=NEXO_BUILT_FROM={revision}");
    println!("cargo::rustc-env=NEXO_BUILT_DIRTY={dirty}");
}
