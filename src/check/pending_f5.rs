//! Temporary F5 capability boundaries keyed by AST nodes or resolved prelude identities.

use crate::check::names;
use crate::diagnostic::{DataValue, Diagnostic, Operation, Span, Stage};
use crate::frontend::parse::{
    Block, ConstDecl, Else, Expr, Function, Statement, Type as SyntaxType,
};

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

/// Conservatively detects syntax whose element type may remain deferred during F5.
/// The exact triggers are uncontextualized empty array literals, `None`, `Ok`/`Err`
/// without a syntactic Result context, and indexing into an array literal that
/// contains an empty array. The walk stays on the established L07 path whenever the
/// syntax does not prove a concrete context.
fn walk_deferred_constructor_syntax(
    function: &Function,
    mut visit: impl FnMut(&'static str, &[&'static str]),
) -> bool {
    #[derive(Clone, Copy)]
    enum ExprMode {
        Normal,
        IndexedTarget,
    }
    #[derive(Clone, Copy)]
    enum Node<'a> {
        Block(&'a Block, Option<&'a SyntaxType>),
        Statement(&'a Statement, Option<&'a SyntaxType>),
        Expr(
            &'a Expr,
            Option<&'a SyntaxType>,
            ExprMode,
            Option<(
                &'a [crate::frontend::parse::Argument],
                Option<&'a SyntaxType>,
                ExprMode,
            )>,
        ),
    }
    struct NodePositions {
        variant: &'static str,
        children: Vec<&'static str>,
        deferred: bool,
    }
    fn expression<'a>(expr: &'a Expr, context: Option<&'a SyntaxType>, mode: ExprMode) -> Node<'a> {
        Node::Expr(expr, context, mode, None)
    }
    fn children<'a>(node: Node<'a>) -> (NodePositions, Vec<(&'static str, Node<'a>)>) {
        let mut children = Vec::new();
        let mut add = |position, child| children.push((position, child));
        let mut deferred = false;
        let variant = match node {
            Node::Block(block, result_context) => {
                for statement in block.statements.iter().rev() {
                    add("Statement", Node::Statement(statement, result_context));
                }
                "Block"
            }
            Node::Statement(statement, result_context) => match statement {
                Statement::Let {
                    annotation, value, ..
                } => {
                    add(
                        "Value",
                        expression(value, annotation.as_ref(), ExprMode::Normal),
                    );
                    "Statement::Let"
                }
                Statement::Assign { place, value, .. } => {
                    add("Place", expression(place, None, ExprMode::Normal));
                    add("Value", expression(value, None, ExprMode::Normal));
                    "Statement::Assign"
                }
                Statement::Return { value, .. } => {
                    if let Some(value) = value {
                        add("Value", expression(value, result_context, ExprMode::Normal));
                    }
                    "Statement::Return"
                }
                Statement::GuardControl { value, .. } => {
                    if let Some(value) = value {
                        add("Value", expression(value, result_context, ExprMode::Normal));
                    }
                    "Statement::GuardControl"
                }
                Statement::Value { value, .. } => {
                    if let Some(value) = value {
                        add("Value", expression(value, result_context, ExprMode::Normal));
                    }
                    "Statement::Value"
                }
                Statement::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    add("Condition", expression(condition, None, ExprMode::Normal));
                    add("Then", Node::Block(then_block, result_context));
                    if let Some(otherwise) = otherwise {
                        add("Else", Node::Statement(otherwise, result_context));
                    }
                    "Statement::If"
                }
                Statement::While {
                    condition, body, ..
                } => {
                    add("Condition", expression(condition, None, ExprMode::Normal));
                    add("Body", Node::Block(body, None));
                    "Statement::While"
                }
                Statement::For { iterable, body, .. } => {
                    add("Iterable", expression(iterable, None, ExprMode::Normal));
                    add("Body", Node::Block(body, None));
                    "Statement::For"
                }
                Statement::Match(selection) => {
                    add(
                        "Scrutinee",
                        expression(&selection.scrutinee, None, ExprMode::Normal),
                    );
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            add("ArmGuard", expression(guard, None, ExprMode::Normal));
                        }
                        add("ArmBody", Node::Block(&arm.body, result_context));
                    }
                    "Statement::Match"
                }
                Statement::Block(block) => {
                    add("Body", Node::Block(block, result_context));
                    "Statement::Block"
                }
                Statement::Expr { value, .. } => {
                    add("Value", expression(value, result_context, ExprMode::Normal));
                    "Statement::Expr"
                }
            },
            Node::Expr(expr, context, mode, call_continuation) => {
                let child_context = match mode {
                    ExprMode::Normal => context,
                    ExprMode::IndexedTarget => None,
                };
                let mut target_name = None;
                let variant = match expr {
                    Expr::Array(elements, _) => {
                        if elements.is_empty() {
                            deferred = true;
                        }
                        let element_context = match context {
                            Some(SyntaxType::Array(element)) => Some(element.as_ref()),
                            _ => None,
                        };
                        for element in elements.iter().rev() {
                            add(
                                "Element",
                                expression(element, element_context, ExprMode::Normal),
                            );
                        }
                        "Expr::Array"
                    }
                    Expr::Group(inner, _) => {
                        add("Inner", expression(inner, context, mode));
                        "Expr::Group"
                    }
                    Expr::Call { target, args, .. } => {
                        add(
                            "Target",
                            Node::Expr(target, None, mode, Some((args, child_context, mode))),
                        );
                        "Expr::Call"
                    }
                    Expr::Index { target, index, .. } => {
                        add(
                            "Target",
                            expression(target, child_context, ExprMode::IndexedTarget),
                        );
                        add("Selector", expression(index, None, mode));
                        "Expr::Index"
                    }
                    Expr::Unary { value, .. } => {
                        add("Value", expression(value, None, mode));
                        "Expr::Unary"
                    }
                    Expr::Neg { value, .. } => {
                        add("Value", expression(value, None, mode));
                        "Expr::Neg"
                    }
                    Expr::Not { value, .. } => {
                        add("Value", expression(value, None, mode));
                        "Expr::Not"
                    }
                    Expr::Binary { left, right, .. } => {
                        add("Left", expression(left, None, mode));
                        add("Right", expression(right, None, mode));
                        "Expr::Binary"
                    }
                    Expr::If {
                        condition,
                        then_block,
                        otherwise,
                        ..
                    } => {
                        add("Condition", expression(condition, None, mode));
                        add("Then", Node::Block(then_block, child_context));
                        if let Some(otherwise) = otherwise {
                            match otherwise.as_ref() {
                                Else::Block(block) => {
                                    add("ElseBlock", Node::Block(block, child_context));
                                }
                                Else::If(expr) => {
                                    add("ElseIf", expression(expr, child_context, mode));
                                }
                            }
                        }
                        "Expr::If"
                    }
                    Expr::Match(selection) => {
                        add("Scrutinee", expression(&selection.scrutinee, None, mode));
                        for arm in selection.arms.iter().rev() {
                            if let Some(guard) = &arm.guard {
                                add("ArmGuard", expression(guard, None, mode));
                            }
                            add("ArmBody", Node::Block(&arm.body, child_context));
                        }
                        "Expr::Match"
                    }
                    Expr::Closure(closure) => {
                        add("Body", Node::Block(&closure.body, closure.result.as_ref()));
                        "Expr::Closure"
                    }
                    Expr::Name(name, _) => {
                        target_name = Some(name.as_str());
                        if name == "None" {
                            deferred = true;
                        }
                        "Expr::Name"
                    }
                    Expr::Integer(..) => "Expr::Integer",
                    Expr::Bool(..) => "Expr::Bool",
                    Expr::Unit(..) => "Expr::Unit",
                };
                if let Some((args, call_context, call_mode)) = call_continuation {
                    if matches!(target_name, Some("Ok" | "Err"))
                        && !matches!(call_context, Some(SyntaxType::Result(_, _)))
                    {
                        deferred = true;
                    }
                    let constructor_context = match (target_name, call_context) {
                        (Some("Some"), Some(SyntaxType::Option(inner))) => Some(inner.as_ref()),
                        (Some("Ok"), Some(SyntaxType::Result(ok, _))) => Some(ok.as_ref()),
                        (Some("Err"), Some(SyntaxType::Result(_, err))) => Some(err.as_ref()),
                        _ => None,
                    };
                    for argument in args.iter().rev() {
                        add(
                            "Argument",
                            expression(&argument.value, constructor_context, call_mode),
                        );
                    }
                }
                variant
            }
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

    let mut pending = vec![Node::Block(&function.body, function.result.as_ref())];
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
    fn deferred_guard_preserves_context_boundaries_in_shared_walk() {
        let cases = [
            (
                "statement_if_then_keeps_result_context",
                "fn F()->Result<I64,I64>{if true{return Ok(1);}return Ok(1);}",
                false,
            ),
            (
                "ok_uses_the_ok_component_context",
                "fn Main(){let x:Result<Result<I64,I64>,Bool>=Ok(Ok(1));}",
                false,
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
    fn deferred_guard_preserves_context_at_each_result_boundary() {
        let cases = [
            (
                "statement if then inherits result context",
                "fn F()->Result<I64,I64>{if true{Ok(1);}return Ok(2);}fn Main(){F();}",
                false,
            ),
            (
                "while body does not inherit result context",
                "fn F()->Result<I64,I64>{while false{Ok(1);}return Ok(2);}fn Main(){F();}",
                true,
            ),
            (
                "Ok uses the Result success type when it contains Err",
                "fn Main(){let x:Result<Result<I64,I64>,I64>=Ok(Err(1));}",
                false,
            ),
            (
                "index target array elements retain their concrete context",
                "fn Main(){let x:Array<Result<I64,I64>>=[Ok(1)][0];}",
                false,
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
}
