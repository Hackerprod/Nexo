//! HTTP entre procesos, siempre dentro de este equipo: el cliente de Nexo contra un servidor
//! de respuestas fijas, y los servidores de Nexo contra el cliente de Nexo y a mano.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn source(path: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join(path) }

/// Las dos formas de ejecutar un programa: interpretado y como ejecutable.
fn engines(source: &Path) -> [Command; 2] {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("red");
    std::fs::create_dir_all(&folder).unwrap();
    let exe = folder.join(source.file_stem().unwrap()).with_extension("exe");
    let build = Command::new(NEXO).arg("build").arg(source).arg("-o").arg(&exe).output().unwrap();
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
    let mut run = Command::new(NEXO);
    run.arg("run").arg(source);
    [run, Command::new(exe)]
}

struct Running(Child);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

/// Lo que contesta el servidor de respuestas fijas.
fn answer(mut c: TcpStream) {
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut input = BufReader::new(c.try_clone().unwrap());
    let (mut head, mut size) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).unwrap_or(0) == 0 { return; }
        if let Some(n) = line.strip_prefix("Content-Length: ") { size = n.trim().parse().unwrap(); }
        if line == "\r\n" { break; }
        head += &line;
    }
    let mut body = vec![0; size];
    input.read_exact(&mut body).unwrap();
    let path = head.split(' ').nth(1).unwrap().to_owned();
    let long = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\n{}", if head.starts_with("HEAD") { "" } else { "hola!" });
    let big = format!("HTTP/1.1 200 OK\r\nContent-Length: 200000\r\n\r\n{}", "z".repeat(200_000));
    let echo;
    let reply: &[u8] = match path.as_str() {
        "/largo" => long.as_bytes(),
        // El carácter ñ va partido entre dos trozos.
        "/trozos" => b"HTTP/1.1 200 OK\r\ntransfer-encoding: Chunked\r\n\r\n4;a=b\r\nni\xC3\xB1\r\n1\r\no\r\n3\r\n: \xC3\r\n1\r\n\xB1\r\n0\r\nX: 1\r\n\r\n",
        "/final" => b"HTTP/1.0 200 OK\r\nContent-Type: x\r\n\r\nhasta el final",
        "/aviso" => b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 201 \r\nContent-Length: 0\r\n\r\n",
        "/nada" => b"HTTP/1.1 204 No Content\r\n\r\n",
        "/perdido" => b"HTTP/1.1 404 No\r\nContent-Length: 2\r\n\r\nno",
        "/salta" => b"HTTP/1.1 302 Found\r\nLocation: /largo\r\nContent-Length: 0\r\n\r\n",
        "/grande" => big.as_bytes(),
        "/cortado" => b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nmedio",
        "/roto" => b"HOLA\r\n\r\n",
        "/binario" => b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n\xFF\xFE",
        "/lento" => { let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Le"); std::thread::sleep(Duration::from_millis(1500)); b"" }
        "/dos" => b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab",
        _ => {
            let seen: Vec<_> = head.lines().filter(|l| !l.starts_with("Host")).collect();
            let text = format!("{} | {}", seen.join(" | "), String::from_utf8_lossy(&body));
            echo = format!("HTTP/1.1 200 OK\r\nX-Largo: {}\r\nContent-Type: {text}\r\nContent-Length: 0\r\n\r\n", text.len());
            echo.as_bytes()
        }
    };
    let _ = c.write_all(reply);
}

const SEEN: &str = "\
/largo: 200 true tipo=Some(text/plain) [hola!]
/trozos: 200 true tipo=None [niño: ñ]
/final: 200 true tipo=Some(x) [hasta el final]
/aviso: 201 true tipo=None []
/nada: 204 true tipo=None []
/perdido: 404 false tipo=None [no]
/salta: 302 false tipo=None []
/grande: 200 true tipo=None [200000 bytes]
/cortado: la conexión se cortó
/roto: HTTP mal escrito
/binario: el contenido no es texto UTF-8
/lento: se agotó el tiempo de espera
/dos: HTTP mal escrito
eco: 200 true tipo=Some(POST /eco?a=%C3%B1%20b HTTP/1.1 | Content-Type: text/plain | Content-Length: 7 | Connection: close | ¡hola!) []
otro: 200 true tipo=Some(PURGE /eco HTTP/1.1 | X-Uno: 1 | Connection: close |) []
cabeza: 200 true tipo=Some(text/plain) []
colado: encabezado no válido
https: nadie atiende en esa dirección
sin http: la URL tiene que ser como `https://equipo/ruta`
usuario: la URL tiene que ser como `https://equipo/ruta`
";

#[test]
fn client_reads_every_kind_of_answer() {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", door.local_addr().unwrap().port());
    std::thread::spawn(move || for c in door.incoming().flatten() { std::thread::spawn(|| answer(c)); });
    for mut engine in engines(&source("tests/programas/red_cliente.n")) {
        let out = engine.arg(&base).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).replace('\r', ""), SEEN, "{}", String::from_utf8_lossy(&out.stderr));
    }
}

/// Cifrado sin `async`, entre dos procesos y con los dos motores mezclados: hablan el mismo idioma.
#[test]
fn encrypted_between_engines() {
    let program = source("tests/programas/red_cifrado.n");
    let keys = source("contrato/certificados");
    for (mut server, mut client) in engines(&program).into_iter().zip(engines(&program).into_iter().rev()) {
        let mut server = Running(server.arg("servir").arg(&keys).stdout(Stdio::piped()).spawn().unwrap());
        let mut lines = BufReader::new(server.0.stdout.take().unwrap()).lines().map(Result::unwrap);
        let first = lines.next().unwrap();
        client.args(["pedir", &first]);
        // El segundo puerto se abre al acabar con el primero: el cliente espera a que se lo digan.
        let second = Path::new(env!("CARGO_TARGET_TMPDIR")).join("puerto");
        let _ = std::fs::remove_file(&second);
        client.arg(&second).arg(&keys);
        let client = client.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        std::fs::write(&second, lines.next().unwrap()).unwrap();
        let out = client.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).replace('\r', ""), "ida por localhost y vuelta\n400003 bytes y el final\nida por 127.0.0.1 y vuelta\n400003 bytes y el final\nPOST /x cuerpo\n", "{}", String::from_utf8_lossy(&out.stderr));
        assert!(server.0.wait().unwrap().success());
    }
}

/// Envía bytes y devuelve la respuesta entera.
fn talk(port: u16, text: &[u8]) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    // Puede contestar y cerrar antes de leerlo todo.
    let _ = c.write_all(text);
    let mut out = vec![];
    c.read_to_end(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn wait_for(port: u16) {
    let start = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(start.elapsed() < Duration::from_secs(10), "el servidor no abre el puerto {port}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// El programa objetivo 27 tal cual, cambiando solo el puerto por uno libre.
#[test]
fn objective_server_answers() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = std::fs::read_to_string(source("../corpus/objetivo/27_ex02_http_json.n")).unwrap();
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("salud.n");
    std::fs::write(&copy, text.replace("8080", &port.to_string())).unwrap();
    for mut engine in engines(&copy) {
        let _server = Running(engine.spawn().unwrap());
        wait_for(port);
        // Dos conexiones calladas no paran a las demás.
        let _quiet = [TcpStream::connect(("127.0.0.1", port)).unwrap(), TcpStream::connect(("127.0.0.1", port)).unwrap()];
        let start = Instant::now();
        assert_eq!(talk(port, b"GET /salud HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n"),
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"estado\":\"ok\"}");
        assert!(talk(port, b"POST /salud HTTP/1.1\r\nHost: a\r\nConnection: close\r\nContent-Length: 2\r\n\r\nab").starts_with("HTTP/1.1 405 "));
        assert!(talk(port, b"GET /otra HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").starts_with("HTTP/1.1 404 "));
        assert!(start.elapsed() < Duration::from_secs(3), "una conexión callada para el servidor");
        for (text, status) in [
            ("GET /salud HTTP/1.1\r\n\r\n", 400),
            ("GET /salud HTTP/1.0\r\n\r\n", 200),
            ("GET /salud HTTP/2.0\r\nHost: a\r\n\r\n", 505),
            ("GET /%zz HTTP/1.1\r\nHost: a\r\n\r\n", 400),
            ("GET  /salud HTTP/1.1\r\nHost: a\r\n\r\n", 400),
            ("GET /salud HTTP/1.1\r\nHost : a\r\n\r\n", 400),
            ("GET /salud HTTP/1.1\r\nHost: a\r\n doblado\r\n\r\n", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\n1", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: +1\r\n\r\n1", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nabXX\r\n0\r\n\r\n", 400),
            ("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\nFFFFFFFFFFFF\r\n", 413),
            // La ú partida: el cuerpo no es texto.
            ("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 6\r\n\r\nñandú", 400),
        ] {
            let got = talk(port, text.as_bytes());
            assert!(got.starts_with(&format!("HTTP/1.1 {status} ")), "{text}\n{got}");
        }
        // Más de lo permitido: se contesta aunque se siga enviando.
        let mut big = b"POST /salud HTTP/1.1\r\nHost: a\r\nContent-Length: 1048577\r\n\r\n".to_vec();
        big.resize(big.len() + 1_048_577, b'x');
        assert!(talk(port, &big).starts_with("HTTP/1.1 413 "));
        assert!(talk(port, &[b'x'; 40_000]).starts_with("HTTP/1.1 431 "));
    }
}

/// El ejemplo con estado, atendiendo a varios clientes a la vez.
#[test]
fn example_server_keeps_notes() {
    for mut engine in engines(&source("ejemplos/servidor.n")) {
        let mut server = Running(engine.arg("0").stdout(Stdio::piped()).spawn().unwrap());
        let mut line = String::new();
        BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port: u16 = line.trim().rsplit(':').next().unwrap().parse().unwrap();
        let post = |text: &str| talk(port, format!("POST /notas HTTP/1.1\r\nHost: a\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}", text.len()).as_bytes());
        std::thread::scope(|s| for _ in 0..8 {
            s.spawn(|| for _ in 0..25 { assert!(post(r#"{"texto":"piñón \"y\" más"}"#).starts_with("HTTP/1.1 201 ")); });
        });
        assert!(post("{").contains("JSON mal escrito: línea 1, columna 2"));
        assert!(post("{}").starts_with("HTTP/1.1 422 "));
        let all = talk(port, b"GET /notas HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
        assert_eq!(all.matches("piñón").count(), 200);
        assert!(all.ends_with(r#"{"id":200,"texto":"piñón \"y\" más"}]"#), "{all}");
        assert!(talk(port, b"GET /?q=%3Cb%3E HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").contains("Hola, &lt;b&gt;"));
    }
}

/// El tablero: el mismo programa es servidor y cliente, y lo guardado sigue ahí al volver a abrirlo.
#[test]
fn example_board_serves_itself() {
    let saved = Path::new(env!("CARGO_TARGET_TMPDIR")).join("red/tablero.json");
    let engine = engines(&source("ejemplos/tablero.n"));
    for i in 0..2 {
        let _ = std::fs::remove_file(&saved);
        let program = || {
            let mut c = Command::new(engine[i].get_program());
            c.args(engine[i].get_args());
            c
        };
        let start = || {
            let mut server = Running(program().arg("servir").arg(&saved).arg("--puerto=0").stdout(Stdio::piped()).spawn().unwrap());
            let mut line = String::new();
            BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
            let port = format!("--puerto={}", line.trim().rsplit(' ').next().unwrap());
            (server, port)
        };
        let ask = |port: &str, args: &[&str]| {
            let o = program().args(args).arg(port).output().unwrap();
            (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).replace('\r', ""))
        };
        let (server, port) = start();
        assert_eq!(ask(&port, &["crear", "Comprar piñones", "alta"]), (0, "creada la 1\n".into()));
        assert_eq!(ask(&port, &["crear", "Leer", "normal"]), (0, "creada la 2\n".into()));
        assert_eq!(ask(&port, &["crear", " ", "normal"]), (1, "error: 400: el texto está vacío\n".into()));
        assert_eq!(ask(&port, &["hecha", "1"]), (0, "[x] 1. Comprar piñones (!)\n".into()));
        assert_eq!(ask(&port, &["hecha", "7"]), (1, "error: 404: no hay tarea 7\n".into()));
        drop(server);
        let (_server, port) = start();
        assert_eq!(ask(&port, &["borrar", "2"]), (0, "borrada: [ ] 2. Leer\n".into()));
        assert_eq!(ask(&port, &["lista"]), (0, "[x] 1. Comprar piñones (!)\n".into()));
    }
}

/// Con la señal de terminar, el servidor deja acabar la petición que tiene a medias y sale con código 0.
#[cfg(unix)]
#[test]
fn asked_to_stop_it_finishes_first() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = std::fs::read_to_string(source("../corpus/objetivo/27_ex02_http_json.n")).unwrap();
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("salud_cierre.n");
    std::fs::write(&copy, text.replace("8080", &port.to_string())).unwrap();
    for (mut engine, signal) in engines(&copy).into_iter().zip(["-INT", "-TERM"]) {
        let mut server = Running(engine.spawn().unwrap());
        wait_for(port);
        let mut half = TcpStream::connect(("127.0.0.1", port)).unwrap();
        half.write_all(b"GET /salud HTTP/1.1\r\nHo").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(Command::new("kill").args([signal, &server.0.id().to_string()]).status().unwrap().success());
        // Ya no entra nadie, y la que estaba a medias acaba.
        let start = Instant::now();
        while TcpStream::connect(("127.0.0.1", port)).is_ok() {
            assert!(start.elapsed() < Duration::from_secs(5), "el puerto sigue abierto");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(server.0.try_wait().unwrap().is_none(), "no espera a la petición en curso");
        half.write_all(b"st: a\r\n\r\n").unwrap();
        let mut out = String::new();
        half.read_to_string(&mut out).unwrap();
        assert!(out.ends_with("{\"estado\":\"ok\"}"), "{out}");
        assert!(server.0.wait().unwrap().success());
    }
}

#[test]
#[ignore]
fn final_many_times() {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", door.local_addr().unwrap().port());
    std::thread::spawn(move || for c in door.incoming().flatten() { std::thread::spawn(|| answer(c)); });
    let e = engines(&source("tests/programas/red_final.n"));
    let rust = |n: usize| for _ in 0..n {
        let mut c = TcpStream::connect(base.trim_start_matches("http://")).unwrap();
        c.set_nodelay(true).unwrap();
        c.write_all(b"GET /final HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.ends_with("hasta el final"), "{out}");
    };
    let t = Instant::now(); rust(1000); println!("Rust solo: {:?} cada una", t.elapsed() / 1000);
    let t = Instant::now(); std::thread::scope(|s| for _ in 0..12 { s.spawn(|| rust(1000)); }); println!("Rust, 12 a la vez: {:?} cada una", t.elapsed() / 1000);
    for x in &e { let t = Instant::now(); Command::new(x.get_program()).args(x.get_args()).arg(&base).output().unwrap(); println!("Nexo solo: {:?} cada una", t.elapsed() / 3000); }
    let t = Instant::now();
    std::thread::scope(|s| for i in 0..12 {
        let (base, e) = (&base, &e[i % 2]);
        s.spawn(move || {
            let o = Command::new(e.get_program()).args(e.get_args()).arg(base).output().unwrap();
            println!("{i}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        });
    });
    println!("Nexo, 12 a la vez: {:?} cada una", t.elapsed() / 3000);
}
