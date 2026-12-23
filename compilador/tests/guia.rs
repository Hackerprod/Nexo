//! Los programas de GUIA.md se ejecutan y dan la salida que la guía enseña.
use std::process::Command;

#[test]
fn guide_programs_run() {
    let guide = include_str!("../GUIA.md").replace('\r', "");
    let place = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("guia");
    std::fs::create_dir_all(&place).unwrap();
    let mut count = 0;
    for block in guide.split("```nexo\n").skip(1) {
        let (program, rest) = block.split_once("```\n").unwrap();
        let source = place.join(format!("guia{count}.n"));
        std::fs::write(&source, program).unwrap();
        assert!(nexo::fmt::format(0, program).is_ok_and(|n| n.text == program), "sin la forma de `nexo fmt`:\n{program}");
        let expected = rest.strip_prefix("```salida\n").map(|out| out.split_once("```").unwrap().0);
        let order = if expected.is_some() { "run" } else { "check" };
        let out = Command::new(env!("CARGO_BIN_EXE_nexo")).arg(order).arg(&source).output().unwrap();
        let shown = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{program}\n{}", String::from_utf8_lossy(&out.stderr));
        if let Some(expected) = expected {
            assert_eq!(shown, expected, "{program}");
        }
        count += 1;
    }
    assert!(count >= 7);
}
