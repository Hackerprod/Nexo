//! Cada externa debe dar lo mismo en el intérprete (src/rt.rs) y en C (rt/nx_std.h).
//! Las llamadas se escriben como texto, las ejecutan los dos y se comparan las salidas.
use nexo::rt::{self, Ext, Host};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::OnceLock;

fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

fn write(value: &Ext) -> String {
    let list = |k: &str, items: Vec<String>| items.iter().fold(k.to_owned(), |s, i| s + "," + i);
    match value {
        Ext::Unit => "u".into(),
        Ext::Bool(v) => format!("b{}", i32::from(*v)),
        Ext::Int(v) => format!("i{v}"),
        Ext::Float(v) => format!("f{:x}", v.to_bits()),
        Ext::Str(v) => format!("s{}", hex(v)),
        Ext::Strs(v) => list("S", v.iter().map(|s| hex(s)).collect()),
        Ext::Ints(v) => list("I", v.iter().map(i64::to_string).collect()),
        Ext::Bytes(v) => list("B", v.iter().map(u8::to_string).collect()),
        Ext::Res(v, _) => format!("r{}", i32::from(*v != 0)),
    }
}

fn s(text: &str) -> Ext {
    Ext::Str(Rc::new(text.to_owned()))
}

fn driver() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();
    DRIVER.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("driver.exe");
        let source = root.join("tests/biblioteca/driver.c");
        if cfg!(windows) {
            // El mismo buscador que `nexo build`: encuentra Visual Studio sin consola de desarrollo.
            let code = std::fs::read_to_string(source).unwrap();
            let extra = vec![format!("-I{}", root.join("rt").display())];
            nexo::toolchain::build(&code, &nexo::toolchain::Options { output: out.clone(), debug: true, extra, ..Default::default() }).unwrap();
            return out;
        }
        let mut build = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
        build.args(["-std=c11", "-g", "-O1", "-Wall", "-Wextra", "-Werror", "-Wno-unused-function"]);
        build.args(["-fsanitize=address,undefined", "-fno-sanitize-recover", "-I"]).arg(root.join("rt"));
        build.arg(source).arg("-o").arg(&out).args(["-lm", "-pthread"]);
        assert!(build.status().expect("compilador de C").success());
        out
    })
}

fn native(args: &[&str], input: &[u8]) -> String {
    let mut child = Command::new(driver())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let feed = std::thread::spawn(move || stdin.write_all(&input));
    let out = child.wait_with_output().unwrap();
    feed.join().unwrap().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    String::from_utf8(out.stdout).unwrap()
}

type Call = (&'static str, Vec<Ext>);

/// `Res(0)` en una llamada quiere decir «el archivo abierto en este momento».
fn interpreted(calls: &[Call]) -> String {
    let mut host = Host::with_streams(
        Box::new(Cursor::new(Vec::new())),
        Box::new(std::io::sink()),
        Box::new(std::io::sink()),
        vec![],
    );
    let mut open = 0;
    let mut out = String::new();
    for (name, args) in calls {
        let mut args = args.clone();
        for arg in &mut args {
            if let Ext::Res(id, _) = arg {
                *id = open;
            }
        }
        let result = rt::lookup(name).unwrap_or_else(|| panic!("falta {name}"))(&mut args, &mut host);
        out += &write(&result);
        for arg in &args {
            out += &format!(" {}", write(arg));
            if let Ext::Res(id, _) = arg {
                open = *id;
            }
        }
        out.push('\n');
    }
    out
}

fn script(calls: &[Call]) -> String {
    calls.iter().fold(String::new(), |mut text, (name, args)| {
        text += name;
        for arg in args {
            text.push(' ');
            text += &write(arg);
        }
        text + "\n"
    })
}

fn compare(calls: &[Call], native: &str, interpreted: &str) {
    for ((call, n), i) in calls.iter().zip(native.lines()).zip(interpreted.lines()) {
        assert_eq!(n, i, "nativo e intérprete difieren en {call:?}");
    }
    assert_eq!(native.lines().count(), calls.len());
}

fn texts() -> Vec<String> {
    let mut all: Vec<String> = [
        "", "a", "abc", "é🙂", "e\u{301}", "  hola  mundo ", "\u{3000}ñ\u{a0}", "a\nb\r\nc\n", "\n\n", "\r\n", "x\r",
        "a,b,,c,", ",", "aaaa", "aa", "ñandú", "ÑANDÚ ß ÿ Ÿ ĸ ŉ ſ ı İ µ × ÷", "άέήίόύώ ΐ ς σ Σ", "жёЖЁ ѐџ", "\0x\0",
        "123", "-9223372036854775808", "\u{10FFFF}\u{7FF}\u{800}\u{FFFF}\u{10000}", "€", "日本語 テキスト",
    ]
    .map(String::from)
    .into();
    // Generador sencillo y fijo: mezcla trozos para cubrir combinaciones.
    let mut seed = 7u64;
    let pieces = ["a", "b", "aa", " ", "\n", "\r\n", ",", "é", "🙂", "Ñ", "\t", "\u{2003}", "ab"];
    for _ in 0..150 {
        let mut text = String::new();
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut bits = seed >> 8;
        for _ in 0..seed >> 61 {
            text += pieces[(bits % 13) as usize];
            bits /= 13;
        }
        all.push(text);
    }
    all
}

#[test]
fn text_matches() {
    let texts = texts();
    let mut calls: Vec<Call> = vec![];
    for (n, text) in texts.iter().enumerate() {
        for name in [
            "text_byte_len", "text_scalar_len", "text_trim_start", "text_trim_end", "text_words", "text_lines",
            "text_upper", "text_lower", "text_scalars", "text_graphemes", "text_to_bytes",
        ] {
            calls.push((name, vec![s(text)]));
        }
        for at in -1..=text.len() as i64 + 1 {
            calls.push(("text_byte_at", vec![s(text), Ext::Int(at)]));
            calls.push(("text_is_boundary", vec![s(text), Ext::Int(at)]));
            calls.push(("text_slice", vec![s(text), Ext::Int(1), Ext::Int(at)]));
            calls.push(("text_slice", vec![s(text), Ext::Int(at), Ext::Int(text.len() as i64)]));
        }
        for part in ["", "a", "aa", ",", "é", "\n", &texts[(n * 7 + 3) % texts.len()], text] {
            for name in ["text_starts_with", "text_ends_with", "text_split", "text_append", "text_find_last"] {
                calls.push((name, vec![s(text), s(part)]));
            }
            for from in [-1, 0, 1, 2, 5] {
                calls.push(("text_find", vec![s(text), s(part), Ext::Int(from)]));
            }
            for to in ["", "xyz", "é"] {
                calls.push(("text_replace", vec![s(text), s(part), s(to)]));
            }
            let parts = text.split(' ').map(|p| Rc::new(p.to_owned())).collect();
            calls.push(("text_join", vec![Ext::Strs(parts), s(part)]));
        }
        for count in [-1, 0, 1, 3] {
            calls.push(("text_repeat", vec![s(text), Ext::Int(count)]));
        }
        let codes = text.chars().map(|c| i64::from(u32::from(c))).collect();
        calls.push(("text_from_bytes", vec![Ext::Ints(text.bytes().map(i64::from).collect()), s("")]));
        calls.push(("text_from_scalars", vec![Ext::Ints(codes), s("")]));
        // Entero, y sin su primer byte: a menudo ya no es UTF-8.
        for from in [0, 1] { calls.push(("text_of_bytes", vec![Ext::Bytes(text.bytes().skip(from).collect()), s("queda")])); }
    }
    for bad in [-1, 0xD800, 0xDFFF, 0x110000, i64::MIN, 0x1_0000_0041] {
        calls.push(("text_from_scalars", vec![Ext::Ints(vec![65, bad]), s("queda")]));
        calls.push(("text_from_bytes", vec![Ext::Ints(vec![65, bad]), s("queda")]));
    }
    compare(&calls, &native(&[], script(&calls).as_bytes()), &interpreted(&calls));
}

/// Las letras de cada caso de Unicode, en los dos motores.
#[test]
fn letters_follow_unicode() {
    let read = |line: &str| -> Vec<Rc<String>> {
        line.split('/').map(|l| Rc::new(l.split_whitespace().map(|n| char::from_u32(u32::from_str_radix(n, 16).unwrap()).unwrap()).collect())).collect()
    };
    let cases: Vec<Vec<Rc<String>>> = include_str!("biblioteca/letras.txt").lines().filter(|l| !l.starts_with('#')).map(read).collect();
    assert!(cases.len() > 800);
    // Cada caso solo, y detrás del anterior: el estado de uno no llega al siguiente si entre los dos hay un salto.
    let mut calls: Vec<Call> = vec![];
    let mut want = vec![];
    for (i, c) in cases.iter().enumerate() {
        let joined = |c: &[Rc<String>]| c.iter().map(|l| l.as_str()).collect::<String>();
        calls.push(("text_graphemes", vec![s(&joined(c))]));
        want.push(c.clone());
        let mut both = cases[i.saturating_sub(1)].clone();
        both.push(Rc::new("\t".into()));
        both.extend(c.iter().cloned());
        calls.push(("text_graphemes", vec![s(&joined(&both))]));
        want.push(both);
    }
    let all = interpreted(&calls);
    compare(&calls, &native(&[], script(&calls).as_bytes()), &all);
    for (got, want) in all.lines().zip(want) { assert_eq!(got.split(' ').next().unwrap(), write(&Ext::Strs(want))); }
}

/// Todo carácter de las tablas cambia como dice Unicode, y el resto queda igual.
#[test]
fn case_follows_unicode() {
    let all: String = ('\0'..='\u{52F}').collect();
    let calls: Vec<Call> = vec![("text_upper", vec![s(&all)]), ("text_lower", vec![s(&all)])];
    compare(&calls, &native(&[], script(&calls).as_bytes()), &interpreted(&calls));
    let mut host = Host::with_streams(
        Box::new(std::io::empty()), Box::new(std::io::sink()), Box::new(std::io::sink()), vec![],
    );
    let mut upper = |c: char| {
        let Ext::Str(out) = rt::lookup("text_upper").unwrap()(&mut [s(&c.to_string())], &mut host) else { panic!() };
        out.chars().next().unwrap()
    };
    for c in "abcxyzáéíóúüñçàèìòùâêîôûãõäëïöåøæþýÿąćęłńśźżčďěňřšťůžőűğşœαβγωάέήίόύώςабвгдеёжзя".chars() {
        assert_eq!(c.to_uppercase().next().unwrap(), upper(c), "{c}");
    }
}

#[test]
fn numbers_match() {
    let mut calls: Vec<Call> = vec![];
    for text in [
        "", "-", "0", "-0", "007", "+1", " 1", "1 ", "9223372036854775807", "9223372036854775808",
        "-9223372036854775808", "-9223372036854775809", "99999999999999999999999x", "99999999999999999999999", "1_0", "١",
        "18446744073709551616", "1.5", "-1.5e3", "1e", "1.", ".5", "1e400", "-1e400", "1e-400", "0.1", "2.5", "1E+2",
        "inf", "nan", "0x10", "123456789012345678901234567890.5", "4.35", "1e22", "1e23", "5e-324",
    ] {
        calls.push(("parse_i64", vec![s(text), Ext::Int(5)]));
        calls.push(("parse_f64", vec![s(text), Ext::Float(5.0)]));
    }
    for x in [0.0, -0.0, 0.5, 1.5, 2.5, -2.5, 0.125, 0.1, 1e300, -1e-9, 2.675, 1e16, f64::INFINITY, f64::NAN, 99.995] {
        for d in [-1, 0, 1, 2, 3, 17, 40] {
            calls.push(("text_fixed", vec![Ext::Float(x), Ext::Int(d)]));
        }
        if !x.is_nan() {
            for name in ["math_floor", "math_ceil", "math_round"] {
                calls.push((name, vec![Ext::Float(x)]));
            }
            calls.push(("math_sqrt", vec![Ext::Float(x.abs())]));
            calls.push(("math_pow", vec![Ext::Float(x.abs()), Ext::Float(2.0)]));
        }
    }
    compare(&calls, &native(&[], script(&calls).as_bytes()), &interpreted(&calls));
}

#[test]
fn errors_match() {
    let mut calls: Vec<Call> = vec![];
    for code in (-9310..-8990).chain(-3..45) {
        calls.push(("app_describe", vec![Ext::Int(code)]));
        calls.push(("app_report", vec![Ext::Int(code)]));
    }
    let report = |code| ("app_report", vec![Ext::Int(code)]);
    calls.push(("fs_read_text", vec![s("no/existe.txt"), s("")]));
    calls.extend([report(-9201), report(-9202)]);
    calls.push(("fs_delete", vec![s("")]));
    calls.extend([report(-9201), report(-9206)]);
    calls.push(("app_fail", vec![s("falta el año")]));
    calls.push(report(-1));
    let shown = interpreted(&calls);
    compare(&calls, &native(&[], script(&calls).as_bytes()), &shown);
    assert!(shown.contains(&hex("no existe el archivo o la carpeta: no/existe.txt (-9201)")));
    assert!(shown.ends_with(&format!("s{} i-1\n", hex("falta el año"))));
}

fn file_calls(root: &Path) -> Vec<Call> {
    let p = |name: &str| s(&format!("{}/{name}", root.display()));
    let (no, yes) = (Ext::Bool(false), Ext::Bool(true));
    let unset = || s("queda");
    let mut calls: Vec<Call> = vec![
        ("fs_read_text", vec![p("no.txt"), unset()]),
        ("fs_write_text", vec![p("año ñandú 🙂.txt"), s("uno\r\ndós\n"), no.clone()]),
        ("fs_write_text", vec![p("año ñandú 🙂.txt"), s("tres"), yes.clone()]),
        ("fs_read_text", vec![p("año ñandú 🙂.txt"), unset()]),
        ("fs_size", vec![p("año ñandú 🙂.txt"), Ext::Int(7)]),
        ("fs_write_text", vec![p("año ñandú 🙂.txt"), s("nuevo"), no.clone()]),
        ("fs_read_text", vec![p("año ñandú 🙂.txt"), unset()]),
        ("fs_write_text", vec![p("no/x.txt"), s("x"), no.clone()]),
        ("fs_write_text", vec![p("nuevo.txt"), s("añadido"), yes.clone()]),
        ("fs_write_bytes", vec![p("datos.bin"), Ext::Bytes((0..=255).collect()), no.clone()]),
        ("fs_write_bytes", vec![p("datos.bin"), Ext::Bytes(vec![0, 255, 13, 10]), yes.clone()]),
        ("fs_read_bytes", vec![p("datos.bin"), Ext::Bytes(vec![1])]),
        ("fs_read_text", vec![p("datos.bin"), unset()]),
        ("fs_write_bytes", vec![p("datos.bin"), Ext::Bytes(vec![]), no.clone()]),
        ("fs_read_bytes", vec![p("datos.bin"), Ext::Bytes(vec![1])]),
        ("fs_read_bytes", vec![p("no.bin"), Ext::Bytes(vec![1])]),
        ("fs_read_bytes", vec![p("a"), Ext::Bytes(vec![1])]),
        ("fs_write_bytes", vec![p("a"), Ext::Bytes(vec![1]), no.clone()]),
        ("fs_write_bytes", vec![p("grande.bin"), Ext::Bytes((0..200_000u32).map(|n| (n * 7 >> 3) as u8).collect()), no.clone()]),
        ("fs_read_bytes", vec![p("grande.bin"), Ext::Bytes(vec![])]),
        ("fs_delete", vec![p("grande.bin")]),
        ("fs_delete", vec![p("datos.bin")]),
        ("fs_write_text", vec![p("marca.txt"), s("\u{feff}con marca\nfin"), no.clone()]),
        ("fs_read_text", vec![p("marca.txt"), unset()]),
        ("fs_read_text", vec![p("roto.txt"), unset()]),
        ("fs_read_text", vec![p("vacio.txt"), unset()]),
        ("fs_write_text", vec![p("vacio.txt"), s(""), no.clone()]),
        ("fs_read_text", vec![p("vacio.txt"), unset()]),
        ("fs_create_dir", vec![p("a/b/ç")]),
        ("fs_create_dir", vec![p("a/b/ç")]),
        ("fs_create_dir", vec![p("nuevo.txt")]),
        ("fs_create_dir", vec![p("nuevo.txt/x/y")]),
        ("fs_read_text", vec![p("nuevo.txt/x"), unset()]),
        ("fs_read_text", vec![p("a"), unset()]),
        ("fs_write_text", vec![p("a"), s("x"), no.clone()]),
        ("fs_size", vec![p("a"), Ext::Int(7)]),
        ("fs_size", vec![p("no"), Ext::Int(7)]),
        ("fs_delete", vec![p("a")]),
        ("fs_delete_dir", vec![p("a")]),
        ("fs_delete_dir", vec![p("nuevo.txt")]),
        ("fs_delete_dir", vec![p("no")]),
        ("fs_list_dir", vec![p(""), Ext::Strs(vec![])]),
        ("fs_list_dir", vec![p("a/b/ç"), Ext::Strs(vec![Rc::new("se va".into())])]),
        ("fs_list_dir", vec![p("no"), Ext::Strs(vec![])]),
        ("fs_list_dir", vec![p("nuevo.txt"), Ext::Strs(vec![])]),
        ("fs_rename", vec![p("nuevo.txt"), p("marca.txt")]),
        ("fs_rename", vec![p("nuevo.txt"), p("a/movido.txt")]),
        ("fs_rename", vec![p("nuevo.txt"), p("otro.txt")]),
        ("fs_exists", vec![p("a/movido.txt")]),
        ("fs_exists", vec![p("a")]),
        ("fs_exists", vec![p("nuevo.txt")]),
        ("fs_is_dir", vec![p("a")]),
        ("fs_is_dir", vec![p("a/movido.txt")]),
        ("fs_delete", vec![p("a/movido.txt")]),
        ("fs_delete", vec![p("a/movido.txt")]),
        ("fs_delete_dir", vec![p("a/b/ç")]),
    ];
    for bad in ["", "x\0y"] {
        calls.push(("fs_exists", vec![s(bad)]));
        calls.push(("fs_read_text", vec![s(bad), unset()]));
        calls.push(("fs_create_dir", vec![s(bad)]));
        calls.push(("fs_rename", vec![p("marca.txt"), s(bad)]));
    }
    // Archivos abiertos: escribir, añadir y leer por líneas, con una más larga que el búfer.
    let file = || Ext::Res(0, 0);
    let long = "ñ".repeat(100_000);
    calls.push(("file_open", vec![p("abierto.txt"), Ext::Int(1), file()]));
    for line in ["uno", "", "\u{feff}no es marca", &long, "fin"] {
        calls.push(("file_write", vec![file(), s(line), yes.clone()]));
    }
    for _ in 0..3000 {
        calls.push(("file_write", vec![file(), s("línea repetida de relleno"), yes.clone()]));
    }
    calls.push(("file_read_line", vec![file(), unset()]));
    calls.push(("file_close", vec![file()]));
    calls.push(("file_close", vec![file()]));
    calls.push(("file_write", vec![file(), s("x"), no.clone()]));
    calls.push(("file_open", vec![p("abierto.txt"), Ext::Int(2), file()]));
    calls.push(("file_write", vec![file(), s("sin salto"), no]));
    calls.push(("file_close", vec![file()]));
    calls.push(("fs_size", vec![p("abierto.txt"), Ext::Int(0)]));
    calls.push(("file_open", vec![p("abierto.txt"), Ext::Int(0), file()]));
    calls.push(("file_write", vec![file(), s("x"), yes]));
    for _ in 0..3008 {
        calls.push(("file_read_line", vec![file(), unset()]));
    }
    calls.push(("file_close", vec![file()]));
    calls.push(("file_open", vec![p("no.txt"), Ext::Int(0), file()]));
    calls.push(("file_open", vec![p("a"), Ext::Int(0), file()]));
    calls
}

#[test]
fn files_match() {
    // Cada lado trabaja en su carpeta vacía, con la misma ruta relativa al final.
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("archivos");
    let mut outputs = vec![];
    for side in ["i", "n"] {
        let root = base.join(side);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("roto.txt"), b"a\xff\xfeb").unwrap();
        let calls = file_calls(&root);
        let out = if side == "i" { interpreted(&calls) } else { native(&[], script(&calls).as_bytes()) };
        // La ruta de cada lado sale en los argumentos: se iguala para comparar.
        outputs.push(out.replace(&hex(&root.display().to_string()), ""));
    }
    let calls = file_calls(Path::new(""));
    compare(&calls, &outputs[1], &outputs[0]);
    assert!(outputs[0].starts_with("i-9201 "));
    assert!(outputs[0].contains(&format!("i0 s{} s{}", hex("/marca.txt"), hex("con marca\nfin"))));
}

#[test]
fn console_matches() {
    let mut input = b"\xEF\xBB\xBFhola\r\n\nma\xc3\xb1ana\n\xff\n".to_vec();
    input.extend("ñ".repeat(70_000).as_bytes());
    input.extend(b"\nsin salto final");
    let args = ["eco", "año 🙂", "", "con \"comillas\" y \\"];
    let shown = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    struct Shared(Rc<std::cell::RefCell<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut host = Host::with_streams(
        Box::new(Cursor::new(input.clone())),
        Box::new(Shared(shown.clone())),
        Box::new(std::io::sink()),
        args.map(String::from).to_vec(),
    );
    let mut call = |name: &str, mut a: Vec<Ext>| (rt::lookup(name).unwrap()(&mut a, &mut host), a);
    let (Ext::Strs(list), _) = call("cli_args", vec![]) else { panic!() };
    for arg in list {
        call("console_write", vec![Ext::Str(arg), Ext::Bool(true)]);
    }
    loop {
        let (Ext::Int(code), after) = call("console_read_line", vec![s("")]) else { panic!() };
        call("console_write", vec![s(&format!("{code} ")), Ext::Bool(false)]);
        call("console_write", vec![after[0].clone(), Ext::Bool(true)]);
        if code == rt::code::END {
            break;
        }
    }
    assert_eq!(native(&args, &input), String::from_utf8(shown.borrow().clone()).unwrap());
}
