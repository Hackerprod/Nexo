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
pub(crate) fn has_deferred_constructor_syntax(function: &Function) -> bool {
    enum Node<'a> {
        Block(&'a Block, Option<&'a SyntaxType>),
        Statement(&'a Statement, Option<&'a SyntaxType>),
        Expr(&'a Expr, Option<&'a SyntaxType>, bool),
        IndexedTarget(&'a Expr, Option<&'a SyntaxType>),
    }
    let mut pending = vec![Node::Block(&function.body, function.result.as_ref())];
    while let Some(node) = pending.pop() {
        match node {
            Node::Block(block, result_context) => {
                pending.extend(
                    block
                        .statements
                        .iter()
                        .rev()
                        .map(|statement| Node::Statement(statement, result_context)),
                );
            }
            Node::Statement(statement, result_context) => match statement {
                Statement::Let {
                    annotation, value, ..
                } => pending.push(Node::Expr(value, annotation.as_ref(), false)),
                Statement::Assign { place, value, .. } => {
                    pending.push(Node::Expr(place, None, false));
                    pending.push(Node::Expr(value, None, false));
                }
                Statement::Return { value, .. }
                | Statement::GuardControl { value, .. }
                | Statement::Value { value, .. } => {
                    if let Some(value) = value {
                        pending.push(Node::Expr(value, result_context, false));
                    }
                }
                Statement::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    pending.push(Node::Expr(condition, None, false));
                    pending.push(Node::Block(then_block, result_context));
                    if let Some(otherwise) = otherwise {
                        pending.push(Node::Statement(otherwise, result_context));
                    }
                }
                Statement::While {
                    condition, body, ..
                } => {
                    pending.push(Node::Expr(condition, None, false));
                    pending.push(Node::Block(body, None));
                }
                Statement::For { iterable, body, .. } => {
                    pending.push(Node::Expr(iterable, None, false));
                    pending.push(Node::Block(body, None));
                }
                Statement::Match(selection) => {
                    pending.push(Node::Expr(&selection.scrutinee, None, false));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            pending.push(Node::Expr(guard, None, false));
                        }
                        pending.push(Node::Block(&arm.body, result_context));
                    }
                }
                Statement::Block(block) => pending.push(Node::Block(block, result_context)),
                Statement::Expr { value, .. } => {
                    pending.push(Node::Expr(value, result_context, false))
                }
            },
            Node::IndexedTarget(expr, element_context) => match expr {
                Expr::Array(elements, _) => pending.extend(
                    elements
                        .iter()
                        .rev()
                        .map(|element| Node::Expr(element, element_context, true)),
                ),
                Expr::Group(inner, _) => pending.push(Node::IndexedTarget(inner, element_context)),
                _ => pending.push(Node::Expr(expr, None, false)),
            },
            Node::Expr(expr, context, ignore_empty_array) => match expr {
                Expr::Array(elements, _) => {
                    if elements.is_empty() && !ignore_empty_array {
                        return true;
                    }
                    let element_context = match context {
                        Some(SyntaxType::Array(element)) => Some(element.as_ref()),
                        _ => None,
                    };
                    pending.extend(
                        elements.iter().rev().map(|element| {
                            Node::Expr(element, element_context, ignore_empty_array)
                        }),
                    );
                }
                Expr::Group(inner, _) => {
                    pending.push(Node::Expr(inner, context, ignore_empty_array))
                }
                Expr::Call { target, args, .. } => {
                    let target_name = match target.as_ref() {
                        Expr::Name(name, _) => Some(name.as_str()),
                        _ => None,
                    };
                    if target_name == Some("None") {
                        return true;
                    }
                    if matches!(target_name, Some("Ok" | "Err"))
                        && !matches!(context, Some(SyntaxType::Result(_, _)))
                    {
                        return true;
                    }
                    pending.push(Node::Expr(target, None, ignore_empty_array));
                    let constructor_context = match (target_name, context) {
                        (Some("Some"), Some(SyntaxType::Option(inner))) => Some(inner.as_ref()),
                        (Some("Ok"), Some(SyntaxType::Result(ok, _))) => Some(ok.as_ref()),
                        (Some("Err"), Some(SyntaxType::Result(_, err))) => Some(err.as_ref()),
                        _ => None,
                    };
                    pending.extend(args.iter().rev().map(|argument| {
                        Node::Expr(&argument.value, constructor_context, ignore_empty_array)
                    }));
                }
                Expr::Index { target, index, .. } => {
                    if literal_array_contains_empty(target) {
                        return true;
                    }
                    pending.push(Node::IndexedTarget(target, context));
                    pending.push(Node::Expr(index, None, ignore_empty_array));
                }
                Expr::Unary { value, .. } | Expr::Neg { value, .. } | Expr::Not { value, .. } => {
                    pending.push(Node::Expr(value, None, ignore_empty_array))
                }
                Expr::Binary { left, right, .. } => {
                    pending.push(Node::Expr(left, None, ignore_empty_array));
                    pending.push(Node::Expr(right, None, ignore_empty_array));
                }
                Expr::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    pending.push(Node::Expr(condition, None, ignore_empty_array));
                    pending.push(Node::Block(then_block, context));
                    if let Some(otherwise) = otherwise {
                        match otherwise.as_ref() {
                            Else::Block(block) => pending.push(Node::Block(block, context)),
                            Else::If(expr) => {
                                pending.push(Node::Expr(expr, context, ignore_empty_array))
                            }
                        }
                    }
                }
                Expr::Match(selection) => {
                    pending.push(Node::Expr(&selection.scrutinee, None, ignore_empty_array));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            pending.push(Node::Expr(guard, None, ignore_empty_array));
                        }
                        pending.push(Node::Block(&arm.body, context));
                    }
                }
                Expr::Closure(closure) => {
                    pending.push(Node::Block(&closure.body, closure.result.as_ref()));
                }
                Expr::Name(name, _) if name == "None" => return true,
                Expr::Name(..) | Expr::Integer(..) | Expr::Bool(..) | Expr::Unit(..) => {}
            },
        }
    }
    false
}

fn literal_array_contains_empty(expression: &Expr) -> bool {
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        match expression {
            Expr::Array(elements, _) => {
                if elements.is_empty() {
                    return true;
                }
                pending.extend(elements.iter());
            }
            Expr::Group(inner, _)
            | Expr::Neg { value: inner, .. }
            | Expr::Not { value: inner, .. } => {
                pending.push(inner);
            }
            Expr::Unary { value, .. } => pending.push(value),
            Expr::Binary { left, right, .. } => {
                pending.push(left);
                pending.push(right);
            }
            Expr::Call { target, args, .. } => {
                pending.push(target);
                pending.extend(args.iter().map(|argument| &argument.value));
            }
            Expr::Index { target, index, .. } => {
                pending.push(target);
                pending.push(index);
            }
            Expr::If { condition, .. } => pending.push(condition),
            Expr::Match(selection) => pending.push(&selection.scrutinee),
            Expr::Closure(_)
            | Expr::Name(..)
            | Expr::Integer(..)
            | Expr::Bool(..)
            | Expr::Unit(..) => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::has_deferred_constructor_syntax;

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
}
