use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn invoke(verb: &str, source: &str, profile: &str) -> (i32, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "f0005-l06b-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("case.n"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .current_dir(&folder)
        .args([verb, "case.n", "--profile", profile, "--format", "json"])
        .output()
        .unwrap();
    fs::remove_dir_all(folder).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap().trim().to_owned(),
    )
}

fn diagnostic_at(output: &str, number: usize) -> &str {
    let marker = "{\"schema_version\":1,\"diagnostic_namespace\":";
    let start = output.match_indices(marker).nth(number).unwrap().0;
    let bytes = output.as_bytes();
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut end = None;
    for (index, byte) in bytes[start..].iter().copied().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(start + index + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end.expect("diagnostic JSON object closes");
    &output[start..end]
}

fn one_diagnostic(output: &str) -> &str {
    diagnostic_at(output, 0)
}

fn field<'a>(diagnostic: &'a str, name: &str) -> &'a str {
    field_occurrence(diagnostic, name, 0)
}

fn field_occurrence<'a>(diagnostic: &'a str, name: &str, occurrence: usize) -> &'a str {
    let marker = format!("\"{name}\":");
    let start = diagnostic.match_indices(&marker).nth(occurrence).unwrap().0 + marker.len();
    let value = &diagnostic[start..];
    if let Some(value) = value.strip_prefix('"') {
        &value[..value.find('"').unwrap()]
    } else {
        value.split([',', '}']).next().unwrap()
    }
}

fn assert_primary(diagnostic: &str, code: &str, subcause: Option<&str>, start: u64, end: u64) {
    assert_eq!(field(diagnostic, "code"), code, "{diagnostic}");
    assert_eq!(
        field(diagnostic, "subcause"),
        subcause.unwrap_or("null"),
        "{diagnostic}"
    );
    assert_eq!(
        field(diagnostic, "start"),
        start.to_string(),
        "{diagnostic}"
    );
    assert_eq!(field(diagnostic, "end"), end.to_string(), "{diagnostic}");
}

fn assert_f5_accept(verb: &str, status: i32, output: &str) {
    assert_eq!(status, 0, "{verb}: {output}");
    let kind = if verb == "check" { "checked" } else { "unit" };
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{{"kind":"{kind}"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[]}}"#
    );
    assert_eq!(output, expected);
}

fn assert_f5_index_fault(verb: &str, status: i32, output: &str, primary: u64) {
    if verb == "check" {
        assert_f5_accept(verb, status, output);
        return;
    }
    assert_eq!(status, 1, "{output}");
    let context = primary - 1;
    let end = primary + 3;
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{{"kind":"simulator_fault"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"F0-0002-sim","profile_id":"f0-0005-b-v1","code":"R0102","subcause":null,"rule":"R0102","explanation_id":null,"severity":"error","stage":"runtime","message":"Fallo del simulador.","operation":"value.index","primary_span":{{"file":"case.n","start":{primary},"end":{end}}},"related_spans":[{{"role":"context","span":{{"file":"case.n","start":{context},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{}}}}]}}"#
    );
    assert_eq!(output, expected);
}

fn assert_f5_print(verb: &str, status: i32, output: &str, count: usize) {
    if verb == "check" {
        assert_f5_accept(verb, status, output);
        return;
    }
    assert_eq!(status, 0, "{output}");
    let values = vec![r#""1""#; count].join(",");
    let observations = vec![r#"{"channel":"stdout","text":"1"}"#; count].join(",");
    let bytes = 2 * count;
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{{"kind":"unit"}},"stdout":[{values}],"events":[],"observations":[{observations}],"observation_bytes":{bytes},"reserved_observation_bytes":0,"diagnostics":[]}}"#
    );
    assert_eq!(output, expected);
}

#[test]
fn for_array_is_public_after_l06_and_l08() {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){for x in [1]{}}", "f0-0005-b-v1");
        assert_f5_accept(verb, status, &output);
    }
}

#[test]
fn j_profile_array_for_keeps_its_iterable_primary() {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){for x in [1]{}}", "f0-0003-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(diagnostic, "NX-E0006", None, 19, 22);
        assert_eq!(field(diagnostic, "stage"), "types");
        assert_eq!(field(diagnostic, "operation"), "types.check");
        assert_eq!(field(diagnostic, "feature_id"), "for_iteration");
        assert_eq!(field(diagnostic, "pending_scope"), "later_adr");
    }
}

#[test]
fn for_array_preserves_borrow_and_iterable_diagnostics() {
    let cases = [
        (
            "fn Main(){var a=[1];for x in a{a[0]=2;}}",
            "NX-E1105",
            Some("active_borrow_conflict"),
            31,
            32,
        ),
        (
            "fn Main(){for x in true{}}",
            "NX-E0102",
            Some("type_mismatch"),
            19,
            23,
        ),
    ];
    for (source, code, subcause, start, end) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(diagnostic, code, subcause, start, end);
            if code == "NX-E0102" {
                assert_eq!(field(diagnostic, "expected_type"), "domain:iterable");
                assert_eq!(field(diagnostic, "found_type"), "Bool");
            }
        }
    }
}

#[test]
fn empty_array_without_element_witness_keeps_nx_e0103() {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){for x in []{}}", "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(diagnostic, "NX-E0103", None, 19, 21);
        assert_eq!(field(diagnostic, "stage"), "types");
    }
}

#[test]
fn valid_for_array_positive_twins_are_public() {
    for source in [
        "fn Main(){for x in [true]{}}",
        "fn Main(){var a=[1];for x in [1]{a[0]=2;}}",
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_f5_accept(verb, status, &output);
        }
    }
}

#[test]
fn deferred_array_for_alias_shares_the_element_variable() {
    let array_for_cases = [
        ("fn Main(){let a=[];for x in a{let c=x+1;}}", None),
        ("fn Main(){for x in []{let c=x+1;}}", None),
        (
            "fn H(n: view I64){}fn Main(){let a=[];for x in a{H(x);if x==1{}let n=-x;}}",
            None,
        ),
        ("fn Main(){var a=[];for x in a{let c=x;}a[0]=7;}", Some(40)),
        (
            "fn Main(){let a=[];let before=a[0];for x in a{let c=x+1;}let after=a[0];}",
            Some(31),
        ),
        ("fn Main(){var a=[];for x in a{let c=-x;}}", None),
        ("fn Main(){var a=[];for x in a{let c=not x;}}", None),
        ("fn Main(){var a=[];for x in a{Print(x);}a[0]=1;}", Some(41)),
        (
            "fn Main(){var a=[];for x in [a]{let y=x;}a[0]=1;}",
            Some(42),
        ),
        (
            "fn Main(){var a=[];for x in a{let y=x[0]+1;}a[0]=[1];}",
            Some(45),
        ),
        (
            "fn Main(){var a=[];for x in a{for y in x{Print(y);}}a[0]=[1];}",
            Some(53),
        ),
    ];
    for (source, runtime_index) in array_for_cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if let Some(primary) = runtime_index {
                assert_f5_index_fault(verb, status, &output, primary);
            } else {
                assert_f5_accept(verb, status, &output);
            }
        }
    }

    let valid_check = [
        "fn Main(){let a=[];let c=a[0]+1;}",
        "fn Main(){let a=[];var n0=0;while n0<1{let x=a[0];let c=x+1;n0=n0+1;}}",
    ];
    for source in valid_check {
        let (status, output) = invoke("check", source, "f0-0005-b-v1");
        assert_eq!(status, 0, "check {source}: {output}");
        assert_eq!(field(&output, "diagnostics"), "[]", "check {source}");
    }

    let invalid = [
        (
            "fn Main(){for x in [1]{let c:Bool=x;}}",
            34,
            35,
            "Bool",
            "I64",
        ),
        (
            "fn Main(){for x in [true]{let c=-x;}}",
            33,
            34,
            "I64",
            "Bool",
        ),
        (
            "fn Main(){for x in [1]{let c=not x;}}",
            33,
            34,
            "Bool",
            "I64",
        ),
    ];
    for (source, start, end, expected, found) in invalid {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(diagnostic, "NX-E0102", Some("type_mismatch"), start, end);
            assert_eq!(field(diagnostic, "expected_type"), expected);
            assert_eq!(field(diagnostic, "found_type"), found);
        }
    }

    let public = [
        ("fn Main(){for x in [true]{let c:Bool=x;}}", None, 0),
        ("fn Main(){for x in [1]{}for y in [2]{}}", None, 0),
        (
            "fn Main(){var a=[];for z in [1]{}for x in a{Print(x);}let t=a[0]+1;}",
            Some(61),
            0,
        ),
        (
            "gen fn G()->I64{yield 1;}fn Main(){for o in G(){for x in [1]{}}}",
            None,
            0,
        ),
        ("fn Main(){let f=fn [](){for x in [1]{}};}", None, 0),
        (
            "gen fn G()->I64{for x in [1]{}yield 1;}fn Main(){}",
            None,
            0,
        ),
        (
            "fn Main(){match true{true=>{for x in [1]{}},false=>{}}}",
            None,
            0,
        ),
        (
            "fn Main(){let y=if true then {for x in [1]{}value:1;} else {value:2;};}",
            None,
            0,
        ),
        ("fn Main(){while true{for x in [1]{}break;}}", None, 0),
        ("fn Main(){for x in [1,2]{let c=-x;}}", None, 0),
        ("fn Main(){let a=[1];for x in move a{Print(x);}}", None, 1),
        (
            "fn Make()->Array<I64>{return [1];}fn Main(){for x in Make(){Print(x);}}",
            None,
            1,
        ),
        (
            "fn Main(){let a=[1];for x in JoinArrays(a,a){Print(x);}}",
            None,
            2,
        ),
        ("fn Main(){let a=[1];for x in (a){Print(x);}}", None, 1),
        (
            "fn Main(){let a=[[1]];for x in a{for y in x{Print(y);}}}",
            None,
            1,
        ),
        (
            "gen fn G()->I64{yield 1;}fn Main(){for x in G(){for y in [1]{Print(y);}}}",
            None,
            1,
        ),
    ];
    for (source, index_fault, print_count) in public {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if let Some(primary) = index_fault {
                assert_f5_index_fault(verb, status, &output, primary);
            } else if print_count > 0 {
                assert_f5_print(verb, status, &output, print_count);
            } else {
                assert_f5_accept(verb, status, &output);
            }
        }
    }
}

#[test]
fn for_array_body_keeps_suspend_safe_diagnostics_at_yield() {
    let source = "gen fn G()->I64{let a=[1];for x in a{var y=0;let f=fn [edit y](){y=1;};yield x;Drop(f);}}fn Main(){}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(diagnostic, "NX-E1204", None, 71, 76);
        assert_eq!(field(diagnostic, "stage"), "ownership");
        assert_eq!(field(diagnostic, "operation"), "ownership.check");
        assert_eq!(
            field_occurrence(diagnostic, "operation", 1),
            "property.suspend_safe"
        );
        assert_eq!(field_occurrence(diagnostic, "operation", 2), "borrow.inout");
        assert_eq!(field(diagnostic, "suspension_kind"), "yield");
        assert_eq!(field(diagnostic, "property_evidence"), "incompatible");
    }
}

#[test]
fn for_array_body_keeps_nx_e1104_when_a_closure_escapes_its_origin() {
    let source = "fn Main(){var a=[1];for x in a{let f=if true then{let y=1;value:fn [view y]()->I64{return y;};}else{return;};Drop(f);}}";
    let closure = "fn [view y]()->I64{return y;}";
    let start = source.find(closure).unwrap() as u64;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(
            diagnostic,
            "NX-E1104",
            None,
            start,
            start + closure.len() as u64,
        );
        assert_eq!(field(diagnostic, "stage"), "ownership");
        assert_eq!(field(diagnostic, "operation"), "ownership.check");
    }
}

#[test]
fn for_array_reader_blocks_all_structural_mutations() {
    let cases = [
        ("fn Main(){var a=[1];for x in a{Push(edit a,1);}}", "edit a"),
        (
            "fn Main(){var a=[1];for x in a{let p=Pop(edit a);}}",
            "edit a",
        ),
        ("fn Main(){var a=[1];for x in a{Drop(a);}}", "Drop(a"),
        ("fn Main(){var a=[1];for x in a{a=[2];}}", "a=[2]"),
    ];
    for (source, marker) in cases {
        let marker_start = source.find(marker).unwrap() as u64;
        let target = match marker {
            "edit a" => marker_start + "edit ".len() as u64,
            "Drop(a" => marker_start + "Drop(".len() as u64,
            "a=[2]" => marker_start,
            _ => unreachable!(),
        };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(
                diagnostic,
                "NX-E1105",
                Some("active_borrow_conflict"),
                target,
                target + 1,
            );
        }
    }
}

#[test]
fn for_array_preserves_immutable_and_consumed_iterable_diagnostics() {
    let cases = [
        (
            "fn Main(){let a=[1];for x in a{}a=[2];}",
            "a=[2]",
            "NX-E0105",
            None,
        ),
        (
            "fn Main(){let a=[1];Drop(a);for x in a{}}",
            "for x in a",
            "NX-E0202",
            Some("definitely_consumed"),
        ),
        (
            "fn Main(){let a=[1];let b=move a;for x in a{}}",
            "for x in a",
            "NX-E0202",
            Some("definitely_consumed"),
        ),
    ];
    for (source, marker, code, subcause) in cases {
        let start = source.find(marker).unwrap() as u64;
        let target = if code == "NX-E0105" {
            start
        } else {
            start + "for x in ".len() as u64
        };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(diagnostic, code, subcause, target, target + 1);
        }
    }
}

#[test]
fn moved_deferred_array_projection_reports_consumption_for_every_operator() {
    let uses = [
        ("-a[0]", "NX-E0202", Some("definitely_consumed"), 1),
        ("not a[0]", "NX-E0102", Some("type_mismatch"), 4),
        ("a[0]+1", "NX-E0202", Some("definitely_consumed"), 1),
        ("a[0]==1", "NX-E0202", Some("definitely_consumed"), 1),
    ];
    for (use_expr, code, subcause, width) in uses {
        for (path, prefix) in [
            ("binding", "let a=[];let b=move a;let c=b[0]+1;"),
            ("closure", "let a=[];let c=a[0]+1;let f=fn [move a](){};"),
            ("for", "var a=[];for x in move a{let y=x;let c=y+1;}"),
        ] {
            let source = format!("fn Main(){{{prefix}let t={use_expr};}}");
            let concrete = source.replacen("a=[]", "a=[1]", 1);
            for (is_concrete, source) in [(false, &source), (true, &concrete)] {
                let (code, subcause, width) = if path == "binding"
                    && !is_concrete
                    && matches!(use_expr, "-a[0]" | "not a[0]")
                {
                    ("NX-E0103", None, 4)
                } else {
                    (code, subcause, width)
                };
                let start = source.rfind("a[0]").unwrap() as u64;
                for verb in ["check", "run"] {
                    let (status, output) = invoke(verb, source, "f0-0005-b-v1");
                    assert_eq!(status, 1, "{verb} {source}: {output}");
                    let diagnostic = one_diagnostic(&output);
                    assert_primary(diagnostic, code, subcause, start, start + width);
                    assert_eq!(
                        output
                            .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                            .count(),
                        1,
                        "{verb} {source}: {output}"
                    );
                }
            }
        }
    }
    for element in ["[]", "[true]"] {
        let source =
            format!("fn Main(){{let a={element};let b=move a;let c=b[0]==true;let t=not a[0];}}");
        let start = source.rfind("a[0]").unwrap() as u64;
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let (code, subcause, width) = if element == "[]" {
                ("NX-E0103", None, 4)
            } else {
                ("NX-E0202", Some("definitely_consumed"), 1)
            };
            assert_primary(
                one_diagnostic(&output),
                code,
                subcause,
                start,
                start + width,
            );
        }
    }
}

#[test]
fn moved_array_for_capture_preserves_permission_and_consumption_diagnostics() {
    for element in ["[]", "[1]"] {
        for mode in ["view", "edit", "move"] {
            let source = format!(
                "fn Main(){{var a={element};for x in move a{{let f=fn [{mode} x](){{let c=x+1;}};Drop(f);}}let t=-a[0];}}"
            );
            let consumption = source.rfind("a[0]").unwrap() as u64;
            let capture = source.find(&format!("{mode} x")).unwrap() as u64 + mode.len() as u64 + 1;
            for verb in ["check", "run"] {
                let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                assert_eq!(status, 1, "{verb} {source}: {output}");
                let consumed_at = if mode == "view" { 0 } else { 1 };
                if mode != "view" {
                    assert_primary(
                        diagnostic_at(&output, 0),
                        "NX-E1105",
                        Some("permission_escalation"),
                        capture,
                        capture + 1,
                    );
                }
                assert_primary(
                    diagnostic_at(&output, consumed_at),
                    "NX-E0202",
                    Some("definitely_consumed"),
                    consumption,
                    consumption + 1,
                );
                assert_eq!(
                    output
                        .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                        .count(),
                    consumed_at + 1,
                    "{verb} {source}: {output}"
                );
            }
        }
    }
}

#[test]
fn deferred_non_iterable_cannot_add_alias_cascade() {
    let source = "fn Main(){var a=[];for x in a[0]{let u:Bool=x;}a[0]=7;}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(
            one_diagnostic(&output),
            "NX-E0102",
            Some("type_mismatch"),
            28,
            32,
        );
        assert_eq!(
            output
                .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                .count(),
            1,
            "{verb}: {output}"
        );
    }
}

#[test]
fn deferred_array_alias_reaches_l08_in_nested_positions() {
    let sources = [
        "fn Main(){let a=[];while true{for x in a{let c=x+1;}break;}}",
        "fn Main(){let a=[];match true{true=>{for x in a{let c=x+1;}},false=>{}}}",
        "fn Main(){let a=[];let y=if true then {for x in a{let c=x+1;}value:1;} else {value:2;};}",
        "gen fn G()->I64{let a=[];for x in a{let c=x+1;yield x;}yield 1;}fn Main(){}",
        "fn Main(){let a=[];for x in a{let c=x+1;break;}}",
        "fn Main(){let a=[];for x in a{let c=x+1;continue;}}",
        "fn Main(){let a=[];for x in a{let c=x+1;return;}}",
    ];
    for source in sources {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_f5_accept(verb, status, &output);
        }
    }
}

#[test]
fn array_of_arrays_keeps_element_readonly_and_checks_iterand_domains() {
    let cases = [
        (
            "fn Main(){var a=[[1]];for x in a{x[0]=2;}}",
            "x[0]=2;",
            "NX-E1105",
            Some("permission_escalation"),
            1,
        ),
        (
            "fn Main(){var a=[[1]];for x in a{let c=Pop(edit x);}}",
            "edit x",
            "NX-E1105",
            Some("permission_escalation"),
            1,
        ),
        (
            "fn Main(){var a=[[1]];for x in JoinArrays(a,a){x[0]=2;}}",
            "x[0]=2;",
            "NX-E1105",
            Some("permission_escalation"),
            1,
        ),
        (
            "fn Main(){var a=[[1]];for x in Pop(edit a){let y=x;}}",
            "Pop(edit a)",
            "NX-E0102",
            Some("type_mismatch"),
            11,
        ),
        (
            "fn Main(){var a=[[1]];for x in JoinArrays(a,a){let y=x;}}",
            "for x",
            "NX-E0006",
            None,
            3,
        ),
    ];
    for (source, marker, code, subcause, width) in cases {
        let start = source.find(marker).unwrap() as u64 + if marker == "edit x" { 5 } else { 0 };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if code == "NX-E0006" {
                assert_f5_accept(verb, status, &output);
            } else {
                assert_eq!(status, 1, "{verb} {source}: {output}");
                assert_primary(
                    one_diagnostic(&output),
                    code,
                    subcause,
                    start,
                    start + width,
                );
            }
        }
    }
}

#[test]
fn for_edit_keeps_its_existing_parse_diagnostic() {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){for edit x in [1]{}}", "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(diagnostic, "NX-E0006", None, 14, 18);
        assert_eq!(field(diagnostic, "stage"), "parse");
        assert_eq!(field(diagnostic, "operation"), "syntax.parse");
        assert_eq!(field(diagnostic, "feature_id"), "for_iteration");
        assert_eq!(field(diagnostic, "pending_scope"), "later_adr");
    }
}

#[test]
fn generator_for_remains_identical_between_j_and_f5() {
    let source = "gen fn G()->I64{yield 7;}fn Main(){for x in G(){Print(x);}}";
    for verb in ["check", "run"] {
        let (_, j) = invoke(verb, source, "f0-0003-b-v1");
        let (_, f5) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(
            j.replace("f0-0003-b-v1", "profile"),
            f5.replace("f0-0005-b-v1", "profile"),
            "{verb}"
        );
    }
}

#[test]
fn captured_deferred_array_element_keeps_its_solver_identity() {
    let cases = [
        (
            "fn Main(){var a=[];for x in a{let f=fn [view x](){let c=x+1;};Drop(f);}}",
            "NX-E0006",
            None,
        ),
        (
            "fn Main(){let a=[];for x in a{let f=fn [view x](){let c=x+1;};Drop(f);}}",
            "NX-E0006",
            None,
        ),
        (
            "fn Main(){var a=[];for x in a{let f=fn [edit x](){let c=x+1;};Drop(f);}}",
            "NX-E1105",
            Some("permission_escalation"),
        ),
        (
            "fn Main(){var a=[];for x in a{let f=fn [move x](){let c=x+1;};Drop(f);}}",
            "NX-E1105",
            Some("permission_escalation"),
        ),
    ];
    for (source, code, subcause) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if code == "NX-E0006" {
                assert_f5_accept(verb, status, &output);
            } else {
                assert_eq!(status, 1, "{verb} {source}: {output}");
                let diagnostic = one_diagnostic(&output);
                let capture = source.find(" x]()").unwrap() as u64 + 1;
                assert_primary(diagnostic, code, subcause, capture, capture + 1);
                assert_eq!(field(diagnostic, "stage"), "ownership");
            }
        }
    }
    let twin = "fn Main(){var a=[];let x=a[0];let f=fn [view x](){let c=x+1;};Drop(f);}";
    let (status, output) = invoke("check", twin, "f0-0005-b-v1");
    assert_eq!(status, 0, "check: {output}");
    assert_eq!(output.matches("\"diagnostic_namespace\":").count(), 0);
}

#[test]
fn closure_call_array_iterand_is_public() {
    let cases = [
        "fn Main(){let f=fn ()->Array<I64>{return [1];};for x in f(){}}",
        "fn Main(){let f=fn ()->Array<I64>{return [1];};for x in (f()){} }",
        "fn Main(){let f=fn ()->Array<I64>{return [1];};while true{for x in f(){}break;}}",
        "fn Main(){let f=fn ()->Array<I64>{return [1];};let g=fn [view f](){for x in f(){}};Drop(g);}",
        "fn Main(){let f2=fn (a:view Array<I64>)->Array<I64>{return a;};for x in f2([2]){}}",
        "fn Mk()->Array<I64>{return [1];}fn Main(){let f5=fn (a:view Array<I64>)->Array<I64>{return a;};for x in f5(Mk()){} }",
    ];
    for source in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_f5_accept(verb, status, &output);
        }
    }
    let twin = "fn Main(){let f=fn ()->Array<I64>{return [1];};let a=f();for x in a{}}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, twin, "f0-0005-b-v1");
        assert_f5_accept(verb, status, &output);
    }
}

#[test]
fn unary_consumers_reject_non_scalar_deferred_array_elements() {
    for (operator, expected_start) in [("-", 39), ("not ", 42)] {
        let source = format!("fn Main(){{var a=[[]];for x in a{{let c={operator}x;}}}}");
        let twin = format!("fn Main(){{var a=[[]];let x=a[0];let c={operator}x;}}");
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb}: {output}");
            assert_eq!(
                output.matches("\"diagnostic_namespace\":").count(),
                2,
                "{output}"
            );
            assert_primary(diagnostic_at(&output, 0), "NX-E0103", None, 17, 19);
            assert_primary(
                diagnostic_at(&output, 1),
                "NX-E0103",
                None,
                expected_start,
                expected_start + 1,
            );
            let (twin_status, twin_output) = invoke(verb, &twin, "f0-0005-b-v1");
            assert_eq!(twin_status, 1, "{verb}: {twin_output}");
            assert_eq!(twin_output.matches("\"diagnostic_namespace\":").count(), 2);
            assert_primary(diagnostic_at(&twin_output, 0), "NX-E0103", None, 17, 19);
            let twin_x = twin.rfind('x').unwrap() as u64;
            assert_primary(
                diagnostic_at(&twin_output, 1),
                "NX-E0103",
                None,
                twin_x,
                twin_x + 1,
            );
        }
    }
}

#[test]
fn deferred_iterand_concretized_as_scalar_is_rejected_before_lowering() {
    let source = "fn Main(){var a=[];let x=a[0];for y in x{}let t=not a[0];}";
    let iterable = source.find("for y in x").unwrap() as u64 + "for y in ".len() as u64;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        let diagnostic = one_diagnostic(&output);
        assert_primary(
            diagnostic,
            "NX-E0102",
            Some("type_mismatch"),
            iterable,
            iterable + 1,
        );
        assert_eq!(field(diagnostic, "expected_type"), "domain:iterable");
        assert_eq!(field(diagnostic, "found_type"), "Bool");
    }
    let twin = "fn Main(){var a=[];let x=a[0];let t=not x;}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, twin, "f0-0005-b-v1");
        assert_f5_index_fault(verb, status, &output, 26);
    }
    let array_twin = "fn Main(){var a=[];let x=a[0];for y in x{let z=y+1;}a[0]=[1];}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, array_twin, "f0-0005-b-v1");
        assert_f5_index_fault(verb, status, &output, 26);
    }
}

#[test]
fn deferred_iterand_obligation_survives_nested_for_and_late_assignment() {
    let cases = [
        (
            "fn Main(){var a=[];let x=a[0];for y in x{let c=-y;}let t=not a[0];}",
            "for y in x",
            "Bool",
        ),
        (
            "fn Main(){var a=[];for x in a[0]{}let t=-a[0];}",
            "for x in a[0]",
            "I64",
        ),
        (
            "fn Main(){var a=[];for x in a[0]{}a[0]=true;}",
            "for x in a[0]",
            "Bool",
        ),
        (
            "fn Main(){var a=[];for x in a{for y in x{let c=-y;}}let t=not a[0];}",
            "for y in x",
            "Bool",
        ),
        (
            "fn Main(){var b=[];let x=b[0];for y in x{}b[0]=1;}",
            "for y in x",
            "I64",
        ),
        (
            "fn Main(){var a=[1];for x in a{}var b=[];let x=b[0];for y in x{}b[0]=1;}",
            "for y in x",
            "I64",
        ),
        (
            "fn Main(){var a=[];let x=a[0];match true{true=>{for y in x{}},false=>{}}a[0]=1;}",
            "for y in x",
            "I64",
        ),
        (
            "fn Main(){var a=[];let x=a[0];let z=if true then {for y in x{}value:1;} else {value:2;};a[0]=1;}",
            "for y in x",
            "I64",
        ),
        (
            "fn Main(){var a=[];let x=a[0];while true{for y in x{}break;}a[0]=1;}",
            "for y in x",
            "I64",
        ),
    ];
    for (source, marker, found) in cases {
        let item = marker.split_once(" in ").unwrap().1;
        let start = source.find(marker).unwrap() as u64 + marker.len() as u64 - item.len() as u64;
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(
                diagnostic,
                "NX-E0102",
                Some("type_mismatch"),
                start,
                start + item.len() as u64,
            );
            assert_eq!(field(diagnostic, "expected_type"), "domain:iterable");
            assert_eq!(field(diagnostic, "found_type"), found);
        }
    }
}

#[test]
fn captured_alias_consumers_keep_exact_deferred_diagnostics() {
    let bodies = [
        "let c=x+1;",
        "H(x);",
        "Bb(x);",
        "let c=x==1;",
        "let c=-x;",
        "let c=not x;",
        "let c=x+x;",
        "let c=x<2;",
        "let c=1+x;",
        "let c=x[0]+1;",
        "for y in x{}",
    ];
    for container in ["var a=[];", "let a=[];", "var a=[[]];"] {
        for body in bodies {
            let source = format!(
                "fn H(i:view I64){{}}fn Bb(i:view Bool){{}}fn Main(){{{container}for x in a{{let f=fn [view x](){{{body}}};Drop(f);}}}}"
            );
            let empty = source.find("[]").unwrap() as u64;
            let x = source.rfind('x').unwrap() as u64;
            let nested = container == "var a=[[]];";
            let barrier = if nested {
                body == "let c=x[0]+1;"
            } else {
                body != "let c=x[0]+1;" && body != "for y in x{}"
            };
            let unary = nested && (body == "let c=-x;" || body == "let c=not x;");
            for verb in ["check", "run"] {
                let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                if barrier {
                    assert_f5_accept(verb, status, &output);
                } else {
                    assert_eq!(status, 1, "{verb} {source}: {output}");
                    assert_eq!(
                        output.matches("\"diagnostic_namespace\":").count(),
                        if unary { 2 } else { 1 },
                        "{source}: {output}"
                    );
                    assert_primary(
                        diagnostic_at(&output, 0),
                        "NX-E0103",
                        None,
                        empty,
                        empty + 2,
                    );
                    if unary {
                        assert_primary(diagnostic_at(&output, 1), "NX-E0103", None, x, x + 1);
                    }
                }
            }
        }
    }
}

#[test]
fn captured_alias_after_prior_element_write_keeps_exact_type() {
    let cases = [
        (
            "fn Main(){var a=[];a[0]=1;for x in a{let f=fn [view x](){let c=x+1;};Drop(f);}}",
            "NX-E0006",
            None,
            "for x in a",
        ),
        (
            "fn Main(){var a=[];a[0]=true;for x in a{let f=fn [view x](){let c=x+1;};Drop(f);}}",
            "NX-E0102",
            Some("type_mismatch"),
            "x+1",
        ),
        (
            "fn Main(){var a=[];a[0]=[1];for x in a{let f=fn [view x](){for y in x{}};Drop(f);}}",
            "NX-E0006",
            None,
            "for x in a",
        ),
    ];
    for (source, code, subcause, marker) in cases {
        let start = source.find(marker).unwrap() as u64;
        let end = start + if code == "NX-E0006" { 3 } else { 1 };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if code == "NX-E0006" {
                assert_f5_index_fault(verb, status, &output, 20);
            } else {
                assert_eq!(status, 1, "{verb}: {output}");
                assert_primary(one_diagnostic(&output), code, subcause, start, end);
            }
        }
    }
}

#[test]
fn moved_empty_array_without_for_keeps_constructor_rejection() {
    let cases = [
        ("fn Main(){let a=[];let b=move a;let t=b[0]+1;}", 16),
        ("fn Main(){let a=[];let b=move a;let t=b[0];let u=t+1;}", 16),
        ("fn Main(){let a=[];let b=move a;let t=(b[0]+1)*2;}", 16),
        ("fn Main(){let a=[];let b=move a;let t=-b[0];}", 16),
        ("fn Main(){let a=[];let b=move a;let t=not b[0];}", 16),
        (
            "fn H(x:view I64){}fn Main(){let a=[];let b=move a;H(b[0]);}",
            34,
        ),
        ("fn Main(){let a=[];let b=move a;if b[0]==1{}}", 16),
        ("fn Main(){let a=[];let b=move a;while b[0]==1{break;}}", 16),
        (
            "fn Main(){let a=[];let b=move a;let f=fn [view b](){let t=b[0]+1;};Drop(f);}",
            16,
        ),
    ];
    for (source, start) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            let diagnostic = one_diagnostic(&output);
            assert_primary(diagnostic, "NX-E0103", None, start, start + 2);
            assert_eq!(field(diagnostic, "stage"), "types");
            assert_eq!(field(diagnostic, "operation"), "types.infer");
        }
    }
}

#[test]
fn moved_empty_array_chain_repros_keep_main_inference_primary() {
    let cases = [
        (
            "fn Main(){let a=[];let b=move a;let c=move b;let t=-a[0];}",
            52,
            56,
        ),
        (
            "fn Main(){let a=[];let b=move a;for x in b{}let t=not a[0];}",
            54,
            58,
        ),
        (
            "fn Main(){let a=[];let b=move a;let c=move b;for x in a{let y=x+1;}}",
            16,
            18,
        ),
    ];
    for (source, start, end) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_primary(one_diagnostic(&output), "NX-E0103", None, start, end);
            assert_eq!(
                output
                    .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                    .count(),
                1,
                "{verb} {source}: {output}"
            );
        }
    }
}

#[test]
fn moved_empty_array_chains_reject_every_consumer_before_lowering() {
    let consumers = [
        ("neg", "let t=-a[0];"),
        ("not", "let t=not a[0];"),
        ("binary", "let t=a[0]+1;"),
        ("index", "let t=a[0];"),
        ("argument", "H(a[0]);"),
        ("closure", "let f=fn [view a](){let y=a[0]+1;};Drop(f);"),
        ("for_source", "for x in a{let y=x+1;}"),
        ("last_index", "let t={last}[0]+1;"),
        ("for_last", "for x in {last}{let y=x+1;}"),
    ];
    for length in 1..=4 {
        let names = (1..=length).map(|n| format!("b{n}")).collect::<Vec<_>>();
        let last = names.last().unwrap();
        let mut moves = String::new();
        let mut prior = "a";
        for name in &names {
            moves.push_str(&format!("let {name}=move {prior};"));
            prior = name;
        }
        for interposed_for in [false, true] {
            for (kind, consumer) in consumers {
                let header = if kind == "argument" {
                    "fn H(x:view I64){}"
                } else {
                    ""
                };
                let interposed = if interposed_for {
                    format!("for q in {last}{{}}")
                } else {
                    String::new()
                };
                let consumer = consumer.replace("{last}", last);
                let source = format!("{header}fn Main(){{let a=[];{moves}{interposed}{consumer}}}");
                let constructor = source.find("[]").unwrap() as u64;
                let use_of_source = source.rfind("a[0]").map(|site| site as u64);
                let unresolved_move = source.find("move b1").map(|site| site as u64);
                let iterable = source.find("for q in ").map(|site| site as u64 + 9);
                let (code, subcause, start, end) = match kind {
                    "neg" | "not" if length == 1 && !interposed_for => {
                        let start = use_of_source.unwrap();
                        ("NX-E0202", Some("definitely_consumed"), start, start + 1)
                    }
                    "neg" | "not" => {
                        let start = use_of_source.unwrap();
                        ("NX-E0103", None, start, start + 4)
                    }
                    "binary" | "argument" | "closure" if length == 1 && !interposed_for => {
                        let (start, end) = if kind == "closure" {
                            let start = source.find("view a").unwrap() as u64;
                            (start, start + 6)
                        } else {
                            let start = use_of_source.unwrap();
                            (start, start + 1)
                        };
                        ("NX-E0202", Some("definitely_consumed"), start, end)
                    }
                    "binary" | "argument" | "closure" if length == 1 => {
                        let start = iterable.unwrap();
                        ("NX-E0103", None, start, start + last.len() as u64)
                    }
                    "binary" | "argument" | "closure" => {
                        let start = unresolved_move.unwrap();
                        ("NX-E0103", None, start, start + "move b1".len() as u64)
                    }
                    _ => ("NX-E0103", None, constructor, constructor + 2),
                };
                for verb in ["check", "run"] {
                    let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                    assert_eq!(status, 1, "{verb} {source}: {output}");
                    assert_primary(one_diagnostic(&output), code, subcause, start, end);
                    assert_eq!(
                        output
                            .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                            .count(),
                        1,
                        "{verb} {source}: {output}"
                    );
                }
            }
        }
        let positive = format!("fn Main(){{let a=[1];{moves}let t={last}[0]+1;}}");
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, &positive, "f0-0005-b-v1");
            assert_eq!(status, 0, "{verb} {positive}: {output}");
        }
        let positive_for = format!("fn Main(){{let a=[1];{moves}for x in {last}{{let y=x+1;}}}}");
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, &positive_for, "f0-0005-b-v1");
            assert_f5_accept(verb, status, &output);
        }
    }
}

#[test]
fn interleaved_move_projection_then_consumed_origin_reports_inference_before_lowering() {
    let source = "fn Main(){let a=[];let m1=move a;let z=m1[0];let t=-a[0];}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 52, 56);
    }
    let concrete = "fn Main(){let a=[1];let m1=move a;let z=m1[0];let t=z+1;}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, concrete, "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb}: {output}");
    }
}

#[test]
fn consumed_use_precedes_later_deferred_move_in_match_value() {
    let source = "fn Main(){let k=match 1{1=>{var a=[];let b=move a;if a[0]==1{}let c=move b;value:1;},_=>{value:2;}};}";
    let concrete = source.replacen("a=[]", "a=[1]", 1);
    for verb in ["check", "run"] {
        for (program, start) in [(source, 53), (concrete.as_str(), 54)] {
            let (status, output) = invoke(verb, program, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {program}: {output}");
            assert_primary(
                one_diagnostic(&output),
                "NX-E0202",
                Some("definitely_consumed"),
                start,
                start + 1,
            );
            assert_eq!(
                output
                    .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                    .count(),
                1
            );
        }
    }
}

#[test]
fn first_terminal_projection_is_primary_in_source_order() {
    let source = "fn Main(){let a=[];let b=move a;let x=a[0]+1;let y=b[0][0];let z=b[1][0];}";
    let concrete = "fn Main(){let a=[[1]];let b=move a;let x=b[0][0]+1;let y=b[0][0];}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 51, 58);
        assert_eq!(
            output
                .matches("\"schema_version\":1,\"diagnostic_namespace\"")
                .count(),
            1
        );

        let (status, output) = invoke(verb, concrete, "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb}: {output}");

        let later_move =
            "fn Main(){let a=[];let b=move a;let x=a[0]+1;let y=b[0][0];let c=move b;}";
        let (status, output) = invoke(verb, later_move, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 51, 58);
    }
}

#[test]
fn later_alias_move_preserves_prior_consumed_use_across_consumers() {
    let uses = [
        (
            "binary",
            "let x=a[0]+1;",
            "NX-E0202",
            Some("definitely_consumed"),
            "a[0]",
            1,
        ),
        (
            "comparison",
            "if a[0]==1{}",
            "NX-E0202",
            Some("definitely_consumed"),
            "a[0]",
            1,
        ),
        (
            "unary",
            "let x=-a[0];",
            "NX-E0202",
            Some("definitely_consumed"),
            "a[0]",
            1,
        ),
        (
            "closure",
            "let f=fn [view a](){let x=a[0]+1;};Drop(f);",
            "NX-E0202",
            Some("definitely_consumed"),
            "view a",
            6,
        ),
        ("index", "let x=a[0];", "NX-E0103", None, "[]", 2),
        ("for", "for x in a{}", "NX-E0103", None, "[]", 2),
    ];
    for binding in ["let", "var"] {
        for (name, use_site, code, subcause, token, width) in uses {
            let source = format!(
                "fn Main(){{let k=match 1{{1=>{{{binding} a=[];let b=move a;{use_site}let c=move b;value:1;}},_=>{{value:2;}}}};}}"
            );
            let start = source.find(token).unwrap() as u64;
            for verb in ["check", "run"] {
                let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                assert_eq!(status, 1, "{name} {binding} {verb}: {output}");
                assert_primary(
                    one_diagnostic(&output),
                    code,
                    subcause,
                    start,
                    start + width,
                );
            }
        }
    }
}

#[test]
fn terminal_projection_primary_ignores_hash_map_order_in_nested_scopes() {
    for (context, head, tail) in [
        ("top", "", ""),
        ("if", "if true{", "}"),
        ("while", "while true{", "break;}"),
        ("match", "match 1{1=>{", "},_=>{}}"),
        ("closure", "let f=fn [](){", "};Drop(f);"),
    ] {
        for binding in ["let", "var"] {
            let body =
                format!("{binding} a=[];let b=move a;let x=a[0]+1;let y=b[0][0];let z=b[1][0];");
            let source = format!("fn Main(){{{head}{body}{tail}}}");
            let start = source.find("b[0][0]").unwrap() as u64;
            for verb in ["check", "run"] {
                let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                assert_eq!(status, 1, "{context} {binding} {verb}: {output}");
                assert_primary(one_diagnostic(&output), "NX-E0103", None, start, start + 7);
            }
        }
    }
}

#[test]
fn interleaved_alias_consumers_preserve_main_diagnostic_primaries() {
    let cases = [
        (
            "fn Main(){let a=[];let b1=move a;let v=b1[0]+1;let t=-a[0];}",
            "NX-E0103",
            None,
            54,
            58,
        ),
        (
            "fn Main(){if true{var a=[];let b1=move a;let v=b1[0];let t=-a[0];}}",
            "NX-E0103",
            None,
            60,
            64,
        ),
        (
            "fn Main(){while true{let a=[];let b1=move a;let v=b1[0];let t=-a[0];break;}}",
            "NX-E0103",
            None,
            63,
            67,
        ),
        (
            "fn Main(){match 1{1=>{var a=[];let b1=move a;let v=b1[0];let t=-a[0];},_=>{}}}",
            "NX-E0103",
            None,
            64,
            68,
        ),
        (
            "gen fn G()->I64{let a=[];let b1=move a;let v=b1[0];let t=-a[0];yield 1;}fn Main(){}",
            "NX-E0103",
            None,
            58,
            62,
        ),
        (
            "fn Main(){let f=fn [](){var a=[];let b1=move a;let v=b1[0];let t=-a[0];};Drop(f);}",
            "NX-E0103",
            None,
            66,
            70,
        ),
        (
            "fn Main(){let a=[];let b1=move a;let v=b1[0];let b2=move b1;let t=-a[0];}",
            "NX-E0103",
            None,
            67,
            71,
        ),
        (
            "fn Main(){let a=[];let b1=move a;let b2=move b1;let v=b2[0];let b3=move b2;let t=-a[0];}",
            "NX-E0103",
            None,
            82,
            86,
        ),
        (
            "fn Main(){let a=[];let b1=move a;let b2=move b1;let b3=move b2;let v=b3[0];let b4=move b3;let t=-a[0];}",
            "NX-E0103",
            None,
            97,
            101,
        ),
        (
            "fn Main(){let a=[Some(1)];let b1=move a;let v=b1[0];let t=-a[0];}",
            "NX-E0102",
            Some("type_mismatch"),
            59,
            63,
        ),
        (
            "fn Main(){let a=[1];let b1=move a;let v=b1[0]+1;let t=-a[0];}",
            "NX-E0202",
            Some("definitely_consumed"),
            55,
            56,
        ),
    ];
    for (source, code, subcause, start, end) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_primary(one_diagnostic(&output), code, subcause, start, end);
            assert_eq!(
                output.matches("\"diagnostic_namespace\"").count(),
                1,
                "{verb} {source}: {output}"
            );
        }
    }
    let nested = "fn Main(){let a=[[]];let b1=move a;let v=b1[0];let t=-a[0];}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, nested, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(diagnostic_at(&output, 0), "NX-E0103", None, 17, 19);
        assert_primary(diagnostic_at(&output, 1), "NX-E0103", None, 54, 58);
        assert_eq!(
            output.matches("\"diagnostic_namespace\"").count(),
            2,
            "{verb}: {output}"
        );
    }
    let positive = "fn Main(){let a=[1];let b1=move a;let v=b1[0]+1;let t=v+1;}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, positive, "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb}: {output}");
    }
}

#[test]
fn unresolved_interleaved_projection_is_diagnosed_at_function_close() {
    let no_for = "fn Main(){let a=[];let b1=move a;let b2=move b1;let v1=a[0]+1;let v2=b2[0];let v3=b1[0]+1;let t=-b1[0];}";
    let with_for = "fn Main(){let a=[];let b1=move a;let b2=move b1;let v1=b2[0];let v2=a[0]+1;for q3 in a{}let t=b1[0]+1;}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, no_for, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 97, 102);
        let (status, output) = invoke(verb, with_for, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 55, 60);
    }
}

#[test]
fn unresolved_iterables_choose_the_first_source_primary_in_check_and_run() {
    let source = "fn Main(){let a=[];let b1=move a;let b2=move b1;for q1 in b2{}let v2=a[0]+1;for q3 in b2{}let t=b1[0]+1;}";
    for _ in 0..8 {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb}: {output}");
            assert_primary(one_diagnostic(&output), "NX-E0103", None, 58, 60);
            assert_eq!(
                output.matches("\"diagnostic_namespace\"").count(),
                1,
                "{verb}: {output}"
            );
        }
    }
}

#[test]
fn interior_deferred_projections_need_no_separate_witness() {
    let source = include_str!("fixtures/i07c/inferred_array_root_late_constraint.n");
    for profile in ["f0-0002-b-v2", "f0-0005-b-v1"] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, profile);
            assert_eq!(status, 0, "{profile} {verb}: {output}");
        }
    }
    for source in [
        "fn Main(){let a=[[]];let t=a[0][0]+1;}",
        "fn Main(){let a=[[]];let t=a[0][0];let u=t+1;}",
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            if verb == "check" {
                assert_eq!(status, 0, "{verb} {source}: {output}");
            } else {
                assert_eq!(status, 1, "{verb} {source}: {output}");
                assert_primary(one_diagnostic(&output), "R0102", None, 31, 34);
            }
        }
    }
}

#[test]
fn pending_projection_without_array_base_remains_hypothetical() {
    let source = "fn Main(){var d=(if true then{return;}else{return;});let ar=[1];let x=d[ar];}";
    for profile in ["f0-0002-b-v2", "f0-0005-b-v1"] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, profile);
            assert_eq!(status, 0, "{profile} {verb}: {output}");
        }
    }
}

#[test]
fn pending_projection_of_known_array_element_closes_before_lowering() {
    let source = "fn Main(){let a=[];let b1=move a;let v1=a[0];let v2=a[0]+1;for q3 in a{}for q4 in a{}let t=b1[0][0];}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_primary(one_diagnostic(&output), "NX-E0103", None, 91, 99);
    }
}
