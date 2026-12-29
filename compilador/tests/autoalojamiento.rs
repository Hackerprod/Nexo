//! El compilador escrito en Nexo, `nexo/`, da lo mismo que el de Rust: tokens, árbol con sus posiciones, errores con su texto y su ayuda,
//! formato, contratos que faltan y nombres; del programa entero, la misma IR o los mismos errores, con sus constantes calculadas; y, del programa ya comprobado, el mismo C. Se compara con todos los `.n` del repositorio, buenos y malos, y con esos mismos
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
#[path = "autoalojamiento/ir.rs"]
mod ir;
#[path = "autoalojamiento/fuera.rs"]
mod fuera;
#[path = "autoalojamiento/recarga.rs"]
mod recarga;
#[allow(dead_code)]
#[path = "escala/corpus.rs"]
mod escala;
#[path = "generadores/letras.rs"]
mod letras;
#[path = "generadores/bucles.rs"]
mod bucles;
#[path = "generadores/tipos.rs"]
mod tipos;
#[path = "generadores/prestamos.rs"]
mod prestamos;
use volcado::Out;

#[path = "visibilidad/casos.rs"]
mod casos;

fn here() -> &'static Path {
    static INTERNAL: std::sync::Once = std::sync::Once::new();
    // El compilador en Nexo usa `std.raw`, que para los demás no existe. SAFETY: antes que nada, y nadie más lo cambia.
    INTERNAL.call_once(|| unsafe { std::env::set_var("NEXO_INTERNO", "1") });
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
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

/// Todo lo que da el de Rust. Lo mismo, en el mismo orden, que `All` en `nexo/compare.n`.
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
            let o = order().args(["comparar", "volcar"]).arg(&list).output().unwrap();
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

/// Lo que escribe el emisor de Rust, sin el runtime, que es el mismo.
fn c_of(p: &nexo::ir::Program, hot: bool) -> String { bare(if hot { nexo::cgen::generate_hot(p, "este") } else { nexo::cgen::generate(p) }, true) }
fn bare(mut out: String, hot: bool) -> String {
    for parts in [&["core", "raw"][..], &["std", "task", "tls", "net", "process", "vm"], &["hot"][..usize::from(hot)]] {
        if parts.is_empty() { continue; }
        let text: String = parts.iter().map(|n| std::fs::read_to_string(here().join(format!("rt/nx_{n}.h"))).unwrap()).collect();
        out = out.replacen(&text, "", 1);
    }
    out
}
/// Compara el C que escriben los dos de cada programa bueno, que se da ya comprobado.
fn same_c(name: &str, order: impl Fn() -> Command + Sync, files: &[PathBuf], parts: bool, hot: bool) {
    let dir = folder(name);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (order, dir, next) = (&order, &dir, &next);
    let found: Vec<(usize, Vec<String>)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|k| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
            let (mut list, mut want) = (String::new(), vec![]);
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(path) = files.get(i) else { break };
                let Ok(p) = nexo::check::compile(&path.display().to_string(), &std::fs::read_to_string(path).unwrap(), true) else { continue };
                let to = dir.join(format!("{i}.ir"));
                std::fs::write(&to, ir::program(&p)).unwrap();
                list += &format!("{}\n", to.display());
                want.push((path, to, if parts { nexo::cgen::units::units(&p, 4000, hot.then_some("este")).unwrap_or_default().join("//-----\n") } else { c_of(&p, hot) }));
            }
            let at = dir.join(format!("{k}.txt"));
            std::fs::write(&at, list).unwrap();
            let o = order().env("NEXO_RT", if parts { here().join("rt") } else { dir.clone() }).arg("comparar").arg(match (parts, hot) { (true, true) => "c-partes-vivo", (true, false) => "c-partes", (false, true) => "c-vivo", _ => "c" }).arg(&at).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            let n = want.len();
            (n, want.into_iter().filter_map(|(path, to, want)| {
                let given = std::fs::read_to_string(to.with_extension("ir.c")).unwrap_or_default();
                if given == want { return None; }
                let at = given.bytes().zip(want.bytes()).take_while(|(a, b)| a == b).count();
                let near = |s: &str| String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(60)..(at + 60).min(s.len())]).into_owned();
                Some(format!("{}:\n  Rust: {}\n  Nexo: {}", path.display(), near(&want), near(&given)))
            }).collect())
        }).unwrap()).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let (n, bad) = (found.iter().map(|f| f.0).sum::<usize>(), found.into_iter().flat_map(|f| f.1).collect::<Vec<_>>());
    assert!(bad.is_empty(), "{} de {n} distintos\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    assert!(n > files.len() / 8, "solo {n} programas");
    println!("{n} programas");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_same_c() { same_c("c", compiled, &corpus(), false, false); }

/// Lo mismo repartido en varios `.c`, que es como se construye con `--debug` un programa grande: uno de cada seis, con el runtime de verdad.
/// El de un ejecutable que se puede cambiar en marcha: con dónde mira y lo que apunta mientras espera.
#[test]
fn the_same_c_that_can_change() {
    let mut files = corpus();
    files.extend(random("azar-vivo", |t| t));
    same_c("c-vivo", compiled, &files, false, true);
    same_c("c-partes-vivo", compiled, &files.into_iter().step_by(6).collect::<Vec<_>>(), true, true);
}
#[test]
fn the_same_c_in_parts() { same_c("c-partes", compiled, &corpus().into_iter().step_by(6).collect::<Vec<_>>(), true, false); }

/// Programas al azar: de tipos de toda clase, de bucles que cuentan y de préstamos.
fn random(name: &str, change: impl Fn(String) -> String) -> Vec<PathBuf> {
    let (dir, first, count) = (folder(name), number("NEXO_SEMILLA", 1), number("NEXO_FUZZ", 300));
    (first..first + count).map(|seed| {
        let text = match seed % 4 {
            3 => letras::Letters::program(seed, 24),
            0 => tipos::Gen::program(seed),
            1 => bucles::Gen::program(seed, 24),
            _ => { let case = prestamos::Lend::case(seed); let call = prestamos::Lend::call(seed, case.starts_with("async")); format!("{}{case}fn Main() {{\n{call}}}\n", prestamos::LENT) }
        };
        let p = dir.join(format!("{seed}.n"));
        std::fs::write(&p, change(text)).unwrap();
        p
    }).collect()
}
#[test]
fn the_same_c_of_random_programs() { same_c("c-azar", compiled, &random("azar", |t| t), false, false); }

/// Lo que da el comprobador de Rust: la IR del programa, o sus errores.
fn checked(path: &Path, text: &str) -> String {
    match nexo::check::compile(&path.display().to_string(), text, true) {
        Ok(p) => ir::program(&p),
        Err((files, bad)) => { let mut out = Out(String::new()); for e in &bad { write!(out.0, "{} ", files[e.file as usize].0).unwrap(); out.diag(e); } out.0 }
    }
}
/// Compara lo que dicen los dos comprobadores de cada programa: la misma IR, instrucción a instrucción, o los mismos errores.
fn same_ir(name: &str, order: impl Fn() -> Command + Sync, files: &[PathBuf]) {
    let dir = folder(name);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (order, dir, next) = (&order, &dir, &next);
    let found: Vec<(usize, Vec<String>)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|k| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
            let (mut good, mut bad) = (0, vec![]);
            loop {
                let from = next.fetch_add(16, std::sync::atomic::Ordering::Relaxed);
                let Some(part) = files.get(from..(from + 16).min(files.len())).filter(|p| !p.is_empty()) else { break };
                let (at, to) = (dir.join(format!("{k}.txt")), |i: usize| dir.join(format!("{k}-{i}.ir")));
                std::fs::write(&at, part.iter().enumerate().map(|(i, p)| format!("{}\t{}\n", p.display(), to(i).display())).collect::<String>()).unwrap();
                let o = order().env("NEXO_STD", here().join("std")).args(["comparar", "comprobar"]).arg(&at).output().unwrap();
                assert!(o.status.success(), "{}: {}", part[0].display(), String::from_utf8_lossy(&o.stderr));
                for (i, path) in part.iter().enumerate() {
                    let (want, given) = (checked(path, &std::fs::read_to_string(path).unwrap()), std::fs::read_to_string(to(i)).unwrap());
                    if want == given { good += !want.contains(" ! NX-") as usize; continue; }
                    let near = |s: &str, at: usize| String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(90).min(s.len())..(at + 90).min(s.len())]).into_owned();
                    let at = given.bytes().zip(want.bytes()).take_while(|(a, b)| a == b).count();
                    bad.push(format!("{}:\n  Rust: {}\n  Nexo: {}", path.display(), near(&want, at), near(&given, at)));
                }
            }
            (good, bad)
        }).unwrap()).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let (good, bad) = (found.iter().map(|f| f.0).sum::<usize>(), found.into_iter().flat_map(|f| f.1).collect::<Vec<_>>());
    assert!(bad.is_empty(), "{} de {} distintos\n{}", bad.len(), files.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    println!("{} programas, {good} de ellos buenos", files.len());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_same_checks() { same_ir("comprobar", compiled, &corpus()); }
/// Una constante que falla dentro de la biblioteca: los dos dicen la misma línea del programa.
#[test]
fn the_same_blame() {
    let dir = folder("culpas");
    let mut files = vec![];
    for (n, body) in ["return \"A\".ByteAt(1);", "let xs = [1, 2]; return U8(xs[5]);", "var m: Map<I64, U8> = NewMap(); return m[3];", "test.Check(1 == 2, \"no\"); return 1;", "return U8(core.MakeList(3, fn(i: view I64) -> I64 { return \"abc\".ByteAt(i + 1).Bits(); })[0]);",
        "return U8(core.FillList(1, 3)[0 - 1]);", "return \"é\".ByteAt(7);"].iter().enumerate() {
        let p = dir.join(format!("c{n}.n"));
        std::fs::write(&p, format!("use std.core;\nuse std.test;\nfn Uno() -> U8 {{\n    {body}\n}}\nfn Dos() -> U8 {{\n    return Uno();\n}}\nconst valor: U8 = comptime Dos();\nfn Main() {{ Print(valor); }}\n")).unwrap();
        files.push(p);
    }
    same_ir("comprobar-culpas", compiled, &files);
}
/// Quién ve cada cosa: los mismos casos que `tests/visibilidad.rs`, y sus archivos sueltos.
#[test]
fn the_same_visibility() {
    let dir = folder("visibilidad");
    let files: Vec<PathBuf> = casos::write(&dir, env!("CARGO_BIN_EXE_nexo")).into_iter().map(|c| c.folder.join("raiz.n")).collect();
    same_ir("comprobar-visibilidad", compiled, &files);
    let mut all = vec![];
    walk(&dir, &mut all);
    same("visibilidad-lista", compiled, &all);
}
#[test]
fn the_same_checks_of_random_programs() { same_ir("comprobar-azar", compiled, &random("azar-ir", |t| t)); }
#[test]
fn the_same_checks_of_damaged_programs() { same_ir("comprobar-estropeados", compiled, &damaged("estropeados-ir")); }

/// Una cadena de cambios, con los dos: si algo es distinto, lo que pasa. Los textos y lo que da cada uno se quedan en `keep`.
fn same_chain(dir: &Path, k: usize, path: &Path, texts: &[String], all: Vec<nexo::ir::Program>, past: bool, keep: &str) -> Option<String> {
    let mut line = path.display().to_string();
    for (j, t) in texts.iter().enumerate() { let to = dir.join(format!("{k}-{j}.n")); std::fs::write(&to, t).unwrap(); line += &format!("\t{}", to.display()); }
    let (at, out) = (dir.join(format!("{k}.txt")), dir.join(format!("{k}.out")));
    std::fs::write(&at, format!("{line}\t{}\n", out.display())).unwrap();
    let _ = std::fs::remove_file(&out);
    let mut c = compiled();
    if past { c.env("NEXO_PASADO", "1"); }
    let o = c.env("NEXO_STD", here().join("std")).env("NEXO_RT", here().join("rt")).args(["comparar", "recarga"]).arg(&at).output().unwrap();
    let want = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| recarga::chain(all.into_iter(), past, &|c| bare(c, false)))).unwrap_or_else(|_| "el de Rust se cae".into());
    let given = std::fs::read_to_string(&out).unwrap_or_default();
    if want == given && o.status.success() { return None; }
    let keep = dir.join(keep);
    std::fs::create_dir_all(&keep).unwrap();
    for (j, t) in texts.iter().enumerate() { std::fs::write(keep.join(format!("{j}.n")), t).unwrap(); }
    std::fs::write(keep.join("rust.txt"), &want).unwrap();
    std::fs::write(keep.join("nexo.txt"), &given).unwrap();
    let line = want.lines().zip(given.lines()).position(|(a, b)| a != b).unwrap_or(0);
    let cut = |s: &str| s.lines().nth(line).unwrap_or("").chars().take(200).collect::<String>();
    Some(format!("{} ({}), línea {line}: {}\n  Rust: {}\n  Nexo: {}", path.display(), keep.display(), String::from_utf8_lossy(&o.stderr), cut(&want), cut(&given)))
}
fn compile_text(path: &Path, text: &str) -> Option<nexo::ir::Program> { nexo::check::compile(&path.display().to_string(), text, true).ok() }
/// `each` con cada uno, entre cuatro hilos. Da cuántos cambios se han comparado; falla si alguno es distinto.
fn chains<X: Sync>(name: &str, list: &[X], each: impl Fn(&Path, usize, usize, &X) -> Option<(usize, Option<String>)> + Sync) {
    let dir = folder(name);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found: Vec<(usize, Option<String>)> = std::thread::scope(|s| {
        let (next, dir, each) = (&next, &dir, &each);
        let all: Vec<_> = (0..4).map(|k| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
            let mut out = vec![];
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(x) = list.get(i) else { return out };
                out.extend(each(dir, k, i, x));
            }
        }).unwrap()).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let bad: Vec<_> = found.iter().filter_map(|f| f.1.clone()).collect();
    assert!(bad.is_empty(), "{} programas distintos\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    println!("{} cambios", found.iter().map(|f| f.0).sum::<usize>());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Un programa que cambia en marcha varias veces: si cabe cada cambio y por qué no, el programa que queda, por dónde sigue cada función, cómo se
/// convierte cada valor y el C de la biblioteca de cada cambio. Con los programas del repositorio y con otros al azar, y cambios pequeños al azar.
#[test]
fn the_same_reloads() {
    let mut files = runnable();
    files.extend(random("azar-recarga", |t| t));
    if let Ok(n) = std::env::var("NEXO_SOLO") { files.retain(|p| p.to_string_lossy().contains(&n)); }
    let first = number("NEXO_SEMILLA", 1);
    chains("recarga", &files, |dir, k, i, path| {
        let mut text = std::fs::read_to_string(path).unwrap();
        let mut r = tipos::Rng::new(first.wrapping_mul(7919) + i as u64);
        let (mut all, mut texts) = (vec![compile_text(path, &text)?], vec![text.clone()]);
        for _ in 0..24 {
            if all.len() == 4 { break; }
            let mut new = recarga::edit(&mut r, &text);
            if r.chance(40) { new = recarga::edit(&mut r, &new); }
            if new == text { continue; }
            let Ok(Some(p)) = std::panic::catch_unwind(|| compile_text(path, &new)) else { continue };
            all.push(p);
            texts.push(new.clone());
            text = new;
        }
        if all.len() < 2 { return None; }
        Some((all.len() - 1, same_chain(dir, k, path, &texts, all, i % 4 == 0, &format!("malo{i}"))))
    });
}
/// Lo mismo con los cambios de las pruebas de recarga, donde cambian tipos con valores vivos. `cadenas` se hace con ellas (`recarga/live.rs`).
#[test]
fn the_same_reloads_of_living_types() {
    let mut list = vec![];
    if let Ok(dir) = std::env::var("NEXO_CADENAS") {
        for d in std::fs::read_dir(dir).unwrap().flatten() {
            let n = std::fs::read_dir(d.path()).unwrap().count();
            list.push((d.file_name().into_string().unwrap(), (0..n).map(|i| std::fs::read_to_string(d.path().join(format!("{i}.n"))).unwrap()).collect::<Vec<_>>()));
        }
    } else {
        for d in std::fs::read_dir(here().join("tests/autoalojamiento/cadenas")).unwrap().flatten() {
            list.push((d.file_name().into_string().unwrap(), std::fs::read_to_string(d.path()).unwrap().split("//-----\n").map(str::to_owned).collect()));
        }
    }
    let list: Vec<_> = list.into_iter().flat_map(|(n, t)| [(n.clone(), t.clone(), false), (n + "-pasado", t, true)]).collect();
    chains("recarga-tipos", &list, |dir, k, _, (name, texts, past)| {
        let path = Path::new("p.n");
        let (all, texts): (Vec<_>, Vec<_>) = texts.iter().filter_map(|t| Some((compile_text(path, t)?, t.clone()))).unzip();
        (all.len() > 1).then(|| (all.len() - 1, same_chain(dir, k, path, &texts, all, *past, name)))
    });
}

/// El mismo programa con todo lo que hacía `Main` calculado al compilar: lo que iba a escribir queda en una lista constante.
fn as_constant(text: &str) -> Option<String> {
    let closing = |from: usize, open: u8, close: u8| {
        let (mut depth, mut i) = (0, from);
        while i < text.len() {
            match text.as_bytes()[i] {
                b'\\' => i += 1,
                b if b == open => depth += 1,
                b if b == close => { depth -= 1; if depth == 0 { return Some(i); } }
                _ => {}
            }
            i += 1;
        }
        None
    };
    let start = text.find("\nfn Main()")? + 1;
    let open = start + text[start..].find('{')?;
    let end = closing(open, b'{', b'}')?;
    let (mut body, mut at) = (String::new(), open + 1);
    while let Some(i) = text.get(at..end)?.find("Print(").map(|i| at + i) {
        let j = closing(i, b'(', b')')?;
        body += &format!("{}edit zz.Push(\"{{({})}}\")", &text[at..i], text.get(i + 6..j)?);
        at = j + 1;
    }
    body += text.get(at..end)?;
    Some(format!("{}fn Zz() -> List<String> {{ var zz: List<String> = [];{} return zz; }}\nconst zq: List<String> = comptime Zz();\nfn Main() {{ for z in zq {{ Print(z); }} }}{}", &text[..start], body.replace("return;", "return zz;"), &text[end + 1..]))
}
/// Calculan lo mismo al compilar, o dicen el mismo fallo en el mismo sitio.
#[test]
fn the_same_constants() {
    let dir = folder("constantes-n");
    let files: Vec<_> = corpus().iter().enumerate().filter_map(|(i, p)| {
        let p = (as_constant(&std::fs::read_to_string(p).unwrap())?, dir.join(format!("{i}.n")));
        std::fs::write(&p.1, p.0).unwrap();
        Some(p.1)
    }).collect();
    same_ir("constantes", compiled, &files);
    same_ir("constantes-azar", compiled, &random("constantes-azar-n", |t| as_constant(&t).unwrap()));
}

/// Los dos motores dan lo mismo: con `nexo run`, uno de cada ocho, y el C, uno de cada cuarenta.
#[test]
fn the_interpreter_agrees() {
    same("interpretado", interpreted, &corpus().into_iter().step_by(8).collect::<Vec<_>>());
    same_c("c-interpretado", interpreted, &corpus().into_iter().step_by(40).collect::<Vec<_>>(), false, false);
    same_ir("comprobar-interpretado", interpreted, &corpus().into_iter().step_by(40).collect::<Vec<_>>());
}

/// Programas estropeados: un token quitado, repetido o cambiado por otro, comentarios y saltos en medio, y contratos quitados.
fn damaged(name: &str) -> Vec<PathBuf> {
    let (dir, sources) = (folder(name), corpus().iter().map(|p| std::fs::read_to_string(p).unwrap()).filter(|s| (20..20_000).contains(&s.len())).collect::<Vec<_>>());
    let mut seed = number("NEXO_SEMILLA", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as usize % n.max(1) };
    const NOTES: [&str; 7] = [" // nota\n", "\n// nota\n", "\n\n// a\n\n// b\n", "\n", "\n\n\n", "\r\n", "  "];
    const WORDS: [&str; 16] = ["view", "edit", "move", "let", "I64", "0", "x", "<", "?", ".", "(", ")", ";", ",", "with no_io", "Future<I64>"];
    (0..number("NEXO_FUZZ", 1500)).map(|i| {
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
    }).collect()
}
/// Los números del código, con exponente y sin él, bien y mal escritos: los mismos tokens, el mismo valor y los mismos errores.
#[test]
fn what_is_outside_is_up_to_date() { fuera::check(here()); }

/// Lo que da un programa: lo que escribe y cómo acaba. Cada vez en una carpeta vacía.
fn ran(mut c: Command, file: &Path, place: &Path) -> (Option<i32>, String, String) {
    std::fs::create_dir_all(place).unwrap();
    let input = std::fs::read(file.with_extension("in")).unwrap_or_default();
    let mut child = c.arg(file).current_dir(place).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    // Uno que no lee nada puede haber acabado ya.
    std::thread::spawn(move || { let _ = std::io::Write::write_all(&mut to, &input); });
    let o = child.wait_with_output().unwrap();
    let _ = std::fs::remove_dir_all(place);
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}
/// El intérprete en Nexo y el de Rust, con cada programa.
fn same_runs(name: &str, files: &[PathBuf]) {
    let dir = folder(name);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for k in 0..4 {
        let (dir, next, bad) = (&dir, &next, &bad);
        s.spawn(move || while let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let rust = || { let mut c = Command::new(env!("CARGO_BIN_EXE_nexo")); c.args(["run", "--no-hot"]); ran(c, f, &dir.join(k.to_string())) };
            let nexo = || { let mut c = compiled(); c.env("NEXO_STD", here().join("std")).arg("run"); ran(c, f, &dir.join(k.to_string())) };
            let (a, b) = (rust(), nexo());
            // Lo que depende del reloj o del azar tampoco lo repite el de Rust.
            if a != b && (0..3).all(|_| rust() == a && nexo() != a) { bad.lock().unwrap().push(format!("{}:\n  Rust: {a:?}\n  Nexo: {b:?}", f.display())); }
        });
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{} de {} distintos\n{}", bad.len(), files.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}
/// Sin los que no compilan, que son cosa del comprobador, ni los que esperan a otro equipo o a una persona.
fn runnable() -> Vec<PathBuf> {
    let mut out = vec![];
    for d in ["contrato/valido", "ejemplos", "tests/programas", "tests/biblioteca"] { walk(&here().join(d), &mut out); }
    out.retain(|p| p.parent().is_some_and(|d| ["valido", "ejemplos", "programas", "biblioteca"].iter().any(|x| d.ends_with(x))) && !["servidor.n", "partes.n"].iter().any(|x| p.ends_with(x)));
    out.sort();
    out
}
#[test]
fn every_program_runs_the_same() { same_runs("ejecutar", &runnable()); }
#[test]
fn random_programs_run_the_same() {
    let mut all = random("azar-ejecutar", |t| t);
    // El error de uno que no vale lo escribe todavía cada uno a su manera; que sea el mismo lo mira `random_programs`.
    all.retain(|p| nexo::check::compile(&p.display().to_string(), &std::fs::read_to_string(p).unwrap(), true).is_ok());
    same_runs("ejecutar-azar", &all);
}

#[test]
fn numbers_are_written_the_same_way() {
    let dir = folder("numeros");
    let mut all = vec![];
    for whole in ["0", "1", "17", "340282346638528859811704183484516925440", "00012"] {
        for part in ["", ".5", ".0001", ".", "..<3", ".Abs()"] {
            for power in ["", "e", "E", "e6", "e-6", "E+3", "e+", "e-", "e 3", "e-0", "e400", "e-400", "e00000000000000000003", "e5x", "e5u8", "e5.5", "e5e5", "ee5", "e_5", "else", "then", "e3then", "_0"] {
                let p = dir.join(format!("{}.n", all.len()));
                std::fs::write(&p, format!("fn Main() {{ Print({whole}{part}{power}); let x: F32 = -{whole}{part}{power} * 2.0; }}\n")).unwrap();
                all.push(p);
            }
        }
    }
    same("numeros-lista", compiled, &all);
    same_ir("numeros-ir", compiled, &all);
}
#[test]
fn damaged_programs() { same("lista", compiled, &damaged("estropeados")); }

/// El compilador en Nexo, construido con el de Rust, se compila a sí mismo: escribe el mismo C que Rust, y el que sale de ahí lo vuelve a escribir igual.
/// A qué se refiere cada nombre escrito, que es de lo que vive `nexo fmt --fix-names`; y que a cada declaración se le puede dar otro nombre.
#[test]
fn the_same_names() {
    let files = corpus();
    let dir = folder("nombres");
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..4).map(|k| { let (files, dir) = (&files, &dir); std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
            let part: Vec<_> = files.iter().skip(k).step_by(4).map(|p| p.display().to_string()).collect();
            let list = dir.join(format!("{k}.txt"));
            std::fs::write(&list, part.join("\n")).unwrap();
            let say = |order: &str| { let o = compiled().args(["comparar", order]).arg(&list).output().unwrap(); assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)); String::from_utf8(o.stdout).unwrap() };
            let given = say("nombres");
            let mut bad = vec![];
            for (p, got) in part.iter().zip(given.split("=== ").skip(1)) {
                // Las rutas no se ordenan igual en los dos.
                let sorted = |t: &str| { let mut v: Vec<_> = t.lines().map(str::to_owned).collect(); v.sort(); v.join("\n") };
                let (want, got) = (sorted(&nexo::rename::told(p)), sorted(got.split_once('\n').unwrap().1));
                if got != want { bad.push(format!("{p}: {:?}", want.lines().chain(std::iter::repeat("nada")).zip(got.lines().chain(std::iter::repeat("nada"))).find(|(a, b)| a != b))); }
            }
            bad.extend(say("renombrar").split("=== ").skip(1).filter(|x| x.trim_end().contains('\n')).map(|x| format!("renombrar {x}")));
            bad
        }).unwrap() }).collect();
        parts.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} distintos\n{}", bad.len(), bad.iter().take(10).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn it_compiles_itself() {
    let dir = folder("generaciones");
    let own = "nexo/main.n";
    let write = |exe: &Path| {
        let o = Command::new(exe).args(["comparar", "compilar"]).arg(own).current_dir(here()).env("NEXO_STD", "std").env("NEXO_RT", "rt").output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim_end_matches(['\r', '\n']).to_owned()
    };
    let rust = std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        let p = nexo::check::compile(own, &std::fs::read_to_string(here().join(own)).unwrap(), true).ok().expect("compila");
        nexo::cgen::generate(&p).trim_end().to_owned()
    }).unwrap().join().unwrap();
    let first = write(built());
    assert!(first == rust, "la primera generación no escribe el C de Rust");
    let mut code = first;
    for n in 2..=3 {
        let exe = dir.join(format!("{n}.exe"));
        nexo::toolchain::build(&code, &nexo::toolchain::Options { output: exe.clone(), debug: true, ..Default::default() }).unwrap();
        let next = write(&exe);
        assert!(next == code, "la generación {n} no escribe el mismo C");
        code = next;
    }
    // Por otro camino, por si el de Rust metiera al construirlo un fallo que se copiara solo: el intérprete.
    let o = interpreted().args(["comparar", "compilar"]).arg(own).current_dir(here()).env("NEXO_STD", "std").env("NEXO_RT", "rt").output().unwrap();
    assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).trim_end() == code, "con `nexo run` no sale el mismo C");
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
            let mut c = if nexo { let mut c = compiled(); c.args(["comparar", "leer"]).arg(list); c } else {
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
/// Lo que tardan los dos en escribir el C de un programa ya comprobado: `NEXO_PROGRAMA=ruta`, o el propio compilador.
#[test]
#[ignore = "es una medida: pide la máquina libre"]
fn measure_c() {
    let path = std::env::var("NEXO_PROGRAMA").map_or_else(|_| here().join("nexo/main.n"), PathBuf::from);
    let dir = folder("medida-c");
    let text = std::fs::read_to_string(&path).unwrap();
    let p = std::thread::Builder::new().stack_size(256 << 20).spawn(move || nexo::check::compile(&path.display().to_string(), &text, true).ok().expect("compila")).unwrap().join().unwrap();
    let (at, list) = (dir.join("programa.ir"), dir.join("lista.txt"));
    std::fs::write(&at, ir::program(&p)).unwrap();
    std::fs::write(&list, at.display().to_string() + "\n").unwrap();
    let size = c_of(&p, false).len();
    let time = |f: &dyn Fn()| -> Vec<u128> { (0..15).map(|_| { let start = std::time::Instant::now(); f(); start.elapsed().as_micros() }).collect() };
    let rust = [time(&|| { std::hint::black_box(nexo::cgen::generate(&p)); }), time(&|| { std::hint::black_box(nexo::cgen::units::units(&p, 200_000, None)); })];
    let o = compiled().env("NEXO_RT", here().join("rt")).args(["comparar", "c-tiempos"]).arg(&list).output().unwrap();
    assert!(o.status.success());
    let given: Vec<Vec<u128>> = String::from_utf8(o.stdout).unwrap().lines().map(|l| l.split(' ').take(2).map(|x| x.parse::<u128>().unwrap() / 1000).collect()).collect();
    println!("{size} bytes de C, sin contar el runtime");
    for (k, what) in ["en uno", "en varios"].iter().enumerate() {
        for (who, mut t) in [("Rust", rust[k].clone()), ("Nexo", given.iter().map(|x| x[k]).collect())] { t.sort(); println!("{what}, {who}: mediana {:.1} ms, p95 {:.1} ms", t[t.len() / 2] as f64 / 1e3, t[(t.len() * 95).div_ceil(100) - 1] as f64 / 1e3); }
    }
}

/// Lo que tardan los dos en comprobar un programa entero, como procesos y por turnos: `NEXO_PROGRAMA=ruta`, o el propio compilador.
#[test]
#[ignore = "es una medida: pide la máquina libre"]
fn measure_checks() {
    let dir = folder("medida-comprobar");
    escala::Corpus::new(100_000).write(&dir);
    let programs = std::env::var("NEXO_PROGRAMA").map_or_else(|_| vec![(here().join("nexo/main.n"), 30), (dir.join("main.n"), 10)], |p| vec![(PathBuf::from(p), 30)]);
    for (path, times) in programs {
        let mut took = [vec![], vec![]];
        for i in 0..times * 2 {
            let nexo = i % 4 == 0 || i % 4 == 3;
            let mut c = if nexo { compiled() } else { Command::new(env!("CARGO_BIN_EXE_nexo")) };
            c.args(if nexo { &["comparar", "mirar"][..] } else { &["check"] }).arg(&path).env("NEXO_STD", here().join("std"));
            let start = std::time::Instant::now();
            assert!(c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success());
            took[nexo as usize].push(start.elapsed());
        }
        for (who, t) in ["Rust", "Nexo"].iter().zip(&mut took) { t.sort(); println!("comprobar {}, {who}: mediana {:.1?}, p95 {:.1?}", path.display(), t[t.len() / 2], t[(t.len() * 95).div_ceil(100) - 1]); }
    }
}

#[test]
#[ignore = "la usa `measure`"]
fn reference() {
    let list = std::env::var("NEXO_LISTA").expect("la pone `measure`");
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || for p in std::fs::read_to_string(list).unwrap().lines() { std::hint::black_box(all(&std::fs::read_to_string(p).unwrap())); }).unwrap().join().unwrap();
}
