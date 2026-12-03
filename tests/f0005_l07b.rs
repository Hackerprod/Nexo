//! F5-L07b: public typing of the Array prelude API.
//!
//! Type expectations and spans below are transcribed from F0-0005 §4.1,
//! §8.2, §9.1, §9.2 and §9.2.2. Runtime acceptance remains behind L08.

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const F5: &str = "f0-0005-b-v1";

fn invoke(verb: &str, source: &str) -> (i32, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = format!(
        "C:/nexo-work/tmp/f0005-l07b-{}-{}",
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

fn l08(start: u64, end: u64) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"lower","message":"Capacidad pendiente de implementación en L08.","operation":"ir.lower","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"L08"}}}}]}}"#
    )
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

fn non_array_root() -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{F5}","code":"NX-E0102","subcause":"not_indexable","rule":"NX-E0102/not_indexable","explanation_id":"NX-E0102/not_indexable","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":29,"end":35}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":29,"end":35}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"domain:array","found_type":"Option<I64>"}}}}]}}"#
    )
}

fn rejected(diagnostic: &str) -> String {
    format!(
        r#"{{"schema_version":1,"profile_id":"{F5}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{diagnostic}]}}"#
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
fn push_constructor_type_mismatch_uses_the_array_element_context() {
    // D1 extends the F5-A02 diagnostic shape to a constructor value. The
    // expected type is the first Array element; the found type is Option<I64>.
    for (source, expected) in [
        (
            "fn Main(){var a=[1];Push(edit a,Some(1));}",
            type_mismatch("I64", 17, 18, "Option<I64>", 32, 39),
        ),
        (
            "fn Main(){var a=[true];Push(edit a,Some(false));}",
            type_mismatch("Bool", 17, 21, "Option<Bool>", 35, 46),
        ),
        (
            "fn Main(){var a=[1];Push(edit a,Ok(1));}",
            type_mismatch("I64", 17, 18, "Result<I64,I64>", 32, 37),
        ),
        (
            "fn Main(){var a=[1];Push(edit a,Err(1));}",
            type_mismatch("I64", 17, 18, "Result<I64,I64>", 32, 38),
        ),
        (
            "fn Main(){var a=[1];var b=[2];Push(edit a,Pop(edit b));}",
            type_mismatch("I64", 17, 18, "Option<I64>", 42, 53),
        ),
        (
            "fn Main(){var a=[[1]];Push(edit a,[Some(1)]);}",
            type_mismatch("I64", 17, 20, "Option<I64>", 35, 42),
        ),
    ] {
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, expected, "{source}");
        }
    }

    // None keeps its A2-unresolved component behavior; with an Option element
    // the concrete array context resolves it and only L08 remains.
    let source = "fn Main(){var a:Array<Option<I64>>=[];Push(edit a,None);}";
    let expected = l08(38, 42);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(output, expected, "{source}");
    }
}

#[test]
fn a_push_on_an_empty_array_establishes_the_element_type() {
    // F5-A03: the first Push fixes T from its value, then the later value fails.
    let negative = "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}";
    let expected = type_mismatch("I64", 31, 32, "Bool", 46, 50);
    for (exit, output) in both(negative) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }
}

#[test]
fn unconstrained_empty_array_stays_unresolved_and_annotation_reaches_l08() {
    let unresolved = "fn Main(){let a=[];}";
    let expected = rejected(&deferred_array(16, 18));
    for (exit, output) in both(unresolved) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
    }

    let annotated = "fn Main(){var a:Array<I64>=[];Push(edit a,1);}";
    let expected = l08(30, 34);
    for (exit, output) in both(annotated) {
        assert_eq!(exit, 1, "{output}");
        assert_eq!(output, expected);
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
fn valid_array_intrinsics_reach_the_l08_barrier_and_l06_stays_pending() {
    // F5-H07 transitions from L07/types to L08/lower after L07b.
    for (source, start, end) in [
        ("fn Main(){var a=[1];Push(edit a,2);}", 20, 24),
        ("fn Main(){var a=[];Push(edit a,1);}", 19, 23),
        ("fn Main(){var a=[1];let x=Pop(edit a);}", 26, 29),
        ("fn Main(){let a=[1];let b=JoinArrays(a,a);}", 26, 36),
        (
            "fn Add(a:edit Array<I64>){Push(edit a,0);}fn Main(){var a=[0];Add(edit a);}",
            26,
            30,
        ),
    ] {
        let expected = l08(start, end);
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert_eq!(output, expected, "{source}");
        }
    }

    // F5-H06 remains L06/types; L07b does not retire For Array.
    let source = "fn Main(){for x in [1]{}}";
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert!(output.contains("\"pending_scope\":\"L06\""), "{output}");
        assert!(output.contains("\"stage\":\"types\""), "{output}");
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
        let expected = l07(start, end);
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            let mismatch = output
                .bytes()
                .zip(expected.bytes())
                .position(|(actual, expected)| actual != expected)
                .unwrap_or_else(|| output.len().min(expected.len()));
            assert_eq!(
                output, expected,
                "{source}; first difference at byte {mismatch}"
            );
        }
    }
}

#[test]
fn push_rejects_a_non_array_root_even_when_its_payload_is_numeric() {
    // The inverse M9 mutation omitted the root array-domain check.
    let source = "fn Main(){var x=Some(1);Push(edit x,1);}";
    let expected = non_array_root();
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(output, expected, "{source}");
    }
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
