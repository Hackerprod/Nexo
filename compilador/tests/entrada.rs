//! La entrada y los archivos por partes: los bytes tal como están, con el tope que se pida, en `nexo run` y en un ejecutable.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROGRAM: &str = r#"use std.cli;
use std.console;
use std.fs;

fn Copia(ruta: view String, most: view I64) -> Result<Bytes, I64> {
    var file = fs.OpenRead(ruta)?;
    var part: Bytes = [];
    var all: Bytes = [];
    while edit file.Read(edit part, most)? > 0 {
        if part.Len() > most or part.Capacity() > most + 64 {
            return Err(1);
        }
        for b in part {
            edit all.Push(b);
        }
    }
    // Después del final sigue siendo el final, y no queda nada de lo anterior.
    if edit file.Read(edit part, most)? != 0 or part.Len() != 0 {
        return Err(2);
    }
    return Ok(all);
}

// Sale a medias, con el archivo abierto.
fn Primero(ruta: view String) -> Result<U8, I64> {
    var file = fs.OpenRead(ruta)?;
    var part: Bytes = [];
    if edit file.Read(edit part, 1)? == 1 {
        return Ok(part[0]);
    }
    return Err(3);
}

fn Main() -> Result<(), I64> {
    let args = cli.Args();
    var part: Bytes = [1, 2, 3];
    if args[0] == "todo" {
        let most = if args[1] == "1" then 1 else 7;
        var all: Bytes = [];
        while console.ReadBytes(edit part, most)? > 0 {
            if part.Len() > most {
                return Err(1);
            }
            for b in part {
                edit all.Push(b);
            }
        }
        Print("{all} {part} {console.ReadBytes(edit part, 0)}");
    } else if args[0] == "mezcla" {
        Print(console.ReadLine()?);
        Print("{console.ReadBytes(edit part, 3)?} {part}");
        Print(console.ReadLine()?);
        Print("{console.ReadBytes(edit part)?} {part}");
        Print(console.ReadLine()?);
    } else {
        for most in [1, 2, 5, 4096, 65536] {
            Print(Copia(args[1], most)? == fs.ReadBytes(args[1])?);
        }
        Print(Copia(args[1], 0));
        Print(Copia("{args[1]}.no", 1));
        var bien = 0;
        for i in 0..<9000 {
            if Primero(args[1]) == Ok(U8(195)) {
                bien += 1;
            }
        }
        Print(bien);
        // Ya cerrado, se puede borrar: Windows no deja si sigue abierto.
        fs.Delete(args[1])?;
    }
    return Ok(());
}
"#;

fn fed(mut c: Command, input: &[u8]) -> Output {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut pipe = child.stdin.take().unwrap();
    // Si acaba sin leerlo todo, la tubería se cierra.
    let _ = pipe.write_all(input);
    drop(pipe);
    child.wait_with_output().unwrap()
}

fn engines(root: &Path) -> impl Fn(&[&str], &[u8]) -> Vec<String> + use<> {
    std::fs::create_dir_all(root).unwrap();
    let source = root.join("entrada.n");
    std::fs::write(&source, PROGRAM).unwrap();
    let built = root.join("entrada.exe");
    let r = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(&source).arg("-o").arg(&built).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    move |args, input| {
        let mut run = Command::new(env!("CARGO_BIN_EXE_nexo"));
        run.arg("run").arg(&source).arg("--").args(args);
        let mut own = Command::new(&built);
        own.args(args);
        [run, own].into_iter().map(|c| {
            let r = fed(c, input);
            assert!(r.status.success(), "{args:?}: {}", String::from_utf8_lossy(&r.stderr));
            String::from_utf8(r.stdout).unwrap().replace("\r\n", "\n")
        }).collect()
    }
}
fn place(name: &str) -> PathBuf { Path::new(env!("CARGO_TARGET_TMPDIR")).join(name) }

/// Juntar los trozos da la entrada exacta, también con saltos de Windows, marcas, ceros, bytes que no son texto y letras partidas.
#[test]
fn standard_input_comes_as_it_is() {
    let both = engines(&place("entrada-consola"));
    for input in [&b"v\n"[..], b"v", b"v\r\n", b"\xef\xbb\xbfv\n", b"", b"\r", b"a\0b\xff\xc3\xb1\xf0\x9f\x98\x80z\n\n", &[b'x'; 200_000][..]] {
        for most in ["1", "7"] {
            if input.len() > 1000 && most == "1" { continue; }
            for out in both(&["todo", most], input) { assert_eq!(out, format!("{input:?} [] Err(-9212)\n"), "{most}"); }
        }
    }
    for out in both(&["mezcla"], b"uno\ndos\ntres\nx") { assert_eq!(out, "Some(uno)\n3 [100, 111, 115]\nSome()\n6 [116, 114, 101, 115, 10, 120]\nNone\n"); }
    for out in both(&["mezcla"], b"\xef\xbb\xbfuno\nabc") { assert_eq!(out, "Some(uno)\n3 [97, 98, 99]\nNone\n0 []\nNone\n"); }
}

/// Un archivo por partes: el mismo contenido con cualquier tope, y cerrado al salir de la función por donde sea.
#[test]
fn files_come_in_parts() {
    let root = place("entrada-archivos");
    let _both = engines(&root);
    let data: Vec<u8> = "ñ😀\0a\r\n".bytes().cycle().take(5001).collect();
    for bytes in [&data[..], &data[..4096], &data[..1], b""] {
        let count = if bytes.is_empty() { 0 } else { 9000 };
        let want = format!("true\ntrue\ntrue\ntrue\ntrue\nErr(-9212)\nErr(-9201)\n{count}\n");
        let path = root.join("datos.bin");
        let source = root.join("entrada.n");
        let built = root.join("entrada.exe");
        for native in [false, true] {
            std::fs::write(&path, bytes).unwrap();
            let mut c = if native { Command::new(&built) } else { let mut c = Command::new(env!("CARGO_BIN_EXE_nexo")); c.arg("run").arg(&source).arg("--"); c };
            c.arg("archivo").arg(&path);
            let r = fed(c, b"");
            assert_eq!(String::from_utf8_lossy(&r.stdout).replace("\r\n", "\n"), want, "{}", String::from_utf8_lossy(&r.stderr));
            assert!(!path.exists());
        }
    }
}
