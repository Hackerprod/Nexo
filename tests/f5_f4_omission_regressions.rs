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

fn unresolved_array(start: usize, end: usize) -> String {
    format!(
        "{{\"schema_version\":1,\"diagnostic_namespace\":\"Nexo-proposed-v1\",\"profile_id\":\"{PROFILE}\",\"code\":\"NX-E0103\",\"subcause\":null,\"rule\":\"NX-E0103\",\"explanation_id\":\"NX-E0103\",\"severity\":\"error\",\"stage\":\"types\",\"message\":\"Invalid name, call or type in the proposed profile.\",\"operation\":\"types.infer\",\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}},\"related_spans\":[],\"cause_chain\":[],\"feature_id\":null,\"unexpected_token\":null,\"expected_tokens\":[],\"expected_tokens_kind\":null,\"parser_context\":null,\"recognized_prefix\":null,\"repair\":[],\"data\":{{}}}}"
    )
}

fn type_implementation_limit(start: usize, end: usize) -> String {
    format!(
        "{{\"schema_version\":1,\"diagnostic_namespace\":\"Nexo-proposed-v1\",\"profile_id\":\"{PROFILE}\",\"code\":\"NX-E0006\",\"subcause\":null,\"rule\":\"NX-E0006\",\"explanation_id\":\"NX-E0006\",\"severity\":\"error\",\"stage\":\"types\",\"message\":\"Capacidad pendiente de implementación en L07.\",\"operation\":\"types.check\",\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}},\"related_spans\":[],\"cause_chain\":[],\"feature_id\":\"implementation_limit\",\"unexpected_token\":null,\"expected_tokens\":[],\"expected_tokens_kind\":null,\"parser_context\":null,\"recognized_prefix\":null,\"repair\":[],\"data\":{{\"pending_scope\":\"L07\"}}}}"
    )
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

#[test]
fn f4_indexed_assignment_roles_preserve_place_rhs_and_independent_errors() {
    let arithmetic = ["+", "-", "*", "/", "%"];
    let right_errors = [
        "1<t+1",
        "if t then t+1 else 2",
        "t and (1<t+1)",
        "t or (1<t+1)",
    ];
    let roles = [
        ("simple", "var z=[1];", "z[{selector}]", "=", "[1]"),
        ("compound", "var z=[1];", "z[{selector}]", "+=", "[1]"),
        (
            "nested_simple",
            "var a=[0];var z=[1];",
            "z[a[{selector}]]",
            "=",
            "[1]",
        ),
        (
            "nested_compound",
            "var a=[0];var z=[1];",
            "z[a[{selector}]]",
            "+=",
            "[1]",
        ),
        (
            "two_dimensional_outer",
            "var z=[[1]];",
            "z[0][{selector}]",
            "=",
            "[[1]]",
        ),
        (
            "two_dimensional_first",
            "var z=[[1]];",
            "z[{selector}][0]",
            "=",
            "[[1]]",
        ),
    ];

    for logical in ["t and t", "t or t"] {
        for op in arithmetic {
            for right in right_errors {
                for (role, declarations, place, assignment_op, expected_origin) in roles {
                    for rhs in ["1", "true", "1+2", "1+true"] {
                        let selector = format!("({logical}){op}({right})");
                        let place = place.replace("{selector}", &selector);
                        let source = format!(
                            "fn Main(){{let t=true;{declarations}{place}{assignment_op}{rhs};}}"
                        );
                        let left_start = source.find(logical).unwrap();
                        let right_start = source.find(right).unwrap();
                        let right_bad = right_start + right.rfind("t+1").unwrap();
                        let expected_start = source.find(expected_origin).unwrap();
                        let expected_span = (assignment_op == "=")
                            .then_some((expected_start, expected_start + expected_origin.len()));
                        let mut diagnostics = vec![
                            type_error(left_start, left_start + logical.len(), "I64", "Bool", None),
                            type_error(right_bad, right_bad + 1, "I64", "Bool", None),
                        ];
                        if rhs == "1+true" {
                            let rhs_bad = source.rfind("true").unwrap();
                            diagnostics.push(type_error(rhs_bad, rhs_bad + 4, "I64", "Bool", None));
                        } else if rhs == "true" {
                            let rhs_bad = source.rfind("true").unwrap();
                            diagnostics.push(type_error(
                                rhs_bad,
                                rhs_bad + 4,
                                "I64",
                                "Bool",
                                expected_span,
                            ));
                        }
                        assert_pair(
                            &source,
                            &rejected(&diagnostics),
                            &format!("assignment/{role}/{logical}/{op}/{right}/{rhs}"),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn f4_recovered_selector_preserves_concrete_assignment_place_type() {
    // ADR-derived: the first write fixes a[0] to Bool. The later invalid
    // selector contributes its independent arithmetic diagnostics, and the
    // concrete place type still rejects the I64 assignment value.
    let source = "fn Main(){let t=true;var a=[];a[0]=true;a[(t and t)/(1<t+1)]=1;}";
    assert_pair(
        source,
        &rejected(&[
            type_error(43, 50, "I64", "Bool", None),
            type_error(55, 56, "I64", "Bool", None),
            type_error_with_related(61, 62, "Bool", "I64", Some((35, 39)), None),
        ]),
        "recovered-selector-keeps-concrete-place-type",
    );
}

#[test]
fn f4_deferred_array_writes_match_the_adr_derivation() {
    // Hand-derived from F0-0005 A2 §13.17 (leftmost incompatible I64 operand)
    // and F0-0002 §4.1.2, especially §4.1.2 l.303: an invalid selector does
    // not establish the projected element; independent RHS errors still emit.
    // E0103 spans are the unresolved [] constructors, not inferred from CLI output.
    let cases: [(&str, &str, &[String]); 12] = [
        (
            "D01",
            "fn Main(){let t=true;var z=[];z[(t and t)/(1<t+1)]=1;}",
            &[
                unresolved_array(27, 29),
                type_error(33, 40, "I64", "Bool", None),
                type_error(45, 46, "I64", "Bool", None),
            ],
        ),
        (
            "D02",
            "fn Main(){let t=true;var z=[];z[(t and t)/(1<t+1)]=1+true;}",
            &[
                unresolved_array(27, 29),
                type_error(33, 40, "I64", "Bool", None),
                type_error(45, 46, "I64", "Bool", None),
                type_error(53, 57, "I64", "Bool", None),
            ],
        ),
        (
            "D03",
            "fn Main(){let t=true;var z=[];z[(t and t)/(1<t+1)]+=1;}",
            &[
                unresolved_array(27, 29),
                type_error(33, 40, "I64", "Bool", None),
                type_error(45, 46, "I64", "Bool", None),
            ],
        ),
        (
            "D04",
            "fn Main(){let t=true;var z=[];z[(t and t)/(1<t+1)]+=1+true;}",
            &[
                unresolved_array(27, 29),
                type_error(33, 40, "I64", "Bool", None),
                type_error(45, 46, "I64", "Bool", None),
                type_error(54, 58, "I64", "Bool", None),
            ],
        ),
        (
            "D05",
            "fn Main(){let t=true;var a=[];var z=[[]];z[a[(t or t)-(1<t+t)]]=1;}",
            &[
                unresolved_array(27, 29),
                unresolved_array(37, 39),
                type_error(46, 52, "I64", "Bool", None),
                type_error(57, 58, "I64", "Bool", None),
            ],
        ),
        (
            "D06",
            "fn Main(){let t=true;var a=[];var z=[[]];z[a[(t or t)-(1<t+t)]]=1+true;}",
            &[
                unresolved_array(27, 29),
                unresolved_array(37, 39),
                type_error(46, 52, "I64", "Bool", None),
                type_error(57, 58, "I64", "Bool", None),
                type_error(66, 70, "I64", "Bool", None),
            ],
        ),
        (
            "D07",
            "fn Main(){let t=true;var z=[[]];z[0][(t and t)/(1<t+1)]=1;}",
            &[
                unresolved_array(28, 30),
                type_error(38, 45, "I64", "Bool", None),
                type_error(50, 51, "I64", "Bool", None),
            ],
        ),
        (
            "D08",
            "fn Main(){let t=true;var z=[[]];z[0][(t and t)/(1<t+1)]=1+true;}",
            &[
                unresolved_array(28, 30),
                type_error(38, 45, "I64", "Bool", None),
                type_error(50, 51, "I64", "Bool", None),
                type_error(58, 62, "I64", "Bool", None),
            ],
        ),
        (
            "D09",
            "fn Main(){let t=true;var z=[[]];z[(t or t)-(1<t+t)][0]=1;}",
            &[
                unresolved_array(28, 30),
                type_error(35, 41, "I64", "Bool", None),
                type_error(46, 47, "I64", "Bool", None),
            ],
        ),
        (
            "D10",
            "fn Main(){let t=true;var z=[[]];z[(t or t)-(1<t+t)][0]=1+true;}",
            &[
                unresolved_array(28, 30),
                type_error(35, 41, "I64", "Bool", None),
                type_error(46, 47, "I64", "Bool", None),
                type_error(57, 61, "I64", "Bool", None),
            ],
        ),
        (
            "D11",
            "fn Main(){let t=true;var z=[[]];z[0][(t or t)-(1<t+t)]+=1;}",
            &[
                unresolved_array(28, 30),
                type_error(38, 44, "I64", "Bool", None),
                type_error(49, 50, "I64", "Bool", None),
            ],
        ),
        (
            "D12",
            "fn Main(){let t=true;var z=[[]];z[(t and t)/(1<t+1)][0]+=1+true;}",
            &[
                unresolved_array(28, 30),
                type_error(35, 42, "I64", "Bool", None),
                type_error(47, 48, "I64", "Bool", None),
                type_error(59, 63, "I64", "Bool", None),
            ],
        ),
    ];

    for (label, source, diagnostics) in cases {
        assert_pair(source, &rejected(diagnostics), label);
    }
}

#[test]
fn f4_invalid_boolean_selector_does_not_supply_rhs_element_context() {
    // A Bool-valued selector fails the index's I64 domain. Its static array
    // element type must not be used to invent a new RHS mismatch; the RHS is
    // still visited without an element context after the failed place.
    let source = "fn Main(){let t=true;var a=[[0]];a[t and t][0]=true;}";
    let selector_start = source.find("t and t").unwrap();
    assert_pair(
        source,
        &rejected(&[type_error(
            selector_start,
            selector_start + "t and t".len(),
            "I64",
            "Bool",
            None,
        )]),
        "invalid-bool-index-does-not-context-type-rhs",
    );

    // An ordinary invalid selector in a compound write still stops at the
    // prior place diagnostics; only a marked F4 left-domain recovery visits
    // the assignment value with the compound I64 requirement.
    let source = "fn Main(){let t=true;var a=[true];let j=JoinArrays(a,a);a[t and t]+=true;}";
    assert_pair(
        source,
        &rejected(&[
            type_implementation_limit(40, 50),
            type_error(58, 65, "I64", "Bool", None),
        ]),
        "ordinary-invalid-selector-keeps-compound-place-diagnostics",
    );
}

#[test]
fn f4_right_taint_does_not_hide_a_later_comparison_error() {
    // Independent counterexample from D': the final '<' has its own concrete
    // right operand mismatch and must survive taint from the nested arithmetic.
    let source = "fn Main(){let t=true;let b=false;let x=((t and b)/(1<t+1)) and (1<t);}";
    let diagnostics = [
        type_error(41, 48, "I64", "Bool", None),
        type_error(53, 54, "I64", "Bool", None),
        type_error_with_related(65, 66, "I64", "Bool", None, Some((66, 67))),
    ];
    assert_pair(
        source,
        &rejected(&diagnostics),
        "mutant-right-taint-counterexample",
    );
}

#[test]
fn f4_merges_right_taint_without_erasing_left_taint() {
    // D's assign-instead-of-OR counterexample: replacing the taint join with
    // assignment emits a spurious error on the whole comparison argument.
    let source = "fn G(v:view I64)->I64{return v;}fn Main(){let t=true;let b=false;let n=3;let a=[1,2,3];let x:Bool=G((1 == ((t and (1<t-b))<1+t)));}";
    let diagnostics = [
        type_error(117, 118, "I64", "Bool", None),
        type_error(125, 126, "I64", "Bool", None),
    ];
    assert_pair(
        source,
        &rejected(&diagnostics),
        "mutant-assign-instead-of-taint-or",
    );
}

#[test]
fn f4_nondivision_right_taint_reaches_a_logical_parent() {
    // The only-division mutant drops the taint from `+`, so the logical
    // parent's independent comparison error is incorrectly suppressed.
    let source = "fn Main(){let t=true;let b=false;let x:Bool=((t and t)+(1<t+1)) and (1<t);}";
    let diagnostics = [
        type_error(46, 53, "I64", "Bool", None),
        type_error(58, 59, "I64", "Bool", None),
        type_error_with_related(70, 71, "I64", "Bool", None, Some((71, 72))),
    ];
    assert_pair(
        source,
        &rejected(&diagnostics),
        "mutant-only-division-counterexample",
    );
}
