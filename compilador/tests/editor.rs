//! `nexo lsp`: lo que contesta a un editor, hablando con él como lo haría uno. Y la extensión de
//! VS Code, cuyo paquete se escribe con `NEXO_VSIX=escribir cargo test --test editor`.
use nexo::check::{Open, study};
use nexo::json::{self, Json, obj};
use nexo::lsp::edits;
use nexo::lsp::see::View;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");
fn here() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf() }
fn tmp(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("editor ñ").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// Como lo escribe VS Code: con la unidad en minúscula y los dos puntos y los acentos en `%`.
fn uri(p: &Path) -> String {
    let t = p.to_string_lossy().replace('\\', "/");
    let t = if let Some(d) = t.strip_suffix("").filter(|t| t.as_bytes().get(1) == Some(&b':')) { format!("/{}{}", d[..1].to_lowercase(), &d[1..]) } else { t };
    t.bytes().fold("file://".into(), |o, b| if b.is_ascii_alphanumeric() || b"/-_.".contains(&b) { o + &(b as char).to_string() } else { format!("{o}%{b:02X}") })
}

struct Editor { child: Child, to: ChildStdin, from: BufReader<ChildStdout>, id: u32, /** Los últimos errores de cada archivo. */ shown: Vec<(String, Json)> }
impl Editor {
    fn new() -> Self {
        let mut child = Command::new(NEXO).arg("lsp").env("XDG_CACHE_HOME", cache()).env("LOCALAPPDATA", cache()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (to, from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut e = Self { child, to, from, id: 0, shown: vec![] };
        let r = e.ask("initialize", json::parse(r#"{"capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":true}}}}}"#).unwrap());
        assert_eq!(r.at("capabilities.positionEncoding").str(), Some("utf-16"));
        e.tell("initialized", obj([]));
        e
    }
    fn send(&mut self, m: Json) { let b = m.to_string(); write!(self.to, "Content-Length: {}\r\n\r\n{b}", b.len()).unwrap(); self.to.flush().unwrap(); }
    fn receive(&mut self) -> Json {
        let mut size = 0;
        loop {
            let mut l = String::new();
            assert!(self.from.read_line(&mut l).unwrap() > 0, "el servidor se ha cerrado");
            if l == "\r\n" { break; }
            if let Some(n) = l.strip_prefix("Content-Length: ") { size = n.trim().parse().unwrap(); }
        }
        let mut b = vec![0; size];
        self.from.read_exact(&mut b).unwrap();
        let m = json::parse(std::str::from_utf8(&b).unwrap()).unwrap();
        if m.get("method").str() == Some("textDocument/publishDiagnostics") {
            let u = m.at("params.uri").str().unwrap().to_owned();
            self.shown.retain(|s| s.0 != u);
            self.shown.push((u, m.at("params.diagnostics").clone()));
        }
        m
    }
    fn tell(&mut self, method: &str, params: Json) { self.send(obj([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)])); }
    fn full(&mut self, method: &str, params: Json) -> Json {
        self.id += 1;
        self.send(obj([("jsonrpc", "2.0".into()), ("id", self.id.into()), ("method", method.into()), ("params", params)]));
        loop { let m = self.receive(); if m.get("id").num() == Some(self.id) { return m; } }
    }
    fn ask(&mut self, method: &str, params: Json) -> Json { let m = self.full(method, params); assert_eq!(m.get("error"), &Json::Null, "{method}"); m.get("result").clone() }
    fn open(&mut self, u: &str, text: &str) { self.tell("textDocument/didOpen", obj([("textDocument", obj([("uri", u.into()), ("languageId", "nexo".into()), ("version", 1.into()), ("text", text.into())]))])); }
    fn change(&mut self, u: &str, text: &str) { self.tell("textDocument/didChange", obj([("textDocument", obj([("uri", u.into()), ("version", 2.into())])), ("contentChanges", vec![obj([("text", text.into())])].into())])); }
    /// Los errores de un archivo, cuando lleguen los siguientes.
    fn errors(&mut self, u: &str) -> Vec<Json> {
        let r = loop { let m = self.receive(); if m.at("params.uri").str() == Some(u) { break m.at("params.diagnostics").items().to_vec(); } };
        // Con la respuesta a otra cosa ya han llegado los de los demás archivos.
        self.ask("textDocument/hover", obj([]));
        r
    }
    fn on(&mut self, what: &str, u: &str, text: &str, at: usize) -> Json {
        let before = &text[..at];
        let line = before.matches('\n').count() as u32;
        let col = before.rsplit('\n').next().unwrap().encode_utf16().count() as u32;
        self.ask(&format!("textDocument/{what}"), obj([("textDocument", obj([("uri", u.into())])), ("position", obj([("line", line.into()), ("character", col.into())]))]))
    }
    fn close(mut self) { self.ask("shutdown", Json::Null); self.tell("exit", Json::Null); assert_eq!(self.child.wait().unwrap().code(), Some(0)); }
}
fn cache() -> PathBuf { Path::new(env!("CARGO_TARGET_TMPDIR")).join("editor-cache") }
fn range(j: &Json) -> [u32; 4] { ["start.line", "start.character", "end.line", "end.character"].map(|k| j.get("range").at(k).num().unwrap()) }

/// Los `.n` de una carpeta y de las de dentro.
fn all(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    v.sort();
    for p in v { if p.is_dir() { all(&p, out); } else if p.extension().is_some_and(|x| x == "n") { out.push(p); } }
}

/// El programa en que está un archivo: el de quien lo declara con `mod`.
fn whole(f: &Path) -> PathBuf {
    let word = format!("mod {};", f.file_stem().unwrap().to_string_lossy());
    let dir = f.parent().unwrap();
    let mut near = vec![dir.with_extension("n")];
    near.extend(std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()));
    near.sort();
    near.into_iter().find(|p| p != f && p.extension().is_some_and(|x| x == "n") && std::fs::read_to_string(p).is_ok_and(|t| t.contains(&word))).map_or_else(|| f.into(), |p| whole(&p))
}

/// T25: el mismo diagnóstico por la consola y por el editor, y en el sitio que toca.
#[test]
fn same_errors_as_check() {
    let mut files = vec![];
    for d in ["contrato", "ejemplos", "tests/programas"] { all(&here().join(d), &mut files); }
    assert!(files.len() > 250);
    let (next, wrong) = (AtomicUsize::new(0), AtomicUsize::new(0));
    // Casi todo el rato se espera a que el editor deje de escribir: varios a la vez no estorban.
    std::thread::scope(|s| for _ in 0..12 {
        s.spawn(|| {
            let mut e = Editor::new();
            while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                let Ok(text) = std::fs::read_to_string(f) else { continue };
                let u = uri(f);
                e.shown.clear();
                e.open(&u, &text);
                e.errors(&u);
                let seen: Vec<Json> = e.shown.iter().flat_map(|s| s.1.items().to_vec()).collect();
                e.tell("textDocument/didClose", obj([("textDocument", obj([("uri", u.as_str().into())]))]));
                let o = Command::new(NEXO).args(["check", "--json"]).arg(whole(f)).output().unwrap();
                let want = json::parse(std::str::from_utf8(&o.stdout).unwrap()).unwrap();
                // La unidad de Windows puede ir en mayúscula o en minúscula, y la barra, a un lado o al otro.
                let plain = |j: &Json| j.to_string().replace("\\\\", "/").to_lowercase();
                let (mut a, mut b): (Vec<_>, Vec<_>) = (seen.iter().map(|d| plain(d.get("data"))).collect(), want.items().iter().map(plain).collect());
                a.sort();
                b.sort();
                assert_eq!(a, b, "{}", f.display());
                for d in &seen {
                    wrong.fetch_add(1, Ordering::Relaxed);
                    assert_eq!(d.get("code"), d.at("data.code"));
                    assert!(d.get("message").str().unwrap().starts_with(d.at("data.message").str().unwrap()));
                    assert_eq!(range(d)[0] + 1, d.at("data.line").num().unwrap());
                }
            }
            e.close();
        });
    });
    assert!(wrong.into_inner() > 130);
}

const PLANE: &str = "use std.map;
use std.fs;
// Un punto del plano.
struct Punto {
    // A lo ancho.
    x: F64;
    y: F64;
}
enum Forma { Circulo(Punto, F64), Nada }
extend Forma {
    // El área.
    fn Area(self: view) -> F64 with no_io { return match self { Forma.Circulo(centro, radio) => { value: 3.0 * radio * centro.x; }, Forma.Nada => { value: 0.0; } }; }
}
trait Precio { fn Base(self: view) -> I64; }
fn Mayor<T: Order and Copy>(a: view T, b: view T) -> T { return if a < b then b else a; }
const tope: I64 = comptime 3 * 4;
fn Suma(a: view I64, b: view Punto) -> I64 { return a; }
";

#[test]
fn hover_and_definition() {
    let u = uri(&tmp("mirar").join("a.n"));
    let text = format!("{PLANE}fn Main() {{
    let p = Punto(x: 1.0, y: 2.0);
    let saludo = \"😀ñ {{p.x}} fin\"; Print(saludo);
    var m = map.New<String, I64>();
    edit m.Set(\"a\", tope);
    let f = Forma.Circulo(p, 2.0);
    Print(f.Area());
    for k in m.Entries() {{ Print(k.Key); }}
    let g = fn(q: view I64) -> I64 {{ return q + tope; }};
    Print(Mayor(g(1), 2));
}}
");
    let mut e = Editor::new();
    e.open(&u, &text);
    assert_eq!(e.errors(&u), vec![]);
    // Dónde (acaba con el cursor), trozos de lo que explica, y qué texto se declara donde lleva.
    let cases: &[(&str, &[&str], &str)] = &[
        ("let p", &["let p: Punto"], "p = Punto(x: 1.0"),
        ("= Punto", &["struct Punto {", "y: F64;", "Un punto del plano."], "Punto {\n"),
        ("Punto(x", &["x: F64", "A lo ancho."], "x: F64;"),
        ("😀ñ {p.x", &["x: F64"], "x: F64;"),
        ("Print(saludo", &["let saludo: String"], "saludo = "),
        ("Print", &["fn Print(", "salto de línea"], ""),
        ("var m", &["var m: Map<String, I64>"], "m = map"),
        ("\"a\", tope", &["const tope: I64 = comptime 3 * 4"], "tope: I64"),
        ("= Forma.Circulo", &["Forma.Circulo(Punto, F64)"], "Circulo(Punto, F64), Nada"),
        ("Print(f.Area", &["// Forma\nfn Area(self: view) -> F64 with no_io", "El área.", "Contrato comprobado: no lee ni escribe fuera.", "- no reserva memoria"], "Area(self"),
        ("* radio * centro", &["centro: Punto"], "centro, radio"),
        ("k.Key", &["Key: String"], "Key"),
        ("return q", &["q: view I64", "solo lo lee"], "q: view"),
        ("Print(Mayor", &["fn Mayor<T: Order and Copy>(a: view T, b: view T) -> T"], "Mayor<T"),
        ("(a: view T", &["T: Order and Copy", "Parámetro de tipo"], "T: Order"),
        ("trait Precio", &["fn Base(self: view) -> I64;"], "Precio {"),
        ("use std.fs", &["mod std.fs"], ""),
        ("m.Set", &["// Map<K, V>", "Añade la clave"], "Set(self: edit"),
    ];
    for (at, says, lands) in cases {
        let i = text.find(at).unwrap_or_else(|| panic!("{at}")) + at.len();
        let h = e.on("hover", &u, &text, i).at("contents.value").str().unwrap_or("").to_owned();
        for s in *says { assert!(h.contains(s), "{at}: falta {s:?} en\n{h}"); }
        let d = e.on("definition", &u, &text, i);
        if lands.is_empty() && *at != "use std.fs" { assert_eq!(d, Json::Null, "{at}"); continue; }
        let target = d.get("uri").str().unwrap_or_else(|| panic!("{at}: sin definición"));
        let body = if target == u { text.clone() } else { assert!(target.contains("nexo-std"), "{target}"); let n = target.rsplit('/').next().unwrap(); std::fs::read_to_string(here().join("std").join(n)).unwrap() };
        let [l, c, ..] = range(&d);
        let line = body.split('\n').nth(l as usize).unwrap();
        let rest: String = String::from_utf16_lossy(&line.encode_utf16().skip(c as usize).collect::<Vec<_>>());
        assert!(format!("{rest}\n").starts_with(lands), "{at}: lleva a {rest:?}");
        // La biblioteca se puede abrir y sigue contestando.
        if target != u { e.open(target, &body); let h = e.on("hover", target, &body, body.find("fn ").unwrap() + 4); assert!(h.at("contents.value").str().unwrap().contains("fn "), "{target}"); }
    }
    let tested = "@test(fails: \"no\")\nfn TestA() { Fail(\"no\"); }\nfn Main() {}\n";
    let t = uri(&tmp("mirar-prueba").join("b.n"));
    e.open(&t, tested);
    assert_eq!(e.errors(&t), vec![]);
    assert!(e.on("hover", &t, tested, 3).at("contents.value").str().unwrap().contains("tenga que fallar"));
    assert!(e.on("hover", &t, tested, tested.find("TestA").unwrap()).at("contents.value").str().unwrap().contains("fn TestA()"));
    // Sin nada que explicar.
    for at in ["// Un pu", "3.0 * rad", " fin"] { let i = text.find(at).unwrap() + 2; assert_eq!(e.on("hover", &u, &text, i), Json::Null, "{at}"); }
    e.close();
}

#[test]
fn completion_in_half_written_code() {
    let u = uri(&tmp("completar").join("a.n"));
    let mut e = Editor::new();
    // `|` es el cursor. Lo que tiene que salir y lo que no.
    let p = "fn Main() { let p = Punto(1.0, 2.0);\n";
    let cases: &[(&str, &[&str], &[&str])] = &[
        ("{P} p.|\n Print(p);\n}", &["x", "y"], &["Print", "p"]),
        ("{P} Print(p.|\n}\nfn Otra() {}", &["x"], &["Otra"]),
        ("{P} if p.|\n", &["x"], &[]),
        ("{P} if p.x > 1.0 {\n  p.|\n\nfn Otra() { let z = 1; }", &["y"], &[]),
        ("{P} Print(\"😀 {p.|}\");\n}", &["x"], &[]),
        ("{P} Print(\"a {p.|\n}", &["x"], &[]),
        ("{P} Print(\"a {|}\");\n}", &["p", "Suma"], &[]),
        ("{P} if NoExiste() { p.| }\n}", &["x"], &[]),
        ("{P} NoExiste(1, [p.|])\n}", &["x"], &[]),
        ("{P} for q in 5 { let y = p; y.| }\n}", &["x"], &[]),
        ("fn Main() { let p = NoExiste(3); let xs = [1, 2];\n xs.|\n}", &["Len", "Push"], &["x"]),
        ("fn Main() { let n = Suma(1, 2.0);\n n.|\n}", &["TryAdd"], &["x"]),
        ("fn Main() { for l in fs.ReadLines(\"a\")? { l.| } }", &["Trim"], &[]),
        ("fn Main() { let f = Forma.Nada; match f { Forma.| } }", &["Circulo", "Nada"], &["Area"]),
        ("fn Main() { let f = Forma.Nada; f.| }", &["Area"], &["Nada"]),
        ("fn Main() { var m = map.New<String, I64>(); m.| }", &["Set", "Entries"], &["keys"]),
        ("fn F(x: view |) {}", &["Punto", "I64", "String"], &["Suma", "Print", "tope"]),
        ("fn F(x: view I64) -> |", &["Punto", "Bool"], &["Suma"]),
        ("fn F(x: view I64) -> I64 with |", &["no_alloc", "no_io"], &["Punto"]),
        ("struct A { p: |\n q: I64; }", &["Punto", "F64"], &["Suma"]),
        ("fn Main() {\n |\n}", &["let", "Suma", "Print", "map", "tope"], &["Set"]),
        ("fn Main() { let tomate = 1; { let dentro = 2; } tom| }", &["tomate"], &["dentro"]),
        ("fn Main() { Pri|(\"a\"); }", &["Print"], &[]),
        ("extend Punto { fn M(self: view) { self.| } }", &["x", "M"], &[]),
        ("use std.|", &["console", "json"], &["prelude"]),
        ("fn Main() { fs.| }", &["ReadText"], &["Print"]),
        ("@|\nfn TestA() {}", &["test", "derive"], &["Punto"]),
        ("@test(|)\nfn TestA() {}", &["fails", "timeout", "memory"], &["Punto"]),
        ("@test(timeout: 5, |)\nfn TestA() { let x = 1; }", &["fails"], &["Punto"]),
        ("@test(timeout: 5)\nfn TestA() { let q = Punto(1.0, 2.0); q.| }", &["x"], &[]),
        ("fn G<T: Precio>(x: view T) { x.| }", &["Base"], &["x"]),
    ];
    for (body, yes, no) in cases {
        let marked = format!("{PLANE}{}", body.replace("{P}", p));
        let at = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        e.open(&u, &text);
        let r = e.on("completion", &u, &text, at);
        let got: Vec<&str> = r.items().iter().map(|i| i.get("label").str().unwrap()).collect();
        for y in *yes { assert!(got.contains(y), "{body}: falta {y} en {got:?}"); }
        for n in *no { assert!(!got.contains(n), "{body}: sobra {n}"); }
        for i in r.items() { let [a, b, c, d] = range(i.get("textEdit")); assert!(a == c && b <= d, "{body}"); }
    }
    for body in ["fn Main() { Print(\"a p.|\"); }", "fn Main() { // p.|\n}", "fn Main() { let |", "fn Main() { let x = 12|; }"] {
        let marked = format!("{PLANE}{body}");
        let at = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        e.open(&u, &text);
        assert_eq!(e.on("completion", &u, &text, at), Json::Null, "{body}");
    }
    // Se escriben los paréntesis si no están.
    let text = "fn Dos(a: view I64) {}\nfn Uno() {}\nfn Main() { Uno; Dos(1); }";
    e.open(&u, text);
    let write = |e: &mut Editor, at: &str, name: &str| {
        let r = e.on("completion", &u, text, text.rfind(at).unwrap() + at.len());
        r.items().iter().find(|i| i.get("label").str() == Some(name)).unwrap().at("textEdit.newText").str().unwrap().to_owned()
    };
    assert_eq!(write(&mut e, "Uno", "Uno"), "Uno()");
    assert_eq!(write(&mut e, "Uno", "Dos"), "Dos($0)");
    assert_eq!(write(&mut e, " Dos", "Dos"), "Dos");
    e.close();
}

/// Un programa de varios archivos se mira entero, con lo que hay en el editor y no en el disco.
#[test]
fn modules_use_open_text() {
    let d = tmp("modulos");
    let (main, part) = (d.join("main.n"), d.join("red.n"));
    let (mu, pu) = (uri(&main), uri(&part));
    let body = "mod red;\nfn Main() { Print(red.Uno()); }\n";
    std::fs::write(&main, body).unwrap();
    std::fs::write(&part, "pub fn Uno() -> I64 { return 1; }\n").unwrap();
    let mut e = Editor::new();
    e.open(&pu, "pub fn Uno() -> I64 { return 1; }\n");
    assert_eq!(e.errors(&pu), vec![]);
    // Al cambiar un nombre en el módulo, el error sale en quien lo usa, aunque no esté abierto.
    e.change(&pu, "pub fn Dos() -> I64 { return 1; }\n");
    let list = e.errors(&uri_seen(&main));
    assert_eq!((list.len(), list[0].get("code").str(), range(&list[0])), (1, Some("NX-E0101"), [1, 22, 1, 25]));
    e.open(&mu, body);
    assert_eq!(e.errors(&mu).len(), 1);
    e.change(&mu, "mod red;\nfn Main() { Print(red.Dos()); }\n");
    assert_eq!(e.errors(&mu), vec![]);
    let t = "mod red;\nfn Main() { Print(red.Dos()); }\n";
    assert_eq!(e.on("definition", &mu, t, t.find("Dos").unwrap()).get("uri").str(), Some(pu.as_str()));
    assert_eq!(e.on("definition", &mu, t, t.find("red").unwrap()).get("uri").str(), Some(pu.as_str()));
    // Un módulo que falta.
    e.change(&mu, "mod otro;\nfn Main() {}\n");
    assert_eq!(e.errors(&mu)[0].get("code").str(), Some("NX-E1321"));
    e.close();
}
/// La dirección que da el servidor a un archivo que el editor no abrió.
fn uri_seen(p: &Path) -> String { if cfg!(windows) { uri(p).replacen("%3A", ":", 1).replacen(&uri(p)[8..9], &uri(p)[8..9].to_uppercase(), 1) } else { uri(p) } }

#[test]
fn formats_like_fmt() {
    let u = uri(&tmp("forma").join("a.n"));
    let mut e = Editor::new();
    let ugly = "struct Punto{x:I64,y:I64}\r\n// ñ\r\nfn Suma(p:view Punto)->I64{return p.x+p.y;}\r\n\r\nfn Main() {\r\n    Print(1);\r\n}\r\n";
    e.open(&u, ugly);
    let r = e.ask("textDocument/formatting", obj([("textDocument", obj([("uri", u.as_str().into())]))]));
    // Se aplica como lo hace un editor: de abajo arriba.
    let mut text = ugly.to_owned();
    let starts: Vec<usize> = std::iter::once(0).chain(ugly.match_indices('\n').map(|x| x.0 + 1)).collect();
    for x in r.items().iter().rev() {
        let [a, b, c, d] = range(x);
        assert_eq!((b, d), (0, 0), "se cambian líneas enteras");
        text.replace_range(starts[a as usize]..starts[c as usize], x.get("newText").str().unwrap());
    }
    let want = nexo::fmt::format(0, ugly).ok().unwrap().text;
    assert_eq!(text, want.replace('\n', "\r\n"));
    assert!(r.items().iter().all(|x| !x.get("newText").str().unwrap().contains("Print")), "lo que ya estaba bien no se toca");
    // Ya con forma, no hay nada que cambiar. Con un error de sintaxis, tampoco.
    e.change(&u, &want);
    assert_eq!(e.ask("textDocument/formatting", obj([("textDocument", obj([("uri", u.as_str().into())]))])), Json::Arr(vec![]));
    e.change(&u, "fn Main( {");
    assert_eq!(e.ask("textDocument/formatting", obj([("textDocument", obj([("uri", u.as_str().into())]))])), Json::Null);
    e.close();
}

#[test]
fn edits_rebuild_the_text() {
    for (a, b) in [("", "x\n"), ("x", "x\n"), ("a\nb\nc\n", "a\nc\n"), ("a\r\nbb\r\n", "a\nbb\n"), ("uno\ndos\ntres\n", "cero\nuno\ndos y medio\ntres\ncuatro\n"), ("a\n\n\n\nb\n", "a\n\nb\n")] {
        let mut t = a.to_owned();
        for (x, y, s) in edits(a, b, "\n").into_iter().rev() { t.replace_range(x as usize..y as usize, &s); }
        assert_eq!(t.replace("\r\n", "\n"), b, "{a:?}");
    }
}

#[test]
fn protocol_corners() {
    let u = uri(&tmp("bordes").join("a.n"));
    let mut e = Editor::new();
    assert_eq!(e.full("textDocument/rename", obj([])).at("error.code"), &Json::Num(-32601.0));
    // Mensajes rotos y avisos desconocidos no lo cierran.
    write!(e.to, "Content-Length: 5\r\nContent-Type: x\r\n\r\n{{\"a\":").unwrap();
    assert_eq!(e.receive().at("error.code"), &Json::Num(-32700.0));
    e.tell("$/setTrace", Json::Null);
    e.tell("textDocument/didChange", obj([]));
    assert_eq!(e.ask("textDocument/hover", obj([])), Json::Null);
    // Marca UTF-8 inicial: el editor que la deja en el texto la cuenta en la primera línea.
    let text = "\u{feff}fn Main() { Pint(1); }";
    e.open(&u, text);
    let list = e.errors(&u);
    assert_eq!(range(&list[0]), [0, 13, 0, 17]);
    // Fuera del archivo, y un documento sin guardar.
    e.open("untitled:Sin-1", "fn Main() { let x = 1; Print(x); Print(y); }");
    assert_eq!(e.errors("untitled:Sin-1").len(), 1);
    assert_eq!(e.ask("textDocument/hover", obj([("textDocument", obj([("uri", "untitled:Sin-1".into())])), ("position", obj([("line", 99.into()), ("character", 99.into())]))])), Json::Null);
    assert!(e.on("hover", "untitled:Sin-1", "fn Main() { let x", 17).at("contents.value").str().unwrap().contains("let x: I64"));
    // Al cerrar se quitan los errores.
    e.tell("textDocument/didClose", obj([("textDocument", obj([("uri", "untitled:Sin-1".into())]))]));
    assert_eq!(e.errors("untitled:Sin-1"), vec![]);
    e.close();
    // Si el editor desaparece sin avisar, no se queda colgado.
    let mut e = Editor::new();
    drop(e.to);
    assert_eq!(e.child.wait().unwrap().code(), Some(1));
}

/// Programas cortados, con trozos de menos y con letras de más: se contesta sin fallar, en todos
/// los sitios. `NEXO_FUZZ=5000` para más.
#[test]
fn broken_programs_never_break_it() {
    let mut files = vec![];
    for d in ["contrato", "ejemplos", "tests/programas", "std"] { all(&here().join(d), &mut files); }
    let texts: Vec<String> = files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
    let rounds: usize = std::env::var("NEXO_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(600);
    let seed: u64 = std::env::var("NEXO_SEMILLA").ok().and_then(|n| n.parse().ok()).unwrap_or(7);
    std::thread::scope(|s| for k in 0..4u64 {
        let texts = &texts;
        std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, move || {
            let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (k + 1);
            let mut roll = |n: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % n.max(1) as u64) as usize };
            for _ in 0..rounds / 4 {
                let mut t = texts[roll(texts.len())].clone();
                let mut at = t.len();
                for _ in 0..1 + roll(3) {
                    let mut i = roll(t.len() + 1);
                    while !t.is_char_boundary(i) { i -= 1; }
                    let mut j = (i + roll(40)).min(t.len());
                    while !t.is_char_boundary(j) { j -= 1; }
                    let add = [".", "(", "{", "}", "\"", " fn ", "\"{", ": ", "->", "match x { ", "ñ", "<", ")", "\n", "let q = ", "@", "use std.", ""][roll(18)];
                    match roll(4) { 0 => t.truncate(i), 1 => t.replace_range(i..j, ""), _ => t.insert_str(i, add) }
                    at = (i + add.len()).min(t.len());
                }
                while !t.is_char_boundary(at) { at -= 1; }
                let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut v = View::new(study("p.n", &t, Open::default()));
                    let f = v.file("p.n").unwrap();
                    for x in [at, roll(t.len() + 1), roll(t.len() + 1)] {
                        let mut x = x;
                        while !t.is_char_boundary(x) { x -= 1; }
                        v.hover(f, x as u32);
                        v.definition(f, x as u32);
                        v.complete(f, x as u32);
                    }
                }));
                assert!(ok.is_ok(), "falla con el cursor en {at}:\n{t}");
            }
        }).unwrap();
    });
}

// ---- El paquete de la extensión ----

/// Un zip sin comprimir: así se ve que lleva justo los archivos de `editor/vscode`.
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let crc = |b: &[u8]| !b.iter().fold(!0u32, |mut c, x| { c ^= u32::from(*x); for _ in 0..8 { c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }; } c });
    let (mut out, mut list) = (vec![], vec![]);
    for (name, body) in files {
        // Versión 2.0, nombres en UTF-8, sin comprimir, 1 de enero de 2026.
        let mut head = vec![20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0x5C];
        head.extend(crc(body).to_le_bytes());
        for n in [body.len(), body.len()] { head.extend((n as u32).to_le_bytes()); }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend((out.len() as u32).to_le_bytes());
        list.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(body);
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    for _ in 0..2 { out.extend((files.len() as u16).to_le_bytes()); }
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// `editor/nexo.vsix` es lo que hay en `editor/vscode`, y las piezas están donde dice `package.json`.
#[test]
fn extension_package_is_current() {
    let dir = here().join("editor/vscode");
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap().replace("\r\n", "\n");
    let info = json::parse(&read("package.json")).unwrap();
    let text = |k: &str| info.at(k).str().unwrap().to_owned();
    let version = text("version");
    let manifest = format!(r#"<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="es" Id="{}" Version="{version}" Publisher="{}"/>
    <DisplayName>{}</DisplayName>
    <Description xml:space="preserve">{}</Description>
    <Categories>Programming Languages,Formatters</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{}"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/>
  </Assets>
</PackageManifest>
"#, text("name"), text("publisher"), text("displayName"), text("description"), text("engines.vscode"));
    let types = r#"<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension=".json" ContentType="application/json"/><Default Extension=".js" ContentType="application/javascript"/><Default Extension=".md" ContentType="text/markdown"/><Default Extension=".vsixmanifest" ContentType="text/xml"/></Types>
"#;
    let mut files = vec![("[Content_Types].xml".to_owned(), types.into()), ("extension.vsixmanifest".to_owned(), manifest.into_bytes())];
    let parts = ["README.md", "extension.js", "language-configuration.json", "package.json", "syntaxes/markdown.tmLanguage.json", "syntaxes/nexo.tmLanguage.json"];
    for p in parts {
        if p.ends_with(".json") { assert!(json::parse(&read(p)).is_some(), "{p} no es JSON"); }
        files.push((format!("extension/{p}"), read(p).into_bytes()));
    }
    let mentioned = [text("main"), info.at("contributes.languages").items()[0].get("configuration").str().unwrap().into()].into_iter().chain(info.at("contributes.grammars").items().iter().map(|g| g.get("path").str().unwrap().to_owned()));
    for m in mentioned { assert!(parts.contains(&m.trim_start_matches("./")), "{m} no va en el paquete"); }
    let (path, new) = (here().join("editor/nexo.vsix"), zip(&files));
    if std::env::var("NEXO_VSIX").as_deref() == Ok("escribir") { std::fs::write(&path, &new).unwrap(); }
    assert!(std::fs::read(&path).is_ok_and(|old| old == new), "el paquete no está al día: NEXO_VSIX=escribir cargo test --test editor extension");
}

/// Toda palabra del lenguaje tiene su color.
#[test]
fn grammar_knows_every_keyword() {
    let g = std::fs::read_to_string(here().join("editor/vscode/syntaxes/nexo.tmLanguage.json")).unwrap();
    // Estas todavía no hacen nada en esta versión.
    for w in nexo::lex::KEYWORDS.iter().filter(|w| !matches!(**w, "async" | "await" | "region" | "dyn")) {
        assert!([format!("({w}|"), format!("|{w}|"), format!("|{w})"), format!("({w})"), format!("b{w}\\\\b")].iter().any(|s| g.contains(s)), "falta {w}");
    }
}
