//! Temporary F5 capability boundaries keyed by AST nodes or resolved prelude identities.

use crate::check::names;
use crate::diagnostic::{DataValue, Diagnostic, Operation, Span, Stage};
use crate::frontend::parse::{Block, ConstDecl, Else, Expr, Function, Statement};

pub(crate) fn diagnostic(scope: &'static str, span: Span) -> Box<Diagnostic> {
    let mut error = names::diagnostic("NX-E0006", None, Stage::Types, Operation::TypesCheck, span);
    error.feature_id = Some("implementation_limit".into());
    error.message = format!("Capacidad pendiente de implementación en {scope}.");
    error
        .data
        .insert("pending_scope".into(), DataValue::String(scope.into()));
    error
}

pub(crate) fn intrinsic_scope(identity: &str) -> Option<&'static str> {
    crate::prelude::f5_array_intrinsic(identity).map(|_| "L07")
}

pub(crate) fn range_for(iterable: &Expr) -> bool {
    let mut node = iterable;
    while let Expr::Group(inner, _) = node {
        node = inner;
    }
    matches!(node, Expr::Binary { op, .. } if op == "..<" || op == "..=")
}

pub(crate) fn range_outside_for(span: Span) -> Box<Diagnostic> {
    let mut error = names::diagnostic("NX-E0006", None, Stage::Types, Operation::TypesCheck, span);
    error.feature_id = Some("range".into());
    error.message = "Recognized construct is outside the profile.".into();
    error.data.insert(
        "pending_scope".into(),
        DataValue::String("later_adr".into()),
    );
    error
}

pub(crate) fn const_pending(declaration: &ConstDecl) -> Box<Diagnostic> {
    diagnostic("L09", declaration.const_span.clone())
}

/// Detects syntax that keeps the containing function on the established L07 path.
/// This is deliberately context-free: any empty array, `None`, or call to `Some`,
/// `Ok`, or `Err` is sufficient, wherever it appears in the function.
fn walk_deferred_constructor_syntax(
    function: &Function,
    mut visit: impl FnMut(&'static str, &[&'static str]),
) -> bool {
    #[derive(Clone, Copy)]
    enum Node<'a> {
        Block(&'a Block),
        Statement(&'a Statement),
        Expr(&'a Expr, bool),
    }
    struct NodePositions {
        variant: &'static str,
        children: Vec<&'static str>,
        deferred: bool,
    }
    fn children<'a>(node: Node<'a>) -> (NodePositions, Vec<(&'static str, Node<'a>)>) {
        let mut children = Vec::new();
        let mut add = |position, child| children.push((position, child));
        let mut deferred = false;
        let variant = match node {
            Node::Block(block) => {
                for statement in block.statements.iter().rev() {
                    add("Statement", Node::Statement(statement));
                }
                "Block"
            }
            Node::Statement(statement) => match statement {
                Statement::Let {
                    annotation, value, ..
                } => {
                    let typed_empty_array =
                        matches!(annotation, Some(crate::frontend::parse::Type::Array(..)));
                    add("Value", Node::Expr(value, typed_empty_array));
                    "Statement::Let"
                }
                Statement::Assign { place, value, .. } => {
                    add("Place", Node::Expr(place, false));
                    add("Value", Node::Expr(value, false));
                    "Statement::Assign"
                }
                Statement::Return { value, .. }
                | Statement::GuardControl { value, .. }
                | Statement::Value { value, .. } => {
                    if let Some(value) = value {
                        add("Value", Node::Expr(value, false));
                    }
                    match statement {
                        Statement::Return { .. } => "Statement::Return",
                        Statement::GuardControl { .. } => "Statement::GuardControl",
                        _ => "Statement::Value",
                    }
                }
                Statement::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    add("Condition", Node::Expr(condition, false));
                    add("Then", Node::Block(then_block));
                    if let Some(otherwise) = otherwise {
                        add("Else", Node::Statement(otherwise));
                    }
                    "Statement::If"
                }
                Statement::While {
                    condition, body, ..
                } => {
                    add("Condition", Node::Expr(condition, false));
                    add("Body", Node::Block(body));
                    "Statement::While"
                }
                Statement::For { iterable, body, .. } => {
                    add("Iterable", Node::Expr(iterable, false));
                    add("Body", Node::Block(body));
                    "Statement::For"
                }
                Statement::Match(selection) => {
                    add("Scrutinee", Node::Expr(&selection.scrutinee, false));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            add("ArmGuard", Node::Expr(guard, false));
                        }
                        add("ArmBody", Node::Block(&arm.body));
                    }
                    "Statement::Match"
                }
                Statement::Block(block) => {
                    add("Body", Node::Block(block));
                    "Statement::Block"
                }
                Statement::Expr { value, .. } => {
                    add("Value", Node::Expr(value, false));
                    "Statement::Expr"
                }
            },
            Node::Expr(expr, typed_empty_array) => match expr {
                Expr::Array(elements, _) => {
                    deferred = elements.is_empty() && !typed_empty_array;
                    for element in elements.iter().rev() {
                        add("Element", Node::Expr(element, false));
                    }
                    "Expr::Array"
                }
                Expr::Group(inner, _) => {
                    add("Inner", Node::Expr(inner, typed_empty_array));
                    "Expr::Group"
                }
                Expr::Call { target, args, .. } => {
                    if matches!(
                        crate::frontend::parse::expression_primary(target),
                        Expr::Name(name, _) if matches!(name.as_str(), "Some" | "Ok" | "Err")
                    ) {
                        deferred = true;
                    }
                    add("Target", Node::Expr(target, false));
                    for argument in args.iter().rev() {
                        add("Argument", Node::Expr(&argument.value, false));
                    }
                    "Expr::Call"
                }
                Expr::Index { target, index, .. } => {
                    add("Target", Node::Expr(target, false));
                    add("Selector", Node::Expr(index, false));
                    "Expr::Index"
                }
                Expr::Unary { value, .. } => {
                    add("Value", Node::Expr(value, false));
                    "Expr::Unary"
                }
                Expr::Neg { value, .. } => {
                    add("Value", Node::Expr(value, false));
                    "Expr::Neg"
                }
                Expr::Not { value, .. } => {
                    add("Value", Node::Expr(value, false));
                    "Expr::Not"
                }
                Expr::Binary { left, right, .. } => {
                    add("Left", Node::Expr(left, false));
                    add("Right", Node::Expr(right, false));
                    "Expr::Binary"
                }
                Expr::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    add("Condition", Node::Expr(condition, false));
                    add("Then", Node::Block(then_block));
                    if let Some(otherwise) = otherwise {
                        match otherwise.as_ref() {
                            Else::Block(block) => add("ElseBlock", Node::Block(block)),
                            Else::If(expr) => add("ElseIf", Node::Expr(expr, false)),
                        }
                    }
                    "Expr::If"
                }
                Expr::Match(selection) => {
                    add("Scrutinee", Node::Expr(&selection.scrutinee, false));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            add("ArmGuard", Node::Expr(guard, false));
                        }
                        add("ArmBody", Node::Block(&arm.body));
                    }
                    "Expr::Match"
                }
                Expr::Closure(closure) => {
                    add("Body", Node::Block(&closure.body));
                    "Expr::Closure"
                }
                Expr::Name(name, _) => {
                    deferred = name == "None";
                    "Expr::Name"
                }
                Expr::Integer(..) => "Expr::Integer",
                Expr::Bool(..) => "Expr::Bool",
                Expr::Unit(..) => "Expr::Unit",
            },
        };
        let positions = children.iter().map(|(position, _)| *position).collect();
        (
            NodePositions {
                variant,
                children: positions,
                deferred,
            },
            children,
        )
    }

    let mut pending = vec![Node::Block(&function.body)];
    let mut has_deferred = false;
    while let Some(node) = pending.pop() {
        let (positions, children) = children(node);
        visit(positions.variant, &positions.children);
        has_deferred |= positions.deferred;
        pending.extend(children.into_iter().map(|(_, child)| child));
    }
    has_deferred
}

pub(crate) fn has_deferred_constructor_syntax(function: &Function) -> bool {
    walk_deferred_constructor_syntax(function, |_, _| {})
}

#[cfg(test)]
mod tests {
    use super::has_deferred_constructor_syntax;

    #[test]
    fn deferred_child_position_walk_covers_the_fixture_ast_universe() {
        use std::collections::{HashMap, HashSet};

        let mut positions_by_variant: HashMap<&'static str, HashSet<&'static str>> = HashMap::new();
        for line in include_str!("../../tests/fixtures/f5_l07b_deferred_main.tsv").lines() {
            let source = line
                .split('\t')
                .nth(1)
                .expect("fixed main fixture has a source field");
            let parsed = crate::frontend::parse::parse_f5_hidden("case.n", source)
                .unwrap_or_else(|error| panic!("fixed fixture did not parse: {error:?}: {source}"));
            for function in &parsed.functions {
                super::walk_deferred_constructor_syntax(function, |variant, children| {
                    positions_by_variant
                        .entry(variant)
                        .or_default()
                        .extend(children.iter().copied());
                });
            }
        }

        let expected_variants = crate::frontend::parse::Statement::ALL_VARIANTS
            .iter()
            .map(|variant| format!("Statement::{variant:?}"))
            .chain(
                crate::frontend::parse::Expr::ALL_VARIANTS
                    .iter()
                    .map(|variant| format!("Expr::{variant:?}")),
            )
            .chain(std::iter::once("Block".to_owned()))
            .collect::<HashSet<_>>();
        let visited_variants = positions_by_variant
            .keys()
            .map(|variant| (*variant).to_owned())
            .collect::<HashSet<_>>();
        assert_eq!(
            visited_variants, expected_variants,
            "the fixture must exercise every Statement and Expr variant"
        );

        let generated_pairs = positions_by_variant
            .values()
            .map(HashSet::len)
            .sum::<usize>();
        let enumerated_pairs = expected_variants
            .iter()
            .map(|variant| {
                positions_by_variant
                    .get(variant.as_str())
                    .map_or(0, HashSet::len)
            })
            .sum::<usize>();
        assert_eq!(generated_pairs, enumerated_pairs);
        assert!(generated_pairs > expected_variants.len());
    }

    #[test]
    fn deferred_guard_detects_syntax_inside_for_iterable_before_l06() {
        let deferred = crate::frontend::parse::parse_new_profile(
            "case.n",
            "fn Main(){var a=[true];Push(edit a,true);for i in [Len([])]{}}",
        )
        .expect("deferred for source parses");
        let plain = crate::frontend::parse::parse_new_profile(
            "case.n",
            "fn Main(){var a=[true];Push(edit a,true);for i in [Len(a)]{}}",
        )
        .expect("plain for source parses");

        assert_eq!(deferred.functions.len(), 1);
        assert_eq!(plain.functions.len(), 1);
        assert!(has_deferred_constructor_syntax(&deferred.functions[0]));
        assert!(!has_deferred_constructor_syntax(&plain.functions[0]));
    }

    #[test]
    fn explicit_array_element_type_disarms_only_the_direct_empty_initializer() {
        for (source, expected) in [
            ("fn Main(){var a:Array<I64>=[];}", false),
            ("fn Main(){var a:Array<I64>=([]);}", false),
            ("fn Main(){var a=[];}", true),
            ("fn Main(){var a:Array<I64>=[];let b=[];}", true),
        ] {
            let parsed = crate::frontend::parse::parse_f5_hidden("case.n", source).unwrap();
            assert_eq!(
                has_deferred_constructor_syntax(&parsed.functions[0]),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn deferred_guard_uses_syntax_without_context() {
        let cases = [
            (
                "statement_if_then_keeps_result_context",
                "fn F()->Result<I64,I64>{if true{return Ok(1);}return Ok(1);}",
                true,
            ),
            (
                "ok_uses_the_ok_component_context",
                "fn Main(){let x:Result<Result<I64,I64>,Bool>=Ok(Ok(1));}",
                true,
            ),
            (
                "not_does_not_pass_its_result_context_to_the_operand",
                "fn Main(){let x:Result<I64,I64>=not Ok(1);}",
                true,
            ),
            (
                "binary_operands_do_not_inherit_the_parent_context",
                "fn Main(){let x:Result<I64,I64>=Ok(1)+1;}",
                true,
            ),
            (
                "if_condition_does_not_inherit_the_result_context",
                "fn Main(){let x:Result<I64,I64>=if Ok(1) then {value:1;}else{value:2;};}",
                true,
            ),
            (
                "assignment_value_does_not_inherit_function_result_context",
                "fn F()->Result<I64,I64>{var x=0;x=Ok(1);return Ok(1);}",
                true,
            ),
        ];
        for (label, source, expected) in cases {
            let parsed = crate::frontend::parse::parse_f5_hidden("case.n", source)
                .unwrap_or_else(|error| panic!("{label} must parse: {error:?}"));
            assert_eq!(parsed.functions.len(), 1, "{label}");
            assert_eq!(
                has_deferred_constructor_syntax(&parsed.functions[0]),
                expected,
                "{label}: {source}"
            );
        }
    }

    #[test]
    fn deferred_guard_scans_long_function_bodies_without_cutoff() {
        let declarations = (0..40)
            .map(|index| format!("let x{index}={index};"))
            .collect::<String>();
        let source =
            format!("fn Main(){{{declarations}let q=Len([]);var a=[true];Push(edit a,true);}}");
        let parsed = crate::frontend::parse::parse_f5_hidden("case.n", &source)
            .unwrap_or_else(|error| panic!("long deferred function must parse: {error:?}"));
        assert_eq!(parsed.functions.len(), 1);
        assert!(
            has_deferred_constructor_syntax(&parsed.functions[0]),
            "{source}"
        );
    }

    #[test]
    fn tainted_inline_array_intrinsics_do_not_trigger_the_deferred_guard() {
        let parsed = crate::frontend::parse::parse_new_profile(
            "case.n",
            "fn Main(){var a=[1,true];var q=[1];Push(edit q,Pop(edit a));}",
        )
        .expect("tainted inline source parses");
        assert_eq!(parsed.functions.len(), 1);
        assert!(
            !has_deferred_constructor_syntax(&parsed.functions[0]),
            "unexpected deferred node in AST: {:#?}",
            parsed.functions[0].body
        );
    }

    #[test]
    fn deferred_guard_defers_all_constructor_syntax_without_context() {
        let cases = [
            (
                "statement if then inherits result context",
                "fn F()->Result<I64,I64>{if true{Ok(1);}return Ok(2);}fn Main(){F();}",
                true,
            ),
            (
                "while body does not inherit result context",
                "fn F()->Result<I64,I64>{while false{Ok(1);}return Ok(2);}fn Main(){F();}",
                true,
            ),
            (
                "Ok uses the Result success type when it contains Err",
                "fn Main(){let x:Result<Result<I64,I64>,I64>=Ok(Err(1));}",
                true,
            ),
            (
                "index target array elements retain their concrete context",
                "fn Main(){let x:Array<Result<I64,I64>>=[Ok(1)][0];}",
                true,
            ),
            (
                "try operand does not inherit the return context",
                "fn F()->Result<I64,I64>{var a=[true];Push(edit a,true);return Ok(1)?;}fn Main(){F();}",
                true,
            ),
        ];

        for (label, source, expected) in cases {
            let parsed = crate::frontend::parse::parse_new_profile("case.n", source)
                .unwrap_or_else(|error| panic!("{label} did not parse: {error:?}"));
            let actual = parsed
                .functions
                .iter()
                .find(|function| function.name == "Main" || function.name == "F")
                .is_some_and(has_deferred_constructor_syntax);
            assert_eq!(actual, expected, "{label}: {source}");
        }
    }

    #[test]
    fn zero_argument_some_and_ok_still_trigger_the_function_wide_main_path() {
        for source in [
            "fn F(){let x=Some();}fn Main(){F();}",
            "fn F(){let x:Result<I64,I64>=Ok();}fn Main(){F();}",
        ] {
            let parsed = crate::frontend::parse::parse_new_profile("case.n", source)
                .unwrap_or_else(|error| panic!("zero-argument constructor must parse: {error:?}"));
            let function = parsed
                .functions
                .iter()
                .find(|function| function.name == "F")
                .expect("helper function must be present");
            assert!(
                has_deferred_constructor_syntax(function),
                "zero-argument constructor must keep F on main's checking path: {source}"
            );
        }
    }
}
