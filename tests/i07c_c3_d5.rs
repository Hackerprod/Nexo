//! D5: any branch whose value is an `if` (an `if` branch or a `match` arm)
//! consumes the published if view once; D5 is an observable no-op. These are
//! conservation controls from R6-final §7 and the frozen D21 table.

use std::{fs, process::Command};

type DiagnosticSite<'a> = (&'a str, u64, u64);

fn diagnostics(source: &str) -> Vec<(String, u64, u64)> {
    let path = std::env::temp_dir().join(format!("i07c-c3-d5-{}.n", std::process::id()));
    fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .args([
            "check",
            path.to_str().unwrap(),
            "--profile",
            "f0-0003-b-v1",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let json = String::from_utf8(output.stdout).unwrap();
    json.split("\"code\":\"")
        .skip(1)
        .map(|entry| {
            let (code, tail) = entry.split_once('"').unwrap();
            let (_, primary) = tail.split_once("\"primary_span\":{").unwrap();
            let (_, start) = primary.split_once("\"start\":").unwrap();
            let (start, end) = start.split_once(",\"end\":").unwrap();
            let (end, _) = end.split_once('}').unwrap();
            (
                code.to_owned(),
                start.parse().unwrap(),
                end.parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn match_arm_keeps_its_if_result_and_owners() {
    let cases: &[(&str, &[DiagnosticSite<'_>])] = &[
        (
            "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];var q=[];var s=[];let a0=match move o{Some(n)=>{value: (if p then ar else 1);},None=>{value: true;}};}",
            &[
                ("NX-E0103", 64, 66),
                ("NX-E0103", 73, 75),
                ("NX-E1303", 132, 133),
            ],
        ),
        (
            "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];let a0=match move o{Some(n)=>{value: (if p then (if p then (if p then q else q) else (if p then 2 else r[0])) else [q,r]);},None=>{value: [r];}};r=[true];}",
            &[
                ("NX-E1303", 208, 212),
                ("NX-E1303", 220, 225),
                ("NX-E1303", 243, 246),
            ],
        ),
        (
            "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];let a0=match move o{Some(n)=>{value: (if p then (if p then ar else 1) else [q,r]);},None=>{value: [ar];}};r=[true];}",
            &[
                ("NX-E1303", 172, 173),
                ("NX-E1303", 180, 185),
                ("NX-E1303", 203, 207),
            ],
        ),
        (
            "fn Main(){let o:Option<I64>=Some(1);let p=true;let ar=[1];let aar=[[1]];let r3=[[[1]]];var q=[];var r=[];let a0=match move o{Some(n)=>{value: (if p then (if p then r else (if p then r[0] else r)) else (if p then r else r3));},None=>{value: q;}};}",
            &[("NX-E0103", 93, 95), ("NX-E1303", 182, 186)],
        ),
    ];
    for &(source, expected) in cases {
        let actual = diagnostics(source);
        let expected: Vec<_> = expected
            .iter()
            .map(|&(code, start, end)| (code.to_owned(), start, end))
            .collect();
        assert_eq!(actual, expected, "{source}");
    }
}
