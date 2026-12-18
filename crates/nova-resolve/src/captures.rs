//! Lexical captures are keyed by the original binding, never by its spelling.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capture {
    pub definition: DefId,
    pub mode: PassingMode,
    pub source: HirId,
    /// Moving into an environment and moving out on invocation are distinct.
    pub consumed: bool,
}

pub(super) fn discover(module: &Module, result: &mut Resolved, id: HirId, inner: ScopeId) {
    let lambda = &module.nodes()[id.0];
    let HirKind::Lambda {
        explicit,
        captures,
        keyword,
        ..
    } = lambda.kind
    else {
        unreachable!()
    };
    let mut environment = Vec::<Capture>::new();
    let mut slots = BTreeMap::<usize, usize>::new();
    for &source in &lambda.children[..captures] {
        let Some(Resolution::Definition(definition)) = result.references[source.0] else {
            continue;
        };
        let def = &result.definitions[definition.0];
        let node = &module.nodes()[source.0];
        let mode = node.kind.passing_mode();
        if !matches!(
            def.kind,
            DefinitionKind::Local(_) | DefinitionKind::Parameter(_)
        ) {
            result.diagnostics.push(diagnostic(
                2101,
                node.span,
                "only local bindings and parameters can be captured",
                def.span,
            ));
            continue;
        }
        if let Some(&previous) = slots.get(&definition.0) {
            result.diagnostics.push(diagnostic(
                2002,
                node.span,
                "duplicate lambda capture",
                Some(module.nodes()[environment[previous].source.0].span),
            ));
            continue;
        }
        if let Some(&param) = result.scopes[inner.0].definitions.get(&def.name) {
            if matches!(
                result.definitions[param.0].kind,
                DefinitionKind::Parameter(_)
            ) {
                result.diagnostics.push(diagnostic(
                    2002,
                    node.span,
                    "lambda parameter shadows an explicit capture",
                    result.definitions[param.0].span,
                ));
            }
        }
        if mode == PassingMode::Change && !def.mutable {
            result.diagnostics.push(diagnostic(
                3004,
                node.span,
                "change capture requires a mutable binding",
                def.span,
            ));
        }
        slots.insert(definition.0, environment.len());
        environment.push(Capture {
            definition,
            mode,
            source,
            consumed: false,
        });
    }
    let mut rejected = BTreeSet::new();
    let mut require = |definition: DefId, mode: PassingMode, source: HirId| {
        let def = &result.definitions[definition.0];
        // The resolver creates scopes in preorder. A referenced local from an
        // earlier scope is outside this lambda, even when a sibling shadows it.
        if def.scope.0 >= inner.0
            || !matches!(
                def.kind,
                DefinitionKind::Local(_) | DefinitionKind::Parameter(_)
            )
        {
            return;
        }
        let span = module.nodes()[source.0].span;
        if let Some(&slot) = slots.get(&definition.0) {
            environment[slot].consumed |= mode == PassingMode::Take;
            let capture = environment[slot];
            if mode != PassingMode::Read && capture.mode != mode && rejected.insert(definition.0) {
                result.diagnostics.push(diagnostic(
                    2101,
                    span,
                    "lambda use requires a different capture mode",
                    Some(module.nodes()[capture.source.0].span),
                ));
            }
        } else if explicit || mode != PassingMode::Read {
            if rejected.insert(definition.0) {
                let message = if explicit {
                    "outer binding is missing from the capture list"
                } else {
                    "change and take captures must be explicit"
                };
                result
                    .diagnostics
                    .push(diagnostic(2101, span, message, Some(keyword)));
            }
        } else {
            slots.insert(definition.0, environment.len());
            environment.push(Capture {
                definition,
                mode,
                source,
                consumed: false,
            });
        }
    };
    let mut pending = vec![(*lambda.children.last().unwrap(), PassingMode::Read)];
    while let Some((at, mode)) = pending.pop() {
        let node = &module.nodes()[at.0];
        match node.kind {
            HirKind::Name(_) => {
                if let Some(Resolution::Definition(def)) = result.references[at.0] {
                    require(def, mode, at);
                }
            }
            HirKind::Lambda { .. } => {
                // Nested environments are complete before their enclosing body.
                for capture in &result.captures[&at] {
                    require(capture.definition, capture.mode, capture.source);
                }
            }
            _ => {
                for (index, &child) in node.children.iter().enumerate().rev() {
                    let needs = match node.kind {
                        HirKind::Take { .. } => PassingMode::Take,
                        HirKind::Step { .. }
                        | HirKind::FillNone
                        | HirKind::CompoundAssignment(_)
                        | HirKind::Assignment
                        | HirKind::Change { .. }
                            if index == 0 =>
                        {
                            PassingMode::Change
                        }
                        HirKind::Group
                        | HirKind::Projection { .. }
                        | HirKind::TupleProjection { .. }
                        | HirKind::Index
                            if index == 0 =>
                        {
                            mode
                        }
                        _ => PassingMode::Read,
                    };
                    pending.push((child, needs));
                }
            }
        }
    }
    result.captures.insert(id, environment);
}
