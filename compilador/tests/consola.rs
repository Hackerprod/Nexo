//! `nexo repl`. Lo principal: escribir un programa sentencia a sentencia da lo mismo que ejecutarlo.
use nexo::{check, interp, parse, repl, rt::Host, session::Session};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Las dos salidas juntas, en el orden en que se escriben.
#[derive(Clone, Default)]
struct Screen(Arc<Mutex<Vec<u8>>>);
impl Write for Screen {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.lock().unwrap().extend(b); Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
impl Screen {
    fn host(&self, input: Vec<u8>) -> Host { Host::with_streams(Box::new(Cursor::new(input)), Box::new(self.clone()), Box::new(self.clone()), vec![]) }
    fn text(&self) -> String { String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned() }
}
/// Lo que se ve en la pantalla al escribir `input`, con lo escrito incluido y sin el saludo.
fn talk(input: &str) -> String {
    let s = Screen::default();
    assert_eq!(repl::run(&mut s.host(input.into()), true, None), 0);
    let shown = s.text().split_once('\n').unwrap().1.to_owned();
    let mut typed = input.lines();
    let mut out = String::new();
    let mut rest = shown.as_str();
    // Lo que lee el programa con `ReadLine` no lleva delante ningún indicador: no se ve aquí.
    while let Some((at, mark)) = ["nexo> ", "  ... "].into_iter().filter_map(|m| rest.find(m).map(|i| (i, m))).min() {
        out += &rest[..at + mark.len()];
        rest = &rest[at + mark.len()..];
        match typed.next() { Some(l) => { out += l; out.push('\n'); } None => break }
    }
    out.truncate(out.trim_end_matches("nexo> ").len());
    out + rest.strip_prefix('\n').unwrap_or(rest)
}
/// Lo escrito en una sesión copiada de la pantalla.
fn typed(session: &str) -> String {
    session.lines().filter_map(|l| l.strip_prefix("nexo> ").or_else(|| l.strip_prefix("  ... ")).or(match l { "nexo>" | "  ..." => Some(""), _ => None })).fold(String::new(), |o, l| o + l + "\n")
}

/// `tests/consola/*.txt` son sesiones tal como se ven. Con `NEXO_CONSOLA=escribir` se vuelven a
/// copiar de la pantalla: mira el diff antes de darlas por buenas.
#[test]
fn sessions_look_the_same() { deep(compare_sessions); }
fn compare_sessions() {
    let mut wrong = vec![];
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/consola");
    let mut all: Vec<(String, String, Option<PathBuf>)> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .map(|p| (p.display().to_string(), std::fs::read_to_string(&p).unwrap().replace('\r', ""), Some(p))).collect();
    assert!(all.len() >= 6);
    let guide = include_str!("../GUIA.md").replace('\r', "");
    all.extend(guide.split("```consola\n").skip(1).map(|b| ("GUIA.md".to_owned(), b.split("```").next().unwrap().to_owned(), None)));
    for (name, want, path) in all {
        let got = talk(&typed(&want).replace("CARPETA", &folder.to_string_lossy())).replace(&*folder.to_string_lossy(), "CARPETA");
        if got == want { continue; }
        if let Some(p) = path && std::env::var("NEXO_CONSOLA").is_ok_and(|v| v == "escribir") { std::fs::write(p, got).unwrap(); continue; }
        wrong.push(format!("== {name}\n-- se esperaba\n{want}\n-- hay\n{got}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Una línea que lee el programa sale de la misma entrada, en su orden, y sin terminal no hay indicadores.
#[test]
fn the_program_reads_from_the_same_input() {
    use std::process::{Command, Stdio};
    let mut p = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("repl").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    p.stdin.take().unwrap().write_all("\u{feff}use std.console\r\nlet línea = 1\r\nlet l = console.ReadLine()?\r\nÑandú y café\r\nl\r\n1 / 0\r\n2 + 2".as_bytes()).unwrap();
    let o = p.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\r', "");
    assert_eq!(text(o.stdout), "l : Option<String>\nSome(Ñandú y café) : Option<String>\n4 : I64\n");
    assert_eq!(text(o.stderr), "error[NX-E0001]: carácter no válido `í`\n  --> entrada 2:1:6\n  |\n1 | let línea = 1\n  |      ^\n  = ayuda: los nombres llevan letras sin acento, números y `_`\nfallo: división por cero en entrada 5:1:1\n");
    assert!(o.status.success());
}

/// Ctrl+C deja lo que se está ejecutando, un bucle o una función que se llama a sí misma, y la sesión sigue con sus variables.
#[test]
fn ctrl_c_stops_only_the_entry() {
    // En Windows se pulsa para toda la consola: la prueba se repite a sí misma en una suya.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if std::env::var_os("NEXO_SOLA").is_none() {
            const CREATE_NEW_CONSOLE: u32 = 0x10;
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["ctrl_c_stops_only_the_entry", "--exact", "--nocapture"]).env("NEXO_SOLA", "1").creation_flags(CREATE_NEW_CONSOLE).output().unwrap();
            assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            return;
        }
    }
    for (busy, at) in [("while true { n += 1; }", "2:1:"), ("fn F(n: view I64) -> I64 { return if n == 0 then 0 else F(n - 1) + F(n - 1); } Print(F(70));", "2:1:")] { interrupted(busy, at); }
}
/// Un teclado: lo que lee el programa, y dónde se escribe lo que se teclea.
#[cfg(unix)]
fn keyboard() -> (std::fs::File, impl FnMut(&str)) {
    use std::os::fd::{AsRawFd, FromRawFd};
    unsafe extern "C" { fn posix_openpt(flags: i32) -> i32; fn grantpt(fd: i32) -> i32; fn unlockpt(fd: i32) -> i32; fn ptsname(fd: i32) -> *const std::ffi::c_char; }
    let hand = unsafe { std::fs::File::from_raw_fd(posix_openpt(2)) };
    assert!(unsafe { grantpt(hand.as_raw_fd()) == 0 && unlockpt(hand.as_raw_fd()) == 0 });
    let name = unsafe { std::ffi::CStr::from_ptr(ptsname(hand.as_raw_fd())) }.to_str().unwrap().to_owned();
    let screen = std::fs::OpenOptions::new().read(true).write(true).open(name).unwrap();
    (screen, move |text| (&hand).write_all(text.as_bytes()).unwrap())
}
#[cfg(windows)]
fn keyboard() -> (std::fs::File, impl FnMut(&str)) {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct Key { kind: u32, down: i32, times: u16, key: u16, scan: u16, letter: u16, control: u32 }
    unsafe extern "system" { fn WriteConsoleInputW(to: *mut std::ffi::c_void, keys: *const Key, n: u32, done: *mut u32) -> i32; }
    let open = || std::fs::OpenOptions::new().read(true).write(true).open("CONIN$").unwrap();
    let hand = open();
    (open(), move |text| {
        let keys: Vec<Key> = text.replace('\n', "\r").encode_utf16().flat_map(|c| [1, 0].map(|down| Key { kind: 1, down, times: 1, key: if c == 13 { 13 } else { 0 }, scan: 0, letter: c, control: 0 })).collect();
        let mut done = 0;
        assert!(unsafe { WriteConsoleInputW(hand.as_raw_handle(), keys.as_ptr(), keys.len() as u32, &mut done) } != 0 && done as usize == keys.len());
    })
}
fn interrupted(busy: &str, at: &str) {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    use std::time::Duration;
    #[cfg(windows)]
    unsafe extern "system" { fn SetConsoleCtrlHandler(what: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32; fn GenerateConsoleCtrlEvent(what: u32, group: u32) -> i32; }
    let (screen, mut types) = keyboard();
    // Que no se atienda se hereda: quien lanza la consola lo atiende, y luego deja de hacerlo para no acabar con ella.
    #[cfg(windows)]
    unsafe { SetConsoleCtrlHandler(None, 0); }
    let mut p = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("repl").stdin(screen).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    #[cfg(windows)]
    unsafe { SetConsoleCtrlHandler(None, 1); }
    let (mut out, mut err, id) = (BufReader::new(p.stdout.take().unwrap()), p.stderr.take().unwrap(), p.id());
    let (done, wait) = std::sync::mpsc::channel::<()>();
    let watch = std::thread::spawn(move || if wait.recv_timeout(Duration::from_secs(60)).is_err() {
        let _ = if cfg!(windows) { Command::new("taskkill").args(["/F", "/PID", &id.to_string()]).status() } else { Command::new("kill").args(["-KILL", &id.to_string()]).status() };
    });
    types("var n = 0\n");
    let mut line = String::new();
    while !line.contains("n : I64") { line.clear(); assert!(out.read_line(&mut line).unwrap() > 0, "no contesta"); }
    types(&format!("{busy}\n"));
    std::thread::sleep(Duration::from_millis(1500));
    #[cfg(unix)]
    assert!(Command::new("kill").args(["-INT", &id.to_string()]).status().unwrap().success());
    #[cfg(windows)]
    assert!(unsafe { GenerateConsoleCtrlEvent(0, 0) } != 0);
    types("n >= 0\n:quit\n");
    let (mut rest, mut said) = (String::new(), String::new());
    out.read_to_string(&mut rest).unwrap();
    err.read_to_string(&mut said).unwrap();
    let code = p.wait().unwrap();
    let _ = done.send(());
    watch.join().unwrap();
    assert!(code.success() && rest.contains("true : Bool") && said.starts_with(&format!("fallo: interrumpido en entrada {at}")), "{busy}: {code}\n{rest}\n{said}");
}

/// Ninguna línea estropeada tira la sesión, y siempre se puede seguir.
#[test]
fn garbage_does_not_end_the_session() { deep(garbage); }
fn garbage() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/consola");
    let lines: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .flat_map(|p| typed(&std::fs::read_to_string(p).unwrap()).lines().filter(|l| !l.starts_with(':')).map(str::to_owned).collect::<Vec<_>>()).collect();
    let mut seed = std::env::var("NEXO_SEMILLA").ok().and_then(|s| s.parse().ok()).unwrap_or(7u64);
    let mut next = |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
    for round in 0..std::env::var("NEXO_FUZZ").ok().and_then(|s| s.parse().ok()).unwrap_or(60) {
        let mut text = String::new();
        for _ in 0..40 {
            let mut l = lines[next(lines.len())].clone();
            if next(3) == 0 && !l.is_empty() {
                let at: Vec<usize> = l.char_indices().map(|c| c.0).collect();
                let (a, b) = (at[next(at.len())], at[next(at.len())]);
                l.replace_range(a.min(b)..a.max(b), ["", "(", "}", "move ", "edit ", "\"", "0"][next(7)]);
            }
            // Que no se quede esperando para siempre.
            if l.contains("while true") { continue; }
            text += &l;
            text += "\n";
        }
        text += ":cancel\n40 + 2\n";
        let shown = talk(&text);
        assert!(shown.contains("nexo> 40 + 2\n42 : I64\n"), "vuelta {round}:\n{text}\n---\n{shown}");
        // Cada recurso se cierra una vez, y ninguno queda abierto.
        let count = |w: &str| { let mut v: Vec<_> = shown.lines().filter_map(|l| l.split(&format!("mock-resource:{w}:")).nth(1)).map(str::to_owned).collect(); v.sort(); v };
        assert_eq!(count("open"), count("close"), "vuelta {round}:\n{text}\n---\n{shown}");
    }
}

fn programs(dir: &str, out: &mut Vec<PathBuf>) {
    let mut all: Vec<_> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort();
    out.extend(all.into_iter().filter(|p| p.extension().is_some_and(|x| x == "n")));
}

/// Con la pila que el programa se da a sí mismo.
fn deep(f: fn()) { std::thread::Builder::new().stack_size(1 << 30).spawn(f).unwrap().join().unwrap(); }

#[test]
fn entry_by_entry_is_the_same_as_running() { deep(compare_all); }
fn compare_all() {
    let mut all = vec![];
    for d in ["tests/programas", "tests/compatibilidad/0.1", "contrato/valido", "tests/biblioteca", "ejemplos"] { programs(d, &mut all); }
    let (mut count, mut entries, mut wrong) = (0, 0, vec![]);
    for path in all {
        let name = path.to_string_lossy().into_owned();
        // Agotar la memoria acaba con el proceso, y aquí está el de las pruebas.
        if name.ends_with("t07_repetir_sin_memoria.n") { continue; }
        let src = std::fs::read_to_string(&path).unwrap().replace('\r', "");
        let src = src.trim_start_matches('\u{feff}');
        let Ok(program) = check::compile(&name, src, true) else { continue };
        if !program.foreign.is_empty() || ["std.time", "std.random", "std.net", "std.http", "Write", "Append(", "Delete"].iter().any(|x| src.contains(x)) { continue; }
        let input = std::fs::read(path.with_extension("in")).unwrap_or_default();
        let run = Screen::default();
        interp::run(&program, &mut run.host(input.clone()));

        // Las declaraciones en una entrada y cada sentencia de `Main` en la suya.
        let decls = parse::parse(0, nexo::lex::lex(0, src).unwrap()).unwrap();
        let main = decls.iter().find_map(|d| match d { nexo::ast::Decl::Fn(f) if f.name.name == "Main" => Some(f), _ => None }).unwrap();
        let body = main.body.as_ref().unwrap();
        // Con `return` a mitad, o un nombre que `Main` tapa a su manera, no hay sentencias sueltas que valgan.
        let text = |s: &nexo::ast::Stmt| &src[s.span.start as usize..s.span.end as usize];
        let (last, rest) = body.stmts.split_last().map_or((None, &body.stmts[..]), |(l, r)| if text(l).starts_with("return") { (Some(l), r) } else { (None, &body.stmts[..]) });
        if rest.iter().any(|s| text(s).contains("return") && !text(s).contains("fn")) || last.is_some_and(|l| text(l).trim_end_matches(';') != "return Ok(())") { continue; }
        let typed = Screen::default();
        let mut host = typed.host(input);
        let mut session = Session::default();
        let mut failed = None;
        let mut whole = vec![src.to_owned()];
        whole.extend(rest.iter().map(|s| { let t = text(s); if t.ends_with(';') || t.ends_with('}') { t.to_owned() } else { format!("{t};") } }));
        for (i, e) in whole.iter().enumerate() {
            entries += 1;
            match session.run(if i == 0 { &name } else { "entrada" }, e, &mut host) {
                Err((files, d)) => { failed = Some(format!("no entra `{e}`:\n{}", nexo::diag::render(&files, &d[0]))); break; }
                Ok(r) => if let Some(f) = r.failure { host.flush(); failed = Some(f.text); break; },
            }
        }
        if failed.is_none() { failed = session.close(&mut host); }
        host.flush();
        drop(host);
        // Lo que la consola dice que no guarda, un trabajo entre dos entradas, no se puede comparar entero: solo lo de antes.
        if failed.as_ref().is_some_and(|f| f.contains("NX-E0006")) && run.text().starts_with(&typed.text()) { continue; }
        // Un fallo cierra cada vez cosas distintas, y su posición ya no es la del archivo.
        let cut = |s: String| s.split("\nfallo: ").next().unwrap().to_owned();
        let (a, b) = (run.text(), typed.text());
        let same = match &failed {
            None => a == b,
            Some(f) => { let head = f.split(" en ").next().unwrap(); a.contains(head) && (cut(format!("\n{a}")).starts_with(&format!("\n{}", b.split("mock-resource:close").next().unwrap())) || a.starts_with(&b)) }
        };
        if !same { wrong.push(format!("== {name}\n-- run\n{a}\n-- consola\n{b}\n-- {failed:?}")); }
        count += 1;
    }
    assert!(wrong.is_empty(), "{} de {count}\n{}", wrong.len(), wrong.join("\n"));
    assert!(count >= 150, "solo {count}");
    eprintln!("{count} programas, {entries} entradas");
}

/// Un trabajo repartido entre hilos que falla no deja nada andando, y la consola sigue.
#[test]
fn threads_that_fail_leave_the_console_alive() {
    let (screen, mut session) = (Screen::default(), Session::default());
    let mut host = screen.host(vec![]);
    let decls = "use std.task;
async fn Partir(a: move I64, b: move I64) -> I64 { for i in 0..<50 { await task.Yield(); } return a / b; }
async fn Siempre() { while true { await task.Yield(); } }
async fn Dos(b: move I64) -> I64 {
    region r(capacity: 0, executor: migrable) {
        let otra = r.Spawn(Siempre());
        let h = r.Spawn(Partir(10, b));
        return match await move h { Completed(n) => { value: n; }, Cancelled => { value: 0; } };
    }
}";
    let mut enter = |e: &str| session.run("entrada", e, &mut host).unwrap_or_else(|(f, d)| panic!("{}", nexo::diag::render(&f, &d[0]))).failure.map(|f| f.text);
    assert_eq!(enter(decls), None);
    for _ in 0..30 {
        assert_eq!(enter("Print(task.Run(Dos(5)));"), None);
        assert!(enter("Print(task.Run(Dos(0)));").is_some_and(|t| t.contains("división por cero")));
    }
    host.flush();
    assert_eq!(screen.text(), "2\n".repeat(30));
}
