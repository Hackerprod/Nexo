//! El contrato de la fase F1, regla por regla: cada programa de `contrato/` se ejecuta de verdad
//! y el estado de cada fila de `CONTRATO.md` tiene que ser el medido.
//!
//! Un programa válido lleva lo que debe escribir: `//> ` en la salida, `//~ ` en la de errores y
//! `//x N` como código. Corre en el intérprete y como ejecutable. Uno inválido lleva
//! `//! CÓDIGO \`texto\``: el único error que debe dar y el trozo de código que señala. Un caso con
//! varios archivos es una carpeta, y empieza en `raiz.n`.
//!
//! `NEXO_CONTRATO=escribir cargo test --test contrato` vuelve a escribir los estados.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("contrato") }

fn cases(kind: &str) -> Vec<(String, PathBuf)> {
    let mut out: Vec<_> = std::fs::read_dir(root().join(kind)).unwrap().map(|e| e.unwrap().path())
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), if p.is_dir() { p.join("raiz.n") } else { p })).collect();
    out.sort();
    out
}

fn marked(src: &str, mark: &str) -> String {
    src.lines().filter_map(|l| l.strip_prefix(mark)).map(|l| format!("{}\n", l.strip_prefix(' ').unwrap_or(l))).collect()
}

fn run(program: &mut Command, folder: &Path) -> (String, String, Option<i32>) {
    let o = program.current_dir(folder).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (text(&o.stdout), text(&o.stderr), o.status.code())
}

/// Lo que no puede pasar igual en macOS: allí ningún nombre de archivo deja de ser UTF-8. El programa se ejecuta, y tiene que decirlo así.
const MAC: (&str, &str, &str, i32) = ("d10_rutas_del_sistema", "es texto: false true\n", "error: la ruta no es válida: ruta-de-prueba/x\u{fffd}\u{fffd}\u{fffd}.t (-9206)\n", 1);

fn valid(name: &str, path: &Path, tmp: &Path) -> Result<(), String> {
    let src = std::fs::read_to_string(path).unwrap();
    let code = src.lines().find_map(|l| l.strip_prefix("//x ")).map_or(0, |n| n.trim().parse().unwrap());
    let mut want = (marked(&src, "//>"), marked(&src, "//~"), Some(code));
    let (folder, file) = (path.parent().unwrap(), path.file_name().unwrap());
    let mac = cfg!(target_os = "macos") && name == MAC.0;
    if mac { want = (MAC.1.into(), MAC.2.into(), Some(MAC.3)); }
    let run = |c: &mut Command, folder: &Path| { let r = run(c, folder); if mac { let _ = std::fs::remove_dir_all(folder.join("ruta-de-prueba")); } r };
    let got = run(Command::new(NEXO).arg("run").arg(file), folder);
    if got != want { return Err(format!("intérprete: {got:?}\nse esperaba: {want:?}")); }
    let exe = tmp.join(name).with_extension("exe");
    let built = run(Command::new(NEXO).arg("build").arg(file).arg("-o").arg(&exe), folder);
    if built.2 != Some(0) { return Err(format!("no se construye: {}", built.1.chars().take(1500).collect::<String>())); }
    let got = run(&mut Command::new(&exe), folder);
    if got != want { return Err(format!("ejecutable: {got:?}\nse esperaba: {want:?}")); }
    // Uno de cada doce, además, como un programa grande: sin optimizar y en muchos `.c`. `NEXO_CONTRATO_PARTES=1`, todos.
    let every = std::env::var("NEXO_CONTRATO_PARTES").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
    if name.bytes().map(usize::from).sum::<usize>() % every != 0 { return Ok(()); }
    let built = run(Command::new(NEXO).env("NEXO_UNIT", "800").env("NEXO_CACHE", "no").args(["build", "--debug"]).arg(file).arg("-o").arg(&exe), folder);
    if built.2 != Some(0) { return Err(format!("no se construye por partes: {}", built.1.chars().take(1500).collect::<String>())); }
    let got = run(&mut Command::new(&exe), folder);
    if got != want { return Err(format!("por partes: {got:?}\nse esperaba: {want:?}")); }
    Ok(())
}

fn invalid(path: &Path) -> Result<(), String> {
    let src = std::fs::read_to_string(path).unwrap();
    let mark = marked(&src, "//!");
    let (code, place) = mark.trim_end().split_once(' ').expect("falta `//! CÓDIGO `texto``");
    let place = place.trim_matches('`');
    let folder = path.parent().unwrap();
    std::env::set_current_dir(root()).unwrap();
    match nexo::check::compile(&path.to_string_lossy(), &src, true) {
        Ok(_) => Err("se acepta".into()),
        Err((files, errors)) => {
            let shown: Vec<_> = errors.iter().map(|e| (e.code, files[e.file as usize].1[e.start as usize..e.end as usize].to_owned(), e.msg.clone())).collect();
            let _ = folder;
            if let [(c, p, _)] = shown.as_slice() && *c == code && p == place { Ok(()) } else { Err(format!("se esperaba {code} en `{place}` y hay {shown:?}")) }
        }
    }
}

#[test]
fn table_tells_the_truth() {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("contrato");
    std::fs::create_dir_all(&tmp).unwrap();
    let mut all: Vec<(bool, String, PathBuf)> = cases("valido").into_iter().map(|(n, p)| (true, n, p)).collect();
    all.extend(cases("invalido").into_iter().map(|(n, p)| (false, n, p)));
    let (next, results) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| for _ in 0..4 {
        std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, || while let Some((good, name, path)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let r = if *good { valid(name, path, &tmp) } else { invalid(path) };
            assert!(results.lock().unwrap().insert(name.clone(), r).is_none(), "dos casos se llaman {name}");
        }).unwrap();
    });
    let results = results.into_inner().unwrap();

    let table = root().with_file_name("CONTRATO.md");
    let text = std::fs::read_to_string(&table).unwrap().replace('\r', "");
    let (mut seen, mut wrong, mut out) = (BTreeSet::new(), vec![], String::new());
    let mut rows = [0; 3];
    for line in text.lines() {
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        let states = ["CUMPLE", "PARCIAL", "FALTA"];
        if cells.len() == 6 && states.iter().any(|s| cells[3].starts_with(s)) {
            let names: Vec<_> = cells[4].split(' ').map(|n| n.trim_matches('`')).filter(|n| !n.is_empty()).collect();
            assert!(!names.is_empty(), "fila sin programas: {line}");
            for n in &names {
                assert!(results.contains_key(*n), "CONTRATO.md nombra {n}, que no existe");
                assert!(seen.insert(n.to_string()), "{n} está en dos filas");
            }
            let bad: Vec<_> = names.iter().filter(|n| results[**n].is_err()).collect();
            let k = if bad.is_empty() { 0 } else if bad.len() < names.len() { 1 } else { 2 };
            rows[k] += 1;
            let state = if k == 1 { format!("PARCIAL {}/{}", names.len() - bad.len(), names.len()) } else { states[k].to_owned() };
            if state != cells[3] {
                let why: String = bad.iter().map(|n| format!("\n    {n}: {}", results[**n].as_ref().unwrap_err())).collect();
                wrong.push(format!("«{}»: la tabla dice {} y es {state}{why}", cells[2], cells[3]));
            }
            out += &format!("| {} | {} | {state} | {} |\n", cells[1], cells[2], cells[4]);
        } else { out += line; out.push('\n'); }
    }
    let loose: Vec<_> = results.keys().filter(|n| !seen.contains(*n)).collect();
    assert!(loose.is_empty(), "programas que no están en CONTRATO.md: {loose:?}");
    let good = results.values().filter(|r| r.is_ok()).count();
    eprintln!("reglas: {} cumplen, {} a medias, {} faltan; programas: {good} de {}", rows[0], rows[1], rows[2], results.len());
    if std::env::var("NEXO_CONTRATO").is_ok_and(|v| v == "escribir") { std::fs::write(&table, out).unwrap(); return; }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
