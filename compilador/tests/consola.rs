//! `nexo repl`. Lo principal: escribir un programa sentencia a sentencia da lo mismo que ejecutarlo.
use nexo::{check, interp, parse, repl, rt::Host, session::Session};
use std::cell::RefCell;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Las dos salidas juntas, en el orden en que se escriben.
#[derive(Clone, Default)]
struct Screen(Rc<RefCell<Vec<u8>>>);
impl Write for Screen {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.borrow_mut().extend(b); Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
impl Screen {
    fn host(&self, input: Vec<u8>) -> Host { Host::with_streams(Box::new(Cursor::new(input)), Box::new(self.clone()), Box::new(self.clone()), vec![]) }
    fn text(&self) -> String { String::from_utf8_lossy(&self.0.borrow()).into_owned() }
}
#[allow(dead_code)]
fn talk(input: &str) -> String {
    let s = Screen::default();
    assert_eq!(repl::run(&mut s.host(input.into()), false), 0);
    s.text()
}

fn programs(dir: &str, out: &mut Vec<PathBuf>) {
    let mut all: Vec<_> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort();
    out.extend(all.into_iter().filter(|p| p.extension().is_some_and(|x| x == "n")));
}

#[test]
fn entry_by_entry_is_the_same_as_running() {
    let mut all = vec![];
    for d in ["tests/programas", "tests/compatibilidad/0.1", "contrato/valido", "tests/biblioteca", "ejemplos"] { programs(d, &mut all); }
    let (mut count, mut entries, mut wrong) = (0, 0, vec![]);
    for path in all {
        let name = path.to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&path).unwrap().replace('\r', "");
        let src = src.trim_start_matches('\u{feff}');
        let Ok(program) = check::compile(&name, src, true) else { continue };
        if !program.foreign.is_empty() || src.contains("std.time") || src.contains("std.random") || src.contains("std.net") || src.contains("std.http") { continue; }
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
