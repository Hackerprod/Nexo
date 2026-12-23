//! Los ejemplos de GUIA.md se ejecutan con `nexo test --doc`, dan la salida que la guía enseña y
//! tienen la forma de `nexo fmt`.
use std::process::Command;

#[test]
fn guide_programs_run() {
    let guide = include_str!("../GUIA.md").replace('\r', "");
    let examples = nexo::doc::examples(&guide, false);
    assert!(examples.len() >= 15);
    for e in &examples {
        let program = e.source.trim_start_matches('\n');
        assert!(nexo::fmt::format(0, program).is_ok_and(|n| n.text == program), "sin la forma de `nexo fmt`:\n{program}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_nexo")).current_dir(env!("CARGO_MANIFEST_DIR")).args(["test", "--doc", "GUIA.md"]).output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}
