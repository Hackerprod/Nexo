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
fn reduced_f5_profiles_keep_l08_closed_until_accounting_is_public() {
    let source = "fn Main(){let x=1*2;}";
    for id in [
        "f0-0005-b-v1",
        "f0-0005-b-test-storage-96-v1",
        "f0-0005-b-test-allocation-96-v1",
        "f0-0005-b-test-work-1000000-v1",
    ] {
        let result = compile_scalar_with_profile(
            "case.n",
            source,
            ReducedProfile::from_id(id).unwrap(),
            true,
        );
        let Err(nexo::ir::CompileError::Rejected(errors)) = result else {
            panic!("expected L08 for {id}");
        };
        assert_eq!(errors.len(), 1);
        let d = &errors[0];
        assert_eq!(d.profile_id, id);
        assert_eq!(d.code, "NX-E0006");
        assert_eq!(d.subcause, None);
        assert_eq!(d.stage, Stage::Lower);
        assert_eq!(d.operation, Operation::IrLower);
        assert_eq!(d.feature_id.as_deref(), Some("implementation_limit"));
        let span = d.primary_span.as_ref().unwrap();
        assert_eq!((span.start, span.end), (16, 19));
        assert_eq!(d.data.len(), 1);
        assert_eq!(
            d.data.get("pending_scope"),
            Some(&DataValue::String("L08".into()))
        );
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
