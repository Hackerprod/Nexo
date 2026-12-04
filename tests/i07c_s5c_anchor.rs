//! I07c-S5c: ancla de union por `if` (F0-0002 §4.1.2.2, §4.1.2.3, §4.1.2.4, §4.1.2.7, §4.7).
//! Los esperados estan transcritos de la derivacion del ADR (matriz del diseno y oraculo independiente,
//! `docs/validation/i07c-s5c/`), con el primario por bytes y su token; nunca se generan con el binario.
use super::i07c_normative_literals::invoke;

const PROFILE: &str = "f0-0002-b-v2";
const PF: &str = "fn Main(){let p=true;let ar=[1];";

struct D {
    code: &'static str,
    sub: Option<&'static str>,
    span: (usize, usize),
    token: &'static str,
    types: Option<(&'static str, &'static str)>,
    rel: Option<(usize, usize)>,
}

/// Todas las diagnosticas, en el orden estricto de §13.9, por `check` y por `run`.
fn rows(id: &str, source: &str, expected: &[D]) {
    assert!(source.is_ascii(), "{id}");
    if expected.is_empty() {
        // Aceptado sin diagnosticos; `run` puede imprimir (p. ej. `Print`), asi que no se exige stdout vacio.
        for verb in ["check", "run"] {
            let (exit, json, stderr) = invoke(verb, source, PROFILE);
            let kind = if verb == "check" { "checked" } else { "unit" };
            assert_eq!(exit, 0, "{id} {verb}: {json}: {stderr}");
            assert!(
                json.contains(&format!("\"outcome\":{{\"kind\":\"{kind}\"}}"))
                    && json.contains("\"diagnostics\":[]"),
                "{id} {verb}: {json}"
            );
            assert!(stderr.is_empty(), "{id} {verb}: {stderr}");
        }
        return;
    }
    for verb in ["check", "run"] {
        let (exit, json, stderr) = invoke(verb, source, PROFILE);
        assert_eq!(exit, 1, "{id} {verb}: {json}: {stderr}");
        assert!(stderr.is_empty(), "{id} {verb}: {stderr}");
        assert!(
            json.contains("\"outcome\":{\"kind\":\"rejected\"}"),
            "{id}: {json}"
        );
        assert!(
            json.contains("\"stdout\":[]") && json.contains("\"events\":[]"),
            "{id}: {json}"
        );
        let actual: Vec<_> = json
            .split("{\"schema_version\":1,\"diagnostic_namespace\"")
            .skip(1)
            .collect();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{id} {verb} cardinalidad: {json}"
        );
        for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
            let (start, end) = want.span;
            assert_eq!(
                &source[start..end],
                want.token,
                "{id}: token del esperado {index}"
            );
            assert!(
                got.contains(&format!("\"code\":\"{}\"", want.code)),
                "{id} {verb} #{index}: {json}"
            );
            let subcause = want.sub.map_or("null".to_owned(), |s| format!("\"{s}\""));
            assert!(
                got.contains(&format!("\"subcause\":{subcause}")),
                "{id} {verb} #{index}: {json}"
            );
            let primary = got
                .split("\"primary_span\":")
                .nth(1)
                .unwrap()
                .split(",\"related_spans\":")
                .next()
                .unwrap();
            assert!(
                primary.contains(&format!("\"start\":{start},\"end\":{end}")),
                "{id} {verb} #{index} primario {start}..{end}: {json}"
            );
            let data = match want.types {
                Some((e, f)) => {
                    format!("\"data\":{{\"expected_type\":\"{e}\",\"found_type\":\"{f}\"}}")
                }
                None => "\"data\":{}".to_owned(),
            };
            assert!(got.contains(&data), "{id} {verb} #{index} tipos: {json}");
            let related = got.split("\"related_spans\":").nth(1).unwrap();
            let related = related.split(",\"cause_chain\"").next().unwrap_or(related);
            assert_eq!(
                related.matches("\"role\":\"expected_type\"").count(),
                usize::from(want.rel.is_some()),
                "{id} {verb} #{index} relacion: {json}"
            );
            assert_eq!(
                related.matches("\"role\":\"found_type\"").count(),
                usize::from(want.types.is_some()),
                "{id} {verb} #{index} found: {json}"
            );
            if let Some((a, b)) = want.rel {
                let tail = related.split("\"role\":\"expected_type\"").nth(1).unwrap();
                let span = tail.split('}').next().unwrap();
                assert!(
                    span.contains(&format!("\"start\":{a},\"end\":{b}")),
                    "{id} {verb} #{index} relacion {a}..{b}: {json}"
                );
            }
        }
    }
}

#[test]
fn matrix_guard_r1_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R1.n");
    rows(
        "R1",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (91, 92),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((73, 74)),
        }],
    );
}

#[test]
fn matrix_guard_r1twin_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R1twin.n");
    rows(
        "R1twin",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (95, 96),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((77, 78)),
        }],
    );
}

#[test]
fn matrix_guard_r2_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R2.n");
    rows(
        "R2",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (93, 94),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((68, 69)),
        }],
    );
}

#[test]
fn matrix_guard_r2b_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R2b.n");
    rows(
        "R2b",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (98, 99),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((73, 74)),
        }],
    );
}

#[test]
fn matrix_guard_r3_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R3.n");
    rows(
        "R3",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (99, 104),
            token: "[q,r]",
            types: Some(("I64", "Array<Array<Array<Array<I64>>>>")),
            rel: Some((81, 82)),
        }],
    );
}

#[test]
fn matrix_guard_r3b_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R3b.n");
    rows(
        "R3b",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((59, 60)),
        }],
    );
}

#[test]
fn matrix_guard_r3c_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R3c.n");
    rows(
        "R3c",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (82, 83),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((64, 65)),
        }],
    );
}

#[test]
fn matrix_guard_x_mix3_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_mix3.n");
    rows(
        "X_mix3",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (104, 105),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((68, 69)),
        }],
    );
}

#[test]
fn matrix_guard_x_r4asg_r_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R4asg_r.n");
    rows(
        "X_R4asg_r",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (86, 87),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((68, 69)),
        }],
    );
}

#[test]
fn matrix_guard_x_r1pre_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R1pre.n");
    rows(
        "X_R1pre",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (100, 101),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((82, 83)),
        }],
    );
}

#[test]
fn matrix_guard_x_r2na_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R2na.n");
    rows(
        "X_R2na",
        source,
        &[
            D {
                code: "NX-E0103",
                sub: None,
                span: (38, 40),
                token: "[]",
                types: None,
                rel: None,
            },
            D {
                code: "NX-E0103",
                sub: None,
                span: (47, 49),
                token: "[]",
                types: None,
                rel: None,
            },
        ],
    );
}

#[test]
fn matrix_guard_x_r4na_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R4na.n");
    rows(
        "X_R4na",
        source,
        &[
            D {
                code: "NX-E0103",
                sub: None,
                span: (38, 40),
                token: "[]",
                types: None,
                rel: None,
            },
            D {
                code: "NX-E0103",
                sub: None,
                span: (47, 49),
                token: "[]",
                types: None,
                rel: None,
            },
        ],
    );
}

#[test]
fn matrix_guard_x_nest_first_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_nest_first.n");
    rows(
        "X_nest_first",
        source,
        &[
            D {
                code: "NX-E1303",
                sub: None,
                span: (77, 78),
                token: "1",
                types: Some(("Array<Array<Array<I64>>>", "I64")),
                rel: Some((70, 71)),
            },
            D {
                code: "NX-E1303",
                sub: None,
                span: (85, 86),
                token: "2",
                types: Some(("Array<Array<Array<I64>>>", "I64")),
                rel: Some((60, 78)),
            },
        ],
    );
}

#[test]
fn matrix_guard_y_conc_if_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/Y_conc_if.n");
    rows(
        "Y_conc_if",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (67, 68),
            token: "1",
            types: Some(("Array<I64>", "I64")),
            rel: Some((49, 50)),
        }],
    );
}

#[test]
fn matrix_guard_y_pend_if_asg_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/Y_pend_if_asg.n");
    rows(
        "Y_pend_if_asg",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (66, 67),
            token: "1",
            types: Some(("Array<I64>", "I64")),
            rel: Some((48, 49)),
        }],
    );
}

#[test]
fn matrix_guard_w0nounion_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/W0nounion.n");
    rows("W0nounion", source, &[]);
}

#[test]
fn matrix_guard_a_ctrl_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/A_ctrl.n");
    rows(
        "A_ctrl",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (83, 86),
            token: "[r]",
            types: Some(("Array<Array<I64>>", "Array<Array<Array<I64>>>")),
            rel: Some((53, 54)),
        }],
    );
}

#[test]
fn matrix_guard_b_rq_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/B_rq.n");
    rows(
        "B_rq",
        source,
        &[
            D {
                code: "NX-E1303",
                sub: None,
                span: (63, 64),
                token: "q",
                types: Some(("Bool", "Array<Array<I64>>")),
                rel: Some((56, 57)),
            },
            D {
                code: "NX-E0102",
                sub: Some("type_mismatch"),
                span: (89, 90),
                token: "3",
                types: Some(("Array<I64>", "I64")),
                rel: Some((76, 77)),
            },
        ],
    );
}

#[test]
fn matrix_guard_m2_noasg_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/M2_noasg.n");
    rows(
        "M2_noasg",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "r",
            types: Some(("Array<Array<I64>>", "Array<Array<Array<I64>>>")),
            rel: Some((53, 57)),
        }],
    );
}

#[test]
fn matrix_guard_m2_ctrl_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/M2_ctrl.n");
    rows(
        "M2_ctrl",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "r",
            types: Some(("Array<Array<I64>>", "Array<Array<Array<I64>>>")),
            rel: Some((53, 57)),
        }],
    );
}

#[test]
fn matrix_guard_dref_valid_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/DREF_valid.n");
    rows("DREF_valid", source, &[]);
}

#[test]
fn matrix_guard_x_two_unions_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_two_unions.n");
    rows(
        "X_two_unions",
        source,
        &[
            D {
                code: "NX-E1303",
                sub: None,
                span: (86, 87),
                token: "1",
                types: Some(("Array<Array<Array<I64>>>", "I64")),
                rel: Some((68, 69)),
            },
            D {
                code: "NX-E1303",
                sub: None,
                span: (133, 137),
                token: "true",
                types: Some(("Array<Array<Array<I64>>>", "Bool")),
                rel: Some((115, 116)),
            },
        ],
    );
}

#[test]
fn matrix_guard_p12_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P12.n");
    rows(
        "P12",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (106, 107),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((81, 82)),
        }],
    );
}

#[test]
fn matrix_guard_last_leaf_after_pending_matches_adr_derivation() {
    let source = format!("{PF}var r=[];let a0=(if p then r else (if p then r else 1));}}");
    rows(
        "last_leaf_after_pending",
        &source,
        &[D {
            code: "NX-E0103",
            sub: None,
            span: (38, 40),
            token: "[]",
            types: None,
            rel: None,
        }],
    );
}

#[test]
fn matrix_guard_valid_all_pending_then_assign_matches_adr_derivation() {
    let source = format!("{PF}var r=[];let a0=(if p then r else (if p then r else r));r=[2];}}");
    rows("valid_all_pending_then_assign", &source, &[]);
}

#[test]
fn matrix_negative_r4_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/R4.n");
    rows(
        "R4",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (94, 95),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((76, 77)),
        }],
    );
}

#[test]
fn matrix_negative_x_flat3_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_flat3.n");
    rows(
        "X_flat3",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((59, 60)),
        }],
    );
}

#[test]
fn matrix_negative_y_pend_if_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/Y_pend_if.n");
    rows(
        "Y_pend_if",
        source,
        &[D {
            code: "NX-E0103",
            sub: None,
            span: (38, 40),
            token: "[]",
            types: None,
            rel: None,
        }],
    );
}

#[test]
fn matrix_negative_y_pend_if2_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/Y_pend_if2.n");
    rows(
        "Y_pend_if2",
        source,
        &[D {
            code: "NX-E0103",
            sub: None,
            span: (38, 40),
            token: "[]",
            types: None,
            rel: None,
        }],
    );
}

#[test]
fn matrix_negative_x_r1na_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R1na.n");
    rows(
        "X_R1na",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (91, 92),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((73, 74)),
        }],
    );
}

#[test]
fn matrix_negative_x_r1ord_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R1ord.n");
    rows(
        "X_R1ord",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (98, 99),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((73, 74)),
        }],
    );
}

#[test]
fn matrix_negative_x_r1inc_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_R1inc.n");
    rows(
        "X_R1inc",
        source,
        &[
            D {
                code: "NX-E1303",
                sub: None,
                span: (91, 92),
                token: "1",
                types: Some(("Array<Array<Array<I64>>>", "I64")),
                rel: Some((73, 74)),
            },
            D {
                code: "NX-E0102",
                sub: Some("type_mismatch"),
                span: (105, 106),
                token: "3",
                types: Some(("Array<Array<I64>>", "I64")),
                rel: Some((98, 99)),
            },
        ],
    );
}

#[test]
fn matrix_negative_x_join_local_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_join_local.n");
    rows(
        "X_join_local",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((59, 60)),
        }],
    );
}

#[test]
fn matrix_negative_x_compat_then_absorbed_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_compat_then_absorbed.n");
    rows(
        "X_compat_then_absorbed",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (77, 78),
            token: "1",
            types: Some(("Array<Array<Array<I64>>>", "I64")),
            rel: Some((59, 60)),
        }],
    );
}

#[test]
fn matrix_negative_x_pend_second_leaf_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/X_pend_second_leaf.n");
    rows(
        "X_pend_second_leaf",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (95, 96),
            token: "1",
            types: Some(("Array<I64>", "I64")),
            rel: Some((59, 60)),
        }],
    );
}

#[test]
fn matrix_negative_x_pend_second_leaf_noasg_matches_adr_derivation() {
    let source = format!(
        "{PF}var r=[];let a0=(if p then r else (if p then (if p then r else 1) else true));}}"
    );
    rows(
        "X_pend_second_leaf_noasg",
        &source,
        &[D {
            code: "NX-E0103",
            sub: None,
            span: (38, 40),
            token: "[]",
            types: None,
            rel: None,
        }],
    );
}

#[test]
fn matrix_negative_p03_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P03.n");
    rows(
        "P03",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (98, 99),
            token: "1",
            types: Some(("Array<I64>", "I64")),
            rel: Some((72, 73)),
        }],
    );
}

#[test]
fn matrix_negative_p04_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P04.n");
    rows(
        "P04",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (90, 91),
            token: "1",
            types: Some(("Array<I64>", "I64")),
            rel: Some((72, 73)),
        }],
    );
}

#[test]
fn matrix_negative_p05_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P05.n");
    rows(
        "P05",
        source,
        &[D {
            code: "NX-E0103",
            sub: None,
            span: (52, 54),
            token: "[]",
            types: None,
            rel: None,
        }],
    );
}

#[test]
fn matrix_negative_p15_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P15.n");
    rows(
        "P15",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (91, 94),
            token: "aar",
            types: Some(("Array<I64>", "Array<Array<I64>>")),
            rel: Some((72, 74)),
        }],
    );
}

#[test]
fn matrix_negative_p16_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P16.n");
    rows(
        "P16",
        source,
        &[
            D {
                code: "NX-E1303",
                sub: None,
                span: (91, 94),
                token: "aar",
                types: Some(("Array<I64>", "Array<Array<I64>>")),
                rel: Some((72, 74)),
            },
            D {
                code: "NX-E0102",
                sub: Some("type_mismatch"),
                span: (107, 111),
                token: "true",
                types: Some(("I64", "Bool")),
                rel: Some((72, 74)),
            },
        ],
    );
}

#[test]
fn matrix_negative_p17_matches_adr_derivation() {
    let source = include_str!("../docs/validation/i07c-s5c/matriz/P17.n");
    rows(
        "P17",
        source,
        &[D {
            code: "NX-E1303",
            sub: None,
            span: (98, 101),
            token: "aar",
            types: Some(("Array<I64>", "Array<Array<I64>>")),
            rel: Some((72, 73)),
        }],
    );
}
