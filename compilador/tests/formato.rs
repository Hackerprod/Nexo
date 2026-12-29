//! `nexo fmt`: el programa sigue siendo el mismo, formatear dos veces da igual y no se pierde
//! ningún comentario ni literal. Se prueba con todos los `.n` del repositorio y con esos mismos
//! programas descolocados al azar, también con comentarios entre dos tokens cualesquiera.
//!
//! También, que `--fix-names` y `--add-contracts` no cambian lo que hace (los nombres al azar, en
//! `src/rename.rs`).
//!
//! Y que `--migrate` pone al día un programa de antes de la 0.8 sin tocar lo que no toca.
//!
//! `NEXO_FUZZ=N` cambia cuántas veces se descoloca cada archivo y `NEXO_SEMILLA=N` por dónde empieza.
use nexo::fmt::{self, Fail};
use nexo::lex::{self, Tok, Token};
use nexo::parse;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn here() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    for p in all.map(|e| e.unwrap().path()) {
        if p.is_dir() { if !p.ends_with("target") { walk(&p, out); } } else if p.extension().is_some_and(|x| x == "n") { out.push(p); }
    }
}
/// Todos los programas del repositorio, con saltos de línea de una sola clase.
fn corpus() -> Vec<(PathBuf, String)> {
    let mut paths = vec![];
    for d in ["std", "ejemplos", "contrato", "tests", "../corpus", "../tests", "../docs"] { walk(&here().join(d), &mut paths); }
    paths.sort();
    paths.into_iter().map(|p| { let s = std::fs::read_to_string(&p).unwrap(); (p, s.replace("\r\n", "\n")) }).collect()
}
fn deep<X: Send>(f: impl FnOnce() -> X + Send) -> X {
    std::thread::scope(|s| std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, f).unwrap().join().unwrap())
}
fn folder(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("formato").join(name);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Los comentarios, sin el espacio que lleven al final. Cuenta con el analizador léxico, no con `fmt`.
fn comments(src: &str) -> Vec<String> {
    let (mut out, mut from) = (vec![], 0);
    for t in lex::lex(0, src).unwrap() {
        for l in src[from..t.start as usize].split(['\n', '\r']) { if let Some(i) = l.find("//") { out.push(l[i..].trim_end().to_owned()); } }
        from = t.end as usize;
    }
    out
}
/// Nombres, números, textos y palabras tal como están escritos.
fn words(src: &str) -> Vec<&str> {
    lex::lex(0, src).unwrap().iter().filter(|t| !matches!(t.tok, Tok::Sym(_) | Tok::Eof)).map(|t| &src[t.start as usize..t.end as usize]).filter(|w| *w != "value").collect()
}
fn tree(src: &str) -> Option<String> { Some(fmt::bare(&parse::parse(0, lex::lex(0, src).ok()?).ok()?)) }

/// Lo que se le pide a cada resultado. `None` si el programa no se puede leer.
fn formatted(src: &str) -> Result<Option<String>, String> {
    let before = lex::lex(0, src).and_then(|t| parse::parse(0, t));
    let new = match (fmt::format(0, src), &before) {
        (Ok(n), Ok(_)) => n.text,
        (Err(Fail::Syntax(a)), Err(b)) => return if a == *b { Ok(None) } else { Err("da otro error que el analizador".into()) },
        (Err(Fail::Changed), _) => return Err("no sabe escribirlo".into()),
        _ => return Err("no coincide con el analizador en si es válido".into()),
    };
    let fail = |m: &str| Err(format!("{m}:\n{new}"));
    if tree(&new) != Some(fmt::bare(before.as_ref().unwrap())) { return fail("cambia el programa"); }
    if comments(&new) != comments(src) { return fail("cambia los comentarios"); }
    if words(&new) != words(src) { return fail("cambia nombres o literales"); }
    match fmt::format(0, &new) { Ok(n) if n.text == new => {} _ => return fail("la segunda vez cambia") }
    if new.lines().any(|l| l.ends_with(char::is_whitespace) || l.trim_start_matches(' ').starts_with('\t')) || new.contains("\n\n\n") || new.contains('\r') { return fail("espacios de más"); }
    if !new.is_empty() && (!new.ends_with('\n') || new.ends_with("\n\n") || new.starts_with('\n')) { return fail("mal principio o final"); }
    Ok(Some(new))
}

#[test]
fn every_program_in_the_repository() {
    deep(|| {
        let (mut good, mut bad) = (0, 0);
        for (path, src) in corpus() {
            match formatted(&src) { Ok(Some(_)) => good += 1, Ok(None) => bad += 1, Err(e) => panic!("{}: {e}", path.display()) }
        }
        println!("{good} programas con forma, {bad} con errores de sintaxis");
        assert!(good > 300 && bad > 5, "{good} y {bad}");
    });
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb); z ^ z >> 31 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}

/// El mismo programa con otros espacios y, si `notes`, con comentarios en cualquier sitio.
fn scramble(r: &mut Rng, src: &str, toks: &[Token], notes: usize) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (i, t) in toks.iter().enumerate() {
        let gap = &src[from..t.start as usize];
        if gap.contains("//") || t.tok == Tok::Eof { out.push_str(gap); } else {
            // Una palabra no puede tocar a otra, y `<` pegado o suelto significa cosas distintas.
            let kept = |s: &str| if s.is_empty() { "" } else { " " };
            match r.below(6) {
                0 => out.push_str(["\t ", "   ", "\u{a0}"][r.below(3)]),
                1 if t.nl => out.push_str(["\n", "\r\n", "\n\n\n", "\r", " \n\t\n  "][r.below(5)]),
                1 => out.push_str(["\n", "\r\n\t"][r.below(2)]),
                2 => out.push_str(kept(gap)),
                _ => out.push_str(gap),
            }
            if t.tok == Tok::Sym("<") && gap.is_empty() { out.truncate(out.trim_end().len()); }
            if r.below(100) < notes { out.push_str(&[format!(" // nota {i} \t\n"), format!("\n  //nota {i}\r\n"), format!("\n\n/// nota {i}\n\n//\n")][r.below(3)]); }
        }
        out.push_str(&src[t.start as usize..t.end as usize]);
        from = t.end as usize;
    }
    out
}

#[test]
fn scrambled_programs() {
    let get = |n: &str, d: u64| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (times, seed) = (get("NEXO_FUZZ", 6), get("NEXO_SEMILLA", 0));
    let all = corpus();
    let (mut same, mut other) = (0, 0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let counts: Vec<(usize, usize)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads).map(|k| {
            let all = &all;
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, move || {
                let (mut same, mut other) = (0, 0);
                for (i, (path, src)) in all.iter().enumerate().filter(|(i, _)| i % threads == k) {
                    let (Some(before), Ok(toks)) = (tree(src), lex::lex(0, src)) else { continue };
                    let plain = comments(src).is_empty().then(|| fmt::format(0, src).ok().unwrap().text.replace("\n\n", "\n"));
                    for n in 0..times {
                        let mut r = Rng((seed + n) << 20 | i as u64);
                        let notes = [0, 2, 15, 60][r.below(4)];
                        let text = scramble(&mut r, src, &toks, notes);
                        let new = match formatted(&text) { Ok(Some(new)) => new, Ok(None) => { other += 1; continue } Err(e) => panic!("{} semilla {}: {e}\n--- de:\n{text}", path.display(), seed + n) };
                        // Un salto de línea de más puede cambiar el programa; si no, la forma es una sola.
                        if tree(&text).as_ref() != Some(&before) { other += 1; continue; }
                        same += 1;
                        if notes == 0 && let Some(plain) = &plain { assert_eq!(new.replace("\n\n", "\n"), *plain, "{} semilla {}: dos formas para el mismo programa\n--- de:\n{text}", path.display(), seed + n); }
                    }
                }
                (same, other)
            }).unwrap()
        }).collect();
        work.into_iter().map(|w| w.join().unwrap()).collect()
    });
    for (a, b) in counts { same += a; other += b; }
    println!("{same} descolocados que son el mismo programa, {other} que ya no");
    assert!(same > other / 4 && same > 100, "{same} y {other}");
}

fn nexo(args: &[&str], dir: &Path) -> Output { Command::new(NEXO).args(args).current_dir(dir).stdin(std::process::Stdio::null()).output().unwrap() }
fn text(b: &[u8]) -> String { String::from_utf8_lossy(b).replace('\r', "") }

/// Los programas formateados se ejecutan y hacen lo mismo que los originales.
#[test]
fn formatted_programs_behave_the_same() {
    let dir = folder("ejecutar");
    let mut runs = vec![];
    for kind in ["contrato/valido", "tests/compatibilidad/0.1"] {
        let mut all = vec![];
        walk(&here().join(kind), &mut all);
        for p in all {
            let to = dir.join(p.strip_prefix(here()).unwrap());
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(&p, &to).unwrap();
            let _ = std::fs::copy(p.with_file_name("nexo.toml"), to.with_file_name("nexo.toml"));
            if std::fs::read_to_string(&p).unwrap().contains("fn Main") { runs.push((p, to)); }
        }
    }
    // Lo que leen algunos.
    let keys = dir.join("contrato/certificados");
    std::fs::create_dir_all(&keys).unwrap();
    for f in std::fs::read_dir(here().join("contrato/certificados")).unwrap() { let f = f.unwrap(); std::fs::copy(f.path(), keys.join(f.file_name())).unwrap(); }
    let o = nexo(&["fmt", "."], &dir);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    assert!(runs.len() > 120, "{}", runs.len());
    std::thread::scope(|s| for part in runs.chunks(runs.len().div_ceil(8)) {
        s.spawn(move || for (a, b) in part {
            let run = |p: &Path| { let o = nexo(&["run", p.file_name().unwrap().to_str().unwrap()], p.parent().unwrap()); (text(&o.stdout), o.status.code()) };
            assert_eq!(run(a), run(b), "{}", a.display());
        });
    });
}

fn case(from: &str, to: &str) {
    match fmt::format(0, from) {
        Ok(n) => assert_eq!(n.text, to, "\nde:\n{from}"),
        Err(Fail::Syntax(d)) => panic!("{}\n{from}", d.msg),
        Err(Fail::Changed) => panic!("no sabe escribirlo:\n{from}"),
    }
}

#[test]
fn spaces_and_punctuation() {
    case("struct S{@json( name:\"b\", )a:I64,// uno\n@json(skip)pub C:Option<I64>}", "struct S {\n    @json(name: \"b\")\n    a: I64; // uno\n    @json(skip)\n    pub C: Option<I64>;\n}\n");
    case("", "");
    case("\n\n", "");
    case("// solo\n\n\n\n// notas  ", "// solo\n\n// notas\n");
    case("use std.fs\nuse std.table.{Table,Row as Fila}\n\n\nmod red\n", "use std.fs;\nuse std.table.{Table, Row as Fila};\n\nmod red;\n");
    case("const a:I64=comptime - 5+3*2\nfn F(){}\nfn G(){}", "const a: I64 = comptime -5 + 3 * 2;\n\nfn F() {}\n\nfn G() {}\n");
    case("@derive(Format,Copy) pub struct P<T:Copy and Format,n:I64>{pub X:T,y:List<List<T>>}", "@derive(Format, Copy)\npub struct P<T: Copy and Format, n: I64> {\n    pub X: T;\n    y: List<List<T>>;\n}\n");
    case("enum E{A,B(I64,Bool),}", "enum E {\n    A,\n    B(I64, Bool)\n}\n");
    case("trait T{type Item:Copy;fn F(self:view)->I64;}\nimpl T for I64{type Item=I64;fn F(self:view)->I64{return self;}}",
        "trait T {\n    type Item: Copy;\n    fn F(self: view) -> I64;\n}\n\nimpl T for I64 {\n    type Item = I64;\n    fn F(self: view) -> I64 {\n        return self;\n    }\n}\n");
    case("@link(\"m\") unsafe mod c;\n@close(\"cerrar\") struct Nodo;", "@link(\"m\")\nunsafe mod c;\n@close(\"cerrar\")\nstruct Nodo;\n");
    case("fn F<T>(f:edit T,n:view I64=4)->Result<(),I64> with no_io,no_alloc where T:CallMut(x:view I64)->I64 with{call(no_io,no_block)}{}",
        "fn F<T>(f: edit T, n: view I64 = 4) -> Result<(), I64> with no_io, no_alloc where T: CallMut(x: view I64) -> I64 with {call(no_io, no_block)} {}\n");
    case("type R=B<I64,tamano:-4>\nfn F(){let a:List<I64>=[]\nlet b=a[0]<b and c>d;let f=G<I64>(1);let c:B<List<I64>>=x}\n".replace("=x}", "=x;}").as_str(),
        "type R = B<I64, tamano: -4>;\n\nfn F() {\n    let a: List<I64> = [];\n    let b = a[0] < b and c > d;\n    let f = G<I64>(1);\n    let c: B<List<I64>> = x;\n}\n");
}

#[test]
fn statements_and_expressions() {
    case("fn F(){;;x+=1;;if a{G();}else if not b{}else{H();};while(a){break;}for edit p in 0..<-n{continue}}".replace("continue}", "continue;}").as_str(),
        "fn F() {\n    x += 1;\n    if a {\n        G();\n    } else if not b {} else {\n        H();\n    }\n    while (a) {\n        break;\n    }\n    for edit p in 0..<-n {\n        continue;\n    }\n}\n");
    // Las líneas vacías que separan partes se conservan, de una en una.
    case("fn F(){\n\n\n  A()\n\n\n\n  B()\n  C()\n\n}", "fn F() {\n    A();\n\n    B();\n    C();\n}\n");
    case("fn F(){match x{Some(move n)if n>-3=>{return}\nOtro.Mas(-1,\"a\")=>{},}}".replace("return}", "return;}").as_str(),
        "fn F() {\n    match x {\n        Some(move n) if n > -3 => {\n            return;\n        },\n        Otro.Mas(-1, \"a\") => {}\n    }\n}\n");
    case("fn F(){xs.Map(fn[copy a,edit b](x:view I64)->I64{return a+x;}).Each(fn(x:view){P(x);},1);}",
        "fn F() {\n    xs.Map(fn [copy a, edit b](x: view I64) -> I64 {\n        return a + x;\n    }).Each(fn(x: view) {\n        P(x);\n    }, 1);\n}\n");
    // Los paréntesis y los literales son los escritos, también dentro de un texto.
    case("fn F(){((a))+(b.c)(1)?[007];\"{ a+b }  {{x}}\\t\";(move)(x);move(x);edit x.M();1.50;}",
        "fn F() {\n    ((a)) + (b.c)(1)?[007];\n    \"{ a+b }  {{x}}\\t\";\n    (move)(x);\n    move (x);\n    edit x.M();\n    1.50;\n}\n");
    // Un salto a mitad de una expresión no es su final.
    case("fn F(){let a=b\n.C()\n+ d\nreturn\n}", "fn F() {\n    let a = b.C() + d;\n    return;\n}\n");
}

#[test]
fn branches_that_only_give_a_value() {
    let f = |a: &str, b: &str| case(&format!("fn F(){{let x={a};}}"), &format!("fn F() {{\n    let x = {b};\n}}\n"));
    f("if a then{value:1;}else{value:2;}", "if a then 1 else 2");
    f("if a then{value:if b then 1 else 2;}else 3", "if a then (if b then 1 else 2) else 3");
    f("if a then{value:(match b{_=>{value:1;}});}else 3", "if a then (match b {\n        _ => {\n            value: 1;\n        }\n    }) else 3");
    f("if a then 1 else if b then 2 else 3", "if a then 1 else if b then 2 else 3");
    f("if a then 1 else(if b then 2 else 3)", "if a then 1 else (if b then 2 else 3)");
    // Con un comentario, o si al quitar las llaves se leyera otra cosa, se quedan.
    f("if a then{value:1;//uno\n}else{value:(if b then 2 else 3);}", "if a then {\n        value: 1; //uno\n    } else {\n        value: (if b then 2 else 3);\n    }");
    f("if a then{G();value:1;}else{return;}", "if a then {\n        G();\n        value: 1;\n    } else {\n        return;\n    }");
}

#[test]
fn comments_stay_in_place() {
    case("// arriba\nfn F(){}// cola\n// abajo\nfn G(){}\n// final", "// arriba\nfn F() {} // cola\n\n// abajo\nfn G() {}\n// final\n");
    case("fn F(){}\n// parte\n\n// de G\nfn G(){}", "fn F() {}\n// parte\n\n// de G\nfn G() {}\n");
    case("fn F(){// abre\nA()// uno\n// dos\n;B();// tres\n// cierra\n}", "fn F() { // abre\n    A(); // uno\n    // dos\n    B(); // tres\n    // cierra\n}\n");
    case("fn F(){\n// nada\n}", "fn F() {\n    // nada\n}\n");
    // Una tabla escrita por filas sigue por filas si cada una lleva su comentario.
    case("fn F(){let t=[1,2,// a\n3,4 // b\n,5];}", "fn F() {\n    let t = [\n        1, 2, // a\n        3, 4, // b\n        5\n    ];\n}\n");
    case("fn F(a:view I64,// uno\nb:view I64// dos\n){}", "fn F(\n    a: view I64, // uno\n    b: view I64 // dos\n) {}\n");
    case("fn F(){xs\n// filtra\n.A(fn(x:view){B();})\n// suma\n.C();D();}", "fn F() {\n    xs\n        // filtra\n        .A(fn(x: view) {\n            B();\n        })\n        // suma\n        .C();\n    D();\n}\n");
    case("fn F(){if a// k\nand b{A();}// si\n// no\nelse{B();}}", "fn F() {\n    if a // k\n        and b {\n        A();\n    } // si\n    // no\n    else {\n        B();\n    }\n}\n");
}

#[test]
fn command_line() {
    let dir = folder("orden");
    let put = |n: &str, s: &str| { let p = dir.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, s).unwrap(); p };
    let get = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    // Windows: marca UTF-8 y saltos CRLF a la entrada; a la salida, ni una ni otros.
    put("win.n", "\u{feff}fn Main(){\r\n  Print(\"ñ\") // eñe \r\n}\r\n");
    let bad = "fn Main() {\n  let = 1\n}\n";
    put("mal.n", bad);
    put("dentro/otro.n", "fn F() {}\n");
    put(".oculta/no.n", "fn  F(){}");
    put("nota.txt", "fn  F(){}");
    // `--check` no escribe.
    let o = nexo(&["fmt", "--check", "."], &dir);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o.stdout).contains("win.n") && !text(&o.stdout).contains("otro.n"), "{}", text(&o.stdout));
    assert!(get("win.n").starts_with('\u{feff}'));
    // Un archivo con errores no se toca, da el error de siempre y no impide formatear los demás.
    let o = nexo(&["fmt", "win.n", "mal.n", "dentro"], &dir);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(get("win.n"), "fn Main() {\n    Print(\"ñ\"); // eñe\n}\n");
    assert_eq!(get("mal.n"), bad);
    let usual = text(&nexo(&["check", "mal.n"], &dir).stderr);
    assert!(text(&o.stderr).trim_end() == usual.trim_end().trim_end_matches("1 error").trim_end(), "{}\n{usual}", text(&o.stderr));
    assert_eq!(get(".oculta/no.n"), "fn  F(){}");
    // Ya con su forma no se vuelve a escribir.
    let when = std::fs::metadata(dir.join("win.n")).unwrap().modified().unwrap();
    let o = nexo(&["fmt", "win.n"], &dir);
    assert_eq!((o.status.code(), text(&o.stdout).trim_end()), (Some(0), "1 archivo, 0 cambiados"));
    assert_eq!(std::fs::metadata(dir.join("win.n")).unwrap().modified().unwrap(), when);
    assert_eq!(nexo(&["fmt", "--check", "win.n"], &dir).status.code(), Some(0));
    // De solo lectura: no se cambia, y no quedan restos.
    let p = put("fijo.n", "fn  F(){}");
    let mut rights = std::fs::metadata(&p).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&p, rights.clone()).unwrap();
    assert_eq!(nexo(&["fmt", "fijo.n"], &dir).status.code(), Some(2));
    assert_eq!(get("fijo.n"), "fn  F(){}");
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(false);
    std::fs::set_permissions(&p, rights).unwrap();
    assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("nexo-fmt")));
    // Lo que no es un programa.
    std::fs::write(dir.join("binario.n"), [0xff, 0xfe, 0]).unwrap();
    for args in [&["fmt", "binario.n"][..], &["fmt", "falta.n"], &["fmt"], &["fmt", "--otra", "win.n"]] { assert_eq!(nexo(args, &dir).status.code(), Some(2), "{args:?}"); }
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_file() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = folder("fallo");
    let real = dir.join("real.n");
    std::fs::write(&real, "fn  F(){}").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
    // El archivo temporal no se puede crear: su nombre no cabe.
    let long = format!("{}.n", "x".repeat(250));
    std::fs::write(dir.join(&long), "fn  F(){}").unwrap();
    assert_eq!(nexo(&["fmt", &long], &dir).status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(dir.join(&long)).unwrap(), "fn  F(){}");
    // Un enlace sigue siendo un enlace, y los permisos no cambian.
    symlink("real.n", dir.join("enlace.n")).unwrap();
    assert!(nexo(&["fmt", "enlace.n"], &dir).status.success());
    assert!(std::fs::symlink_metadata(dir.join("enlace.n")).unwrap().is_symlink());
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "fn F() {}\n");
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o640);
}

#[test]
fn names() {
    let dir = folder("nombres");
    let good = "use std.fs;\n\n@extern(\"x\")\nfn leer(a: view I64) -> I64;\n\npub const Total: I64 = comptime 1;\nconst limite: I64 = comptime 1;\n\nstruct Caja<T, n: I64> {\n    pub Valor: T;\n    dato: T;\n}\n\nfn F(_x: view I64) {\n    let _ = 1;\n    match x {\n        None => {},\n        otro => {}\n    }\n}\n";
    std::fs::write(dir.join("bien.n"), good).unwrap();
    let o = nexo(&["fmt", "--check", "bien.n"], &dir);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let odd = "struct caja {\n    pub valor: I64;\n    Dato: I64;\n}\n\nenum E {\n    uno\n}\n\nfn hacer<t>(Mi_dato: view I64) {\n    for I in x {\n        let a_b = fn(Y: view) {};\n    }\n}\n";
    std::fs::write(dir.join("mal.n"), odd).unwrap();
    let o = nexo(&["fmt", "--check", "mal.n"], &dir);
    assert_eq!(o.status.code(), Some(1));
    let seen: Vec<_> = text(&o.stderr).lines().map(|l| l.rsplit('`').nth(1).unwrap().to_owned()).collect();
    assert_eq!(seen, ["Caja", "Valor", "dato", "Uno", "Hacer", "T", "miDato", "i", "aB", "y"]);
    // Sin `--check` solo avisa: no renombra ni falla.
    assert!(nexo(&["fmt", "mal.n"], &dir).status.success());
    assert_eq!(std::fs::read_to_string(dir.join("mal.n")).unwrap(), odd);
}

// ---- `--fix-names` y `--add-contracts` ----

fn files(dir: &Path, all: &[(&str, &str)]) { for (n, t) in all { let p = dir.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); } }
fn read(dir: &Path, n: &str) -> String { std::fs::read_to_string(dir.join(n)).unwrap() }
/// Como `nexo`, ya en texto: código, salida y errores.
fn ran(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let o = nexo(args, dir);
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap().replace('\r', "").replace('\\', "/");
    (o.status.code().unwrap(), text(&o.stdout), text(&o.stderr))
}

const NAMES: &str = r#"mod red;
mod comun;
use red.http.leer_todo;
use red.http.leer_todo as leer;
use comun.punto;

trait con_area { type salida: Copy; fn area_total(self: view, mi_factor: view F64) -> F64; }
struct caja<T, N: I64> { pub ancho_max: T; Alto: I64; }
@derive(Format)
struct Mostrado { Campo_a: I64; }
extend caja<T, N> { fn sumar_n(self: view) -> I64 { return self.Alto + N; } }
impl con_area for punto { type salida = F64; fn area_total(self: view, mi_factor: view F64) -> F64 { return self.X * mi_factor; } }
fn medir<t: con_area>(Cosa: view t) -> F64 where t: Copy { return Cosa.area_total(mi_factor: 2.0); }
const LIMITE: I64 = comptime 3;
fn test_uno() { Print(1); }
fn Main() {
    let Mi_caja: caja<I64, N: 4> = caja(ancho_max: 1, Alto: 2);
    Print("{Mi_caja.sumar_n()} {Mi_caja.ancho_max} {LIMITE}"); // Mi_caja
    for I in 0..<2 { let F = fn [view I](Otra_x: view I64) { return Otra_x + I; }; Print(F(1)); }
    Print(leer_todo(5)); Print(leer(6));
    Print(medir(punto(X: 1.5)));
    Print(Mostrado(Campo_a: 1));
    match Some(3) { Some(El_valor) => { Print(El_valor); }, None => {} }
    test_uno();
}
"#;

#[test]
fn names_change_in_the_whole_program() {
    let d = folder("nombres-programa");
    files(&d, &[
        ("prog.n", NAMES),
        ("red.n", "pub mod http;\n"),
        ("red/http.n", "use package.comun;\npub fn leer_todo(cuantas_veces: view I64) -> I64 with unrestricted { return cuantas_veces * comun.doble_de(1); }\n"),
        // Con marca UTF-8 y saltos de Windows: se quedan.
        ("comun.n", "\u{feff}@derive(PartialEq)\r\npub struct punto { pub X: F64 }\r\npub fn doble_de(x: view I64) -> I64 with unrestricted { return x * 2; }\r\n"),
    ]);
    let before = ran(&d, &["run", "prog.n"]);
    assert_eq!(before.0, 0, "{before:?}");
    let old = read(&d, "prog.n");
    assert_eq!(ran(&d, &["fmt", "--fix-names", "--check", "prog.n"]).0, 1);
    assert_eq!(read(&d, "prog.n"), old);
    let (code, out, err) = ran(&d, &["fmt", "--fix-names", "prog.n"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("prog.n:8:8: `caja` ahora es `Caja`, en 4 sitios\n") && out.contains("comun.n:2:12: `punto` ahora es `Punto`, en 4 sitios\n"), "{out}");
    assert_eq!(err, "prog.n:10:19: `Campo_a` se queda así y no `campoA`: sale al mostrar el valor, por su `@derive`\nprog.n:15:4: `test_uno` se queda así y no `TestUno`: `nexo test` la tomaría por una prueba\n");
    assert_eq!(ran(&d, &["run", "prog.n"]), before);
    let new = read(&d, "prog.n");
    for w in ["use red.http.LeerTodo as leer;", "struct Caja<T, n: I64>", "Caja<I64, n: 4>", "fn Medir<T: ConArea>(cosa: view T) -> F64 where T: Copy", "type Salida = F64;", "cosa.AreaTotal(miFactor: 2.0)", "fn [view i](otraX: view I64)", "Some(elValor)", "// Mi_caja"] { assert!(new.contains(w), "falta {w}:\n{new}"); }
    assert_eq!(read(&d, "comun.n"), "\u{feff}@derive(PartialEq)\r\npub struct Punto { pub X: F64 }\r\npub fn DobleDe(x: view I64) -> I64 with unrestricted { return x * 2; }\r\n");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 4, "sobran archivos temporales");
    // Ya no queda nada que cambiar.
    let (code, out, _) = ran(&d, &["fmt", "--fix-names", "prog.n"]);
    assert_eq!((code, out.as_str()), (0, "1 archivo, 0 cambiados, 2 nombres fuera de la convención\n"));
}

#[test]
fn a_clash_changes_nothing() {
    let cases = [
        // Ya hay otro con ese nombre.
        ("fn suma() -> I64 { return 1; }\nfn Suma() -> I64 { return 2; }\nfn Main() { Print(suma() + Suma()); }\n", "a.n:1:4: `suma` no puede llamarse `Suma`: `Suma` ya está declarado en este módulo (a.n:2)"),
        ("fn Main() { let mi_dato = 1; let miDato = 2; Print(mi_dato + miDato); }\n", "a.n:1:17: `mi_dato` no puede llamarse `miDato`: `miDato` ya está declarada en este bloque (a.n:1)"),
        // El de dentro lo taparía.
        ("fn Main() {\n    let mi_dato = 1;\n    if true {\n        let miDato = 2;\n        Print(mi_dato + miDato);\n    }\n}\n", "a.n:2:9: `mi_dato` no puede llamarse `miDato`: en a.n:5 pasaría a nombrar lo de a.n:4"),
        // Él taparía al de fuera.
        ("fn Main() {\n    let miDato = 1;\n    if true {\n        let mi_dato = 2;\n        Print(mi_dato + miDato);\n    }\n}\n", "a.n:4:13: `mi_dato` no puede llamarse `miDato`: en a.n:5 pasaría a nombrar lo de a.n:4"),
        // Taparía algo que pone el lenguaje, aunque solo se use en otro sitio.
        ("fn print(x: view I64) { Print(x); }\nfn Main() { print(1); }\n", "a.n:1:4: `print` no puede llamarse `Print`: en a.n:1 pasaría a nombrar lo de a.n:1"),
        // Dos que acabarían iguales.
        ("fn una_cosa() {}\nfn unaCosa() {}\nfn Main() { una_cosa(); unaCosa(); }\n", "no puede llamarse `UnaCosa`: `UnaCosa` ya está declarado en este módulo (a.n:2)"),
    ];
    for (i, (src, why)) in cases.iter().enumerate() {
        let d = folder(&format!("choques/{i}"));
        // Además hay algo que sí podría cambiar, y no cambia.
        let src = format!("{src}fn otra_mas() {{}}\n");
        files(&d, &[("a.n", &src)]);
        assert_eq!(ran(&d, &["check", "a.n"]).0, 0, "{src}");
        let (code, out, err) = ran(&d, &["fmt", "--fix-names", "a.n"]);
        assert!(code == 1 && out.is_empty() && err.contains(why) && err.ends_with("no se ha cambiado ningún archivo\n") && !err.contains("otra_mas"), "{src}{out}{err}");
        assert_eq!(read(&d, "a.n"), src);
    }
}

#[test]
fn what_others_see_keeps_its_name() {
    let d = folder("se-ve");
    let src = "use std.json;\n@derive(JsonEncode)\nstruct dato_uno { pub mi_campo: I64; otro_campo: I64 }\n@derive(Format)\nenum color { rojo_claro, Azul }\nfn main() {}\nfn Main() {\n    Print(json.Encode(dato_uno(1, 2)).Or(\"\"));\n    Print(color.rojo_claro);\n    main();\n}\n";
    files(&d, &[("a.n", src)]);
    let before = ran(&d, &["run", "a.n"]);
    let (code, out, err) = ran(&d, &["fmt", "--fix-names", "a.n"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("a.n:3:8: `dato_uno` ahora es `DatoUno`, en 2 sitios\nformateado"), "{out}");
    for w in ["`mi_campo` se queda así y no `MiCampo`: sale en su JSON", "`otro_campo` se queda", "`color` se queda así y no `Color`: sale al mostrar el valor", "`rojo_claro` se queda", "`main` se queda así y no `Main`: el programa empezaría por ella"] { assert!(err.contains(w), "falta {w}:\n{err}"); }
    assert_eq!(ran(&d, &["run", "a.n"]), before);
    // Con su nombre en JSON puesto, o fuera de él, el de aquí ya se puede cambiar; si también se imprime, no.
    let src = "use std.json;\n@derive(JsonEncode)\nstruct Dato { @json(name: \"mi_campo\") pub mi_campo: I64; @json(skip) pub otro_campo: I64; }\n@derive(Format, JsonEncode)\nstruct Visto { @json(name: \"x\") pub mi_x: I64; }\nfn Main() {\n    Print(json.Encode(Dato(1, 2)));\n    Print(Visto(3));\n}\n";
    files(&d, &[("a.n", src)]);
    let before = ran(&d, &["run", "a.n"]);
    let (_, out, err) = ran(&d, &["fmt", "--fix-names", "a.n"]);
    assert!(out.contains("`mi_campo` ahora es `MiCampo`") && out.contains("`otro_campo` ahora es `OtroCampo`") && err.contains("`mi_x` se queda así y no `MiX`: sale al mostrar el valor"), "{out}{err}");
    assert_eq!(ran(&d, &["run", "a.n"]), before);
}

#[test]
fn a_shared_module_changes_with_all_its_programs() {
    let d = folder("compartido");
    let all = [("uno.n", "mod comun;\nfn Main() { Print(comun.dar_uno()); }\n"), ("dos.n", "mod comun;\nfn Main() { Print(comun.dar_uno() + 1); }\n"), ("comun.n", "pub fn dar_uno() -> I64 with unrestricted { return 1; }\n")];
    files(&d, &all);
    for (given, why) in [("uno.n", "`comun.n` es un módulo de `dos.n`"), ("comun.n", "`comun.n` es un módulo de `dos.n`")] {
        let (code, _, err) = ran(&d, &["fmt", "--fix-names", given]);
        assert!(code == 1 && err.contains(why), "{err}");
    }
    for (n, t) in all { assert_eq!(read(&d, n), t); }
    // Un programa con errores tampoco deja cambiar los demás.
    files(&d, &[("roto.n", "fn Main() { x; }\n")]);
    let (code, _, err) = ran(&d, &["fmt", "--fix-names", "."]);
    assert!(code == 1 && err.contains("no existe `x`") && err.contains("no se ha cambiado ningún archivo"), "{err}");
    std::fs::remove_file(d.join("roto.n")).unwrap();
    let (code, out, err) = ran(&d, &["fmt", "--fix-names", "."]);
    assert!(code == 0 && out.contains("`dar_uno` ahora es `DarUno`, en 3 sitios"), "{out}{err}");
    assert_eq!((ran(&d, &["run", "uno.n"]).1, ran(&d, &["run", "dos.n"]).1), ("1\n".into(), "2\n".into()));
}

/// Si uno de los archivos no se puede escribir, ninguno cambia.
#[test]
fn names_change_in_every_file_or_in_none() {
    let d = folder("solo-lectura");
    let all = [("a.n", "mod b;\nfn Main() { b.dar_uno(); }\n"), ("b.n", "pub fn dar_uno() with unrestricted {}\n")];
    files(&d, &all);
    let lock = |on| { let mut r = std::fs::metadata(d.join("b.n")).unwrap().permissions(); r.set_readonly(on); std::fs::set_permissions(d.join("b.n"), r).unwrap(); };
    lock(true);
    let (code, out, err) = ran(&d, &["fmt", "--fix-names", "a.n"]);
    lock(false);
    assert!(code == 2 && out.is_empty() && err.contains("es de solo lectura"), "{out}{err}");
    for (n, t) in all { assert_eq!(read(&d, n), t); }
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
}

#[test]
fn contracts_are_added_where_they_are_missing() {
    let d = folder("contratos");
    let src = r#"pub fn A() {}
pub fn B<T: Call(view I64) -> I64 with { call(no_io) }>(f: view T) -> I64 where T: Copy { return f(1); }
pub fn C() -> I64 with no_io { return 1; }
fn D<F: CallMut()>(f: edit F) { edit f(); }
pub gen fn G() -> I64 { yield 1; }
pub struct S { pub X: I64; pub F: dyn (Call() -> I64); f: dyn (Call() -> I64); }
extend S {
    pub fn M(self: view) -> I64 { return 1; } // nota
    fn N(self: view) {}
}
pub trait R { fn F(self: view); fn P(self: view, f: view dyn (Call() -> I64)); }
pub async fn H() -> I64 with no_io { return 1; }
pub async fn J() -> I64 with { resume( no_io ) } { return 1; }
pub async fn K() -> dyn (Call() -> I64) { let f: dyn (Call() -> I64) = fn() { return 1; }; return f; }
fn Main() {}
"#;
    files(&d, &[("a.n", src)]);
    let (code, _, err) = ran(&d, &["fmt", "--check", "--add-contracts", "a.n"]);
    assert!(code == 1 && err.contains("a.n:1:8: `A` es pública y no dice qué promete\n") && err.lines().count() == 14, "{err}");
    let (code, out, err) = ran(&d, &["fmt", "--add-contracts", "a.n"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "formateado: a.n, con 14 contratos más\n1 archivo, 1 cambiado\n", ""));
    let new = read(&d, "a.n");
    const ALL: &str = "Call() -> I64 with {create(unrestricted), copy(unrestricted), call(unrestricted), drop(unrestricted)}";
    const ONE: &str = "Call() -> I64 with {call(unrestricted)}";
    for w in ["pub fn A() with unrestricted {}", "with {create(unrestricted), copy(unrestricted), call(no_io), drop(unrestricted)}>(f: view T) -> I64 with unrestricted where T: Copy {", "pub fn C() -> I64 with no_io {",
        "\nfn D<F: CallMut() with {call(unrestricted)}>(f: edit F) {", "pub gen fn G() -> I64 with unrestricted {", &format!("pub F: dyn ({ALL});"), &format!("    f: dyn ({ONE});"), "    pub fn M(self: view) -> I64 with unrestricted {",
        "    fn F(self: view);", &format!("    fn P(self: view, f: view dyn ({ALL}));"), "pub async fn H() -> I64 with {create(unrestricted), resume(no_io), cancel(unrestricted), drop(unrestricted)} {",
        "pub async fn J() -> I64 with {create(unrestricted), resume(no_io), cancel(unrestricted), drop(unrestricted)} {",
        &format!("pub async fn K() -> dyn ({ALL}) with {{create(unrestricted), resume(unrestricted), cancel(unrestricted), drop(unrestricted)}} {{"), &format!("let f: dyn ({ONE}) = fn() {{")] { assert!(new.contains(w), "falta {w}:\n{new}"); }
    assert_eq!(ran(&d, &["check", "a.n"]).0, 0);
    assert_eq!(ran(&d, &["fmt", "--check", "--add-contracts", "a.n"]).0, 0);
    // Dos contratos que acaban en el mismo sitio: el de dentro va antes.
    files(&d, &[("a.n", "pub fn A(f: view I64) -> Future<I64> { return H(f); }\nstruct S { a: Option<Future<I64>>; }\nasync fn H(n: view I64) -> I64 { return n; }\nfn C<F: CallOnce(view I64) -> Future<I64>>(f: move F) -> Future<I64> { return (move f)(1); }\nfn Main() {}\n")]);
    assert_eq!(ran(&d, &["fmt", "--add-contracts", "a.n"]).0, 0);
    let new = read(&d, "a.n");
    const JOB: &str = "(Future<I64> with {create(unrestricted), resume(unrestricted), cancel(unrestricted), drop(unrestricted)})";
    for w in [format!("pub fn A(f: view I64) -> {JOB} with unrestricted {{"), format!("    a: Option<{JOB}>;"), format!("fn C<F: CallOnce(view I64) -> {JOB} with {{call(unrestricted)}}>(f: move F) -> Future<I64> {{")] { assert!(new.contains(&w), "falta {w}:\n{new}"); }
    assert_eq!(ran(&d, &["check", "a.n"]).0, 0);
    // Sin pedirlo, no se añade: dar forma no juzga el programa.
    files(&d, &[("a.n", "pub fn A() {}\n")]);
    assert_eq!(ran(&d, &["fmt", "--check", "a.n"]).0, 0);
}

/// Todo lo que hay en el repositorio dice ya sus contratos, también la biblioteca.
#[test]
fn nothing_lacks_a_contract() {
    for (path, src) in corpus() {
        // Los que se rechazan por eso, y el prototipo y las versiones de antes, que no se tocan.
        let name = path.to_string_lossy().replace('\\', "/");
        if ["NX-E1310", "NX-E0417", "NX-E1112", "NX-E1202"].iter().any(|c| src.contains(&format!("//! {c}"))) || name.contains("/corpus/") || name.contains("/compatibilidad/") { continue; }
        let Ok(new) = nexo::contracts::add(0, &src) else { continue };
        assert!(new.gaps.is_empty(), "{name}: {}", new.gaps[0].1);
    }
}

/// Lo que promete la biblioteca es verdad, también de lo que está escrito fuera de Nexo, y en un programa con varios hilos.
#[test]
fn the_library_keeps_its_promises() {
    deep(|| {
        let mut c = nexo::check::Checker::library();
        c.threads = true;
        c.finish(nexo::check::Want::Check).unwrap();
        let kept = nexo::own::kept(&mut c);
        let bad = nexo::own::check_effects(&mut c);
        assert!(bad.is_empty(), "{}", bad.iter().map(|d| format!("{}: {}", c.files[d.file as usize].0, d.msg)).collect::<Vec<_>>().join("\n"));
        let mut open = 0;
        for f in &c.fns {
            let Some(w) = f.decl.with.as_ref().filter(|_| f.decl.public.all()) else { continue };
            let has = &kept[&(f.module, f.decl.name.span.start)];
            open += (w.items[0].name == "unrestricted") as u32;
            for i in w.items.iter().filter(|i| i.name != "unrestricted" && f.decl.external.is_some()) { assert!(has.contains(&i.name), "`{}` promete `{}` y cumple `{has}`", f.decl.name.name, i.name); }
        }
        // `unrestricted` en todas partes no diría nada: se queda para lo que ejecuta código de quien llama.
        assert!(open < 75, "{open}");
    });
}

/// La biblioteca da ejemplo. Las que empiezan por minúscula en el preámbulo se podían llamar
/// desde un programa, así que siguen con su nombre.
#[test]
fn the_library_follows_the_convention() {
    for e in std::fs::read_dir(here().join("std")).unwrap() {
        let path = e.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let ast = parse::parse(0, lex::lex(0, &src).unwrap()).unwrap();
        assert!(nexo::naming::check(&ast).is_empty(), "{}", path.display());
        for d in &ast {
            let Some(n) = d.name() else { continue };
            // Una constante privada no la nombra ningún programa, y `naming::check` ya la quiere en minúscula.
            if matches!(d, nexo::ast::Decl::Const { public: nexo::ast::Vis::Own, .. }) { continue; }
            assert!(n.starts_with(|c: char| c.is_ascii_uppercase()) || matches!(n, "mockEnv" | "mockNext" | "mockId" | "mockLog" | "mockNumber"), "{}: {n}", path.display());
        }
    }
}

// ---- `--migrate` ----

const OLD: &str = r#"mod cosas;
use std.memory.{Region, RegionArray};
use std.memory;
use std.persistent.PersistentList as Versiones;
use cosas.JoinArrays;
use extension cosas.Array;

// Un Array de antes, y RegionArray.
struct Pila<T> { datos: Array<T> } // Array
enum Arbol { Hoja, Rama(Array<Arbol>) }
struct Propio { x: I64 }
extend Propio { fn ToArray(self: view) -> Array<I64> { return [self.x]; } }
fn Pares<R: Region>(xs: view Array<I64>, using: view R) -> RegionArray<I64, R> {
    var out = memory.NewArray<I64>(using: using);
    for x in xs { if x % 2 == 0 { Push(edit out, x); } }
    return out;
}
fn Sin<T>(xs: view Array<Array<T>>) -> I64 { return Len(xs); }
fn Main() {
    let Array_x = "Array<T> JoinArrays {Len(cosas.Junta([1], [2]))}";
    Print("{Array_x} {JoinArrays(1, 2)} {Propio(4).ToArray()} {[1, 2].Doble()}");
    region r(capacity: 1000) { Print(Pares([1, 2, 4], using: r).ToArray()); }
    let v = Versiones.FromArray([1, 2]);
    Print("{v.ToArray()} {Len(Pila([1.5]).datos)} {Sin([[1]])}");
    let f = fn [](xs: view Array<String>) -> Array<String> { return xs; };
    Print(f(["a"]));
}
"#;

/// Cambia lo que nombra a la lista de antes, y nada más: ni textos, ni comentarios, ni lo que se llama igual y es del programa.
#[test]
fn a_program_from_before_is_brought_up_to_date() {
    let d = folder("al-dia");
    let other = "\u{feff}pub fn JoinArrays(a: view I64, b: view I64) -> I64 { return a + b; }\r\npub fn Junta(a: view Array<I64>, b: view Array<I64>) -> Array<I64> { return package.cosas.Une(a, b); }\r\nfn Une(a: view Array<I64>, b: view Array<I64>) -> Array<I64> { var o = a; for x in b { Push(edit o, x); } return o; }\r\nextend Array<I64> { pub fn Doble(self: view) -> I64 { return Len(self) * 2; } }\r\n";
    files(&d, &[("prog.n", OLD), ("cosas.n", other)]);
    let (code, _, err) = ran(&d, &["check", "prog.n", "--json"]);
    assert!(code == 1 && err.is_empty(), "{err}");
    assert_eq!(ran(&d, &["fmt", "--migrate", "--check", "prog.n"]).0, 1);
    assert_eq!((read(&d, "prog.n"), read(&d, "cosas.n")), (OLD.to_owned(), other.to_owned()));
    let (code, out, err) = ran(&d, &["fmt", "--migrate", "prog.n"]);
    assert!(code == 0 && err.is_empty() && out == "puesto al día: prog.n, en 15 sitios\npuesto al día: cosas.n, en 10 sitios\n", "{code}\n{out}{err}");
    let mut want = OLD.to_owned();
    for (a, b) in [("<Array", "<List"), (" Array<T> }", " List<T> }"), ("(Array<Arbol>", "(List<Arbol>"), ("view Array", "view List"), ("-> Array", "-> List"), ("Region, RegionArray", "Region, RegionList"), ("-> RegionArray", "-> RegionList"),
        ("NewArray", "NewList"), ("r).ToArray", "r).ToList"), ("v.ToArray", "v.ToList"), ("FromArray", "FromList"), ("cosas.Array;", "cosas.List;")] { want = want.replace(a, b); }
    assert_eq!(read(&d, "prog.n"), want);
    let mut want = other.replace("Array<", "List<");
    for (a, b) in [("b: view I64) -> I64 {", "b: view I64) -> I64 with unrestricted {"), ("pub fn Junta(a: view List<I64>, b: view List<I64>) -> List<I64> {", "pub fn Junta(a: view List<I64>, b: view List<I64>) -> List<I64> with unrestricted {"), ("view) -> I64 {", "view) -> I64 with unrestricted {")] { want = want.replace(a, b); }
    assert_eq!(read(&d, "cosas.n"), want);
    let (code, out, err) = ran(&d, &["run", "prog.n"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "Array<T> JoinArrays 2 3 [4] 4\n[2, 4]\n[1, 2] 1 1\n[a]\n", ""));
    assert_eq!(ran(&d, &["fmt", "--migrate", "prog.n"]), (0, String::new(), String::new()));
}

/// Lo que no se puede poner al día se queda como estaba, y se dice por qué.
#[test]
fn what_cannot_be_brought_up_to_date_stays() {
    let d = folder("al-dia-no");
    let taken = "struct List<T> { x: T }\nfn F(xs: view Array<I64>) -> I64 { return List(Len(xs)).x; }\nfn Main() { Print(F([1])); }\n";
    files(&d, &[("a.n", taken), ("b.n", "mod c;\nfn Main() { Print(c.F([1])); }\n"), ("c.n", "pub fn F(xs: view Array<I64>) -> I64 { return Len(xs); }\n"), ("e.n", "fn Main() { let x: Array<I64> = [true]; }\n")]);
    let (code, _, err) = ran(&d, &["fmt", "--migrate", "a.n"]);
    assert!(code == 1 && err.contains("ya hay un `List`") && err.contains("no se ha cambiado ningún archivo"), "{err}");
    let (code, _, err) = ran(&d, &["fmt", "--migrate", "c.n"]);
    assert!(code == 1 && err.contains("`c.n` es un módulo de `b.n`"), "{err}");
    let (code, _, err) = ran(&d, &["fmt", "--migrate", "e.n"]);
    assert!(code == 1 && err.contains("NX-E0102"), "{err}");
    // Uno que no se puede impide los demás.
    assert_eq!(ran(&d, &["fmt", "--migrate", "a.n", "b.n", "c.n"]).0, 1);
    assert!(read(&d, "a.n") == taken && read(&d, "c.n").contains("Array<I64>"));
    let (code, out, _) = ran(&d, &["fmt", "--migrate", "b.n", "c.n"]);
    assert!(code == 0 && out == "puesto al día: c.n, en 2 sitios\n" && read(&d, "c.n").contains("view List<I64>"), "{out}");
}
