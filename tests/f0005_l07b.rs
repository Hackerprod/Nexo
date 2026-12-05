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

fn diagnostic_object(response: &str) -> String {
    let marker = "\"diagnostics\":[";
    let start = response.find(marker).unwrap() + marker.len();
    let end = response.rfind("]}").unwrap();
    response[start..end].to_owned()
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
fn array_intrinsics_propagate_tainted_root_types_without_cascades() {
    // An initializer error already owns the diagnostic. Intrinsic domain and
    // element checks must propagate its taint instead of inventing E0103.
    let cases = [
        (
            "fn Main(){var a=[1,true];Push(edit a,1);}",
            type_mismatch("I64", 17, 18, "Bool", 19, 23),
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

#[test]
fn deferred_join_arrays_arguments_keep_main_diagnostics() {
    // D47: deferred syntax preserves main's generic inline literal rule, but
    // does not apply new context to a named second operand.
    for source in [
        "fn Main(){let a=[true];let b=[[1]];let c=JoinArrays(a,b);var e:Array<I64>=[];}",
        "fn Main(){var v1=[[]];var v4=[[1],[2]];let v5=JoinArrays(v4,v1);}",
        "fn Main(){var a=[1];var b=[];let c=JoinArrays(a,b);}",
        "fn Main(){var a=[1];var b=[];let c=JoinArrays(b,a);}",
        "fn Main(){var a=[1];let c=JoinArrays(a,[None]);}",
        "fn Main(){var a=[1];Push(edit a,None);}",
        "fn Main(){var a=[];Push(edit a,None);}",
    ] {
        let candidate = both(source);
        assert_eq!(candidate[0], candidate[1], "{source}: {:?}", candidate);
        assert_eq!(candidate[0].0, 1, "{source}: {}", candidate[0].1);
        assert!(
            !candidate[0].1.contains("internal_error"),
            "{source}: {}",
            candidate[0].1
        );
    }
}

#[test]
fn deferred_syntax_keeps_f5_a01_a03_and_none_at_the_main_boundary() {
    for source in [
        "fn Main(){let a=[];}",
        "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}",
        "fn Main(){var a=[1];Push(edit a,None);}",
        "fn Main(){var q=[];var a=[1];Push(edit a,None);}",
    ] {
        let outputs = both(source);
        assert_eq!(outputs[0], outputs[1], "{source}: {outputs:?}");
        assert_eq!(outputs[0].0, 1, "{source}: {}", outputs[0].1);
        assert!(
            !outputs[0].1.contains("NX-E0102"),
            "{source}: {}",
            outputs[0].1
        );
        if source.contains("Push(") && !source.contains("None") {
            assert!(
                outputs[0].1.contains("NX-E0103"),
                "{source}: {}",
                outputs[0].1
            );
            assert!(
                outputs[0].1.contains("\"pending_scope\":\"L07\""),
                "{source}: {}",
                outputs[0].1
            );
        }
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
    let expected = l07(38, 42);
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{source}: {output}");
        assert_eq!(output, expected, "{source}");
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
    let expected = l07(30, 34);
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
        for (exit, output) in both(source) {
            assert_eq!(exit, 1, "{source}: {output}");
            assert!(!output.contains("internal_error"), "{source}: {output}");
        }
    }
}

#[test]
fn deferred_api_cases_keep_the_main_diagnostic_json() {
    let cases = [
        (
            "fn Main(){var a=[[]];Push(edit a[0],1);let c=JoinArrays(a[0],a[0]);}",
            rejected_diagnostics(&[
                deferred_array(17, 19),
                diagnostic_object(&l07(21, 25)),
                diagnostic_object(&l07(45, 55)),
            ]),
        ),
        (
            "fn Main(){var a=[[]];Push(edit a[0],1);let c=JoinArrays(a[0],[2]);}",
            rejected_diagnostics(&[
                deferred_array(17, 19),
                diagnostic_object(&l07(21, 25)),
                diagnostic_object(&l07(45, 55)),
            ]),
        ),
        (
            "fn Main(){var a=[0];let c=JoinArrays([],a);}",
            rejected_diagnostics(&[diagnostic_object(&l07(26, 36)), deferred_array(37, 39)]),
        ),
        (
            "fn Main(){var a=[];let c=JoinArrays(a,[]);}",
            rejected_diagnostics(&[deferred_array(16, 18), diagnostic_object(&l07(25, 35))]),
        ),
        (
            "fn Main(){var a=[1];let x:Array<I64>=[[]][0];Push(edit a,2);}",
            l07(45, 49),
        ),
        ("fn Main(){let v=[1];let c=JoinArrays(v,[]);}", l07(26, 36)),
        (
            "fn Main(){let t=true;var a=[];let x=a[t and t];Push(edit a,1);}",
            rejected_diagnostics(&[deferred_array(27, 29), diagnostic_object(&l07(47, 51))]),
        ),
        (
            "fn Main(){var a=[];let x=Pop(edit a);Push(edit a,1);}",
            rejected_diagnostics(&[
                deferred_array(16, 18),
                diagnostic_object(&l07(25, 28)),
                diagnostic_object(&l07(37, 41)),
            ]),
        ),
        (
            "fn Main(){let t=true;var a=[];a[t and t]=1;Push(edit a,1);}",
            l07(43, 47),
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
    for (exit, output) in both(source) {
        assert_eq!(exit, 1, "{output}");
        assert!(output.contains("\"stage\":\"lower\""), "{output}");
        assert!(output.contains("\"pending_scope\":\"L08\""), "{output}");
        assert!(output.contains("NX-E0006"), "{output}");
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
