//! Temporary F5 capability boundaries keyed by AST nodes or resolved prelude identities.

use crate::check::names;
use crate::diagnostic::{DataValue, Diagnostic, Operation, Span, Stage};
use crate::frontend::parse::{Block, ConstDecl, Else, Expr, Function, Statement, Type};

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
/// An empty array or an unresolved union component keeps the L07 path.
/// A well-formed `Some(value)` has the Option element type of `value`;
/// the argument is traversed separately for any unresolved constructor.
fn walk_deferred_constructor_syntax<'a>(
    function: &'a Function,
    resolved: Option<&'a names::Resolved>,
    mut visit: impl FnMut(&'static str, &[&'static str]),
) -> bool {
    #[derive(Clone, Copy)]
    enum Node<'a> {
        Block(&'a Block, Option<&'a Type>),
        Statement(&'a Statement, Option<&'a Type>),
        Expr(&'a Expr, Option<&'a Type>, bool),
    }
    struct NodePositions {
        variant: &'static str,
        children: Vec<&'static str>,
        deferred: bool,
    }
    fn children<'a>(
        node: Node<'a>,
        resolved: Option<&'a names::Resolved>,
    ) -> (NodePositions, Vec<(&'static str, Node<'a>)>) {
        let mut children = Vec::new();
        let mut add = |position, child| children.push((position, child));
        let mut deferred = false;
        let variant = match node {
            Node::Block(block, result_type) => {
                for statement in block.statements.iter().rev() {
                    add("Statement", Node::Statement(statement, result_type));
                }
                "Block"
            }
            Node::Statement(statement, result_type) => match statement {
                Statement::Let {
                    annotation, value, ..
                } => {
                    add("Value", Node::Expr(value, annotation.as_ref(), false));
                    "Statement::Let"
                }
                Statement::Assign { place, value, .. } => {
                    add("Place", Node::Expr(place, None, false));
                    add("Value", Node::Expr(value, None, false));
                    "Statement::Assign"
                }
                Statement::Return { value, .. }
                | Statement::GuardControl { value, .. }
                | Statement::Value { value, .. } => {
                    if let Some(value) = value {
                        let expected = match statement {
                            Statement::Return { .. } | Statement::Value { .. } => result_type,
                            _ => None,
                        };
                        add("Value", Node::Expr(value, expected, false));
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
                    add("Condition", Node::Expr(condition, None, false));
                    add("Then", Node::Block(then_block, result_type));
                    if let Some(otherwise) = otherwise {
                        add("Else", Node::Statement(otherwise, result_type));
                    }
                    "Statement::If"
                }
                Statement::While {
                    condition, body, ..
                } => {
                    add("Condition", Node::Expr(condition, None, false));
                    add("Body", Node::Block(body, result_type));
                    "Statement::While"
                }
                Statement::For { iterable, body, .. } => {
                    add("Iterable", Node::Expr(iterable, None, false));
                    add("Body", Node::Block(body, result_type));
                    "Statement::For"
                }
                Statement::Match(selection) => {
                    add("Scrutinee", Node::Expr(&selection.scrutinee, None, false));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            add("ArmGuard", Node::Expr(guard, None, false));
                        }
                        add("ArmBody", Node::Block(&arm.body, result_type));
                    }
                    "Statement::Match"
                }
                Statement::Block(block) => {
                    add("Body", Node::Block(block, result_type));
                    "Statement::Block"
                }
                Statement::Expr { value, .. } => {
                    add("Value", Node::Expr(value, None, false));
                    "Statement::Expr"
                }
            },
            Node::Expr(expr, expected, contextual_none) => match expr {
                Expr::Array(elements, _) => {
                    deferred = elements.is_empty() && !matches!(expected, Some(Type::Array(..)));
                    for element in elements.iter().rev() {
                        let element_type = match expected {
                            Some(Type::Array(element_type)) => Some(element_type.as_ref()),
                            _ => None,
                        };
                        add("Element", Node::Expr(element, element_type, false));
                    }
                    "Expr::Array"
                }
                Expr::Group(inner, _) => {
                    add("Inner", Node::Expr(inner, expected, contextual_none));
                    "Expr::Group"
                }
                Expr::Call { target, args, span } => {
                    let constructor = if let Expr::Name(name, _) =
                        crate::frontend::parse::expression_primary(target)
                    {
                        deferred = matches!(name.as_str(), "Ok" | "Err")
                            && (args.len() != 1 || !matches!(expected, Some(Type::Result(..))))
                            || name == "Some" && args.len() != 1;
                        Some(name.as_str())
                    } else {
                        None
                    };
                    add("Target", Node::Expr(target, None, false));
                    let call_binding =
                        resolved.and_then(|resolved| resolved.calls.get(&(span.start, span.end)));
                    let comparison_context = call_binding.is_some_and(|call| {
                        matches!(&call.target, names::ResolvedUse::Intrinsic(name) if name == "AssertEq")
                            && args.len() == 2
                            && args.iter().any(|argument| {
                                !matches!(
                                    crate::frontend::parse::expression_primary(&argument.value),
                                    Expr::Name(name, _) if name == "None"
                                )
                            })
                    });
                    let binding = resolved.and_then(|resolved| {
                        resolved
                            .calls
                            .get(&(span.start, span.end))
                            .and_then(|call| match &call.target {
                                names::ResolvedUse::Function(name) => resolved
                                    .signatures
                                    .get(name)
                                    .map(|signature| (call, signature)),
                                _ => None,
                            })
                    });
                    for (index, argument) in args.iter().enumerate().rev() {
                        let contextual = if index == 0 {
                            match (constructor, expected) {
                                (Some("Some"), Some(Type::Option(inner)))
                                | (Some("Ok"), Some(Type::Result(inner, _)))
                                | (Some("Err"), Some(Type::Result(_, inner))) => {
                                    Some(inner.as_ref())
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let argument_type = contextual.or_else(|| {
                            binding.and_then(|(call, signature)| {
                                call.slots
                                    .get(index)
                                    .and_then(|slot| signature.params.get(*slot))
                                    .map(|parameter| &parameter.ty)
                            })
                        });
                        add(
                            "Argument",
                            Node::Expr(&argument.value, argument_type, comparison_context),
                        );
                    }
                    "Expr::Call"
                }
                Expr::Index { target, index, .. } => {
                    add("Target", Node::Expr(target, None, false));
                    add("Selector", Node::Expr(index, None, false));
                    "Expr::Index"
                }
                Expr::Unary { value, .. } => {
                    add("Value", Node::Expr(value, None, false));
                    "Expr::Unary"
                }
                Expr::Neg { value, .. } => {
                    add("Value", Node::Expr(value, None, false));
                    "Expr::Neg"
                }
                Expr::Not { value, .. } => {
                    add("Value", Node::Expr(value, None, false));
                    "Expr::Not"
                }
                Expr::Binary { left, right, .. } => {
                    add("Left", Node::Expr(left, None, false));
                    add("Right", Node::Expr(right, None, false));
                    "Expr::Binary"
                }
                Expr::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    add("Condition", Node::Expr(condition, None, false));
                    add("Then", Node::Block(then_block, expected));
                    if let Some(otherwise) = otherwise {
                        match otherwise.as_ref() {
                            Else::Block(block) => add("ElseBlock", Node::Block(block, expected)),
                            Else::If(expr) => add("ElseIf", Node::Expr(expr, None, false)),
                        }
                    }
                    "Expr::If"
                }
                Expr::Match(selection) => {
                    add("Scrutinee", Node::Expr(&selection.scrutinee, None, false));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            add("ArmGuard", Node::Expr(guard, None, false));
                        }
                        add("ArmBody", Node::Block(&arm.body, expected));
                    }
                    "Expr::Match"
                }
                Expr::Closure(closure) => {
                    add("Body", Node::Block(&closure.body, closure.result.as_ref()));
                    "Expr::Closure"
                }
                Expr::Name(name, _) => {
                    deferred = name == "None"
                        && !contextual_none
                        && !matches!(expected, Some(Type::Option(..)));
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

    let mut pending = vec![Node::Block(&function.body, function.result.as_ref())];
    let mut has_deferred = false;
    while let Some(node) = pending.pop() {
        let (positions, children) = children(node, resolved);
        visit(positions.variant, &positions.children);
        has_deferred |= positions.deferred;
        pending.extend(children.into_iter().map(|(_, child)| child));
    }
    has_deferred
}

#[cfg(test)]
pub(crate) fn has_deferred_constructor_syntax(function: &Function) -> bool {
    walk_deferred_constructor_syntax(function, None, |_, _| {})
}

pub(crate) fn has_unresolved_constructor(function: &Function, resolved: &names::Resolved) -> bool {
    walk_deferred_constructor_syntax(function, Some(resolved), |_, _| {})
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
                super::walk_deferred_constructor_syntax(function, None, |variant, children| {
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
                "return_uses_declared_result_context",
                "fn F()->Result<I64,I64>{if true{return Ok(1);}return Ok(1);}",
                false,
            ),
            (
                "nested_ok_uses_declared_result_components",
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
                "Ok and Err use the declared Result components",
                "fn Main(){let x:Result<Result<I64,I64>,I64>=Ok(Err(1));}",
                false,
            ),
            (
                "index target does not inherit the result annotation",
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
