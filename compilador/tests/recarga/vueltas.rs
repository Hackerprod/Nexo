//! Programas a los que se les cambia un tipo una y otra vez, cada vez otro, mientras les siguen llegando líneas.
use super::live::Live;
use std::time::Duration;

/// Cuatro tareas entre hilos que cambian sus valores, y otra que lee las líneas.
pub const SHARED: &str = "use std.console;
use std.reload;
use std.task;
struct N { v: I64; n: String; }
async fn Suma(all: move task.Mutex<List<N>>, me: move I64) {
    var mio = N(me, \"tarea {me} con un nombre que no cabe en el valor\");
    while mio.v < 1000000 { mio.v += 1; with all.Lock() as l { l[me].v = mio.v; l[me].n = mio.n; } await task.Sleep(1); with all.Lock() as l { if l[me].v < 0 { return; } } }
}
async fn Lector(all: view task.Mutex<List<N>>) {
    while true { match console.ReadLine() {
        Ok(Some(line)) => { var ok = true; with all.Lock() as l { for x in l { if x.v < 0 { ok = false; } } } Print(\"{ok} {line}\"); }
        _ => { with all.Lock() as l { for i in 0..<Len(l) { l[i].v = -1; } } return; }
    } await task.Sleep(1); }
}
async fn Todo() {
    var start: List<N> = [];
    for i in 0..<4 { edit start.Push(N(i, \"{i}\")); }
    let all = task.NewMutex(move start);
    region r(capacity: 0, executor: migrable) {
        var hands: List<TaskHandle<()>> = [];
        for i in 0..<4 { edit hands.Push(r.Spawn(Suma(all, i))); }
        await Lector(all);
        for h in hands { r.RequestCancel(h); }
    }
}
fn Main() { task.Run(Todo()); Print(\"fin\"); }
";
/// Lo mismo sin hilos.
pub const ALONE: &str = "use std.console;
use std.reload;
struct N { v: I64; n: String; }
fn Main() {
    var all: List<N> = [];
    for i in 0..<5000 { edit all.Push(N(i, \"el valor número {i}\")); }
    while true { match console.ReadLine() {
        Ok(Some(line)) => { Print(\"{all[line.ByteLen()].n.ByteLen() > 0} {line}\"); }
        _ => { break; }
    } }
    Print(\"fin\");
}
";

/// Lo mismo con `N` de otra forma: gana un campo o lo pierde.
fn turned(old: &str, turn: usize) -> String {
    let more = turn % 2 == 0;
    let (few, all) = ("v: I64; n: String;", "v: I64; n: String; z: String;");
    let (a, b, up) = if more { (few, all, "Ok(N(old.v, old.n, \"{old.n}.\"))") } else { (all, few, "Ok(N(old.v, \"{old.n}{old.z}\"))") };
    let (head, rest) = (&old[..old.find("struct ").unwrap()], &old[old.find("async fn Suma").or_else(|| old.find("fn Main")).unwrap()..]);
    let rest = if more { ["en el valor\")", "\"{i}\")", "número {i}\")"].iter().fold(rest.to_owned(), |s, x| s.replace(x, &format!("{}, \"\")", &x[..x.len() - 1]))) } else { rest.replace(", \"\")", ")") };
    format!("{head}struct NV{turn} {{ {a} }}\nstruct N {{ {b} }}\nimpl reload.Upgrade<NV{turn}> for N {{ fn Upgrade(old: view NV{turn}) -> Result<N, String> with no_block, no_suspend, no_io {{ return {up}; }} }}\n{rest}")
}
/// `n` cambios seguidos, con doscientas líneas en cada uno: entran todos, no se pierde ninguna línea, y acaba.
pub fn turns(name: &str, src: &str, n: usize) -> Vec<String> {
    let mut p = Live::start(name, src);
    p.ask("a");
    for turn in 0..n {
        for _ in 0..200 { p.send("b"); }
        let old = p.src.clone();
        let said = p.edit(&old, &turned(&old, turn));
        assert!(said.contains("\"applied\"") && said.contains("\"converted\""), "{name} {turn}: {said} {:?}", std::iter::from_fn(|| p.notes.recv_timeout(Duration::from_secs(2)).ok()).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..200 * n { assert_eq!(p.line(), "true b"); }
    p.end()
}
