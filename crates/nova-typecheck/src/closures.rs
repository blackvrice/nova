use crate::{Checker, DefinitionKind, HirId, HirKind, Resolution};
use nova_hir::{Module, PassingMode};
use std::collections::{BTreeMap, BTreeSet};

/// Classify by binding identity before changing any names, including shadowed locals.
pub(super) fn lift_static_lambdas(
    module: &mut Module,
    resolved: &nova_resolve::Resolved,
) -> Result<bool, crate::CheckError> {
    let mut heads = BTreeSet::new();
    let mut bindings = BTreeMap::new();
    for (i, node) in module.nodes().iter().enumerate() {
        match node.kind {
            HirKind::Call => {
                heads.insert(module.ungroup(node.children[0]));
            }
            HirKind::Binding {
                constant: false,
                mutable: false,
                has_type: false,
                ..
            } => {
                if let Some(def) = resolved.declaration_ids[i] {
                    let initializer = module.ungroup(*node.children.last().unwrap());
                    bindings.insert(initializer, def);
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
        if !captures.iter().all(|capture| {
            capture.mode == PassingMode::Read && lifted.contains(&capture.definition.0)
        }) || module.is_template_node(literal)
            || !matches!(node.kind, HirKind::Lambda { captures: 0, .. })
            || node.children[..node.children.len() - 1]
                .iter()
                .any(|p| module.nodes()[p.0].children.is_empty())
        {
            continue;
        }
        let calls = if heads.contains(&literal) {
            vec![literal]
        } else if let Some(binding) = bindings.get(&literal) {
            let calls = uses.remove(&binding.0).unwrap_or_default();
            if !calls.iter().all(|id| heads.contains(id)) {
                continue;
            }
            lifted.insert(binding.0);
            calls
        } else {
            continue;
        };
        module
            .lift_static_lambda(literal, &calls)
            .map_err(|_| crate::CheckError::InvalidResolution)?;
        changed = true;
    }
    Ok(changed)
}

impl Checker<'_> {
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
