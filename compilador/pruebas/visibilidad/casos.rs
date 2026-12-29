//! Escribe en carpetas los programas de `casos.txt`.
use std::path::{Path, PathBuf};

pub struct Case { #[allow(dead_code)] pub name: String, #[allow(dead_code)] pub want: String, pub folder: PathBuf }

pub fn write(to: &Path, nexo: &str) -> Vec<Case> {
    let _ = std::fs::remove_dir_all(to);
    let text = include_str!("casos.txt").replace('\r', "");
    let mut out = vec![];
    for (n, case) in text.split("\n== ").skip(1).enumerate() {
        let (head, files) = case.split_once("\n-- ").unwrap();
        let (name, want) = head.split_once('\n').unwrap();
        let folder = to.join(format!("caso{n}"));
        let put = |path: &str, text: &str| { let p = folder.join(path); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap(); };
        let mut other = false;
        for f in files.split("\n-- ") {
            let (path, text) = f.split_once('\n').unwrap();
            put(path, &format!("{}\n", text.trim_end()));
            other |= path.starts_with("ui/");
        }
        let manifest = |name: &str, root: &str, deps: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nroot = \"{root}\"\n{deps}");
        put("nexo.toml", &manifest("programa", "raiz.n", if other { "\n[dependencies]\nui = { path = \"ui\" }\n" } else { "" }));
        if other {
            put("ui/nexo.toml", &manifest("ui", "ui.n", ""));
            let o = std::process::Command::new(nexo).arg("lock").current_dir(&folder).output().unwrap();
            assert!(o.status.success(), "{name}: {}", String::from_utf8_lossy(&o.stderr));
        }
        out.push(Case { name: name.into(), want: want.trim_end().into(), folder });
    }
    out
}
