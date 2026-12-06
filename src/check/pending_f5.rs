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
    #[derive(Clone, Copy)]
    enum ExprMode {
        Normal,
        IndexedTarget,
    }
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
    fn expression<'a>(expr: &'a Expr, context: Option<&'a SyntaxType>, mode: ExprMode) -> Node<'a> {
        Node::Expr(expr, context, mode, None)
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
                } => pending.push(expression(value, annotation.as_ref(), ExprMode::Normal)),
                Statement::Assign { place, value, .. } => {
                    pending.push(expression(place, None, ExprMode::Normal));
                    pending.push(expression(value, None, ExprMode::Normal));
                }
                Statement::Return { value, .. } => {
                    if let Some(value) = value {
                        pending.push(expression(value, result_context, ExprMode::Normal));
                    }
                }
                Statement::GuardControl { value, .. } => {
                    if let Some(value) = value {
                        pending.push(expression(value, result_context, ExprMode::Normal));
                    }
                }
                Statement::Value { value, .. } => {
                    if let Some(value) = value {
                        pending.push(expression(value, result_context, ExprMode::Normal));
                    }
                }
                Statement::If {
                    condition,
                    then_block,
                    otherwise,
                    ..
                } => {
                    pending.push(expression(condition, None, ExprMode::Normal));
                    pending.push(Node::Block(then_block, result_context));
                    if let Some(otherwise) = otherwise {
                        pending.push(Node::Statement(otherwise, result_context));
                    }
                }
                Statement::While {
                    condition, body, ..
                } => {
                    pending.push(expression(condition, None, ExprMode::Normal));
                    pending.push(Node::Block(body, None));
                }
                Statement::For { iterable, body, .. } => {
                    pending.push(expression(iterable, None, ExprMode::Normal));
                    pending.push(Node::Block(body, None));
                }
                Statement::Match(selection) => {
                    pending.push(expression(&selection.scrutinee, None, ExprMode::Normal));
                    for arm in selection.arms.iter().rev() {
                        if let Some(guard) = &arm.guard {
                            pending.push(expression(guard, None, ExprMode::Normal));
                        }
                        pending.push(Node::Block(&arm.body, result_context));
                    }
                }
                Statement::Block(block) => pending.push(Node::Block(block, result_context)),
                Statement::Expr { value, .. } => {
                    pending.push(expression(value, result_context, ExprMode::Normal))
                }
            },
            Node::Expr(expr, context, mode, call_continuation) => {
                let child_context = match mode {
                    ExprMode::Normal => context,
                    ExprMode::IndexedTarget => None,
                };
                let mut target_name = None;
                match expr {
                    Expr::Array(elements, _) => {
                        if elements.is_empty() {
                            return true;
                        }
                        let element_context = match context {
                            Some(SyntaxType::Array(element)) => Some(element.as_ref()),
                            _ => None,
                        };
                        pending.extend(
                            elements.iter().rev().map(|element| {
                                expression(element, element_context, ExprMode::Normal)
                            }),
                        );
                    }
                    Expr::Group(inner, _) => pending.push(expression(inner, context, mode)),
                    Expr::Call { target, args, .. } => {
                        pending.push(Node::Expr(
                            target,
                            None,
                            mode,
                            Some((args, child_context, mode)),
                        ));
                    }
                    Expr::Index { target, index, .. } => {
                        pending.push(expression(target, child_context, ExprMode::IndexedTarget));
                        pending.push(expression(index, None, mode));
                    }
                    Expr::Unary { value, .. }
                    | Expr::Neg { value, .. }
                    | Expr::Not { value, .. } => pending.push(expression(value, None, mode)),
                    Expr::Binary { left, right, .. } => {
                        pending.push(expression(left, None, mode));
                        pending.push(expression(right, None, mode));
                    }
                    Expr::If {
                        condition,
                        then_block,
                        otherwise,
                        ..
                    } => {
                        pending.push(expression(condition, None, mode));
                        pending.push(Node::Block(then_block, child_context));
                        if let Some(otherwise) = otherwise {
                            match otherwise.as_ref() {
                                Else::Block(block) => {
                                    pending.push(Node::Block(block, child_context))
                                }
                                Else::If(expr) => {
                                    pending.push(expression(expr, child_context, mode))
                                }
                            }
                        }
                    }
                    Expr::Match(selection) => {
                        pending.push(expression(&selection.scrutinee, None, mode));
                        for arm in selection.arms.iter().rev() {
                            if let Some(guard) = &arm.guard {
                                pending.push(expression(guard, None, mode));
                            }
                            pending.push(Node::Block(&arm.body, child_context));
                        }
                    }
                    Expr::Closure(closure) => {
                        pending.push(Node::Block(&closure.body, closure.result.as_ref()));
                    }
                    Expr::Name(name, _) => {
                        target_name = Some(name.as_str());
                        if name == "None" {
                            return true;
                        }
                    }
                    Expr::Integer(..) | Expr::Bool(..) | Expr::Unit(..) => {}
                }
                if let Some((args, call_context, call_mode)) = call_continuation {
                    if matches!(target_name, Some("Ok" | "Err"))
                        && !matches!(call_context, Some(SyntaxType::Result(_, _)))
                    {
                        return true;
                    }
                    let constructor_context = match (target_name, call_context) {
                        (Some("Some"), Some(SyntaxType::Option(inner))) => Some(inner.as_ref()),
                        (Some("Ok"), Some(SyntaxType::Result(ok, _))) => Some(ok.as_ref()),
                        (Some("Err"), Some(SyntaxType::Result(_, err))) => Some(err.as_ref()),
                        _ => None,
                    };
                    pending.extend(args.iter().rev().map(|argument| {
                        expression(&argument.value, constructor_context, call_mode)
                    }));
                }
            }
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
}
