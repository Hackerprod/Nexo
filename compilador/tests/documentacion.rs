//! `nexo doc`: qué enseña de un programa, de una dependencia y de la biblioteca.
use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("documentacion").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}
fn doc(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(dir).arg("doc").args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\r', "");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}

const FORMAS: &str = "// Formas planas.
// Con sus áreas.

pub mod color;
mod oculto;

pub use package.color.Color;
pub use package.oculto.Medir as Medida;

// Notas de quien lo programa: no salen.
/// Un círculo.
///
/// Se dibuja desde su centro.
@derive(Format, PartialEq)
pub struct Circulo<T: Copy> { pub radio: F64; // en metros
  /// El centro.
  pub x: F64; secreto: T; }
extend Circulo<T> {
  // Su superficie.
  pub fn Area(self: view,
              precision: view I64 = 2) -> F64 with no_alloc, no_io { return self.radio; }
  fn Interno(self: view) { }
}

// Algo que tiene tamaño.
pub trait Medible { type Unidad; // Cuánto mide.
  fn Tamano(self: view) -> F64; }
impl Medible for Circulo<I64> { type Unidad = I64; fn Tamano(self: view) -> F64 { return 1.0; } }
impl Medible for Bool { type Unidad = I64; fn Tamano(self: view) -> F64 { return 1.0; } }

pub enum Forma { Punto, /* */ }
pub const lados: I64 = comptime 4;
pub type Radio = F64;
extend String { /// En mayúsculas y con signo.
  pub fn Gritar(self: view) -> String with unrestricted { return self; } }
fn Ayuda() { }
";

fn shapes(name: &str) -> PathBuf {
    folder(name, &[
        ("formas/nexo.toml", "[package]\nname = \"formas\"\nversion = \"1.2.0\"\nroot = \"formas.n\"\n"),
        ("formas/formas.n", &FORMAS.replace("Punto, /* */", "Punto, // Sin tamaño.\n Caja(F64, F64), Texto(List<String>) ")),
        ("formas/color.n", "/// Un color.\npub enum Color { Rojo, Verde }\n"),
        ("formas/oculto.n", "// Mide algo.\npub fn Medir(x: view F64) -> F64 with unrestricted { return x; }\n"),
        ("app/nexo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nroot = \"main.n\"\n\n[dependencies]\nf = { path = \"../formas\" }\n"),
        ("app/main.n", "fn Main() {\n    esto no compila\n}\n"),
    ])
}

#[test]
fn what_a_library_publishes() {
    let dir = shapes("libreria");
    let (code, out, err) = doc(&dir, &["formas"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "formas 1.2.0

formas
  Formas planas.
  Con sus áreas.

  pub use package.color.Color
      Es formas.color.Color.
      Un color.

  pub fn Medida(x: view F64) -> F64 with unrestricted
      Es formas.oculto.Medir.
      Mide algo.

  @derive(Format, PartialEq)
  pub struct Circulo<T: Copy>
      Un círculo.

      Se dibuja desde su centro.
      pub radio: F64
          en metros
      pub x: F64
          El centro.
      pub fn Area(self: view, precision: view I64 = 2) -> F64 with no_alloc, no_io
          Su superficie.
      impl Medible for Circulo<I64>
      (lo demás es privado)

  pub trait Medible
      Algo que tiene tamaño.
      type Unidad
      fn Tamano(self: view) -> F64

  impl Medible for Bool

  pub enum Forma
      Punto
          Sin tamaño.
      Caja(F64, F64)
      Texto(List<String>)

  pub const lados: I64 = comptime 4

  pub type Radio = F64

  extend String
      Se activa con `use extension formas.String;`
      pub fn Gritar(self: view) -> String with unrestricted
          En mayúsculas y con signo.

formas.color

  pub enum Color
      Un color.
      Rojo
      Verde
");
    // Lo privado, solo si se pide. No se escribe ningún archivo.
    let (_, out, _) = doc(&dir, &["formas", "--all"]);
    for x in ["fn Ayuda()", "secreto: T", "fn Interno(self: view)", "formas.oculto\n"] { assert!(out.contains(x), "{x}\n{out}"); }
    assert!(!dir.join("app/nexo.lock").exists());
}

#[test]
fn a_dependency_even_if_the_program_is_broken() {
    let dir = shapes("dependencia");
    let app = dir.join("app");
    let (code, out, _) = doc(&app, &["f.Circulo.Area"]);
    assert_eq!((code, out.as_str()), (0, "f\n\n  @derive(Format, PartialEq)\n  pub struct Circulo<T: Copy>\n      pub fn Area(self: view, precision: view I64 = 2) -> F64 with no_alloc, no_io\n          Su superficie.\n"));
    // Una cosa por su nombre, esté donde esté, y siguiendo lo que se vuelve a publicar.
    assert_eq!(doc(&app, &["f", "Verde"]).1, "f.color\n\n  pub enum Color\n      Verde\n");
    assert!(doc(&app, &["f.Color"]).1.starts_with("f.color\n\n  pub enum Color\n      Un color.\n"));
    assert_eq!(doc(&app, &["f.color"]).1, doc(&app, &["f", "color"]).1);
    let (code, _, err) = doc(&app, &["f.Ayuda"]);
    assert!(code == 1 && err.contains("es privado; con `--all`"), "{err}");
    let (code, _, err) = doc(&app, &["f.circ"]);
    assert!(code == 1 && err.contains("se parecen: `f.Circulo`"), "{err}");
    let (code, _, err) = doc(&app, &["g"]);
    assert!(code == 2 && err.contains("hay `f`, `app`, `std`"), "{err}");
    // El propio programa sí tiene que estar bien.
    let (code, _, err) = doc(&app, &[]);
    assert!(code == 1 && err.contains("main.n:2"), "{err}");
    assert!(doc(&dir, &[]).2.contains("uso: nexo doc"));
}

#[test]
fn for_other_programs() {
    let dir = shapes("json");
    let (_, out, _) = doc(&dir, &["formas", "Area", "--json"]);
    assert_eq!(out.replace("formas\\\\", "formas/"), "{\"name\":\"formas\",\"version\":\"1.2.0\",\"modules\":[{\"name\":\"formas\",\"file\":\"formas/formas.n\",\"doc\":\"\",\"items\":[{\"kind\":\"struct\",\"name\":\"Circulo\",\"path\":\"formas.Circulo\",\"signature\":\"pub struct Circulo<T: Copy>\",\"doc\":\"\",\"derives\":[\"Format\",\"PartialEq\"],\"private_fields\":false,\"file\":\"formas/formas.n\",\"line\":15,\"members\":[{\"kind\":\"fn\",\"name\":\"Area\",\"path\":\"formas.Circulo.Area\",\"signature\":\"pub fn Area(self: view, precision: view I64 = 2) -> F64 with no_alloc, no_io\",\"doc\":\"Su superficie.\",\"params\":[{\"name\":\"self\",\"mode\":\"view\",\"type\":null,\"default\":null},{\"name\":\"precision\",\"mode\":\"view\",\"type\":\"I64\",\"default\":\"2\"}],\"returns\":\"F64\",\"contract\":[\"no_alloc\",\"no_io\"],\"file\":\"formas/formas.n\",\"line\":20}]}]}]}\n");
    let (code, out, _) = doc(&dir.join("app"), &["--json"]);
    assert!(code == 1 && out.starts_with("[{\"code\":\"NX-"), "{out}");
}

#[test]
fn a_field_shows_its_name_in_json() {
    let src = "use std.json;\n@derive(JsonEncode)\npub struct Dato {\n    // Lo que mide.\n    @json(name: \"a \\\"b\\\"\") pub Ancho: I64;\n    @json(skip)\n    pub Cache: I64; // Se calcula.\n}\nfn Main() { }\n";
    let dir = folder("campos-json", &[("a.n", src)]);
    let (_, out, _) = doc(&dir, &["a.n"]);
    assert!(out.contains("      @json(name: \"a \\\"b\\\"\")\n      pub Ancho: I64\n          Lo que mide.\n      @json(skip)\n      pub Cache: I64\n          Se calcula.\n"), "{out}");
    let (_, out, _) = doc(&dir, &["a.n", "--json"]);
    assert!(out.contains("\"signature\":\"pub Ancho: I64\"") && out.contains("\"json_name\":\"a \\\"b\\\"\"") && out.contains("\"json_skip\":true"), "{out}");
}

#[test]
fn the_library_is_there() {
    let dir = folder("biblioteca", &[("a.n", "")]);
    let (code, out, _) = doc(&dir, &["std"]);
    assert!(code == 0 && out.contains("std.json\n  JSON: leer y escribir.\n  Json MaxDepth"), "{out}");
    // Cada módulo dice para qué es, y todo lo que está en la guía existe.
    for (name, _) in nexo::stdlib::MODULES.iter().filter(|m| !nexo::stdlib::hidden(m.0)) { assert!(out.contains(&format!("std.{name}\n  ")), "{name}"); }
    let lines: Vec<_> = out.lines().collect();
    for (i, l) in lines.iter().enumerate() { if l.starts_with("std.") { assert!(lines[i + 1].contains(' ') && lines[i + 1].ends_with(['.', ':']), "{l} no dice para qué es: {}", lines[i + 1]); } }
    let (code, out, _) = doc(&dir, &["std.prelude.Push"]);
    assert!(code == 0 && out.contains("fn Push<T>(xs: edit List<T>, x: move T)\n      Añade al final."), "{out}");
    let (code, out, _) = doc(&dir, &["std.json.Parse", "--json"]);
    assert!(code == 0 && out.contains("\"returns\":\"Result<Json, I64>\",\"contract\":[\"no_block\",\"no_suspend\"]"), "{out}");
    assert_eq!(doc(&dir, &["std", "--json"]).0, 0);
}
