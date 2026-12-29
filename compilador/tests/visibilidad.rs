//! Quién ve cada cosa: privado, `pub(package)` y `pub`. Los casos están en `visibilidad/casos.txt`, y `tests/autoalojamiento.rs` pasa los
//! mismos al compilador escrito en Nexo.
use std::path::Path;
use std::process::Command;

#[path = "visibilidad/casos.rs"]
mod casos;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

#[test]
fn every_case_ends_as_it_says() {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("visibilidad");
    let mut wrong = vec![];
    for c in casos::write(&tmp, NEXO) {
        let run = |exe: &Path, args: &[&str]| {
            let o = Command::new(exe).args(args).current_dir(&c.folder).output().unwrap();
            (o.status.code(), String::from_utf8_lossy(&o.stdout).replace('\r', ""), String::from_utf8_lossy(&o.stderr).into_owned())
        };
        if let Some(said) = c.want.strip_prefix("bien ") {
            let want = (Some(0), format!("{said}\n"), String::new());
            let ran = run(Path::new(NEXO), &["run", "raiz.n"]);
            let built = run(Path::new(NEXO), &["build", "raiz.n", "-o", "x.exe"]);
            let native = if built.0 == Some(0) { run(&c.folder.join("x.exe"), &[]) } else { built };
            if ran != want || native != want { wrong.push(format!("{}: {:.500?}\n{:.500?}", c.name, format!("{ran:?}"), format!("{native:?}"))); }
            continue;
        }
        let (code, rest) = c.want.split_once(" `").unwrap();
        let (place, text) = rest.split_once('`').unwrap();
        let text = text.trim();
        let path = c.folder.join("raiz.n");
        let shown = match nexo::check::compile(&path.to_string_lossy(), &std::fs::read_to_string(&path).unwrap(), true) {
            Ok(_) => vec![],
            Err((files, errors)) => errors.iter().map(|e| (e.code, files[e.file as usize].1[e.start as usize..e.end as usize].to_owned(), e.msg.clone())).collect(),
        };
        // Cuando el mensaje empieza por lo señalado, no se repite en lo esperado.
        let good = matches!(&shown[..], [(k, p, m)] if *k == code && p == place && (m.contains(text) || m.contains(&format!("`{place}` {text}"))));
        if !good { wrong.push(format!("{}: se esperaba {}\n  y hay {shown:?}", c.name, c.want)); }
    }
    assert!(wrong.is_empty(), "{} casos:\n{}", wrong.len(), wrong.join("\n"));
}

fn folder(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("visibilidad-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (n, t) in files { std::fs::write(dir.join(n), t).unwrap(); }
    dir
}
fn nexo(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(NEXO).args(args).current_dir(dir).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (o.status.code(), text(&o.stdout), text(&o.stderr))
}

#[test]
fn it_is_written_one_way() {
    let dir = folder("formato", &[("a.n", "pub ( package )struct Dato{pub( package) X:I64;y:I64;}\npub(package)   mod b;\npub (package) use package.b.F as G;\nextend Dato{ pub(package)fn Suma(self:view)->I64{return self.X+self.y;} }\nfn Main(){}\n"),
        ("b.n", "pub(package) fn F() {}\n")]);
    assert_eq!(nexo(&dir, &["fmt", "a.n"]).0, Some(0));
    let text = std::fs::read_to_string(dir.join("a.n")).unwrap();
    for x in ["pub(package) struct Dato {\n", "    pub(package) X: I64;\n", "pub(package) mod b;\n", "pub(package) use package.b.F as G;\n", "    pub(package) fn Suma(self: view) -> I64 {\n"] { assert!(text.contains(x), "{x}\n{text}"); }
    assert_eq!(nexo(&dir, &["fmt", "--check", "a.n"]).0, Some(0));
    // No tiene que decir qué promete, así que no se le añade nada.
    assert_eq!(nexo(&dir, &["fmt", "--add-contracts", "a.n"]).0, Some(0));
    assert_eq!(std::fs::read_to_string(dir.join("a.n")).unwrap(), text);
}

#[test]
fn the_documentation_only_shows_it_when_asked() {
    let dir = folder("doc", &[("a.n", "mod b;\n// La de todos.\npub fn Una() with no_io {}\n// La de casa.\npub(package) fn Dos() {}\npub struct Dato { pub X: I64; pub(package) y: I64; }\npub(package) use package.b.F as G;\nfn Main() {}\n"), ("b.n", "pub fn F() with no_io {}\n")]);
    let (_, out, _) = nexo(&dir, &["doc", "a.n"]);
    assert!(out.contains("pub fn Una()") && out.contains("pub X: I64") && out.contains("(lo demás es privado)"), "{out}");
    for x in ["Dos", "package", "use", "  y"] { assert!(!out.contains(x), "{x}\n{out}"); }
    let (_, plain, _) = nexo(&dir, &["doc", "a.n", "--json"]);
    assert!(!plain.contains("visibility") && !plain.contains("Dos"), "{plain}");
    let (_, out, _) = nexo(&dir, &["doc", "a.n", "--all"]);
    for x in ["pub(package) fn Dos()", "La de casa.", "pub(package) y: I64", "pub(package) use package.b.F as G"] { assert!(out.contains(x), "{x}\n{out}"); }
    let (_, out, _) = nexo(&dir, &["doc", "a.n", "--all", "--json"]);
    assert_eq!(out.matches("\"visibility\":\"package\"").count(), 3, "{out}");
}

#[test]
fn changing_who_sees_it_asks_to_restart() {
    let files = |t: &str| vec![("p.n".to_owned(), t.to_owned())];
    let why = |a: &str, b: &str| nexo::hot::refusals(&files(a), &files(b)).into_iter().map(|r| r.name).collect::<Vec<_>>();
    let (one, two) = ("pub(package) fn F() -> I64 { return 1; }\npub(package) struct D { x: I64; }\nfn Main() {}\n", "pub(package) fn F() -> I64 { return 2; }\npub(package) struct D { x: I64; }\nfn Main() {}\n");
    assert!(why(one, two).is_empty(), "{:?}", why(one, two));
    assert_eq!(why(one, &one.replace("pub(package) fn", "fn")), ["F"]);
    assert_eq!(why(one, &one.replace("pub(package) fn", "pub fn")), ["F"]);
    assert_eq!(why(one, &one.replace("pub(package) struct", "struct")), ["D"]);
}
