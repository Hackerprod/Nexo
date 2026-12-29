//! Lanzar otros programas, el entorno y lo que falta de los archivos: `std.process`, `std.env` y `std.fs`, con programas de verdad,
//! en el intérprete y en el ejecutable. El programa lanzado es otro de Nexo, y así vale en todos los sistemas.
use std::path::{Path, PathBuf};
use std::process::Command;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");

const WANT: &str = "argumentos true 0 0
entorno=(no está)
NEXO_UNA=a=b c
NEXO_OTRA=ñ
NEXO_VACIA=
NEXO_NO=(no está)

dentro ñ

mucho 248890 228890 true
poco a poco 248890 228890 0
callado true
cerrado true
código 7 me voy

sin entrada fin

antes
<dice>
<en medio>
0
en marcha true true true
cortado true true true
a la vez [0, 1, 2, 3, 4, 5, 6, 7]
no existe -9221
no existe -9221
sin carpeta -9201
variable mal -9206
hora true
real true true
permisos hola
temporal true true true true true
";

fn build(name: &str, out: &Path, more: &[&str]) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sistema").join(name);
    let r = Command::new(NEXO).arg("build").args(more).arg(source).arg("-o").arg(out).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

#[test]
fn programs_run_programs() {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sistema");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    // Con un espacio en la ruta, que es donde se parte mal una orden.
    let (kid, fast, slow) = (tmp.join("el hijo.exe"), tmp.join("padre.exe"), tmp.join("padre-debug.exe"));
    build("hijo.n", &kid, &[]);
    build("padre.n", &fast, &[]);
    build("padre.n", &slow, &["--debug"]);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sistema/padre.n");
    let mut run = Command::new(NEXO);
    run.arg("run").arg(source);
    for (who, mut c) in [("intérprete", run), ("ejecutable", Command::new(fast)), ("sin optimizar", Command::new(slow))] {
        let folder = tmp.join(who);
        std::fs::create_dir_all(&folder).unwrap();
        let r = c.arg(&kid).arg(folder).env_remove("NEXO_NO").output().unwrap();
        let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
        // Los ocho que se lanzan con `Start` escriben donde este.
        assert_eq!(text(&r.stderr), "me voy\n".repeat(8), "{who}");
        assert_eq!(text(&r.stdout), WANT, "{who}");
        assert_eq!(r.status.code(), Some(0), "{who}");
    }
}
