//! El compilador escrito en Nexo, `nexo/`, da lo mismo que el de Rust: tokens, árbol con sus posiciones, errores con su texto y su ayuda,
//! formato, contratos que faltan y nombres. Se compara con todos los `.n` del repositorio, buenos y malos, y con esos mismos
//! estropeados al azar.
//!
//! `NEXO_FUZZ=N` cambia cuántos se estropean y `NEXO_SEMILLA=N` por dónde empieza.
use nexo::fmt::{self, Fail};
use nexo::{contracts, lex, naming, parse};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "autoalojamiento/volcado.rs"]
mod volcado;
use volcado::Out;

fn here() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
fn number(name: &str, or: u64) -> u64 { std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(or) }
fn folder(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("autoalojamiento").join(name);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    for p in all.map(|e| e.unwrap().path()) {
        if p.is_dir() { if !p.ends_with("target") { walk(&p, out); } } else if p.extension().is_some_and(|x| x == "n") { out.push(p); }
    }
}
fn corpus() -> Vec<PathBuf> {
    let mut out = vec![];
    for d in ["std", "nexo", "ejemplos", "contrato", "tests", "medidas", "../corpus", "../tests", "../docs"] { walk(&here().join(d), &mut out); }
    out.retain(|p| std::fs::read_to_string(p).is_ok());
    out.sort();
    out
}

/// Todo lo que da el de Rust. Lo mismo, en el mismo orden, que `All` en `nexo/main.n`.
fn all(src: &str) -> String {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut out = Out(String::new());
    match lex::lex_all(0, src) {
        Err(bad) => for e in &bad { out.diag(e); },
        Ok(toks) => {
            for t in &toks { out.token(t); out.0.push('\n'); }
            let (decls, bad, gaps) = parse::parse_all(0, toks);
            for d in &decls { out.decl(d); out.0.push('\n'); }
            for e in &bad { out.diag(e); }
            for g in &gaps { out.diag(&g.diag(0, Some("no_io"))); }
            for o in naming::check(&decls) { writeln!(out.0, "nombre {}-{} {} {}", o.span.start, o.span.end, o.name, o.want).unwrap(); }
        }
    }
    match fmt::format(0, src) {
        Ok(f) => { out.0.push_str("formato\n"); out.0.push_str(&f.text); }
        Err(Fail::Syntax(e)) => { out.0.push_str("sin formato\n"); out.diag(&e); }
        Err(Fail::Changed) => out.0.push_str("cambia\n"),
    }
    match contracts::add(0, src) {
        Ok(a) => if !a.gaps.is_empty() { for (s, m) in &a.gaps { writeln!(out.0, "falta {}-{} {m}", s.start, s.end).unwrap(); } out.0.push_str(&a.text); },
        Err(e) => { out.0.push_str("sin contratos\n"); out.diag(&e); }
    }
    out.0
}

/// El compilador en Nexo, como ejecutable. Se construye una vez.
fn built() -> &'static Path {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let to = folder("ejecutable").join("nexo-en-nexo.exe");
        let o = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(here().join("nexo/main.n")).arg("-o").arg(&to).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        to
    })
}
fn compiled() -> Command { Command::new(built()) }
fn interpreted() -> Command { let mut c = Command::new(env!("CARGO_BIN_EXE_nexo")); c.arg("run").arg(here().join("nexo/main.n")).arg("--"); c }

/// Compara lo que dan los dos con estos archivos. El analizador es recursivo: hilo con pila de sobra.
fn same(name: &str, order: impl Fn() -> Command + Sync, files: &[PathBuf]) {
    let dir = folder(name);
    let (order, dir) = (&order, &dir);
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = files.chunks(files.len().div_ceil(4).max(1)).enumerate().map(|(i, part)| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
            let list = dir.join(format!("{i}.txt"));
            std::fs::write(&list, part.iter().map(|p| p.display().to_string() + "\n").collect::<String>()).unwrap();
            let o = order().arg("volcar").arg(&list).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            let (given, mut at, mut bad) = (String::from_utf8(o.stdout).unwrap(), 0, vec![]);
            for p in part {
                let want = format!("=== {}\n{}\n", p.display(), all(&std::fs::read_to_string(p).unwrap()));
                if !given[at..].starts_with(&want) {
                    let end = given[at + 4..].find("\n=== ").map_or(given.len(), |n| at + 4 + n + 1);
                    let line = want.lines().zip(given[at..end].lines()).find(|(a, b)| a != b);
                    bad.push(format!("{}:\n  Rust: {}\n  Nexo: {}", p.display(), line.map_or("(más corto)", |x| x.0), line.map_or("(más corto)", |x| x.1)));
                    at = end;
                } else { at += want.len(); }
            }
            bad
        }).unwrap()).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} de {} distintos\n{}", bad.len(), files.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn every_program_in_the_repository() { same("todos", compiled, &corpus()); }

/// Los dos motores dan lo mismo: con `nexo run`, uno de cada ocho.
#[test]
fn the_interpreter_agrees() { same("interpretado", interpreted, &corpus().into_iter().step_by(8).collect::<Vec<_>>()); }

/// Programas estropeados: un token quitado, repetido o cambiado por otro, comentarios y saltos en medio, y contratos quitados.
#[test]
fn damaged_programs() {
    let (dir, sources) = (folder("estropeados"), corpus().iter().map(|p| std::fs::read_to_string(p).unwrap()).filter(|s| (20..20_000).contains(&s.len())).collect::<Vec<_>>());
    let mut seed = number("NEXO_SEMILLA", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as usize % n.max(1) };
    const NOTES: [&str; 7] = [" // nota\n", "\n// nota\n", "\n\n// a\n\n// b\n", "\n", "\n\n\n", "\r\n", "  "];
    const WORDS: [&str; 16] = ["view", "edit", "move", "let", "I64", "0", "x", "<", "?", ".", "(", ")", ";", ",", "with no_io", "Future<I64>"];
    let files: Vec<_> = (0..number("NEXO_FUZZ", 1500)).map(|i| {
        let mut s = sources[next(sources.len())].clone();
        for _ in 0..1 + next(4) {
            let Ok(toks) = lex::lex(0, &s) else { break };
            if toks.len() < 4 { break; }
            let span = |t: &lex::Token| t.start as usize..t.end as usize;
            let (a, b) = (span(&toks[next(toks.len() - 1)]), span(&toks[next(toks.len() - 1)]));
            match next(8) {
                0 => s.replace_range(a, ""),
                1 => { let w = s[b].to_owned(); s.replace_range(a, &w); }
                2 => s.replace_range(a, WORDS[next(WORDS.len())]),
                3 | 4 => s.insert_str(a.end, NOTES[next(NOTES.len())]),
                5 => { let w = s[a.clone()].to_owned(); s.insert_str(a.end, &format!(" {w}")); }
                // Un `with` entero, hasta su `;`, su `{` o su cierre.
                _ => if let Some(i) = s.match_indices(" with ").map(|x| x.0).nth(next(8)) {
                    let open = s[i + 6..].starts_with('{');
                    let end = s[i + 6..].find(if open { &['}'][..] } else { &[';', '{', ')', '>'] }).map(|n| i + 6 + n + open as usize);
                    if let Some(end) = end { s.replace_range(i..end, ""); }
                },
            }
        }
        let p = dir.join(format!("{i}.n"));
        std::fs::write(&p, s).unwrap();
        p
    }).collect();
    same("lista", compiled, &files);
}

/// Tiempo y memoria de los dos, por turnos: `cargo test --release --test autoalojamiento measure -- --ignored --nocapture`.
/// La referencia hace lo mismo desde esta misma prueba, en un proceso aparte.
#[test]
#[ignore = "es una medida: pide la máquina libre"]
fn measure() {
    let dir = folder("medida");
    // Doce veces el propio compilador, que son unas 70.000 líneas, en un archivo por copia y pieza.
    let mut own = vec![];
    walk(&here().join("nexo"), &mut own);
    let list: String = own.iter().map(|p| p.display().to_string() + "\n").collect();
    let small = dir.join("uno.txt");
    std::fs::write(&small, &list).unwrap();
    let big = dir.join("doce.txt");
    std::fs::write(&big, list.repeat(12)).unwrap();
    let lines: usize = own.iter().map(|p| std::fs::read_to_string(p).unwrap().lines().count()).sum();
    for (what, list, times) in [("el compilador", &small, 30), ("doce veces", &big, 15)] {
        let mut took = [vec![], vec![]];
        for i in 0..times * 2 {
            let nexo = i % 4 == 0 || i % 4 == 3;
            let mut c = if nexo { let mut c = compiled(); c.arg("leer").arg(list); c } else {
                let mut c = Command::new(std::env::current_exe().unwrap());
                c.args(["--exact", "reference", "--ignored", "--nocapture"]).env("NEXO_LISTA", list);
                c
            };
            let start = std::time::Instant::now();
            assert!(c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success());
            took[nexo as usize].push(start.elapsed());
        }
        for (who, t) in ["Rust", "Nexo"].iter().zip(&mut took) {
            t.sort();
            println!("{what}, {} líneas, {who}: mediana {:.1?}, p95 {:.1?}", if list == &small { lines } else { lines * 12 }, t[t.len() / 2], t[(t.len() * 95).div_ceil(100) - 1]);
        }
    }
}
#[test]
#[ignore = "la usa `measure`"]
fn reference() {
    let list = std::env::var("NEXO_LISTA").expect("la pone `measure`");
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || for p in std::fs::read_to_string(list).unwrap().lines() { std::hint::black_box(all(&std::fs::read_to_string(p).unwrap())); }).unwrap().join().unwrap();
}
