//! Las tres aplicaciones de validación de `ejemplos/validacion`, con los dos motores: terminan bien, dicen sus errores, aguantan
//! más de lo que admiten y cierran sin dejar nada a medias. Sus reglas se prueban aparte, con `nexo test`.
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

fn source(path: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos/validacion").join(path) }

/// Cómo ejecutar un programa con cada motor: la orden y lo que va delante de sus argumentos.
fn engines(name: &str) -> [Vec<PathBuf>; 2] {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aplicaciones");
    std::fs::create_dir_all(&folder).unwrap();
    let exe = folder.join(name.replace('/', "_")).with_extension("exe");
    let build = Command::new(NEXO).arg("build").arg(source(name)).arg("-o").arg(&exe).output().unwrap();
    assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
    [vec![NEXO.into(), "run".into(), source(name), "--".into()], vec![exe]]
}

fn command(engine: &[PathBuf], args: &[&str]) -> Command {
    let mut c = Command::new(&engine[0]);
    c.args(&engine[1..]).args(args).stdin(Stdio::null());
    c
}

/// El código, la salida y los errores.
fn run(engine: &[PathBuf], args: &[&str]) -> (i32, String, String) {
    let o = command(engine, args).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (o.status.code().unwrap_or(-1), text(&o.stdout), text(&o.stderr))
}

#[test]
fn records_program() {
    let data = source("envios/datos/envios.csv");
    let data = data.to_str().unwrap();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let table = "país  envíos  entregados    kg  importe\nCU         3           2   3.0    74.39\nMX         2           2  13.2    72.99\nCO         1           1   0.8    15.75\nDO         1           1   0.7    14.25\n";
    let bad = "línea 6: no enviamos a `ZZ`\nlínea 9: `4x0` no es un número entero\nlínea 10: 95000 está fuera de lo que se admite\nlínea 11: tiene 3 campos y son 5\nlínea 13: no tiene guía\n";
    for engine in engines("envios/sencilla.n") { assert_eq!(run(&engine, &[data]), (0, table.into(), bad.into())); }
    for (i, engine) in engines("envios/main.n").iter().enumerate() {
        assert_eq!(run(engine, &[data, "--registro", "error"]), (0, table.into(), String::new()));
        let (code, json, warned) = run(engine, &[data, data, "-f", "json"]);
        assert_eq!((code, warned.lines().count()), (0, 17), "{warned}");
        assert!(json.starts_with(r#"{"leidas":28,"grupos":[{"pais":"CU","envios":3,"#) && json.contains("su guía ya salió 14 líneas antes"), "{json}");
        // Demasiadas líneas malas: ni informe, ni medio archivo.
        let saved = folder.join(format!("informe-{i}.txt"));
        let _ = std::fs::remove_file(&saved);
        let path = saved.to_str().unwrap();
        assert_eq!(run(engine, &[data, "--registro", "error", "--max-rechazos", "4", "-s", path]), (3, String::new(), format!("error: {data}: hay más de 4 líneas malas\n")));
        assert!(!saved.exists());
        assert_eq!(run(engine, &[data, "--registro", "error", "-s", path]), (0, String::new(), String::new()));
        assert_eq!(std::fs::read_to_string(&saved).unwrap().replace('\r', ""), table);
        assert_eq!(run(engine, &["no-existe.csv"]).0, 1);
        assert_eq!(run(engine, &[data, "--linea-max", "3"]).0, 2);
        // Un informe que no se pudo escribir entero no es un informe.
        #[cfg(target_os = "linux")]
        {
            let full = std::fs::OpenOptions::new().write(true).open("/dev/full").unwrap();
            let o = command(engine, &[data, "--registro", "error"]).stdout(full).output().unwrap();
            assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stderr).as_ref()), (Some(1), "error: no se pudo escribir en la consola (-9002)\n"));
        }
    }
}

struct Running(Child, BufReader<std::process::ChildStdout>);
impl Running {
    fn new(mut c: Command) -> (Self, String) {
        let mut child = c.stdout(Stdio::piped()).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        (Self(child, out), line.trim().rsplit(' ').next().unwrap().to_owned())
    }
}
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

#[test]
fn store_program() {
    let (server, load) = std::thread::scope(|s| {
        let load = s.spawn(|| engines("almacen/carga.n"));
        (engines("almacen/main.n"), load.join().unwrap())
    });
    for (server, load) in server.iter().zip(&load) {
        let (_carrier, price) = Running::new(command(server, &["transportista", "--puerto", "0", "--espera", "3"]));
        let serve = |more: &[&str]| Running::new(command(server, &[&["servir", "--puerto", "0", "--transportista", &price, "--articulos", "20"], more].concat()));
        // Más ventas a la vez de las que se admiten: a unas se les dice que vuelvan, y las cuentas cuadran.
        let (mut store, base) = serve(&["--ventas", "8"]);
        let (code, out, err) = run(load, &[&base, "-c", "30", "-v", "5", "--articulos", "20"]);
        assert!(code == 0 && out.contains("  201\n") && out.contains("  503\n") && out.contains("las cuentas cuadran"), "{code}\n{out}{err}");
        // Se le pide que acabe: no deja nada apartado.
        if cfg!(unix) {
            assert!(Command::new("kill").args(["-TERM", &store.0.id().to_string()]).status().unwrap().success());
            let mut rest = String::new();
            store.1.read_to_string(&mut rest).unwrap();
            assert_eq!((rest.as_str(), store.0.wait().unwrap().code()), ("Cerrado. Reservas sin acabar: 0\n", Some(0)));
        }
        // El error de coordinación sembrado se ve desde fuera, y siempre: todos quieren lo mismo.
        let (_store, base) = serve(&["--sembrar-fallo"]);
        let (code, out, _) = run(load, &[&base, "-c", "10", "-v", "3", "--articulos", "1", "--lectores", "0"]);
        assert!(code == 4 && out.contains("  201\n"), "{code}\n{out}");
    }
}

#[test]
fn cloth_program() {
    for engine in engines("tela/sencilla.n") { assert_eq!(run(&engine, &[]).1, "el centro del borde de abajo está en 1.0028, 1.9285\n"); }
    for (i, engine) in engines("tela/main.n").iter().enumerate() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cuadros-{i}"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for layout in ["filas", "columnas"] {
            assert_eq!(run(engine, &["--puntos", layout, "--cortar", "200:10,7", "--cuadros", folder.to_str().unwrap()]), (0, "paso 1000: 299 puntos, centro 0.9450, lo más bajo 1.9678\n10 cuadros guardados\n".into(), String::new()));
        }
        assert_eq!(std::fs::metadata(folder.join("001000.pgm")).unwrap().len(), 65_551);
        for (args, code) in [(&["--dt", "0.2"][..], 4), (&["--maximo", "100"], 3), (&["--cortar", "5:3,3", "--cortar", "6:3,3"], 2), (&["--pasos", "100000000", "--tiempo", "100"], 5)] {
            assert_eq!(run(engine, args).0, code, "{args:?}");
        }
        // Quien guarda los cuadros falla: el cálculo no se queda esperándolo.
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::create_dir_all(folder.join("000100.pgm")).unwrap();
        let (code, out, err) = run(engine, &["--cuadros", folder.to_str().unwrap()]);
        assert!(code == 1 && out.starts_with("paso 1000: ") && err.contains("000100.pgm"), "{code} {out}{err}");
    }
}
