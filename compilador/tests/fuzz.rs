//! Programas al azar, siempre bien tipados: el comprobador los acepta y el intérprete y el
//! ejecutable hacen lo mismo, sin optimizar y optimizado. Y programas del corpus estropeados al azar: el comprobador nunca
//! se cae, y lo que acepte se comporta igual en los dos.
//!
//! `NEXO_FUZZ=N` cambia cuántos, `NEXO_SEMILLA=N` por dónde empieza. Con `NEXO_CC` apuntando a
//! un guion que añada `-fsanitize=address,undefined` se vigila además la memoria. Con `NEXO_SOLO_INTERPRETE=1` no se construye
//! ningún ejecutable, y caben muchos más. Con `NEXO_OTRO` apuntando al compilador en Nexo, su intérprete tiene que dar lo mismo.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

#[path = "generadores/tipos.rs"]
mod tipos;
#[path = "generadores/prestamos.rs"]
mod prestamos;
use prestamos::{LENT, Lend};
use tipos::{Gen, Rng};

/// Parte un programa en trozos que se pueden barajar.
fn pieces(s: &str) -> Vec<&str> {
    let mut out = vec![]; let mut start = 0; let mut kind = 0;
    for (i, c) in s.char_indices() { let k = if c.is_alphanumeric() || c == '_' { 1 } else if c.is_whitespace() { 2 } else { 3 }; if i > start && (k != kind || k == 3) { out.push(&s[start..i]); start = i; } kind = k; }
    out.push(&s[start..]); out
}
fn spoil(r: &mut Rng, s: &str) -> String {
    let mut p: Vec<String> = pieces(s).into_iter().map(str::to_owned).collect();
    for _ in 0..1 + r.below(3) {
        let solid: Vec<_> = (0..p.len()).filter(|i| !p[*i].trim().is_empty()).collect(); if solid.is_empty() { break; }
        let (a, b) = (*r.pick(&solid), *r.pick(&solid));
        match r.below(7) {
            0 => { p.remove(a); } 1 => { let x = p[b].clone(); p.insert(a, x); } 2 => p.swap(a, b), 3 | 4 => p[a] = p[b].clone(),
            5 => p[a] = r.pick(&["edit", "move", "view", "", "1", "[]", "{", "}", "(", ")", "return", "self", "T", "0..<3", "?", "\"{", "None", "comptime", "Drop"]).to_string(),
            // Mover una línea entera de sitio: así salen los usos fuera de orden.
            _ => { let text = p.concat(); let mut l: Vec<_> = text.split_inclusive(';').map(str::to_owned).collect(); let (a, b) = (r.below(l.len()), r.below(l.len())); if r.chance(50) { l.swap(a, b); } else { let x = l[a].clone(); l.insert(b, x); } p = pieces(&l.concat()).into_iter().map(str::to_owned).collect(); }
        }
    }
    p.concat()
}

/// Salida, errores y código; `None` si no acaba a tiempo.
fn run(program: &mut Command, tmp: &Path, tag: &str) -> Option<(String, String, Option<i32>)> {
    let (o, e) = (tmp.join(format!("{tag}.out")), tmp.join(format!("{tag}.err")));
    let mut child = program.stdin(Stdio::null()).stdout(std::fs::File::create(&o).unwrap()).stderr(std::fs::File::create(&e).unwrap()).spawn().unwrap();
    let start = Instant::now();
    let code = loop {
        if let Some(s) = child.try_wait().unwrap() { break s.code(); }
        if start.elapsed() > Duration::from_secs(5) || std::fs::metadata(&o).is_ok_and(|m| m.len() > 1 << 24) { let _ = child.kill(); let _ = child.wait(); return None; }
        std::thread::sleep(Duration::from_millis(1));
    };
    let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap()).replace('\r', "");
    // Con ASan la pila del programa le parece rara y lo avisa; no es un fallo.
    let e: String = read(&e).split_inclusive('\n').filter(|l| !["WARNING: ASan is ignoring", "False positive error", "For details see"].iter().any(|w| l.contains(w))).collect();
    Some((read(&o), e, code))
}

fn both(src: &str, tmp: &Path, tag: &str, modes: &[&str]) -> Result<bool, String> {
    let file = tmp.join(format!("{tag}.n")); std::fs::write(&file, src).unwrap();
    let Some(a) = run(Command::new(NEXO).arg("run").arg(&file), tmp, tag) else { return Ok(false) };
    if a.2.is_none() || a.2 == Some(70) || a.1.contains("panicked") { return Err(format!("el intérprete se cae: {a:?}")); }
    // Cada motor tiene su pila: lo escrito antes de agotarla no tiene por qué ser lo mismo.
    if a.1.contains("se agotó la pila de llamadas") { return Ok(false); }
    if let Some(other) = std::env::var_os("NEXO_OTRO") {
        let b = run(Command::new(other).arg("ejecutar").arg(&file), tmp, tag);
        if b.as_ref() != Some(&a) && run(Command::new(NEXO).arg("run").arg(&file), tmp, tag).as_ref() == Some(&a) {
            let b = b.ok_or("el otro intérprete no acaba")?;
            return Err(format!("intérprete {:?} {:?}\notro {:?} {:?}", a.2, a.1, b.2, b.1.chars().take(3000).collect::<String>()) + if a.0 == b.0 { "" } else { "\nsalidas distintas" });
        }
    }
    // Solo con el intérprete caben muchas más semillas en el mismo rato.
    if std::env::var_os("NEXO_SOLO_INTERPRETE").is_some() { return Ok(a.2 == Some(0)); }
    let exe = tmp.join(tag).with_extension("exe");
    let (p, r) = nexo::cost::compile(&file.to_string_lossy(), src, true);
    let (p, r) = (p.map_err(|_| "ya no compila")?, r.ok_or("sin costes")?);
    for how in modes {
        let debug = *how != "optimizado";
        let o = nexo::toolchain::Options { output: exe.clone(), debug, unit: Some(2000), cache: Some("no".into()), ..Default::default() };
        let made = if debug && !tag.ends_with(['1', '3', '5', '7', '9']) {
            // El ejecutable comprueba además lo que `nexo check --costs` dice de cada instrucción.
            nexo::toolchain::build(&nexo::cgen::generate_audited(&p, &r.marks), &o)
        } else {
            // Sin optimizar, en varias partes, como un programa grande.
            nexo::toolchain::build_program(&p, &o)
        };
        if let Err(e) = made { return Err(format!("no se construye {how}: {}", e.chars().take(2000).collect::<String>())); }
        let b = run(&mut Command::new(&exe), tmp, tag).ok_or("el ejecutable no acaba")?;
        // Uno estropeado puede depender del reloj, como lo que cabe en un tiempo límite: ni el intérprete repite lo que dio.
        if a != b && run(Command::new(NEXO).arg("run").arg(&file), tmp, tag).as_ref() != Some(&a) { return Ok(false); }
        if a != b { return Err(format!("{how}: intérprete {:?} {:?}\nejecutable {:?} {:?}\nsalidas {}", a.2, a.1, b.2, b.1.chars().take(3000).collect::<String>(), if a.0 == b.0 { "iguales".into() } else { let k = a.0.lines().zip(b.0.lines()).position(|(x, y)| x != y); format!("distintas desde la línea {k:?}: {:?} / {:?}", k.and_then(|k| a.0.lines().nth(k)), k.and_then(|k| b.0.lines().nth(k))) })); }
    }
    Ok(a.2 == Some(0))
}

fn many(what: &str, count: u64, job: impl Fn(u64, &Path) -> Result<bool, String> + Sync) {
    let number = |n: &str, d| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (first, count) = (number("NEXO_SEMILLA", 1), number("NEXO_FUZZ", count));
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fuzz-{what}")); std::fs::create_dir_all(&tmp).unwrap();
    let (next, bad, good) = (AtomicU64::new(first), Mutex::new(vec![]), AtomicU64::new(0));
    std::thread::scope(|s| for _ in 0..4 { std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed); if seed >= first + count || bad.lock().unwrap().len() > 20 { return; }
        match job(seed, &tmp) { Ok(g) => { good.fetch_add(g as u64, Ordering::Relaxed); } Err(e) => bad.lock().unwrap().push(format!("{what} {seed}: {e}")) }
        for x in ["exe", "out", "err"] { let _ = std::fs::remove_file(tmp.join(format!("{seed}.{x}"))); }
    }).unwrap(); });
    let bad = bad.into_inner().unwrap();
    eprintln!("{what}: {count} programas, {} terminan bien", good.into_inner());
    assert!(bad.is_empty(), "en {}:\n{}", tmp.display(), bad.join("\n\n"));
}

#[test]
fn random_programs_agree() {
    many("generados", 60, |seed, tmp| {
        let src = Gen::program(seed);
        if let Err((files, errors)) = nexo::check::compile("p.n", &src, true) { std::fs::write(tmp.join(format!("{seed}.n")), &src).unwrap(); return Err(format!("se rechaza: {}", nexo::diag::render(&files, &errors[0]))); }
        // Se ejecuta con la forma de `nexo fmt`, que no cambia el árbol y a la segunda no cambia nada.
        let Ok(new) = nexo::fmt::format(0, &src) else { return Err("`fmt` no sabe escribirlo".into()) };
        let again = nexo::fmt::format(0, &new.text).ok().map(|n| n.text);
        if again.as_ref() != Some(&new.text) { return Err("`fmt` lo cambia dos veces".into()); }
        both(&new.text, tmp, &seed.to_string(), &["sin optimizar", "optimizado"])
    });
}

#[test]
fn spoiled_programs_are_handled() {
    let mut corpus = vec![];
    for folder in ["contrato/valido", "contrato/invalido", "tests/programas"] { for e in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)).unwrap() { let p = e.unwrap().path(); if p.extension().is_some_and(|x| x == "n") { corpus.push(p); } } }
    corpus.sort();
    let corpus: Vec<_> = corpus.iter().map(|p| std::fs::read_to_string(p).unwrap()).filter(|s| s.len() < 4000 && !s.contains("@link")).collect();
    many("estropeados", 400, |seed, tmp| {
        let mut r = Rng::new(seed); let src = if r.chance(40) { Gen::program(seed) } else { r.pick(&corpus).clone() }; let src = spoil(&mut r, &src);
        let seen = std::panic::catch_unwind(|| nexo::check::compile("p.n", &src, true).is_ok());
        match seen {
            Err(_) => { std::fs::write(tmp.join(format!("{seed}.n")), &src).unwrap(); Err("el comprobador se cae".into()) }
            Ok(false) => Ok(false),
            // Lo que toca archivos, red o la hora no se ejecuta.
            Ok(true) if ["std.fs", "std.net", "std.http", "std.time", "std.random", "std.process", "std.env"].iter().any(|m| src.contains(m)) => Ok(false),
            Ok(true) => both(&src, tmp, &seed.to_string(), &["sin optimizar"]),
        }
    });
}

// ---- Préstamos ----

/// Lo que el comprobador acepta no deja ningún préstamo suelto. Con `NEXO_CC` vigilando la memoria, además se ve.
#[test]
fn nothing_borrowed_outlives_its_owner() {
    // De cada tanda, los que se aceptan van juntos en un programa: construirlo es lo que más tarda.
    let seen = [AtomicU64::new(0), AtomicU64::new(0)];
    many("prestamos", 24, |seed, tmp| {
        let (mut all, mut calls) = (LENT.to_owned(), String::new());
        for k in seed * 60..seed * 60 + 60 {
            let case = Lend::case(k);
            let call = Lend::call(k, case.starts_with("async"));
            let one = format!("{LENT}{case}fn Main() {{\n{call}}}\n");
            seen[0].fetch_add(1, Ordering::Relaxed);
            match std::panic::catch_unwind(|| nexo::check::compile("p.n", &one, true).map(|_| ()).map_err(|e| e.1[0].clone())) {
                Err(_) => { std::fs::write(tmp.join(format!("{seed}.n")), &one).unwrap(); return Err(format!("el comprobador se cae en el caso {k}")); }
                // Solo se rechaza por lo prestado o por lo ya entregado: lo demás es un fallo de este generador, o del comprobador.
                Ok(Err(e)) => if !["NX-E1104", "NX-E1105", "NX-E1204", "NX-E1205", "NX-E1318", "NX-E0202"].contains(&e.code) { std::fs::write(tmp.join(format!("{seed}.n")), &one).unwrap(); return Err(format!("caso {k}: {} {}", e.code, e.msg)); },
                Ok(Ok(())) => { seen[1].fetch_add(1, Ordering::Relaxed); all += &case; calls += &call; }
            }
        }
        both(&format!("{all}fn Main() {{\n{calls}}}\n"), tmp, &seed.to_string(), &["sin optimizar"])
    });
    let [all, good] = seen.map(AtomicU64::into_inner);
    eprintln!("prestamos: {good} de {all} se aceptan");
    assert!(good * 12 > all, "se aceptan {good} de {all}: el generador ya no prueba nada");
}
