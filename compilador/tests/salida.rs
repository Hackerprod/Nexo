//! Lo que sale: bytes por la consola, avisos a otro programa, archivos por partes, y mirar si unos bytes son texto. En `nexo run` y en un ejecutable.
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PROGRAM: &str = r#"use std.cli;
use std.console;
use std.core;
use std.fs;
use std.task;
use std.text;
use std.time;

// Sin reservar nada, con un trozo prestado.
fn Vale(bytes: view Slice<U8>) -> Bool with no_alloc, no_io, no_block, no_suspend {
    return text.CheckUtf8(bytes).IsOk();
}

// Un caso por trozo: cuántos bytes tiene, y ellos.
fn Utf8(ruta: view String) -> Result<(), I64> {
    let todo = fs.ReadBytes(ruta)?;
    var at = 0;
    var linea = "";
    while at < todo.Len() {
        let fin = at + 1 + I64(todo[at]);
        let caso = todo[at + 1..<fin];
        match text.CheckUtf8(caso) {
            Ok(_) => {
                edit linea.Append("bien\n");
            },
            Err(e) => {
                edit linea.Append("{e.At} {e.Unfinished}\n");
            }
        }
        if Vale(caso) != caso.ToText().IsOk() {
            return Err(1);
        }
        at = fin;
    }
    console.Print(linea)?;
    return Ok(());
}

fn Avisa() -> Result<(), I64> {
    console.Print("listo")?;
    Print("");
    console.Flush()?;
    while true {
        match console.ReadLine()? {
            Some(linea) => {
                console.WriteBytes([0, 255, 13, 10])?;
                console.Println(linea)?;
                console.Flush()?;
            },
            None => {
                return Ok(());
            }
        }
    }
}

fn Salen() -> Result<(), I64> {
    var todos: Bytes = [];
    for i in 0..<256 {
        edit todos.Push(U8(i));
    }
    console.Print("a")?;
    console.WriteBytes(todos)?;
    console.WriteBytes([])?;
    Print("b");
    console.WriteBytes(todos[10..<14])?;
    for i in 0..<1000 {
        console.WriteBytes(todos)?;
    }
    return Ok(());
}

async fn Espera(ms: view I64) {
    await task.Sleep(ms);
}

// Nadie lee: se sabe al vaciar, o antes.
fn Cerrada() -> Result<(), I64> {
    let linea = "x".Repeat(1000);
    for i in 0..<100 {
        console.Println(linea)?;
        console.Flush()?;
        task.Run(Espera(5));
    }
    return Ok(());
}

// Lo primero que se escribe ya no llega: se dice, y da tiempo a recoger lo suyo.
fn Rota(largo: view Bool, ruta: view String) -> Result<(), I64> {
    fs.WriteText(ruta, "a medias")?;
    let trozo = core.FillList(U8(120), if largo then 300000 else 1);
    let escrito = console.WriteBytes(trozo);
    let salido = console.Flush();
    // Ya se sabe: `Print` no acaba el programa.
    Print("nadie");
    fs.Delete(ruta)?;
    let _ = console.PrintError("{escrito.IsErr()} {salido}");
    return Ok(());
}

// Solo `Print`, que no puede decirlo: no sigue para siempre.
fn Pregona() {
    var i = 0;
    while true {
        Print(i);
        i += 1;
    }
}

fn Cierra(ruta: view String) -> Result<(), I64> {
    var archivo = fs.OpenWrite(ruta)?;
    edit archivo.Write([1, 2, 3])?;
    Print(move archivo.Finish());
    Print(fs.WriteText(ruta, "x"));
    Print(fs.AppendBytes(ruta, [1]));
    return Ok(());
}

fn Escribe(ruta: view String, partes: view I64) -> Result<(), I64> {
    var trozo: Bytes = [];
    for i in 0..<3000 {
        edit trozo.Push((i * 7).WrappingU8());
    }
    var archivo = fs.OpenWrite(ruta)?;
    for i in 0..<partes {
        edit archivo.Write(trozo[i..<2000 + i])?;
        edit archivo.Write([])?;
    }
    edit archivo.WriteText("ñ\r\n")?;
    edit archivo.WriteText("")?;
    return move archivo.Finish();
}

// Sale a medias: lo escrito está, y el archivo, cerrado.
fn Medias(ruta: view fs.Path) -> Result<(), I64> {
    var archivo = ruta.OpenWrite(append: true)?;
    edit archivo.Write([1, 2, 3])?;
    return Err(5);
}

fn Archivos(ruta: view String) -> Result<(), I64> {
    for partes in [0, 1, 50] {
        Escribe(ruta, partes)?;
        Print(fs.Size(ruta)?);
    }
    AssertEq(Medias(fs.Path.New(ruta)?), Err(5));
    let todo = fs.ReadBytes(ruta)?;
    let n = todo.Len();
    Print(todo[n - 7..<n]);
    var bien = true;
    for i in 0..<50 {
        for k in 0..<2000 {
            bien = bien and todo[i * 2000 + k] == ((i + k) * 7).WrappingU8();
        }
    }
    Print(bien);
    for i in 0..<9000 {
        AssertEq(Medias(fs.Path.New(ruta)?), Err(5));
    }
    Print(fs.Size(ruta)? - n);
    fs.Delete(ruta)?;
    Print(fs.OpenWrite("{ruta}/no/esta").IsErr());
    Print(fs.OpenWrite(".").IsErr());
    let suelto: Bytes = [9, 8, 7, 6, 0];
    fs.WriteBytes(ruta, suelto[1..<3])?;
    fs.AppendBytes(ruta, suelto[2..<5])?;
    fs.AppendBytes(ruta, suelto[2..<2])?;
    fs.Path.New(ruta)?.AppendBytes(suelto)?;
    Print(fs.ReadBytes(ruta)?);
    fs.WriteBytes(ruta, [])?;
    Print(fs.Size(ruta)?);
    fs.Delete(ruta)?;
    return Ok(());
}

fn Lleno() -> Result<(), I64> {
    var archivo = fs.OpenWrite("/dev/full", append: true)?;
    Print(edit archivo.Write([]));
    return edit archivo.Write([1]);
}

fn Trabaja(n: view I64) -> I64 {
    var x = n;
    for i in 0..<20000000 {
        x = x.WrappingMul(6364136223846793005).WrappingAdd(i);
    }
    return x;
}

fn Reloj() {
    let nada = time.CpuTicks();
    task.Run(Espera(300));
    let dormido = time.CpuTicks() - nada;
    let antes = time.Ticks();
    var x = 0;
    var hecho = 0;
    // Hasta gastar 100 ms, tarde lo que tarde en una máquina ocupada.
    while hecho < 100000000 {
        x = Trabaja(x) % 1000;
        hecho = time.CpuTicks() - nada - dormido;
    }
    let paso = time.Ticks() - antes;
    // Con un solo hilo no puede gastar más de lo que pasa: se da un margen por los pasos del reloj.
    Print("{dormido >= 0 and dormido < 200000000} {hecho <= paso + 50000000} {x >= -1000}");
}

fn Main() -> Result<(), I64> {
    let args = cli.Args();
    if args[0] == "utf8" {
        return Utf8(args[1]);
    }
    if args[0] == "avisa" {
        return Avisa();
    }
    if args[0] == "bytes" {
        return Salen();
    }
    if args[0] == "cerrada" {
        return Cerrada();
    }
    if args[0] == "rota" {
        return Rota(args[1] == "larga", args[2]);
    }
    if args[0] == "pregona" {
        Pregona();
        return Ok(());
    }
    if args[0] == "cierra" {
        return Cierra(args[1]);
    }
    if args[0] == "lleno" {
        return Lleno();
    }
    if args[0] == "reloj" {
        Reloj();
        return Ok(());
    }
    return Archivos(args[1]);
}
"#;

/// Los dos: `nexo run` y el ejecutable. Cada prueba tiene su carpeta.
fn engines(name: &str) -> (PathBuf, Vec<(&'static str, impl Fn(&[&str]) -> Command + use<>)>) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("salida.n");
    std::fs::write(&source, PROGRAM).unwrap();
    let built = root.join("salida.exe");
    let r = Command::new(env!("CARGO_BIN_EXE_nexo")).arg("build").arg(&source).arg("-o").arg(&built).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let made = ["run", "ejecutable"].map(|which| {
        let (source, built) = (source.clone(), built.clone());
        (which, move |args: &[&str]| {
            let mut c = if which == "run" { let mut c = Command::new(env!("CARGO_BIN_EXE_nexo")); c.arg("run").arg(&source).arg("--"); c } else { Command::new(&built) };
            c.args(args);
            c
        })
    });
    (root, made.into())
}

/// Dónde deja de ser UTF-8 lo dice también la biblioteca de Rust, escrita por otros: todos los pares de bytes, los límites de cada tamaño, y mezclas.
#[test]
fn utf8_is_checked_where_it_breaks() {
    let (root, both) = engines("salida-utf8");
    let mut cases: Vec<Vec<u8>> = vec![vec![]];
    for a in 0..=255u8 { cases.push(vec![a]); for b in 0..=255u8 { cases.push(vec![a, b]); } }
    let edges = [0, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
    for a in 0xe0..=0xf5u8 { for b in edges { for c in edges { cases.push(vec![a, b, c]); for d in edges { cases.push(vec![a, b, c, d]); cases.push(vec![b'x', a, b, c, d, b'y']); } } } }
    let mut seed = 7u64;
    let mut next = |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
    for _ in 0..20_000 {
        let mut one = vec![];
        for _ in 0..next(40) { one.extend(["a", "\0", "ñ", "€", "😀", "\u{10ffff}", "\u{d7ff}", "\u{e000}", "ocho aes"][next(9)].bytes()); }
        match next(3) { 0 => one.truncate(next(one.len() + 1)), 1 if !one.is_empty() => { let at = next(one.len()); one[at] = next(256) as u8; } _ => {} }
        cases.push(one);
    }
    let (mut data, mut want) = (vec![], String::new());
    for c in cases.iter().filter(|c| c.len() < 256) {
        data.push(c.len() as u8);
        data.extend(c);
        want += &match std::str::from_utf8(c) { Ok(_) => "bien\n".into(), Err(e) => format!("{} {}\n", e.valid_up_to(), e.error_len().is_none()) };
    }
    let path = root.join("casos.bin");
    std::fs::write(&path, data).unwrap();
    for (name, run) in &both {
        let r = run(&["utf8", path.to_str().unwrap()]).output().unwrap();
        let out = String::from_utf8(r.stdout).unwrap();
        assert!(r.status.success(), "{name}: {}", String::from_utf8_lossy(&r.stderr));
        for (at, (a, b)) in out.lines().zip(want.lines()).enumerate() { assert_eq!(a, b, "{name}: el caso {at}"); }
        assert_eq!(out.len(), want.len());
    }
}

/// Quien espera la línea la recibe antes de mandar nada: si no saliera, esto no acabaría.
#[test]
fn a_line_arrives_before_it_goes_on() {
    let (_, both) = engines("salida-avisa");
    for (_, run) in &both {
        let mut child = run(&["avisa"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut to = child.stdin.take().unwrap();
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), "listo");
        for i in 0..20 {
            writeln!(to, "{i}").unwrap();
            to.flush().unwrap();
            let want = format!("\0\u{1}\r\n{i}\n").replace('\u{1}', "?").into_bytes().into_iter().map(|b| if b == b'?' { 255 } else { b }).collect::<Vec<_>>();
            let mut got = vec![0; want.len()];
            out.read_exact(&mut got).unwrap();
            assert_eq!(got, want);
        }
        drop(to);
        assert!(child.wait().unwrap().success());
    }
}

/// Los 256 bytes, ni uno más ni uno menos, en su orden con el texto.
#[test]
fn bytes_go_out_as_they_are() {
    let (_, both) = engines("salida-bytes");
    let all: Vec<u8> = (0..=255).collect();
    let mut want = b"a".to_vec();
    want.extend(&all);
    want.extend(b"b\n\x0a\x0b\x0c\x0d");
    for _ in 0..1000 { want.extend(&all); }
    for (name, run) in &both {
        let r = run(&["bytes"]).output().unwrap();
        assert!(r.status.success() && r.stdout == want, "{name}: {} bytes en vez de {}", r.stdout.len(), want.len());
        // Si quien lee se va, da error, y no se queda esperando.
        let mut child = run(&["cerrada"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        drop(child.stdout.take());
        assert!(!child.wait().unwrap().success(), "{name}");
    }
}

/// Quien leía ya no está. Lo que da un resultado lo dice, y el programa sigue y limpia lo suyo; con `Print`, que no lo da, acaba.
#[cfg(unix)]
#[test]
fn a_closed_pipe_is_an_error_to_handle() {
    use std::os::unix::process::ExitStatusExt;
    let (root, both) = engines("salida-rota");
    let gone = || { let (from, to) = std::io::pipe().unwrap(); drop(from); to };
    let path = root.join("a medias.txt");
    for (name, run) in &both {
        for which in ["corta", "larga"] {
            let r = run(&["rota", which, path.to_str().unwrap()]).stdout(gone()).stderr(Stdio::piped()).output().unwrap();
            let said = String::from_utf8_lossy(&r.stderr);
            assert_eq!(said, format!("{} Err(-9002)\nerror: no se pudo escribir en la consola (-9002)\n", which == "larga"), "{name}, {which}");
            assert_eq!(r.status.code(), Some(1), "{name}, {which}");
            assert!(!path.exists(), "{name}, {which}");
        }
        let r = run(&["pregona"]).stdout(gone()).stderr(Stdio::piped()).output().unwrap();
        assert_eq!((r.status.signal(), String::from_utf8_lossy(&r.stderr).as_ref()), (Some(13), ""), "{name}");
    }
}

/// El sistema falla al cerrar: se dice, y se cierra una sola vez.
#[cfg(target_os = "linux")]
#[test]
fn a_failed_close_is_told() {
    let (root, both) = engines("salida-cierra");
    let (code, lib, path) = (root.join("cierra.c"), root.join("cierra.so"), root.join("fallo.bin"));
    std::fs::write(&code, r#"#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
int close(int f) {
    char from[64], to[4096];
    snprintf(from, sizeof from, "/proc/self/fd/%d", f);
    ssize_t n = readlink(from, to, sizeof to - 1);
    int r = (int)syscall(SYS_close, f);
    to[n > 0 ? n : 0] = 0;
    if (!strstr(to, "fallo.bin")) return r;
    (void)!write(2, "cierra\n", 7);
    errno = EIO;
    return -1;
}
"#).unwrap();
    let made = Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(&code).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    for (name, run) in &both {
        let r = run(&["cierra", path.to_str().unwrap()]).env("LD_PRELOAD", &lib).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&r.stdout), "Err(-9299)\nErr(-9299)\nErr(-9299)\n", "{name}: {}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(String::from_utf8_lossy(&r.stderr), "cierra\ncierra\ncierra\n", "{name}");
    }
}

#[test]
fn files_are_written_in_parts() {
    let (root, both) = engines("salida-archivos");
    let path = root.join("ñ datos.bin");
    for (name, run) in &both {
        let r = run(&["archivos", path.to_str().unwrap()]).output().unwrap();
        let out = String::from_utf8_lossy(&r.stdout).replace('\r', "");
        assert_eq!(out, "4\n2004\n100004\n[195, 177, 13, 10, 1, 2, 3]\ntrue\n27000\ntrue\ntrue\n[8, 7, 7, 6, 0, 9, 8, 7, 6, 0]\n0\n", "{name}: {}", String::from_utf8_lossy(&r.stderr));
        if cfg!(target_os = "linux") {
            let r = run(&["lleno"]).output().unwrap();
            assert_eq!((r.status.code(), String::from_utf8_lossy(&r.stdout).as_ref()), (Some(1), "Ok(())\n"), "{name}");
            assert!(String::from_utf8_lossy(&r.stderr).contains("no queda espacio en el disco: /dev/full (-9207)"), "{name}: {}", String::from_utf8_lossy(&r.stderr));
        }
    }
}

#[test]
fn the_processor_clock_only_counts_work() {
    let (_, both) = engines("salida-reloj");
    for (name, run) in &both {
        let r = run(&["reloj"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&r.stdout).trim_end(), "true true true", "{name}: {}", String::from_utf8_lossy(&r.stderr));
    }
}
