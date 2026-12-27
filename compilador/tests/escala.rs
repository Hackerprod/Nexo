//! Compilación a escala (T26) y caché de lo ya compilado (T09).
//!
//! En la batería va lo que se puede comprobar deprisa: un programa variado de unos miles de líneas da lo mismo
//! interpretado, por partes y optimizado; cada clase de cambio llega al ejecutable; lo desmesurado se resuelve
//! o se rechaza pronto. La medida es aparte, con
//!
//!     cargo test --release --test escala -- --ignored --nocapture
//!
//! Tarda un par de minutos. `NEXO_MEDIDA=completa` hace lo que pide el plan: cien cambios de cada clase y diez
//! compilaciones limpias. Lo medido está en `medidas/escala.md`.
#[path = "escala/corpus.rs"]
mod corpus;
use corpus::{Corpus, Rng};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

/// Un proyecto en su carpeta, con su propia caché.
struct Project { dir: PathBuf, main: &'static str, unit: Option<usize>, nexo: PathBuf }

impl Project {
    fn new(name: &str) -> Project {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("escala").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project { dir, main: "main.n", unit: None, nexo: NEXO.into() }
    }
    fn write(&self, file: &str, text: &str) {
        let path = self.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    /// Cambia un sitio de un archivo y devuelve cómo estaba.
    fn edit(&self, file: &str, old: &str, new: &str) -> String {
        let before = std::fs::read_to_string(self.dir.join(file)).unwrap();
        assert!(before.contains(old), "{file} no lleva {old}");
        self.write(file, &before.replacen(old, new, 1));
        before
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(&self.nexo);
        c.current_dir(&self.dir).env("NEXO_CACHE", self.dir.join("cache")).args(args);
        if let Some(n) = self.unit { c.env("NEXO_UNIT", n.to_string()); }
        c
    }
    /// Código de salida y todo lo que escribe.
    fn nexo(&self, args: &[&str]) -> (Option<i32>, String) { said(&mut self.command(args)) }
    fn exe(&self) -> PathBuf { self.dir.join("programa.exe") }
    fn build(&self, more: &[&str]) {
        let (code, text) = self.nexo(&[&["build", self.main, "-o", "programa.exe"], more].concat());
        assert_eq!(code, Some(0), "{more:?}: {text}");
    }
    fn result(&self) -> (Option<i32>, String) { said(Command::new(self.exe()).current_dir(&self.dir)) }
    /// Los objetos guardados.
    /// Lo ya compilado. Al lado está `vivo`, de la recarga.
    fn cached(&self) -> Vec<PathBuf> { std::fs::read_dir(self.dir.join("cache")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default() }
}

fn said(c: &mut Command) -> (Option<i32>, String) {
    let o = c.output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).replace('\r', ""))
}

#[test]
fn a_varied_program_gives_the_same_in_every_way() {
    let corpus = Corpus::new(3000);
    let mut p = Project::new("variado");
    corpus.write(&p.dir);
    let expected = p.nexo(&["run", "main.n"]);
    assert_eq!(expected.0, Some(0), "{}", expected.1);
    p.unit = Some(40_000);
    p.build(&["--debug"]);
    assert_eq!(p.result(), expected, "por partes");
    assert!(p.cached().len() > 4, "son {} partes", p.cached().len());
    p.build(&[]);
    assert_eq!(p.result(), expected, "optimizado");
}

const MAIN: &str = r#"mod formas;
mod cuentas;
use geometria;
use std.json;

fn Main() {
    let c = formas.Caja(alto: 2, ancho: 3);
    Print("{c} {json.Encode(c).Or("")} {c < formas.Caja(3, 1)}");
    Print(formas.Doble(c));
    Print(cuentas.Total([1, 2, 3]));
    Print(cuentas.Repetido(c, 2));
    Print(cuentas.Avisar(4));
    Print(geometria.Area(2, 3));
}
"#;
const SHAPES: &str = r#"pub trait Medible {
    fn Medida(self: view) -> I64;
    fn Extra(self: view) -> I64 {
        return self.Medida() + 1;
    }
}

@derive(Format, PartialEq, Order, JsonEncode)
pub struct Caja {
    pub alto: I64;
    pub ancho: I64;
}

impl Medible for Caja {
    fn Medida(self: view) -> I64 {
        return I64(self.alto) * 10 + self.ancho;
    }
}

pub fn Doble<T: Medible>(x: view T) -> I64 with unrestricted {
    return x.Extra() * 2;
}
"#;
const SUMS: &str = r#"use super.formas.Medible;

const Tope: I64 = comptime 100;

fn Paso(n: view I64, salto: view I64 = 5) -> I64 {
    return n + salto;
}

pub fn Total(xs: view List<I64>) -> I64 with unrestricted {
    var t = 0;
    for x in xs {
        t += Paso(x);
    }
    return t % Tope;
}

pub fn Repetido<T: Medible>(x: view T, n: view I64) -> I64 with unrestricted {
    return x.Medida() * n;
}

pub fn Avisar(n: view I64) -> I64 with unrestricted {
    return n + 1;
}
"#;

/// Cada cambio, y si cambia lo que escribe el programa.
const CHANGES: &[(&str, &str, &str, &str, bool)] = &[
    ("el cuerpo de una función", "cuentas.n", "n + salto", "n - salto", true),
    ("una línea más arriba", "cuentas.n", "const Tope", "\n\nconst Tope", false),
    ("una constante", "cuentas.n", "comptime 100", "comptime 7", true),
    ("un valor por defecto", "cuentas.n", "salto: view I64 = 5", "salto: view I64 = 6", true),
    ("un tipo público", "cuentas.n", "pub fn Avisar(n: view I64) -> I64 with unrestricted {\n    return n + 1;", "pub fn Avisar(n: view I64) -> F64 with unrestricted {\n    return F64(n);", true),
    ("un efecto", "cuentas.n", "pub fn Avisar(n: view I64) -> I64 with unrestricted {\n", "pub fn Avisar(n: view I64) -> I64 with unrestricted {\n    Print(\"aviso\");\n", true),
    ("una promesa", "cuentas.n", "pub fn Avisar(n: view I64) -> I64 with unrestricted {", "pub fn Avisar(n: view I64) -> I64 with no_io {", false),
    ("un genérico", "cuentas.n", "x.Medida() * n", "x.Medida() * n * n", true),
    ("lo que da hecho un trait", "formas.n", "self.Medida() + 1", "self.Medida() + 2", true),
    ("un tipo que deja de usar lo que da hecho su trait", "formas.n", "I64(self.alto) * 10 + self.ancho;\n    }\n", "I64(self.alto) * 10 + self.ancho;\n    }\n    fn Extra(self: view) -> I64 {\n        return 7;\n    }\n", true),
    ("el nombre de un campo", "formas.n", "    pub ancho: I64;", "    pub largo: I64;", false),
    ("el orden de los campos", "formas.n", "    pub alto: I64;\n    pub ancho: I64;", "    pub ancho: I64;\n    pub alto: I64;", true),
    ("un campo de otro tamaño", "formas.n", "pub alto: I64;", "pub alto: I8;", false),
    ("lo que se deriva", "formas.n", "Order, JsonEncode)", "Order, JsonEncode, Hash)", false),
    ("un paquete del que depende", "../geometria/geometria.n", "a * b", "a * b + 1", true),
];

/// T09. Tras cada cambio, lo construido con la caché hace lo mismo que el intérprete, que no la usa; compilar otra vez
/// o volver atrás no compila nada.
#[test]
fn the_cache_is_never_out_of_date() {
    let mut p = Project::new("cache/tienda");
    p.unit = Some(1);
    let package = |name: &str, root: &str, deps: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nroot = \"{root}\"\n\n[dependencies]\n{deps}");
    p.write("nexo.toml", &package("tienda", "main.n", "geometria = { path = \"../geometria\" }\n"));
    p.write("../geometria/nexo.toml", &package("geometria", "geometria.n", ""));
    p.write("../geometria/geometria.n", "pub fn Area(a: view I64, b: view I64) -> I64 with unrestricted {\n    return a * b;\n}\n");
    for (file, text) in [("main.n", MAIN), ("formas.n", SHAPES), ("cuentas.n", SUMS)] { p.write(file, text); }
    p.build(&["--debug"]);
    let first = p.result();
    assert_eq!(first, p.nexo(&["run", "main.n"]));
    assert_eq!(first.0, Some(0));
    let whole = p.cached().len();
    assert!(whole >= 4, "solo hay {whole} partes");
    for (what, file, old, new, seen) in CHANGES {
        // Lo que nombra el campo cambia con él.
        let before = [p.edit(file, old, new), if new.contains("largo") { p.edit("formas.n", "self.ancho", "self.largo"); p.edit("main.n", "ancho: 3", "largo: 3") } else { MAIN.into() }];
        let kept = p.cached().len();
        p.build(&["--debug"]);
        let now = p.result();
        assert_eq!(now, p.nexo(&["run", "main.n"]), "{what}");
        if *seen { assert_ne!(now, first, "{what}"); }
        let made = p.cached().len();
        p.build(&["--debug"]);
        assert_eq!(p.cached().len(), made, "{what}: compilar lo mismo guarda más objetos");
        if *what == "el cuerpo de una función" { assert!(made - kept < whole, "{what}: se han vuelto a compilar {} partes de {whole}", made - kept); }
        p.write(file, &before[0]);
        p.write("main.n", &before[1]);
        p.build(&["--debug"]);
        assert_eq!((p.result(), p.cached().len()), (first.clone(), made), "{what}: al deshacerlo");
    }
    // Un objeto roto no estropea nada: se hace otra vez.
    for o in p.cached() { std::fs::write(o, "roto").unwrap(); }
    p.build(&["--debug"]);
    assert_eq!(p.result(), first);
}

/// Con otras opciones para el compilador de C, lo guardado no vale.
#[test]
fn other_options_make_other_objects() {
    let p = Project::new("opciones");
    let program = nexo::check::compile("a.n", "fn F(n: view I64) -> I64 {\n    return n + 1;\n}\nfn Main() {\n    Print(F(2));\n}\n", true).unwrap_or_else(|_| panic!("no compila"));
    let build = |extra: &[&str]| {
        let o = nexo::toolchain::Options { output: p.exe(), debug: true, unit: Some(1), cache: Some(p.dir.join("cache")), extra: extra.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        nexo::toolchain::build_program(&program, &o).unwrap();
        assert_eq!(p.result(), (Some(0), "3\n".into()));
        p.cached().len()
    };
    let one = build(&[]);
    assert_eq!(build(&[]), one);
    assert_eq!(build(&["-DOTRA"]), one * 2);
    assert_eq!(build(&[]), one * 2);
}

/// Escribir el C de un programa grande cuesta menos que comprobarlo. De la 0.8 a la 0.9 creció con el cuadrado de lo que hay, y con 100.000
/// líneas pasó de medio segundo a siete sin que nada fallara.
#[test]
fn writing_a_large_program_costs_less_than_checking_it() {
    let p = Project::new("escribir");
    Corpus::new(100_000).write(&p.dir);
    let main = p.dir.join("main.n");
    let start = Instant::now();
    let program = nexo::check::compile(main.to_str().unwrap(), &std::fs::read_to_string(&main).unwrap(), true).unwrap_or_else(|_| panic!("no compila"));
    let checked = start.elapsed();
    let start = Instant::now();
    assert!(nexo::cgen::units::units(&program, 1 << 20, Some("x")).unwrap().len() > 2);
    let written = start.elapsed();
    let _ = std::fs::remove_dir_all(&p.dir);
    assert!(written < checked * 3 / 2, "comprobarlo tarda {checked:?} y escribirlo {written:?}");
}

/// Lo desmesurado: cuánto puede tardar como mucho en comprobarse, y lo que dice si se rechaza. Los límites son muy
/// holgados: están para lo que crece sin medida, que antes de tenerlos no acababa.
#[test]
fn outsized_programs_have_limits() {
    let each = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    let calls = |n: usize| each(n, &|i| format!("    t += F{i}(t % 7);\n"));
    let grows = |body: &str| format!("struct P<T> {{\n    a: T;\n    b: T;\n}}\nstruct U<T> {{\n    a: T;\n}}\nfn F<T: Copy>(x: view T, n: view I64) -> I64 {{\n    if n == 0 {{\n        return 0;\n    }}\n    return {body};\n}}\nfn Main() {{\n    Print(F(1, 3));\n}}\n");
    let programs: Vec<(&str, String, Option<&str>)> = vec![
        ("una lista de 40.000 números", format!("fn Main() {{\n    let xs = [{}];\n    Print(xs.Len());\n}}\n", each(40_000, &|i| format!("{}, ", i * 7 % 1000)).trim_end_matches(", ")), None),
        ("4.000 funciones", each(4000, &|i| format!("fn F{i}(x: view I64) -> I64 {{\n    return x + {i};\n}}\n")) + "fn Main() {\n    var t = 0;\n" + &calls(4000) + "    Print(t);\n}\n", None),
        ("2.000 tipos con su trait", "trait M {\n    fn V(self: view) -> I64;\n}\n".to_owned() + &each(2000, &|i| format!("struct S{i} {{\n    a: I64;\n}}\nimpl M for S{i} {{\n    fn V(self: view) -> I64 {{\n        return self.a + {i};\n    }}\n}}\n")) + "fn G<T: M>(x: view T) -> I64 {\n    return x.V();\n}\nfn Main() {\n    var t = 0;\n" + &each(2000, &|i| format!("    t += G(S{i}({i}));\n")) + "    Print(t);\n}\n", None),
        ("un `match` de 1.000 variantes derivadas", format!("@derive(Format, PartialEq, Order, Hash)\nenum E {{\n{}\n}}\nfn N(e: view E) -> I64 {{\n    return match e {{\n{}\n    }};\n}}\nfn Main() {{\n    Print(N(E.V3(4)));\n}}\n", each(1000, &|i| format!("    V{i}(I64),\n")).trim_end_matches(",\n"), each(1000, &|i| format!("        E.V{i}(x) => {{\n            value: x + {i};\n        }},\n")).trim_end_matches(",\n")), None),
        ("un genérico que se pide siempre más grande", grows("F(U(x), n - 1)"), Some("")),
        ("un tipo que se dobla cada vez", grows("F(P(x, x), n - 1)"), Some("demasiado grande")),
        ("un genérico que se abre en dos cada vez", grows("F(U(x), n - 1) + F([Len([n])], n - 1) + F(Some(x), n - 1)"), Some("")),
        ("una cadena de structs que se doblan", "struct S0 {\n    a: I64;\n}\n".to_owned() + &each(60, &|i| format!("struct S{} {{\n    a: S{i};\n    b: S{i};\n}}\n", i + 1)) + "fn F(x: view S60) {\n}\nfn Main() {\n    Print(1);\n}\n", Some("es demasiado grande")),
    ];
    let p = Project::new("limites");
    for (what, text, error) in programs {
        p.write("main.n", &text);
        let start = Instant::now();
        let (code, said) = p.nexo(&["check", "main.n"]);
        let time = start.elapsed();
        eprintln!("{what}: {} ms{}", time.as_millis(), if error.is_some() { format!(", {}", said.lines().next().unwrap_or("")) } else { String::new() });
        assert!(time < Duration::from_secs(20), "{what}: {time:?}");
        match error {
            None => assert_eq!(code, Some(0), "{what}: {}", said.chars().take(500).collect::<String>()),
            Some(e) => assert!(code == Some(1) && said.contains(e) && said.starts_with("error[") && said.len() < 5000, "{what}: {code:?} {}", said.chars().take(500).collect::<String>()),
        }
    }
}

/// Cambia el archivo `m{k}.n`, o `comun.n`, y cada vez de otra manera: `n` no se repite.
type Change = fn(&Corpus, usize, usize) -> (String, String);
/// De uno a ciento un campos: los nombres no llegan al C, así que cada vez tiene que haber otra cantidad.
fn more(n: usize, field: &str) -> String { (0..=n % 101).map(|i| field.replace("{}", &i.to_string())).collect() }
fn inside(c: &Corpus, k: usize, old: &str, new: &str) -> (String, String) { c.replaced(&format!("m{k}.n"), old, new) }

const LOCAL: &str = "el cuerpo de una función";
/// Las clases de cambio de §4.3. La puerta rápida es para el cambio local; las demás se miden sin ella.
const EDITS: &[(&str, Change)] = &[
    (LOCAL, |c, k, n| inside(c, k, "    var x = a;", &format!("    var x = a + {n};"))),
    ("unas líneas más, arriba del archivo", |c, k, n| inside(c, k, "use std.json;", &format!("// Nota {n}.\n{}use std.json;", "\n".repeat(1 + n % 3)))),
    ("una closure nueva", |c, k, n| inside(c, k, "    var t = n;", &format!("    var t = [n].Map(fn(x: view) {{\n        return x + {n};\n    }})[0];"))),
    ("la firma de una función pública", |c, k, n| inside(c, k, "pub fn Ajustar(a: view I64)", &format!("pub fn Ajustar(a: view I64, extra: view I64 = {n})"))),
    ("los campos de un tipo del módulo", |c, k, n| { let (f, t) = inside(c, k, "    id: I64;\n", &format!("    id: I64;\n    nuevo{n}: I64;\n")); (f, t.replace("(id: n % 10007", &format!("(nuevo{n}: 1, id: n % 10007"))) }),
    ("los nombres de un tipo derivado", |c, k, n| { let (f, t) = inside(c, k, "    Nada,", "    Nada,"); (f, t.replace("Nada", &format!("Nada{n}"))) }),
    ("un genérico que usan todos", |c, _, n| c.replaced("comun.n", "suma = Mezclar(suma, x.Medida());", &format!("suma = Mezclar(suma, x.Medida()).WrappingAdd({n});"))),
    ("los campos de un tipo que usan todos", |c, _, n| { let (f, t) = c.replaced("comun.n", "    pub Peso: I64;\n", &format!("    pub Peso: I64;\n{}", more(n, "    pub Extra{}: I64;\n"))); (f, t.replace("Peso: peso)", &format!("Peso: peso{})", more(n, ", Extra{}: 0")))) }),
];

/// Lo que tardó cada vez, en milisegundos.
#[derive(Default)]
struct Times { all: Vec<f64>, parts: Vec<(String, f64)>, memory: f64, others: f64 }
impl Times {
    /// Ejecuta una orden con `--times` y la apunta. Devuelve su código.
    fn run(&mut self, p: &Project, args: &[&str]) -> (Option<i32>, String) {
        let start = Instant::now();
        let r = p.nexo(&[args, &["--times"]].concat());
        self.all.push(start.elapsed().as_secs_f64() * 1e3);
        for l in r.1.lines() {
            let Some((name, n)) = l.trim().rsplit_once(": ") else { continue };
            if let Some(n) = n.strip_suffix(" ms").and_then(|n| n.parse::<f64>().ok()) {
                if name == "total" { continue; }
                match self.parts.iter_mut().find(|x| x.0 == name) { Some(x) => x.1 += n, None => self.parts.push((name.into(), n)) }
            } else if let Some(n) = n.strip_suffix(" MB").and_then(|n| n.parse::<f64>().ok()) {
                let to = if name.contains("compilador de C") { &mut self.others } else { &mut self.memory };
                *to = to.max(n);
            }
        }
        r
    }
    fn at(&self, part: f64) -> f64 { let mut v = self.all.clone(); v.sort_by(f64::total_cmp); v[((v.len() as f64 * part).ceil() as usize).clamp(1, v.len()) - 1] }
    fn row(&self, name: &str, goal: Option<(f64, f64)>) {
        let s = |ms: f64| format!("{:.2} s", ms / 1e3).replace('.', ",");
        let goal = goal.map_or(String::new(), |(want, most)| { let t = self.at(0.95) / 1e3; format!("{} (meta {want} s, puerta {most} s)", if t <= want { "llega a la meta" } else if t <= most { "pasa la puerta" } else { "NO PASA" }).replace('.', ",") });
        println!("| {name} | {} | {} | {} | {} | {goal} |", self.all.len(), s(self.at(0.5)), s(self.at(0.95)), s(self.at(1.0)));
    }
    fn split(&self, name: &str) {
        let total: f64 = self.all.iter().sum();
        let mut list: Vec<_> = self.parts.iter().filter(|p| p.1 / total >= 0.005).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("- {name}: {}.", list.iter().map(|(n, t)| format!("{n} {:.0} %", t / total * 100.0)).collect::<Vec<_>>().join(", "));
    }
}

/// T26: la medida entera. Escribe tablas en Markdown.
#[test]
#[ignore = "es una medida: cargo test --release --test escala -- --ignored --nocapture"]
fn measure() {
    let full = std::env::var("NEXO_MEDIDA").is_ok_and(|v| v == "completa");
    // Por tamaño: líneas, compilaciones limpias, cambios de cada clase, veces optimizado, y meta y puerta de cada operación.
    let sizes = if full { [(10_000, 10, 100, 10), (100_000, 10, 100, 2)] } else { [(10_000, 3, 5, 1), (100_000, 1, 3, 0)] };
    let goals = [[(0.5, 0.75), (2.0, 4.0), (30.0, 60.0)], [(1.5, 2.0), (8.0, 15.0), (180.0, 300.0)]];
    for ((lines, clean, edits, optimized), [check, local, whole]) in sizes.into_iter().zip(goals) {
        let corpus = Corpus::new(lines);
        let p = Project::new(&format!("medida-{lines}"));
        corpus.write(&p.dir);
        let functions: usize = corpus.files.iter().map(|f| f.1.lines().filter(|l| l.trim_start().trim_start_matches("pub ").trim_start_matches("gen ").starts_with("fn ")).count()).sum();
        println!("\n### {} líneas, {} módulos, {functions} funciones\n\n| Operación | Veces | Mediana | p95 | Máximo | §4.3 |\n|---|---:|---:|---:|---:|---|", corpus.lines(), corpus.modules());
        let (mut from_zero, mut fast) = (Times::default(), Times::default());
        for _ in 0..clean {
            let _ = std::fs::remove_dir_all(p.dir.join("cache"));
            let (code, text) = from_zero.run(&p, &["build", "main.n", "-o", "programa.exe", "--debug"]);
            assert_eq!(code, Some(0), "{text}");
        }
        from_zero.row("construir desde cero, sin optimizar", Some(whole));
        let expected = p.result();
        assert_eq!(expected.0, Some(0), "{}", expected.1);
        let objects = p.cached();
        let size: u64 = objects.iter().filter_map(|o| o.metadata().ok()).map(|m| m.len()).sum();
        for _ in 0..optimized { assert_eq!(fast.run(&p, &["build", "main.n", "-o", "programa.exe"]).0, Some(0)); }
        if optimized > 0 { fast.row("construir desde cero, optimizado", Some(whole)); assert_eq!(p.result(), expected); }
        let mut same = Times::default();
        for _ in 0..edits.min(10) { same.run(&p, &["build", "main.n", "-o", "programa.exe", "--debug"]); }
        same.row("construir sin haber cambiado nada", None);
        let (mut r, mut n, mut near) = (Rng(1), 0, None);
        for (name, change) in EDITS {
            let mut t = Times::default();
            for i in 1..=edits {
                n += 1;
                let (file, text) = change(&corpus, r.below(corpus.modules()), n);
                p.write(&file, &text);
                let (code, said) = t.run(&p, &["build", "main.n", "-o", "programa.exe", "--debug"]);
                assert_eq!(code, Some(0), "{name}: {said}");
                // El último del proyecto pequeño, además, tiene que hacer lo que dice el intérprete.
                if i == edits && lines == 10_000 { assert_eq!(p.result(), p.nexo(&["run", "main.n"]), "{name}"); }
                p.write(&file, &corpus.files.iter().find(|f| f.0 == file).unwrap().1);
            }
            t.row(&format!("construir tras un cambio: {name}"), (*name == LOCAL).then_some(local));
            if *name == LOCAL { near = Some(t); }
        }
        let (mut good, mut bad) = (Times::default(), Times::default());
        for _ in 0..edits {
            n += 1;
            let k = r.below(corpus.modules());
            for (t, old, new, want) in [(&mut good, "    var x = a;", format!("    var x = a + {n};"), 0), (&mut bad, "    return comun.Mezclar(x, y);", format!("    return comun.Mezclar(x, \"{n}\");"), 1)] {
                let (file, text) = inside(&corpus, k, old, &new);
                p.write(&file, &text);
                let (code, said) = t.run(&p, &["check", "main.n"]);
                assert_eq!(code, Some(want), "{said}");
                p.write(&file, &corpus.files.iter().find(|f| f.0 == file).unwrap().1);
            }
        }
        good.row("comprobar tras cambiar una función", Some(check));
        bad.row("comprobar tras equivocarse en una función", Some(check));
        println!();
        from_zero.split("Desde cero, sin optimizar");
        if optimized > 0 { fast.split("Desde cero, optimizado"); }
        near.as_ref().unwrap().split("Tras un cambio local");
        good.split("Comprobar");
        println!("- Memoria, como mucho: {} MB al comprobar, {} MB al construir{}.", good.memory, from_zero.memory, if fast.others > 0.0 { format!(", y {} MB el compilador de C al optimizar", fast.others) } else { String::new() });
        println!("- Lo ya compilado: {} partes, {} MB.", objects.len(), size >> 20);
        let _ = std::fs::remove_dir_all(&p.dir);
    }
}

/// Este compilador contra otro, `NEXO_OTRO=ruta`, con las mismas entradas y por turnos: primero uno y luego el otro, y a la vuelta
/// siguiente al revés. Con ella se cierra cada pieza del compilador en Nexo (`docs/proposals/autoalojamiento-plan.md`, §4.2): mediana y
/// p95 hasta 1,2 veces los de la referencia, que es `NEXO_OTRO`, y memoria hasta 1,3.
///
///     NEXO_OTRO=/ruta/nexo cargo test --release --test escala against -- --ignored --nocapture
///
/// `NEXO_MEDIDA=completa` añade el programa de 100.000 líneas y las construcciones optimizadas.
#[test]
#[ignore = "es una medida entre dos compiladores: necesita NEXO_OTRO"]
fn against_another() {
    let other = std::fs::canonicalize(std::env::var("NEXO_OTRO").expect("falta NEXO_OTRO")).unwrap();
    let full = std::env::var("NEXO_MEDIDA").is_ok_and(|v| v == "completa");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = |from: &str| -> Vec<(String, String)> {
        let mut all: Vec<_> = std::fs::read_dir(root.join(from)).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "n")).collect();
        all.sort();
        all.iter().map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).unwrap())).collect()
    };
    // El nombre, sus archivos, el principal y cuántas vueltas.
    let mut programs = vec![("envíos", folder("ejemplos/validacion/envios"), "main.n", 40), ("transacciones", folder("medidas/velocidad/transacciones"), "otra.n", 40), ("sintético, 10.000 líneas", Corpus::new(10_000).files, "main.n", 40)];
    if full { programs.push(("sintético, 100.000 líneas", Corpus::new(100_000).files, "main.n", 20)); }
    println!("\n| Programa | Operación | Veces | Mediana | Otro | × | p95 | Otro | × | MB | Otro | × |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut worst = (0f64, 0f64, 0f64);
    for (i, (name, files, main, rounds)) in programs.into_iter().enumerate() {
        let both: Vec<Project> = [PathBuf::from(NEXO), other.clone()].into_iter().enumerate().map(|(k, nexo)| {
            let mut p = Project::new(&format!("contra-{i}-{k}"));
            for (f, text) in &files { p.write(f, text); }
            (p.nexo, p.main) = (nexo, main);
            p
        }).collect();
        // El archivo que se cambia: el más largo que no sea el principal, y por qué línea.
        let touched = files.iter().filter(|f| files.len() == 1 || f.0 != main).max_by_key(|f| f.1.len()).unwrap();
        let tries = |n: usize| if full { n } else { n.div_ceil(2) };
        let mut kinds: Vec<(&str, usize, &[&str], bool, bool)> = vec![
            ("comprobar tras un cambio", tries(rounds), &["check"], false, true),
            ("construir desde cero", tries(rounds / 2), &["build", "-o", "programa.exe", "--debug"], true, false),
            ("construir tras un cambio", tries(rounds), &["build", "-o", "programa.exe", "--debug"], false, true),
        ];
        if full { kinds.push(("construir optimizado", if rounds < 40 { 2 } else { 10 }, &["build", "-o", "programa.exe"], true, false)); }
        for (what, count, args, clean, change) in kinds {
            let mut t = [Times::default(), Times::default()];
            for n in 0..count {
                for k in [n % 2, 1 - n % 2] {
                    let p = &both[k];
                    if clean { let _ = std::fs::remove_dir_all(p.dir.join("cache")); }
                    if change { p.write(&touched.0, &format!("// Vuelta {n}.\n{}", touched.1)); }
                    let (code, said) = t[k].run(p, &[&args[..1], &[main], &args[1..]].concat());
                    assert_eq!(code, Some(0), "{name}, {what}: {said}");
                }
            }
            if args[0] == "build" { assert_eq!(both[0].result(), both[1].result(), "{name}, {what}"); }
            let [a, b] = &t;
            let times = (a.at(0.5) / b.at(0.5), a.at(0.95) / b.at(0.95), a.memory / b.memory.max(1.0));
            worst = (worst.0.max(times.0), worst.1.max(times.1), worst.2.max(times.2));
            println!("{}", format!("| {name} | {what} | {count} | {:.0} ms | {:.0} ms | {:.2} | {:.0} ms | {:.0} ms | {:.2} | {:.0} | {:.0} | {:.2} |", a.at(0.5), b.at(0.5), times.0, a.at(0.95), b.at(0.95), times.1, a.memory, b.memory, times.2).replace('.', ","));
        }
        for p in &both { let _ = std::fs::remove_dir_all(&p.dir); }
    }
    println!("\nLo peor: {:.2} veces la mediana, {:.2} el p95 y {:.2} la memoria.", worst.0, worst.1, worst.2);
    if std::env::var_os("NEXO_LIMITE").is_some() { assert!(worst.0 <= 1.2 && worst.1 <= 1.2 && worst.2 <= 1.3, "se pasa del límite"); }
}
