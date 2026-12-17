use nexo::diagnostic::{DataValue, Operation, Stage};
use nexo::interp::{MockEnvironment, Outcome, ReducedExecutionProfile, run_with_limits};
use nexo::ir::{ReducedProfile, compile_scalar_with_profile};

const F5_PROFILES: &[&str] = &[
    "f0-0005-b-v1",
    "f0-0005-b-test-types-32-v1",
    "f0-0005-b-test-flow-32-v1",
    "f0-0005-b-test-flow-global-32-v1",
    "f0-0005-b-test-effects-32-v1",
    "f0-0005-b-test-ir-32-v1",
    "f0-0005-b-test-frames-8-v1",
    "f0-0005-b-test-cells-64-v1",
    "f0-0005-b-test-observations-64-v1",
    "f0-0005-b-test-work-1000000-v1",
    "f0-0005-b-test-storage-96-v1",
    "f0-0005-b-test-allocation-96-v1",
    "f0-0005-b-test-comptime-steps-32-v1",
    "f0-0005-b-test-comptime-depth-8-v1",
    "f0-0005-b-test-comptime-memory-96-v1",
];

#[test]
fn published_f5_profiles_select_the_same_compiler_and_runtime_pipeline() {
    for id in F5_PROFILES {
        let compiler = ReducedProfile::from_id(id).unwrap();
        let runtime = ReducedExecutionProfile::from_id(id).unwrap();
        let program = compile_scalar_with_profile("case.n", "fn Main(){}", compiler, true).unwrap();
        let result = run_with_limits(&program, MockEnvironment::empty(), runtime);
        assert_eq!(result.outcome, Outcome::Unit, "{id}");
        assert!(result.diagnostics.is_empty(), "{id}");
        assert_eq!(result.work_consumed, 2, "{id}");
    }
    assert!(ReducedProfile::from_id("f0-0005-b-test-work-7-v1").is_none());
    assert!(ReducedExecutionProfile::from_id("f0-0005-b-test-work-7-v1").is_none());
}

fn work_family(iterations: u64, blocks: usize, profile: &str, expected_limit: u64) {
    // F0-0005 §9.4: 14*k+14 for the loop, then one tick per empty block.
    let source = format!(
        "fn Main(){{var i=0;while i<{iterations}{{i=i+1;}}{} }}",
        "{}".repeat(blocks)
    );
    // Remove the space in the formatting literal: the ADR source has no separator.
    let source = source.replace(" }", "}");
    let program = compile_scalar_with_profile(
        "case.n",
        &source,
        ReducedProfile::from_id(profile).unwrap(),
        true,
    )
    .unwrap();
    let result = run_with_limits(
        &program,
        MockEnvironment::empty(),
        ReducedExecutionProfile::from_id(profile).unwrap(),
    );
    let total = 14 * iterations + 14 + blocks as u64;
    if total <= expected_limit {
        assert_eq!(result.outcome, Outcome::Unit);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.work_consumed, total);
    } else {
        assert_eq!(total, expected_limit + 1);
        assert_eq!(result.outcome, Outcome::SimulatorFault);
        assert_eq!(result.work_consumed, expected_limit);
        assert_eq!(result.diagnostics.len(), 1);
        let d = &result.diagnostics[0];
        assert_eq!(d.profile_id, profile);
        assert_eq!(d.code, "R0001");
        assert_eq!(d.subcause, None);
        assert_eq!(d.stage, Stage::Runtime);
        assert_eq!(d.operation, Operation::RuntimeLimit);
        let span = d.primary_span.as_ref().unwrap();
        assert_eq!(span.file, "case.n");
        assert_eq!(
            (span.start, span.end),
            ((source.len() - 1) as u64, source.len() as u64)
        );
        assert_eq!(d.data.len(), 3);
        assert_eq!(d.data.get("limit"), Some(&DataValue::UInt(expected_limit)));
        assert_eq!(
            d.data.get("observed"),
            Some(&DataValue::UInt(expected_limit + 1))
        );
        assert_eq!(
            d.data.get("work_consumed"),
            Some(&DataValue::UInt(expected_limit))
        );
    }
}

#[test]
fn reduced_f5_profiles_use_public_verified_lowering() {
    let source = "fn Main(){let x=1*2;}";
    for id in [
        "f0-0005-b-v1",
        "f0-0005-b-test-storage-96-v1",
        "f0-0005-b-test-allocation-96-v1",
        "f0-0005-b-test-work-1000000-v1",
    ] {
        let program = compile_scalar_with_profile(
            "case.n",
            source,
            ReducedProfile::from_id(id).unwrap(),
            true,
        )
        .unwrap();
        let result = run_with_limits(
            &program,
            MockEnvironment::empty(),
            ReducedExecutionProfile::from_id(id).unwrap(),
        );
        assert_eq!(result.outcome, Outcome::Unit);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.work_consumed, 9);
    }
}

#[test]
fn f5_t01_through_t08_public_source_totals_match_the_adr() {
    for (source, expected) in [
        ("fn Main(){for i in 0..<3{}}", 19),
        ("fn Main(){for i in 0..=2{}}", 20),
        ("fn Main(){for x in [1,2,3]{}}", 20),
        ("fn Main(){let b=false and true;}", 7),
        ("fn Main(){let b=true and false;}", 9),
        ("fn Main(){let b=true or false;}", 7),
        ("fn Main(){let b=false or true;}", 9),
        ("fn Main(){var x=1;x+=2;}", 11),
    ] {
        let profile = ReducedProfile::F5Normal;
        for run_entry in [false, true] {
            let program =
                compile_scalar_with_profile("case.n", source, profile, run_entry).unwrap();
            let result = run_with_limits(
                &program,
                MockEnvironment::empty(),
                ReducedExecutionProfile::F5Normal,
            );
            assert_eq!(result.outcome, Outcome::Unit, "{source}");
            assert!(result.diagnostics.is_empty(), "{source}");
            assert_eq!(result.work_consumed, expected, "{source}");
        }
    }
}

fn assert_array_quota(source: &str, profile: &str, expected: Option<(&str, u64, u64, u64, u64)>) {
    for run_entry in [false, true] {
        let program = compile_scalar_with_profile(
            "case.n",
            source,
            ReducedProfile::from_id(profile).unwrap(),
            run_entry,
        )
        .unwrap();
        let result = run_with_limits(
            &program,
            MockEnvironment::empty(),
            ReducedExecutionProfile::from_id(profile).unwrap(),
        );
        match expected {
            None => {
                assert_eq!(result.outcome, Outcome::Unit, "{profile} {source}");
                assert!(result.diagnostics.is_empty(), "{profile} {source}");
            }
            Some((kind, limit, observed, start, end)) => {
                assert_eq!(
                    result.outcome,
                    Outcome::SimulatorFault,
                    "{profile} {source}"
                );
                assert_eq!(result.diagnostics.len(), 1);
                let d = &result.diagnostics[0];
                assert_eq!(d.profile_id, profile);
                assert_eq!(d.code, "R0002");
                assert_eq!(d.subcause, None);
                assert_eq!(d.stage, Stage::Runtime);
                assert_eq!(d.operation, Operation::RuntimeLimit);
                let span = d.primary_span.as_ref().unwrap();
                assert_eq!(span.file, "case.n");
                assert_eq!((span.start, span.end), (start, end));
                assert_eq!(d.data.len(), 3);
                assert_eq!(
                    d.data.get("runtime_budget_kind"),
                    Some(&DataValue::String(kind.into()))
                );
                assert_eq!(d.data.get("limit"), Some(&DataValue::UInt(limit)));
                assert_eq!(d.data.get("observed"), Some(&DataValue::UInt(observed)));
            }
        }
    }
}

#[test]
fn f5_q01_literal_and_growth_frontiers_are_independent() {
    let literal64 = "fn Main(){let a=[0,0];}";
    let literal96 = "fn Main(){let a=[0,0,0];}";
    let literal128 = "fn Main(){let a=[0,0,0,0];}";
    for (profile, kind) in [
        ("f0-0005-b-test-storage-96-v1", "array_storage_bytes"),
        ("f0-0005-b-test-allocation-96-v1", "array_allocation_bytes"),
    ] {
        assert_array_quota(literal64, profile, None);
        assert_array_quota(literal96, profile, None);
        assert_array_quota(literal128, profile, Some((kind, 96, 128, 16, 25)));
    }
    let first = "fn Main(){var a=[0];Push(edit a,1);}";
    let second = "fn Main(){var a=[0];Push(edit a,1);Push(edit a,2);}";
    for (profile, kind, observed) in [
        ("f0-0005-b-test-storage-96-v1", "array_storage_bytes", 192),
        (
            "f0-0005-b-test-allocation-96-v1",
            "array_allocation_bytes",
            224,
        ),
    ] {
        assert_array_quota(first, profile, None);
        let start = second.rfind("Push").unwrap() as u64;
        let end = second.rfind(";").unwrap() as u64;
        assert_array_quota(second, profile, Some((kind, 96, observed, start, end)));
    }
}

#[test]
fn f5_work_boundaries_keep_first_denied_tick_and_full_candidate() {
    for blocks in [7, 8, 9] {
        work_family(71_427, blocks, "f0-0005-b-test-work-1000000-v1", 1_000_000);
    }
    for blocks in [1, 2, 3] {
        work_family(1_142_856, blocks, "f0-0005-b-v1", 16_000_000);
    }
}

fn q02_source(last_iterations: u64) -> String {
    let mut source = String::from("fn Main(){");
    for j in 0..8 {
        let bound = if j == 7 { last_iterations } else { 32768 };
        source.push_str(&format!(
            "var a{j}:Array<I64>=[];for i in 0..<{bound}{{Push(edit a{j},0);}}for i in 0..<{bound}{{Pop(edit a{j});}}"
        ));
    }
    source.push('}');
    source
}

fn q03_source(iterations: u64) -> String {
    let zeros = vec!["0"; 1024].join(",");
    format!("fn Main(){{for i in 0..<{iterations}{{let a=[{zeros}];}}}}")
}

#[test]
fn f5_q02_storage_normal_limit_fails_at_a7_growth_with_full_peak() {
    for (bound, expected) in [
        (16384, None),
        (
            32768,
            Some(("array_storage_bytes", 8_388_608, 8_912_896, 680, 695)),
        ),
    ] {
        assert_array_quota(&q02_source(bound), "f0-0005-b-v1", expected);
    }
}

#[test]
fn f5_q03_allocation_normal_limit_counts_all_completed_loops() {
    for (iterations, expected) in [
        (2047, None),
        (2048, None),
        (
            2049,
            Some(("array_allocation_bytes", 67_108_864, 67_141_632, 34, 2083)),
        ),
    ] {
        assert_array_quota(&q03_source(iterations), "f0-0005-b-v1", expected);
    }
}

#[test]
fn for_array_call_iterand_uses_distinct_source_loan_identity() {
    for source in [
        "fn Main(){let f=fn ()->Array<I64>{return [1];};for x in f(){}}",
        "fn Main(){let f=fn ()->Array<I64>{return [1];};for x in (f()){} }",
        "fn Main(){let f2=fn (a:view Array<I64>)->Array<I64>{return a;};for x in f2([2]){}}",
    ] {
        let program =
            compile_scalar_with_profile("case.n", source, ReducedProfile::F5Normal, true).unwrap();
        let result = run_with_limits(
            &program,
            MockEnvironment::empty(),
            ReducedExecutionProfile::F5Normal,
        );
        assert_eq!(result.outcome, Outcome::Unit, "{source}");
        assert!(result.diagnostics.is_empty(), "{source}");
    }
}

#[test]
fn analysis_diagnostics_report_the_requested_f5_profile_id() {
    // D' r3 (F2): a variant that swapped two profile selectors survived the full suites because
    // no test pinned the profile id of a diagnostic produced during analysis (before runtime).
    for id in F5_PROFILES {
        let compiler = ReducedProfile::from_id(id).unwrap();
        let error =
            compile_scalar_with_profile("case.n", "fn Main(){let x=true*2;}", compiler, true)
                .expect_err("a Bool operand of `*` is rejected during analysis");
        let nexo::ir::CompileError::Rejected(diagnostics) = error else {
            panic!("{id}: expected a semantic rejection");
        };
        assert!(!diagnostics.is_empty(), "{id}");
        for d in &diagnostics {
            assert_eq!(d.profile_id, *id, "{id}: diagnostic {}", d.code);
        }
    }
}
