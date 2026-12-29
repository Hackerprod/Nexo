//! `nexo check --costs` dice la verdad. Cada programa del repositorio se compila de una forma que
//! cuenta sus reservas y, instrucción por instrucción, comprueba lo que el análisis dijo: donde no
//! se reserva, donde se reserva siempre y cuántas veces como mucho.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

mod ayuda;

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }

fn sources() -> &'static [PathBuf] {
    static ALL: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    ALL.get_or_init(find)
}
fn find() -> Vec<PathBuf> {
    let old = ayuda::migrated(&root().join("../corpus/objetivo"), "corpus-costes");
    let mut found: Vec<_> = ["../corpus/pass", "ejemplos", "tests/programas", "tests/biblioteca", "contrato/valido"].iter().map(|d| root().join(d)).chain([old])
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|dir| dir.flatten().map(|e| e.path()))
        .map(|p| if p.is_dir() { p.join("main.n") } else { p })
        .filter(|p| p.extension().is_some_and(|e| e == "n"))
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("fn Main") && !s.contains("http.Serve(") && !s.contains("@link"))).collect();
    found.sort();
    found
}

/// `None` si no compila.
fn audit(source: &Path, tmp: &Path, name: &str) -> Option<Result<(), String>> {
    let text = std::fs::read_to_string(source).unwrap();
    let (p, r) = nexo::cost::compile(&source.to_string_lossy(), &text, true);
    let (p, r) = (p.ok()?, r?);
    let exe = tmp.join(format!("{name}.exe"));
    let o = nexo::toolchain::Options { output: exe.clone(), debug: true, ..Default::default() };
    if let Err(e) = nexo::toolchain::build(&nexo::cgen::generate_audited(&p, &r.marks), &o) { return Some(Err(e.chars().take(2000).collect())); }
    let place = tmp.join(name);
    let _ = std::fs::remove_dir_all(&place);
    std::fs::create_dir_all(&place).unwrap();
    for f in std::fs::read_dir(source.with_file_name("datos")).into_iter().flatten().flatten() { std::fs::copy(f.path(), place.join(f.file_name())).unwrap(); }
    let args = std::fs::read_to_string(source.with_extension("args")).unwrap_or_default();
    let mut c = Command::new(&exe);
    c.args(args.lines().map(|a| a.replace("{dir}", &source.parent().unwrap().to_string_lossy())));
    let mocks = source.with_extension("env.json");
    if mocks.exists() { c.env("NEXO_MOCK_ENV", mocks); }
    let mut child = c.current_dir(&place).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(&std::fs::read(source.with_extension("in")).unwrap_or_default());
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    Some(if out.status.code() == Some(99) || out.status.code().is_none() { Err(said.lines().last().unwrap_or_default().to_owned()) } else { Ok(()) })
}

#[test]
fn every_claim_holds_when_running() {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("costes");
    std::fs::create_dir_all(&tmp).unwrap();
    let all = sources();
    let (next, wrong, done) = (AtomicUsize::new(0), Mutex::new(vec![]), AtomicUsize::new(0));
    std::thread::scope(|s| for _ in 0..4 {
        std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, || loop {
            let k = next.fetch_add(1, Ordering::Relaxed);
            let Some(p) = all.get(k) else { return };
            match audit(p, &tmp, &format!("p{k}")) { None => {} Some(Ok(())) => { done.fetch_add(1, Ordering::Relaxed); } Some(Err(e)) => wrong.lock().unwrap().push(format!("{}: {e}", p.display())) }
        }).unwrap();
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    eprintln!("{} programas cumplen lo que se dijo de ellos, {} no", done.load(Ordering::Relaxed), wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(done.load(Ordering::Relaxed) > 100);
}

/// Si se dice que una función no reserva, tampoco con ninguno de los tipos con que se usa, y puede prometer `no_alloc` (issue 73).
#[test]
fn no_summary_contradicts_itself() { std::thread::Builder::new().stack_size(1 << 28).spawn(summaries).unwrap().join().unwrap(); }
fn summaries() {
    let (mut generic, mut wrong) = (0, vec![]);
    for source in sources() {
        let text = std::fs::read_to_string(source).unwrap();
        let Some(r) = nexo::cost::compile(&source.to_string_lossy(), &text, true).1 else { continue };
        for c in &r.costs {
            let never = !c.points.iter().any(|p| !p.cause.kind.starts_with("region_"));
            generic += !c.uses.is_empty() as usize;
            if never != c.keeps.iter().any(|k| *k == "no_alloc" || *k == "no_heap_alloc") || never && c.uses.iter().any(|u| u.1) { wrong.push(format!("{}: {}", source.display(), c.name)); }
        }
    }
    assert!(wrong.is_empty() && generic > 100, "{generic} genéricas\n{}", wrong.join("\n"));
}

fn nexo(folder: &Path, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(folder).args(args).output().unwrap();
    String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr).replace('\r', "")
}

/// Lo que se enseña, tal cual. `NEXO_COSTES=escribir` lo pone al día; luego se lee.
#[test]
fn report_reads_as_expected() {
    let folder = root().join("tests/costes");
    for (file, args) in [("resumen.txt", vec!["check", "resumen.n", "--costs"]), ("resumen.json", vec!["check", "resumen.n", "--costs", "--json"]), ("promesa.txt", vec!["check", "promesa.n", "--costs"])] {
        let seen = nexo(&folder, &args);
        let path = folder.join(file);
        if std::env::var("NEXO_COSTES").is_ok_and(|v| v == "escribir") { std::fs::write(&path, &seen).unwrap(); continue; }
        assert_eq!(seen, std::fs::read_to_string(&path).unwrap().replace('\r', ""), "{file}");
    }
}

/// El JSON es JSON, lleva los errores de siempre y dice lo mismo que `nexo check --json`.
#[test]
fn json_is_well_formed() {
    let folder = root().join("tests/costes");
    let plain = nexo(&folder, &["check", "promesa.n", "--json"]);
    let with = nexo(&folder, &["check", "promesa.n", "--costs", "--json"]);
    assert!(with.starts_with(&format!("{{\"errors\":{},\"functions\":[{{", plain.trim_end())), "{with}");
    // Lo lee la propia biblioteca de Nexo.
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("costes-json");
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("c.json"), nexo(&folder, &["check", "resumen.n", "--costs", "--json"])).unwrap();
    std::fs::write(tmp.join("l.n"), "use std.fs;\nuse std.json;\nfn Main() { Print(json.Parse(fs.ReadText(\"c.json\").Or(\"\")).IsOk()); }\n").unwrap();
    assert_eq!(nexo(&tmp, &["run", "l.n"]), "true\n");
}

/// Lo que enseña la guía es lo que sale.
#[test]
fn guide_shows_the_real_report() {
    let guide = include_str!("../GUIA.md").replace('\r', "");
    let (before, after) = guide.split_once("$ nexo check media.n --costs\n").expect("la guía no enseña --costs");
    let shown = after.split_once("\n```").unwrap().0;
    let program = before.rsplit_once("```nexo\n").unwrap().1.split_once("```").unwrap().0;
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("costes-guia");
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("media.n"), program).unwrap();
    assert_eq!(nexo(&tmp, &["check", "media.n", "--costs"]).trim_end(), shown);
}

/// Una tabla de números no reserva, así que `no_alloc` no dice si se construye otra vez: se mira en el C.
#[test]
fn a_table_is_not_built_to_look_at_it() {
    let c = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tabla_junto_a_otra.c");
    let r = Command::new(env!("CARGO_BIN_EXE_nexo")).args(["build", "--no-hot", "--emit-c"]).arg(root().join("tests/programas/tabla_junto_a_otra.n")).arg("-o").arg(&c).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let text = std::fs::read_to_string(&c).unwrap();
    let body = text.split("_Suma(").filter_map(|x| x.split_once("){")).find(|x| !x.0.contains(';')).unwrap().1.split("\n}").next().unwrap();
    assert!(body.contains("while") || body.contains("goto"), "{body}");
    assert!(!body.contains("_mitades("), "{body}");
}
/// Un valor grande va derecho al campo que llena: lo que se ve en el C es la copia que hace falta y ninguna más.
#[test]
fn a_big_value_goes_straight_to_its_field() {
    let c = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pareja_de_tablas.c");
    let r = Command::new(env!("CARGO_BIN_EXE_nexo")).args(["build", "--no-hot", "--emit-c"]).arg(root().join("tests/programas/pareja_de_tablas.n")).arg("-o").arg(&c).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let text = std::fs::read_to_string(&c).unwrap();
    let body = text.split("_Vacia(void){").nth(1).unwrap().split("\n}").next().unwrap();
    assert!(body.contains(".f0=l0;") && body.contains(".f1=l0;") && !body.contains("l1=l0"), "{body}");
}

/// Una letra se lee sin mirar otra vez si cabe cuando la comparación con la longitud ya lo ha dicho (issue 41).
#[test]
fn a_letter_already_looked_at_is_read_directly() {
    let c = Path::new(env!("CARGO_TARGET_TMPDIR")).join("letra_ya_mirada.c");
    let r = Command::new(env!("CARGO_BIN_EXE_nexo")).args(["build", "--no-hot", "--emit-c"]).arg(root().join("tests/programas/letra_ya_mirada.n")).arg("-o").arg(&c).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let text = std::fs::read_to_string(&c).unwrap();
    // Cuántas lecturas van derechas y cuántas miran.
    for (name, direct, looked) in LETTERS {
        let body = text.split(&format!("_{name}(nx_str")).find(|x| x.split(['{', ';']).next().is_some_and(|h| h.len() < 60) && x.find('{') < x.find(';')).unwrap_or_else(|| panic!("{name}")).split("\n}").next().unwrap();
        assert_eq!((body.matches("(unsigned char)t").count(), body.matches("ByteAt(").count() + body.matches("nx_text_byte_at(").count()), (direct, looked), "{name}: {body}");
    }
}
const LETTERS: [(&str, usize, usize); 9] = [("Primera", 1, 0), ("Repetidas", 2, 0), ("Hasta", 1, 0), ("Pares", 2, 0), ("Otro", 2, 0), ("Siguiente", 0, 1), ("Movida", 0, 1), ("Come", 0, 1), ("Debajo", 0, 2)];
