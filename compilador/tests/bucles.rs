//! Los bucles que cuentan llevan en el ejecutable una copia sin comprobaciones (`src/cgen/fast.rs`), y solo se nota en lo que tardan. Aquí se
//! escriben bucles al azar y se ejecutan con datos que a veces se salen o se desbordan, en cualquier vuelta: el intérprete, el ejecutable
//! sin esas copias y el que las lleva tienen que escribir lo mismo y fallar en el mismo sitio, con el mismo mensaje.
//!
//! `NEXO_FUZZ=N` cambia cuántos programas, `NEXO_SEMILLA=N` por dónde empieza y `NEXO_DATOS=N` cuántas veces se ejecuta cada función.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x51_7cc1) }
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    fn chance(&mut self, percent: usize) -> bool { self.below(100) < percent }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T { &xs[self.below(xs.len())] }
}

/// Las listas que recibe cada función: nombre y tipo de lo que tienen.
const LISTS: &[(&str, &str)] = &[("a", "I64"), ("b", "U32"), ("c", "I32"), ("d", "U8"), ("e", "U64"), ("f", "I16"), ("b2", "U32"), ("c2", "I32"), ("a2", "I64"), ("m", "U32")];
const KINDS: &[&str] = &["I64", "U32", "I32", "U8", "U64", "I16"];
const PRELUDE: &str = "use std.cli;
use std.core;
use std.parse;
struct S { x: U32; y: I64; }
struct Azar { s: U64; }
extend Azar {
    fn Next(self: edit) -> U64 { self.s = self.s.WrappingAdd(11400714819323198485); let z = self.s.BitXor(self.s.ShiftRight(30)).WrappingMul(13787848793156543929); return z.BitXor(z.ShiftRight(27)); }
    fn Below(self: edit, n: view I64) -> I64 { return I64((edit self.Next()) % U64(n)); }
    // Casi siempre pequeño. Según `how`, alguno se acerca a lo más que cabe, por arriba o por abajo.
    fn Value(self: edit, how: view I64, low: view I64, high: view I64) -> I64 {
        let r = edit self.Below(40);
        if how == 1 and r == 0 { return high - edit self.Below(3); }
        if how == 2 and r == 0 { return low + edit self.Below(3); }
        if how == 3 { return edit self.Below(if high < 70000 then high else 70000); }
        if how == 4 and r < 3 { return high / 2 + edit self.Below(3); }
        // Al lado de una potencia de dos, que es donde se decide si algo cabe.
        if how >= 7 and r < (how - 6) * 6 {
            var v = 1;
            for _ in 0..<edit self.Below(63) { if v <= high / 2 { v *= 2; } }
            v = v - 1 + edit self.Below(3);
            if v > high { v = high; }
            return if low < 0 and r % 2 == 0 then 0 - v else v;
        }
        return edit self.Below(if high < 60 then high else 60);
    }
}
";

struct Gen { r: Rng, out: String, tab: usize, temps: Vec<(String, &'static str, bool)>, n: usize, turns: Vec<String>, fuel: usize, noisy: bool, held: &'static str }
impl Gen {
    fn line(&mut self, s: impl AsRef<str>) { let _ = writeln!(self.out, "{}{}", "    ".repeat(self.tab), s.as_ref()); }
    /// Una lista donde escribir: no la que se está recorriendo.
    fn list(&mut self) -> (&'static str, &'static str) { loop { let l = *self.r.pick(LISTS); if l.0 != self.held { return l; } } }
    fn index(&mut self) -> String {
        let i = self.turns.last().unwrap().clone();
        let c = self.r.below(3) + 1;
        match self.r.below(20) {
            0..=8 => i,
            9 | 10 => format!("{i} + {c}"),
            11 | 12 => format!("{i} - {c}"),
            13 => format!("n - {c} - {i}"),
            14 => format!("{i} * {c}"),
            15 => format!("k * w + {i}"),
            16 => format!("{i} * w"),
            17 => { let c = *self.r.pick(&["0", "1", "k", "n - 1", "w"]); c.into() }
            18 if self.turns.len() > 1 => format!("{} * w + {i}", self.turns[0]),
            _ => { let (l, _) = *self.r.pick(&LISTS[1..4]); format!("I64({l}[{i}]) % n") }
        }
    }
    fn expr(&mut self, t: &'static str, deep: usize) -> String {
        if deep == 0 || self.r.chance(25) {
            let known: Vec<String> = self.temps.iter().filter(|v| v.1 == t).map(|v| v.0.clone()).collect();
            return match self.r.below(10) {
                0 => { let c = self.r.below(4); if t == "I64" { c.to_string() } else { format!("{t}({c})") } }
                1..=3 if !known.is_empty() => self.r.pick(&known).clone(),
                4 if t == "I64" => self.turns.last().unwrap().clone(),
                5 if t == "I64" => { let i = self.index(); format!("g[{i}].y") }
                5 if t == "U32" => { let i = self.index(); format!("g[{i}].x") }
                _ => { let of: Vec<&str> = LISTS.iter().filter(|l| l.1 == t).map(|l| l.0).collect(); let l = *self.r.pick(&of); let i = self.index(); format!("{l}[{i}]") }
            };
        }
        match self.r.below(14) {
            0..=4 => format!("({} + {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            5 | 6 => format!("({} - {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            7 => format!("({} * {})", self.expr(t, deep - 1), self.expr(t, deep - 1)),
            8 => format!("({} * {})", self.r.below(5) + 1, self.expr(t, deep - 1)),
            9 => { let c = self.r.below(9) + 1; format!("({} / {c})", self.expr(t, deep - 1)) }
            10 => { let c = self.r.below(9) + 1; format!("({} % {c})", self.expr(t, deep - 1)) }
            11 | 12 => { let from = *self.r.pick(KINDS); if from == t { return self.expr(t, deep - 1); } format!("{t}({})", self.expr(from, deep - 1)) }
            _ => { let c = self.cond(deep - 1); format!("(if {c} then {} else {})", self.expr(t, deep - 1), self.expr(t, deep - 1)) }
        }
    }
    fn cond(&mut self, deep: usize) -> String { let t = *self.r.pick(KINDS); let op = *self.r.pick(&["<", ">", "==", "!=", "<="]); format!("{} {op} {}", self.expr(t, deep), self.expr(t, deep)) }
    fn stmts(&mut self, n: usize) { let kept = self.temps.len(); for _ in 0..n { if self.fuel == 0 { break; } self.fuel -= 1; self.stmt(); } self.temps.truncate(kept); }
    fn block(&mut self, head: &str, n: usize) { self.line(format!("{head} {{")); self.tab += 1; self.stmts(n); self.tab -= 1; }
    fn stmt(&mut self) {
        let deep = self.r.below(3) + 1;
        match self.r.below(if self.noisy { 22 } else { 17 }) {
            0..=5 => { let (l, t) = self.list(); let (i, v) = (self.index(), self.expr(t, deep)); self.line(format!("{l}[{i}] = {v};")); }
            6 | 7 => { let (l, t) = self.list(); let (i, v, op) = (self.index(), self.expr(t, deep - 1), *self.r.pick(&["+", "+", "-"])); self.line(format!("{l}[{i}] {op}= {v};")); }
            8 | 9 => { let t = *self.r.pick(KINDS); let v = self.expr(t, deep); self.n += 1; let name = format!("t{}", self.n); self.line(format!("let {name}: {t} = {v};")); self.temps.push((name, t, false)); }
            10..=13 => {
                let vars: Vec<_> = self.temps.iter().filter(|v| v.2).cloned().collect();
                let (name, t, _) = self.r.pick(&vars).clone();
                let v = self.expr(t, deep);
                let op = *self.r.pick(&["+=", "+=", "+=", "-=", "="]);
                self.line(format!("{name} {op} {v};"));
            }
            14 => { let (i, v) = (self.index(), self.expr("U32", deep - 1)); self.line(format!("g[{i}].x = {v};")); }
            15 => { let c = self.cond(1); self.block(&format!("if {c}"), 2); if self.r.chance(40) { self.block("} else", 2); } self.line("}"); }
            16 => { let v = self.expr("U32", 1); self.line(format!("edit p.Push({v});")); }
            17 => { let c = self.cond(1); let what = *self.r.pick(&["break", "continue", "return"]); self.line(format!("if {c} {{ {what}; }}")); }
            18 => { let v = self.expr("I64", 1); self.line(format!("Print({v});")); }
            19 => { let c = self.cond(1); self.line(format!("if {c} {{ Fail(\"parado en {{i}}\"); }}")); }
            20 => { let v = self.expr("I64", 1); self.line(format!("edit q.Push({v});")); }
            _ => { let (i, j) = (self.index(), self.index()); self.line(format!("g[{i}] = g[{j}];")); }
        }
    }
    fn function(&mut self, k: usize) {
        let lists: Vec<String> = LISTS.iter().map(|(l, t)| if *l == "m" { format!("{l}: edit Array<{t}, length: 48>") } else if self.r.chance(50) { format!("{l}: edit Slice<{t}>") } else { format!("{l}: edit List<{t}>") }).collect();
        self.line(format!("fn F{k}({}, g: edit List<S>, p: edit List<U32>, q: edit List<I64>, n: view I64, w: view I64, k: view I64) {{", lists.join(", ")));
        self.tab += 1;
        self.temps.clear();
        for t in KINDS { if self.r.chance(50) || *t == "I64" { let v = self.r.below(3); self.line(format!("var s{t}: {t} = {v};")); self.temps.push((format!("s{t}"), t, true)); } }
        self.noisy = self.r.chance(35);
        let (from, to) = (*self.r.pick(&["0", "0", "1", "2", "3", "k"]), *self.r.pick(&["n", "n", "n", "n - 1", "n - 2", "n + 1", "Len(b)", "12", "40", "4", "7"]));
        let nested = self.r.chance(30);
        // De los de pocas vueltas, algunos empiezan donde dice el de fuera. Y listas que solo reciben ceros.
        let from = if nested && self.r.chance(30) { "j + 1" } else { from };
        if self.r.chance(20) { let (list, from) = (*self.r.pick(&["p", "q"]), self.r.below(3)); self.line(format!("for z in {from}..<{to} {{ edit {list}.Push(0); }}")); }
        self.turns.clear();
        if nested { let to = *self.r.pick(&["3", "3", "5"]); self.line(format!("for j in 0..<{to} {{")); self.tab += 1; self.turns.push("j".into()); }
        self.fuel = 9;
        self.turns.push("i".into());
        let many = self.r.below(4) + 1;
        if self.r.chance(15) { self.line("var i = 0;"); self.line("for x in b {"); self.held = "b"; self.tab += 1; self.line("sI64 += I64(x);"); self.stmts(many); self.line("i += 1;"); self.tab -= 1; self.held = ""; }
        else { let head = format!("for i in {from}..<{to}"); self.block(&head, many); }
        self.line("}");
        if nested { self.tab -= 1; self.line("}"); }
        let shown: Vec<String> = self.temps.iter().map(|v| format!("{{{}}}", v.0)).collect();
        self.line(format!("Print(\"{}\");", shown.join(" ")));
        self.tab -= 1;
        self.line("}");
    }
    fn program(seed: u64, funcs: usize) -> String {
        let mut g = Gen { r: Rng::new(seed), out: PRELUDE.into(), tab: 0, temps: vec![], n: 0, turns: vec![], fuel: 0, noisy: false, held: "" };
        for k in 0..funcs { g.function(k); }
        g.line("fn Main() {");
        g.tab = 1;
        g.line("let args = cli.Args();\n    var r = Azar(U64(parse.I64(args[1]).Or(0)));\n    let which = parse.I64(args[0]).Or(0);");
        g.line("let n = if edit r.Below(5) == 0 then edit r.Below(700) else edit r.Below(40);\n    let w = edit r.Below(5);\n    let k = edit r.Below(3);");
        for (l, t) in LISTS {
            let (low, high): (i64, i64) = match *t { "I64" => (-(1 << 62) * 2, i64::MAX), "U32" => (0, u32::MAX.into()), "I32" => (i32::MIN.into(), i32::MAX.into()), "U8" => (0, 255), "U64" => (0, i64::MAX), _ => (-32768, 32767) };
            let low = if low == i64::MIN { "0 - 9223372036854775807".into() } else { low.to_string() };
            g.line(format!("let how{l} = edit r.Below(11);"));
            if *l == "m" { g.line("var m: Array<U32, length: 48> = core.FillArray(0);"); g.line(format!("for i in 0..<48 {{ m[i] = U32(edit r.Value(how{l}, {low}, {high})); }}")); continue; }
            g.line(format!("var {l}: List<{t}> = [];"));
            g.line(format!("for _ in 0..<n + (edit r.Below(8)) / 2 * 2 {{ edit {l}.Push({}(edit r.Value(how{l}, {low}, {high}))); }}", if *t == "I64" { "" } else { t }));
        }
        g.line("var g: List<S> = [];\n    for _ in 0..<n + 2 { edit g.Push(S(U32(edit r.Below(90)), edit r.Below(90))); }\n    var p: List<U32> = [];\n    var q: List<I64> = [];\n    for i in 0..<edit r.Below(9) { edit p.Push(1); edit q.Push(i); }");
        let given = LISTS.iter().map(|l| format!("edit {}", l.0)).collect::<Vec<_>>().join(", ");
        for k in 0..funcs { g.line(format!("if which == {k} {{ F{k}({given}, edit g, edit p, edit q, n, w, k); }}")); }
        for (l, _) in LISTS { g.line(format!("Print({l}[0..<Len({l})]);")); }
        g.line("for x in g { Print(\"{x.x} {x.y}\"); }\n    Print(\"{p} {q}\");");
        g.tab = 0;
        g.line("}");
        g.out
    }
}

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
