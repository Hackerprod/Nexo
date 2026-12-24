//! `nexo check --expand` enseña de verdad lo que se compila: el mismo programa, con ese código en
//! lugar de los `@derive`, hace lo mismo.
use std::path::Path;
use std::process::Command;

const NEXO: &str = env!("CARGO_BIN_EXE_nexo");
fn nexo(args: &[&str]) -> (String, bool) { let o = Command::new(NEXO).args(args).output().unwrap(); (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), o.status.success()) }

#[test]
fn shown_code_is_the_one_compiled() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("contrato/valido");
    for name in ["d03_json_leer", "d03_json_enum", "d03_json_generico", "d03_json_con_regla", "d03_json_nombres", "d03_json_fuera", "d03_json_fuera_generico"] {
        let path = root.join(name).with_extension("n");
        let path = path.to_str().unwrap();
        let (shown, ok) = nexo(&["check", path, "--expand"]);
        assert!(ok && shown.contains("impl"), "{name}: {shown}");
        let src = std::fs::read_to_string(path).unwrap();
        let hand = src.replace("@derive(JsonEncode, JsonDecode)", "").replace(", JsonEncode, JsonDecode", "").replace("@derive(JsonDecode)", "").replace("@derive(JsonEncode)", "");
        // El `impl` pegado ya dice cómo se llama cada campo y cuáles no van.
        let mut hand = hand.split("@json(").enumerate().map(|(i, x)| if i == 0 { x } else { x.split_once(')').unwrap().1 }).collect::<String>();
        hand += &shown;
        assert!(!hand.lines().any(|l| l.starts_with("@derive") && l.contains("Json")), "{name}");
        let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}_a_mano.n"));
        std::fs::write(&copy, hand).unwrap();
        assert_eq!(nexo(&["run", copy.to_str().unwrap()]), nexo(&["run", path]), "{name}");
    }
}

#[test]
fn json_output_names_type_and_place() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("derivado.n");
    std::fs::write(&dir, "use std.json;\n@derive(JsonDecode) struct S { x: () }\nfn Main() { }\n").unwrap();
    let (out, ok) = nexo(&["check", dir.to_str().unwrap(), "--expand", "--json"]);
    // Aunque no compile, se ve el código que falla.
    assert!(!ok && out.contains("\"code\":\"NX-E1501\"") && out.contains("\"line\":2,\"column\":9,\"derive\":\"JsonDecode\",\"type\":\"S\",\"code\":\"impl json.JsonDecode for S {"), "{out}");
}
