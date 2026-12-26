//! Que dos hilos no toquen lo mismo a la vez sin ponerse de acuerdo. Lo mira ThreadSanitizer en el C de los programas que reparten tareas entre
//! hilos y en el de los que cambian en marcha. Una carrera casi nunca se nota en x86, donde el procesador respeta el orden de lo que se escribe, y en
//! ARM estropea datos de vez en cuando: aquí se ve siempre, en cualquiera de los dos.
//!
//! Hace falta gcc o clang con esa vigilancia. Sin ella, como con Visual C++, se dice y no se mira.
#![cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
#[path = "recarga/live.rs"]
mod live;
#[path = "recarga/vueltas.rs"]
mod vueltas;
use live::*;
use vueltas::*;

/// Un compilador de C que vigila, si lo hay: un guion que llama al de verdad.
fn watcher(dir: &Path) -> Option<PathBuf> {
    std::fs::write(dir.join("a.c"), "#include <pthread.h>\nstatic void* f(void* x) { return x; }\nint main(void) { pthread_t t; pthread_create(&t, 0, f, 0); return pthread_join(t, 0); }\n").unwrap();
    ["gcc", "clang"].iter().find_map(|cc| {
        let to = dir.join("vigila-gcc");
        std::fs::write(&to, format!("#!/bin/sh\nexec {cc} -fsanitize=thread -g -w \"$@\"\n")).unwrap();
        std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&to).unwrap().permissions(), 0o755);
        assert!(Command::new("chmod").arg("+x").arg(&to).status().unwrap().success());
        let exe = dir.join("a");
        let made = Command::new(&to).arg(dir.join("a.c")).arg("-o").arg(&exe).arg("-pthread").output().is_ok_and(|o| o.status.success());
        (made && Command::new(&exe).output().is_ok_and(|o| o.status.success())).then_some(to)
    })
}

#[test]
fn nobody_touches_the_same_at_once() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("carreras");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let Some(cc) = watcher(&dir) else { println!("sin mirar: ni gcc ni clang tienen aquí ThreadSanitizer"); return };
    let seen = |what: &str| {
        let text: String = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("visto")).map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        assert!(text.is_empty(), "{what}:\n{}", text.chars().take(6000).collect::<String>());
    };
    let options = format!("log_path={} exitcode=0", dir.join("visto").display());

    // Los programas del contrato que reparten entre hilos.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![here.join("tests/programas/memoria_hilos.n"), here.join("tests/programas/lineas_hilos.n")];
    for e in std::fs::read_dir(here.join("contrato/valido")).unwrap().flatten().map(|e| e.path()) {
        let main = if e.is_dir() { e.join("raiz.n") } else { e.clone() };
        let texts: Vec<String> = if e.is_dir() { std::fs::read_dir(&e).unwrap().flatten().filter_map(|f| std::fs::read_to_string(f.path()).ok()).collect() } else { vec![std::fs::read_to_string(&e).unwrap()] };
        if texts.iter().any(|t| t.contains("executor: migrable")) { all.push(main); }
    }
    assert!(all.len() >= 18, "solo hay {}", all.len());
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| while let Some(p) = all.get(next.fetch_add(1, SeqCst)) {
        let exe = dir.join(format!("p{}", all.iter().position(|q| q == p).unwrap()));
        let o = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(p).arg("--cc").arg(&cc).arg("-o").arg(&exe).output().unwrap();
        assert!(o.status.success(), "{}: {}", p.display(), String::from_utf8_lossy(&o.stderr));
        let input = std::fs::File::open(p.with_extension("in")).map_or_else(|_| std::process::Stdio::null(), Into::into);
        Command::new(&exe).current_dir(p.parent().unwrap()).env("TSAN_OPTIONS", &options).stdin(input).output().unwrap();
    }); });
    seen("programas con hilos");

    // Y cambiar un tipo con los hilos en marcha y las líneas llegando. SAFETY: ya no queda ningún otro hilo.
    unsafe { std::env::set_var("NEXO_CC", &cc); std::env::set_var("TSAN_OPTIONS", &options); }
    NATIVE.set(true);
    for (name, src) in [("carreras-hilos", SHARED), ("carreras-solo", ALONE)] {
        assert_eq!(turns(name, src, 4), ["fin"]);
        seen(name);
    }
}
