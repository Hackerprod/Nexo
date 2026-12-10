use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn invoke(verb: &str, source: &str, profile: &str) -> (i32, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = format!(
        "C:/nexo-work/tmp/f0005-b1b-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    fs::create_dir_all(&folder).unwrap();
    fs::write(format!("{folder}/case.n"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .current_dir(&folder)
        .args([verb, "case.n", "--profile", profile, "--format", "json"])
        .output()
        .unwrap();
    fs::remove_dir_all(folder).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap().trim().into(),
    )
}

fn rejected(diag: &str) -> String {
    format!(
        "{{\"schema_version\":1,\"profile_id\":\"f0-0005-b-v1\",\"outcome\":{{\"kind\":\"rejected\"}},\"stdout\":[],\"events\":[],\"observations\":[],\"observation_bytes\":0,\"reserved_observation_bytes\":0,\"diagnostics\":[{diag}]}}"
    )
}

fn typed_logical_mismatch(
    primary_start: usize,
    primary_end: usize,
    expected_start: usize,
    expected_end: usize,
    found: &str,
) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{primary_start},"end":{primary_end}}},"related_spans":[{{"role":"expected_type","span":{{"file":"case.n","start":{expected_start},"end":{expected_end}}}}},{{"role":"found_type","span":{{"file":"case.n","start":{primary_start},"end":{primary_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"{found}"}}}}"#
    )
}

#[test]
fn f5_logical_results_keep_constructor_contexts_and_match_coverage() {
    // F0-0005 §2.1/§2.2/§8.1/§9.2.2: and/or yields Bool; enclosing
    // constructors retain their own expected element type and primary span.
    let cases = [
        (
            "fn Main(){let t=true;let x:Array<I64>=[t and t];}",
            39,
            46,
            27,
            37,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=[t or t];}",
            39,
            45,
            27,
            37,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=[1,t or t];}",
            41,
            47,
            27,
            37,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=[[t and t]];}",
            39,
            48,
            27,
            37,
            "Array<Bool>",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=[[t or t]];}",
            39,
            47,
            27,
            37,
            "Array<Bool>",
        ),
        (
            "fn Main(){let t=true;let x:Option<Array<I64>>=Some([t and t]);}",
            52,
            59,
            27,
            45,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Option<Array<I64>>=Some([t or t]);}",
            52,
            58,
            27,
            45,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Result<Array<I64>,I64>=Ok([t and t]);}",
            54,
            61,
            27,
            49,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Result<I64,Array<I64>>=Err([t or t]);}",
            55,
            61,
            27,
            49,
            "Bool",
        ),
        (
            "fn Main(){let t=true;var v:Array<I64>=[1];v=[t and t];}",
            45,
            52,
            27,
            37,
            "Bool",
        ),
        (
            "fn Main(){let t=true;var v:Array<I64>=[1];v=[t or t];}",
            45,
            51,
            27,
            37,
            "Bool",
        ),
        (
            "fn G()->Array<I64>{let t=true;return [t and t];}fn Main(){}",
            38,
            45,
            8,
            18,
            "Bool",
        ),
        (
            "fn G()->Array<I64>{let t=true;return [t or t];}fn Main(){}",
            38,
            44,
            8,
            18,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let g=fn [copy t]()->Array<I64>{return [t and t];};}",
            61,
            68,
            42,
            52,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let g=fn [copy t]()->Array<I64>{return [t or t];};}",
            61,
            67,
            42,
            52,
            "Bool",
        ),
        (
            "fn G(x:view Array<I64>){}fn Main(){let t=true;G([t and t]);}",
            49,
            56,
            12,
            22,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=if t then{value:[t and t];}else{value:[1];};}",
            55,
            62,
            27,
            37,
            "Bool",
        ),
        (
            "fn G(x:view Array<I64>){}fn Main(){let t=true;G([t or t]);}",
            49,
            55,
            12,
            22,
            "Bool",
        ),
        (
            "fn Main(){let t=true;let x:Array<I64>=if t then{value:[t or t];}else{value:[1];};}",
            55,
            61,
            27,
            37,
            "Bool",
        ),
    ];
    for (source, start, end, expected_start, expected_end, found) in cases {
        let diagnostic = typed_logical_mismatch(start, end, expected_start, expected_end, found);
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
        }
    }

    let constructor_scrutinee = "fn Main(){let t=true;match ([[]] and t){true=>{},false=>{}}}";
    let unresolved_array = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0103","subcause":null,"rule":"NX-E0103","explanation_id":"NX-E0103","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.infer","primary_span":{"file":"case.n","start":29,"end":31},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{}}"#;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, constructor_scrutinee, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_eq!(output, rejected(unresolved_array), "{verb}");
    }

    let controls = [
        "fn Main(){let t=true;let x:Array<I64>=[t];}",
        "fn Main(){let t=true;let x:Array<I64>=[1,t];}",
        "fn Main(){let t=true;match (t and t){true=>{},false=>{}}}",
        "fn Main(){let t=true;match ([[]] + t){true=>{},false=>{}}}",
        "fn Main(){let t=true;match ([[]] < t){true=>{},false=>{}}}",
        "fn Main(){let t=true;match (not [[]]){true=>{},false=>{}}}",
    ];
    for source in controls {
        for verb in ["check", "run"] {
            let (_, output) = invoke(verb, source, "f0-0005-b-v1");
            assert!(
                !output.contains("\"code\":\"NX-E1304\""),
                "{verb} {source}: {output}"
            );
        }
    }
}

#[test]
fn f5_ranges_outside_direct_for_report_adr_boundary() {
    // F5-H03, F5-D01/D02 and F5 §3.1: an ordinary range has no Bool type.
    let cases = [
        ("fn Main(){let r=0..<3;}", 17, 20, "fn Main(){let r=0+3;}"),
        ("fn Main(){let r=0..=3;}", 17, 20, "fn Main(){let r=0+3;}"),
        (
            "fn Main(){let r=(0..<3);}",
            18,
            21,
            "fn Main(){let r=(0+3);}",
        ),
        ("fn Main(){if 0..<3{}}", 14, 17, "fn Main(){if true{}}"),
        (
            "fn Main(){var a=[1];let b=a[0..<1];}",
            27,
            34,
            "fn Main(){var a=[1];let b=a[0];}",
        ),
        (
            "fn F()->I64{return 0..<3;}fn Main(){}",
            20,
            23,
            "fn F()->I64{return 0+3;}fn Main(){}",
        ),
    ];
    for (source, start, end, positive) in cases {
        let diagnostic = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Recognized construct is outside the profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"range","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"later_adr"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
            let (status, output) = invoke(verb, positive, "f0-0005-b-v1");
            assert_eq!(status, 0, "{verb} {positive}: {output}");
        }
    }
}

#[test]
fn f5_field_access_uses_j_names_boundary() {
    // F5 §8.2 retains J's methods/later_adr rule.
    let source = "fn Main(){var x=1;x.f=1;}";
    let diagnostic = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"names","message":"Recognized construct is outside the profile.","operation":"names.resolve","primary_span":{"file":"case.n","start":19,"end":20},"related_spans":[],"cause_chain":[],"feature_id":"methods","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"later_adr"}}"#;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_eq!(output, rejected(diagnostic), "{verb}");
        let (status, output) = invoke(verb, "fn Main(){var x=1;x=1;}", "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb}: {output}");
    }
}

#[test]
fn f5_range_endpoints_require_i64_at_the_adr_spans() {
    for (source, positive, start, end) in [
        (
            "fn Main(){for i in true..<3{}}",
            "fn Main(){for i in 0..<3{}}",
            19,
            23,
        ),
        (
            "fn Main(){for i in 1..<true{}}",
            "fn Main(){for i in 1..<3{}}",
            23,
            27,
        ),
    ] {
        let diagnostic = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
            let (status, output) = invoke(verb, positive, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} reaches L08: {output}");
            assert!(
                output.contains("\"pending_scope\":\"L08\""),
                "{verb}: {output}"
            );
        }
    }
}

#[test]
fn f5_range_endpoint_domain_covers_left_logical_expressions() {
    // F0-0005 §3.1 and §9.2.2: both endpoints require I64; the whole
    // parenthesized endpoint is the first incompatible operand.
    for (source, start, end, positive) in [
        (
            "fn Main(){for i in (true or false)..<3{}}",
            20,
            33,
            "fn Main(){for i in 0..<3{}}",
        ),
        (
            "fn Main(){let t=true;for i in (t or t)..=3{}}",
            31,
            37,
            "fn Main(){for i in 0..=3{}}",
        ),
        (
            "fn Main(){for i in (true and false)..<3{}}",
            20,
            34,
            "fn Main(){for i in 0..<3{}}",
        ),
        (
            "fn Main(){let t=true;for i in (t and t)..=3{}}",
            31,
            38,
            "fn Main(){for i in 0..=3{}}",
        ),
    ] {
        let diagnostic = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
            let (status, output) = invoke(verb, positive, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} reaches L08: {output}");
            assert!(
                output.contains("\"pending_scope\":\"L08\""),
                "{verb}: {output}"
            );
        }
    }
}

#[test]
fn f5_range_endpoint_delayed_array_inference_preserves_arithmetic_diagnostics() {
    // F0-0005 §3.1 and §9.2.2: preserve the established arithmetic '+'
    // diagnostics while both empty arrays receive their types later.
    let cases = [
        (
            "fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in true..<a[0]{}}}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0103","subcause":null,"rule":"NX-E0103","explanation_id":"NX-E0103","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.infer","primary_span":{"file":"case.n","start":47,"end":49},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{}}"#,
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":60,"end":64},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":60,"end":64}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"I64","found_type":"Bool"}}"#,
        ),
        (
            "fn Main(){var a=[];var b=[];for i in a[0]..<b[0]{}a=[1];b=[true];}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":59,"end":63},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":59,"end":63}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"I64","found_type":"Bool"}}"#,
            "",
        ),
    ];
    for (source, first, second) in cases {
        let expected = if second.is_empty() {
            rejected(first)
        } else {
            rejected(&format!("{first},{second}"))
        };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, expected, "{verb} {source}");
        }
    }
}

#[test]
fn f5_range_endpoint_inference_preserves_unconstrained_array_diagnostic() {
    // F0-0005 §3.1 requires I64 at each endpoint. This context resolves a's
    // element; b remains independently unresolved, as in the arithmetic + analogue.
    let cases = [
        (
            "fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in a[0]..<true{}}}",
            "fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in a[0]..<1{}}a=[1];b=[1];}",
        ),
        (
            "fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in a[0]..=true{}}}",
            "fn F()->I64{return 1;}fn Main(){var a=[];var b=[];{for i in a[0]..=1{}}a=[1];b=[1];}",
        ),
    ];
    let unresolved_array = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0103","subcause":null,"rule":"NX-E0103","explanation_id":"NX-E0103","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.infer","primary_span":{"file":"case.n","start":47,"end":49},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{}}"#;
    let bool_endpoint = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":67,"end":71},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":67,"end":71}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"I64","found_type":"Bool"}}"#;
    let expected = rejected(&format!("{unresolved_array},{bool_endpoint}"));
    let l08 = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"lower","message":"Capacidad pendiente de implementación en L08.","operation":"ir.lower","primary_span":{"file":"case.n","start":60,"end":68},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L08"}}"#;
    for (negative, positive) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, negative, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {negative}: {output}");
            assert_eq!(output, expected, "{verb} {negative}");
            let (status, output) = invoke(verb, positive, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} reaches L08: {output}");
            assert_eq!(output, rejected(l08), "{verb} {positive}");
        }
    }
}

#[test]
fn f5_for_non_range_i64_reports_iterable_domain() {
    // F0-0005 §9.2.1: an I64 scalar is not a supported iterable.
    let diagnostic = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":19,"end":20},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":19,"end":20}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"domain:iterable","found_type":"I64"}}"#;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){for i in 3{}}", "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_eq!(output, rejected(diagnostic), "{verb}");
        let (status, output) = invoke(verb, "fn Main(){for i in 0..<3{}}", "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb} range control reaches L08: {output}");
        assert!(
            output.contains("\"pending_scope\":\"L08\""),
            "{verb}: {output}"
        );
    }
}

#[test]
fn f5_typed_for_ranges_reach_the_l08_lower_barrier() {
    let diagnostic = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"lower","message":"Capacidad pendiente de implementación en L08.","operation":"ir.lower","primary_span":{"file":"case.n","start":19,"end":24},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L08"}}"#;
    // The ..= alternative is essential: D's M04 used to survive the suite.
    for (source, start, end) in [
        ("fn Main(){for i in 0..<2{}}", 19, 24),
        ("fn Main(){for i in 0..=2{}}", 19, 24),
        ("fn Main(){for i in (0..<0){}}", 20, 25),
        ("fn Main(){for i in (0..=0){}}", 20, 25),
        ("fn Main(){for i in 3..<2{}}", 19, 24),
        ("fn Main(){for i in 3..=2{}}", 19, 24),
    ] {
        let expected = diagnostic.replace(
            "\"start\":19,\"end\":24",
            &format!("\"start\":{start},\"end\":{end}"),
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&expected), "{verb} {source}");
        }
    }
}

#[test]
fn pending_f5_destinations_and_const_have_exact_public_diagnostics() {
    let cases = [
        (
            "fn Main(){for x in [1]{}}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"lower","message":"Capacidad pendiente de implementación en L08.","operation":"ir.lower","primary_span":{"file":"case.n","start":10,"end":13},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L08"}}"#,
        ),
        (
            "fn Main(){var a=[1];Push(edit a,2);}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"lower","message":"Capacidad pendiente de implementación en L08.","operation":"ir.lower","primary_span":{"file":"case.n","start":20,"end":24},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L08"}}"#,
        ),
        (
            "const k:I64=comptime 1;fn Main(){}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Capacidad pendiente de implementación en L09.","operation":"types.check","primary_span":{"file":"case.n","start":0,"end":5},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L09"}}"#,
        ),
    ];
    for (source, diagnostic) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(diagnostic), "{verb} {source}");
        }
    }
}

#[test]
fn historical_profiles_keep_their_operator_const_and_prelude_boundaries() {
    for (source, feature) in [
        ("const k:I64=comptime 1;fn Main(){}", "comptime"),
        ("fn Main(){var a=[1];Push(edit a,2);}", "use_kind"),
        ("fn Main(){for x in [1]{}}", "for_iteration"),
    ] {
        for profile in ["f0-0002-b-v2", "f0-0003-b-v1"] {
            let (status, output) = invoke("check", source, profile);
            assert_eq!(status, 1, "{profile} {source}: {output}");
            assert!(output.contains(feature), "{profile} {source}: {output}");
        }
    }
}

#[test]
fn completed_f5_operator_rules_reach_types_or_lower_in_order() {
    for (source, stage, scope) in [
        ("fn Main(){let x=1*2;}", "lower", "L08"),
        ("fn Main(){let x=1!=2;}", "lower", "L08"),
        ("fn Main(){let x=1;let y=-x;}", "lower", "L08"),
        ("fn Main(){for i in 0..<2{}}", "lower", "L08"),
        ("fn Main(){for x in [1]{}}", "lower", "L08"),
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{source}: {output}");
            assert!(
                output.contains(&format!("\"stage\":\"{stage}\"")),
                "{source}: {output}"
            );
            assert!(
                output.contains(&format!("\"pending_scope\":\"{scope}\"")),
                "{source}: {output}"
            );
        }
    }
    let (status, output) = invoke("check", "fn Main(){let x=true*2;}", "f0-0005-b-v1");
    assert_eq!(status, 1, "{output}");
    assert!(output.contains("\"code\":\"NX-E0102\""), "{output}");
    assert!(output.contains("\"start\":16,\"end\":20"), "{output}");
}

#[test]
fn f5_numeric_operator_domains_match_both_adr_operand_orders() {
    // F5 §9.2: the arithmetic family has no source expected_type relation;
    // comparison and equality retain the valid operand as that relation.
    for (op, right_start) in [
        ("-", 20),
        ("*", 20),
        ("/", 20),
        ("%", 20),
        ("<", 20),
        ("<=", 21),
        (">", 20),
        (">=", 21),
        ("==", 21),
        ("!=", 21),
    ] {
        let comparison = matches!(op, "<" | "<=" | ">" | ">=" | "==" | "!=");
        for (source, bad_start, expected, found, related_expected) in [
            (
                format!("fn Main(){{let x=1 {op} true;}}"),
                right_start,
                "I64",
                "Bool",
                comparison.then_some((16, 17)),
            ),
            (
                format!("fn Main(){{let x=true {op} 1;}}"),
                if comparison { 22 + op.len() } else { 16 },
                if comparison { "Bool" } else { "I64" },
                if comparison { "I64" } else { "Bool" },
                comparison.then_some((16, 20)),
            ),
        ] {
            let bad_end = bad_start + if found == "Bool" { 4 } else { 1 };
            let expected_relation = related_expected.map_or(String::new(), |(start, end)| {
                format!(r#"{{"role":"expected_type","span":{{"file":"case.n","start":{start},"end":{end}}}}},"#)
            });
            let diagnostic = format!(
                r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{bad_start},"end":{bad_end}}},"related_spans":[{expected_relation}{{"role":"found_type","span":{{"file":"case.n","start":{bad_start},"end":{bad_end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{expected}","found_type":"{found}"}}}}"#
            );
            for verb in ["check", "run"] {
                let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
                assert_eq!(status, 1, "{verb}: {source}: {output}");
                assert_eq!(output, rejected(&diagnostic), "{verb}: {source}");
            }
        }
        let repaired = format!("fn Main(){{let x=1 {op} 2;}}");
        let (status, output) = invoke("check", &repaired, "f0-0005-b-v1");
        if matches!(op, "-" | "<" | "==") {
            assert_eq!(status, 0, "{repaired}: {output}");
            assert!(
                output.contains("\"diagnostics\":[]"),
                "{repaired}: {output}"
            );
        } else {
            assert_eq!(status, 1, "{repaired}: {output}");
            assert!(
                output.contains("\"pending_scope\":\"L08\""),
                "{repaired}: {output}"
            );
        }
    }
}

#[test]
fn f5_unary_negation_rejects_bool_and_out_of_range_literal_at_adr_spans() {
    let cases = [
        (
            "fn Main(){let x=-true;}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{"file":"case.n","start":17,"end":21},"related_spans":[{"role":"found_type","span":{"file":"case.n","start":17,"end":21}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"expected_type":"I64","found_type":"Bool"}}"#,
        ),
        (
            "fn Main(){let x=-(9223372036854775808);}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0107","subcause":null,"rule":"NX-E0107","explanation_id":"NX-E0107","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"value.literal","primary_span":{"file":"case.n","start":18,"end":37},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{}}"#,
        ),
    ];
    for (source, diagnostic) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(diagnostic), "{verb}: {source}");
        }
    }
    for source in [
        "fn Main(){let x=-(1);}",
        "fn Main(){let x=-(9223372036854775807);}",
    ] {
        let (status, output) = invoke("check", source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{source}: {output}");
        assert!(
            output.contains("\"pending_scope\":\"L08\""),
            "{source}: {output}"
        );
    }
}

#[test]
fn f5_const_syntax_keeps_parse_boundaries_before_l09() {
    let cases = [
        (
            "const",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0002","subcause":null,"rule":"NX-E0002","explanation_id":"NX-E0002","severity":"error","stage":"parse","message":"Syntax is not admitted by the grammar.","operation":"syntax.parse","primary_span":{"file":"case.n","start":5,"end":5},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":{"kind":"eof","text":"","span":{"file":"case.n","start":5,"end":5}},"expected_tokens":["Name"],"expected_tokens_kind":"admissible_set","parser_context":"grammar.ConstDecl","recognized_prefix":{"file":"case.n","start":0,"end":5},"repair":[],"data":{}}"#,
        ),
        (
            "fn Main(){const k:I64=comptime 1;}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"parse","message":"Recognized construct is outside the profile.","operation":"syntax.parse","primary_span":{"file":"case.n","start":10,"end":15},"related_spans":[],"cause_chain":[],"feature_id":"comptime","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"later_adr"}}"#,
        ),
        (
            "pub const k:I64=comptime 1;fn Main(){}",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"parse","message":"Recognized construct is outside the profile.","operation":"syntax.parse","primary_span":{"file":"case.n","start":0,"end":3},"related_spans":[],"cause_chain":[],"feature_id":"modules_visibility","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"later_adr"}}"#,
        ),
    ];
    for (source, diagnostic) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(diagnostic), "{verb}: {source}");
        }
    }
    let source = "const k:I64=comptime y;fn Main(){}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert!(output.contains("\"pending_scope\":\"L09\""), "{output}");
        assert!(!output.contains("NX-E0101"), "{output}");
    }
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){let x=1+2;}", "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb}: {output}");
        assert!(output.contains("\"diagnostics\":[]"), "{output}");
    }
}

#[test]
fn f5_sealed_prelude_identity_respects_shadowing_and_argument_stage() {
    for verb in ["check", "run"] {
        let (status, output) = invoke(
            verb,
            "fn Push(x:view I64){}fn Main(){Push(1);}",
            "f0-0005-b-v1",
        );
        assert_eq!(status, 0, "{verb}: {output}");
        assert!(output.contains("\"diagnostics\":[]"), "{output}");
    }
    for (source, subcause, start, end) in [
        (
            "fn Main(){let Push=1;Push(2);}",
            "non_callable_target",
            21,
            25,
        ),
        (
            "fn Main(){var a=[1];Push(a,2);}",
            "argument_mode_mismatch",
            25,
            26,
        ),
        (
            "fn Main(){var a=[1];Push(edit a);}",
            "missing_argument",
            20,
            24,
        ),
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert!(output.contains("\"code\":\"NX-E0111\""), "{output}");
            assert!(
                output.contains(&format!("\"subcause\":\"{subcause}\"")),
                "{output}"
            );
            assert!(output.contains("\"stage\":\"arguments\""), "{output}");
            assert!(
                output.contains(&format!(
                    "\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}}"
                )),
                "{output}"
            );
            assert!(!output.contains("\"pending_scope\":\"L07\""), "{output}");
        }
    }
}

#[test]
fn f5_first_sets_keep_block_and_negation_boundaries() {
    let cases = [
        (
            "fn Main(){",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0002","subcause":null,"rule":"NX-E0002","explanation_id":"NX-E0002","severity":"error","stage":"parse","message":"Syntax is not admitted by the grammar.","operation":"syntax.parse","primary_span":{"file":"case.n","start":10,"end":10},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":{"kind":"eof","text":"","span":{"file":"case.n","start":10,"end":10}},"expected_tokens":["(","-","IntLiteral","Name","[","break","continue","edit","false","fn","for","if","let","match","move","not","return","true","var","while","yield","{","}"],"expected_tokens_kind":"admissible_set","parser_context":"block_item","recognized_prefix":{"file":"case.n","start":9,"end":10},"repair":[],"data":{}}"#,
        ),
        (
            "fn Main(){let a=-",
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0002","subcause":null,"rule":"NX-E0002","explanation_id":"NX-E0002","severity":"error","stage":"parse","message":"Syntax is not admitted by the grammar.","operation":"syntax.parse","primary_span":{"file":"case.n","start":17,"end":17},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":{"kind":"eof","text":"","span":{"file":"case.n","start":17,"end":17}},"expected_tokens":["(","-","IntLiteral","Name","[","edit","false","fn","move","not","true"],"expected_tokens_kind":"admissible_set","parser_context":"grammar.NegExpr","recognized_prefix":{"file":"case.n","start":16,"end":17},"repair":[],"data":{}}"#,
        ),
    ];
    for (source, diagnostic) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(diagnostic), "{verb}: {source}");
        }
    }
}

#[test]
fn f5_logical_operators_check_both_bool_domains_before_lower() {
    for (source, start, end) in [
        ("fn Main(){let x=not 1;}", 20, 21),
        ("fn Main(){let x=true and 1;}", 25, 26),
        ("fn Main(){let x=1 and false;}", 16, 17),
        ("fn Main(){let x=1 or false;}", 16, 17),
    ] {
        let diagnostic = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"Bool","found_type":"I64"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb}: {source}");
        }
    }
    for source in [
        "fn Main(){let x=not true;}",
        "fn Main(){let x=false and true;}",
        "fn Main(){let x=true or false;}",
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert!(output.contains("\"stage\":\"lower\""), "{source}: {output}");
            assert!(
                output.contains("\"pending_scope\":\"L08\""),
                "{source}: {output}"
            );
        }
    }
}

#[test]
fn f5_incomplete_not_uses_neg_expr_first_set() {
    let source = "fn Main(){let a=not";
    let diagnostic = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0002","subcause":null,"rule":"NX-E0002","explanation_id":"NX-E0002","severity":"error","stage":"parse","message":"Syntax is not admitted by the grammar.","operation":"syntax.parse","primary_span":{"file":"case.n","start":19,"end":19},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":{"kind":"eof","text":"","span":{"file":"case.n","start":19,"end":19}},"expected_tokens":["(","-","IntLiteral","Name","[","edit","false","fn","move","not","true"],"expected_tokens_kind":"admissible_set","parser_context":"grammar.NegExpr","recognized_prefix":{"file":"case.n","start":16,"end":19},"repair":[],"data":{}}"#;
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert_eq!(output, rejected(diagnostic), "{verb}");
    }
}

#[test]
fn f5_short_circuit_still_checks_static_rhs_effects() {
    for operator in ["false and", "true or"] {
        let source = format!(
            "fn Dirty()->Bool{{Print(9);return true;}}fn Main() with no_io{{let x={operator} Dirty();}}"
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, &source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert!(output.contains("\"code\":\"NX-E0415\""), "{verb}: {output}");
            assert!(output.contains("\"stage\":\"effects\""), "{verb}: {output}");
        }
    }
}

#[test]
fn f5_compound_assignment_types_and_permission_precede_l08() {
    for (source, code, start, end) in [
        ("fn Main(){let x=1;x+=2;}", "NX-E0105", 18, 19),
        ("fn Main(){var x=1;x+=true;}", "NX-E0102", 21, 25),
        ("fn Main(){var x=true;x+=1;}", "NX-E0102", 21, 22),
    ] {
        let diagnostic = if code == "NX-E0105" {
            r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0105","subcause":null,"rule":"NX-E0105","explanation_id":"NX-E0105","severity":"error","stage":"ownership","message":"La raíz no admite escritura.","operation":"place.write","primary_span":{"file":"case.n","start":18,"end":19},"related_spans":[{"role":"declaration","span":{"file":"case.n","start":14,"end":15}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{}}"#.to_owned()
        } else {
            format!(
                r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#
            )
        };
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
        }
    }
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, "fn Main(){var x=1;x+=2;}", "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb}: {output}");
        assert!(output.contains("\"stage\":\"lower\""), "{output}");
        assert!(output.contains("\"pending_scope\":\"L08\""), "{output}");
    }
    for symbol in ["-=", "*=", "/=", "%="] {
        let bad_rhs = format!("fn Main(){{var x=1;x{symbol}true;}}");
        let bad_place = format!("fn Main(){{var x=true;x{symbol}1;}}");
        for (source, start, end) in [(&bad_rhs, 21, 25), (&bad_place, 21, 22)] {
            let (status, output) = invoke("check", source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{source}: {output}");
            assert!(output.contains("\"code\":\"NX-E0102\""), "{output}");
            assert!(
                output.contains(&format!("\"start\":{start},\"end\":{end}")),
                "{output}"
            );
        }
    }
}

#[test]
fn f5_compound_assignment_holds_exclusive_loan_through_rhs() {
    for (source, start, end, declaration_end, origin_start, origin_end) in [
        ("fn Main(){var x=1;x+=x;}", 21, 22, 15, 18, 19),
        ("fn Main(){var a=[1];a[0]+=a[0];}", 26, 27, 15, 20, 24),
        (
            "fn Main(){var a=[1,2];let i=1;a[i]+=a[i-1];}",
            36,
            37,
            15,
            30,
            34,
        ),
        ("fn Main(){var sum=4;sum+=sum/2;}", 25, 28, 17, 20, 23),
    ] {
        let diagnostic = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E1105","subcause":"active_borrow_conflict","rule":"NX-E1105/active_borrow_conflict","explanation_id":"NX-E1105/active_borrow_conflict","severity":"error","stage":"ownership","message":"active_borrow_conflict: acceso incompatible con préstamo vivo; permission_escalation: derivar permiso más fuerte del recibido; overlapping_mutable_borrows: crear segundo préstamo mutable solapado.","operation":"ownership.access","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"declaration","span":{{"file":"case.n","start":14,"end":{declaration_end}}}}},{{"role":"origin","span":{{"file":"case.n","start":{origin_start},"end":{origin_end}}}}}],"cause_chain":[{{"kind":"borrow","operation":"borrow.inout","span":{{"file":"case.n","start":{origin_start},"end":{origin_end}}},"entity":{{"kind":"loan","id":"loan:{origin_start}:0"}},"evidence":"verified"}}],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"active_permission":"inout","binding":{{"id":"binding:14","kind":"binding"}},"loan":{{"id":"loan:{origin_start}:0","kind":"loan"}},"origin":{{"id":"binding:14","kind":"binding"}},"requested_access":"read"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(&diagnostic), "{verb} {source}");
        }
    }
    for source in [
        "fn Main(){var x=1;let rhs=x;x+=rhs;}",
        "fn Main(){var a=[1,2];let i=1;let rhs=a[i-1];a[i]+=rhs;}",
        "fn Main(){var sum=4;let rhs=sum/2;sum+=rhs;}",
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert!(output.contains("\"pending_scope\":\"L08\""), "{output}");
        }
    }
}

#[test]
fn f5_effect_contracts_publish_the_profile_model() {
    // F5 §7.1/F5-B05 retain J's effect rule, operation and source site.
    let cases = [
        (
            "fn Main(){let a=[1];let f=fn [copy a]() with {create(no_alloc),call(unrestricted)}{};}",
            "NX-E0412",
            "closure.create",
            26,
            28,
            "alloc",
        ),
        (
            "fn Main(){let a=[1];let f=fn [move a]() with {copy(no_alloc),call(unrestricted)}{};}",
            "NX-E0412",
            "value.copy",
            26,
            28,
            "alloc",
        ),
        (
            "fn Main(){let r=MockBlockingOpen(1);let f=fn [move r]() with {drop(no_block),call(unrestricted)}{};}",
            "NX-E0413",
            "value.drop",
            42,
            44,
            "block",
        ),
        (
            "fn Main(){let r=MockOpen(1);let f=fn [move r]() with {drop(no_io),call(unrestricted)}{};}",
            "NX-E0415",
            "value.drop",
            34,
            36,
            "io",
        ),
        (
            "gen fn G()->I64{yield 1;}fn Main(){let g=G();let f=fn [move g]() with no_suspend{var h=move g;let n=Iterator.Next(edit h);};}",
            "NX-E0414",
            "generator.next",
            109,
            113,
            "suspend",
        ),
        (
            "gen fn G(r:move MockBlockingResource)->I64 with {resume(unrestricted),drop(no_block)}{}fn Main(){}",
            "NX-E0413",
            "value.drop",
            7,
            8,
            "block",
        ),
        (
            "fn Main() with no_io{Print(1);}",
            "NX-E0415",
            "intrinsic.call",
            21,
            26,
            "io",
        ),
    ];
    for (source, code, operation, start, end, effect) in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(
                output.matches("\"diagnostic_namespace\"").count(),
                1,
                "{output}"
            );
            assert!(output.contains(&format!("\"code\":\"{code}\"")), "{output}");
            assert!(
                output.contains(&format!("\"operation\":\"{operation}\"")),
                "{output}"
            );
            assert!(
                output.contains(&format!(
                    "\"primary_span\":{{\"file\":\"case.n\",\"start\":{start},\"end\":{end}}}"
                )),
                "{output}"
            );
            assert!(
                output.contains("\"effect_model\":\"f0-0005-sim-v1\""),
                "{output}"
            );
            assert!(
                output.contains("\"effect_evidence\":\"known_effect\""),
                "{output}"
            );
            assert!(
                output.contains(&format!("\"required_effect\":\"{effect}\"")),
                "{output}"
            );
            let (j_status, j_output) = invoke(verb, source, "f0-0003-b-v1");
            assert_eq!(j_status, 1, "{j_output}");
            assert_eq!(
                output,
                j_output
                    .replace("f0-0003-b-v1", "f0-0005-b-v1")
                    .replace("f0-0003-sim-v1", "f0-0005-sim-v1"),
                "{verb} {source}"
            );
        }
    }
}

#[test]
fn f5_match_guard_effect_uses_the_same_model() {
    let source = "fn Main(){match true{true if MockUnknown()==()=>{},_=>{}}}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{output}");
        assert_eq!(
            output.matches("\"diagnostic_namespace\"").count(),
            1,
            "{output}"
        );
        assert!(output.contains("\"code\":\"NX-E1305\""), "{output}");
        assert!(
            output.contains("\"effect_model\":\"f0-0005-sim-v1\""),
            "{output}"
        );
    }
}

#[test]
fn f5_declared_constants_remain_pending_at_every_use_site() {
    // F5-H09 and the coordinator's pre-L09 decision: one diagnostic on const.
    let expected = r#"{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Capacidad pendiente de implementación en L09.","operation":"types.check","primary_span":{"file":"case.n","start":0,"end":5},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{"pending_scope":"L09"}}"#;
    let cases = [
        "const k:I64=comptime 1;fn Main(){let x=k;}",
        "const k:I64=comptime 1;fn Main(){Print(k);}",
        "const k:I64=comptime 1;fn Main(){let x=Len(k);}",
        "const k:I64=comptime 1;fn Main(){if k<2{}}",
        "const k:I64=comptime 1;fn Main(){let a=[1];let x=a[k];}",
        "const k:I64=comptime 1;fn Main(){for i in 0..<k{}}",
        "const k:I64=comptime 1;fn Main(){var x=1;x+=k;}",
        "const k:I64=comptime 1;fn Main(){let x=-k;}",
        "const k:I64=comptime 1;fn Main(){let x=not k;}",
        "const k:I64=comptime 1;fn Main(){let x=k+1;}",
    ];
    for source in cases {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb} {source}: {output}");
            assert_eq!(output, rejected(expected), "{verb} {source}");
        }
    }
}

#[test]
fn f5_public_constant_programs_stop_once_at_l09() {
    let cases = [
        (include_str!("../corpus/objetivo/16_primos.n"), 71, 76),
        (include_str!("../corpus/objetivo/17_criba.n"), 67, 72),
        (include_str!("../corpus/objetivo/18_collatz.n"), 61, 66),
    ];
    for (source, start, end) in cases {
        let source = source.trim_end_matches('\n');
        let expected = format!(
            r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Capacidad pendiente de implementación en L09.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"L09"}}}}"#
        );
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{verb}: {output}");
            assert_eq!(output, rejected(&expected), "{verb}");
        }
    }
}

#[test]
fn f5_constant_names_share_module_scope_and_allow_local_shadowing() {
    for (source, kind, start, end) in [
        (
            "const k:I64=comptime 1;const k:I64=comptime 2;fn Main(){}",
            "constant",
            29,
            30,
        ),
        (
            "const F:I64=comptime 1;fn F(){}fn Main(){}",
            "function",
            26,
            27,
        ),
        (
            "fn F(){}const F:I64=comptime 1;fn Main(){}",
            "constant",
            14,
            15,
        ),
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{output}");
            assert_eq!(
                output.matches("\"diagnostic_namespace\"").count(),
                1,
                "{output}"
            );
            assert!(output.contains("\"code\":\"NX-E0104\""), "{output}");
            assert!(
                output.contains(&format!("\"start\":{start},\"end\":{end}")),
                "{output}"
            );
            assert!(
                output.contains(&format!("\"declaration_kind\":\"{kind}\"")),
                "{output}"
            );
        }
    }
    for source in [
        "const k:I64=comptime 1;fn Main(){let k=2;Print(k);}",
        "fn Main(){let x=k;}const k:I64=comptime 1;",
    ] {
        for verb in ["check", "run"] {
            let (status, output) = invoke(verb, source, "f0-0005-b-v1");
            assert_eq!(status, 1, "{output}");
            assert_eq!(
                output.matches("\"diagnostic_namespace\"").count(),
                1,
                "{output}"
            );
            assert!(output.contains("\"pending_scope\":\"L09\""), "{output}");
        }
    }
}

fn h1_type_mismatch(primary: (usize, usize), expected: Option<(usize, usize)>) -> String {
    let mut related = String::new();
    if let Some((start, end)) = expected {
        related.push_str(&format!(
            r#"{{"role":"expected_type","span":{{"file":"case.n","start":{start},"end":{end}}}}},"#
        ));
    }
    related.push_str(&format!(
        r#"{{"role":"found_type","span":{{"file":"case.n","start":{},"end":{}}}}}"#,
        primary.0, primary.1
    ));
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{},"end":{}}},"related_spans":[{related}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#,
        primary.0, primary.1
    )
}

fn h1_assert_rejected(source: &str, diagnostic: &str) {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb} {source}: {output}");
        assert_eq!(output, rejected(diagnostic), "{verb} {source}");
    }
}

fn h1_assert_accepted(source: &str) {
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 0, "{verb} {source}: {output}");
        let kind = if verb == "check" { "checked" } else { "unit" };
        let expected = format!(
            r#"{{"schema_version":1,"profile_id":"f0-0005-b-v1","outcome":{{"kind":"{kind}"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[]}}"#
        );
        assert_eq!(output, expected, "{verb} {source}");
    }
}

fn h1_contextual_comparison_mismatch(
    primary: (usize, usize),
    expected_type: &str,
    found_type: &str,
    expected_span: (usize, usize),
) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{},"end":{}}},"related_spans":[{{"role":"expected_type","span":{{"file":"case.n","start":{},"end":{}}}}},{{"role":"found_type","span":{{"file":"case.n","start":{},"end":{}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{}","found_type":"{}"}}}}"#,
        primary.0,
        primary.1,
        expected_span.0,
        expected_span.1,
        primary.0,
        primary.1,
        expected_type,
        found_type
    )
}

fn h1_same_type_domain_mismatch(operator: (usize, usize), found: (usize, usize)) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{},"end":{}}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":{},"end":{}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#,
        operator.0, operator.1, found.0, found.1
    )
}

#[test]
fn f5_logical_results_are_checked_against_every_concrete_comparison_left_type() {
    // F0-0005 §8.1: unequal concrete comparison operands report the right
    // operand, with expected_type from the left (including Array/Option/()).
    let left_types = [
        ("a", "Array<I64>", "let a=[1];"),
        ("o", "Option<I64>", "let o=Some(1);"),
        ("u", "()", "let u=();"),
    ];
    let operators = ["==", "!=", "<", "<=", ">", ">="];
    for (left, expected_type, declaration) in left_types {
        for operator in operators {
            for right in ["t and t", "t or t"] {
                for context in ["let", "if", "while", "for"] {
                    let prefix = format!("fn Main(){{let t=true;{declaration}");
                    let source = match context {
                        "let" => format!("{prefix}let x={left}{operator}({right});}}"),
                        "if" => format!("{prefix}if ({left}{operator}({right})){{}}}}"),
                        "while" => format!("{prefix}while ({left}{operator}({right})){{}}}}"),
                        "for" => format!("{prefix}for i in 0..<({left}{operator}({right})){{}}}}"),
                        _ => unreachable!(),
                    };
                    let left_site = source.rfind(&format!("{left}{operator}")).unwrap();
                    let right_site = source.rfind(right).unwrap();
                    let expected = h1_contextual_comparison_mismatch(
                        (right_site, right_site + right.len()),
                        expected_type,
                        "Bool",
                        (left_site, left_site + left.len()),
                    );
                    h1_assert_rejected(&source, &expected);
                }
            }
        }
    }
}

#[test]
fn f5_bool_comparisons_keep_their_own_domains_after_logical_rhs() {
    // §2.1/§8.1: Bool equality is valid; equal Bool operands are not ordered.
    for operator in ["==", "!="] {
        for right in ["t and t", "t or t"] {
            for context in ["let", "if", "while"] {
                let prefix = "fn Main(){let t=true;let b=true;";
                let source = match context {
                    "let" => format!("{prefix}let x=b{operator}({right});}}"),
                    "if" => format!("{prefix}if (b{operator}({right})){{}}}}"),
                    "while" => {
                        format!("{prefix}while (b{operator}({right})){{break;}}}}")
                    }
                    _ => unreachable!(),
                };
                let (status, output) = invoke("check", &source, "f0-0005-b-v1");
                assert_eq!(status, 1, "check reaches F5-L08 for {source}: {output}");
                assert!(output.contains("\"code\":\"NX-E0006\""), "{output}");
                assert!(output.contains("\"pending_scope\":\"L08\""), "{output}");
                assert!(!output.contains("NX-E0102"), "{output}");
            }
        }
    }

    for operator in ["<", "<=", ">", ">="] {
        for right in ["t and t", "t or t"] {
            for context in ["let", "if", "while", "for"] {
                let prefix = "fn Main(){let t=true;let b=true;";
                let source = match context {
                    "let" => format!("{prefix}let x=b{operator}({right});}}"),
                    "if" => format!("{prefix}if (b{operator}({right})){{}}}}"),
                    "while" => format!("{prefix}while (b{operator}({right})){{break;}}}}"),
                    "for" => format!("{prefix}for i in 0..<(b{operator}({right})){{}}}}"),
                    _ => unreachable!(),
                };
                let op_start = source.rfind(operator).unwrap();
                let left_start = source.rfind(&format!("b{operator}")).unwrap();
                let expected = h1_same_type_domain_mismatch(
                    (op_start, op_start + operator.len()),
                    (left_start, left_start + 1),
                );
                h1_assert_rejected(&source, &expected);
            }
        }
    }

    for operator in ["==", "!="] {
        for right in ["t and t", "t or t"] {
            let prefix = "fn Main(){let t=true;let b=true;for i in 0..<(";
            let source = format!("{prefix}b{operator}({right})){{}}}}");
            let expression = format!("b{operator}({right})");
            let start = source.find(&expression).unwrap();
            h1_assert_rejected(
                &source,
                &h1_type_mismatch((start, start + expression.len()), None),
            );
        }
    }
}

#[test]
fn f5_binary_right_reports_both_operand_failures_in_source_order() {
    // F0-0005 §9.2.2 and D's M12 counterexample: both binary operands are
    // checked, retaining the three independent NX-E0102 diagnostics.
    let source = "fn Main(){let t=true;let n=2;let a=[1];let x=1+(1 or true * ([1] or t));}";
    for verb in ["check", "run"] {
        let (status, output) = invoke(verb, source, "f0-0005-b-v1");
        assert_eq!(status, 1, "{verb} {source}: {output}");
        assert_eq!(
            output.matches("\"code\":\"NX-E0102\"").count(),
            3,
            "{verb}: {output}"
        );
        assert!(!output.contains("internal_error"), "{verb}: {output}");
    }
}

#[test]
fn f5_binary_right_logical_results_obey_the_enclosing_operand_domain() {
    // F0-0005 Â§Â§2.1, 2.2, 9.2.2: operators preserve the Bool result of
    // and/or, then report its first incompatible enclosing operand site.
    let logical = ["t and t", "t or t"];
    let operators = ["+", "-", "*", "/", "%", "<", "<=", ">", ">=", "==", "!="];
    let placements = [
        ("let", "fn Main(){let t=true;let x=1"),
        ("if", "fn Main(){let t=true;if (1"),
        ("while", "fn Main(){let t=true;while (1"),
        ("for", "fn Main(){let t=true;for i in 0..<(1"),
    ];
    for operator in operators {
        for right in logical {
            for (placement, prefix) in placements {
                let source = match placement {
                    "let" => format!("{prefix}{operator}({right});}}"),
                    "if" | "while" if matches!(operator, "+" | "-" | "*" | "/" | "%") => {
                        format!("{prefix}{operator}({right}))==-100{{}}}}")
                    }
                    "if" | "while" => format!("{prefix}{operator}({right})and false){{}}}}"),
                    "for" => format!("{prefix}{operator}({right})){{}}}}"),
                    _ => unreachable!(),
                };
                let logical_start = prefix.len() + operator.len() + 1;
                let expected = if matches!(operator, "<" | "<=" | ">" | ">=" | "==" | "!=") {
                    Some((prefix.len() - 1, prefix.len()))
                } else {
                    None
                };
                h1_assert_rejected(
                    &source,
                    &h1_type_mismatch((logical_start, logical_start + right.len()), expected),
                );
            }
        }
    }
}

fn h1_range_boundary(start: usize, end: usize) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"f0-0005-b-v1","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Recognized construct is outside the profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"range","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"later_adr"}}}}"#
    )
}

#[test]
fn f5_stored_ranges_keep_d01_before_endpoint_type_checking() {
    for operator in ["..<", "..="] {
        for logical in ["t and t", "t or t"] {
            for prefix in [
                "fn Main(){let t=true;let r=0",
                "fn Main(){let t=true;if 0",
                "fn Main(){let t=true;while 0",
            ] {
                let suffix = if prefix.contains("let r=") {
                    ";}"
                } else {
                    "{}}"
                };
                let source = format!("{prefix}{operator}({logical}){suffix}");
                h1_assert_rejected(
                    &source,
                    &h1_range_boundary(prefix.len(), prefix.len() + operator.len()),
                );
            }
        }
    }
}

#[test]
fn f5_range_right_logical_results_use_range_endpoint_diagnostics() {
    // F5-B09/D01: stored ranges keep the published range boundary; direct
    // for ranges require I64 at the incompatible endpoint.
    for (operator, logical) in [
        ("..<", "t and t"),
        ("..<", "t or t"),
        ("..=", "t and t"),
        ("..=", "t or t"),
    ] {
        let prefix = "fn Main(){let t=true;for i in 0";
        let source = format!("{prefix}{operator}({logical}){{}}}}");
        let start = prefix.len() + operator.len() + 1;
        h1_assert_rejected(
            &source,
            &h1_type_mismatch((start, start + logical.len()), None),
        );
    }
}

#[test]
fn f5_right_logical_regressions_keep_left_and_not_controls_exact() {
    let cases = [
        ("fn Main(){let x=(true and true)+1;}", (17, 30)),
        ("fn Main(){let x=1+(not false);}", (19, 28)),
        ("fn Main(){let x=0+(((true and true)));}", (21, 34)),
        ("fn Main(){let t=true;let x=1+(1+(t and t));}", (33, 40)),
        ("fn Main(){let t=true;for i in 0..<((t or t)) {}}", (36, 42)),
    ];
    for (source, span) in cases {
        h1_assert_rejected(source, &h1_type_mismatch(span, None));
    }
    h1_assert_accepted("fn Main(){let t=true;let x=1+2;}");
}

#[test]
fn f5_logical_results_match_statement_and_selector_contexts() {
    for operator in ["and", "or"] {
        let logical = format!("t {operator} t");
        let nested = format!("({logical}) {operator} t");
        let cases = [
            (
                format!("fn Main(){{let t=true;let x:I64={logical};}}"),
                logical.clone(),
                true,
            ),
            (
                format!("fn Main(){{let t=true;var x:I64={logical};}}"),
                logical.clone(),
                true,
            ),
            (
                format!(
                    "fn Main(){{let t=true;match true{{true=>{{let y:I64={logical};}},false=>{{}}}}}}"
                ),
                logical.clone(),
                true,
            ),
            (
                format!("fn G()->I64{{let t=true;return {logical};}}fn Main(){{}}"),
                logical.clone(),
                true,
            ),
            (
                format!("fn Main(){{let t=true;let f=fn [copy t]()->I64{{return {logical};}};}}"),
                logical.clone(),
                true,
            ),
            (
                format!("fn Main(){{let t=true;let a=[1];let x=a[{logical}];}}"),
                logical.clone(),
                false,
            ),
            (
                format!("fn Main(){{let t=true;var a=[1];a[{logical}]=1;}}"),
                logical.clone(),
                false,
            ),
            (
                format!("fn Main(){{let t=true;var m:I64=1;m={logical};}}"),
                logical.clone(),
                true,
            ),
            (
                format!("fn Main(){{let t=true;let x:I64={nested};}}"),
                nested,
                true,
            ),
        ];
        for (source, primary, has_expected_span) in cases {
            let start = source.find(&primary).expect("logical value in source");
            let expected_span = has_expected_span.then(|| {
                let start = source.find("I64").expect("I64 context in source");
                (start, start + 3)
            });
            h1_assert_rejected(
                &source,
                &h1_type_mismatch((start, start + primary.len()), expected_span),
            );
        }
    }

    h1_assert_accepted("fn Main(){let t=true;let x=t;let a=[1];let y=a[0];}");
}

#[test]
fn f5_logical_context_regressions_keep_leaf_and_not_diagnostics() {
    let cases = [
        (
            "fn Main(){let t=true;let a=[1];let x=a[t];}",
            "a[t]",
            2,
            1,
            None,
        ),
        (
            "fn Main(){let t=true;let x:I64=t;}",
            ":I64=t;",
            5,
            1,
            Some((27, 30)),
        ),
        (
            "fn G()->I64{return 1<2;}fn Main(){}",
            "1<2",
            0,
            3,
            Some((8, 11)),
        ),
        (
            "fn Main(){let t=true;let a=[1];let x=a[not t];}",
            "not t",
            0,
            5,
            None,
        ),
    ];
    for (source, marker, offset, length, expected_span) in cases {
        let start = source.find(marker).expect("control expression in source") + offset;
        h1_assert_rejected(
            source,
            &h1_type_mismatch((start, start + length), expected_span),
        );
    }
}
