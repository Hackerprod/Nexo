//! Cada externa debe dar lo mismo en el intérprete (src/rt.rs) y en C (rt/nx_std.h).
//! Las llamadas se escriben como texto, las ejecutan los dos y se comparan las salidas.
use nexo::rt::{self, Ext, Host};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use nexo::share::Rc;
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
        if let Ext::Res(id, _) = result {
            // Lo abierto antes se suelta.
            rt::drop_resource("RawFile", open, 0, &mut host);
            open = id;
        }
        for arg in &args {
            out += &format!(" {}", write(arg));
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

/// Lo que hacen en C y en el intérprete las pocas externas de texto que quedan.
#[test]
fn text_externals_match() {
    let texts = texts();
    let mut calls: Vec<Call> = vec![];
    for (n, text) in texts.iter().enumerate() {
        for name in ["text_byte_len", "text_to_bytes"] { calls.push((name, vec![s(text)])); }
        for at in -1..=text.len() as i64 + 1 {
            calls.push(("text_byte_at", vec![s(text), Ext::Int(at)]));
            calls.push(("text_word_at", vec![s(text), Ext::Int(at)]));
            calls.push(("text_slice", vec![s(text), Ext::Int(1), Ext::Int(at)]));
            calls.push(("text_slice", vec![s(text), Ext::Int(at), Ext::Int(text.len() as i64)]));
            for byte in [0, 10, 97, 195, 300, -1] { calls.push(("text_find_byte", vec![s(text), Ext::Int(byte), Ext::Int(at), Ext::Int(text.len() as i64)])); for end in [-1, 0, at + 1, i64::MAX] { calls.push(("text_find_byte", vec![s(text), Ext::Int(byte), Ext::Int(at / 2), Ext::Int(end)])); } }
        }
        for had in [vec![], vec![7u8; n % 40]] { for from in [0, text.len() / 2] { calls.push(("bytes_append", vec![Ext::Bytes(had.clone()), s(text), Ext::Int(from as i64), Ext::Int(text.len() as i64)])); } }
        calls.push(("text_append", vec![s(text), s(&texts[(n * 7 + 3) % texts.len()])]));
        calls.push(("text_room", vec![s(text), Ext::Int(n as i64 * 100 - 5)]));
        // Entero, y sin su primer byte: a menudo ya no es UTF-8.
        for from in [0, 1] { calls.push(("text_add_bytes", vec![s("ya "), Ext::Bytes(text.bytes().skip(from).collect())])); }
    }
    for (n, x) in [0, 1, 2, 3, 255, 256, 1 << 31, 1 << 32, 0x0123_4567_89AB_CDEF, i64::MAX, i64::MIN, -1, -2].into_iter().enumerate() {
        for name in ["u64_leading", "u64_trailing"] { calls.push((name, vec![Ext::Int(x)])); }
        for y in [0, 1, x, -1, i64::MIN, 0x7654_3210 << n] { calls.push(("u64_high", vec![Ext::Int(x), Ext::Int(y)])); }
    }
    for x in [0.0, -0.0, 0.1, -2.5, 5e-324, f64::MAX, f64::INFINITY] {
        calls.push(("f64_bits", vec![Ext::Float(x)]));
        calls.push(("f64_of_bits", vec![Ext::Int(x.to_bits() as i64)]));
        calls.push(("math_sqrt", vec![Ext::Float(x.abs())]));
        calls.push(("f32_bits", vec![Ext::Float(f64::from(x as f32))]));
        calls.push(("f32_of_bits", vec![Ext::Int(i64::from((x as f32).to_bits()))]));
    }
    compare(&calls, &native(&[], script(&calls).as_bytes()), &interpreted(&calls));
}

/// Hace esas operaciones con `biblioteca/textos.n`, en los dos motores, y mira que den lo esperado.
fn agrees(cases: &[(String, String)]) {
    let asks: Vec<&str> = cases.iter().map(|c| c.0.as_str()).collect();
    for (who, out) in answers(&asks) {
        for ((ask, want), got) in cases.iter().zip(&out) { assert_eq!(got, want, "{who}: {ask}"); }
    }
}
/// Lo que contesta cada motor, una línea por operación.
fn answers(asks: &[&str]) -> Vec<(&'static str, Vec<String>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("tests/biblioteca/textos.n");
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    let program = PROGRAM.get_or_init(|| {
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("textos.exe");
        let r = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(&source).arg("-o").arg(&out).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        out
    });
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_nexo"));
    interpreter.arg("run").arg(&source);
    let input: String = asks.iter().map(|ask| format!("{ask}\n")).collect();
    [("nativo", Command::new(program)), ("intérprete", interpreter)].into_iter().map(|(who, mut run)| {
        let mut child = run.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (mut stdin, text) = (child.stdin.take().unwrap(), input.clone());
        let feed = std::thread::spawn(move || stdin.write_all(text.as_bytes()));
        let out = child.wait_with_output().unwrap();
        let _ = feed.join().unwrap();
        assert!(out.status.success(), "{who}");
        let out: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(str::to_owned).collect();
        assert_eq!(out.len(), asks.len(), "{who}");
        (who, out)
    }).collect()
}
fn sh(text: &str) -> String { format!("s{}", hex(text)) }
fn list<'a>(items: impl IntoIterator<Item = &'a str>) -> String { items.into_iter().map(sh).collect::<Vec<_>>().join(",") }
fn ints(items: impl IntoIterator<Item = i64>) -> String { format!("[{}]", items.into_iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")) }
fn maybe(at: Option<usize>) -> String { at.map_or("None".into(), |at| format!("Some({at})")) }
fn ok(text: Option<String>) -> String { text.map_or("Err(-9120)".into(), |t| format!("Ok({t})")) }

/// El texto está escrito en Nexo. Lo que tiene que dar lo dice la biblioteca de Rust.
#[test]
fn text_does_what_it_says() {
    let texts = texts();
    let mut cases: Vec<(String, String)> = vec![];
    let mut add = |ask: String, want: String| cases.push((ask, want));
    for (n, t) in texts.iter().enumerate() {
        let h = hex(t);
        add(format!("largo {h}"), format!("{} {} {}", t.len(), t.chars().count(), t.is_empty()));
        add(format!("recorta {h}"), format!("{} {} {}", sh(t.trim()), sh(t.trim_start()), sh(t.trim_end())));
        add(format!("palabras {h}"), list(t.split_whitespace()));
        add(format!("lineas {h}"), list(t.split_inclusive('\n').map(|l| l.strip_suffix('\n').map_or(l, |l| l.strip_suffix('\r').unwrap_or(l)))));
        add(format!("caracteres {h}"), format!("{} true", ints(t.chars().map(|c| i64::from(u32::from(c))))));
        add(format!("bytes {h}"), format!("{} true", ints(t.bytes().map(i64::from))));
        for part in ["", "a", "aa", ",", "é", "\n", &texts[(n * 7 + 3) % texts.len()], t] {
            let (p, some) = (hex(part), !part.is_empty());
            add(format!("busca {h} {p}"), format!("{} {} {} {} {}", maybe(t.find(part)), maybe(t.rfind(part)), t.contains(part), t.starts_with(part), t.ends_with(part)));
            add(format!("quita {h} {p}"), format!("{} {}", sh(t.strip_prefix(part).unwrap_or(t)), sh(t.strip_suffix(part).unwrap_or(t))));
            add(format!("parte {h} {p}"), format!("{} true", if some { list(t.split(part)) } else { sh(t) }));
            add(format!("une {h} {p}"), format!("{} {}", sh(&format!("{t}{part}")), sh(&[t, part, t].join(part))));
            for to in ["", "xyz", "é"] { add(format!("cambia {h} {p} {}", hex(to)), sh(&if some { t.replace(part, to) } else { t.clone() })); }
        }
        for (a, b) in (-1..=t.len() as i64 + 1).flat_map(|a| [(0, a), (a, t.len() as i64), (a, a + 2)]) {
            let inside = a >= 0 && a <= b && b <= t.len() as i64;
            add(format!("corta {h} {a} {b}"), if inside { t.get(a as usize..b as usize).map_or("e-9111".into(), sh) } else { "e-9110".into() });
        }
        for (from, to) in (-1..=t.len() as i64 + 1).flat_map(|x| [(0, x), (x, i64::MAX), (x, x + 3), (x, x - 1)]) {
            let (a, b) = (from.max(0) as usize, to.clamp(0, t.len() as i64) as usize);
            for byte in [0u8, 10, 97, 195, 255] {
                add(format!("byte {h} {byte} {from},{to}"), maybe(t.as_bytes().get(a..b).and_then(|s| s.iter().position(|x| *x == byte)).map(|x| x + a)));
            }
            let mut out = vec![65u8];
            out.extend(t.as_bytes().get(a..b).unwrap_or(&[]));
            out.extend("ñ".bytes().chain(t.bytes()));
            add(format!("copia {h} {from},{to}"), ints(out.into_iter().map(i64::from)));
        }
        for at in -1..=t.len() as i64 + 1 {
            let edge = usize::try_from(at).is_ok_and(|at| t.is_char_boundary(at));
            let next = if edge { t[at as usize..].chars().next() } else { None };
            add(format!("sitio {h} {at}"), format!("{edge} {}", next.map_or("None".into(), |c| format!("Some([{}, {}])", u32::from(c), at + c.len_utf8() as i64))));
        }
        for count in [-1i64, 0, 1, 3, 20] {
            let pad = " ".repeat((count - t.chars().count() as i64).max(0) as usize);
            add(format!("repite {h} {count}"), format!("{} {} {}", sh(&t.repeat(count.max(0) as usize)), sh(&format!("{pad}{t}")), sh(&format!("{t}{pad}"))));
        }
    }
    for list in [vec![], vec![65, 66], vec![0, 127], vec![128], vec![195, 177], vec![195], vec![237, 160, 128], vec![244, 144, 128, 128], vec![192, 128], vec![241], vec![8364, 128578], vec![0xD800], vec![0xDFFF], vec![0xD7FF, 0xE000], vec![0x10FFFF], vec![0x110000], vec![-1], vec![65, -1], vec![i64::MIN], vec![0x1_0000_0041], vec![256], vec![255, 255]] {
        let bytes = list.iter().map(|b| u8::try_from(*b).ok()).collect::<Option<Vec<u8>>>().and_then(|b| String::from_utf8(b).ok());
        let scalars = list.iter().map(|c| u32::try_from(*c).ok().and_then(char::from_u32)).collect::<Option<String>>();
        add(format!("de_bytes {}", list.iter().map(i64::to_string).collect::<Vec<_>>().join(",")), format!("{} {}", ok(bytes), ok(scalars)));
    }
    let edges = [0, 127, 128, 2047, 2048, 55295, 57344, 65535, 65536, 1114111, -1, 55296, 57343, 1114112, i64::MIN, i64::MAX];
    let (mut said, mut bytes) = (String::new(), vec![65u8]);
    for c in edges {
        let c = u32::try_from(c).ok().and_then(char::from_u32);
        said += &format!("{} ", c.is_some());
        if let Some(c) = c { bytes.extend(c.to_string().bytes()); }
    }
    cases.push((format!("escalar {}", edges.map(|n| n.to_string()).join(",")), said + &ints(bytes.into_iter().map(i64::from))));
    agrees(&cases);
}

/// Las letras de cada caso de Unicode, en los dos motores.
#[test]
fn letters_follow_unicode() {
    let read = |line: &str| -> Vec<String> {
        line.split('/').map(|l| l.split_whitespace().map(|n| char::from_u32(u32::from_str_radix(n, 16).unwrap()).unwrap()).collect()).collect()
    };
    let cases: Vec<Vec<String>> = include_str!("biblioteca/letras.txt").lines().filter(|l| !l.starts_with('#')).map(read).collect();
    assert!(cases.len() > 800);
    // Cada caso solo, y detrás del anterior: el estado de uno no llega al siguiente si entre los dos hay un salto.
    let mut asks = vec![];
    for (i, c) in cases.iter().enumerate() {
        let mut both = cases[i.saturating_sub(1)].clone();
        both.push("\t".into());
        both.extend(c.iter().cloned());
        for want in [c.clone(), both] { asks.push((format!("letras {}", hex(&want.concat())), list(want.iter().map(String::as_str)))); }
    }
    agrees(&asks);
}

/// `text.IsLetter` en todos los caracteres, contra Rust. La tabla es de Unicode 18: con otra versión, solo lo que las dos conocen, que
/// son las que Rust ya da por letras.
#[test]
fn letters_are_letters() {
    let mut asks = vec![];
    for from in (0..0x110000u32).step_by(0x4000) { asks.push(format!("tramos {from}")); }
    for (who, out) in answers(&asks.iter().map(String::as_str).collect::<Vec<_>>()) {
        let mut ours = vec![false; 0x110000];
        for part in out.iter().flat_map(|l| l.split_whitespace()) { let (a, b) = part.split_once('-').unwrap(); ours[a.parse().unwrap()..b.parse().unwrap()].fill(true); }
        let same = char::UNICODE_VERSION.0 == 18;
        for (c, own) in ours.iter().enumerate() {
            let real = char::from_u32(c as u32).is_some_and(char::is_alphabetic);
            assert!(*own == real || !same && *own, "{who}: {c:x} es {real}");
        }
        assert!(ours.iter().filter(|x| **x).count() < 170_000, "{who}");
    }
}

/// Cambian el latín, el griego y el cirílico básicos cuando la otra forma es un solo carácter, y vuelven; el resto queda igual.
#[test]
fn case_follows_unicode() {
    let one = |mut it: Box<dyn Iterator<Item = char>>, c: char| match (it.next(), it.next()) { (Some(x), None) => x, _ => c };
    let kept = |c: char| matches!(u32::from(c), 0xB5 | 0x130 | 0x131 | 0x178 | 0x17F | 0x180..=0x385 | 0x3CF..=0x3FF | 0x460..) && !matches!(c, 'Ÿ');
    let mut cases = vec![];
    for c in ('\0'..='\u{52F}').chain(['ẞ', 'ﬁ', 'Ａ', '𐐀', '日']) {
        let (up, down) = if kept(c) { (c, c) } else { (one(Box::new(c.to_uppercase()), c), one(Box::new(c.to_lowercase()), c)) };
        cases.push((format!("mayusculas {}", hex(&c.to_string())), format!("{} {}", sh(&up.to_string()), sh(&down.to_string()))));
    }
    cases.push((format!("mayusculas {}", hex("Año ÑANDÚ, жук Ω 🙂")), format!("{} {}", sh("AÑO ÑANDÚ, ЖУК Ω 🙂"), sh("año ñandú, жук ω 🙂"))));
    agrees(&cases);
}

/// Un decimal como lo escribe Nexo: el más corto que vuelve al mismo, con exponente si es muy grande o muy pequeño.
fn shown(x: f64) -> String { format!("{x:?}") }

/// Leer y escribir decimales, contra Rust: los exactos en medio de dos, los más pequeños, los que se pasan y muchos al azar.
#[test]
fn numbers_do_what_they_say() {
    let mut cases: Vec<(String, String)> = vec![];
    let good = |t: &str| {
        let t = t.strip_prefix('-').unwrap_or(t);
        let (m, e) = t.split_once(['e', 'E']).map_or((t, None), |(m, e)| (m, Some(e.strip_prefix(['+', '-']).unwrap_or(e))));
        let all = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        m.split_once('.').map_or(all(m), |(a, b)| all(a) && all(b)) && e.is_none_or(all)
    };
    let mut read = |t: &str| {
        let want = if !good(t) { "e-9101".into() } else { let x: f64 = t.parse().unwrap(); if x.is_finite() { shown(x) } else { "e-9102".into() } };
        cases.push((format!("decimal {}", hex(t)), want));
        let digits = t.strip_prefix('-').unwrap_or(t);
        let whole = if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) { "e-9101".into() } else { t.parse::<i64>().map_or("e-9102".into(), |n| n.to_string()) };
        cases.push((format!("entero {}", hex(t)), whole));
    };
    for t in [
        "", "-", "0", "-0", "007", "+1", " 1", "1 ", "9223372036854775807", "9223372036854775808",
        "-9223372036854775808", "-9223372036854775809", "99999999999999999999999x", "99999999999999999999999", "1_0", "١",
        "18446744073709551616", "1.5", "-1.5e3", "1e", "1.", ".5", "1e400", "-1e400", "1e-400", "0.1", "2.5", "1E+2",
        "inf", "nan", "0x10", "123456789012345678901234567890.5", "4.35", "1e22", "1e23", "5e-324", "1.5.2", "1e+", "1e-", "--1", "1ñ",
        "0e99999999999999999999999", "1e99999999999999999999", "-1e-99999999999999999999", "1e-0000000000000000000000000005",
        "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "2.4703282292062327e-324", "2.4703282292062328e-324",
        "2.2250738585072011e-308", "2.2250738585072014e-308", "9007199254740993", "9007199254740992.5", "9007199254740993.00000000000000000001",
        "8.5e0", "0.000001", "1e16", "123456789012345680.0",
    ] { read(t); }
    let zeros = "0".repeat(900);
    for t in [format!("0.{zeros}1e901"), format!("1{zeros}e-900"), format!("9007199254740993.{zeros}1"), format!("{zeros}12.5"), "1".repeat(1500) + "e-1490"] { read(&t); }
    let mut seed = 11u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); seed ^ seed >> 29 };
    let mut floats = vec![0.0, -0.0, 0.5, 1.5, 2.5, -2.5, 0.125, 0.1, 1e300, -1e-9, 2.675, 1e16, 99.995, 0.999, 9.5, 1e19, 5e-324, 2f64.powi(63), 2f64.powi(64), 2f64.powi(-60), 2f64.powi(-61), 2f64.powi(-64), 2f64.powi(-65)];
    for _ in 0..600 {
        let bits = next();
        let x = f64::from_bits(bits);
        if !x.is_finite() { continue; }
        read(&format!("{x:e}"));
        read(&format!("{x:.*e}", (next() % 25) as usize));
        read(&format!("{}.{}e{}", next() >> (next() % 60), next(), (next() % 700) as i64 - 350));
        floats.push(x);
        let small = (next() % 2_000_000) as f64 / 2f64.powi((next() % 40) as i32) - 1000.0;
        floats.push(small);
        // Justo en medio de dos decimales, y a un lado y a otro.
        let y = f64::from_bits((next() % 60 + 1010) << 52 | next() >> 12);
        let middle = format!("{:.1100}", y);
        let half = f64::from_bits(y.to_bits() + 1) - y;
        let exact = format!("{:.1100}", half / 2.0);
        read(&sum(&middle, &exact));
        read(&(sum(&middle, &exact) + "1"));
    }
    // Lo mismo entre los más pequeños, donde quedan pocos bits o ninguno.
    let least = format!("{:.1100}", 5e-324);
    for k in (0..24).chain([1 << 20, (1 << 51) - 1, (1 << 52) - 2, (1 << 52) - 1, 1 << 52]) {
        let middle = sum(&format!("{:.1100}", f64::from_bits(k)), &halved(&least));
        for text in [middle.clone(), middle.clone() + "1", format!("{middle}{}1", "0".repeat(60)), middle[..middle.len() - 1].to_owned() + "4999999999999999999999999"] { read(&text); }
        for n in [17, 19, 20, 40, 700] { let cut = middle.trim_start_matches(['0', '.']); let zeros = middle.len() - cut.len() - 1; if n < cut.len() { read(&format!("{}.{}e-{zeros}", &cut[..1], &cut[1..n])); } }
    }
    for (i, x) in floats.iter().enumerate() {
        for d in [-1, 0, 1, 2, 17, i as i64 % 25] { cases.push((format!("fijo {x:e} {d}"), format!("{:.*}", d.clamp(0, 17) as usize, x))); }
    }
    agrees(&cases);
}

/// Un número en medio de un texto, suelto y dentro de un JSON: el mismo que lee Rust, y dónde acaba.
#[test]
fn numbers_are_read_in_place() {
    let mut seed = 29u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); seed ^ seed >> 29 };
    let mut texts: Vec<String> = ["0", "-0", "7", "-12", "12345678", "123456789", "1234567890123456", "12345678901234567", "9223372036854775807", "-9223372036854775808", "9223372036854775808",
        "18446744073709551616", "62472758873594415360", "-92233720368547758080", "100000000000000000000", "1000000000000000000000000000000", "0.5", "-0.0", "1e5", "1E-7", "12345678.12345678", "0.000000000000000000001", "123456789012345678901234567890.123456789e-30", "5e-324"].map(str::to_owned).to_vec();
    for _ in 0..300 {
        texts.push(format!("{:e}", f64::from_bits(next())).replace("NaN", "1").replace("inf", "2"));
        texts.push(format!("{}.{:0width$}", next() >> (next() % 64), next() >> (next() % 64), width = (next() % 24) as usize));
        texts.push((next() as i64 >> (next() % 64)).to_string());
    }
    let mut cases = vec![];
    for (i, t) in texts.iter().enumerate() {
        let x: f64 = t.parse().unwrap();
        // JSON no deja un cero delante, y Nexo escribe en él un entero como entero.
        let int = t.parse::<i64>().ok();
        let zero = t.trim_start_matches('-').len() > 1 && t.trim_start_matches('-').starts_with('0') && !t.contains("0.");
        assert!(!zero);
        let shape = |n: Option<i64>| n.map_or("None".into(), |n| format!("Some({n})"));
        let inside = if let Some(n) = int { n.to_string() } else if x == x.trunc() && x.abs() < 1e16 { format!("{x:.1}") } else { shown(x) };
        for after in ["", ";", ",5", " ", "x", "-1", "abcdefghijk"] {
            if i > 40 && after.len() == 1 { continue; }
            cases.push((format!("numero {}", hex(&format!("{t}{after}"))), format!("{} true {} {} [true,{inside}]", x.to_bits(), shape(int), t.len())));
        }
    }
    for t in ["", "-", "x1", ".5", "5.", "5.x", "1e", "1e+", "-e", "+1", " 1"] { cases.push((format!("numero {}", hex(t)), "e-9101".into())); }
    cases.push((format!("numero {}", hex("1e999;")), "e-9102".into()));
    agrees(&cases);
}

/// `parse.F32`, los lectores que admiten más formas y `parse.U64`, contra Rust. En F32, sobre todo los que están justo en medio de dos.
#[test]
fn numbers_are_read_once() {
    let mut texts: Vec<String> = ["", "-", "+", ".", "-.", "+-1", "-+1", "1e+", "1e", "1.", ".25", "+2.5", "1.e+3", "-.5e1", "1..", "1.0", "-0", "0", " 1", "1 ", "1,0", "1e-320", "1e39", "-1e39", "3.4028235e38", "3.4028235677973366e38", "3.4028235677973365e38", "1e400",
        "0.5000000298023224", "0.5000000298023223876953125", "1.000004947185516357421874999", "1.000004947185516357421875000", "1.000004947185516357421875001", "7.006492321624085354618e-46", "7.006492321624085354619e-46", "inf", "nan", "0x1p1",
        "9223372036854775807", "9223372036854775808", "18446744073709551615", "18446744073709551616", "18446744073709551619", "18446744073709551620", "99999999999999999999999", "99999999999999999999999x", "00000000000000000000000000007", "184467440737095516150"].map(str::to_owned).to_vec();
    let mut seed = 77u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); seed ^ seed >> 29 };
    for i in 0..1500 {
        let x = f32::from_bits(next() as u32 & 0x7fff_ffff);
        if !x.is_finite() { continue; }
        texts.push(format!("{x:e}"));
        texts.push(next().to_string());
        // El punto medio entre él y el siguiente cabe entero en un F64.
        let middle = (f64::from(x) + f64::from(x.next_up())) / 2.0;
        if !middle.is_finite() { continue; }
        let written = format!("{middle:.170}");
        texts.push(written.trim_end_matches('0').to_owned() + ["", "0", "1", "00000000000000000000001"][i % 4]);
        texts.push(format!("{}{}", ["-", "+", ""][i % 3], written.trim_start_matches('0')));
    }
    let cases: Vec<_> = texts.iter().map(|t| {
        let body = t.strip_prefix(['-', '+']).unwrap_or(t);
        let loose = !body.is_empty() && body.starts_with(|c: char| c.is_ascii_digit() || c == '.') && !body.contains(['x', ' ', ',']) && t.parse::<f64>().is_ok();
        let digits = body.split(['e', 'E']).next().unwrap();
        let strict = loose && !t.starts_with('+') && !digits.starts_with('.') && !digits.ends_with('.');
        let small: Option<f32> = t.parse().ok();
        let shape = |ok: bool, finite: bool, text: String| if !ok { "e-9101".into() } else if finite { text } else { "e-9102".to_owned() };
        let single = shape(strict, small.is_some_and(f32::is_finite), small.map_or(String::new(), |x| x.to_bits().to_string()));
        let wide: Option<f64> = t.parse().ok();
        let all = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        let whole = if all(t) { t.parse::<u64>().map_or("e-9102".into(), |n| n.to_string()) } else { "e-9101".into() };
        let want = format!("{single} {} {} {whole}", shape(loose, wide.is_some_and(f64::is_finite), wide.map_or(String::new(), shown)), shape(loose, small.is_some_and(f32::is_finite), small.map_or(String::new(), |x| format!("{x:?}"))));
        (format!("simple {}", hex(t)), want)
    }).collect();
    agrees(&cases);
}

/// Lo que dice `exactos.txt`, calculado con enteros sin límite y 80 cifras: las operaciones de `std.math` con un solo redondeo, el formato
/// con cifras que cuentan, y dónde acaba y qué pierde cada lectura. Ahí se dice cómo se hizo.
#[test]
fn exact_values_match() {
    let file = include_str!("biblioteca/exactos.txt");
    let (mut asks, mut wants) = (vec![], vec![]);
    for line in file.lines().filter(|l| !l.starts_with('#')) {
        let (ask, want) = line.split_once(" = ").unwrap();
        asks.push(if let Some(rest) = ask.strip_prefix("leido ") { let (all, t) = rest.split_once(' ').unwrap(); format!("leido {all} {}", hex(t)) } else { format!("exacto {ask}") });
        wants.push((ask, want));
    }
    assert!(asks.len() > 900);
    for (who, out) in answers(&asks.iter().map(String::as_str).collect::<Vec<_>>()) {
        for ((ask, want), got) in wants.iter().zip(&out) {
            // Un logaritmo o una exponencial pueden dar el de al lado.
            let near = (ask.starts_with("log1p") || ask.starts_with("expm1")) && got.parse::<u64>().is_ok_and(|g| want.parse::<u64>().is_ok_and(|w| g.abs_diff(w) <= 1));
            assert!(got == want || near, "{who}: {ask}: {got} y es {want}");
        }
    }
}

/// La mitad de un decimal escrito, exacta.
fn halved(a: &str) -> String {
    let mut rest = 0;
    a.chars().chain(['0']).map(|c| {
        if c == '.' { return c; }
        let n = rest * 10 + c.to_digit(10).unwrap();
        rest = n % 2;
        char::from_digit(n / 2, 10).unwrap()
    }).collect()
}
/// Dos decimales escritos con las mismas cifras detrás del punto.
fn sum(a: &str, b: &str) -> String {
    let width = a.len().max(b.len());
    let mut carry = 0;
    let digits = format!("{a:0>width$}").bytes().zip(format!("{b:0>width$}").bytes()).collect::<Vec<_>>().into_iter().rev().map(|(x, y)| {
        if x == b'.' { return '.'; }
        let n = x - b'0' + y - b'0' + carry;
        carry = n / 10;
        char::from(b'0' + n % 10)
    }).collect::<Vec<_>>();
    digits.into_iter().rev().collect::<String>().trim_end_matches('0').to_owned()
}

#[test]
fn errors_match() {
    let last = [("app_last", vec![]), ("app_detail", vec![])];
    let mut calls: Vec<Call> = last.to_vec();
    calls.push(("app_note", vec![s("no/existe.txt"), Ext::Int(-9201)]));
    calls.extend(last.clone());
    calls.push(("app_note", vec![s("falta el año"), Ext::Int(-1)]));
    calls.extend(last.clone());
    // Un código 0 no es un fallo.
    calls.push(("app_note", vec![s("nada"), Ext::Int(0)]));
    calls.extend(last);
    calls.push(("system_windows", vec![]));
    let shown = interpreted(&calls);
    compare(&calls, &native(&[], script(&calls).as_bytes()), &shown);
    assert!(shown.contains(&hex("no/existe.txt")) && shown.contains(&hex("falta el año")) && shown.lines().rev().nth(1) == Some(format!("s{}", hex("falta el año")).as_str()), "{shown}");
}

/// Los textos de cada código, y las rutas que no son Unicode, en los dos motores.
#[test]
fn errors_and_paths_do_what_they_say() {
    let mut cases = vec![];
    for (code, text) in [(0, "0"), (30, "el número no cabe en su tipo (30)"), (-9211, "en la carpeta hay un nombre que no es texto Unicode; `fs.Path.New(carpeta)?.ListDir()?` los da todos (-9211)"), (-9520, "no se encuentra el cifrado del sistema; en Linux hace falta OpenSSL (`libssl.so.3`), y en macOS, `brew install openssl@3` (-9520)"), (-9801, "el canal está cerrado (-9801)"), (-12345, "-12345"), (i64::MIN, "-9223372036854775808")] {
        cases.push((format!("error {code}"), text.to_owned()));
    }
    for (code, text) in [(-1, "falta: el año"), (-9300, "falta: el año"), (-9201, "no existe el archivo o la carpeta: falta: el año (-9201)"), (7, "7")] {
        cases.push((format!("fallo {code} {}", hex("falta: el año")), text.to_owned()));
    }
    let paths: [(&[u8], &str, &str); 19] = [
        (b"", "", ""), (b"\0", "", ""), (b"a\0b", "", ""), (b"a", "a a", "a a"), (b"/", "/ /", "/ /"), (b"/a/b", "/a/b b", "/a/b b"),
        (b"a\\b", "a\\b a\\b", "a\\b b"), (b"C:b", "C:b C:b", "C:b b"), ("ñ/€/😀".as_bytes(), "ñ/€/😀 😀", "ñ/€/😀 😀"),
        (b"a\xffb", "a\\xffb a\\xffb", ""), (b"/a/\xc3(", "/a/\\xc3( \\xc3(", ""), (b"\xf0\x9f\x98", "\\xf0\\x9f\\x98 \\xf0\\x9f\\x98", ""),
        (b"\xf4\x90\x80\x80", "\\xf4\\x90\\x80\\x80 \\xf4\\x90\\x80\\x80", ""), (b"\xc0\x80", "\\xc0\\x80 \\xc0\\x80", ""), (b"\xe0\x9f\x80", "\\xe0\\x9f\\x80 \\xe0\\x9f\\x80", ""),
        (b"\xed\xa0\x80", "\\xed\\xa0\\x80 \\xed\\xa0\\x80", "\\u{d800} \\u{d800}"), (b"x\xed\xb0\x80/\xed\xbf\xbf", "x\\xed\\xb0\\x80/\\xed\\xbf\\xbf \\xed\\xbf\\xbf", "x\\u{dc00}/\\u{dfff} \\u{dfff}"),
        (b"\xed\xa0\xbd\xed\xb8\x80", "\\xed\\xa0\\xbd\\xed\\xb8\\x80 \\xed\\xa0\\xbd\\xed\\xb8\\x80", "😀 😀"), (b"\xed\xa0\x80\xed\xa0\x80", "\\xed\\xa0\\x80\\xed\\xa0\\x80 \\xed\\xa0\\x80\\xed\\xa0\\x80", "\\u{d800}\\u{d800} \\u{d800}\\u{d800}"),
    ];
    for (bytes, unix, windows) in paths {
        let want = if cfg!(windows) { windows } else { unix };
        let code: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        // En Windows, las dos medias parejas de un carácter son ese carácter, así que la vuelta da otros bytes.
        let same = !cfg!(windows) || want != "😀 😀";
        cases.push((format!("ruta {code}"), if want.is_empty() { "mal -9206".into() } else { format!("{want} {}", if same { "Yes" } else { "No" }) }));
    }
    agrees(&cases);
}

/// Las llamadas al sistema de `std.fs`, con rutas y tamaños que no valen y con lo cerrado.
fn file_calls(root: &Path) -> Vec<Call> {
    let raw = |bytes: &[u8]| Ext::Bytes(bytes.to_vec());
    let p = |name: &str| raw(format!("{}/{name}", root.display()).as_bytes());
    let (no, yes, code) = (Ext::Bool(false), Ext::Bool(true), Ext::Int(7));
    let it = || Ext::Res(0, 0);
    let mut calls: Vec<Call> = vec![
        // Sin nada abierto.
        ("file_read", vec![it(), Ext::Int(10), raw(b"queda")]),
        ("file_write", vec![it(), raw(b"x")]),
        ("dir_next", vec![it(), raw(b"queda")]),
        ("file_open", vec![p("no.txt"), Ext::Int(0), code.clone()]),
        ("fs_make_dir", vec![p("a/b")]),
        ("fs_make_dir", vec![p("a")]),
        ("fs_make_dir", vec![p("a")]),
        ("file_open", vec![p("a/ñandú 🙂.txt"), Ext::Int(1), code.clone()]),
        ("file_write_text", vec![it(), s("uno\r\ndós"), Ext::Int(0)]),
        ("file_write_text", vec![it(), s("uno\r\ndós"), Ext::Int(3)]),
        ("file_write_text", vec![it(), s("uno"), Ext::Int(4)]),
        ("file_write_text", vec![it(), s("uno"), Ext::Int(-1)]),
        ("file_write", vec![it(), raw(&[0, 255, 13, 10])]),
        ("file_write", vec![it(), raw(b"")]),
        ("file_open", vec![p("a/ñandú 🙂.txt"), Ext::Int(2), code.clone()]),
        ("file_write_text", vec![it(), s("al final"), Ext::Int(0)]),
        ("file_open", vec![p("a/ñandú 🙂.txt"), Ext::Int(0), code.clone()]),
        ("file_read", vec![it(), Ext::Int(4), raw(b"queda")]),
        ("file_read", vec![it(), Ext::Int(0), raw(b"queda")]),
        ("file_read", vec![it(), Ext::Int(1000), raw(b"")]),
        ("file_read", vec![it(), Ext::Int(1000), raw(b"queda")]),
        ("fs_kind", vec![p("a/ñandú 🙂.txt"), code.clone()]),
        ("fs_kind", vec![p("no"), code.clone()]),
        ("fs_kind", vec![p("a/ñandú 🙂.txt/x"), code.clone()]),
        ("fs_lock", vec![p("a/ñandú 🙂.txt"), no.clone()]),
        ("fs_lock", vec![p("a/ñandú 🙂.txt"), yes.clone()]),
        ("fs_lock", vec![p("a/ñandú 🙂.txt"), yes.clone()]),
        ("fs_lock", vec![p("a/ñandú 🙂.txt"), no.clone()]),
        ("fs_lock", vec![p("no"), no]),
        ("dir_open", vec![p("a"), code.clone()]),
        ("dir_open", vec![p("no"), code.clone()]),
        ("fs_move", vec![p("a/ñandú 🙂.txt"), p("b.txt")]),
        ("fs_move", vec![p("a/ñandú 🙂.txt"), p("c.txt")]),
        ("fs_remove", vec![p("b.txt")]),
        ("fs_remove", vec![p("b.txt")]),
        ("fs_remove_dir", vec![p("no")]),
        ("fs_remove_dir", vec![p("a")]),
        ("fs_kind", vec![p("a"), code.clone()]),
    ];
    for bad in [&b""[..], b"x\0y"] {
        for name in ["fs_make_dir", "fs_remove", "fs_remove_dir"] { calls.push((name, vec![raw(bad)])); }
        calls.push(("fs_kind", vec![raw(bad), code.clone()]));
        calls.push(("fs_move", vec![p("a"), raw(bad)]));
        calls.push(("fs_lock", vec![raw(bad), yes.clone()]));
        calls.push(("file_open", vec![raw(bad), Ext::Int(0), code.clone()]));
        calls.push(("dir_open", vec![raw(bad), code.clone()]));
    }
    calls
}

#[test]
fn files_match() {
    // Cada lado trabaja en su carpeta vacía, con la misma ruta relativa al final.
    let mut outputs = vec![];
    for side in ["i", "n"] {
        let root = empty(side);
        let calls = file_calls(&root);
        let out = if side == "i" { interpreted(&calls) } else { native(&[], script(&calls).as_bytes()) };
        // La ruta de cada lado sale en los argumentos: se iguala para comparar.
        let bytes: String = root.display().to_string().bytes().map(|b| format!(",{b}")).collect();
        outputs.push(out.replace(&bytes, ""));
    }
    let calls = file_calls(Path::new(""));
    compare(&calls, &outputs[1], &outputs[0]);
    assert!(outputs[0].starts_with("i-9210 "));
}
/// Una carpeta vacía para una prueba.
fn empty(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("archivos").join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// `std.fs` entero, con cada fallo y su texto: `biblioteca/archivos.n` en los dos motores, contra `archivos.txt`.
#[test]
fn files_do_what_they_say() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/biblioteca");
    let want = std::fs::read_to_string(here.join("archivos.txt")).unwrap().replace('\r', "");
    // En Windows, media pareja de UTF-16 es un solo carácter que no se puede escribir.
    let want = if cfg!(windows) { want.replace("n\u{fffd}\u{fffd}\u{fffd}", "n\u{fffd}") } else { want };
    // En macOS un nombre que no es UTF-8 no es de ningún archivo, y al crearlo dice que no vale.
    let want = if cfg!(target_os = "macos") {
        let name = "BASE/n\u{fffd}\u{fffd}\u{fffd}";
        want.lines().map(|l| match l.split_once(": ") {
            Some(("raro", _)) => format!("raro: la ruta no es válida: {name} (-9206)\n"),
            Some((w, _)) if w.contains("raro") => format!("{w}: no existe el archivo o la carpeta: {name} (-9201)\n"),
            Some(("listar", x)) if x.contains("-9211") => "listar: [a, l, m, t.txt, v]\n".into(),
            Some(("listar todo", _)) => "listar todo: 5\n".into(),
            _ => format!("{l}\n"),
        }).collect()
    } else { want };
    let exe = empty("programa").join("archivos.exe");
    let built = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(here.join("archivos.n")).arg("-o").arg(&exe).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_nexo"));
    interpreter.arg("run").arg(here.join("archivos.n"));
    for (who, mut run) in [("nativo", Command::new(&exe)), ("intérprete", interpreter)] {
        let root = empty("todo");
        let out = run.arg(&root).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
        let text = text.replace('\r', "").replace(&root.display().to_string(), "BASE");
        for (got, want) in text.lines().zip(want.lines()) { assert_eq!(got, want, "{who}:\n{text}"); }
        assert_eq!(text.lines().count(), want.lines().count(), "{who}");
        assert_eq!(out.status.code(), Some(1), "{who}");
    }
}

#[test]
fn console_matches() {
    let mut input = b"\xEF\xBB\xBFhola\r\n\nma\xc3\xb1ana\n\xff\n".to_vec();
    input.extend("ñ".repeat(70_000).as_bytes());
    input.extend(b"\nsin salto final");
    let args = ["eco", "año 🙂", "", "con \"comillas\" y \\"];
    let shown = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut host = Host::with_streams(
        Box::new(Cursor::new(input.clone())),
        Box::new(Shared(shown.clone())),
        Box::new(std::io::sink()),
        args.map(Into::into).to_vec(),
    );
    let mut call = |name: &str, mut a: Vec<Ext>| (rt::lookup(name).unwrap()(&mut a, &mut host), a);
    for at in 0.. {
        let (Ext::Bool(more), after) = call("cli_arg", vec![Ext::Int(at), Ext::Bytes(vec![1])]) else { panic!() };
        if !more { break; }
        let Ext::Bytes(arg) = &after[1] else { panic!() };
        call("console_write", vec![s(std::str::from_utf8(arg).unwrap()), Ext::Bool(true)]);
    }
    let mut seen = 0;
    loop {
        let (Ext::Int(at), after) = call("console_find", vec![Ext::Int(10), Ext::Int(seen), Ext::Int(-7), Ext::Int(-7)]) else { panic!() };
        let (Ext::Int(start), Ext::Int(before)) = (&after[2], &after[3]) else { panic!() };
        let (start, before) = (*start, *before);
        let mut end = at;
        if at < 0 {
            end = -1 - at;
            let (Ext::Int(more), _) = call("console_fill", vec![Ext::Int(end)]) else { panic!() };
            if more > end { seen = end; continue; }
            if start == end { break; }
        }
        let (Ext::Int(code), after) = call("console_take", vec![s(""), Ext::Int(start), Ext::Int(end - start), Ext::Int(i64::from(at >= 0))]) else { panic!() };
        call("console_write", vec![s(&format!("{code} {before}")), Ext::Bool(false)]);
        call("console_write", vec![after[0].clone(), Ext::Bool(true)]);
        let (Ext::Int(gone), _) = call("console_take", vec![s(""), Ext::Int(start - 1), Ext::Int(0), Ext::Int(0)]) else { panic!() };
        assert_eq!(gone, rt::code::GONE);
    }
    assert_eq!(native(&args, &input), String::from_utf8(shown.lock().unwrap().clone()).unwrap());
}

/// `std.math`: los mismos bits en todas partes, y a un paso como mucho de la biblioteca del sistema.
#[test]
fn math_is_close() {
    let ask = |name: &str, x: f64, y: f64| format!("{name} {x:?} {y:?}");
    // Calculados con 1400 bits.
    let exact = [
        ("exp", 1.0, 0.0, 2.718281828459045),
        ("exp", -1.0, 0.0, 0.36787944117144233),
        ("exp", 0.5, 0.0, 1.6487212707001282),
        ("exp", -745.0, 0.0, 5e-324),
        ("exp", -740.0, 0.0, 4.2e-322),
        ("exp", -708.5, 0.0, 2.006132305331306e-308),
        ("exp", 709.7, 0.0, 1.6549840276802644e+308),
        ("exp", 1e-09, 0.0, 1.000000001),
        ("exp", 20.25, 0.0, 622964442.1984454),
        ("exp", -600.5, 0.0, 1.6075467697937942e-261),
        ("ln", 2.0, 0.0, 0.6931471805599453),
        ("ln", 0.5, 0.0, -0.6931471805599453),
        ("ln", 1.0000001, 0.0, 9.999999505838704e-08),
        ("ln", 0.9999999, 0.0, -1.0000000494736474e-07),
        ("ln", 1e+300, 0.0, 690.7755278982137),
        ("ln", 5e-324, 0.0, -744.4400719213812),
        ("ln", 3e-310, 0.0, -712.7027665394861),
        ("ln", 0.6875, 0.0, -0.3746934494414107),
        ("sin", 1.0, 0.0, 0.8414709848078965),
        ("sin", 0.785, 0.0, 0.706825181105366),
        ("sin", 0.7853981633974483, 0.0, 0.7071067811865475),
        ("sin", 3.141592653589793, 0.0, 1.2246467991473532e-16),
        ("sin", 1e+22, 0.0, -0.8522008497671888),
        ("sin", 1.7976931348623157e+308, 0.0, 0.004961954789184062),
        ("sin", 1000000.0, 0.0, -0.34999350217129294),
        ("sin", 0.126, 0.0, 0.12566686854972925),
        ("sin", 1e-09, 0.0, 1e-09),
        ("sin", 5.319372648326541e+255, 0.0, 1.0),
        ("cos", 1.0, 0.0, 0.5403023058681398),
        ("cos", 0.785, 0.0, 0.7073882691671998),
        ("cos", 1.5707963267948966, 0.0, 6.123233995736766e-17),
        ("cos", 1e+22, 0.0, 0.523214785395139),
        ("cos", -1.7976931348623157e+308, 0.0, -0.9999876894265599),
        ("cos", 1000000.0, 0.0, 0.9367521275331447),
        ("cos", 5.319372648326541e+255, 0.0, -4.687165924254628e-19),
        ("cos", 3.0, 0.0, -0.9899924966004454),
        ("cos", 2.2, 0.0, -0.5885011172553458),
        ("pow", 2.0, 0.5, 1.4142135623730951),
        ("pow", 10.0, -300.0, 1e-300),
        ("pow", 1.0000001, 1000000000.0, 2.6881038582144647e+43),
        ("pow", 0.9999999999948244, -85201851414608.23, 3.254898871608948e+191),
        ("pow", 5e-324, 0.25, 1.4908919308538355e-81),
        ("pow", 1.5, -700.5, 4.447060434980365e-124),
        ("pow", 123.456, 7.89, 3.1771028258180936e+16),
        ("pow", -3.0, 33.0, -5559060566555523.0),
        ("pow", 9.0, 1.5, 27.0),
        ("atan2", 1.0, 2.0, 0.4636476090008061),
        ("atan2", 2.0, 1.0, 1.1071487177940904),
        ("atan2", -1.0, 2.0, -0.4636476090008061),
        ("atan2", 1.0, -2.0, 2.677945044588987),
        ("atan2", -5.0, -3.0, -2.1112158270654806),
        ("atan2", 1e-300, 1.0, 1e-300),
        ("atan2", 3.0, 1e+300, 2.9999999999999996e-300),
        ("atan2", 1e+200, 1e-200, 1.5707963267948966),
        ("atan2", 7e-309, 7e-42, 9.999999999999998e-268),
        ("atan2", 0.0625, 1.0, 0.06241880999595735),
        ("atan2", 1e+308, -1.5e+308, 2.5535900500422257),
    ];
    let mut cases: Vec<(String, String)> = exact.iter().map(|(name, x, y, want)| (ask(name, *x, *y), shown(*want))).collect();
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    let odd = [0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1.5, -1.5, 2.5, 3.0, -3.0, 0.49999999999999994, inf, -inf, nan, 4503599627370495.5, -4503599627370497.0, 1e300, 5e-324];
    for x in odd {
        for (name, want) in [("floor", x.floor()), ("ceil", x.ceil()), ("round", x.round())] { cases.push((ask(name, x, 0.0), shown(want))); }
        if x == 0.0 || !x.is_finite() { for (name, want) in [("exp", x.exp()), ("ln", x.ln()), ("sin", x.sin()), ("cos", x.cos())] { cases.push((ask(name, x, 0.0), shown(want))); } }
        for y in odd {
            if [x, y].iter().all(|v| *v == 0.0 || v.abs() == 1.0 || !v.is_finite()) { cases.push((ask("atan2", x, y), shown(x.atan2(y)))); }
            if x == 0.0 || x.abs() == 1.0 || !x.is_finite() || !y.is_finite() || x < 0.0 && y.fract() != 0.0 { cases.push((ask("pow", x, y), shown(x.powf(y)))); }
        }
    }
    agrees(&cases);
    let mut seed = 5u64;
    let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed ^ seed >> 29) as f64 / 2f64.powi(64) };
    let (mut asks, mut want) = (vec![], vec![]);
    for _ in 0..400 {
        let (x, y, big) = (next() * 20.0 - 10.0, next() * 20.0 - 10.0, f64::from_bits((next() * 9218868437227405311.0) as u64));
        for x in [x, x * 70.0, big] {
            for (name, y, out) in [("floor", 0.0, x.floor()), ("ceil", 0.0, x.ceil()), ("round", 0.0, x.round()), ("exp", 0.0, x.exp()), ("ln", 0.0, x.ln()), ("sin", 0.0, x.sin()), ("cos", 0.0, x.cos()), ("atan2", y, x.atan2(y)), ("pow", y, x.powf(y))] {
                asks.push(ask(name, x, y));
                want.push(out);
            }
        }
    }
    let both = answers(&asks.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(both[0].1 == both[1].1, "los dos motores difieren");
    for ((ask, got), want) in asks.iter().zip(&both[0].1).zip(want) {
        let got: f64 = got.parse().unwrap();
        let near = got == want || got.is_nan() && want.is_nan() || got.to_bits().abs_diff(want.to_bits()) <= if ask.starts_with(['f', 'r']) || ask.starts_with("ce") { 0 } else { 2 };
        assert!(near, "{ask}: {got:?} y la del sistema {want:?}");
    }
}
