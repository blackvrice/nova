use crate::{Checker, DefinitionKind, HirId, HirKind, Resolution};
use nova_hir::{Module, PassingMode};
use std::collections::{BTreeMap, BTreeSet};

/// Classify by binding identity before changing any names, including shadowed locals.
pub(super) fn lift_static_lambdas(
    module: &mut Module,
    resolved: &nova_resolve::Resolved,
    environments: &BTreeMap<HirId, Vec<nova_hir::LambdaCapture>>,
) -> Result<bool, crate::CheckError> {
    let mut heads = BTreeMap::new();
    let mut bindings = BTreeMap::new();
    let mut blocks = BTreeMap::new();
    for (i, node) in module.nodes().iter().enumerate() {
        match node.kind {
            HirKind::Call => {
                heads.insert(module.ungroup(node.children[0]), HirId(i));
            }
            HirKind::Block => {
                for &statement in &node.children {
                    if matches!(module.nodes()[statement.0].kind, HirKind::Binding { .. }) {
                        blocks.insert(statement, HirId(i));
                    }
                }
            }
            HirKind::Binding {
                constant: false,
                mutable: false,
                has_type: false,
                ..
            } => {
                if let Some(def) = resolved.declaration_ids[i] {
                    let initializer = module.ungroup(*node.children.last().unwrap());
                    bindings.insert(initializer, (HirId(i), def));
                }
            }
            _ => {}
        }
    }
    let mut uses = BTreeMap::<usize, Vec<HirId>>::new();
    for (i, reference) in resolved.references.iter().enumerate() {
        if let Some(Resolution::Definition(def)) = reference {
            uses.entry(def.0).or_default().push(HirId(i));
        }
    }
    let mut changed = false;
    let mut lifted = BTreeSet::new();
    for (&literal, captures) in &resolved.captures {
        let node = &module.nodes()[literal.0];
        let HirKind::Lambda {
            captures: count, ..
        } = node.kind
        else {
            continue;
        };
        let environment = if captures.iter().all(|capture| {
            capture.mode == PassingMode::Read && lifted.contains(&capture.definition.0)
        }) && count == 0
        {
            &[][..]
        } else if let Some(captures) = environments.get(&literal) {
            captures.as_slice()
        } else {
            continue;
        };
        if module.is_template_node(literal)
            || node.children[count..node.children.len() - 1]
                .iter()
                .any(|p| module.nodes()[p.0].children.is_empty())
        {
            continue;
        }
        let mut site = None;
        let calls = if let Some(&call) = heads.get(&literal) {
            vec![(literal, call)]
        } else if let Some(&(statement, binding)) = bindings.get(&literal) {
            if environment.iter().any(|c| c.mode == PassingMode::Take) {
                let Some(&block) = blocks.get(&statement) else {
                    continue;
                };
                site = Some((block, statement));
            }
            let calls = uses.remove(&binding.0).unwrap_or_default();
            if !calls.iter().all(|id| heads.contains_key(id)) {
                continue;
            }
            if environment.is_empty() {
                lifted.insert(binding.0);
            }
            calls.into_iter().map(|id| (id, heads[&id])).collect()
        } else {
            continue;
        };
        module
            .lift_static_lambda(literal, &calls, environment, site, |id| {
                let Resolution::Definition(def) =
                    resolved.references.get(id.0).copied().flatten()?
                else {
                    return None;
                };
                match resolved.definitions[def.0].kind {
                    DefinitionKind::Local(binding) | DefinitionKind::Parameter(binding) => {
                        Some(binding)
                    }
                    _ => None,
                }
            })
            .map_err(|_| crate::CheckError::InvalidResolution)?;
        changed = true;
    }
    Ok(changed)
}

impl Checker<'_> {
    pub(super) fn collect_lambda_captures(&mut self) {
        for (&literal, captures) in &self.resolved.captures {
            if captures.is_empty() || self.module.is_template_node(literal) {
                continue;
            }
            let mut budget = crate::generics::MAX_TYPE_ARGUMENT_NODES;
            let environment = captures
                .iter()
                .map(|capture| {
                    let def = &self.resolved.definitions[capture.definition.0];
                    if capture.mode == PassingMode::Change
                        || (capture.mode == PassingMode::Read && def.mutable)
                    {
                        return None;
                    }
                    let binding = match def.kind {
                        DefinitionKind::Local(id) | DefinitionKind::Parameter(id) => id,
                        _ => return None,
                    };
                    let name = match self.module.nodes()[capture.source.0].kind {
                        HirKind::Name(name) | HirKind::Capture { name, .. } => name,
                        _ => return None,
                    };
                    let ty = self.ty(self.result.definition_types[capture.definition.0]);
                    if matches!(ty, crate::Type::Span(_))
                        || nova_types::span_pair_element(ty, &self.result.structs).is_some()
                    {
                        return None;
                    }
                    Some(nova_hir::LambdaCapture {
                        binding,
                        name,
                        source: capture.source,
                        mode: capture.mode,
                        consumed: capture.consumed,
                        ty: self.specialization_type(ty, 0, &mut budget)?,
                    })
                })
                .collect::<Option<Vec<_>>>();
            if let Some(environment) = environment {
                self.result.lambda_captures.insert(literal, environment);
            }
        }
    }

    pub(super) fn infer_lambda_result(
        &mut self,
        function: HirId,
        result: HirId,
        returns: Vec<HirId>,
    ) -> crate::TypeId {
        use crate::Type;
        let unit = self.result.types.intern(Type::Unit);
        let mut inferred = None;
        let mut unresolved = false;
        for returned in returns {
            let node = &self.module.nodes()[returned.0];
            let ty = node
                .children
                .first()
                .map_or(unit, |value| self.result.type_table[value.0]);
            if self.ty(ty) == Type::Error {
                // Defer dependent generic calls instead of inferring Unit from a
                // body that is still waiting for a specialization.
                unresolved = true;
                continue;
            }
            if let Some((prior, span)) = inferred {
                if prior != ty {
                    self.report(
                        2101,
                        node.span,
                        "lambda return types do not agree",
                        Some(span),
                    );
                }
            } else {
                inferred = Some((ty, node.span));
            }
        }
        let ty = if unresolved {
            self.result.types.intern(Type::Error)
        } else {
            inferred.map_or(unit, |(ty, _)| ty)
        };
        self.result.type_table[result.0] = ty;
        if let Some(definition) = self.resolved.declaration_ids[function.0] {
            let signature = self.result.signatures[definition.0]
                .as_mut()
                .expect("lifted lambda signature");
            signature.return_type = ty;
            let parameters = signature.parameters.clone();
            if self.ty(ty).span_element().is_some()
                && self
                    .ty(ty)
                    .span_return_origin(parameters.iter().map(|&arg| self.ty(arg)))
                    .is_none()
            {
                self.report(
                    4202,
                    self.module.nodes()[result.0].span,
                    "returning a span requires exactly one compatible span parameter",
                    None,
                );
            }
        }
        ty
    }

    /// Track the first outstanding borrow through expression structure and immutable
    /// aliases. Moving a closure does not give it ownership of its borrowed captures.
    pub(super) fn check_closure_escapes(&mut self) {
        let mut loans = vec![None::<HirId>; self.module.nodes().len()];
        for (index, node) in self.module.nodes().iter().enumerate() {
            let id = HirId(index);
            let returned = match node.kind {
                HirKind::Return => node.children.first(),
                HirKind::Lambda { .. } => node.children.last(),
                _ => None,
            };
            if let Some(&value) = returned {
                if let Some(origin) = loans[value.0] {
                    self.report(
                        4202,
                        self.module.nodes()[value.0].span,
                        "a closure borrowing an outer binding cannot escape by return",
                        Some(self.module.nodes()[origin.0].span),
                    );
                }
            }
            loans[index] = match node.kind {
                HirKind::Lambda { .. } => self.resolved.captures.get(&id).and_then(|captures| {
                    captures.iter().find_map(|capture| {
                        if capture.mode != PassingMode::Take {
                            return Some(capture.source);
                        }
                        match self.resolved.definitions[capture.definition.0].kind {
                            DefinitionKind::Local(binding) => loans[binding.0],
                            _ => None,
                        }
                    })
                }),
                HirKind::Name(_) => match self.resolved.references[index] {
                    Some(Resolution::Definition(def)) => {
                        match self.resolved.definitions[def.0].kind {
                            DefinitionKind::Local(binding) => loans[binding.0],
                            _ => None,
                        }
                    }
                    _ => None,
                },
                HirKind::Binding { mutable: false, .. } | HirKind::Group | HirKind::Take { .. } => {
                    node.children.last().and_then(|child| loans[child.0])
                }
                HirKind::Tuple | HirKind::Array => {
                    node.children.iter().find_map(|child| loans[child.0])
                }
                _ => None,
            };
        }
    }
}
