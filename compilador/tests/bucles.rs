//! Los bucles que cuentan llevan en el ejecutable una copia sin comprobaciones (`src/cgen/fast.rs`), y solo se nota en lo que tardan. Aquí se
//! escriben bucles al azar y se ejecutan con datos que a veces se salen o se desbordan, en cualquier vuelta: el intérprete, el ejecutable
//! sin esas copias y el que las lleva tienen que escribir lo mismo y fallar en el mismo sitio, con el mismo mensaje.
//!
//! `NEXO_FUZZ=N` cambia cuántos programas, `NEXO_SEMILLA=N` por dónde empieza y `NEXO_DATOS=N` cuántas veces se ejecuta cada función.
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "generadores/bucles.rs"]
mod generador;
use generador::Gen;

fn number(name: &str, usual: u64) -> u64 { std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual) }
fn nexo() -> Command { Command::new(env!("CARGO_BIN_EXE_nexo")) }
/// Lo que escribe, y cómo acaba.
fn run(c: &mut Command, limit: usize) -> (String, String, bool) {
    let o = c.output().unwrap();
    let cut = |b: &[u8]| { let s = String::from_utf8_lossy(b); if s.len() > limit { s[..s.char_indices().map(|x| x.0).take_while(|x| *x <= limit).last().unwrap()].to_owned() } else { s.into_owned() } };
    (cut(&o.stdout), cut(&o.stderr), o.status.success())
}
fn build(file: &Path, how: &str, out: &Path) {
    let o = nexo().arg("build").arg(file).arg("-o").arg(out).env("NEXO_BUCLES", how).output().unwrap();
    assert!(o.status.success(), "{}: {}", file.display(), String::from_utf8_lossy(&o.stderr));
}

/// Cada función falla en la vuelta que se le diga: la primera, una de en medio o la última. Antes escribe lo que le toca.
const FAILS: &str = "use std.cli;
use std.parse;
struct Punto { x: U32; y: I64; }
fn Escribe(a: view List<I64>, n: view I64) { var s = 0; for i in 0..<n { Print(\"vuelta {i}\"); s += a[i]; } Print(s); }
fn Suma(b: view List<U32>, n: view I64) -> U32 { var s: U32 = 0; for i in 0..<n { s += b[i]; } return s; }
fn Capa(b: view List<U32>, d: edit List<U32>, n: view I64) { for i in 1..<n - 1 { d[i] = b[i - 1] + 2 * b[i] + b[i + 1]; } }
fn Sitio(b: edit List<U32>, n: view I64) { for i in 0..<n { b[i] = b[i] * 3 + 1; } }
fn Resta(b: view List<U32>, d: edit List<U32>, n: view I64) { for i in 0..<n { d[i] = 100 - b[i]; } }
fn Corto(b: view List<U32>, n: view I64) -> List<U8> { var o: List<U8> = []; for i in 0..<n { edit o.Push(U8(b[i])); } return o; }
fn Fila(b: view List<U32>, n: view I64, w: view I64) -> U64 { var s: U64 = 0; for y in 0..<w { for x in 0..<n { s += U64(b[y * n + x]); } } return s; }
fn Campo(p: edit List<Punto>, n: view I64) { for i in 0..<n { p[i].x += 7; p[i].y = I64(p[i].x) * 2; } }
fn Pares(b: view List<U32>, n: view I64) -> List<U32> { var o: List<U32> = []; for i in 0..<n { if i % 2 == 0 { edit o.Push(7); } edit o.Push(b[i] + 1); if i % 3 == 0 { edit o.Push(9); } } return o; }
fn Main() {
    let args = cli.Args();
    let which = parse.I64(args[0]).Or(0);
    let n = parse.I64(args[1]).Or(0);
    let at = parse.I64(args[2]).Or(0);
    var a: List<I64> = [];
    var b: List<U32> = [];
    var d: List<U32> = [];
    var p: List<Punto> = [];
    let short = which == 0 or which == 6;
    let many = if short then at else n;
    for i in 0..<many * (if which == 6 then 3 else 1) {
        let v: U32 = if not short and i == at then 4294967295 else U32(i % 50);
        edit a.Push(i);
        edit b.Push(v);
        edit d.Push(0);
        edit p.Push(Punto(v, 0));
    }
    Print(\"empieza\");
    if which == 0 { Escribe(a, n); }
    if which == 1 { Print(Suma(b, n)); }
    if which == 2 { Capa(b, edit d, n); }
    if which == 3 { Sitio(edit b, n); }
    if which == 4 { Resta(b, edit d, n); }
    if which == 5 { Print(Len(Corto(b, n))); }
    if which == 6 { Print(Fila(b, n, 3)); }
    if which == 7 { Campo(edit p, n); }
    if which == 8 { Print(Pares(b, n)); }
    Print(\"acaba\");
}
";

#[test]
fn it_fails_in_its_turn() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fallos-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fallos.n");
    std::fs::write(&file, FAILS).unwrap();
    let ways = ["0", "1", "5", ""];
    let exe = |how: &str| dir.join(format!("f{how}{}", std::env::consts::EXE_SUFFIX));
    for how in ways { build(&file, how, &exe(how)); }
    let why = ["fuera de rango", "desbordamiento al sumar", "desbordamiento", "desbordamiento al multiplicar", "desbordamiento al restar", "no cabe en U8", "fuera de rango", "desbordamiento al sumar", "desbordamiento al sumar"];
    for (f, why) in why.iter().enumerate() {
        for n in [1i64, 3, 20, 600] {
            for at in [0, 1, n / 2, n - 1, n] {
                if at > n { continue; }
                let args = [f.to_string(), n.to_string(), at.to_string()];
                let want = run(nexo().arg("run").arg(&file).args(&args), usize::MAX);
                // Sin nada malo dentro del bucle, acaba. Con una o dos vueltas, `Suma` y `Capa` no llegan a desbordarse.
                if at == n { assert!(want.2, "{args:?}: {}", want.1); } else if ![1, 2].contains(&f) || n > 2 { assert!(!want.2 && want.1.contains(why) && !want.0.contains("acaba"), "{args:?}: {want:?}"); }
                if f == 0 && at < n { assert_eq!(want.0.lines().count() as i64, at + 2, "{args:?}: antes del fallo se escribe todo lo anterior"); }
                for how in ways { let got = run(Command::new(exe(how)).args(&args), usize::MAX); assert!(got == want, "{args:?}, tandas `{how}`:\n{want:?}\n{got:?}"); }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// El C es la clave de lo ya compilado: el mismo programa da siempre el mismo. Aquí se juntan dos caminos que dejan dos locales a la vez.
#[test]
fn the_c_is_always_the_same() {
    let text = "fn F(a: view List<I64>, b: view List<I64>, n: view I64) -> I64 { var s = 1; var t = 1; var u = 0; for i in 0..<n { if a[i] > 3 { s = a[i]; t = b[i]; } u = s * t; } return u; }
fn Main() { Print(F([1, 5, 2], [3, 4, 5], 3)); }";
    let c = || nexo::cgen::generate(&nexo::check::compile("p.n", text, true).ok().unwrap());
    let first = c();
    assert!((0..20).all(|_| c() == first));
}

#[test]
fn quick_loops_change_nothing() {
    let (first, count, data) = (number("NEXO_SEMILLA", 1), number("NEXO_FUZZ", 8), number("NEXO_DATOS", 40));
    let funcs = 24;
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("bucles-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let next = std::sync::atomic::AtomicU64::new(first);
    let totals = std::sync::Mutex::new((0u64, 0u64));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(8) {
        s.spawn(|| loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed >= first + count { return; }
            let file = dir.join(format!("p{seed}.n"));
            std::fs::write(&file, Gen::program(seed, funcs)).unwrap();
            let exe = |x: &str| dir.join(format!("p{seed}-{x}{}", std::env::consts::EXE_SUFFIX));
            // Sin copias, con tandas de una vuelta, de siete y las de verdad.
            let ways: &[&str] = if seed % 2 == 0 { &["0", "1", ""] } else { &["0", "7", ""] };
            for how in ways { build(&file, how, &exe(how)); }
            let (mut good, mut bad) = (0, 0);
            for f in 0..funcs {
                for d in 0..data {
                    let args = [f.to_string(), (d * 1009 + seed * 31 + f as u64).to_string()];
                    let plain = run(Command::new(exe("0")).args(&args), usize::MAX);
                    if plain.2 { good += 1 } else { bad += 1 }
                    for how in &ways[1..] {
                        let quick = run(Command::new(exe(how)).args(&args), usize::MAX);
                        assert!(plain == quick, "semilla {seed}, función {f}, datos {}, tandas `{how}`:\n{:?}\n{:?}\n{}", args[1], (&plain.1, plain.0.lines().next()), (&quick.1, quick.0.lines().next()), file.display());
                    }
                    if d % 10 == 0 {
                        let same = run(nexo().arg("run").arg(&file).args(&args), usize::MAX);
                        assert!(plain == same, "semilla {seed}, función {f}, datos {}, `nexo run`:\n{:?}\n{:?}\n{}", args[1], (&plain.1, plain.0.lines().next()), (&same.1, same.0.lines().next()), file.display());
                    }
                }
            }
            for how in ways { let _ = std::fs::remove_file(exe(how)); }
            let mut t = totals.lock().unwrap();
            *t = (t.0 + good, t.1 + bad);
        });
    });
    let (good, bad) = *totals.lock().unwrap();
    println!("{good} acaban bien y {bad} fallan, igual de las tres formas");
    // Si casi todos acabaran igual, no se estaría probando nada.
    assert!(count < 4 || (good * 10 > bad && bad * 10 > good), "{good} bien y {bad} mal");
    if std::env::var_os("NEXO_GUARDA").is_none() { let _ = std::fs::remove_dir_all(&dir); }
}
