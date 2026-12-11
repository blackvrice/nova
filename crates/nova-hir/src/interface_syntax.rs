use super::*;

pub(super) fn validate(
    sources: &SourceDatabase,
    arena: &Arena,
    id: AstNodeId,
    node: &AstNode,
) -> Result<(), LoweringError> {
    if !valid_shape(arena, node) {
        return Err(LoweringError::MalformedAst);
    }
    let text = sources.file(node.span.file())?.text();
    let gap = |lhs: Span, rhs: Span, expected: &[&str]| -> Result<bool, LoweringError> {
        Ok(lhs.file() == rhs.file()
            && lhs.end() <= rhs.start()
            && type_punctuation(
                sources.slice(Span::new(lhs.file(), lhs.end(), rhs.start())?)?,
                expected,
            ))
    };
    let keyword = |span: Span, spelling: &str| -> Result<bool, LoweringError> {
        Ok(inside(node.span, span)
            && sources.slice(span)? == spelling
            && token_boundary(text, span))
    };
    match node.kind {
        NodeKind::Interface {
            name,
            type_parameters,
            angles: Some(angles),
        } => {
            return generics::validate_angle_list(
                sources,
                arena,
                node.span,
                name,
                angles,
                &node.children[..type_parameters],
            );
        }
        NodeKind::InterfaceName { name, angles } => {
            let end = if let Some(angles) = angles {
                generics::validate_angle_list(
                    sources,
                    arena,
                    node.span,
                    name,
                    angles,
                    &node.children,
                )?;
                angles.1.end()
            } else {
                name.end()
            };
            return if name.start() == node.span.start()
                && end == node.span.end()
                && token_boundary(text, name)
            {
                Ok(())
            } else {
                Err(LoweringError::MalformedAst)
            };
        }
        _ => {}
    }
    if let NodeKind::InterfaceMethod {
        pure,
        keyword: func,
        name,
        left_paren,
        right_paren,
        receiver_comma,
        parameters,
        has_return_type,
    } = node.kind
    {
        if arena
            .iter()
            .filter(|(_, parent)| {
                matches!(parent.kind, NodeKind::Interface { .. }) && parent.children.contains(&id)
            })
            .count()
            != 1
            || !keyword(func, "func")?
            || pure.unwrap_or(func).start() != node.span.start()
            || (pure.is_some() && !gap(pure.unwrap(), func, &[""])?)
            || !inside(node.span, name)
            || !token_boundary(text, name)
            || !inside(node.span, left_paren)
            || sources.slice(left_paren)? != "("
            || !inside(node.span, right_paren)
            || sources.slice(right_paren)? != ")"
            || !gap(func, name, &[""])?
            || !gap(name, left_paren, &[""])?
        {
            return Err(LoweringError::MalformedAst);
        }
        let receiver = arena.get(node.children[0]).unwrap();
        if !gap(left_paren, receiver.span, &[""])? {
            return Err(LoweringError::MalformedAst);
        }
        let mut previous = receiver.span;
        if let Some(comma) = receiver_comma {
            if !inside(node.span, comma)
                || sources.slice(comma)? != ","
                || !gap(previous, comma, &[""])?
            {
                return Err(LoweringError::MalformedAst);
            }
            previous = comma;
        } else if parameters > 1 {
            return Err(LoweringError::MalformedAst);
        }
        for (index, &child) in node.children[1..parameters].iter().enumerate() {
            let child = arena.get(child).unwrap();
            if child.children.len() != 1
                || !gap(
                    previous,
                    child.span,
                    if index == 0 { &[""] } else { &[","] },
                )?
            {
                return Err(LoweringError::MalformedAst);
            }
            previous = child.span;
        }
        if !gap(
            previous,
            right_paren,
            if parameters > 1 { &["", ","] } else { &[""] },
        )? {
            return Err(LoweringError::MalformedAst);
        }
        previous = right_paren;
        if has_return_type {
            let returned = arena.get(node.children[parameters]).unwrap().span;
            if !gap(previous, returned, &["->"])? {
                return Err(LoweringError::MalformedAst);
            }
            previous = returned;
        }
        let end = Span::new(node.span.file(), node.span.end(), node.span.end())?;
        return if gap(previous, end, &["", ";"])? {
            Ok(())
        } else {
            Err(LoweringError::MalformedAst)
        };
    }

    let (mut previous, separator): (Span, &[&str]) = match node.kind {
        NodeKind::Implements { keyword: start }
            if keyword(start, "implements")? && start.start() == node.span.start() =>
        {
            (start, &[","])
        }
        NodeKind::Where { keyword: start }
            if keyword(start, "where")? && start.start() == node.span.start() =>
        {
            (start, &[","])
        }
        NodeKind::Constraint {
            parameter,
            implements,
        } if inside(node.span, parameter)
            && parameter.start() == node.span.start()
            && identifier(sources.slice(parameter)?)
            && token_boundary(text, parameter)
            && keyword(implements, "implements")?
            && gap(parameter, implements, &[""])? =>
        {
            (implements, &["+"])
        }
        _ => return Err(LoweringError::MalformedAst),
    };
    for (index, &child) in node.children.iter().enumerate() {
        let child = arena.get(child).unwrap();
        if !gap(
            previous,
            child.span,
            if index == 0 { &[""] } else { separator },
        )? {
            return Err(LoweringError::MalformedAst);
        }
        previous = child.span;
    }
    if previous.end() != node.span.end() {
        return Err(LoweringError::MalformedAst);
    }
    Ok(())
}
