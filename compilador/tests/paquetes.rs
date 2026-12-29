//! Proyectos con `nexo.toml` y dependencias en carpetas de al lado: qué hace cada orden, qué dicen
//! los errores y cuándo cambia `nexo.lock`. Las reglas del lenguaje están en `contrato/`.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Una carpeta nueva con esos archivos.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("paquetes").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files { write(&dir, file, text); }
    dir
}
fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
fn read(dir: &Path, file: &str) -> String { std::fs::read_to_string(dir.join(file)).unwrap().replace('\r', "") }

/// Código, salida y salida de errores de una orden dada en `dir`.
fn nexo(dir: &Path, args: &[&str]) -> (i32, String, String) { typed(dir, args, "") }
fn typed(dir: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(dir).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = c.stdin.take().unwrap().write_all(input.as_bytes());
    let o = c.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\r', "").replace('\\', "/");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}

fn manifest(name: &str, version: &str, root: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nroot = \"{root}\"\n\n[dependencies]\n{deps}")
}

/// `tienda` usa `geometria` con otro nombre, y esa usa `base`.
fn shop(name: &str) -> PathBuf {
    folder(name, &[
        ("base/nexo.toml", &manifest("base", "0.1.0", "base.n", "")),
        ("base/base.n", "pub trait Medible {\n    fn Medir(self: view) -> F64;\n}\n\npub fn Doble(x: view F64) -> F64 with unrestricted {\n    return x * 2.0;\n}\n\nfn TestDoble() {\n    AssertEq(Doble(1.0), 2.0);\n}\n"),
        ("geometria/nexo.toml", &manifest("geometria", "0.2.0", "src/geometria.n", "base = { path = \"../base\" }\n")),
        ("geometria/src/geometria.n", "// Formas planas.\n//\n// ```nexo\n// use geometria.Circulo;\n//\n// fn Main() {\n//     Print(Circulo(1.0).Area());\n// }\n// ```\n// ```salida\n// 3.0\n// ```\n\npub mod formas;\n\npub use base.Doble;\npub use package.formas.Circulo;\n"),
        ("geometria/src/formas.n", "use base.Medible;\n\npub struct Circulo {\n    pub radio: F64;\n}\n\nextend Circulo {\n    pub fn Area(self: view) -> F64 with unrestricted {\n        return 3.0 * self.radio * self.radio;\n    }\n}\n\nimpl Medible for Circulo {\n    fn Medir(self: view) -> F64 {\n        return self.Area();\n    }\n}\n\nextend I64 {\n    pub fn Cuadrado(self: view) -> I64 with unrestricted {\n        return self * self;\n    }\n}\n\nfn TestArea() {\n    AssertEq(Circulo(2.0).Area(), 12.0);\n}\n"),
        ("tienda/nexo.toml", &manifest("tienda", "1.0.0", "main.n", "geo = { path = \"../geometria\", version = \"0.2.0\" }\n")),
        ("tienda/main.n", "use geo.Circulo;\nuse extension geo.formas.I64;\nuse std.cli;\n\npub fn Precio(c: view Circulo) -> F64 with unrestricted {\n    return c.Area() * 2.0;\n}\n\nfn Main() {\n    Print(\"{Precio(Circulo(2.0))} {geo.Doble(2.0)} {3.Cuadrado()} {cli.Args()}\");\n}\n\nfn TestPrecio() {\n    AssertEq(Precio(Circulo(1.0)), 6.0);\n}\n"),
        ("tienda/ejemplos/demo.n", "use geo;\nuse tienda;\n\nfn Main() {\n    Print(tienda.Precio(geo.Circulo(1.0)));\n}\n"),
        ("tienda/LEEME.md", "```nexo\nuse tienda;\n\nfn Main() {\n    Print(tienda.Precio(geo.Circulo(1.0)));\n}\n```\n```salida\n6.0\n```\n"),
    ])
}

#[test]
fn every_command_knows_the_project() {
    let dir = shop("ordenes");
    let shop = dir.join("tienda");
    let (code, out, err) = nexo(&shop, &["run"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "24.0 4.0 9 []\n", "nexo.lock: base 0.1.0: fijado\nnexo.lock: geometria 0.2.0: fijado\n"));
    // Desde fuera, con argumentos, y desde una carpeta de dentro.
    assert_eq!(nexo(&dir, &["run", "tienda", "a", "b"]), (0, "24.0 4.0 9 [a, b]\n".into(), String::new()));
    assert_eq!(nexo(&shop.join("ejemplos"), &["run"]).1, "24.0 4.0 9 []\n");
    // Otro programa de la carpeta usa el proyecto por su nombre.
    assert_eq!(nexo(&dir, &["run", "tienda/ejemplos/demo.n"]), (0, "6.0\n".into(), String::new()));
    assert_eq!(nexo(&shop, &["check"]), (0, "sin errores\n".into(), String::new()));
    assert_eq!(nexo(&dir, &["check", "tienda", "--json"]), (0, "[]\n".into(), String::new()));
    assert_eq!(nexo(&shop, &["build"]).0, 0);
    let exe = shop.join("tienda").with_extension(std::env::consts::EXE_EXTENSION);
    assert_eq!(String::from_utf8(Command::new(exe).output().unwrap().stdout).unwrap().trim_end(), "24.0 4.0 9 []");
    assert_eq!(nexo(&shop, &["fmt", "--check"]), (0, "2 archivos, 0 sin formato\n".into(), String::new()));
    // Las pruebas de una dependencia son cosa suya.
    let (code, out, _) = nexo(&shop, &["test"]);
    assert!(code == 0 && out.contains("bien   TestPrecio") && out.contains("1 prueba: 1 bien"), "{out}");
    let (code, out, _) = nexo(&dir, &["test"]);
    assert!(code == 0 && out.contains("geometria/src/formas.n\n  bien   formas.TestArea") && out.contains("3 pruebas: 3 bien"), "{out}");
    let (code, out, err) = nexo(&dir, &["test", "--doc"]);
    assert!(code == 0 && out.contains("2 pruebas: 2 bien"), "{out}{err}");
}

#[test]
fn the_console_sees_the_dependencies() {
    let dir = shop("consola");
    let said = "use geo.Circulo;\nlet c = Circulo(2.0)\ngeo.Doble(c.Area())\ntienda.Precio(c)\nbase.Doble(1.0)\n:load ../geometria/src/formas.n\nCirculo(1.0).Area()\n";
    let (code, out, err) = typed(&dir.join("tienda"), &["repl"], said);
    assert_eq!((code, out.as_str()), (0, "c : Circulo\n24.0 : F64\n24.0 : F64\ncargado: ../geometria/src/formas.n\n3.0 : F64\n"), "{err}");
    assert!(err.contains("`base` no está entre las dependencias de `tienda`") && err.contains("`base = { path = \"../base\" }`"), "{err}");
    let (_, _, err) = typed(&dir.join("tienda"), &["repl"], "geometria.Doble(1.0)\nuse color.Rojo;\n");
    assert!(err.contains("en este proyecto se llama `geo`") && err.contains("`mod color;`, y otro proyecto, en las dependencias"), "{err}");
    write(&dir, "tienda/nexo.toml", "[package]\n");
    let (code, _, err) = typed(&dir.join("tienda"), &["repl"], "1\n");
    assert!(code == 1 && err.contains("falta `name = "), "{err}");
}

#[test]
fn a_loose_program_is_left_alone() {
    let dir = folder("suelto", &[("a.n", "mod b;\n\nfn Main() {\n    Print(b.Uno());\n}\n"), ("b.n", "pub fn Uno() -> I64 with unrestricted {\n    return 1;\n}\n")]);
    // Puede haber un proyecto más arriba, pero no en las carpetas de estas pruebas.
    assert_eq!(nexo(&dir, &["run", "a.n"]), (0, "1\n".into(), String::new()));
    assert!(!dir.join("nexo.lock").exists());
    let (code, _, err) = nexo(&dir, &["run"]);
    assert!(code == 2 && err.contains("en esta carpeta no hay ningún nexo.toml"), "{err}");
    let (code, _, err) = nexo(&dir, &["check", "."]);
    assert!(code == 2 && err.contains("en . no hay ningún nexo.toml"), "{err}");
    // Sin dependencias no hay nada que fijar.
    write(&dir, "nexo.toml", &manifest("suelto", "0.1.0", "a.n", ""));
    assert_eq!(nexo(&dir, &["run"]), (0, "1\n".into(), String::new()));
    assert!(!dir.join("nexo.lock").exists());
}

/// Un `nexo.lock` con las tablas mal puestas no vale, aunque dentro diga lo mismo: se señala, y no se toca (issue 74).
#[test]
fn the_lock_has_its_exact_shape() {
    let dir = shop("forma");
    let shop = dir.join("tienda");
    nexo(&shop, &["check"]);
    let good = read(&shop, "nexo.lock");
    assert_eq!(good.matches("[[package]]").count(), 2);
    let second = good.rfind("[[package]]").unwrap();
    let mut bad: Vec<(String, String)> = ["[[packages]]", "[package]", "[[ui.package]]", "[[package.ui]]", "[[other]]", "[[Package]]"].iter()
        .flat_map(|h| [(good.replacen("[[package]]", h, 1), "nexo.lock:4:1".to_owned()), (format!("{}{}", &good[..second], good[second..].replacen("[[package]]", h, 1)), "nexo.lock:10:1".to_owned())]).collect();
    bad.push((good.replacen("name =", "nombre = 1\nname =", 1), "nexo.lock:5:1".into()));
    bad.push((good.replacen("format = 1", "format = 1\notro = 2", 1), "nexo.lock:3:1".into()));
    bad.push((format!("{good}\n{}", &good[second..]), "nexo.lock:".into()));
    for (text, at) in &bad {
        write(&shop, "nexo.lock", text);
        for order in [&["lock", "--check"][..], &["check"], &["run"]] {
            let (code, out, err) = nexo(&shop, order);
            assert!(code == 1 && out.is_empty() && err.contains("este archivo no lo escribió Nexo") && err.contains(at.as_str()), "{order:?} {code}\n{out}{err}\n{text}");
        }
        assert_eq!(&read(&shop, "nexo.lock"), text);
    }
    // `nexo lock` lo vuelve a hacer.
    assert_eq!(nexo(&shop, &["lock"]).0, 0);
    assert_eq!(read(&shop, "nexo.lock"), good);
}

#[test]
fn the_lock_changes_only_when_asked() {
    let dir = shop("fijadas");
    let shop = dir.join("tienda");
    nexo(&shop, &["check"]);
    let first = read(&shop, "nexo.lock");
    assert!(first.contains("name = \"base\"\nversion = \"0.1.0\"\npath = \"../base\"\nchecksum = \"sha256:"), "{first}");
    assert!(first.contains("name = \"geometria\"\nversion = \"0.2.0\"\npath = \"../geometria\"\n") && first.ends_with("dependencies = [\"base\"]\n"), "{first}");
    assert_eq!(nexo(&shop, &["lock", "--check"]), (0, "todo está como en nexo.lock\n".into(), String::new()));

    // Cambiar el código con la misma versión no molesta al trabajar, y se puede preguntar.
    let code = read(&dir, "base/base.n");
    write(&dir, "base/base.n", &code.replace("x * 2.0", "x + x"));
    assert_eq!(nexo(&shop, &["check"]), (0, "sin errores\n".into(), String::new()));
    assert_eq!(read(&shop, "nexo.lock"), first);
    assert_eq!(nexo(&shop, &["lock", "--check"]), (1, "base 0.1.0: su código ha cambiado\n".into(), String::new()));
    // Los saltos de línea de Windows no son un cambio.
    write(&dir, "base/base.n", &code.replace('\n', "\r\n"));
    assert_eq!(nexo(&shop, &["lock", "--check"]).0, 0);

    // Una versión nueva se acepta a mano.
    write(&dir, "base/nexo.toml", &manifest("base", "0.2.0", "base.n", ""));
    let (status, out, err) = nexo(&shop, &["run"]);
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(err.contains("error[NX-E1311]: `base` está fijado en la 0.1.0 y en ../base está la 0.2.0\n  --> nexo.lock:6:11") && err.contains("ejecuta `nexo lock`"), "{err}");
    assert_eq!(nexo(&shop, &["check", "--json"]).1.matches("NX-E1311").count(), 1);
    assert_eq!(nexo(&shop, &["lock", "--check"]), (1, "base: fijada la 0.1.0 y está la 0.2.0\n".into(), String::new()));
    assert_eq!(nexo(&shop, &["lock"]), (0, "base: de la 0.1.0 a la 0.2.0\n".into(), String::new()));
    assert_eq!(nexo(&shop, &["run"]).0, 0);

    // Lo que se quita del manifiesto se quita solo; lo demás conserva su huella.
    let before = read(&shop, "nexo.lock");
    write(&dir, "extra/nexo.toml", &manifest("extra", "0.1.0", "extra.n", ""));
    write(&dir, "extra/extra.n", "");
    write(&dir, "tienda/nexo.toml", &manifest("tienda", "1.0.0", "main.n", "geo = { path = \"../geometria\" }\nextra = { path = \"../extra\" }\n"));
    assert_eq!(nexo(&shop, &["check"]).2, "nexo.lock: extra 0.1.0: fijado\n");
    write(&dir, "tienda/nexo.toml", &manifest("tienda", "1.0.0", "main.n", "geo = { path = \"../geometria\" }\n"));
    assert_eq!(nexo(&shop, &["check"]).2, "nexo.lock: extra 0.1.0: ya no se usa\n");
    assert_eq!(read(&shop, "nexo.lock"), before);

    // Un archivo estropeado se dice, y se rehace si se pide.
    write(&dir, "tienda/nexo.lock", "<<<<<<< HEAD\nformat = 1\n");
    let (status, _, err) = nexo(&shop, &["check"]);
    assert!(status == 1 && err.contains("nexo.lock:1:1") && err.contains("`nexo lock`"), "{err}");
    assert_eq!(nexo(&shop, &["lock"]).0, 0);
    assert_eq!(read(&shop, "nexo.lock"), before);
}

#[test]
fn manifest_mistakes_say_what_to_write() {
    let good = "[package]\nname = \"p\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n";
    let dir = folder("errores", &[("main.n", "fn Main() {\n}\n"), ("x/nada.txt", ""), ("x/y/nexo.toml", "[package]\nname = 1\n")]);
    for (text, place, says) in [
        ("", "1:1", "falta la tabla `[package]`"),
        ("[package]\nname = \"p\"\nversion = \"0.1.0\"\n", "1:1", "falta `root = \"main.n\"`"),
        ("[package]\nname = \"mi-app\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n", "2:8", "`mi_app`"),
        ("[package]\nname = \"std\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n", "2:8", "ya significa algo"),
        ("[package]\nname = \"p\"\nversion = \"1.0\"\nroot = \"main.n\"\n", "3:11", "son tres números"),
        ("[package]\nname = \"p\"\nversion = \"0.1.0\"\nroot = \"../main.n\"\n", "4:8", "de esta carpeta"),
        ("[package]\nname = \"p\"\nversion = \"0.1.0\"\nroot = \"otro.n\"\n", "4:8", "no existe el archivo principal, otro.n"),
        ("[package]\nname = p\n", "2:8", "un texto va entre comillas: \"p\""),
        ("[package]\nnombre = \"p\"\n", "2:1", "`[package]` no lleva `nombre`"),
        ("name = \"p\"\n", "1:1", "va dentro de `[package]`"),
        (&format!("{good}[dependences]\n"), "5:1", "no existe la tabla `dependences`"),
        (&format!("{good}[dependencies]\na = \"1.0.0\"\n"), "6:5", "falta decir en qué carpeta está `a`"),
        (&format!("{good}[dependencies]\na = {{ git = \"x\" }}\n"), "6:7", "una dependencia no lleva `git`"),
        (&format!("{good}[dependencies]\na = {{ path = \"..\\x\" }}\n"), "6:17", "en una ruta usa `/`"),
        (&format!("{good}[dependencies.a]\npath = \"falta\"\n"), "6:8", "no existe la carpeta de `a`: falta"),
        (&format!("{good}[dependencies]\na = {{ path = \"main.n\" }}\n"), "6:14", "no un archivo"),
        (&format!("{good}[dependencies]\na = {{ path = \"x\" }}\n"), "6:14", "en x no hay ningún `nexo.toml`"),
        (&format!("{good}[dependencies]\na = {{ path = \".\" }}\n"), "6:1", "un paquete no depende de sí mismo"),
    ] {
        write(&dir, "nexo.toml", text);
        let (code, _, err) = nexo(&dir, &["check"]);
        assert!(code == 1 && err.contains(&format!("--> nexo.toml:{place}\n")) && err.contains(says), "{text}\n{err}");
        // Igual si se da el archivo.
        assert_eq!(nexo(&dir, &["check", "main.n"]).2, err, "{text}");
    }
    // El error de una dependencia se señala en su archivo.
    write(&dir, "nexo.toml", &format!("{good}[dependencies]\na = {{ path = \"x/y\" }}\n"));
    let (_, out, _) = nexo(&dir, &["check", "--json"]);
    assert!(out.contains("\"file\":\"x/y/nexo.toml\",\"line\":2") || out.contains("x//y//nexo.toml"), "{out}");
}

#[test]
fn renaming_stays_in_the_given_packages() {
    let files: &[(&str, &str)] = &[
        ("lib/nexo.toml", &manifest("lib", "0.1.0", "lib.n", "")),
        ("lib/lib.n", "pub fn sumar(a: view I64, b: view I64) -> I64 with unrestricted {\n    return a + b;\n}\n"),
        ("app/nexo.toml", &manifest("app", "0.1.0", "main.n", "lib = { path = \"../lib\" }\n")),
        ("app/main.n", "fn doble(app: view I64) -> I64 {\n    return lib.sumar(app, app);\n}\n\nfn Main() {\n    Print(doble(2));\n}\n"),
    ];
    let dir = folder("nombres", files);
    let (code, out, err) = nexo(&dir, &["fmt", "app", "--fix-names"]);
    assert!(code == 0 && out.contains("`doble` ahora es `Doble`") && !out.contains("sumar"), "{out}{err}");
    assert_eq!(read(&dir, "lib/lib.n"), files[1].1);
    assert!(read(&dir, "app/main.n").contains("return lib.sumar("));
    // Con las dos carpetas cambian las dos.
    let (code, out, err) = nexo(&dir, &["fmt", ".", "--fix-names"]);
    assert!(code == 0 && out.contains("`sumar` ahora es `Sumar`, en 2 sitios"), "{out}{err}");
    assert_eq!(nexo(&dir, &["run", "app"]).1, "4\n");
}

/// El ejemplo de la guía es el de `ejemplos/paquetes`, y hace lo que dice.
#[test]
fn the_example_of_the_guide() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"));
    let guide = read(from, "GUIA.md");
    let files: Vec<_> = ["dinero/nexo.toml", "dinero/dinero.n", "dinero/moneda.n", "recibo/nexo.toml", "recibo/main.n", "recibo/nexo.lock"].map(|f| (f, read(&from.join("ejemplos/paquetes"), f))).into();
    for (f, text) in &files { if !f.starts_with("dinero/") && !f.ends_with("lock") || f.ends_with("toml") { assert!(guide.contains(&format!("```\n{text}```")), "la guía no enseña {f}"); } }
    let dir = folder("guia", &files.iter().map(|(f, t)| (*f, t.as_str())).collect::<Vec<_>>());
    assert_eq!(nexo(&dir, &["run", "recibo"]), (0, "Total: 16,04 €\n".into(), String::new()));
    assert_eq!(nexo(&dir, &["lock", "recibo", "--check"]).0, 0);
    assert_eq!(nexo(&dir, &["test"]).0, 0);
    assert_eq!(nexo(&dir, &["fmt", ".", "--check"]).0, 0);
    let (_, out, _) = nexo(&dir.join("recibo"), &["doc", "dinero.De"]);
    assert!(guide.contains(&format!("$ nexo doc dinero.De\n{out}```")), "{out}");
}

#[test]
fn a_dependency_can_bring_its_c_code() {
    let dir = folder("con_c", &[
        ("sumas/nexo.toml", &manifest("sumas", "0.1.0", "sumas.n", "")),
        ("sumas/sumas.n", "@link(\"nativo.c\") unsafe mod nativo;\n\npub fn Sumar(a: view I32, b: view I32) -> I32 with unrestricted {\n    return nativo.Sumar(a, b);\n}\n"),
        ("sumas/nativo.n", "@extern(\"sumar\") pub fn Sumar(a: view I32, b: view I32) -> I32 with unrestricted;\n"),
        ("sumas/nativo.c", "#include <stdint.h>\nint32_t sumar(int32_t a, int32_t b) { return a + b; }\n"),
        ("app/nexo.toml", &manifest("app", "0.1.0", "main.n", "sumas = { path = \"../sumas\" }\n")),
        ("app/main.n", "fn Main() {\n    Print(sumas.Sumar(2, 3));\n}\n"),
    ]);
    let (code, out, err) = nexo(&dir, &["run", "app"]);
    assert_eq!((code, out.as_str()), (0, "5\n"), "{err}");
    write(&dir, "sumas/nativo.c", "#include <stdint.h>\nint32_t sumar(int32_t a, int32_t b) { return b + a; }\n");
    assert_eq!(nexo(&dir, &["lock", "app", "--check"]).1, "sumas 0.1.0: su código ha cambiado\n");
}
