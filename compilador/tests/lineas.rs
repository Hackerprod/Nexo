//! `console.ReadLine`, escrita en Nexo sobre tres piezas del sistema: las mismas líneas en los dos motores, venga como venga la entrada.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn write(name: &str, text: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lineas");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name).with_extension("n");
    std::fs::write(&path, text).unwrap();
    path
}
/// El programa en el intérprete, optimizado y sin optimizar.
fn engines(path: &Path) -> Vec<Command> {
    let mut run = Command::new(NEXO);
    run.arg("run").arg(path);
    let mut all = vec![run];
    for mode in [&[][..], &["--debug"], &["--no-hot"]] {
        let exe = path.with_extension(format!("{}exe", mode.join("")));
        let o = Command::new(NEXO).arg("build").args(mode).arg(path).arg("-o").arg(&exe).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        all.push(Command::new(exe));
    }
    all
}
/// Lo que escribe con esa entrada, que llega a trozos de ese tamaño.
fn feed(c: &mut Command, input: &[u8], step: usize) -> String {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut to, mut from) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    let mut out = String::new();
    std::thread::scope(|s| {
        s.spawn(move || for part in input.chunks(step) { to.write_all(part).unwrap(); });
        from.read_to_string(&mut out).unwrap();
    });
    assert!(child.wait().unwrap().success());
    out.replace('\r', "")
}

const SHOW: &str = r#"use std.console;
fn Main() {
    var last = 0;
    while last < 3 {
        match console.ReadLine() {
            Ok(Some(line)) => {
                let n = line.ByteLen();
                Print(if n < 60 then "{n} [{line}]" else "{n} {line.StartsWith("ñx")} {line.EndsWith("ñ")}");
            },
            Ok(None) => { last += 1; Print("fin"); },
            Err(e) => { Print("error {e}"); }
        }
    }
}
"#;

/// Lo que tiene que salir, dicho de la forma más simple.
fn expected(input: &[u8]) -> String {
    let mut out = String::new();
    let mut lines: Vec<&[u8]> = input.split(|b| *b == b'\n').collect();
    let rest = lines.pop().unwrap();
    let all = lines.into_iter().map(|l| l.strip_suffix(b"\r").unwrap_or(l)).chain((!rest.is_empty()).then_some(rest));
    for (i, l) in all.enumerate() {
        let l = if i == 0 { l.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(l) } else { l };
        out += &match std::str::from_utf8(l) {
            Err(_) => "error -9120\n".to_owned(),
            Ok(t) if t.len() < 60 => format!("{} [{t}]\n", t.len()),
            Ok(t) => format!("{} {} {}\n", t.len(), t.starts_with("ñx"), t.ends_with('ñ')),
        };
    }
    (out + "fin\nfin\nfin\n").replace('\r', "")
}

#[test]
fn every_kind_of_line() {
    let long = |n: usize| [b"\xC3\xB1x".to_vec(), "ñ".repeat(n).into_bytes(), b"\n".to_vec()].concat();
    let mut mixed = b"\xEF\xBB\xBFhola\r\n\nma\xC3\xB1ana\n\xFF\nsigue\n\xEF\xBB\xBFno es la primera\n\r\ndos\r\r\nen \r medio\n\0\n".to_vec();
    // Más larga que lo que se lee de una vez, con un carácter partido por la mitad del corte, y otra mucho más.
    for n in [32_700, 32_767, 32_768, 100, 400_000] { mixed.extend(long(n)); }
    for i in 0..5000 { mixed.extend(format!("línea {i}{}\n", "·".repeat(i % 40)).as_bytes()); }
    mixed.extend(b"cortada \xC3\nsin salto final\r");
    let cases: Vec<Vec<u8>> = vec![mixed, vec![], b"\n".to_vec(), b"\r\n".to_vec(), b"\r".to_vec(), b"\xEF\xBB\xBF".to_vec(), b"\xEF\xBB\xBF\r\nx".to_vec(), b"\xEF\xBB\nx".to_vec(), b"x\n\xC3".to_vec(), long(40)];
    let path = write("clases", SHOW);
    for (e, engine) in engines(&path).iter_mut().enumerate() {
        for (i, input) in cases.iter().enumerate() {
            for step in [1 << 20, 4096, 777] {
                let (got, want) = (feed(engine, input, step), expected(input));
                let at = got.lines().zip(want.lines()).position(|(a, b)| a != b);
                assert!(got == want, "motor {e}, entrada {i} de {step} en {step}: en la línea {at:?} sale {:?} y se esperaba {:?}", at.map(|k| got.lines().nth(k)), at.map(|k| want.lines().nth(k)));
            }
        }
        // De una en una, letra a letra.
        assert_eq!(feed(engine, "añ\r\n\n·".as_bytes(), 1), expected("añ\r\n\n·".as_bytes()));
    }
}

/// Lo que se pregunta se ve antes de esperar la respuesta, también si la salida no es una pantalla.
#[test]
fn a_question_is_shown_before_waiting() {
    let path = write("pregunta", "use std.console;\nfn Main() {\n    for k in 0..<3 { let a = console.Ask(\"{k}? \").Or(\"mal\"); Print(\"<{a}>\"); }\n}\n");
    for mut engine in engines(&path) {
        let mut child = engine.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (mut to, mut from) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let mut read = |n: usize| { let mut b = vec![0; n]; from.read_exact(&mut b).unwrap(); String::from_utf8(b).unwrap() };
        assert_eq!(read(3), "0? ");
        to.write_all(b"si\n").unwrap();
        assert_eq!(read(8), "<si>\n1? ");
        // Dos de golpe: la segunda ya está leída cuando se pregunta.
        to.write_all(b"a\nb\n").unwrap();
        assert_eq!(read(11), "<a>\n2? <b>\n");
        assert!(child.wait().unwrap().success());
    }
}

/// Varios hilos a la vez, con la entrada llegando a trozos: ninguna línea se pierde, se repite ni se mezcla con otra.
#[test]
fn threads_share_the_input() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programas");
    let path = write("hilos", &std::fs::read_to_string(here.join("lineas_hilos.n")).unwrap());
    let (input, want) = (std::fs::read(here.join("lineas_hilos.in")).unwrap(), std::fs::read_to_string(here.join("lineas_hilos.out")).unwrap().replace('\r', ""));
    let input: Vec<u8> = String::from_utf8(input).unwrap().replace('\r', "").into_bytes();
    for engine in &mut engines(&path) {
        for step in [1 << 20, 5000, 333] { assert_eq!(feed(engine, &input, step), want); }
    }
}
