//! Recarga en caliente: un programa que lee órdenes, cambios en su archivo mientras está en marcha, y
//! lo que contesta antes y después.
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

struct Live { child: Child, input: Option<ChildStdin>, out: Receiver<String>, notes: Receiver<String>, dir: PathBuf, src: String, status: String }
fn lines(from: impl std::io::Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(from).lines() { if tx.send(l.unwrap()).is_err() { break; } });
    rx
}
const LONG: Duration = Duration::from_secs(20);
// Cada caso va dos veces: con `nexo run` y en un ejecutable.
thread_local! { static NATIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
macro_rules! both { ($($name:ident)*) => { mod native { $(#[test] fn $name() { super::NATIVE.set(true); super::$name(); })* } } }
both! { a_body_changes_and_the_state_stays an_endless_loop_takes_the_change what_does_not_fit_leaves_the_old_program tasks_go_on_with_the_new_code loans_and_open_resources_cross_a_change a_program_with_several_threads_changes_too endless_tasks_on_several_threads_take_every_change a_changed_task_is_dropped_as_it_was random_changes_match_a_clean_start }
/// Cómo se ejecuta `p.n` en esa carpeta.
fn start(dir: &std::path::Path) -> Command {
    let nexo = env!("CARGO_BIN_EXE_nexo");
    if !NATIVE.get() { let mut c = Command::new(nexo); c.args(["run", "--json", "p.n"]).current_dir(dir).env("NEXO_CACHE", dir.join("cache")); return c; }
    // `NEXO_UNIT`: sin optimizar y por partes, como un programa grande.
    let o = Command::new(nexo).args(["build", "p.n", "-o", "p.exe"]).args(std::env::var_os("NEXO_UNIT").map(|_| "--debug")).current_dir(dir).env("NEXO_CACHE", dir.join("cache")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut c = Command::new(dir.join("p.exe"));
    c.current_dir(dir).env("NEXO_CACHE", dir.join("cache")).env("NEXO_RELOAD", "json");
    c
}
impl Live {
    fn start(name: &str, src: &str) -> Live { Live::with(name, src, &[]) }
    fn line(&mut self) -> String { self.out.recv_timeout(LONG).unwrap_or_else(|_| panic!("no escribe: {:?}", self.notes.try_iter().collect::<Vec<_>>())) }
    fn with(name: &str, src: &str, more: &[(&str, &str)]) -> Live {
        let dir = std::env::temp_dir().join(format!("nexo-recarga-{name}-{}-{}", NATIVE.get(), std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in more { std::fs::write(dir.join(n), t).unwrap(); }
        std::fs::write(dir.join("p.n"), src).unwrap();
        let mut child = start(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (input, out, notes) = (child.stdin.take(), lines(child.stdout.take().unwrap()), lines(child.stderr.take().unwrap()));
        Live { child, input, out, notes, dir, src: src.into(), status: String::new() }
    }
    fn send(&mut self, line: &str) { writeln!(self.input.as_mut().unwrap(), "{line}").unwrap(); }
    /// Manda una línea y da lo que contesta.
    fn ask(&mut self, line: &str) -> String {
        self.send(line);
        self.out.recv_timeout(LONG).unwrap_or_else(|_| panic!("no contesta a {line}: {:?}", self.notes.try_iter().collect::<Vec<_>>()))
    }
    /// Cambia el archivo y espera a que diga qué pasa. Da el aviso.
    fn edit(&mut self, from: &str, to: &str) -> String {
        assert!(self.src.contains(from), "no está: {from}");
        self.src = self.src.replace(from, to);
        std::fs::write(self.dir.join("p.n"), &self.src).unwrap();
        self.status = self.notes.recv_timeout(LONG).unwrap_or_else(|_| panic!("sin aviso: {to}"));
        self.status.clone()
    }
    /// El cambio entra, sin que el programa tenga que hacer nada. La vuelta del bucle en la que está acaba con lo de antes.
    fn applied(&mut self, from: &str, to: &str) { let n = self.edit(from, to); assert!(n.starts_with("{\"reload\":\"applied\""), "{n}"); self.ask("nada"); }
    /// Entra, pero una función que está en marcha no puede cambiar hasta que acabe.
    fn kept(&mut self, from: &str, to: &str, why: &str) {
        self.applied(from, to);
        let n = self.notes.recv_timeout(LONG).unwrap();
        assert!(n.starts_with("{\"reload\":\"kept\"") && n.contains(why), "{n}");
    }
    fn refused(&mut self, from: &str, to: &str, cause: &str) {
        let n = self.edit(from, to);
        assert!(n.starts_with("{\"reload\":\"restart\"") && n.contains(&format!("\"cause\":\"{cause}\"")) && n.contains("NX-E1701"), "{n}");
    }
    /// Cierra la entrada y da lo último que escribe.
    fn end(mut self) -> Vec<String> {
        self.input = None;
        let code = self.child.wait().unwrap();
        let rest: Vec<String> = self.out.iter().collect();
        let notes: Vec<_> = self.notes.iter().collect();
        assert!(code.success(), "{code:?} {rest:?} {notes:?}");
        std::fs::remove_dir_all(&self.dir).unwrap();
        rest
    }
}

const COUNTER: &str = r#"use std.console;
const greeting: String = comptime "hola";
const steps: List<I64> = comptime [1, 2, 3];
struct Point { x: I64; y: I64; }
fn Step(n: view I64) -> I64 with no_io, no_block, no_suspend, no_alloc { return n + 1; }
fn Main() {
    var n = 0;
    var seen: List<String> = [];
    while true {
        match console.ReadLine() {
            Ok(Some(line)) => {
                n = Step(n);
                edit seen.Push(line);
                Print("{greeting} {n} {seen.Len()} {steps[0]}");
            }
            _ => { break; }
        }
    }
    Print("fin {n} {seen.Len()}");
}
"#;

/// H1: el cuerpo de una función que no está en marcha, con el estado como estaba.
#[test]
fn a_body_changes_and_the_state_stays() {
    let mut p = Live::start("cuerpo", COUNTER);
    assert_eq!(p.ask("a"), "hola 1 1 1");
    // Ni siquiera acaba la vuelta: la siguiente llamada ya es a la nueva.
    let n = p.edit("n + 1;", "n + 100;");
    assert!(n.contains("\"applied\""), "{n}");
    // En un ejecutable, `Step` solo calcula y va dentro de la vuelta: cambia con ella.
    assert_eq!(p.ask("a"), if NATIVE.get() { "hola 2 2 1" } else { "hola 101 2 1" });
    let now = p.ask("a");
    let next = p.ask("a");
    let read = |s: &str| s.split(' ').nth(1).unwrap().parse::<i64>().unwrap();
    assert_eq!(read(&next) - read(&now), 100);
    assert!(p.status.contains("\"functions\":[\"Step\"]"), "{}", p.status);
    let last = p.end();
    assert!(last[0].starts_with("fin "), "{last:?}");
}

/// H1b: el bucle de `Main` no acaba nunca, y aun así cambia, con sus variables.
#[test]
fn an_endless_loop_takes_the_change() {
    let mut p = Live::start("bucle", COUNTER);
    p.ask("a");
    p.applied("\"hola\"", "\"adiós\"");
    assert!(p.ask("a").starts_with("adiós "));
    p.applied("comptime [1, 2, 3]", "comptime [7]");
    assert!(p.ask("a").ends_with(" 7"));
    // Variables nuevas dentro del bucle, y otra función nueva.
    p.edit("Print(\"{greeting}", "let more = Twice(n); let text = \"<{more}>\"; for s in seen { if s == \"zz\" { Print(\"nunca\"); } } Print(\"{text}{greeting}");
    p.waits_not("fn Main", "fn Twice(n: view I64) -> I64 { return n * 2; }\nfn Main");
    let s = p.ask("a");
    let n: i64 = s[s.find(' ').unwrap() + 1..].split(' ').next().unwrap().parse().unwrap();
    assert!(s.starts_with(&format!("<{}>adiós {n} ", n * 2)), "{s}");
    // Una variable de antes del bucle que no existía cuando se entró en él.
    p.applied("var n = 0;", "var n = 0; let extra = \"e\";");
    p.kept("Print(\"{text}", "Print(\"{extra}{text}", "`extra`");
    assert!(p.ask("a").starts_with('<'));
    p.applied("Print(\"{extra}{text}", "Print(\"[]{text}");
    assert!(p.ask("a").starts_with("[]<"));
    p.end();
}
impl Live {
    /// Con el cambio anterior el programa no compilaba: este lo arregla.
    fn waits_not(&mut self, from: &str, to: &str) { assert!(self.status.contains("\"invalid\""), "{}", self.status); self.applied(from, to); }
}

#[test]
fn what_does_not_fit_leaves_the_old_program() {
    let mut p = Live::start("rechazos", COUNTER);
    p.ask("a");
    p.refused("fn Step(n: view I64)", "fn Step(n: view I64, by: view I64 = 1)", "signature_changed");
    assert!(p.status.contains("\"changed_fields\":[\"signature\"]"), "{}", p.status);
    p.src = COUNTER.into();
    p.refused("no_suspend, no_alloc", "no_suspend", "contracts_changed");
    p.src = COUNTER.into();
    p.refused("y: I64;", "y: I64; z: I64;", "frame_layout_changed");
    p.src = COUNTER.into();
    p.refused("struct Point { x: I64; y: I64; }", "", "declaration_removed");
    p.src = COUNTER.into();
    p.refused("greeting: String = comptime \"hola\"", "greeting: I64 = comptime 5", "signature_changed");
    p.src = COUNTER.into();
    p.refused("fn Main", "trait Named { fn Name(self: view) -> String; }\nfn Main", "trait_reload_unsupported");
    p.src = COUNTER.into();
    let n = p.edit("n + 1;", "n + \"a\";");
    assert!(n.contains("\"invalid\"") && n.contains("NX-E0102"), "{n}");
    p.src = COUNTER.into();
    // Un contrato que deja de cumplirse no compila.
    let n = p.edit("n + 1;", "\"{n}\".Len();");
    assert!(n.contains("\"invalid\""), "{n}");
    assert!(p.ask("a").starts_with("hola "));
    p.src = COUNTER.into();
    p.applied("n + 1;", "n + 2;");
    p.end();
}

const TASKS: &str = r#"use std.console;
use std.task;
use std.fs;

fn Tag(n: view I64) -> String { return "a{n}"; }
gen fn Count(top: view I64) -> I64 { var i = 0; while i < top { i = i + 1; yield i; } }
async fn Bell() { while true { await task.Sleep(1000000); } }
async fn Slow(n: move I64) -> I64 { await task.Sleep(1); return n; }
async fn Serve() {
    var turns = 0;
    let held = "guardado";
    while true {
        turns = turns + 1;
        let r = await Slow(turns);
        match console.ReadLine() {
            Ok(Some(line)) => { Print("{Tag(r)} {held} {line}"); }
            _ => { break; }
        }
    }
    Print("fin {turns > 0}");
}
async fn Both() {
    region r(capacity: 0) {
        let bell = r.Spawn(Bell());
        await Serve();
        r.RequestCancel(bell);
    }
}
fn Main() { task.Run(Both()); }
"#;

/// Una tarea que no acaba: la función a la que llama, la tarea misma en su bucle, y otra que siempre está a medias.
#[test]
fn tasks_go_on_with_the_new_code() {
    let mut p = Live::start("tareas", TASKS);
    assert_eq!(p.ask("x"), "a1 guardado x");
    p.applied("\"a{n}\"", "\"b{n}\"");
    assert!(p.ask("x").starts_with('b'));
    p.applied("{held} {line}\"", "{held}, {line}\"");
    assert!(p.ask("x").ends_with(" guardado, x"));
    p.applied("return n; }\nasync", "return n + 1000; }\nasync");
    let n: i64 = p.ask("x")[1..].split(' ').next().unwrap().parse().unwrap();
    assert!(n > 1000);
    // Esta duerme siempre: cambiará cuando despierte, y no estorba a los demás cambios.
    p.applied("Sleep(1000000)", "Sleep(2000000)");
    p.applied("\"b{n}\"", "\"c{n}\"");
    assert!(p.ask("x").starts_with('c'));
    // Un comentario no cambia nada de lo que se ejecuta.
    assert!(p.edit("fn Main", "// nada\nfn Main").contains("\"unchanged\""));
    assert_eq!(p.end(), ["fin true"]);
}

const LOANS: &str = r#"use std.console;
use std.net;
struct Log { text: String; n: I64; }
fn Shown(l: view Log) -> String { return "{l.text}{l.n}"; }
fn Double(x: view I64) -> I64 { return x * 2; }
gen fn Upto(top: view I64) -> I64 { var i = 0; while i < top { i = i + 1; yield i; } }
fn Loop(log: edit Log, items: edit List<I64>) -> Result<I64, I64> {
    var s: Slice<I64> = edit items[0..<2];
    let door = net.Listen("127.0.0.1:0")?;
    let port = door.Port();
    while true {
        match console.ReadLine() {
            Ok(Some(line)) => {
                log.n = log.n + 1;
                s[0] = s[0] + 1;
                Print("{Shown(log)} {s[0]} {Double(s[1])} {door.Port() == port}");
            }
            _ => { break; }
        }
    }
    return Ok(s[0]);
}
fn Main() -> Result<(), I64> {
    var log = Log("n", 0);
    var items = [10, 20, 30];
    let r = Loop(edit log, edit items)?;
    Print("fin {r - 10 == log.n} {items[0] == r}");
    return Ok(());
}
"#;

/// Dentro de un bucle con una vista que cambia una lista, un parámetro `edit` y un puerto abierto.
#[test]
fn loans_and_open_resources_cross_a_change() {
    let mut p = Live::start("prestamos", LOANS);
    assert_eq!(p.ask("x"), "n1 11 40 true");
    p.applied("x * 2", "x * 3");
    assert!(p.ask("x").ends_with(" 60 true"));
    p.applied("{Shown(log)} {s[0]}", "{Shown(log)}, {s[0]}");
    p.applied("s[0] = s[0] + 1;", "let old = s[0]; s[0] = old + 1;");
    assert!(p.ask("x").contains(", "));
    // Sin esa variable nadie cerraría el puerto.
    p.edit("{door.Port() == port}", "true");
    p.kept("    let door = net.Listen(\"127.0.0.1:0\")?;\n    let port = door.Port();\n", "", "`door`");
    assert_eq!(p.end(), ["fin true true"]);
}

/// Cada hilo pasa al programa nuevo por su cuenta.
#[test]
fn a_program_with_several_threads_changes_too() {
    let mut p = Live::start("hilos", r#"use std.console;
use std.task;
async fn Part(from: move I64) -> I64 {
    var sum = 0;
    for i in from..<from + 2000 { sum = sum + i % 7; }
    return sum;
}
async fn All() -> I64 {
    var sum = 0;
    region r(capacity: 0, executor: migrable) {
        var hands: List<TaskHandle<I64>> = [];
        for i in 0..<8 { edit hands.Push(r.Spawn(Part(i * 2000))); }
        for x in await task.All(move hands) { match x { Completed(n) => { sum = sum + n; }, Cancelled => {} } }
    }
    return sum;
}
fn Main() {
    while true { match console.ReadLine() { Ok(Some(line)) => { Print("{task.Run(All())}"); }, _ => { return; } } }
}
"#);
    let sum = |by: i64| (0..16000).map(|i| i % by).sum::<i64>().to_string();
    assert_eq!(p.ask("x"), sum(7));
    p.applied("i % 7", "i % 5");
    assert_eq!(p.ask("x"), sum(5));
    p.end();
}

/// Varios hilos con tareas que no acaban, mientras el código cambia muchas veces: cada una sigue en la función nueva con lo que llevaba.
#[test]
fn endless_tasks_on_several_threads_take_every_change() {
    let mut p = Live::start("servidor", r#"use std.console;
use std.task;
struct Seen { mark: I64; turns: I64; }
fn Mark() -> I64 { return 0; }
fn Note(all: view task.Mutex<List<Seen>>, me: view I64, mark: view I64, turns: view I64) {
    with all.Lock() as l { l[me].mark = mark; l[me].turns = turns; }
}
async fn Worker(all: move task.Mutex<List<Seen>>, me: move I64) {
    var turns = 0;
    while true {
        turns = turns + 1;
        Note(all, me, Mark() * 10 + 0, turns);
        await task.Sleep(1);
    }
}
async fn Reader(all: move task.Mutex<List<Seen>>) {
    while true { match console.ReadLine() {
        Ok(Some(line)) => { var text = ""; var least = 1000000; with all.Lock() as l { for s in l { text = "{text} {s.mark}"; if s.turns < least { least = s.turns; } } } Print("{least}{text}"); }
        _ => { return; }
    } }
}
async fn All() {
    var start: List<Seen> = [];
    for i in 0..<6 { edit start.Push(Seen(0, 0)); }
    let all = task.NewMutex(move start);
    region r(capacity: 0, executor: migrable) {
        var hands: List<TaskHandle<()>> = [];
        for i in 0..<6 { edit hands.Push(r.Spawn(Worker(all, i))); }
        await Reader(all);
        for h in hands { r.RequestCancel(h); }
    }
}
fn Main() { task.Run(All()); }
"#);
    p.ask("x");
    let mut turns = 0;
    for n in 1..=12 {
        let (from, to) = if n % 2 == 1 { (format!("return {}; }}\nfn Note", n - 1), format!("return {}; }}\nfn Note", n + 1)) } else { (format!("* 10 + {}", n - 2), format!("* 10 + {n}")) };
        p.applied(&from, &to);
        let want = format!(" {}", (n + n % 2) * 10 + n - n % 2).repeat(6);
        let end = Instant::now() + LONG;
        loop {
            let s = p.ask("x");
            let (least, marks) = s.split_at(s.find(' ').unwrap());
            if marks == want { let least: i64 = least.parse().unwrap(); assert!(least >= turns); turns = least; break; }
            assert!(Instant::now() < end, "{s} en vez de {want}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(turns > 12);
    p.end();
}

/// Una llamada parada en un `await` cuya función ha cambiado, con otras variables: al cancelarla se suelta lo que tenía, y se cierra una vez.
#[test]
fn a_changed_task_is_dropped_as_it_was() {
    let mut p = Live::start("cancelar", r#"use std.console;
use std.task;
struct Door { name: String; }
impl Resource for Door { fn Close(self: edit) { Print("cierra {self.name}"); } }
async fn Held(n: move I64) {
    let first = "uno {n}";
    let door = Door("puerta {n}");
    await task.Sleep(1000000);
    Print("{first} {door.name}");
}
async fn All() {
    var turn = 0;
    Print("listo");
    while true {
        match console.ReadLine() { Ok(Some(line)) => {
            turn = turn + 1;
            region r(capacity: 0) {
                let h = r.Spawn(Held(turn));
                await task.Sleep(1);
                match console.ReadLine() { Ok(Some(x)) => { Print("dentro {x}"); }, _ => {} }
                r.RequestCancel(h);
            }
            Print("fuera {line}");
        }, _ => { break; } }
    }
}
fn Main() { task.Run(All()); }
"#);
    assert_eq!(p.ask("a"), "listo");
    let n = p.edit("let first = \"uno {n}\";\n    let door", "let list = [n, n]; let more = 1.5; let door");
    assert!(n.contains("\"invalid\""), "{n}");
    let n = p.edit("Print(\"{first} {door.name}\")", "Print(\"{list} {more} {door.name}\")");
    assert!(n.contains("\"applied\""), "{n}");
    for want in ["dentro b", "cierra puerta 1", "fuera a"] { if want.starts_with('d') { p.send("b"); } assert_eq!(p.out.recv_timeout(LONG).unwrap(), want); }
    p.send("a");
    for want in ["dentro b", "cierra puerta 2", "fuera a"] { if want.starts_with('d') { p.send("b"); } assert_eq!(p.out.recv_timeout(LONG).unwrap(), want); }
    p.end();
}

/// Un cambio usa por primera vez funciones de la biblioteca de C que el ejecutable no lleva: van con el cambio, si no guardan nada entre llamadas.
#[test]
fn an_executable_gets_new_library_functions() {
    NATIVE.set(true);
    let mut p = Live::start("funciones", &COUNTER.replace("use std.console;", "use std.console;\nuse std.fs;\nuse std.math;\nuse std.task;"));
    assert_eq!(p.ask("a"), "hola 1 1 1");
    std::fs::write(p.dir.join("dato.txt"), "leído").unwrap();
    p.applied("n = Step(n);", "n = Step(n); match fs.ReadText(\"dato.txt\") { Ok(t) => { Print(\"{t} {math.Sqrt(2.25)} {line.ToUpper()}\"); }, Err(e) => { Print(\"error {e}\"); } }");
    assert_eq!(p.ask("ñu"), "leído 1.5 ÑU");
    p.out.recv_timeout(LONG).unwrap();
    // El reparto de tareas sí guarda.
    let n = p.edit("n + 1;", "n + 1; }\nasync fn Wait() { await task.Sleep(1); }\nfn Other() { task.Run(Wait());");
    assert!(n.contains("\"applied\""), "{n}");
    let n = p.edit("edit seen.Push(line);", "edit seen.Push(line); Other();");
    assert!(n.contains("\"restart\"") && n.contains("task_"), "{n}");
    assert_eq!(p.ask("b"), "leído 1.5 B");
    p.out.recv_timeout(LONG).unwrap();
    p.end();
}

/// En otro equipo, o sin lo que dejó `nexo build`, un ejecutable no mira nada.
#[test]
fn an_executable_alone_never_changes() {
    NATIVE.set(true);
    let dir = std::env::temp_dir().join(format!("nexo-recarga-solo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.n"), COUNTER).unwrap();
    let mut c = start(&dir);
    std::fs::remove_dir_all(dir.join("cache/vivo")).unwrap();
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut input, out, notes) = (child.stdin.take().unwrap(), lines(child.stdout.take().unwrap()), lines(child.stderr.take().unwrap()));
    writeln!(input, "a").unwrap();
    assert_eq!(out.recv_timeout(LONG).unwrap(), "hola 1 1 1");
    std::fs::write(dir.join("p.n"), COUNTER.replace("hola", "adiós")).unwrap();
    std::thread::sleep(Duration::from_millis(600));
    writeln!(input, "a").unwrap();
    assert_eq!(out.recv_timeout(LONG).unwrap(), "hola 2 2 1");
    drop(input);
    assert!(child.wait().unwrap().success());
    assert_eq!(notes.iter().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Con una librería de C, que tiene su propio estado: sigue siendo una sola, y también cambia la closure a la que llama.
#[test]
fn a_c_library_stays_while_the_code_changes() {
    let main = r#"use std.console;
@link("cuenta.c") unsafe mod lib;
fn Main() {
    let extra = 5;
    lib.Avisa(fn [copy extra](x: view I32) { Print("aviso {x} {extra}"); });
    while true {
        match console.ReadLine() {
            Ok(Some(line)) => { lib.Llama(); Print("n {lib.Suma(1)} {line}"); }
            _ => { break; }
        }
    }
}
"#;
    let lib = "@extern(\"suma\") pub fn Suma(x: view I32) -> I32 with unrestricted;\n@extern(\"llama\") pub fn Llama() with unrestricted;\n@extern(\"avisa\") pub fn Avisa<F: CallMut(view I32) -> () with { create(unrestricted), copy(unrestricted), call(unrestricted), drop(unrestricted) }>(f: move F) with unrestricted;\n";
    let c = "static int n; static void (*f)(int, void*); static void* u;\nint suma(int x) { return n += x; }\nint resta(int x) { return n -= x; }\nvoid avisa(void (*g)(int, void*), void* v) { f = g; u = v; }\nvoid llama(void) { if (f) f(n, u); }\n";
    for native in [false, true] {
        NATIVE.set(native);
        let mut p = Live::with("libreria", main, &[("lib.n", lib), ("cuenta.c", c)]);
        p.send("a");
        assert_eq!([p.line(), p.line()], ["aviso 0 5", "n 1 a"]);
        assert!(p.edit("\"n {", "\"m {").contains("\"applied\""));
        p.send("b");
        assert_eq!([p.line(), p.line()], ["aviso 1 5", "n 2 b"]);
        p.send("c");
        assert_eq!([p.line(), p.line()], ["aviso 2 5", "m 3 c"]);
        assert!(p.edit("\"aviso {x}", "\"dice {x + 1}").contains("\"applied\""));
        p.send("d");
        assert_eq!([p.line(), p.line()], ["dice 4 5", "m 4 d"]);
        std::fs::write(p.dir.join("lib.n"), format!("{lib}@extern(\"resta\") pub fn Resta(x: view I32) -> I32 with unrestricted;\n")).unwrap();
        let n = p.edit("lib.Suma(1)", "lib.Resta(1)");
        assert!(n.contains("\"restart\"") && n.contains("resta"), "{n}");
        p.send("e");
        assert_eq!([p.line(), p.line()], ["dice 5 5", "m 5 e"]);
        p.end();
    }
}

/// Sin cambiar nada, un ejecutable que se puede recargar hace lo mismo que `nexo run`, con los programas del repositorio que tienen escrita su salida.
#[test]
fn every_program_runs_the_same() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all: Vec<PathBuf> = ["ejemplos", "tests/programas"].iter().flat_map(|d| std::fs::read_dir(root.join(d)).unwrap().flatten().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "n") && p.with_extension("out").exists()).collect();
    all.sort();
    assert!(all.len() > 30);
    let (next, bad) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let Some(p) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { return };
        let side = |e: &str| std::fs::read(p.with_extension(e)).unwrap_or_default();
        let args: Vec<String> = String::from_utf8(side("args")).unwrap().lines().map(|a| a.replace("{dir}", &p.parent().unwrap().to_string_lossy())).collect();
        let run = |native: bool| {
            let dir = std::env::temp_dir().join(format!("nexo-igual-{}-{}-{native}", std::process::id(), p.file_stem().unwrap().to_string_lossy()));
            std::fs::create_dir_all(&dir).unwrap();
            let nexo = env!("CARGO_BIN_EXE_nexo");
            let mut c = if native {
                let o = Command::new(nexo).arg("build").arg(p).arg("-o").arg(dir.join("p.exe")).env("NEXO_CACHE", dir.join("cache")).output().unwrap();
                if !o.status.success() { return (None, String::new(), String::from_utf8_lossy(&o.stderr).into_owned()); }
                let mut c = Command::new(dir.join("p.exe"));
                c.env("NEXO_CACHE", dir.join("cache"));
                c
            } else { let mut c = Command::new(nexo); c.arg("run").arg(p); c };
            if p.with_extension("env.json").exists() { c.env("NEXO_MOCK_ENV", p.with_extension("env.json")); }
            let mut c = c.args(&args).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let _ = c.stdin.take().unwrap().write_all(&side("in"));
            let o = c.wait_with_output().unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
        };
        let (a, b) = (run(false), run(true));
        if a != b { bad.lock().unwrap().push(format!("{}: {:.600?}\n{:.600?}", p.display(), a, b)); }
    }); });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

/// `--no-hot`: no mira los archivos.
#[test]
fn it_can_be_turned_off() {
    let dir = std::env::temp_dir().join(format!("nexo-recarga-no-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.n"), COUNTER).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_nexo")).args(["run", "--no-hot", "p.n"]).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut input, out) = (child.stdin.take().unwrap(), lines(child.stdout.take().unwrap()));
    writeln!(input, "a").unwrap();
    assert_eq!(out.recv_timeout(LONG).unwrap(), "hola 1 1 1");
    std::fs::write(dir.join("p.n"), COUNTER.replace("hola", "adiós")).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    writeln!(input, "a").unwrap();
    assert_eq!(out.recv_timeout(LONG).unwrap(), "hola 2 2 1");
    drop(input);
    assert!(child.wait().unwrap().success());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// D17 R46: después de cada cambio al azar, el programa en marcha hace lo mismo que uno recién abierto con el código nuevo. La orden `r` pone
/// las variables como al principio, y así los dos parten del mismo estado.
#[test]
fn random_changes_match_a_clean_start() {
    let more: u64 = std::env::var("NEXO_SEMILLA").map_or(0, |s| s.parse().unwrap());
    let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ more.wrapping_mul(0x2545_F491_4F6C_DD1D);
    let mut dice = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    // Trozos del cuerpo del bucle: con textos, listas, closures, otro bucle, un `match` y llamadas.
    let pool = [
        "n = Step(n, line.ScalarLen());", "text = \"{text}{line}\".Keep(12);", "edit list.Push(n % 10);", "for x in list { n = n + x; }",
        "let part = list[0..<list.Len() / 2]; n = n + part.Len();", "let own = \"<{text}>\"; text = own.Replace(\"a\", \"bb\").Keep(9);",
        "let by = n; let add = fn [view by](x: view I64) -> I64 { return x + by; }; n = add(3) % 1000;", "match line.IndexOf(\"a\") { Some(i) => { n = n + i; }, None => { text = line; } }",
        "var k = 0; while k < 3 { k = k + 1; edit list.Push(k * n % 7); }", "if list.Len() > 20 { list = [n % 5]; }", "for name in names { text = \"{name}{text}\".Keep(10); }",
        "for i in Count(3) { n = n + i; }",
    ];
    let steps = ["n + by", "n * 3 % 1009 + by", "n - by * 2", "if n > 50 then n / 2 else n + 7"];
    let keeps = ["self.PadEnd(1).Words()[0]", "self.ToUpper()"];
    let program = |dice: &mut dyn FnMut(usize) -> usize| {
        let body: String = (0..2 + dice(5)).map(|_| format!("                {{ {} }}\n", pool[dice(pool.len())])).collect();
        format!(r#"use std.console;
const names: List<String> = comptime ["{}", "o"];
fn Step(n: view I64, by: view I64) -> I64 {{ return {}; }}
gen fn Count(top: view I64) -> I64 {{ var i = {}; while i < top {{ i = i + 1; yield i; }} }}
extend String {{ fn Keep(self: view, most: view I64) -> String {{ if self.ScalarLen() <= most {{ return self; }} let kept = {}; return "{{kept.ByteLen()}}"; }} }}
fn Main() {{
    var n = 0;
    var text = "";
    var list: List<I64> = [];
    while true {{
        match console.ReadLine() {{
            Ok(Some(line)) => {{
                if line == "r" {{ n = 1; text = "ñ"; list = [4, 5]; }} else {{
{body}                }}
                Print("{{n}} {{text}} {{list}}");
            }},
            _ => {{ break; }}
        }}
    }}
}}
"#, ["ana", "eva", "un nombre bastante más largo"][dice(3)], steps[dice(steps.len())], dice(2), keeps[dice(keeps.len())])
    };
    let mut p = Live::start("azar", &program(&mut dice));
    p.ask("r");
    let mut entered = 0;
    for _ in 0..12 {
        let next = program(&mut dice);
        if next == p.src { continue; }
        let old = p.src.clone();
        let said = p.edit(&old, &next);
        assert!(said.contains("\"applied\""), "{said}\n--- antes\n{old}\n--- después\n{next}");
        p.ask("banana");
        entered += 1;
        let mut clean = Live::start("limpio", &next);
        for line in ["r", "hola", "casa azul", "x", "", "banana", "zz"] {
            let (a, b) = (p.ask(line), clean.ask(line));
            assert_eq!(a, b, "con {line}\n--- antes\n{old}\n--- después\n{next}");
        }
        clean.end();
    }
    assert!(entered > 8);
    p.end();
}
