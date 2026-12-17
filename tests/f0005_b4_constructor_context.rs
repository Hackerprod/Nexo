//! Constructor typing at the public F5 Array API boundary.

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const PROFILE: &str = "f0-0005-b-v1";

fn invoke(verb: &str, source: &str) -> (i32, String) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let directory = std::env::temp_dir().join(format!(
        "f5-b4-constructor-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("case.n"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexo"))
        .current_dir(&directory)
        .args([verb, "case.n", "--profile", PROFILE, "--format", "json"])
        .output()
        .unwrap();
    fs::remove_dir_all(&directory).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap().trim().to_owned(),
    )
}

fn success(verb: &str, stdout: &str, observations: &str, bytes: usize) -> String {
    let kind = if verb == "check" { "checked" } else { "unit" };
    format!(
        r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"{kind}"}},"stdout":{stdout},"events":[],"observations":{observations},"observation_bytes":{bytes},"reserved_observation_bytes":0,"diagnostics":[]}}"#
    )
}

fn assert_accepts(source: &str, run_stdout: &str, run_observations: &str, run_bytes: usize) {
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, source);
        assert_eq!(exit, 0, "{source}: {verb}: {output}");
        let expected = if verb == "check" {
            success(verb, "[]", "[]", 0)
        } else {
            success(verb, run_stdout, run_observations, run_bytes)
        };
        assert_eq!(output, expected, "{source}: {verb}");
    }
}

#[test]
fn determined_constructors_do_not_contaminate_array_intrinsics() {
    let cases = [
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s:Option<I64>=Some(1);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;}",
        "fn Main(){let s=Some([]);var a:Array<I64>=[];Push(edit a,1);let t:Option<Array<I64>>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=None;let t:Option<I64>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Ok(1);let t:Result<I64,I64>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Err(1);let t:Result<I64,I64>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=[];let t:Array<I64>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some(Some(1));let t:Option<Option<I64>>=s;}",
        "fn Main(){let s=Some(1);var a:Array<I64>=[];Push(edit a,1);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s:Option<I64>=None;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let r:Result<I64,I64>=Ok(1);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let r:Result<I64,I64>=Err(1);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some(Some(1));}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s:Option<Array<I64>>=Some([]);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some(a);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);var s:Option<I64>=Some(1);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Pop(edit a);AssertEq(s,Some(1));}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let b=JoinArrays(a,[2]);AssertEq(b,[1,2]);let s=Some(1);}",
        "fn Main(){var a:Array<I64>=[];if true{Push(edit a,1);let s=Some(1);}}",
        "fn Main(){var a:Array<I64>=[];while false{Push(edit a,1);let s=Some(1);}}",
        "fn Main(){var a:Array<I64>=[];match true{true=>{Push(edit a,1);let s=Some(1);},false=>{}}}",
        "fn Main(){var a:Array<I64>=[];for i in 0..<1{Push(edit a,i);let s=Some(i);}}",
        "fn Main(){var a:Array<I64>=[];var f=fn [edit a](){Push(edit a,1);let s=Some(1);};edit f();}",
        "fn F(x:view Option<I64>){}fn Main(){var a:Array<I64>=[];Push(edit a,1);F(None);}",
        "fn F()->Result<I64,I64>{var a:Array<I64>=[];Push(edit a,1);return Ok(1);}fn Main(){F();}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let f=fn []()->Result<I64,I64>{return Ok(1);};}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let x:Option<I64>=None;AssertEq(x,None);}",
        "fn Main(){var a:Array<I64>=[];let s=Some([]);Pop(edit a);let t:Option<Array<I64>>=s;}",
        "fn Main(){var a:Array<I64>=[];JoinArrays(a,[1]);let s=None;let t:Option<I64>=s;}",
        "fn Main(){var a:Array<I64>=[];let s=Ok(1);JoinArrays(a,[1]);let t:Result<I64,I64>=s;}",
        "fn Main(){var a:Array<I64>=[];let s=Err(1);Pop(edit a);let t:Result<I64,I64>=s;}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);var s=Some([]);let t:Option<Array<I64>>=s;}",
        "fn Accept(x:view Option<Array<I64>>){}fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);Accept(s);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=Some([]);AssertEq(s,t);}",
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);var t:Option<Array<I64>>=Some([]);t=s;}",
        "fn F()->Option<Array<I64>>{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);return s;}fn Main(){F();}",
        "gen fn G()->I64{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;yield 1;}fn Main(){for x in G(){AssertEq(x,1);}}",
        "fn Main(){if true{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;}}",
        "fn Main(){while false{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;}}",
        "fn Main(){match true{true=>{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;},false=>{}}}",
        "fn Main(){for i in 0..<1{var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;}}",
        "fn Main(){var f=fn [](){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);let t:Option<Array<I64>>=s;};edit f();}",
    ];
    for source in cases {
        assert_accepts(source, "[]", "[]", 0);
    }
}

#[test]
fn normative_array_api_and_sort_program_execute() {
    let api = r#"fn Main(){
    var a:Array<I64>=[];
    Push(edit a,1);
    var b=a;
    Push(edit b,2);
    AssertEq(a,[1]);
    AssertEq(b,[1,2]);
    AssertEq(Pop(edit b),Some(2));
    AssertEq(Pop(edit b),Some(1));
    let empty:Option<I64>=Pop(edit b);
    AssertEq(empty,None);
    AssertEq(JoinArrays(a,b),[1]);
    var count=0;
    for i in 9223372036854775807..=9223372036854775807{
        AssertEq(i,9223372036854775807);
        count+=1;
    }
    AssertEq(count,1);
    for i in 2..<2{count+=1;}
    for i in 3..=2{count+=1;}
    AssertEq(count,1);
}
"#;
    assert_accepts(api, "[]", "[]", 0);
    assert_accepts(
        include_str!("../corpus/objetivo/19_ordenacion.n"),
        r#"["[1, 2, 2, 4, 5]","[1, 2, 2, 4, 5, 8, 9]"]"#,
        r#"[{"channel":"stdout","text":"[1, 2, 2, 4, 5]"},{"channel":"stdout","text":"[1, 2, 2, 4, 5, 8, 9]"}]"#,
        38,
    );
}

fn diagnostic(
    code: &str,
    subcause: &str,
    operation: &str,
    start: usize,
    end: usize,
    data: &str,
) -> String {
    let rule = if subcause == "null" {
        code.to_owned()
    } else {
        format!("{code}/{}", subcause.trim_matches('"'))
    };
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{PROFILE}","code":"{code}","subcause":{subcause},"rule":"{rule}","explanation_id":"{rule}","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"{operation}","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{data}}}"#
    )
}

fn mismatch_with_witness(
    start: usize,
    end: usize,
    expected_start: usize,
    expected_end: usize,
    expected_type: &str,
    found_type: &str,
) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{PROFILE}","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[{{"role":"expected_type","span":{{"file":"case.n","start":{expected_start},"end":{expected_end}}}}},{{"role":"found_type","span":{{"file":"case.n","start":{start},"end":{end}}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"{expected_type}","found_type":"{found_type}"}}}}"#
    )
}

#[test]
fn push_value_fixes_open_array_element_and_reports_later_conflict() {
    let negative = "fn Main(){var a=[];Push(edit a,1);Push(edit a,true);}";
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
        mismatch_with_witness(46, 50, 31, 32, "I64", "Bool")
    );
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, negative);
        assert_eq!(exit, 1, "{verb}: {output}");
        assert_eq!(output, expected, "{verb}");
    }
    assert_accepts(
        "fn Main(){var a=[];Push(edit a,1);Push(edit a,2);AssertEq(a,[1,2]);}",
        "[]",
        "[]",
        0,
    );
    assert_accepts("fn Main(){var a=[];Push(edit a,1);}", "[]", "[]", 0);
}

#[test]
fn push_witness_flows_through_control_and_array_consumers() {
    let positives = [
        "fn Main(){var a=[];Push(edit a,1);let x=Pop(edit a);AssertEq(x,Some(1));}",
        "fn Main(){var a=[];let x=Pop(edit a);Push(edit a,1);AssertEq(x,None);}",
        "fn Main(){var a=[];Push(edit a,1);let b=JoinArrays(a,[2]);AssertEq(b,[1,2]);}",
        "fn Main(){var a=[];let b=JoinArrays(a,a);Push(edit a,1);AssertEq(b,[]);}",
        "fn Main(){var a=[];let x=[Pop(edit a)];Push(edit a,1);AssertEq(x[0],None);}",
        "fn Main(){var a=[];let x=[JoinArrays(a,a)];Push(edit a,1);AssertEq(Len(x[0]),0);}",
        "fn Main(){var a=[];Push(edit a,1);if true{Push(edit a,2);}AssertEq(a,[1,2]);}",
        "fn Main(){var a=[];if true{Push(edit a,1);}AssertEq(a,[1]);}",
        "fn Main(){var a=[];while false{Push(edit a,2);}Push(edit a,1);AssertEq(a,[1]);}",
        "fn Main(){var a=[];match true{true=>{Push(edit a,1);},false=>{}}AssertEq(a,[1]);}",
        "fn Main(){var a=[];for i in 0..<2{Push(edit a,i);}AssertEq(a,[0,1]);}",
        "fn Main(){var a=[];var f=fn [edit a](){Push(edit a,1);AssertEq(a,[1]);};edit f();}",
        "fn Main(){var a=[];Push(edit a,Some(1));AssertEq(a,[Some(1)]);}",
        "fn Main(){var a=[];Push(edit a,Ok(1));let t:Array<Result<I64,Bool>>=a;AssertEq(Len(t),1);}",
        "fn Main(){var a=[];let r:Result<I64,Bool>=Ok(1);Push(edit a,r);Push(edit a,Ok(2));AssertEq(Len(a),2);}",
        "fn Main(){var a=[[]];Push(edit a[0],1);AssertEq(a,[[1]]);}",
        "fn Main(){var a=[[]];let x=Pop(edit a[0]);Push(edit a[0],1);AssertEq(x,None);}",
        "fn Main(){var a=[[]];let x=JoinArrays(a[0],a[0]);Push(edit a[0],1);AssertEq(x,[]);}",
        "fn Main(){var a=[[]];Push(edit a[0],1);let x=JoinArrays(a[0],a[0]);AssertEq(x,[1,1]);}",
        "fn Main(){var a=[];Push(edit a,[1]);AssertEq(a,[[1]]);}",
    ];
    for source in positives {
        assert_accepts(source, "[]", "[]", 0);
    }
}

#[test]
fn later_push_conflict_keeps_the_first_witness_in_each_shape() {
    let negatives = [
        (
            "fn Main(){var a=[];Push(edit a,[1]);Push(edit a,[true]);}",
            49,
            53,
            31,
            34,
        ),
        (
            "fn Main(){var a=[];Push(edit a,Some(1));Push(edit a,Some(true));}",
            57,
            61,
            31,
            38,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);if true{Push(edit a,true);}}",
            54,
            58,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);let x=Pop(edit a);Push(edit a,true);}",
            64,
            68,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);let b=JoinArrays(a,[2]);Push(edit a,true);}",
            70,
            74,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);while false{Push(edit a,true);}}",
            58,
            62,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);match true{true=>{Push(edit a,true);},false=>{}}}",
            64,
            68,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);for i in 0..<1{Push(edit a,true);}}",
            61,
            65,
            31,
            32,
        ),
        (
            "fn Main(){var a=[];Push(edit a,1);var f=fn [edit a](){Push(edit a,true);};edit f();}",
            66,
            70,
            31,
            32,
        ),
    ];
    for (source, start, end, expected_start, expected_end) in negatives {
        let expected = format!(
            r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
            mismatch_with_witness(start, end, expected_start, expected_end, "I64", "Bool")
        );
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, source);
            assert_eq!(exit, 1, "{source}: {verb}: {output}");
            assert_eq!(output, expected, "{source}: {verb}");
        }
    }
    let result_conflict =
        "fn Main(){var a=[];let r:Result<I64,Bool>=Ok(1);Push(edit a,r);Push(edit a,true);}";
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
        mismatch_with_witness(75, 79, 60, 61, "Result<I64,Bool>", "Bool")
    );
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, result_conflict);
        assert_eq!(exit, 1, "{verb}: {output}");
        assert_eq!(output, expected, "{verb}");
    }
}

fn pending_l07(start: usize, end: usize) -> String {
    format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{PROFILE}","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Capacidad pendiente de implementación en L07.","operation":"types.check","primary_span":{{"file":"case.n","start":{start},"end":{end}}},"related_spans":[],"cause_chain":[],"feature_id":"implementation_limit","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"L07"}}}}"#
    )
}

#[test]
fn untyped_constructors_keep_their_inference_errors() {
    for (source, diagnostics) in [
        (
            "fn Main(){let r=None;}",
            vec![diagnostic(
                "NX-E0113",
                "null",
                "types.infer",
                16,
                20,
                r#"{"unresolved_components":["$.some"]}"#,
            )],
        ),
        (
            "fn Main(){let r=Ok(1);}",
            vec![diagnostic(
                "NX-E0113",
                "null",
                "types.infer",
                16,
                21,
                r#"{"unresolved_components":["$.err"]}"#,
            )],
        ),
        (
            "fn Main(){let r=Err(1);}",
            vec![diagnostic(
                "NX-E0113",
                "null",
                "types.infer",
                16,
                22,
                r#"{"unresolved_components":["$.ok"]}"#,
            )],
        ),
        (
            "fn Main(){let a=[];}",
            vec![diagnostic("NX-E0103", "null", "types.infer", 16, 18, "{}")],
        ),
        (
            "fn Main(){var a:Array<I64>=[];Push(edit a,1);let r=None;}",
            vec![
                pending_l07(30, 34),
                diagnostic(
                    "NX-E0113",
                    "null",
                    "types.infer",
                    51,
                    55,
                    r#"{"unresolved_components":["$.some"]}"#,
                ),
            ],
        ),
        (
            "fn Main(){var a=[];let t=true;a[t and t]=1;Push(edit a,1);}",
            vec![format!(
                r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{PROFILE}","code":"NX-E0102","subcause":"type_mismatch","rule":"NX-E0102/type_mismatch","explanation_id":"NX-E0102/type_mismatch","severity":"error","stage":"types","message":"Invalid name, call or type in the proposed profile.","operation":"types.check","primary_span":{{"file":"case.n","start":32,"end":39}},"related_spans":[{{"role":"found_type","span":{{"file":"case.n","start":32,"end":39}}}}],"cause_chain":[],"feature_id":null,"unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"expected_type":"I64","found_type":"Bool"}}}}"#
            )],
        ),
        (
            "fn Main(){var a=[];let x=Pop(edit a);}",
            vec![
                diagnostic("NX-E0103", "null", "types.infer", 16, 18, "{}"),
                pending_l07(25, 28),
            ],
        ),
        (
            "fn Main(){var a=[];let x=JoinArrays(a,a);}",
            vec![
                diagnostic("NX-E0103", "null", "types.infer", 16, 18, "{}"),
                pending_l07(25, 35),
            ],
        ),
        (
            "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Some([]);}",
            vec![
                pending_l07(30, 34),
                diagnostic("NX-E0103", "null", "types.infer", 56, 58, "{}"),
            ],
        ),
    ] {
        let expected = format!(
            r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{}]}}"#,
            diagnostics.join(",")
        );
        for verb in ["check", "run"] {
            let (exit, output) = invoke(verb, source);
            assert_eq!(exit, 1, "{source}: {verb}: {output}");
            assert_eq!(output, expected, "{source}: {verb}");
        }
    }
}

#[test]
fn string_result_type_waits_for_its_own_language_cut() {
    let source =
        "fn Main(){var a:Array<I64>=[];Push(edit a,1);let s=Ok(1);let t:Result<I64,Str>=s;}";
    let error = format!(
        r#"{{"schema_version":1,"diagnostic_namespace":"Nexo-proposed-v1","profile_id":"{PROFILE}","code":"NX-E0006","subcause":null,"rule":"NX-E0006","explanation_id":"NX-E0006","severity":"error","stage":"types","message":"Recognized construct is outside the profile.","operation":"types.check","primary_span":{{"file":"case.n","start":74,"end":77}},"related_spans":[],"cause_chain":[],"feature_id":"unsupported_type","unexpected_token":null,"expected_tokens":[],"expected_tokens_kind":null,"parser_context":null,"recognized_prefix":null,"repair":[],"data":{{"pending_scope":"later_adr","type_spelling":"Str"}}}}"#
    );
    let expected = format!(
        r#"{{"schema_version":1,"profile_id":"{PROFILE}","outcome":{{"kind":"rejected"}},"stdout":[],"events":[],"observations":[],"observation_bytes":0,"reserved_observation_bytes":0,"diagnostics":[{error}]}}"#
    );
    for verb in ["check", "run"] {
        let (exit, output) = invoke(verb, source);
        assert_eq!(exit, 1, "{verb}: {output}");
        assert_eq!(output, expected, "{verb}");
    }
}
