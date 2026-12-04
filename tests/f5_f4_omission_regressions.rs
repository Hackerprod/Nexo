use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const PROFILE: &str = "f0-0005-b-v1";
static NEXT: AtomicU64 = AtomicU64::new(0);

fn invoke(mode: &str, source: &str) -> (i32, String, String) {
    let dir = std::env::temp_dir().join(format!(
        "nexo-f5-f4-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("case.n"), source.as_bytes()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .current_dir(&dir)
        .args([mode, "case.n", "--profile", PROFILE, "--format", "json"])
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn rejected(diagnostics: &[String]) -> String {
    format!(
        "{{\"schema_version\":1,\"profile_id\":\"{PROFILE}\",\"outcome\":{{\"kind\":\"rejected\"}},\"stdout\":[],\"events\":[],\"observations\":[],\"observation_bytes\":0,\"reserved_observation_bytes\":0,\"diagnostics\":[{}]}}",
        diagnostics.join(",")
    )
}

fn type_error(
    start: usize,
    end: usize,
    expected: &str,
    found: &str,
    expected_span: Option<(usize, usize)>,
) -> String {
    type_error_with_related(start, end, expected, found, expected_span, None)
}

fn type_error_with_related(
    start: usize,
    end: usize,
    expected: &str,
    found: &str,
    expected_span: Option<(usize, usize)>,
    found_span: Option<(usize, usize)>,
) -> String {
    let (found_start, found_end) = found_span.unwrap_or((start, end));
    let found_related = format!(
        "{{\"role\":\"found_type\",\"span\":{{\"file\":\"case.n\",\"start\":{found_start},\"end\":{found_end}}}}}"
    );
    let related = match expected_span {
        Some((expected_start, expected_end)) => format!(
            "[{{\"role\":\"expected_type\",\"span\":{{\"file\":\"case.n\",\"start\":{expected_start},\"end\":{expected_end}}}}},{found_related}]"
        ),
        None => format!("[{found_related}]"),
    };
    format!(
        "{{\"schema_version\":1,\"diagnostic_namespace\":\"Nexo-proposed-v1\",\"profile_id\":\"{PROFILE}\",\"code\":\"NX-E0102\",\"subcause\":\"type_mismatch\",\"rule\":\"NX-E0102/type_mismatch\",\"explanation_id\":\"NX-E0102/type_mismatch\",\"severity\":\"error\",\"stage\":\"types\",\"message\":\"Invalid name, call or type in the proposed profile.\",\"operation\":\"types.check\",\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}},\"related_spans\":{related},\"cause_chain\":[],\"feature_id\":null,\"unexpected_token\":null,\"expected_tokens\":[],\"expected_tokens_kind\":null,\"parser_context\":null,\"recognized_prefix\":null,\"repair\":[],\"data\":{{\"expected_type\":\"{expected}\",\"found_type\":\"{found}\"}}}}"
    )
}

fn assert_pair(source: &str, expected: &str, label: &str) {
    for mode in ["check", "run"] {
        let (code, stdout, stderr) = invoke(mode, source);
        assert_eq!(code, 1, "{label}/{mode}: exit code; stderr={stderr}");
        assert!(
            stderr.is_empty(),
            "{label}/{mode}: unexpected stderr={stderr}"
        );
        assert_eq!(stdout.trim(), expected, "{label}/{mode}: full CLI JSON");
    }
}

#[test]
fn f4_s1_to_s11_q7_and_controls_match_adr_json_in_check_and_run() {
    // Expected spans and found types are derived from F0-0005 A2 §13.17
    // (first incompatible arithmetic operand) and F0-0002 §4.1.2 local
    // priorities (independent sibling defects; one domain diagnostic only).
    type ExpectedError = (
        usize,
        usize,
        &'static str,
        &'static str,
        Option<(usize, usize)>,
    );
    type Case = (&'static str, &'static str, &'static [ExpectedError]);
    let cases: [Case; 18] = [
        (
            "S1",
            "fn Main(){let t=true;let x=(t and t)/(1<t+1);}",
            &[(28, 35, "I64", "Bool", None), (40, 41, "I64", "Bool", None)],
        ),
        (
            "S2",
            "fn Main(){let t=true;let x=(t or t)/(1<t+1);}",
            &[(28, 34, "I64", "Bool", None), (39, 40, "I64", "Bool", None)],
        ),
        (
            "S3",
            "fn Main(){let t=true;let x=(t and t)+(1<t+1);}",
            &[(28, 35, "I64", "Bool", None), (40, 41, "I64", "Bool", None)],
        ),
        (
            "S4",
            "fn Main(){let t=true;let x=(t and t)-(1==t+1);}",
            &[(28, 35, "I64", "Bool", None), (41, 42, "I64", "Bool", None)],
        ),
        (
            "S5",
            "fn Main(){let t=true;let x=(t and t)*(1<(t+1));}",
            &[(28, 35, "I64", "Bool", None), (41, 42, "I64", "Bool", None)],
        ),
        (
            "S6",
            "fn Main(){let t=true;let x=(t and t)%(1<1+t);}",
            &[(28, 35, "I64", "Bool", None), (42, 43, "I64", "Bool", None)],
        ),
        (
            "S7",
            "fn Main(){let t=true;let x=(t and t)/(if t then t+1 else 2);}",
            &[(28, 35, "I64", "Bool", None), (48, 49, "I64", "Bool", None)],
        ),
        (
            "S8",
            "fn Main(){let t=true;let x=(t and t)/(1<(1<t+1));}",
            &[(28, 35, "I64", "Bool", None), (43, 44, "I64", "Bool", None)],
        ),
        (
            "S9",
            "fn Main(){let t=true;let x=(t and t)/(t and (1<t+1));}",
            &[(28, 35, "I64", "Bool", None), (47, 48, "I64", "Bool", None)],
        ),
        (
            "S10",
            "fn Main(){let t=true;let x=((t or t))/(1<t+1);}",
            &[(29, 35, "I64", "Bool", None), (41, 42, "I64", "Bool", None)],
        ),
        (
            "S11",
            "fn Main(){let t=true;let x=(t and t)/(1<t+1)+2;}",
            &[(28, 35, "I64", "Bool", None), (40, 41, "I64", "Bool", None)],
        ),
        (
            "Q7",
            "fn Main(){let t=true;let x:Bool=(t and t) / ((true == 1) + ((t and t) >= true));}",
            &[
                (33, 40, "I64", "Bool", None),
                (54, 55, "Bool", "I64", Some((46, 50))),
                (70, 72, "I64", "Bool", None),
            ],
        ),
        (
            "C1",
            "fn Main(){let t=true;let x=(not t)/(1<t+1);}",
            &[(28, 33, "I64", "Bool", None), (38, 39, "I64", "Bool", None)],
        ),
        (
            "C2",
            "fn Main(){let t=true;let x=(1<2)/(1<t+1);}",
            &[(28, 31, "I64", "Bool", None), (36, 37, "I64", "Bool", None)],
        ),
        (
            "C3",
            "fn Main(){let t=true;let x=(t and t)/(1<t);}",
            &[
                (28, 35, "I64", "Bool", None),
                (40, 41, "I64", "Bool", Some((38, 39))),
            ],
        ),
        (
            "C4",
            "fn Main(){let t=true;let x=(t and t)/(t+1);}",
            &[(28, 35, "I64", "Bool", None), (38, 39, "I64", "Bool", None)],
        ),
        (
            "C5",
            "fn Main(){let t=true;let x=(t and t)/(1<2);}",
            &[(28, 35, "I64", "Bool", None)],
        ),
        (
            "C6",
            "fn Main(){let t=true;let x=t/(1<t+1);}",
            &[(27, 28, "I64", "Bool", None), (32, 33, "I64", "Bool", None)],
        ),
    ];
    for (label, source, specs) in cases {
        let diagnostics = specs
            .iter()
            .enumerate()
            .map(|(index, (s, e, expected, found, related))| {
                if label == "Q7" && index == 2 {
                    type_error_with_related(*s, *e, expected, found, *related, Some((61, 68)))
                } else {
                    type_error(*s, *e, expected, found, *related)
                }
            })
            .collect::<Vec<_>>();
        assert_pair(source, &rejected(&diagnostics), label);
    }
}

#[test]
fn f4_all_arithmetic_operators_report_left_and_independent_right_errors() {
    // Matrix: + - * / % × (and/or left result) × (comparison, if value,
    // and/or child error). The right-hand defect is independent per §4.1.2.
    for left in ["t and t", "t or t"] {
        for (op_name, op) in [
            ("add", "+"),
            ("sub", "-"),
            ("mul", "*"),
            ("div", "/"),
            ("rem", "%"),
        ] {
            for (right_name, right) in [
                ("comparison", "1<t+1"),
                ("if_value", "if t then t+1 else 2"),
                ("logical_and_child", "t and (1<t+1)"),
                ("logical_or_child", "t or (1<t+1)"),
            ] {
                let source = format!("fn Main(){{let t=true;let x=({left}){op}({right});}}");
                let left_start = source.find(left).unwrap();
                let right_start = source.find(right).unwrap();
                let bad_right = match right_name {
                    "if_value" => right_start + right.rfind("t+1").unwrap(),
                    _ => right_start + right.rfind('t').unwrap(),
                };
                let diagnostics = [
                    type_error(left_start, left_start + left.len(), "I64", "Bool", None),
                    type_error(bad_right, bad_right + 1, "I64", "Bool", None),
                ];
                assert_pair(
                    &source,
                    &rejected(&diagnostics),
                    &format!("matrix/{left}/{op_name}/{right_name}"),
                );
            }
        }
    }
}
