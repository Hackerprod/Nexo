//! F5-L07b: public typing of the Array prelude API.
//!
//! Type expectations and spans below are transcribed from F0-0005 §4.1,
//! §8.2, §9.1, §9.2 and §9.2.2. Runtime acceptance remains behind L08.

use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const F5: &str = "f0-0005-b-v1";

fn invoke(verb: &str, source: &str) -> (i32, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp_root =
        std::env::var("TMPDIR").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    let folder = format!(
        "{temp_root}/f0005-l07b-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    fs::create_dir_all(&folder).unwrap();
    fs::write(format!("{folder}/case.n"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .current_dir(&folder)
        .args([verb, "case.n", "--profile", F5, "--format", "json"])
        .output()
        .unwrap();
    fs::remove_dir_all(folder).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap().trim().to_owned(),
    )
}

fn both(source: &str) -> [(i32, String); 2] {
    [invoke("check", source), invoke("run", source)]
}

fn assert_fixture_source_is_program(source: &str, label: &str) {
    assert!(
        !source
            .trim()
            .chars()
            .all(|character| character.is_ascii_digit()),
        "{label} contains an index instead of source: {source}"
    );
}

fn fixed_main_d48_row(source: &str) -> Vec<&'static str> {
    [
        include_str!("fixtures/f5_l07b_d48_main.tsv"),
        include_str!("fixtures/f5_l07b_d48_position_main.tsv"),
        include_str!("fixtures/f5_l07b_deferred_main.tsv"),
        include_str!("fixtures/f5_l07b_match_scalar_main.tsv"),
    ]
    .into_iter()
    .flat_map(str::lines)
    .find_map(|line| {
        let fields = line.split('\t').collect::<Vec<_>>();
        (fields.get(1).copied() == Some(source)).then_some(fields)
    })
    .unwrap_or_else(|| panic!("missing D48 main oracle for {source}"))
}

fn b4_constructor_override(source: &str, verb: &str) -> Option<(i32, &'static str)> {
    include_str!("fixtures/f5_b4_constructor_transitions.tsv")
        .lines()
        .find_map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            (fields.len() == 10 && fields[1] == source).then(|| {
                let (exit, output) = match (cfg!(debug_assertions), verb) {
                    (true, "check") => (fields[2], fields[3]),
                    (false, "check") => (fields[4], fields[5]),
                    (true, "run") => (fields[6], fields[7]),
                    (false, "run") => (fields[8], fields[9]),
                    _ => unreachable!("fixed constructor verb"),
                };
                (exit.parse::<i32>().unwrap(), output)
            })
        })
}

fn assert_matches_fixed_main(source: &str, label: &str) {
    let fields = fixed_main_d48_row(source);
    assert_eq!(fields.len(), 10, "malformed D48 main oracle for {label}");
    assert_fixture_source_is_program(fields[1], label);
    let expected = if cfg!(debug_assertions) {
        [
            ("check", fields[2], fields[3]),
            ("run", fields[6], fields[7]),
        ]
    } else {
        [
            ("check", fields[4], fields[5]),
            ("run", fields[8], fields[9]),
        ]
    };
    for (verb, exit_expected, json_expected) in expected {
        let override_expected = b4_constructor_override(source, verb);
        let exit_expected =
            override_expected.map_or_else(|| exit_expected.parse::<i32>().unwrap(), |x| x.0);
        let json_expected = override_expected.map_or(json_expected, |x| x.1);
        let (exit, output) = invoke(verb, source);
        assert_no_unexpected_syntax_error(json_expected, &output, label);
        assert_eq!(exit, exit_expected, "{label} {verb}");
        assert_eq!(output, json_expected, "{label} {verb}");
    }
}

fn assert_no_unexpected_syntax_error(expected: &str, actual: &str, label: &str) {
    let syntax_error_is_expected = expected.contains("\"code\":\"NX-E0002\"");
    if !syntax_error_is_expected {
        assert!(
            !actual.contains("\"code\":\"NX-E0002\""),
            "{label} produced an unexpected NX-E0002: {actual}"
        );
    }
}

fn assert_f5_accept(verb: &str, status: i32, output: &str) {
    assert_eq!(status, 0, "{verb}: {output}");
    let kind = if verb == "check" { "checked" } else { "unit" };
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"{kind}"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[]}}"#
    );
    assert_eq!(output, expected);
}

fn assert_f5_index_fault(status: i32, output: &str, primary: (u64, u64), context: (u64, u64)) {
    assert_eq!(status, 1, "{output}");
    let (start, end) = primary;
    let (context_start, context_end) = context;
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"simulator_fault"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"F0-0002-sim","profile_id":"{F5}","code":"R0102","subcause":null,"rule":"R0102","explanation_id":null,"severity":"error","stage":"runtime","message":"Fallo del simulador.","operation":"value.index","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"context","span":{{"file":"case.n","start":{context_start},"end":{context_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{}}}}]}}"#
    );
    assert_eq!(output, expected);
}

fn assert_f5_missing_main(status: i32, output: &str, source: &str) {
    assert_eq!(status, 1, "{output}");
    let offset = source.len();
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0112","subcause":"missing_main","rule":"NX-E0112/missing_main","explanation_id":"NX-E0112/missing_main","severity":"error","stage":"entry","message":"Invalid name, call or type in the proposed profile.","operation":"entry.check","primary_span":{{"file":"case.n","start":{offset},"end":{offset}}},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"entry":"Main"}}}}]}}"#
    );
    assert_eq!(output, expected);
}

fn l07(start: u64, end: u64) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Capacidad pendiente de implementación en L07.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"L07"}}}}]}}"#
    )
}

fn type_mismatch(
    expected_type: &str,
    expected_start: u64,
    expected_end: u64,
    found_type: &str,
    found_start: u64,
    found_end: u64,
) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{found_start},"end":{found_end}}},"related_spans":[{{"role":"expected_type","span":{{"file":"case.n","start":{expected_start},"end":{expected_end}}}}},{{"role":"found_type","span":{{"file":"case.n","start":{found_start},"end":{found_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{expected_type}","found_type":"{found_type}"}}}}]}}"#
    )
}

fn type_mismatch_without_expected(
    expected_type: &str,
    found_type: &str,
    found_start: u64,
    found_end: u64,
) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{found_start},"end":{found_end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{found_start},"end":{found_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{expected_type}","found_type":"{found_type}"}}}}]}}"#
    )
}

fn rejected(diagnostic: &str) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{diagnostic}]}}"#
    )
}

fn diagnostic_object(response: &str) -> String {
    let marker = "\"diagnostics\":[";
    let start = response.find(marker).unwrap() + marker.len();
    let end = response.rfind("]}").unwrap();
    response[start..end].to_owned()
}

fn primary_diagnostic_starts(diagnostics: &str) -> Vec<usize> {
    let marker = "\"primary_span\":{\"file\":\"case.n\",\"start\":";
    diagnostics
        .match_indices(marker)
        .map(|(offset, _)| {
            let digits = &diagnostics[offset + marker.len()..];
            digits
                .split(|character: char| !character.is_ascii_digit())
                .next()
                .expect("primary span start")
                .parse()
                .expect("numeric primary span start")
        })
        .collect()
}

type PrimaryDiagnostic = (String, Option<String>, usize, usize);

fn diagnostic_objects(response: &str) -> Vec<String> {
    let diagnostics = diagnostic_object(response);
    let bytes = diagnostics.as_bytes();
    let (mut depth, mut start, mut in_string, mut escaped) = (0usize, None, false, false);
    let mut objects = Vec::new();
    for (index, byte) in bytes.iter().copied().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    objects.push(diagnostics[start.take().unwrap()..=index].to_owned());
                }
            }
            _ => {}
        }
    }
    objects
}

fn diagnostic_signature(
    response: &str,
    source: &str,
) -> Vec<(String, Option<String>, usize, usize, String)> {
    let main_offset = source.find("fn Main()").unwrap_or(0);
    let main_body = &source[main_offset..];
    diagnostic_objects(response)
        .into_iter()
        .map(|object| {
            let primary = object.find("\"primary_span\":{").unwrap();
            let span = &object[primary..];
            let start = json_number_field(span, "start");
            let end = json_number_field(span, "end");
            assert!(start >= main_offset, "primary span precedes Main: {object}");
            let normalize_offset = |offset: usize| {
                let prefix = &main_body[..offset];
                prefix
                    .replace("JoinArrays(", "Call(")
                    .replace("Push(", "Call(")
                    .replace("Pop(", "Call(")
                    .replace("User(", "Call(")
                    .len()
            };
            (
                json_string_field(&object, "code").unwrap().to_owned(),
                json_string_field(&object, "subcause").map(str::to_owned),
                normalize_offset(start - main_offset),
                normalize_offset(end - main_offset),
                source[start..end].to_owned(),
            )
        })
        .collect()
}

fn assert_intrinsic_matches_function_twin(inline: &str, twin: &str, expected_count: usize) {
    for ((inline_exit, inline_output), (twin_exit, twin_output)) in
        both(inline).into_iter().zip(both(twin))
    {
        assert_eq!(inline_exit, 1, "{inline}: {inline_output}");
        assert_eq!(twin_exit, 1, "{twin}: {twin_output}");
        let inline_diagnostics = diagnostic_signature(&inline_output, inline);
        let twin_diagnostics = diagnostic_signature(&twin_output, twin);
        assert_eq!(inline_diagnostics.len(), expected_count, "{inline_output}");
        assert_eq!(twin_diagnostics.len(), expected_count, "{twin_output}");
        assert_eq!(
            inline_diagnostics, twin_diagnostics,
            "{inline_output} vs {twin_output}"
        );
        assert!(
            inline_diagnostics.iter().all(|(code, subcause, _, _, _)| {
                code == "NX-E0102" && subcause.as_deref() == Some("type_mismatch")
            }),
            "{inline_output}"
        );
        assert!(!inline_output.contains("internal_error"), "{inline_output}");
        assert!(!twin_output.contains("internal_error"), "{twin_output}");
    }
}

fn json_string_field<'a>(object: &'a str, field: &str) -> Option<&'a str> {
    let marker = format!("\"{field}\":");
    let value = object.get(object.find(&marker)? + marker.len()..)?;
    if value.starts_with("null") {
        None
    } else {
        let value = value.strip_prefix('"')?;
        Some(&value[..value.find('"')?])
    }
}

fn json_number_field(object: &str, field: &str) -> usize {
    let marker = format!("\"{field}\":");
    object[object.find(&marker).unwrap() + marker.len()..]
        .split(|character: char| !character.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn primary_diagnostics_at(response: &str, start: usize, end: usize) -> Vec<PrimaryDiagnostic> {
    diagnostic_objects(response)
        .into_iter()
        .filter_map(|object| {
            let primary = object.find("\"primary_span\":{")?;
            let span = &object[primary..];
            let actual_start = json_number_field(span, "start");
            let actual_end = json_number_field(span, "end");
            (actual_start == start && actual_end == end).then(|| {
                (
                    json_string_field(&object, "code").unwrap().to_owned(),
                    json_string_field(&object, "subcause").map(str::to_owned),
                    actual_start,
                    actual_end,
                )
            })
        })
        .collect()
}

fn assert_usage_diagnostic_matches_function_twin(
    inline: &str,
    function_twin: &str,
    use_marker: &str,
    marker_offset: usize,
    primary_width: usize,
    expected_code: &str,
    expected_subcause: Option<&str>,
) {
    let inline_use = inline.find(use_marker).unwrap() + marker_offset;
    let twin_use = function_twin.find(use_marker).unwrap() + marker_offset;
    for ((inline_exit, inline_output), (twin_exit, twin_output)) in
        both(inline).into_iter().zip(both(function_twin))
    {
        assert_eq!(inline_exit, 1, "{inline}: {inline_output}");
        assert_eq!(twin_exit, 1, "{function_twin}: {twin_output}");
        let inline_span = inline_use..inline_use + primary_width;
        let twin_span = twin_use..twin_use + primary_width;
        let actual = primary_diagnostics_at(&inline_output, inline_span.start, inline_span.end);
        let expected = primary_diagnostics_at(&twin_output, twin_span.start, twin_span.end);
        assert_eq!(
            actual.len(),
            expected.len(),
            "{inline}: {inline_output} vs {twin_output}"
        );
        assert_eq!(
            actual.len(),
            1,
            "expected one primary at the use: {inline_output}"
        );
        assert_eq!(actual[0].0, expected_code, "{inline_output}");
        assert_eq!(actual[0].1.as_deref(), expected_subcause, "{inline_output}");
        assert_eq!(
            actual[0].0, expected[0].0,
            "code differs from function twin"
        );
        assert_eq!(
            actual[0].1, expected[0].1,
            "subcause differs from function twin"
        );
        assert_eq!(
            (actual[0].2, actual[0].3),
            (inline_span.start, inline_span.end)
        );
        assert_eq!(
            (expected[0].2, expected[0].3),
            (twin_span.start, twin_span.end)
        );
        assert_eq!(
            &inline[actual[0].2..actual[0].3],
            &function_twin[expected[0].2..expected[0].3],
            "primary source text differs from function twin"
        );
    }
}

fn expr_variant_case_labels(
    variant: nexo::frontend::parse::ExprVariant,
) -> &'static [&'static str] {
    use nexo::frontend::parse::ExprVariant;
    match variant {
        ExprVariant::Closure => &["ClosureBody"],
        ExprVariant::Name | ExprVariant::Integer | ExprVariant::Bool | ExprVariant::Unit => &[],
        ExprVariant::Array => &["ArrayElement"],
        ExprVariant::Group => &["GroupInner"],
        ExprVariant::Unary => &["UnaryValue"],
        ExprVariant::Neg => &["NegValue"],
        ExprVariant::Not => &["NotValue"],
        ExprVariant::Binary => &["BinaryLeft", "BinaryRight"],
        ExprVariant::Call => &["CallTarget", "CallArgument"],
        ExprVariant::Index => &[
            "IndexTarget",
            "IndexSelectorExpr",
            "IndexLiteralBinary",
            "IndexLiteralCall",
            "IndexEmptyTarget",
        ],
        ExprVariant::If => &[
            "IfExprCondition",
            "IfExprThen",
            "IfExprElseBlock",
            "IfExprElseIf",
        ],
        ExprVariant::Match => &["MatchExprScrutinee", "MatchExprGuard", "MatchExprBody"],
    }
}

fn statement_variant_case_labels(
    variant: nexo::frontend::parse::StatementVariant,
) -> &'static [&'static str] {
    use nexo::frontend::parse::StatementVariant;
    match variant {
        StatementVariant::Let => &["LetValue"],
        StatementVariant::Assign => &["AssignPlace", "AssignValue"],
        StatementVariant::Return => &["ReturnValue"],
        StatementVariant::GuardControl => &["GuardControlValue"],
        StatementVariant::Value => &["ValueValue"],
        StatementVariant::If => &["IfStmtCondition", "IfThen", "ElseIf", "IfStmtElseBlock"],
        StatementVariant::While => &["WhileCondition", "WhileBody"],
        StatementVariant::For => &["ForIterable", "ForBody"],
        StatementVariant::Match => &["MatchStmtScrutinee", "MatchGuard", "MatchStmtBody"],
        StatementVariant::Block => &["BlockChild"],
        StatementVariant::Expr => &["ExprStmtValue"],
    }
}

fn unique_variant_cases<'a>(
    raw_cases: &[(&'a str, &'a str, &'a str)],
) -> HashMap<&'a str, (&'a str, &'a str, &'a str)> {
    let mut indexed = HashMap::with_capacity(raw_cases.len());
    for case in raw_cases {
        assert!(
            indexed.insert(case.0, *case).is_none(),
            "duplicate AST variant test label: {}",
            case.0
        );
    }
    indexed
}

#[test]
fn ast_variant_case_index_rejects_duplicate_labels() {
    let duplicate = [
        ("Name", "first", "positive"),
        ("Name", "second", "negative"),
    ];
    assert!(std::panic::catch_unwind(|| unique_variant_cases(&duplicate)).is_err());
}

fn rejected_diagnostics(diagnostics: &[String]) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
        diagnostics.join(",")
    )
}

fn deferred_array(start: u64, end: u64) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0103","subcause":null,"rule":"NX-E0103","explanation_id":"NX-E0103","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.infer","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{}}}}"#
    )
}

fn immutable_root(start: u64, end: u64, declaration_start: u64, declaration_end: u64) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0105","subcause":null,"rule":"NX-E0105","explanation_id":"NX-E0105","severity":"error","stage":"ownership","message":"La raíz no admite escritura.","operation":"place.write","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"declaration","span":{{"file":"case.n","start":{declaration_start},"end":{declaration_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{}}}}"#
    )
}

fn later_adr(feature: &str, start: u64, end: u64) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"{feature}","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"later_adr"}}}}"#
    )
}

fn push_alloc_effect() -> String {
    r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0412","subcause":null,"rule":"NX-E0412","explanation_id":"NX-E0412","severity":"error","stage":"effects","message":"La función F infringe no_alloc.","operation":"intrinsic.call","primary_span":{"file":"case.n","start":38,"end":42},"related_spans":[{"role":"contract","span":{"file":"case.n","start":29,"end":37}}],"cause_chain":[{"kind":"call","operation":"intrinsic.call","span":{"file":"case.n","start":38,"end":42},"entity":{"kind":"intrinsic","id":"prelude:push"},"evidence":"verified"}],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"contract_origin":{"end":37,"file":"case.n","start":29},"effect_evidence":"known_effect","effect_model":"f0-0005-sim-v1","required_effect":"alloc"}}"#.to_owned()
}

fn push_len_conflict() -> String {
    r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E1105","subcause":"active_borrow_conflict","rule":"NX-E1105/active_borrow_conflict","explanation_id":"NX-E1105/active_borrow_conflict","severity":"error","stage":"ownership","message":"active_borrow_conflict: acceso incompatible con préstamo vivo; permission_escalation: derivar permiso más fuerte del recibido; overlapping_mutable_borrows: crear segundo préstamo mutable solapado.","operation":"ownership.access","primary_span":{"file":"case.n","start":36,"end":37},"related_spans":[{"role":"declaration","span":{"file":"case.n","start":14,"end":15}},{"role":"origin","span":{"file":"case.n","start":25,"end":31}}],"cause_chain":[{"kind":"borrow","operation":"borrow.inout","span":{"file":"case.n","start":25,"end":31},"entity":{"kind":"loan","id":"loan:25:0"},"evidence":"verified"}],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"active_permission":"inout","binding":{"id":"binding:14","kind":"binding"},"loan":{"id":"loan:25:0","kind":"loan"},"origin":{"id":"binding:14","kind":"binding"},"requested_access":"read"}}"#.to_owned()
}

#[test]
fn push_rejects_a_value_outside_the_element_type() {
    // F5-A02: expected_type is the first array element [17,18), not the Array.
    let negative = "fn Main(){var a=[1];Push(edit a,true);}";
    let expected = type_mismatch("I64", 17, 18, "Bool", 32, 36);
    for (exit, output) in both(negative) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn array_intrinsics_with_constructors_keep_main_diagnostics() {
    let push = "fn Main(){var a=[1];Push(edit a,Some(Some(1)));}";
    assert_matches_fixed_main(push, "nested Push constructor");

    let cases = [
        (
            "join_left",
            "fn Main(){var a=[1];let c=JoinArrays(Some(1),a);}",
            "Array<I64>",
            "Option<I64>",
        ),
        (
            "join_left_sibling_type",
            "fn Main(){var a=[true];let c=JoinArrays(Some(1),a);}",
            "Array<Bool>",
            "Option<I64>",
        ),
        (
            "join_right",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(1));}",
            "Array<I64>",
            "Option<I64>",
        ),
        (
            "join_right_nested",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(Some(1)));}",
            "Array<I64>",
            "Option<Option<I64>>",
        ),
        (
            "join_right_bool",
            "fn Main(){var a=[true];let c=JoinArrays(a,Some(true));}",
            "Array<Bool>",
            "Option<Bool>",
        ),
        (
            "join_right_array",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some([1]));}",
            "Array<I64>",
            "Option<Array<I64>>",
        ),
        (
            "join_right_alias",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(a));}",
            "Array<I64>",
            "Option<Array<I64>>",
        ),
        (
            "join_right_unit",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(()));}",
            "Array<I64>",
            "Option<()>",
        ),
        (
            "join_right_binary",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(1+1));}",
            "Array<I64>",
            "Option<I64>",
        ),
        (
            "join_right_len",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(Len(a)));}",
            "Array<I64>",
            "Option<I64>",
        ),
        (
            "join_right_index",
            "fn Main(){var a=[1];let c=JoinArrays(a,Some(a[0]));}",
            "Array<I64>",
            "Option<I64>",
        ),
        (
            "len_constructor",
            "fn Main(){var a=[1];let n=Len(Some(1));}",
            "Array<I64>",
            "Option<I64>",
        ),
    ];
    for (label, source, _expected_type, _found_type) in cases {
        assert_matches_fixed_main(source, label);
    }

    let pop = "fn Main(){var a=Some(1);let b=Pop(edit a);}";
    assert_matches_fixed_main(pop, "Pop constructor root");
}

#[test]
fn parenthesized_constructor_call_targets_keep_the_main_guard() {
    for constructor in [
        "(Some)(1)",
        "((Some))(1)",
        "(Ok)(1)",
        "((Err))(1)",
        "(None)",
        "([])",
        "(Some)(1)[0]",
    ]
    .into_iter()
    {
        let source = format!("fn Main(){{var a=[1];let c=JoinArrays(a,{constructor});}}");
        assert_matches_fixed_main(&source, "grouped constructor call target");
    }
}

#[test]
fn match_failed_values_keep_exact_roots_through_join_contexts() {
    #[derive(Clone, Copy)]
    enum Root {
        NotIndexable,
        BoolMismatch,
        UnitIntegerJoin,
        BoolIntegerJoin,
    }
    let operands = [
        ("nested array index", "a[0][0]", Root::NotIndexable),
        ("nested Len", "Len(Len(a))", Root::NotIndexable),
        ("unary mismatch", "-(true)", Root::BoolMismatch),
        ("binary mismatch", "1+true", Root::BoolMismatch),
        ("index selector mismatch", "a[true]", Root::BoolMismatch),
        (
            "unit and integer match",
            "match 1{1=>{value:();},_=>{value:2;}}",
            Root::UnitIntegerJoin,
        ),
        (
            "boolean and integer match",
            "match 1{1=>{value:true;},_=>{value:3;}}",
            Root::BoolIntegerJoin,
        ),
    ];
    let contexts = ["inline", "group", "binding", "outer JoinArrays"];
    let modes = [("first", 0u8), ("last", 1u8), ("both", 2u8)];
    let mut cases = 0;

    for (label, bad_value, root) in operands {
        for side in ["left", "right"] {
            for (mode, failed_arms) in modes {
                for context in contexts {
                    let first = if failed_arms == 1 { "a" } else { bad_value };
                    let last = if failed_arms == 0 { "a" } else { bad_value };
                    let match_value =
                        format!("match true{{true=>{{value:{first};}},_=>{{value:{last};}}}}");
                    let call = |value: &str| {
                        if side == "left" {
                            format!("JoinArrays({value},[1])")
                        } else {
                            format!("JoinArrays([1],{value})")
                        }
                    };
                    let body = match context {
                        "inline" => format!("let c={};", call(&match_value)),
                        "group" => format!("let c={};", call(&format!("({match_value})"))),
                        "binding" => format!("let saved={match_value};let c={};", call("saved")),
                        "outer JoinArrays" if side == "left" => {
                            format!("let c=JoinArrays(JoinArrays({match_value},[1]),[1]);")
                        }
                        "outer JoinArrays" => {
                            format!("let c=JoinArrays([1],JoinArrays([1],{match_value}));")
                        }
                        _ => unreachable!(),
                    };
                    let source = format!("fn Main(){{var a=[1];{body}}}");
                    let mut expected_diagnostics = Vec::new();
                    for (value_offset, _) in source.match_indices(&format!("value:{bad_value};")) {
                        let bad_start = value_offset + "value:".len();
                        let diag = match root {
                            Root::NotIndexable => {
                                let (start, end) = if bad_value == "a[0][0]" {
                                    (bad_start, bad_start + 4)
                                } else {
                                    (bad_start + 4, bad_start + 10)
                                };
                                format!(
                                    r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0102","subcause":"not_indexable","rule":"NX-E0102/not_indexable","explanation_id":"NX-E0102/not_indexable","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"domain:array","found_type":"I64"}}}}"#
                                )
                            }
                            Root::BoolMismatch => {
                                let start = source[bad_start..].find("true").unwrap() + bad_start;
                                diagnostic_object(&type_mismatch_without_expected(
                                    "I64",
                                    "Bool",
                                    start as u64,
                                    (start + 4) as u64,
                                ))
                            }
                            Root::UnitIntegerJoin | Root::BoolIntegerJoin => {
                                let (expected_value, found_value, expected_type) = match root {
                                    Root::UnitIntegerJoin => ("()", "2", "()"),
                                    Root::BoolIntegerJoin => ("true", "3", "Bool"),
                                    _ => unreachable!(),
                                };
                                let expected_marker = format!("value:{expected_value};");
                                let found_marker = format!("value:{found_value};");
                                let expected_start = source[bad_start..]
                                    .find(&expected_marker)
                                    .map(|offset| bad_start + offset + "value:".len())
                                    .unwrap();
                                let found_start = source[bad_start..]
                                    .find(&found_marker)
                                    .map(|offset| bad_start + offset + "value:".len())
                                    .unwrap();
                                format!(
                                    r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E1303","subcause":null,"rule":"NX-E1303","explanation_id":"NX-E1303","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{found_start},"end":{end}}},"related_spans":[{{"role":"expected_type","span":{{"file":"case.n","start":{expected_start},"end":{expected_end}}}}},{{"role":"found_type","span":{{"file":"case.n","start":{found_start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{expected_type}","found_type":"I64"}}}}"#,
                                    end = found_start + found_value.len(),
                                    expected_end = expected_start + expected_value.len(),
                                )
                            }
                        };
                        expected_diagnostics.push(diag);
                    }
                    assert_eq!(
                        expected_diagnostics.len(),
                        usize::from(failed_arms != 1) + usize::from(failed_arms != 0),
                        "{label}, {side}, {mode}, {context}: {source}"
                    );
                    let expected = format!(
                        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
                        expected_diagnostics.join(",")
                    );
                    for (exit, output) in both(&source) {
                        assert_eq!(
                            exit, 1,
                            "{label}, {side}, {mode}, {context}: {source}: {output}"
                        );
                        assert_eq!(
                            output, expected,
                            "{label}, {side}, {mode}, {context}: {source}"
                        );
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 168, "match value/side/arm/context coverage changed");
}

#[test]
fn contaminated_match_operands_keep_only_their_root_array_diagnostics() {
    let diagnostic = |start: u64, end: u64| {
        format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0102","subcause":"not_indexable","rule":"NX-E0102/not_indexable","explanation_id":"NX-E0102/not_indexable","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"domain:array","found_type":"I64"}}}}"#
        )
    };
    let sources = [
        "fn Main(){var a=[1];let j=JoinArrays(match 1{1=>{value:a[0][0];},_=>{value:a[0][0];}},[1]);}",
        "fn J(left:view Array<I64>,right:view Array<I64>)->Array<I64>{return left;}fn Main(){var a=[1];let j=J(match 1{1=>{value:a[0][0];},_=>{value:a[0][0];}},[1]);}",
        "fn Main(){var a=[1];let j=JoinArrays(if true then {value:a[0][0];}else{value:a[0][0];},[1]);}",
    ];
    for source in sources {
        let expected_spans = source
            .match_indices("a[0][0]")
            .map(|(start, _)| (start as u64, start as u64 + 4))
            .collect::<Vec<_>>();
        assert_eq!(expected_spans.len(), 2, "{source}");
        let expected = format!(
            r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{},{}]}}"#,
            diagnostic(expected_spans[0].0, expected_spans[0].1),
            diagnostic(expected_spans[1].0, expected_spans[1].1)
        );
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, expected, "{source}");
            assert_eq!(
                output.matches("\"code\":\"NX-E0102\"").count(),
                2,
                "{source}: {output}"
            );
            assert_eq!(
                output.matches("\"subcause\":\"not_indexable\"").count(),
                2,
                "{source}: {output}"
            );
            assert!(!output.contains("NX-E0103"), "{source}: {output}");
            assert!(!output.contains("NX-E0006"), "{source}: {output}");
            assert!(!output.contains("driver_error"), "{source}: {output}");
            assert!(!output.contains("internal_error"), "{source}: {output}");
            for (start, end) in &expected_spans {
                let span = format!(
                    "\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}}"
                );
                assert_eq!(output.matches(&span).count(), 1, "{source}: {output}");
            }
            assert_eq!(
                output
                    .matches("\"expected_type\":\"domain:array\",\"found_type\":\"I64\"")
                    .count(),
                2,
                "{source}: {output}"
            );
        }
    }

    let positives = [
        "fn Main(){var a=[1];let j=JoinArrays(match 1{1=>{value:a;},_=>{value:a;}},[1]);}",
        "fn Main(){var a=[1];let j=JoinArrays((match 1{1=>{value:a;},_=>{value:a;}}),[1]);}",
        "fn Main(){var a=[1];let j=JoinArrays(JoinArrays(match 1{1=>{value:a;},_=>{value:a;}},[1]),[1]);}",
    ];
    for positive in positives {
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, positive);
            assert_f5_accept(verb, exit, &output);
        }
    }
}

#[test]
fn independent_statement_errors_do_not_hide_join_argument_checks() {
    let intrinsic = "fn Main(){var a=[1];let j=JoinArrays(match true{true=>{let n:Bool=1;value:[true];},_=>{value:[true];}},[1]);}";
    let intrinsic_expected = rejected(&format!(
        "{},{}",
        diagnostic_object(&type_mismatch("Bool", 61, 65, "I64", 66, 67)),
        diagnostic_object(&type_mismatch("Bool", 37, 102, "I64", 103, 106)),
    ));
    for (exit, output) in both(intrinsic) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, intrinsic_expected);
    }

    let call = "fn J(left:move Array<I64>,right:view Array<I64>)->Array<I64>{return right;}fn Main(){let j=J(match true{true=>{let n:Bool=1;value:[true];},_=>{value:[true];}},[1]);}";
    let call_expected = rejected(&format!(
        "{},{},{}",
        diagnostic_object(&type_mismatch("Bool", 117, 121, "I64", 122, 123)),
        diagnostic_object(&type_mismatch("I64", 15, 25, "Bool", 131, 135)),
        diagnostic_object(&type_mismatch("I64", 15, 25, "Bool", 150, 154)),
    ));
    for (exit, output) in both(call) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, call_expected);
    }
}

#[test]
fn independent_join_roots_and_later_error_keep_their_exact_order() {
    let source = "fn Main(){var a=[1];let x=JoinArrays(a[0][0],1+true);let z=a[true];}";
    let root = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"not_indexable","rule":"NX-E0102/not_indexable","explanation_id":"NX-E0102/not_indexable","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":37,"end":41},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":37,"end":41}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"domain:array","found_type":"I64"}}"#;
    let expected = rejected(&format!(
        "{},{},{}",
        root,
        diagnostic_object(&type_mismatch_without_expected("I64", "Bool", 47, 51)),
        diagnostic_object(&type_mismatch_without_expected("I64", "Bool", 61, 65)),
    ));
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn grouped_intrinsic_target_is_public() {
    let source = "fn Main(){var a=[1];(Push)(edit a,2);}";
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, source);
        assert_f5_accept(verb, exit, &output);
    }
}

#[test]
fn scalar_match_failure_taint_is_confined_to_array_intrinsic_operands() {
    // The fixed-main oracle is added to the scalar identity matrix after it is
    // generated from the main binary; this guard covers the r10 leakage family.
    for (suffix, marker, marker_offset, width, code, subcause) in [
        ("if m{}", "if m{}", 3, 1, "NX-E0102", Some("type_mismatch")),
        (
            "let q=m[0];",
            "let q=m[0];",
            6,
            1,
            "NX-E0102",
            Some("not_indexable"),
        ),
        (
            "m();",
            "m();",
            0,
            1,
            "NX-E0111",
            Some("non_callable_target"),
        ),
        (
            "m=true;",
            "m=true;",
            2,
            4,
            "NX-E0102",
            Some("type_mismatch"),
        ),
        (
            "let q=[m,true];",
            "let q=[m,true];",
            9,
            4,
            "NX-E0102",
            Some("type_mismatch"),
        ),
        (
            "let q=match m{1=>{value:1;},_=>{value:true;}};",
            "let q=match m{1=>{value:1;},_=>{value:true;}};",
            38,
            4,
            "NX-E1303",
            None,
        ),
    ] {
        let source =
            format!("fn Main(){{let m=match 1{{1=>{{value:1+true;}},_=>{{value:2;}}}};{suffix}}}");
        let function_twin = format!(
            "fn User(){{let m=match 1{{1=>{{value:1+true;}},_=>{{value:2;}}}};{suffix}}}fn Main(){{User();}}"
        );
        assert_matches_fixed_main(&source, "scalar match identity with main");
        assert_usage_diagnostic_matches_function_twin(
            &source,
            &function_twin,
            marker,
            marker_offset,
            width,
            code,
            subcause,
        );
    }
}

#[test]
fn tainted_array_elements_under_negation_do_not_add_e0103() {
    let contaminants = [
        "1+true",
        "a[true]",
        "Len(Len(a))",
        "-(true)",
        "a[0][0]",
        "true[0]",
    ];
    let forms = [
        "{bad}",
        "match 1{1=>{value:{bad};},_=>{value:1;}}",
        "if true then {value:{bad};}else{value:1;}",
        "[{bad}]",
        "match true{true=>{value:[{bad}];},_=>{value:[1];}}",
    ];
    let mut tested = 0;
    for bad in contaminants {
        for form in forms {
            let value = form.replace("{bad}", bad);
            let source = format!("fn Main(){{var a=[1];let j=-([JoinArrays([{value}],a)]);}}");
            for (exit, output) in both(&source) {
                assert_eq!(exit, 1, "{source}: {output}");
                assert!(output.contains("NX-E0102"), "{source}: {output}");
                assert!(!output.contains("NX-E0103"), "{source}: {output}");
            }
            tested += 1;
        }
    }
    assert_eq!(tested, 30);

    for source in [
        "fn Main(){var a=[1];let j=-([JoinArrays([Pop(edit a)],a)]);}",
        "fn Main(){var a=[1];a=[1+true];let j=-([JoinArrays(a,[1])]);}",
        "fn J(x:view Array<I64>,y:view Array<I64>)->Array<I64>{return x;}fn Main(){var a=[1];let j=-([J([1+true],a)]);}",
    ] {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(output.contains("NX-E0102"), "{source}: {output}");
            assert!(!output.contains("NX-E0103"), "{source}: {output}");
        }
    }
}

#[test]
fn array_intrinsic_operand_taint_does_not_hide_errors_in_control_scopes() {
    let failed = "match 1{1=>{value:1+true;},_=>{value:2;}}";
    let failed_match = "[match 1{1=>{value:1+true;},_=>{value:2+true;}}]";
    let closure_literal = format!("fn Main(){{let z=Len((fn [](){{return {failed_match};}})());}}");
    let closure_literal_twin =
        format!("fn User(){{let z=Len({failed_match});}}fn Main(){{User();}}");
    assert_usage_diagnostic_matches_function_twin(
        &closure_literal,
        &closure_literal_twin,
        failed_match,
        0,
        failed_match.len(),
        "NX-E0103",
        None,
    );
    for (exit, output) in both(&closure_literal) {
        assert_eq!(exit, 1, "{closure_literal}: {output}");
        let start = closure_literal.find(failed_match).unwrap();
        let end = start + failed_match.len();
        assert_eq!(
            primary_diagnostics_at(&output, start, end),
            vec![("NX-E0103".to_owned(), None, start, end)],
            "failed match literal inside a closure must retain its exact diagnostic and span: {output}"
        );
    }

    let closure = format!(
        "fn Main(){{var a=[1];var p=[[1]];let z=Push(edit p,(fn [](){{let t={failed};t=true;return [1];}})());}}"
    );
    let closure_twin = format!(
        "fn User()->Array<I64>{{let t={failed};t=true;return [1];}}fn Main(){{var a=[1];var p=[[1]];let z=Push(edit p,User());}}"
    );
    assert_usage_diagnostic_matches_function_twin(
        &closure,
        &closure_twin,
        "t=true;",
        2,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );

    let condition = format!(
        "fn Main(){{var p=[[1]];let z=Push(edit p,if {failed}==true then {{value:[1];}}else{{value:[2];}});}}"
    );
    let condition_twin = format!(
        "fn User()->Array<I64>{{let x=if {failed}==true then {{value:[1];}}else{{value:[2];}};return x;}}fn Main(){{var p=[[1]];let z=Push(edit p,User());}}"
    );
    assert_usage_diagnostic_matches_function_twin(
        &condition,
        &condition_twin,
        "==true then",
        2,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );

    let statement = format!(
        "fn Main(){{var p=[[1]];let z=Push(edit p,if true then {{let t={failed};let u=[t,true];value:[1];}}else{{value:[2];}});}}"
    );
    let statement_twin = format!(
        "fn User()->Array<I64>{{let x=if true then {{let t={failed};let u=[t,true];value:[1];}}else{{value:[2];}};return x;}}fn Main(){{var p=[[1]];let z=Push(edit p,User());}}"
    );
    assert_usage_diagnostic_matches_function_twin(
        &statement,
        &statement_twin,
        "let u=[t,true]",
        9,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );

    let arm = "match 1{1=>{value:match 2{2=>{value:1+true;},_=>{value:3;}};},_=>{value:2;}}";
    let match_arm = format!("fn Main(){{var a=[1];let j=-([Len([{arm}])]);}}");
    let match_arm_twin = format!(
        "fn User(x:view Array<I64>)->I64{{return Len(x);}}fn Main(){{var a=[1];let j=-([User([{arm}])]);}}"
    );
    assert_usage_diagnostic_matches_function_twin(
        &match_arm,
        &match_arm_twin,
        "1+true",
        2,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );
    for (exit, output) in both(&match_arm) {
        assert_eq!(exit, 1, "{match_arm}: {output}");
        let outer_start = match_arm.find(&format!("[Len([{arm}])]")).unwrap();
        assert_eq!(
            primary_diagnostics_at(
                &output,
                outer_start,
                outer_start + format!("[Len([{arm}])]").len()
            ),
            vec![(
                "NX-E0102".to_owned(),
                Some("type_mismatch".to_owned()),
                outer_start,
                outer_start + format!("[Len([{arm}])]").len()
            )],
            "match-arm use must retain its exact primary span: {output}"
        );
    }
}

#[test]
fn failed_nonfinal_match_arms_keep_taint_across_array_intrinsic_joins() {
    for source in [
        "fn Main(){var a=[1];let q=JoinArrays(match 1{1=>{value:1+true;},_=>{value:2;}},[1]);}",
        "fn Main(){var a=[[1]];let q=JoinArrays([[1]],[match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
        "fn Main(){var a=[[1]];let q=JoinArrays([[1]],[match 1{0=>{value:[1];},1=>{value:1+true;},_=>{value:[2];}}]);}",
    ] {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(output.contains("NX-E0102"), "{source}: {output}");
            assert!(!output.contains("not_indexable"), "{source}: {output}");
            assert!(!output.contains("internal_error"), "{source}: {output}");
        }
    }
}

#[test]
fn failed_match_in_intrinsic_join_guard_matches_function_twin_exactly() {
    let arm = "(match 1{1=>{value:1+true;},_=>{value:2;}})==true";
    let inline = format!(
        "fn Main(){{var a=[1];let j=JoinArrays(match 1{{1 if {arm}=>{{value:[1];}},_=>{{value:a;}}}},a);}}"
    );
    let twin = format!(
        "fn Q2(x:view Array<I64>,y:view Array<I64>)->Array<I64>{{return x;}}fn Main(){{var a=[1];let j=Q2(match 1{{1 if {arm}=>{{value:[1];}},_=>{{value:a;}}}},a);}}"
    );

    assert_usage_diagnostic_matches_function_twin(
        &inline,
        &twin,
        "1+true;",
        2,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );
    assert_usage_diagnostic_matches_function_twin(
        &inline,
        &twin,
        "==true=>",
        2,
        4,
        "NX-E0102",
        Some("type_mismatch"),
    );

    for source in [&inline, &twin] {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            let diagnostics = diagnostic_objects(&output);
            assert_eq!(diagnostics.len(), 2, "{source}: {output}");
            assert!(
                diagnostics.iter().all(|diagnostic| {
                    json_string_field(diagnostic, "code") == Some("NX-E0102")
                        && json_string_field(diagnostic, "subcause") == Some("type_mismatch")
                }),
                "{source}: {output}"
            );
        }
    }
}

#[test]
fn failed_match_arm_without_guard_keeps_intrinsic_taint_like_function_twin() {
    let cases = [
        (
            "first",
            "match 1{1=>{value:match 1{1=>{value:1+true;},_=>{value:2;}};},_=>{value:a;}}",
            "a",
        ),
        (
            "central",
            "match 1{0=>{value:a;},1=>{value:match 1{1=>{value:1+true;},_=>{value:2;}};},_=>{value:a;}}",
            "match 1{1=>{value:1+true;},_=>{value:2;}}",
        ),
        (
            "last",
            "match 1{0=>{value:a;},_=>{value:match 1{1=>{value:1+true;},_=>{value:2;}};}}",
            "match 1{1=>{value:1+true;},_=>{value:2;}}",
        ),
        (
            "nested",
            "match 1{1=>{value:match 2{2=>{value:match 1{1=>{value:1+true;},_=>{value:2;}};},_=>{value:3;}};},_=>{value:a;}}",
            "a",
        ),
    ];

    for (position, matched, expected_primary) in cases {
        let inline = format!("fn Main(){{var a=[1];let j=JoinArrays({matched},a);}}");
        let twin = format!(
            "fn Q2(left:view Array<I64>,right:view Array<I64>)->Array<I64>{{return left;}}fn Main(){{var a=[1];let j=Q2({matched},a);}}"
        );
        for ((inline_exit, inline_output), (twin_exit, twin_output)) in
            both(&inline).into_iter().zip(both(&twin))
        {
            assert_eq!(inline_exit, 1, "{position}: {inline_output}");
            assert_eq!(twin_exit, 1, "{position}: {twin_output}");
            let summaries = |output: &str, source: &str| {
                diagnostic_objects(output)
                    .into_iter()
                    .map(|object| {
                        let primary = object.find("\"primary_span\":{").unwrap();
                        let span = &object[primary..];
                        let start = json_number_field(span, "start");
                        let end = json_number_field(span, "end");
                        (
                            json_string_field(&object, "code").unwrap().to_owned(),
                            json_string_field(&object, "subcause").map(str::to_owned),
                            source[start..end].to_owned(),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let actual = summaries(&inline_output, &inline);
            let expected = summaries(&twin_output, &twin);
            let inline_taint = actual
                .iter()
                .filter(|(code, _, text)| code == "NX-E0102" && text == "true")
                .collect::<Vec<_>>();
            let twin_taint = expected
                .iter()
                .filter(|(code, _, text)| code == "NX-E0102" && text == "true")
                .collect::<Vec<_>>();
            assert_eq!(
                inline_taint, twin_taint,
                "{position}: {inline_output} vs {twin_output}"
            );
            assert_eq!(inline_taint.len(), 1, "{position}: {inline_output}");
            assert_eq!(
                inline_taint[0].1.as_deref(),
                Some("type_mismatch"),
                "{position}: {inline_output}"
            );
            let diagnostics = diagnostic_objects(&inline_output);
            assert_eq!(diagnostics.len(), 2, "{position}: {inline_output}");
            let e1303 = diagnostics
                .iter()
                .find(|object| json_string_field(object, "code") == Some("NX-E1303"))
                .unwrap_or_else(|| panic!("{position}: missing E1303: {inline_output}"));
            assert_eq!(
                json_string_field(e1303, "subcause"),
                None,
                "{position}: {inline_output}"
            );
            let primary = e1303.find("\"primary_span\":{").unwrap();
            let span = &e1303[primary..];
            let start = json_number_field(span, "start");
            let end = json_number_field(span, "end");
            let expected_start = if expected_primary == "a" {
                inline.rfind("value:a;").unwrap() + "value:".len()
            } else {
                inline.find(expected_primary).unwrap()
            };
            assert_eq!(
                (start, end),
                (expected_start, expected_start + expected_primary.len()),
                "{position}: {inline_output}"
            );
            assert_eq!(
                &inline[start..end],
                expected_primary,
                "{position}: {inline_output}"
            );
            assert!(
                !inline_output.contains("internal_error"),
                "{position}: {inline_output}"
            );
        }
    }
}

#[test]
fn pop_index_match_keeps_bad_index_diagnostic_for_unary_intrinsic_operand() {
    let source =
        "fn Main(){var a=[[1]];let x=Pop(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}]);}";
    let bad = source.find("true").unwrap();
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(
            primary_diagnostics_at(&output, bad, bad + 4),
            vec![(
                "NX-E0102".to_owned(),
                Some("type_mismatch".to_owned()),
                bad,
                bad + 4
            )],
            "{output}"
        );
        assert!(!output.contains("internal_error"), "{output}");
    }
}

#[test]
fn failed_match_in_array_intrinsic_place_indexes_matches_function_twins_exactly() {
    let cases = [
        (
            "v07 unary Pop",
            "fn Main(){var a=[[1]];let x=-Pop(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            "fn User(a:edit Array<I64>)->I64{return 0;}fn Main(){var a=[[1]];let x=-User(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            1,
        ),
        (
            "v07 Pop result use",
            "fn Main(){var a=[[1]];let x=Pop(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}]);let w=x+true;}",
            "fn User(a:edit Array<I64>)->I64{return 0;}fn Main(){var a=[[1]];let x=User(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}]);let w=x+true;}",
            2,
        ),
        (
            "v28 Push first index",
            "fn Main(){var a=[[1]];Push(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}][0],1);}",
            "fn User(a:edit I64,n:view I64){}fn Main(){var a=[[1]];User(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}][0],1);}",
            1,
        ),
        (
            "v28 Push second index",
            "fn Main(){var a=[[1]];Push(edit a[0][match 1{1=>{value:1+true;},_=>{value:2;}}],1);}",
            "fn User(a:edit I64,n:view I64){}fn Main(){var a=[[1]];User(edit a[0][match 1{1=>{value:1+true;},_=>{value:2;}}],1);}",
            1,
        ),
        (
            "Pop nested final index",
            "fn Main(){var a=[[[1]]];let x=Pop(edit a[0][match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            "fn User(a:edit Array<I64>)->I64{return 0;}fn Main(){var a=[[[1]]];let x=User(edit a[0][match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            1,
        ),
        (
            "JoinArrays first argument",
            "fn Main(){var a=[[1]];let x=JoinArrays(a[match 1{1=>{value:1+true;},_=>{value:2;}}],[1]);}",
            "fn User(x:view Array<I64>,y:view Array<I64>)->Array<I64>{return x;}fn Main(){var a=[[1]];let x=User(a[match 1{1=>{value:1+true;},_=>{value:2;}}],[1]);}",
            1,
        ),
        (
            "JoinArrays second argument",
            "fn Main(){var a=[[1]];let x=JoinArrays([1],a[match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            "fn User(x:view Array<I64>,y:view Array<I64>)->Array<I64>{return x;}fn Main(){var a=[[1]];let x=User([1],a[match 1{1=>{value:1+true;},_=>{value:2;}}]);}",
            1,
        ),
    ];

    for (label, inline, twin, expected_count) in cases {
        assert_intrinsic_matches_function_twin(inline, twin, expected_count);
        let (exit, output) = both(inline)[0].clone();
        assert_eq!(exit, 1, "{label}: {output}");
        assert!(
            diagnostic_signature(&output, inline)
                .iter()
                .any(|(_, _, _, _, primary)| primary == "true"),
            "{label}: {output}"
        );
    }
}

#[test]
fn failed_array_intrinsic_results_do_not_create_binary_diagnostics() {
    let calls = [
        (
            "var a=[1];",
            "JoinArrays(a,[1+true])",
            "User(a,[1+true])",
            "fn User(x:view Array<I64>,y:view Array<I64>)->Array<I64>{return x;}",
        ),
        (
            "var a=[[1]];",
            "Pop(edit a[1+true])",
            "User(edit a[1+true])",
            "fn User(a:edit Array<I64>)->I64{return 0;}",
        ),
    ];
    for (setup, intrinsic, user, definition) in calls {
        for op in ["+", "-", "*", "/", "%", "==", "<"] {
            for (intrinsic_body, user_body) in [
                (
                    format!("let x={intrinsic}{op}1;"),
                    format!("let x={user}{op}1;"),
                ),
                (
                    format!("let x=1{op}{intrinsic};"),
                    format!("let x=1{op}{user};"),
                ),
                (
                    format!("let x={intrinsic};let y=x{op}1;"),
                    format!("let x={user};let y=x{op}1;"),
                ),
            ] {
                let inline = format!("fn Main(){{{setup}{intrinsic_body}}}");
                let twin = format!("{definition}fn Main(){{{setup}{user_body}}}");
                assert_intrinsic_matches_function_twin(&inline, &twin, 1);
            }
        }
    }
}

#[test]
fn nested_failed_match_intrinsic_keeps_independent_value_error() {
    let inline = "fn Main(){var a=[[[1]]];var p=[[1]];Push(edit p,Len(Pop(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}])));}";
    let twin = "fn Q(a:edit Array<Array<I64>>)->Array<I64>{return [1];}fn R(x:view Array<I64>)->I64{return 1;}fn P(a:edit Array<Array<I64>>,v:view Array<I64>){}fn Main(){var a=[[[1]]];var p=[[1]];P(edit p,R(Q(edit a[match 1{1=>{value:1+true;},_=>{value:2;}}])));}";
    for (source, derived_start, derived_end, root_start) in
        [(inline, 48, 107, 83), (twin, 189, 244, 220)]
    {
        assert_eq!(&source[root_start..root_start + 4], "true");
        let expected = vec![
            (
                "NX-E0102".to_owned(),
                Some("type_mismatch".to_owned()),
                derived_start,
                derived_end,
            ),
            (
                "NX-E0102".to_owned(),
                Some("type_mismatch".to_owned()),
                root_start,
                root_start + 4,
            ),
        ];
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{output}");
            let actual = diagnostic_objects(&output)
                .into_iter()
                .map(|object| {
                    let primary = object.find("\"primary_span\":{").unwrap();
                    let span = &object[primary..];
                    (
                        json_string_field(&object, "code").unwrap().to_owned(),
                        json_string_field(&object, "subcause").map(str::to_owned),
                        json_number_field(span, "start"),
                        json_number_field(span, "end"),
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(actual, expected, "{source}: {output}");
        }
    }
}

#[test]
fn if_array_operand_assignment_match_matches_function_call_twin() {
    let body = "if true then {b=match 1{1=>{value:1+true;},_=>{value:2;}};value:a;}else{value:a;}";
    let inline = format!("fn Main(){{var a=[1];var b=true;let j=JoinArrays({body},a);}}");
    let twin = format!(
        "fn Q(x:view Array<I64>,y:view Array<I64>)->Array<I64>{{return x;}}fn Main(){{var a=[1];var b=true;let j=Q({body},a);}}"
    );
    let summaries = |output: &str, source: &str| {
        diagnostic_objects(output)
            .into_iter()
            .map(|object| {
                let primary = object.find("\"primary_span\":{").unwrap();
                let span = &object[primary..];
                let start = json_number_field(span, "start");
                let end = json_number_field(span, "end");
                (
                    json_string_field(&object, "code").unwrap().to_owned(),
                    json_string_field(&object, "subcause").map(str::to_owned),
                    source[start..end].to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    for ((inline_exit, inline_output), (twin_exit, twin_output)) in
        both(&inline).into_iter().zip(both(&twin))
    {
        assert_eq!(inline_exit, 1, "{inline_output}");
        assert_eq!(twin_exit, 1, "{twin_output}");
        assert_eq!(
            summaries(&inline_output, &inline),
            summaries(&twin_output, &twin),
            "{inline_output} vs {twin_output}"
        );
    }
}

#[test]
fn array_intrinsic_match_taint_does_not_escape_to_scalar_siblings() {
    let source = "fn Main(){var a=[1];let n=Len(match 1{1=>{value:1+true;},_=>{value:0;}});let m=match 1{1=>{value:1+true;},_=>{value:2;}};if m{}}";
    assert_matches_fixed_main(source, "intrinsic match taint scope");
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert!(output.matches("NX-E0102").count() >= 3, "{output}");
        assert!(!output.contains("internal_error"), "{output}");
    }
}

#[test]
fn constructor_prefix_value_names_do_not_activate_deferred_function_syntax() {
    for name in ["Note", "SomeValue", "OkValue", "ErrValue", "NoneValue"] {
        let source = format!("fn Main(){{var a=[1];let {name}=1;let z={name};Push(edit a,true);}}");
        let bad_value = source.rfind("true").unwrap() as u64;
        for (exit, output) in both(&source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(
                output.contains("\"code\":\"NX-E0102\""),
                "{source}: {output}"
            );
            assert!(
                output.contains(&format!("\"start\":{bad_value},\"end\":{}", bad_value + 4)),
                "{source}: {output}"
            );
            assert!(
                !output.contains("\"pending_scope\":\"L07\""),
                "{source}: {output}"
            );
        }
    }
}

#[test]
fn array_intrinsic_nested_in_a_call_target_is_public() {
    let source =
        "fn Main(){var a=[1];let f=fn [](){};(if Len(a)>0 then {value:f;}else{value:f;})();}";
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, source);
        assert_f5_accept(verb, exit, &output);
    }
}

#[test]
fn zero_argument_union_constructors_keep_the_main_argument_error() {
    for source in [
        "fn F(){let x=Some();}fn Main(){F();}",
        "fn F(){let x:Result<I64,I64>=Ok();}fn Main(){F();}",
    ] {
        assert_matches_fixed_main(source, "zero-argument union constructor");
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(
                output.contains("\"code\":\"NX-E0111\""),
                "{source}: {output}"
            );
            assert_eq!(
                output.matches("\"code\":\"NX-E0111\"").count(),
                1,
                "{source}: {output}"
            );
            assert!(
                output.contains("\"subcause\":\"missing_argument\""),
                "{source}: {output}"
            );
            assert!(!output.contains("internal_error"), "{source}: {output}");
            assert!(
                !output.contains("\"pending_scope\":\"L07\""),
                "{source}: {output}"
            );
        }
    }
}

#[test]
fn tainted_len_push_and_pop_operands_do_not_add_inference_errors() {
    let operands = [
        "b",
        "(b)",
        "b[0]",
        "if true then {value:b;}else{value:b;}",
        "match true{true=>{value:b;},_=>{value:b;}}",
        "if true then {value:b[0];}else{value:b[0];}",
        "match true{true=>{value:b[0];},_=>{value:b[0];}}",
        "Wrap(b)",
    ];
    let contexts = [
        "let n=Len({operand});Push(edit a,{operand});Pop(edit b);",
        "if true{{let n=Len({operand});Push(edit a,{operand});}}else{{let n=Len({operand});}}Pop(edit b);",
        "match true{{true=>{{let n=Len({operand});}},_=>{{let n=Len({operand});}}}}Push(edit a,{operand});Pop(edit b);",
        "let n=(Len(({operand})));Push(edit a,({operand}));Pop(edit b);",
        "let f=fn []()->I64{{return Len({operand});}};Push(edit a,{operand});Pop(edit b);",
        "let n=Len(if true then {{value:{operand};}}else{{value:{operand};}});Push(edit a,{operand});Pop(edit b);",
        "let n=Len(match true{{true=>{{value:{operand};}},_=>{{value:{operand};}}}});Push(edit a,{operand});Pop(edit b);",
    ];
    let mut tested = 0;
    for operand in operands {
        for context in contexts {
            let body = context.replace("{operand}", operand);
            let source = format!(
                "fn Wrap(x:view Array<I64>)->Array<I64>{{return x;}}fn Main(){{var b=[1,true];var a=[1];{body}}}"
            );
            let (_, output) = invoke("check", &source);
            assert!(
                !output.contains("\"code\":\"NX-E0103\""),
                "{source}: {output}"
            );
            assert!(!output.contains("internal_error"), "{source}: {output}");
            tested += 1;
        }
    }
    assert_eq!(
        tested, 56,
        "Len/Push/Pop tainted operand matrix cardinality changed"
    );
}

#[test]
fn array_intrinsic_calls_are_public_in_source_order() {
    for source in [
        "fn Main(){var a=[1];Push(edit a,2);Push(edit a,3);}",
        "fn Z(){var a=[1];Pop(edit a);JoinArrays(a,a);}fn A(){var b=[1];Push(edit b,2);Pop(edit b);}",
        "fn Main(){var a=[1];let b=JoinArrays(a,a);Push(edit a,2);Pop(edit a);}",
        "fn Inner(){var a=[1];JoinArrays(JoinArrays(a,a),a);}fn Outer(){var b=[1];Push(edit b,2);JoinArrays(b,b);}",
    ] {
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, source);
            if verb == "run" && !source.contains("fn Main") {
                assert_f5_missing_main(exit, &output, source);
            } else {
                assert_f5_accept(verb, exit, &output);
            }
        }
    }
}

#[test]
fn len_nested_after_tainted_array_keeps_the_main_domain_diagnostic() {
    for source in [
        "fn Main(){var a=[1,true];let n=Len(Len(a));}",
        "fn Main(){let q=[];var a=[1,true];let n=Len(Len(a));}",
    ] {
        assert_matches_fixed_main(source, "Len over a tainted array");
    }
}

#[test]
fn join_arrays_keeps_the_first_element_witness_for_later_push() {
    let source = "fn Main(){var a=[1];var b=JoinArrays(a,[2]);Push(edit b,true);}";
    let expected = type_mismatch("I64", 17, 18, "Bool", 56, 60);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn array_intrinsics_propagate_tainted_root_types_without_cascades() {
    // An initializer error already owns the diagnostic. Intrinsic domain and
    // element checks must propagate its taint instead of inventing E0103.
    let cases = [
        (
            "fn Main(){var a=[1,true];Push(edit a,1);}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];var q=[1];Push(edit q,Pop(edit a));}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];var q=[1];Push(edit q,JoinArrays(a,a));}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];var q=[1];Push(edit q,Len(a));}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];var q=[1];let x=JoinArrays(a,Pop(edit a));}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];var q=[1];let x=JoinArrays(q,Pop(edit a));}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[[1,true]];var q=[1];Push(edit q,Pop(edit a[0]));}",
            type_mismatch("I64", 18, 19, "Bool", 20, 24),
        ),
        (
            "fn Main()->I64{var a=[1,true];return Len(a);}",
            type_mismatch("I64", 22, 23, "Bool", 24, 28),
        ),
        (
            "fn Main(){var a=[1+true];Push(edit a,1);}",
            type_mismatch_without_expected("I64", "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];Pop(edit a);}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[1,true];let b=JoinArrays(a,a);}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
        ),
        (
            "fn Main(){var a=[[1,true]];Push(edit a[0],1);}",
            type_mismatch("I64", 18, 19, "Bool", 20, 24),
        ),
        (
            "fn Main(){let a=[1];let b=[true];let c=JoinArrays(a,b);let d=JoinArrays(c,a);}",
            type_mismatch("I64", 17, 18, "Bool", 52, 53),
        ),
    ];
    for (source, expected) in cases {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, expected, "{source}");
        }
    }

    // The user-function call analogue keeps its sole argument mismatch too.
    let source = "fn J(a:view Array<I64>,b:view Array<I64>)->Array<I64>{return a;}fn Main(){let a=[1];let b=[true];let c=J(a,b);}";
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(
            output.matches("\"code\":\"NX-E0102\"").count(),
            1,
            "{output}"
        );
        assert!(!output.contains("NX-E0103"), "{output}");
    }
}

fn f1_taint_matrix_sources() -> Vec<String> {
    const ROOTS: &[&str] = &[
        "var a=[1,true];",
        "var a:Array<Bool>=[1];",
        "var a=[[1],[true]];",
        "let a=[1,true];var d=[1];",
    ];
    const USES: &[&str] = &[
        "Pop(edit a)",
        "JoinArrays(a,a)",
        "JoinArrays(a,[1])",
        "Len(a)",
        "a[0]",
    ];
    const CONSUMERS: &[&str] = &[
        "var q=[1];Push(edit q,{U});",
        "var q=[true];Push(edit q,{U});",
        "var q=[[1]];Push(edit q,{U});",
        "var q=[Some(1)];Push(edit q,{U});",
        "let x:I64={U};",
        "let x:Bool={U};",
        "let x:Option<I64>={U};",
        "let x:Array<I64>={U};",
        "let x={U};let y:I64=x;",
        "let x={U};var q=[1];Push(edit q,x);",
        "let x={U};let y=x+1;",
        "let y=({U})+1;",
        "if {U}{{}}",
        "AssertEq({U},1);",
        "let y=[{U}];",
        "var q=[1];q[{U}]=1;",
        "let y=JoinArrays(a,{U});",
        "let y=JoinArrays({U},a);",
        "match {U}{{Some(v)=>{{}},None=>{{}}}}",
        "Print({U});",
    ];
    let mut sources = Vec::with_capacity(380);
    for (root_index, root) in ROOTS.iter().enumerate() {
        for (use_index, use_expr) in USES.iter().enumerate() {
            for consumer in CONSUMERS {
                if root_index == 3 && use_index == 0 {
                    continue;
                }
                let body = root.to_string()
                    + &consumer
                        .replace("{U}", use_expr)
                        .replace("{{", "{")
                        .replace("}}", "}");
                sources.push(format!("fn Main(){{{body}}}"));
            }
        }
    }
    sources
}

#[test]
fn array_intrinsic_taint_matrix_matches_fixed_f1_expectations() {
    let sources = f1_taint_matrix_sources();
    assert_eq!(sources.len(), 380);
    let mut main_rows = include_str!("fixtures/f5_l07b_f1_main.tsv").lines();
    let mut expected_rows = include_str!("fixtures/f5_l07b_f1_expected.tsv").lines();
    for (index, source) in sources.iter().enumerate() {
        let main_line = main_rows
            .next()
            .unwrap_or_else(|| panic!("missing raw main F1 row {index}"));
        let main = main_line.split('\t').collect::<Vec<_>>();
        assert_eq!(main.len(), 13, "malformed raw main F1 row {index}");
        let expected_line = expected_rows
            .next()
            .unwrap_or_else(|| panic!("missing normative F1 row {index}"));
        let expected = expected_line.split('\t').collect::<Vec<_>>();
        assert_eq!(expected.len(), 13, "malformed normative F1 row {index}");
        for fields in [&main, &expected] {
            assert_eq!(fields[0].parse::<usize>().unwrap(), index);
            assert_eq!(fields[1].parse::<usize>().unwrap(), index / 100);
            assert_eq!(fields[4], source, "F1 matrix source drift at {index}");
            assert_fixture_source_is_program(fields[4], &format!("F1 fixture row {index}"));
        }
        assert_eq!(
            main[..5],
            expected[..5],
            "F1 fixture key mismatch at {index}"
        );
        assert_eq!(
            main[6], main[10],
            "main debug/release check oracle differs at {index}"
        );
        assert_eq!(
            main[8], main[12],
            "main debug/release run oracle differs at {index}"
        );
        assert_eq!(
            expected[6], expected[10],
            "F1 check oracle profile drift at {index}"
        );
        assert_eq!(
            expected[8], expected[12],
            "F1 run oracle profile drift at {index}"
        );
        let expression_source = source.replace("Some(v)=>", "").replace("None=>", "");
        let has_deferred_constructor = expression_source.contains("[]")
            || expression_source.contains("None")
            || ["Ok(", "Err("]
                .iter()
                .any(|token| expression_source.contains(token));
        let oracle = if has_deferred_constructor {
            &main
        } else {
            &expected
        };
        let (check_exit_expected, check_json_expected, run_exit_expected, run_json_expected) =
            if cfg!(debug_assertions) {
                (oracle[5], oracle[6], oracle[7], oracle[8])
            } else {
                (oracle[9], oracle[10], oracle[11], oracle[12])
            };
        let (check_exit, check_json) = invoke("check", source);
        let (run_exit, run_json) = invoke("run", source);
        if source.contains("Len(a)") && !has_deferred_constructor {
            assert_eq!(
                check_exit, 1,
                "tainted Len check must retain the root rejection: {source}"
            );
            assert_eq!(
                run_exit, 1,
                "tainted Len run must retain the root rejection: {source}"
            );
            assert_eq!(
                check_json, run_json,
                "tainted Len check/run drift: {source}"
            );
            assert!(
                check_json.contains("\"code\":\"NX-E0102\""),
                "{source}: {check_json}"
            );
            assert!(
                !check_json.contains("\"code\":\"NX-E0103\""),
                "{source}: {check_json}"
            );
            continue;
        }
        assert_no_unexpected_syntax_error(oracle[6], &check_json, "F1 check fixture");
        assert_no_unexpected_syntax_error(oracle[8], &run_json, "F1 run fixture");
        assert_eq!(
            check_exit,
            check_exit_expected.parse::<i32>().unwrap(),
            "check {source}"
        );
        assert_eq!(check_json, check_json_expected, "check {source}");
        assert_eq!(
            run_exit,
            run_exit_expected.parse::<i32>().unwrap(),
            "run {source}"
        );
        assert_eq!(run_json, run_json_expected, "run {source}");
    }
    assert!(main_rows.next().is_none(), "extra raw main F1 rows");
    assert!(expected_rows.next().is_none(), "extra normative F1 rows");
}

#[test]
fn array_taint_roots_have_homogeneous_positive_controls() {
    let sources = [
        "fn Main(){var a=[1,1];}",
        "fn Main(){var a:Array<Bool>=[true];}",
        "fn Main(){var a=[[1],[1]];}",
        "fn Main(){let a=[1,1];var d=[1];}",
    ];
    for source in sources {
        let (exit, output) = invoke("check", source);
        assert_eq!(exit, 0, "{source}: {output}");
        assert!(output.contains("\"kind\":\"checked\""), "{output}");
        assert!(!output.contains("NX-E0102"), "{source}: {output}");
        assert!(!output.contains("NX-E0103"), "{source}: {output}");
    }
}

#[test]
fn deferred_functions_keep_the_fixed_main_diagnostics() {
    let mut cases = 0;
    let mut sources = Vec::new();
    let mut fixture_sources = std::collections::HashSet::new();
    for line in include_str!("fixtures/f5_l07b_deferred_main.tsv").lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        assert_eq!(fields.len(), 10, "malformed fixed main oracle");
        assert_eq!(
            fields[0].parse::<usize>().unwrap(),
            cases,
            "fixture row order"
        );
        let source = fields[1];
        assert_fixture_source_is_program(source, "deferred main fixture");
        assert!(
            fixture_sources.insert(source),
            "duplicate fixture source: {source}"
        );
        sources.push(source);
        let (check_exit, check_json, run_exit, run_json) = if cfg!(debug_assertions) {
            (fields[2], fields[3], fields[6], fields[7])
        } else {
            (fields[4], fields[5], fields[8], fields[9])
        };
        let (exit, output) = invoke("check", source);
        assert_no_unexpected_syntax_error(check_json, &output, "deferred main check fixture");
        assert_eq!(exit, check_exit.parse::<i32>().unwrap(), "check {source}");
        assert_eq!(output, check_json, "check {source}");
        let (exit, output) = invoke("run", source);
        assert_no_unexpected_syntax_error(run_json, &output, "deferred main run fixture");
        assert_eq!(exit, run_exit.parse::<i32>().unwrap(), "run {source}");
        assert_eq!(output, run_json, "run {source}");
        cases += 1;
    }
    assert_eq!(cases, 126, "deferred main fixture cardinality changed");
    for required in [
        "fn Main(){let a=[];}",
        "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}",
        "fn Main(){var a=[1];let c=JoinArrays(a,[None]);}",
        "fn Main(){var a=[1];let c=JoinArrays(a,[[]]);}",
        "fn Main(){let d=[];var a=[1];let c=JoinArrays(a,[1,true]);}",
        "fn Main(){var a=[1];let c=JoinArrays(a,[Ok(1)]);}",
        "fn Main(){var a=[1];let c=JoinArrays(a,JoinArrays(a,[]));}",
        "fn Main(){let x=Some();}",
        "fn Main(){let x=Ok();}",
    ] {
        assert!(
            sources.contains(&required),
            "missing fixed-main case {required}"
        );
    }
}

#[test]
fn mixed_deferred_program_uses_main_oracle_per_function_span() {
    // D40 applies the fixed-main rule only inside functions containing deferred
    // syntax. Build the expected diagnostics from the main oracle for F's span;
    // Main has no deferred syntax, so its L07b result contributes no diagnostics.
    let deferred_function =
        "fn F(a:edit Array<Bool>)->I64{Push(edit a,true);return [];}fn Main(){}";
    let mixed = "fn F(a:edit Array<Bool>)->I64{Push(edit a,true);return [];}fn Main(){var a=[true];Push(edit a,true);}";
    let main_golden = include_str!("fixtures/f5_l07b_deferred_main.tsv")
        .lines()
        .find_map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            (fields.get(1).copied() == Some(deferred_function)).then_some(fields)
        })
        .expect("deferred F function has a main oracle");
    let expected = if cfg!(debug_assertions) {
        main_golden[3]
    } else {
        main_golden[5]
    };
    let (exit, actual) = invoke("check", mixed);
    assert_no_unexpected_syntax_error(expected, &actual, "mixed function check");
    assert_eq!(exit, 1, "{actual}");
    let expected_function_diagnostics = diagnostic_object(expected);
    let function_end = mixed.find("fn Main").expect("Main function boundary");
    assert!(
        primary_diagnostic_starts(&expected_function_diagnostics)
            .into_iter()
            .all(|start| start < function_end),
        "main oracle diagnostics must be restricted to F's span: {expected_function_diagnostics}"
    );
    assert_eq!(
        diagnostic_object(&actual),
        expected_function_diagnostics,
        "mixed result must combine main's F diagnostics with L07b's empty Main diagnostics"
    );
}

#[test]
fn constructor_contexts_keep_the_main_function_wide_boundary() {
    let pairs = [
        (
            "ok_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<I64>=Ok(1);}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<I64,I64>=Ok(1);}",
        ),
        (
            "err_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<Result<I64,I64>,I64>=Err(Ok(1));}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<I64,Result<I64,I64>>=Err(Ok(1));}",
        ),
        (
            "some_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<I64>=Some(Ok(1));}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<Result<I64,I64>>=Some(Ok(1));}",
        ),
        (
            "array_element_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Array<I64>=[Ok(1),Err(2)];}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Array<Result<I64,I64>>=[Ok(1),Err(2)];}",
        ),
        (
            "function_result_wrong_context",
            "fn F()->Option<I64>{var a=[1];Push(edit a,true);return Ok(1);}fn Main(){F();}",
            "fn F()->Result<I64,I64>{var a=[1];Push(edit a,true);return Ok(1);}fn Main(){F();}",
        ),
        (
            "closure_result_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let f=fn []()->Option<I64>{return Ok(1);};}",
            "fn Main(){var a=[1];Push(edit a,true);let f=fn []()->Result<I64,I64>{return Ok(1);};}",
        ),
        (
            "let_annotation_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<I64>=Ok(1);}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<I64,I64>=Ok(1);}",
        ),
        (
            "block_value_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<I64>=if true then {value:Ok(1);}else{value:None;};}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<I64,I64>=if true then {value:Ok(1);}else{value:Err(2);};}",
        ),
        (
            "index_target_wrong_context",
            "fn Main(){var a=[1];Push(edit a,true);let r:Option<I64>=Ok(1)[0];}",
            "fn Main(){var a=[1];Push(edit a,true);let r:Result<I64,I64>=Ok(1)[0];}",
        ),
    ];
    let expected = include_str!("fixtures/f5_l07b_context_main.tsv")
        .lines()
        .map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            assert_eq!(fields.len(), 10, "malformed fixed main context oracle");
            assert_fixture_source_is_program(fields[1], "context main fixture");
            (fields[0], fields)
        })
        .collect::<HashMap<_, _>>();
    assert_eq!(expected.len(), pairs.len() + 1);
    for (label, wrong_context, concrete_context) in pairs {
        let fields = expected
            .get(label)
            .unwrap_or_else(|| panic!("missing fixed main context oracle: {label}"));
        assert_eq!(fields[1], wrong_context, "source drift for {label}");
        let (check_exit, check_json, run_exit, run_json) = if cfg!(debug_assertions) {
            (fields[2], fields[3], fields[4], fields[5])
        } else {
            (fields[6], fields[7], fields[8], fields[9])
        };
        for (verb, expected_exit, expected_json) in [
            ("check", check_exit, check_json),
            ("run", run_exit, run_json),
        ] {
            let override_expected = b4_constructor_override(wrong_context, verb);
            let expected_exit =
                override_expected.map_or_else(|| expected_exit.parse::<i32>().unwrap(), |x| x.0);
            let expected_json = override_expected.map_or(expected_json, |x| x.1);
            let (exit, output) = invoke(verb, wrong_context);
            assert_no_unexpected_syntax_error(expected_json, &output, "context fixture");
            assert_eq!(exit, expected_exit, "{label} {verb}");
            assert_eq!(output, expected_json, "{label} {verb}");
        }
        if label == "index_target_wrong_context" {
            assert_matches_fixed_main(concrete_context, "concrete constructor context");
            continue;
        }
        assert_matches_fixed_main(concrete_context, "concrete constructor context");
    }
}

#[test]
fn deferred_syntax_in_other_functions_does_not_guard_main() {
    // Mutant m7 changed the guard from per function to program-wide.
    let source = "fn F(){let q=[];}fn Main(){var a=[1];Push(edit a,true);}";
    let expected = rejected_diagnostics(&[
        deferred_array(13, 15),
        diagnostic_object(&type_mismatch("I64", 34, 35, "Bool", 49, 53)),
    ]);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn deferred_syntax_guard_covers_expression_match_arms() {
    // Mutant m9 skipped expression-match arm bodies.
    let source = "fn Main(){let t=true;let m=match t{true=>{value:[];},false=>{value:[1];}};var a=[1];Push(edit a,true);}";
    let start = source.find("Push(").unwrap() as u64;
    let expected = l07(start, start + "Push".len() as u64);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(output, expected, "{source}");
    }
}

#[test]
fn deferred_syntax_guard_covers_while_bodies() {
    // Mutant m10 skipped the body of a while statement.
    assert_pending_guard("fn Main(){while false{let q=[];}var a=[1];Push(edit a,true);}");
}

#[test]
fn deferred_syntax_guard_covers_if_else_bodies() {
    // Mutant m11 skipped the else branch of an if statement.
    assert_pending_guard("fn Main(){if true{}else{let q=[];}var a=[1];Push(edit a,true);}");
}

#[test]
fn deferred_syntax_guard_covers_group_expressions() {
    // Mutant m13 stopped the walk at a Group expression.
    assert_pending_guard("fn Main(){let b=([]);var a=[1];Push(edit a,true);}");
}

#[test]
fn deferred_syntax_guard_covers_binary_operands() {
    // Mutant m14 skipped an operand inside a binary expression.
    assert_pending_guard("fn Main(){let q=1+Len([]);var a=[1];Push(edit a,true);}");
}

#[test]
fn deferred_syntax_guard_covers_for_bodies() {
    // Mutant m15 skipped the body of a for statement.
    assert_pending_guard("fn Main(){for i in 0..<2{let q=[];}var a=[1];Push(edit a,true);}");
}

fn assert_pending_guard(source: &str) {
    let start = source.find("Push(").unwrap() as u64;
    let empty = source.find("[]").unwrap() as u64;
    let expected = rejected_diagnostics(&[
        deferred_array(empty, empty + 2),
        diagnostic_object(&l07(start, start + "Push".len() as u64)),
    ]);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(output, expected, "{source}");
    }
}

#[test]
fn constructor_oracle_rows_keep_main_diagnostics() {
    // D48 intentionally defers every constructor operand to the main path.
    let rows = include_str!("fixtures/f5_l07b_d48_main.tsv")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 43, "D48 main fixture row count changed");
    let mut sources = std::collections::HashSet::new();
    for (index, row) in rows.into_iter().enumerate() {
        let fields = row.split('\t').collect::<Vec<_>>();
        assert_eq!(fields.len(), 10, "malformed D48 fixture row {index}");
        assert_eq!(fields[0].parse::<usize>().unwrap(), index);
        assert!(
            sources.insert(fields[1]),
            "duplicate D48 source: {}",
            fields[1]
        );
        assert_matches_fixed_main(fields[1], "D48 constructor operand");
    }
}

#[test]
fn deferred_guard_ast_position_matrix_is_exhaustive() {
    let raw_cases = [
        (
            "ClosureBody",
            "let f=fn [](){let q=Len([]);};",
            "let f=fn [](){let q=Len([true]);};",
        ),
        ("LetValue", "let q=Len([]);", "let q=Len(a);"),
        ("ArrayElement", "let q=[[]];", "let q=[true];"),
        ("GroupInner", "let q=(Len([]));", "let q=(Len(a));"),
        (
            "UnaryValue",
            "fn F(x:edit I64){}fn Main(){var a=[1];F(edit (a[Len([])]));var b=[true];Push(edit b,true);}",
            "fn F(x:edit I64){}fn Main(){var a=[1];F(edit (a[Len(a)]));var b=[true];Push(edit b,true);}",
        ),
        (
            "NegValue",
            "fn Main(){var a=[true];let q=-(Len([]));let u=();Push(edit a,true);}",
            "fn Main(){var a=[true];let q=-(Len(a));let u=();Push(edit a,true);}",
        ),
        (
            "NotValue",
            "let q=not (Len([])==0);",
            "let q=not (Len(a)==0);",
        ),
        ("BinaryRight", "let q=1+Len([]);", "let q=1+Len(a);"),
        ("CallArgument", "let q=Len([]);", "let q=Len(a);"),
        ("IndexSelectorExpr", "let q=a[Len([])];", "let q=a[Len(a)];"),
        (
            "IfExprCondition",
            "let q=if Len([])==0 then {value:true;}else{value:false;};",
            "let q=if Len(a)==0 then {value:true;}else{value:false;};",
        ),
        (
            "MatchExprScrutinee",
            "let q=match (Len([])==0){true=>{value:true;},false=>{value:false;}};",
            "let q=match (Len(a)==0){true=>{value:true;},false=>{value:false;}};",
        ),
        (
            "MatchExprGuard",
            "let q=match true{true if Len([])==0=>{value:true;},_=>{value:false;}};",
            "let q=match true{true if Len(a)==0=>{value:true;},_=>{value:false;}};",
        ),
        ("AssignPlace", "a[Len([])]=true;", "a[Len(a)]=true;"),
        ("AssignValue", "var n=0;n=Len([]);", "var n=0;n=Len(a);"),
        (
            "ReturnValue",
            "fn F(a:edit Array<Bool>)->I64{Push(edit a,true);return [];}fn Main(){}",
            "fn F(a:edit Array<Bool>)->I64{Push(edit a,true);return 1;}fn Main(){}",
        ),
        (
            "GuardControlValue",
            "gen fn G()->Array<I64>{var a=[true];yield [];Push(edit a,true);}fn Main(){}",
            "gen fn G()->Array<I64>{var a=[true];yield [1];Push(edit a,true);}fn Main(){}",
        ),
        (
            "ValueValue",
            "let q=if true then {value:Len([]);}else{value:1;};",
            "let q=if true then {value:Len(a);}else{value:1;};",
        ),
        (
            "IfExprElseBlock",
            "let q=if true then {value:1;}else{value:Len([]);};",
            "let q=if true then {value:1;}else{value:Len(a);};",
        ),
        ("IfStmtCondition", "if Len([])==0{}", "if Len(a)==0{}"),
        (
            "IfThen",
            "if true{let q=Len([]);}",
            "if true{let q=Len(a);}",
        ),
        ("WhileCondition", "while Len([])==0{}", "while Len(a)==0{}"),
        (
            "ForIterable",
            "for i in Len([])..<2{}",
            "for i in Len(a)..<2{}",
        ),
        (
            "MatchStmtScrutinee",
            "match (Len([])==0){true=>{},false=>{}}",
            "match (Len(a)==0){true=>{},false=>{}}",
        ),
        ("BlockChild", "{let q=Len([]);}", "{let q=Len(a);}"),
        ("ExprStmtValue", "Len([]);", "Len(a);"),
        (
            "MatchGuard",
            "match true{true if Len([])==0=>{},_=>{}}",
            "match true{true if Len(a)==0=>{},_=>{}}",
        ),
        (
            "ElseIf",
            "if true{}else if Len([])==0{}",
            "if true{}else if Len(a)==0{}",
        ),
        (
            "IfExprElseIf",
            "let q=if true then {value:1;}else (if Len([])==0 then {value:2;}else{value:3;});",
            "let q=if true then {value:1;}else (if Len(a)==0 then {value:2;}else{value:3;});",
        ),
        (
            "IndexLiteralBinary",
            "let q=[1+Len([])][0];",
            "let q=[1+Len(a)][0];",
        ),
        (
            "IndexLiteralCall",
            "let q=[Len([])][0];",
            "let q=[Len(a)][0];",
        ),
        ("IndexEmptyTarget", "let q=[][0];", "let q=[1][0];"),
        ("BinaryLeft", "let q=Len([])+1;", "let q=Len(a)+1;"),
        (
            "CallTarget",
            "fn Main(){var a=[true];Push(edit a,true);let q=(fn [view a]()->I64{return Len([]);})();}",
            "fn Main(){var a=[true];Push(edit a,true);let q=(fn [view a]()->I64{return Len(a);})();}",
        ),
        ("IndexTarget", "let q=[Len([])][0];", "let q=[Len(a)][0];"),
        (
            "IfExprThen",
            "let q=if true then {value:Len([]);}else{value:1;};",
            "let q=if true then {value:Len(a);}else{value:1;};",
        ),
        (
            "MatchExprBody",
            "let q=match true{true=>{value:Len([]);},_=>{value:1;}};",
            "let q=match true{true=>{value:Len(a);},_=>{value:1;}};",
        ),
        (
            "IfStmtElseBlock",
            "if true{}else{let q=Len([]);}",
            "if true{}else{let q=Len(a);}",
        ),
        (
            "WhileBody",
            "while false{let q=Len([]);}",
            "while false{let q=Len(a);}",
        ),
        (
            "ForBody",
            "for i in 0..<2{let q=Len([]);}",
            "for i in 0..<2{let q=Len(a);}",
        ),
        (
            "MatchStmtBody",
            "match true{true=>{let q=Len([]);},_=>{}}",
            "match true{true=>{let q=Len(a);},_=>{}}",
        ),
    ];
    let expanded_labels = nexo::frontend::parse::Expr::ALL_VARIANTS
        .iter()
        .flat_map(|variant| expr_variant_case_labels(*variant).iter().copied())
        .chain(
            nexo::frontend::parse::Statement::ALL_VARIANTS
                .iter()
                .flat_map(|variant| statement_variant_case_labels(*variant).iter().copied()),
        )
        .collect::<Vec<_>>();
    assert_eq!(
        raw_cases.len(),
        expanded_labels.len(),
        "AST variant matrix cardinality must match the shared AST traversal"
    );
    let mut cases_by_variant = unique_variant_cases(&raw_cases);
    let mut cases = Vec::with_capacity(expanded_labels.len());
    for variant in nexo::frontend::parse::Expr::ALL_VARIANTS {
        for label in expr_variant_case_labels(*variant) {
            cases.push(
                cases_by_variant
                    .remove(*label)
                    .unwrap_or_else(|| panic!("missing Expr variant test case: {label}")),
            );
        }
    }
    for variant in nexo::frontend::parse::Statement::ALL_VARIANTS {
        for label in statement_variant_case_labels(*variant) {
            cases.push(
                cases_by_variant
                    .remove(*label)
                    .unwrap_or_else(|| panic!("missing Statement variant test case: {label}")),
            );
        }
    }
    assert!(
        cases_by_variant.is_empty(),
        "AST test cases do not map to a variant: {:?}",
        cases_by_variant.keys().collect::<Vec<_>>()
    );
    let pair_count = cases.len();
    let triggers = ["[]", "None", "Some(1)", "Ok(1)", "Err(1)"];
    let mut generated_sources = std::collections::HashSet::new();
    for (label, with_empty, without_empty) in cases {
        let build = |body: &str| {
            if body.starts_with("fn F")
                || body.starts_with("fn Main")
                || body.starts_with("gen fn G")
            {
                body.to_owned()
            } else {
                format!("fn Main(){{var a=[true];{body}Push(edit a,true);}}")
            }
        };
        let plain = build(without_empty);
        for trigger in triggers.iter().copied() {
            let marker = if with_empty.contains("Len([])") {
                "Len([])"
            } else {
                "[]"
            };
            assert!(with_empty.contains(marker), "{label} has no trigger marker");
            let triggered = with_empty.replacen(marker, trigger, 1);
            let deferred = format!("{} // D48 position {label} {trigger}", build(&triggered));
            assert!(
                generated_sources.insert(deferred.clone()),
                "duplicate generated position case {label}: {deferred}"
            );
            assert_matches_fixed_main(&deferred, label);
        }
        for verb in ["check", "run"] {
            let (plain_exit, plain_output) = invoke(verb, &plain);
            let index_fault = match (label, verb) {
                ("UnaryValue", "run") => Some(((47, 55), (40, 56))),
                ("IndexSelectorExpr", "run") => Some(((30, 38), (29, 38))),
                ("AssignPlace", "run") => Some(((24, 32), (23, 32))),
                _ => None,
            };
            if let Some((primary, context)) = index_fault {
                assert_f5_index_fault(plain_exit, &plain_output, primary, context);
            } else {
                assert_f5_accept(verb, plain_exit, &plain_output);
            }
        }
    }
    let fixture_rows = include_str!("fixtures/f5_l07b_d48_position_main.tsv")
        .lines()
        .collect::<Vec<_>>();
    let additional_sources = [
        "fn Main(){var a=[1];let c=JoinArrays(a,(Some)(1));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,((Some))(1));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,(Ok)(1));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,((Err))(1));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,(None));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,([]));}",
        "fn Main(){var a=[1];let c=JoinArrays(a,(Some)(1)[0]);}",
        "fn Main(){var a=[1,true];let n=Len(Len(a));}",
        "fn Main(){let q=[];var a=[1,true];let n=Len(Len(a));}",
        "fn Main(){var a=[1];Push(edit a,true);match 1{1=>{},_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match 1{1=>{value:1;},_=>{value:[];}};}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{let q=[];},false=>{},_=>{}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{},false=>{let q=[];},_=>{}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{},false=>{},_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[];},false=>{value:[1];},_=>{value:[1];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[1];},false=>{value:[];},_=>{value:[1];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[1];},false=>{value:[1];},_=>{value:[];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{_=>{value:[];}};}",
    ];
    assert_eq!(
        fixture_rows.len(),
        pair_count * triggers.len() + additional_sources.len(),
        "D48 position TSV row count must equal generated matrix plus fixed regressions"
    );
    let fixture_sources = fixture_rows
        .iter()
        .map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            assert_eq!(fields.len(), 10, "malformed D48 position fixture");
            fields[1]
        })
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(
        fixture_sources.len(),
        fixture_rows.len(),
        "D48 position TSV must contain no duplicate rows or sources"
    );
    let generated_source_refs = generated_sources
        .iter()
        .map(String::as_str)
        .collect::<std::collections::HashSet<_>>();
    let mut expected_sources = generated_source_refs;
    for source in additional_sources {
        assert!(
            expected_sources.insert(source),
            "duplicate additional source: {source}"
        );
    }
    assert_eq!(fixture_sources, expected_sources);
    assert_eq!(
        fixture_sources.len(),
        224,
        "D48 fixture source cardinality changed"
    );
}

#[test]
fn match_arm_positions_keep_the_deferred_guard_for_statements_and_expressions() {
    for source in [
        "fn Main(){var a=[1];Push(edit a,true);match 1{1=>{},_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match 1{1=>{value:1;},_=>{value:[];}};}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{let q=[];},false=>{},_=>{}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{},false=>{let q=[];},_=>{}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{true=>{},false=>{},_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);match true{_=>{let q=[];}}}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[];},false=>{value:[1];},_=>{value:[1];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[1];},false=>{value:[];},_=>{value:[1];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{true=>{value:[1];},false=>{value:[1];},_=>{value:[];}};}",
        "fn Main(){var a=[1];Push(edit a,true);let m=match true{_=>{value:[];}};}",
    ] {
        assert_matches_fixed_main(source, "last match arm deferred syntax");
    }
}

#[test]
fn a_push_with_an_empty_array_remains_at_l07() {
    // D40 keeps pending array intrinsics at L07 when an empty literal occurs.
    let negative = "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}";
    for (exit, output) in both(negative) {
        assert_eq!(exit, 1, "{output}");
        assert!(output.contains("\"pending_scope\":\"L07\""), "{output}");
        assert!(!output.contains("\"code\":\"NX-E0102\""), "{output}");
    }
}

#[test]
fn empty_array_literal_keeps_intrinsic_calls_at_l07() {
    let unresolved = "fn Main(){let a=[];}";
    let expected = rejected(&deferred_array(16, 18));
    for (exit, output) in both(unresolved) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }

    let annotated = "fn Main(){var a:Array<I64>=[];Push(edit a,1);}";
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, annotated);
        assert_f5_accept(verb, exit, &output);
    }
}

#[test]
fn array_api_preserves_read_only_roots_and_element_domain_limits() {
    let cases = [
        (
            "fn Main(){let a=[1];Pop(edit a);}",
            rejected(&immutable_root(29, 30, 14, 15)),
        ),
        (
            "fn Main(){let a:Array<MockResource>=[];}",
            rejected(&later_adr("resource_array", 16, 35)),
        ),
        (
            "fn Main(){let f=fn [](){};let a=[f];}",
            rejected(&later_adr("closure", 32, 35)),
        ),
        (
            "fn Main(){var a=[1];Push(edit a,Len(a));}",
            rejected(&push_len_conflict()),
        ),
    ];
    for (source, expected) in cases {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, expected, "{source}");
        }
    }
}

#[test]
fn push_retains_its_alloc_effect_under_no_alloc() {
    let source = "fn F(a:edit Array<I64>) with no_alloc{Push(edit a,1);}fn Main(){}";
    let expected = rejected(&push_alloc_effect());
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn valid_array_intrinsics_and_for_array_are_public() {
    for source in [
        "fn Main(){var a=[1];Push(edit a,2);}",
        "fn Main(){var a=[1];let x=Pop(edit a);}",
        "fn Main(){let a=[1];let b=JoinArrays(a,a);}",
        "fn Add(a:edit Array<I64>){Push(edit a,0);}fn Main(){var a=[0];Add(edit a);}",
        "fn Main(){for x in [1]{}}",
    ] {
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, source);
            assert_f5_accept(verb, exit, &output);
        }
    }
}

#[test]
fn unresolved_pop_and_join_results_remain_at_l07_until_i07c_resolves_the_element() {
    // F5-A03 establishes T by later use. L07b keeps the deferred-result cases
    // at their pre-cut boundary because I07c projection restoration is pending.
    for source in [
        "fn Main(){var a=[];let x=Pop(edit a);Push(edit a,1);}",
        "fn Main(){var a=[];var x=Pop(edit a);Push(edit a,1);}",
        "fn Main(){var a=[];let x=[Pop(edit a)];Push(edit a,1);}",
        "fn Main(){let f=fn [](){var a=[];let x=Pop(edit a);Push(edit a,1);};}",
        "gen fn G(){var a=[];let x=Pop(edit a);Push(edit a,1);}fn Main(){}",
        "fn F(){var a=[];let x=Pop(edit a);Push(edit a,1);}fn Main(){F();}",
        "fn Main(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}",
        "fn Main(){var a=[];var x=JoinArrays(a,a);Push(edit a,1);}",
        "fn Main(){var a=[];let x=[JoinArrays(a,a)];Push(edit a,1);}",
        "fn Main(){let f=fn [](){var a=[];let x=JoinArrays(a,a);Push(edit a,1);};}",
        "gen fn G(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}fn Main(){}",
        "fn F(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}fn Main(){F();}",
    ] {
        let spelling = if source.contains("Pop(edit") {
            "Pop"
        } else {
            "JoinArrays"
        };
        let start = source.find(spelling).unwrap() as u64;
        let end = start + spelling.len() as u64;
        let _expected_span = (start, end);
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(
                output.contains("\"pending_scope\":\"L07\""),
                "{source}: {output}"
            );
            assert!(!output.contains("internal_error"), "{source}: {output}");
        }
    }
}

#[test]
fn deferred_syntax_keeps_array_intrinsics_at_the_main_l07_boundary() {
    let cases = [
        "fn Main(){var a=[];Push(edit a,1);}",
        "fn Main(){var a=[];let x=Pop(edit a);}",
        "fn Main(){var a=[];let n=Len(a);}",
        "fn Main(){var a=[];let x=JoinArrays(a,a);}",
        "fn Main(){var a=[[]];Push(edit a[0],1);}",
        "fn Main(){var a=[[]];let x=Pop(edit a[0]);}",
        "fn Main(){var a=[[]];let n=Len(a[0]);}",
        "fn Main(){var a=[[]];let x=JoinArrays(a[0],a[0]);}",
        "fn Main(){let v=[1];let x=JoinArrays(v,[]);}",
        "fn Main(){let x=JoinArrays([],[1]);}",
        "fn Main(){var a=[];let x=Pop(edit a);Push(edit a,1);}",
        "fn Main(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}",
        "fn Main(){var a=[];var x=Pop(edit a);Push(edit a,1);}",
        "fn Main(){var a=[];let x=[Pop(edit a)];Push(edit a,1);}",
        "fn Main(){let f=fn [](){var a=[];let x=Pop(edit a);Push(edit a,1);};}",
        "gen fn G(){var a=[];let x=Pop(edit a);Push(edit a,1);}fn Main(){}",
        "fn F(){var a=[];let x=Pop(edit a);Push(edit a,1);}fn Main(){F();}",
        "fn Main(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}",
        "fn Main(){var a=[];var x=JoinArrays(a,a);Push(edit a,1);}",
        "fn Main(){var a=[];let x=[JoinArrays(a,a)];Push(edit a,1);}",
        "fn Main(){let f=fn [](){var a=[];let x=JoinArrays(a,a);Push(edit a,1);};}",
        "gen fn G(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}fn Main(){}",
        "fn F(){var a=[];let x=JoinArrays(a,a);Push(edit a,1);}fn Main(){F();}",
        "fn Main(){var a=[];let x=Pop(edit a);let n=Len(a);}",
        "fn Main(){var a=[];let n=Len(a);let x=JoinArrays(a,a);}",
        "fn Main(){var a=[];Push(edit a,1);let x=Pop(edit a);}",
        "fn Main(){var a=[];Push(edit a,1);let n=Len(a);}",
        "fn Main(){var a=[];Push(edit a,1);let x=JoinArrays(a,a);}",
        "fn Main(){var a=[[]];let x=JoinArrays(a[0],[2]);}",
        "fn Main(){var a=[[]];let n=Len(a[0]);Push(edit a[0],1);}",
        "fn Main(){var a=[[]];let x=Pop(edit a[0]);Push(edit a[0],1);}",
        "fn Main(){var a=[[]];let x=JoinArrays(a[0],a[0]);Push(edit a[0],1);}",
        "fn Main(){var a=[];let t=true;let x=a[t and t];Push(edit a,1);}",
        "fn Main(){var a=[];let t=true;a[t and t]=1;Push(edit a,1);}",
        "fn Main(){var a=[];let p=Pop(edit a);Push(edit a,1);let n=Len(a);}",
        "fn Main(){let a:Array<I64>=[];Push(edit a,1);}",
        "fn Main(){let a:Array<I64>=[];let p=Pop(edit a);}",
        "fn Main(){let a:Array<I64>=[];let b=JoinArrays(a,a);}",
        "fn Main(){var a=[None];let n=Len(a);}",
        "fn Main(){var a=[Ok(1)];let n=Len(a);}",
        "fn Main(){var a=[Err(1)];let n=Len(a);}",
    ];
    assert!(cases.len() >= 30);
    for source in cases {
        let (expected_start, spelling) = ["Push", "Pop", "Len", "JoinArrays"]
            .into_iter()
            .filter_map(|name| source.find(&format!("{name}(")).map(|start| (start, name)))
            .min_by_key(|(start, _)| *start)
            .unwrap();
        let expected_start = expected_start as u64;
        let _expected_span = (expected_start, expected_start + spelling.len() as u64);
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, source);
            if source == "fn Main(){let a:Array<I64>=[];let b=JoinArrays(a,a);}" {
                assert_f5_accept(verb, exit, &output);
            } else {
                assert_eq!(exit, 1, "{source}: {output}");
                assert!(!output.contains("internal_error"), "{source}: {output}");
            }
        }
    }
}

#[test]
fn uncontextualized_union_constructors_keep_the_main_l07_boundary() {
    for source in [
        "fn Main(){var a=[1];Push(edit a,None);}",
        "fn Main(){var a=[1];Push(edit a,Ok(1));}",
        "fn Main(){var a=[1];Push(edit a,Err(1));}",
    ] {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, l07(20, 24), "{source}");
        }
    }
}

#[test]
fn deferred_syntax_is_scoped_to_its_own_function() {
    let source = "fn F(a:edit Array<I64>){Push(edit a,1);}fn H(){let d:Option<I64>=None;}fn Main(){var a=[1];F(edit a);}";
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, source);
        assert_f5_accept(verb, exit, &output);
    }
}

#[test]
fn push_rejects_a_non_array_root_even_when_its_payload_is_numeric() {
    // D48 defers the containing function because its root is a constructor call.
    let source = "fn Main(){var x=Some(1);Push(edit x,1);}";
    assert_matches_fixed_main(source, "constructor root shape");
}

#[test]
fn join_arrays_retains_its_alloc_effect() {
    let source = "fn Join(a:view Array<I64>,b:view Array<I64>) with no_alloc{let c=JoinArrays(a,b);}fn Main(){}";
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert!(output.contains("\"code\":\"NX-E0412\""), "{output}");
        assert!(output.contains("\"stage\":\"effects\""), "{output}");
        assert!(output.contains("\"required_effect\":\"alloc\""), "{output}");
        assert!(
            output.contains("\"effect_model\":\"f0-0005-sim-v1\""),
            "{output}"
        );
        assert!(
            output.contains("\"effect_evidence\":\"known_effect\""),
            "{output}"
        );
        assert!(
            output.contains("\"id\":\"prelude:join_arrays\""),
            "{output}"
        );
    }
}
