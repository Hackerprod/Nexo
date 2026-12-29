//! Recarga en caliente, H3: cambia un tipo con valores vivos. Un programa que lee órdenes, y lo que contesta antes y después.
use std::time::Duration;
#[macro_use]
#[path = "recarga/live.rs"]
mod live;
#[path = "recarga/vueltas.rs"]
mod vueltas;
use live::*;
use vueltas::*;

both! { many_versions_with_threads many_versions_alone lines_arrive_while_values_change values_are_converted_wherever_they_are simple_changes_need_nothing names_in_a_variant_are_part_of_it a_failed_upgrade_changes_nothing a_new_field_is_not_guessed versions_follow_each_other loans_are_respected constants_under_a_view resources_close_once_and_in_time keys_and_raw_memory_ask_for_a_restart tasks_keep_their_values nested_and_generic_types random_types_match_a_clean_start }

/// Un programa con un bucle que lee órdenes: `decls` fuera, `before` antes del bucle y `turn` en cada vuelta, con la orden en `line`.
fn program(decls: &str, before: &str, turn: &str) -> String {
    format!("use std.console;\nuse std.reload;\nuse std.shared.Shared;\nuse std.task;\n{decls}\nfn Main() {{\n    {before}\n    while true {{\n        match console.ReadLine() {{\n            Ok(Some(line)) => {{ {turn} }}\n            _ => {{ break; }}\n        }}\n    }}\n    Print(\"fin\");\n}}\n")
}
impl Live {
    /// El cambio entra y convierte tantos valores.
    fn converts(&mut self, changes: &[(&str, &str)], n: usize) {
        let s = self.change(changes);
        assert!(s.starts_with("{\"reload\":\"applied\"") && s.contains(&format!("\"converted\":{n}")), "{s}");
    }
    /// Varios cambios a la vez.
    fn change(&mut self, changes: &[(&str, &str)]) -> String {
        let mut src = self.src.clone();
        for (a, b) in changes { assert!(src.contains(a), "no está: {a}"); src = src.replace(a, b); }
        let old = std::mem::replace(&mut self.src, src);
        assert_ne!(old, self.src);
        self.edit("", "")
    }
    /// No entra, y todo sigue como estaba, también lo que hay escrito aquí.
    fn stays(&mut self, changes: &[(&str, &str)], cause: &str, why: &str) {
        let before = self.src.clone();
        let s = self.change(changes);
        assert!(s.starts_with("{\"reload\":\"restart\"") && s.contains(&format!("\"cause\":\"{cause}\"")) && s.contains(why), "{s}");
        self.src = before;
    }
}
const UP: &str = "with no_block, no_suspend, no_io";

/// Seis cambios seguidos, cada uno sobre lo que dejó el anterior, sin parar de hacer cosas.
#[test]
fn many_versions_with_threads() { assert_eq!(turns("versiones-hilos", SHARED, 6), ["fin"]); }
#[test]
fn many_versions_alone() { assert_eq!(turns("versiones-solo", ALONE, 6), ["fin"]); }

/// Dentro de listas, opciones, mapas, `Shared`, closures y otros tipos.
#[test]
fn values_are_converted_wherever_they_are() {
    let mut p = Live::start("sitios", &program(
        "struct U { n: String; k: I64; }\nstruct Caja<T> { dentro: T; otra: List<T>; }\nenum Forma { Nada, Una(U), Dos(U, U) }",
        "var xs: List<U> = [U(\"a\", 1), U(\"b\", 2)]; var m: Map<String, U> = NewMap(); edit m.Set(\"c\", U(\"c\", 3)); let o: Option<U> = Some(U(\"d\", 4)); let c = Caja(U(\"e\", 5), [U(\"f\", 6)]);
    let f = Forma.Dos(U(\"g\", 7), U(\"h\", 8)); let s = Shared(U(\"i\", 9)); let s2 = s; let u = U(\"j\", 10); let g = fn [move u]() -> String { return \"{u.n}{u.k}\"; };",
        "var t = \"\"; for x in xs { t = \"{t}{x.n}{x.k} \"; } match m.Get(\"c\") { Some(x) => { t = \"{t}{x.n}{x.k} \"; }, None => {} } match o { Some(x) => { t = \"{t}{x.n}{x.k} \"; }, None => {} } t = \"{t}{c.dentro.n}{c.dentro.k} {c.otra[0].n}{c.otra[0].k} \"; match f { Forma.Dos(a, b) => { t = \"{t}{a.n}{a.k} {b.n}{b.k} \"; }, _ => {} } Print(\"{t}{s.Value.n}{s.Value.k} {s2.Value.k} {g()} {line}\");"));
    assert_eq!(p.ask("x"), "a1 b2 c3 d4 e5 f6 g7 h8 i9 9 j10 x");
    // `Shared` es uno, aunque lo tengan dos.
    p.converts(&[("struct U { n: String; k: I64; }", &format!("struct UV1 {{ n: String; k: I64; }}\nstruct U {{ n: String; z: Bool; k: String; }}\nimpl reload.Upgrade<UV1> for U {{ fn Upgrade(old: view UV1) -> Result<U, String> {UP} {{ return Ok(U(old.n, true, \"<{{old.k}}>\")); }} }}")),
        ("U(\"a\", 1)", "U(\"a\", true, \"1\")"), ("U(\"b\", 2)", "U(\"b\", true, \"2\")"), ("U(\"c\", 3)", "U(\"c\", true, \"3\")"), ("U(\"d\", 4)", "U(\"d\", true, \"4\")"), ("U(\"e\", 5)", "U(\"e\", true, \"5\")"),
        ("U(\"f\", 6)", "U(\"f\", true, \"6\")"), ("U(\"g\", 7)", "U(\"g\", true, \"7\")"), ("U(\"h\", 8)", "U(\"h\", true, \"8\")"), ("U(\"i\", 9)", "U(\"i\", true, \"9\")"), ("U(\"j\", 10)", "U(\"j\", true, \"10\")")], 10);
    assert_eq!(p.ask("y"), "a<1> b<2> c<3> d<4> e<5> f<6> g<7> h<8> i<9> <9> j<10> y");
    p.end();
}

/// Quien espera una línea está quieto mientras espera, y no después: si llega justo cuando se convierten los valores, la memoria que pide para ella no
/// se mezcla con la que se pide para ellos. Las líneas no paran de llegar en todos los cambios, y no se pierde ni se estropea ninguna.
#[test]
fn lines_arrive_while_values_change() {
    use std::io::Write;
    use std::sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}};
    let kind = |old: &str, a: &str, b: &str, make: &str| format!("struct {old} {{ n: String; {a}; }}\nstruct U {{ n: String; {b}; }}\nimpl reload.Upgrade<{old}> for U {{ fn Upgrade(old: view {old}) -> Result<U, String> {UP} {{ return Ok(U(\"{{old.n}}.\", {make})); }} }}\n");
    let src = |types: &str, value: &str| program(types, &format!("var xs: List<U> = []; for i in 0..<20000 {{ edit xs.Push(U(\"nombre {{i}}\", {value})); }} var n = 0;"),
        "n += 1; var k = \"\"; for i in 0..<1 + n % 9 { k = \"{k}{xs[n * 7 % 20000].n.StartsWith(\"nombre {n * 7 % 20000}\")}\"; } Print(\"{n} {line} {k == \"true\".Repeat(1 + n % 9)}\");");
    let mut p = Live::start("llegan", &src("struct U { n: String; k: I64; }", "i"));
    p.ask("0");
    let (stop, mut input) = (Arc::new(AtomicBool::new(false)), p.input.take().unwrap());
    let over = stop.clone();
    let feed = std::thread::spawn(move || {
        let mut n = 1;
        while !over.load(SeqCst) { writeln!(input, "{n}{}", "ñ".repeat(n % 60)).unwrap(); n += 1; if n % 8 == 0 { std::thread::sleep(Duration::from_micros(100)); } }
        n
    });
    for turn in 0..4 {
        let next = if turn % 2 == 0 { src(&kind("UV1", "k: I64", "k: String", "\"<{old.k}>\""), "\"{i}\"") } else { src(&kind("UV2", "k: String", "k: I64", "old.k.ByteLen()"), "i") };
        let old = p.src.clone();
        let said = p.edit(&old, &next);
        assert!(said.contains("\"applied\"") && said.contains("\"converted\":20000"), "{said}");
    }
    stop.store(true, SeqCst);
    let sent = feed.join().unwrap();
    let (mut lines, code) = (vec![], p.child.wait().unwrap());
    while let Ok(l) = p.out.recv_timeout(LONG) { lines.push(l); }
    assert!(code.success(), "{code:?} {:?} {:?}", lines.last(), p.notes.try_iter().collect::<Vec<_>>());
    assert_eq!(lines.len(), sent);
    for (n, l) in lines.iter().enumerate().take(sent - 1) { assert_eq!(*l, format!("{} {}{} true", n + 2, n + 1, "ñ".repeat((n + 1) % 60))); }
    // Cuando ya nadie puede avisar, tampoco usa la carpeta el `nexo` que preparaba los cambios.
    p.notes.iter().for_each(drop);
    std::fs::remove_dir_all(&p.dir).unwrap();
}

/// Lo que se hace solo: otro orden, un campo de menos, una variante más y en otro sitio.
#[test]
fn simple_changes_need_nothing() {
    let mut p = Live::start("solos", &program(
        "struct P { x: I64; y: I64; nombre: String; }\nenum Color { Rojo, Verde(I64), Azul }\nfn Dice(c: view Color) -> String { return match c { Color.Rojo => { value: \"rojo\"; }, Color.Verde(n) => { value: \"verde{n}\"; }, Color.Azul => { value: \"azul\"; } }; }",
        "var ps: List<P> = [P(1, 2, \"p\"), P(3, 4, \"q\")]; let cs: List<Color> = [Color.Rojo, Color.Verde(5), Color.Azul];",
        "edit ps[0].x += 1; Print(\"{ps[0].x} {ps[1].y} {ps[1].nombre} {Dice(cs[0])} {Dice(cs[1])} {Dice(cs[2])}\");".replace("edit ps", "ps").as_str()));
    assert_eq!(p.ask("a"), "2 4 q rojo verde5 azul");
    p.converts(&[("x: I64; y: I64; nombre: String;", "nombre: String; y: I64; x: I64;"), ("P(1, 2, \"p\"), P(3, 4, \"q\")", "P(\"p\", 2, 1), P(\"q\", 4, 3)")], 2);
    assert_eq!(p.ask("a"), "3 4 q rojo verde5 azul");
    p.converts(&[("nombre: String; y: I64;", "nombre: String;"), ("\"p\", 2, 1", "\"p\", 1"), ("\"q\", 4, 3", "\"q\", 3"), ("{ps[1].y}", "{ps[1].x}")], 2);
    assert_eq!(p.ask("a"), "4 3 q rojo verde5 azul");
    // Los que siguen en su sitio no se tocan.
    p.converts(&[("Rojo, Verde(I64), Azul", "Gris, Verde(I64), Azul, Rojo"), ("match c { ", "match c { Color.Gris => { value: \"gris\"; }, ")], 1);
    assert_eq!(p.ask("a"), "5 3 q rojo verde5 azul");
    p.end();
}

/// Los nombres de los datos de una variante: ponerlos o quitarlos no cambia ningún valor; con otros nombres, o en otro orden, hay que decir cuál es cuál.
#[test]
fn names_in_a_variant_are_part_of_it() {
    let mut p = Live::start("nombres", &program(
        "enum F { Punto, Caja(I64, I64) }\nfn Dice(f: view F) -> String { return match f { F.Punto => { value: \"punto\"; }, F.Caja(a, b) => { value: \"{a}x{b}\"; } }; }",
        "let fs: List<F> = [F.Punto, F.Caja(2, 3)];", "Print(\"{Dice(fs[0])} {Dice(fs[1])} {line}\");"));
    assert_eq!(p.ask("a"), "punto 2x3 a");
    p.converts(&[("Caja(I64, I64)", "Caja(ancho: I64, alto: I64)"), ("F.Caja(2, 3)", "F.Caja(alto: 3, ancho: 2)")], 0);
    assert_eq!(p.ask("b"), "punto 2x3 b");
    p.stays(&[("ancho: I64, alto: I64", "alto: I64, ancho: I64")], "frame_layout_changed", "en la variante `Caja`, donde iba `ancho` va `alto`");
    p.stays(&[("alto: I64", "largo: I64"), ("alto: 3", "largo: 3")], "frame_layout_changed", "en la variante `Caja`, donde iba `alto` va `largo`");
    assert_eq!(p.ask("c"), "punto 2x3 c");
    let up = format!("enum FV1 {{ Punto, Caja(ancho: I64, alto: I64) }}\nenum F {{ Punto, Caja(alto: I64, ancho: I64) }}\nimpl reload.Upgrade<FV1> for F {{ fn Upgrade(old: view FV1) -> Result<F, String> {UP} {{ return Ok(match old {{ FV1.Punto => {{ value: F.Punto; }}, FV1.Caja(a, b) => {{ value: F.Caja(ancho: a, alto: b); }} }}); }} }}");
    p.converts(&[("enum F { Punto, Caja(ancho: I64, alto: I64) }", &up)], 2);
    assert_eq!(p.ask("d"), "punto 3x2 d");
    p.end();
}

/// Todo o nada: falla en uno de muchos, de las tres maneras, y no cambia ninguno.
#[test]
fn a_failed_upgrade_changes_nothing() {
    let src = program("struct N { v: I64; }\nfn Suma(xs: view List<N>) -> I64 { var s = 0; for x in xs { s += x.v; } return s; }",
        "var xs: List<N> = []; for i in 0..<1000 { edit xs.Push(N(i)); }", "xs[0].v += 1; Print(\"{Suma(xs)} {Len(xs)} {line}\");");
    let mut p = Live::start("falla", &src);
    assert_eq!(p.ask("a"), "499501 1000 a");
    let up = |body: &str| format!("struct NV1 {{ v: I64; }}\nstruct N {{ v: I64; w: I64; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ {body} }} }}");
    let with = |body: &str| [("struct N { v: I64; }".to_owned(), up(body)), ("Push(N(i))".into(), "Push(N(i, 0))".into()), ("s += x.v;".into(), "s += x.v + x.w;".into())];
    for (n, (body, why)) in [("if old.v == 900 { return Err(\"no quiero el {old.v}\"); } return Ok(N(old.v, 1));", "no quiero el 900"), ("return Ok(N(old.v, 100 / (old.v - 998)));", "división por cero"), ("let l: List<I64> = [1]; return Ok(N(old.v, l[old.v - old.v / 999 * 998]));", "fuera de rango")].into_iter().enumerate() {
        let w = with(body);
        p.stays(&w.each_ref().map(|x| (x.0.as_str(), x.1.as_str())), "upgrade_failed", why);
        assert_eq!(p.ask("b"), format!("{} 1000 b", 499502 + n));
    }
    let w = with("return Ok(N(old.v, 1));");
    p.converts(&w.each_ref().map(|x| (x.0.as_str(), x.1.as_str())), 1000);
    assert_eq!(p.ask("c"), "500505 1000 c");
    p.end();
}

/// Un campo nuevo sin decir qué lleva: con valores vivos se explica, y sin ellos entra.
#[test]
fn a_new_field_is_not_guessed() {
    let mut p = Live::start("campo", &program("struct N { v: I64; }", "var xs: List<N> = [];", "if line == \"mas\" { edit xs.Push(N(7)); } if line == \"fuera\" { xs = []; } Print(\"{Len(xs)}\");"));
    assert_eq!(p.ask("a"), "0");
    p.converts(&[("{ v: I64; }", "{ v: I64; w: Bool; }"), ("N(7)", "N(7, true)")], 0);
    assert_eq!(p.ask("mas"), "1");
    p.stays(&[("w: Bool; }", "w: Bool; z: I64; }"), ("N(7, true)", "N(7, true, 0)")], "frame_layout_changed", "`z` es un campo nuevo");
    assert!(p.status.contains("struct NV1 { v: I64; w: Bool; }") && p.status.contains("impl reload.Upgrade<NV1> for N"), "{}", p.status);
    // Escribir mal el de antes también se explica.
    p.stays(&[("struct N { v: I64; w: Bool; }", &format!("struct NV1 {{ w: Bool; v: I64; }}\nstruct N {{ v: I64; w: Bool; z: I64; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(old.v, old.w, 0)); }} }}")), ("N(7, true)", "N(7, true, 0)")], "frame_layout_changed", "`NV1` no es igual al `N` que está en marcha: donde tiene `w` va `v`");
    assert_eq!(p.ask("fuera"), "0");
    p.converts(&[("w: Bool; }", "w: Bool; z: I64; }"), ("N(7, true)", "N(7, true, 0)")], 0);
    p.end();
}

/// Lo de antes se puede borrar, y el siguiente cambio parte del de ahora.
#[test]
fn versions_follow_each_other() {
    let mut p = Live::start("versiones", &program("struct N { v: I64; }", "var x = N(1);", "x.v += 1; Print(\"{x.v}\");"));
    assert_eq!(p.ask("a"), "2");
    let one = format!("struct NV1 {{ v: I64; }}\nstruct N {{ v: I64; s: String; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(old.v, \"s{{old.v}}\")); }} }}");
    p.converts(&[("struct N { v: I64; }", &one), ("N(1)", "N(1, \"\")"), ("{x.v}", "{x.v} {x.s}")], 1);
    assert_eq!(p.ask("a"), "3 s2");
    let s = p.change(&[(&one, "struct N { v: I64; s: String; }")]);
    assert!(s.contains("\"unchanged\""), "{s}");
    let two = format!("struct NV1 {{ v: I64; s: String; }}\nstruct N {{ s: String; v: F64; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(old.s, F64(old.v) / 2.0)); }} }}");
    p.converts(&[("struct N { v: I64; s: String; }", &two), ("N(1, \"\")", "N(\"\", 1.0)"), ("x.v += 1", "x.v += 1.0")], 1);
    assert_eq!(p.ask("a"), "2.5 s2");
    // Y vuelta al primero.
    p.converts(&[(&two, &format!("struct NV1 {{ s: String; v: F64; }}\nstruct N {{ v: I64; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(I64(old.v * 10.0))); }} }}")), ("N(\"\", 1.0)", "N(1)"), ("x.v += 1.0", "x.v += 1"), (" {x.s}", "")], 1);
    assert_eq!(p.ask("a"), "26");
    p.end();
}

/// Quien tiene un valor prestado entero sigue con él; quien mira dentro de uno que se hace de nuevo, hace esperar al cambio.
#[test]
fn loans_are_respected() {
    let decls = "struct N { v: I64; nombre: String; dentro: List<I64>; }
fn Lee() -> Option<String> { return match console.ReadLine() { Ok(Some(x)) => { value: Some(x); }, _ => { value: None; } }; }
fn Entero(n: edit N) { while true { match Lee() { Some(x) => { if x == \"sal\" { return; } n.v += 1; Print(\"entero {n.v} {n.nombre}\"); }, None => { return; } } } }
fn Campo(s: edit List<I64>) { while true { match Lee() { Some(x) => { if x == \"sal\" { return; } edit s.Push(1); Print(\"campo {Len(s)}\"); }, None => { return; } } } }";
    let mut p = Live::start("prestados", &program(decls, "var n = N(0, \"n\", []);", "if line == \"entero\" { Entero(edit n); } if line == \"campo\" { Campo(edit n.dentro); } Print(\"{n.v} {n.nombre} {Len(n.dentro)}\");"));
    p.send("entero");
    assert_eq!(p.ask("a"), "entero 1 n");
    let up = format!("struct NV1 {{ v: I64; nombre: String; dentro: List<I64>; }}\nstruct N {{ v: I64; mas: I64; nombre: String; dentro: List<I64>; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(old.v + 100, 5, \"{{old.nombre}}!\", old.dentro)); }} }}");
    p.converts(&[("struct N { v: I64; nombre: String; dentro: List<I64>; }", &up), ("N(0, \"n\", [])", "N(0, 0, \"n\", [])")], 1);
    assert_eq!(p.ask("a"), "entero 102 n!");
    assert_eq!(p.ask("sal"), "102 n! 0");
    p.send("campo");
    assert_eq!(p.ask("a"), "campo 1");
    // Otro orden: el campo prestado cambia de sitio, y el préstamo con él.
    p.converts(&[("struct N { v: I64; mas: I64; nombre: String; dentro: List<I64>; }", "struct N { dentro: List<I64>; v: I64; mas: I64; nombre: String; }"), ("N(old.v + 100, 5, \"{old.nombre}!\", old.dentro)", "N(old.dentro, old.v + 100, 5, \"{old.nombre}!\")"), ("N(0, 0, \"n\", [])", "N([], 0, 0, \"n\")")], 1);
    assert_eq!(p.ask("a"), "campo 2");
    // Uno nuevo no puede: el préstamo es del de antes.
    let two = "struct NV1 { dentro: List<I64>; v: I64; mas: I64; nombre: String; }\nstruct N { dentro: List<I64>; v: I64; }".to_owned();
    let mut src = p.src.clone();
    for (a, b) in [("struct NV1 { v: I64; nombre: String; dentro: List<I64>; }\n", ""), ("struct N { dentro: List<I64>; v: I64; mas: I64; nombre: String; }", two.as_str()), ("N(old.dentro, old.v + 100, 5, \"{old.nombre}!\")", "N(old.dentro, old.v + 1000)"), ("N([], 0, 0, \"n\")", "N([], 0)"), (" {n.nombre}", "")] { assert!(src.contains(a), "{a}"); src = src.replace(a, b); }
    p.src = src;
    let s = p.edit("", "");
    assert!(s.contains("\"waiting\"") && s.contains("mirando dentro"), "{s}");
    assert_eq!(p.ask("a"), "campo 3");
    // En cuanto acaba el préstamo, entra.
    let out = p.ask("sal");
    assert!(p.notes.recv_timeout(LONG).unwrap().contains("\"applied\""));
    assert!(out == "102 3" || out == "1102 3" || out == "102 n! 3", "{out}");
    assert_eq!(p.ask("a"), "1102 3");
    p.end();
}

/// Una constante no es de nadie. Quien la está recorriendo sigue con lo que miraba, convertido, las veces que haga falta; una copia suya es un valor más.
#[test]
fn constants_under_a_view() {
    let decls = "@derive(Format)
enum Forma { Punto, Caja(I64, String), Varias(List<Forma>) }
struct Fila { nombre: String; uno: I64; dos: I64; formas: List<Forma>; }
const filas: List<Fila> = comptime [Fila(nombre: \"a\", uno: 1, dos: 2, formas: []), Fila(nombre: \"un nombre bastante largo\", uno: 3, dos: 4, formas: [Forma.Punto, Forma.Varias([Forma.Caja(7, \"dentro de una caja\")])])];
const sola: Fila = comptime Fila(nombre: \"sola\", uno: 8, dos: 9, formas: [Forma.Punto]);
fn Mira(f: view Fila) -> String { return \"{f.nombre} {f.uno} {f.dos}\"; }
fn Formas(f: view Fila) -> String { return \"{f.formas}\"; }
fn Recorre(todas: view Slice<Fila>) { for f in todas { for g in f.formas { while true { match console.ReadLine() { Ok(Some(x)) => { if x == \"sal\" { return; } Print(\"{Mira(f)} {Formas(f)} {g} {Mira(todas[0])}\"); }, _ => { return; } } } } } }";
    let mut p = Live::start("constantes-vista", &program(decls, "var mia = filas[1];", "if line == \"ve\" { Recorre(filas[0..<2]); } mia.uno += 1; Print(\"{Mira(mia)} {Mira(filas[1])} {Mira(sola)}\");"));
    assert_eq!(p.ask("a"), "un nombre bastante largo 4 4 un nombre bastante largo 3 4 sola 8 9");
    p.send("ve");
    let first = "un nombre bastante largo 3 4 [Forma.Punto, Forma.Varias([Forma.Caja(7, dentro de una caja)])] Forma.Punto a 1 2";
    assert_eq!(p.ask("a"), first);
    // Solo cuenta `mia`.
    p.converts(&[("uno: I64; dos: I64;", "dos: I64; uno: I64;")], 1);
    assert_eq!(p.ask("a"), first);
    p.converts(&[("Punto, Caja(I64, String), Varias(List<Forma>)", "Caja(I64, String), Varias(List<Forma>), Punto")], 3);
    assert_eq!(p.ask("a"), first);
    p.converts(&[("{ nombre: String; dos: I64; uno: I64; formas: List<Forma>; }", "{ uno: I64; formas: List<Forma>; nombre: String; }"), ("dos: 2, ", ""), ("dos: 4, ", ""), ("dos: 9, ", ""), (" {f.dos}", "")], 1);
    assert_eq!(p.ask("a"), "un nombre bastante largo 3 [Forma.Punto, Forma.Varias([Forma.Caja(7, dentro de una caja)])] Forma.Punto a 1");
    assert_eq!(p.ask("sal"), "un nombre bastante largo 5 un nombre bastante largo 3 sola 8");
    let up = format!("struct FilaV1 {{ uno: I64; formas: List<Forma>; nombre: String; }}\nstruct Fila {{ nombre: String; uno: F64; formas: List<Forma>; }}\nimpl reload.Upgrade<FilaV1> for Fila {{ fn Upgrade(old: view FilaV1) -> Result<Fila, String> {UP} {{ return Ok(Fila(\"{{old.nombre}}!\", F64(old.uno) + 0.5, old.formas)); }} }}");
    p.converts(&[("struct Fila { uno: I64; formas: List<Forma>; nombre: String; }", &up), ("uno: 1", "uno: 1.0"), ("uno: 3", "uno: 3.0"), ("uno: 8", "uno: 8.0"), ("mia.uno += 1", "mia.uno += 1.0")], 1);
    assert_eq!(p.ask("a"), "un nombre bastante largo! 6.5 un nombre bastante largo 3.0 sola 8.0");
    p.end();
}

/// Lo que hay que cerrar no se duplica ni se cierra antes de tiempo.
#[test]
fn resources_close_once_and_in_time() {
    let mut p = Live::start("recursos", &program("use std.net;\nstruct Puerta { puerto: net.Listener; n: I64; nombre: String; }\nfn Abre(x: view String) -> Bool { return match net.Listen(\"127.0.0.1:{x}\") { Ok(l) => { value: true; }, Err(e) => { value: false; } }; }",
        "var ps: List<Puerta> = []; match net.Listen(\"127.0.0.1:0\") { Ok(move l) => { edit ps.Push(Puerta(move l, 1, \"p\")); }, Err(e) => { Fail(\"no hay puerto\"); } }\n    let puerto = ps[0].puerto.Port();", "Print(\"{Abre(\"{puerto}\")} {ps[0].n}\");"));
    assert_eq!(p.ask("a"), "false 1");
    let up = format!("struct PuertaV1 {{ puerto: net.Listener; n: I64; nombre: String; }}\nstruct Puerta {{ puerto: net.Listener; n: F64; nombre: String; }}\nimpl reload.Upgrade<PuertaV1> for Puerta {{ fn Upgrade(old: view PuertaV1) -> Result<Puerta, String> {UP} {{ return Err(\"no\"); }} }}");
    p.stays(&[("struct Puerta { puerto: net.Listener; n: I64; nombre: String; }", &up), ("move l, 1,", "move l, 1.0,")], "frame_layout_changed", "hay que cerrar");
    assert_eq!(p.ask("a"), "false 1");
    // Cambia lo de al lado: el puerto sigue abierto.
    p.converts(&[("puerto: net.Listener; n: I64; nombre: String;", "nombre: String; puerto: net.Listener; n: I64;"), ("Puerta(move l, 1, \"p\")", "Puerta(\"p\", move l, 1)")], 1);
    assert_eq!(p.ask("a"), "false 1");
    // Sin ese campo, se cierra.
    p.converts(&[("puerto: net.Listener; n: I64;", "n: I64;"), ("Puerta(\"p\", move l, 1)", "Puerta(\"p\", 1)"), ("ps[0].puerto.Port()", "0")], 1);
    p.ask("a");
    assert_eq!(p.ask("a"), "true 1");
    p.end();
}

/// Lo que no se puede: la clave de un mapa, y un valor en un bloque de memoria.
#[test]
fn keys_and_raw_memory_ask_for_a_restart() {
    let mut p = Live::start("claves", &program("@derive(PartialEq, Hash)\nstruct K { a: I64; b: I64; }", "var m: Map<K, I64> = NewMap(); edit m.Set(K(1, 2), 3);", "Print(\"{m.Get(K(1, 2)).Or(0)}\");"));
    assert_eq!(p.ask("a"), "3");
    p.stays(&[("a: I64; b: I64;", "b: I64; a: I64;"), ("K(1, 2)", "K(2, 1)")], "frame_layout_changed", "clave de un `Map`");
    assert_eq!(p.ask("a"), "3");
    p.end();
}

/// Tareas paradas a medias, con el valor en sus variables, en un `Mutex` y en lo que devuelven; con uno y con varios hilos.
#[test]
fn tasks_keep_their_values() {
    for threads in ["", "executor: migrable"] {
        let decls = format!("struct N {{ v: I64; }}
async fn Suma(all: move task.Mutex<List<N>>, me: move I64) -> N {{
    var mio = N(me);
    while mio.v < 1000000 {{ mio.v += 1; with all.Lock() as l {{ l[me].v = mio.v; }} await task.Sleep(1); with all.Lock() as l {{ if l[me].v < 0 {{ return move mio; }} }} }}
    return move mio;
}}
async fn Lector(all: view task.Mutex<List<N>>) {{
    while true {{ match console.ReadLine() {{
        Ok(Some(line)) => {{ var ok = true; var t = \"\"; with all.Lock() as l {{ for x in l {{ if x.v <= 0 {{ ok = false; }} t = \"{{t}} {{x.v}}\"; }} }} Print(\"{{ok}}{{t}}\"); }}
        _ => {{ with all.Lock() as l {{ for i in 0..<Len(l) {{ l[i].v = -1; }} }} return; }}
    }} await task.Sleep(3); }}
}}
async fn Todo() {{
    var start: List<N> = [];
    for i in 0..<5 {{ edit start.Push(N(i + 1)); }}
    let all = task.NewMutex(move start);
    region r(capacity: 0{}{threads}) {{
        var hands: List<TaskHandle<N>> = [];
        for i in 0..<5 {{ edit hands.Push(r.Spawn(Suma(all, i))); }}
        await Lector(all);
        for i in 0..<20 {{ with all.Lock() as l {{ for k in 0..<Len(l) {{ l[k].v = -1; }} }} await task.Sleep(1); }}
        for h in hands {{ r.RequestCancel(h); }}
    }}
}}", if threads.is_empty() { "" } else { ", " });
        let src = format!("use std.console;\nuse std.reload;\nuse std.task;\n{decls}\nfn Main() {{ task.Run(Todo()); Print(\"fin\"); }}\n");
        let mut p = Live::start(if threads.is_empty() { "tareas" } else { "tareas-hilos" }, &src);
        assert!(p.ask("a").starts_with("true "));
        std::thread::sleep(Duration::from_millis(30));
        p.ask("a");
        // Cinco en la lista y cinco en las tareas.
        let s = p.change(&[("struct N { v: I64; }", &format!("struct NV1 {{ v: I64; }}\nstruct N {{ s: String; v: I64; }}\nimpl reload.Upgrade<NV1> for N {{ fn Upgrade(old: view NV1) -> Result<N, String> {UP} {{ return Ok(N(\"!\", old.v + 500000)); }} }}")), ("N(i + 1)", "N(\"\", i + 1)"), ("N(me)", "N(\"\", me)"), ("{t} {x.v}", "{t} {x.v}{x.s}")]);
        assert!(s.contains("\"applied\"") && s.contains("\"converted\":10"), "{s}");
        for _ in 0..5 {
            p.ask("b");
            let s = p.ask("b");
            assert!(s.starts_with("true ") && s[5..].split(' ').all(|x| x.ends_with('!') && x.trim_end_matches('!').parse::<i64>().unwrap() > 500000), "{s}");
        }
        assert_eq!(p.end().last().map(String::as_str), Some("fin"));
    }
}

/// Genéricos, y tipos dentro de otros que también cambian: el de antes se escribe entero.
#[test]
fn nested_and_generic_types() {
    let mut p = Live::start("dentro", &program("struct D { calle: String; }\nstruct U { n: I64; ds: List<D>; }\nstruct Par<A> { a: A; b: A; }",
        "var us: List<U> = [U(1, [D(\"x\"), D(\"y\")])]; let q = Par(1, 2); let r = Par(\"s\", \"t\");", "us[0].n += 1; Print(\"{us[0].n} {us[0].ds[1].calle} {q.a}{q.b} {r.a}{r.b}\");"));
    assert_eq!(p.ask("a"), "2 y 12 st");
    p.converts(&[("struct D { calle: String; }\nstruct U { n: I64; ds: List<D>; }", &format!("struct DV1 {{ calle: String; }}\nstruct UV1 {{ n: I64; ds: List<DV1>; }}\nstruct D {{ calle: String; num: I64; }}\nstruct U {{ n: F64; ds: List<D>; }}
impl reload.Upgrade<DV1> for D {{ fn Upgrade(old: view DV1) -> Result<D, String> {UP} {{ return Ok(D(\"{{old.calle}}{{old.calle}}\", 9)); }} }}
impl reload.Upgrade<UV1> for U {{ fn Upgrade(old: view UV1) -> Result<U, String> {UP} {{ var ds: List<D> = []; for d in old.ds {{ edit ds.Push(D.Upgrade(d)?); }} return Ok(U(F64(old.n), move ds)); }} }}")),
        ("U(1, [D(\"x\"), D(\"y\")])", "U(1.0, [D(\"x\", 1), D(\"y\", 2)])"), ("us[0].n += 1", "us[0].n += 1.0")], 1);
    assert_eq!(p.ask("a"), "3.0 yy 12 st");
    p.converts(&[("struct Par<A> { a: A; b: A; }", &format!("struct ParV1<A> {{ a: A; b: A; }}\nstruct Par<A> {{ xs: List<A>; }}\nimpl<A: Copy> reload.Upgrade<ParV1<A>> for Par<A> {{ fn Upgrade(old: view ParV1<A>) -> Result<Par<A>, String> {UP} {{ return Ok(Par([old.a, old.b])); }} }}")), ("Par(1, 2)", "Par([1, 2])"), ("Par(\"s\", \"t\")", "Par([\"s\", \"t\"])"), ("{q.a}{q.b} {r.a}{r.b}", "{q.xs} {r.xs}")], 2);
    assert!(p.ask("a").contains("[1, 2]"), "{}", p.ask("a"));
    p.end();
}

// ---- Al azar ----
// Tipos, valores y cambios al azar. Lo que escribe el programa cambiado en marcha tiene que ser lo que escribe uno que empieza ya con los valores
// convertidos, que los calcula esta prueba por su cuenta.

struct Dice(u64);
impl Dice { fn roll(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n as u64) as usize } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty { Int, Text, Bool, Real, One(usize), Many(usize), Maybe(usize), Held(usize) }
#[derive(Clone)]
enum Val { Int(i64), Text(String), Bool(bool), Real(i64), One(Vec<Val>), Many(Vec<Vec<Val>>), Maybe(Option<Vec<Val>>), Held(Vec<Val>) }
/// De qué campo sale cada uno del tipo nuevo; `None`, uno nuevo con lo que lleva.
type Change = Vec<Option<usize>>;
type Types = Vec<Vec<(String, Ty)>>;

impl Ty {
    fn text(self, v1: bool, touched: &[bool]) -> String {
        let n = |k: usize| format!("T{k}{}", if v1 && touched[k] { "V1" } else { "" });
        match self { Ty::Int => "I64".into(), Ty::Text => "String".into(), Ty::Bool => "Bool".into(), Ty::Real => "F64".into(), Ty::One(k) => n(k), Ty::Many(k) => format!("List<{}>", n(k)), Ty::Maybe(k) => format!("Option<{}>", n(k)), Ty::Held(k) => format!("Shared<{}>", n(k)) }
    }
    fn inside(self) -> Option<usize> { match self { Ty::One(k) | Ty::Many(k) | Ty::Maybe(k) | Ty::Held(k) => Some(k), _ => None } }
}
fn make(d: &mut Dice, types: &Types, k: usize) -> Vec<Val> {
    types[k].iter().map(|(_, t)| match t {
        Ty::Int => Val::Int(d.roll(100) as i64), Ty::Text => Val::Text(format!("s{}", d.roll(100))), Ty::Bool => Val::Bool(d.roll(2) == 0), Ty::Real => Val::Real(d.roll(100) as i64),
        Ty::One(k) => Val::One(make(d, types, *k)), Ty::Many(k) => Val::Many((0..d.roll(3)).map(|_| make(d, types, *k)).collect()), Ty::Maybe(k) => Val::Maybe((d.roll(2) == 0).then(|| make(d, types, *k))), Ty::Held(k) => Val::Held(make(d, types, *k)),
    }).collect()
}
fn literal(k: usize, v: &[Val], t: &Types) -> String {
    let all: Vec<String> = v.iter().zip(&t[k]).map(|(v, (_, x))| { let k = x.inside().unwrap_or(0); match v {
        Val::Int(n) => n.to_string(), Val::Text(s) => format!("\"{s}\""), Val::Bool(b) => b.to_string(), Val::Real(n) => format!("{n}.0"), Val::One(v) => literal(k, v, t),
        Val::Many(v) => format!("[{}]", v.iter().map(|v| literal(k, v, t)).collect::<Vec<_>>().join(", ")), Val::Maybe(None) => "None".into(), Val::Maybe(Some(v)) => format!("Some({})", literal(k, v, t)), Val::Held(v) => format!("Shared({})", literal(k, v, t)),
    } }).collect();
    format!("T{k}({})", all.join(", "))
}
/// El valor convertido, sin mirar cómo lo hace Nexo.
fn convert(k: usize, v: &[Val], old: &Types, new: &Types, how: &[Change]) -> Vec<Val> {
    let go = |k: usize, v: &[Val]| convert(k, v, old, new, how);
    how[k].iter().zip(&new[k]).map(|(from, (_, t))| match from {
        None => match t { Ty::Int => Val::Int(-5), Ty::Text => Val::Text("nuevo".into()), Ty::Bool => Val::Bool(true), _ => Val::Real(3) },
        Some(i) => { let k = old[k][*i].1.inside().unwrap_or(0); match (&v[*i], t) {
            (Val::Int(n), Ty::Real) => Val::Real(*n), (Val::One(v), _) => Val::One(go(k, v)), (Val::Many(v), _) => Val::Many(v.iter().map(|v| go(k, v)).collect()),
            (Val::Maybe(v), _) => Val::Maybe(v.as_ref().map(|v| go(k, v))), (Val::Held(v), _) => Val::Held(go(k, v)), (v, _) => v.clone(),
        } }
    }).collect()
}
#[test]
fn random_types_match_a_clean_start() {
    let seed: u64 = std::env::var("NEXO_SEMILLA").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for round in 0..6 {
        const N: usize = 5;
        let mut types: Types = vec![];
        for k in 0..N {
            let n = 1 + d.roll(4);
            types.push((0..n).map(|i| (format!("f{i}"), match d.roll(if k == 0 { 4 } else { 9 }) { 0 => Ty::Int, 1 => Ty::Text, 2 => Ty::Bool, 3 => Ty::Real, 4 | 5 => Ty::One(d.roll(k)), 6 => Ty::Many(d.roll(k)), 7 => Ty::Maybe(d.roll(k)), _ => Ty::Held(d.roll(k)) })).collect());
        }
        let mut state: Vec<Vec<Val>> = (0..3).map(|_| make(&mut d, &types, N - 1)).collect();
        let show = "for x in s { Print(\"{x}\"); } Print(\".\");";
        let text = |types: &Types, extra: &str, state: &[Vec<Val>]| {
            let decls: String = types.iter().enumerate().map(|(k, f)| format!("@derive(Format)\nstruct T{k} {{ {} }}\n", f.iter().map(|(n, t)| format!("{n}: {};", t.text(false, &[]))).collect::<Vec<_>>().join(" "))).collect();
            program(&format!("{decls}{extra}"), &format!("var s: List<T{}> = [{}];", N - 1, state.iter().map(|v| literal(N - 1, v, types)).collect::<Vec<_>>().join(", ")), show)
        };
        let read = |p: &mut Live| { p.send("x"); let mut all = vec![]; loop { let l = p.line(); if l == "." { return all; } all.push(l); } };
        let first = text(&types, "", &state);
        let mut p = Live::start(&format!("azar{seed}-{round}"), &first);
        read(&mut p);
        for step in 0..3 {
            // Qué cambia en cada tipo.
            let (mut next, mut how): (Types, Vec<Change>) = (vec![], vec![]);
            let mut explicit = vec![false; N];
            for k in 0..N {
                let mut c: Change = (0..types[k].len()).map(Some).collect();
                let mut f = types[k].clone();
                match d.roll(5) {
                    0 => { let i = d.roll(c.len()); c.swap(0, i); f.swap(0, i); }
                    1 if c.len() > 1 => { let i = d.roll(c.len()); c.remove(i); f.remove(i); }
                    2 => { let i = d.roll(c.len() + 1); c.insert(i, None); f.insert(i, (format!("n{round}{step}"), [Ty::Int, Ty::Text, Ty::Bool, Ty::Real][d.roll(4)])); explicit[k] = true; }
                    3 => if let Some(i) = f.iter().position(|x| x.1 == Ty::Int) { f[i].1 = Ty::Real; explicit[k] = true; },
                    _ => {}
                }
                next.push(f);
                how.push(c);
            }
            let mut touched: Vec<bool> = (0..N).map(|k| next[k] != types[k]).collect();
            for k in 0..N { touched[k] |= types[k].iter().any(|(_, t)| t.inside().is_some_and(|i| touched[i])); }
            if !touched[N - 1] { continue; }
            // Con uno explícito, los que lleva dentro también; y lo compartido que cambia no puede ir dentro de uno explícito.
            for k in (0..N).rev() { if explicit[k] && touched[k] { for (_, t) in &types[k] { if let Some(i) = t.inside() && touched[i] { explicit[i] = true; } } } }
            let held = |k: usize| { let (mut left, mut any) = (vec![k], false); while let Some(k) = left.pop() { for (_, t) in &types[k] { if let Some(i) = t.inside() { any |= matches!(t, Ty::Held(_)) && touched[i]; left.push(i); } } } any };
            if (0..N).any(|k| explicit[k] && held(k)) { continue; }
            let mut extra = String::new();
            for k in 0..N {
                if !touched[k] || !explicit[k] { continue; }
                extra += &format!("struct T{k}V1 {{ {} }}\n", types[k].iter().map(|(n, t)| format!("{n}: {};", t.text(true, &touched))).collect::<Vec<_>>().join(" "));
                let (mut before, mut args) = (String::new(), vec![]);
                for (at, (from, (_, t))) in how[k].iter().zip(&next[k]).enumerate() {
                    let Some(i) = from else { args.push(match t { Ty::Int => "-5", Ty::Text => "\"nuevo\"", Ty::Bool => "true", _ => "3.0" }.to_owned()); continue };
                    let (n, was) = &types[k][*i];
                    args.push(match was {
                        Ty::Int if *t == Ty::Real => format!("F64(old.{n})"),
                        Ty::One(j) if touched[*j] => format!("T{j}.Upgrade(old.{n})?"),
                        Ty::Many(j) if touched[*j] => { before += &format!("var l{at}: List<T{j}> = []; for x in old.{n} {{ edit l{at}.Push(T{j}.Upgrade(x)?); }} "); format!("move l{at}") }
                        Ty::Maybe(j) if touched[*j] => { before += &format!("var l{at}: Option<T{j}> = None; match old.{n} {{ Some(x) => {{ l{at} = Some(T{j}.Upgrade(x)?); }}, None => {{}} }} "); format!("move l{at}") }
                        _ => format!("old.{n}"),
                    });
                }
                extra += &format!("impl reload.Upgrade<T{k}V1> for T{k} {{ fn Upgrade(old: view T{k}V1) -> Result<T{k}, String> {UP} {{ {before}return Ok(T{k}({})); }} }}\n", args.join(", "));
            }
            state = state.iter().map(|v| convert(N - 1, v, &types, &next, &how)).collect();
            types = next;
            p.src = text(&types, &extra, &state);
            let s = p.edit("", "");
            assert!(s.starts_with("{\"reload\":\"applied\""), "semilla {seed}, {round}.{step}: {s}\n{}", p.src);
            read(&mut p);
            let mut clean = Live::start(&format!("limpio{seed}-{round}"), &p.src.clone());
            assert_eq!(read(&mut p), read(&mut clean), "semilla {seed}, {round}.{step}\n{}", p.src);
            clean.end();
        }
        p.end();
    }
}
