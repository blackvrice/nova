use crate::*;
use std::collections::BTreeMap;

impl Checker<'_> {
    pub(super) fn schedule_overload_arguments(
        &mut self,
        id: HirId,
        context: Context,
        pending: &mut Vec<Work>,
    ) {
        let node = &self.module.nodes()[id.0];
        let callbacks = self.common_callback_types(id, None);
        // Only delay contextual function values. MIR still evaluates the
        // original arguments in source order, including effectful expressions.
        let deferred = node.children[1..]
            .iter()
            .enumerate()
            .map(|(ordinal, &child)| {
                let value = self.module.ungroup(self.argument_value(child));
                callbacks[ordinal].is_none()
                    && match self.module.nodes()[value.0].kind {
                        HirKind::Lambda { .. } => true,
                        // A concrete named function already has a signature. Checking
                        // it now can disambiguate another callback in the same call.
                        HirKind::Name(_) => matches!(self.resolved.references[value.0],
                    Some(Resolution::Definition(def)) if self.function_needs_context(def)),
                        _ => false,
                    }
            })
            .collect::<Vec<_>>();
        if deferred.contains(&true) {
            pending.push(Work::OverloadCallbacks(id, context, deferred.clone()));
        }
        for (ordinal, &child) in node.children[1..].iter().enumerate().rev() {
            if deferred[ordinal] {
                continue;
            }
            let value = self.module.ungroup(self.argument_value(child));
            if matches!(self.module.nodes()[value.0].kind, HirKind::Change { .. }) {
                self.change_arguments.insert(value.0);
            }
            pending.push(Work::Enter(
                child,
                Context {
                    expected: callbacks[ordinal],
                    expected_span: None,
                    direct_callee: false,
                    ..context
                },
            ));
        }
    }

    pub(super) fn schedule_overload_callbacks(
        &mut self,
        id: HirId,
        context: Context,
        deferred: &[bool],
        pending: &mut Vec<Work>,
    ) {
        let callbacks = self.common_callback_types(id, Some(deferred));
        for (ordinal, &child) in self.module.nodes()[id.0].children[1..]
            .iter()
            .enumerate()
            .rev()
        {
            if deferred[ordinal] {
                pending.push(Work::Enter(
                    child,
                    Context {
                        expected: callbacks[ordinal],
                        expected_span: None,
                        direct_callee: false,
                        ..context
                    },
                ));
            }
        }
    }

    pub(super) fn overload_group(&self, id: HirId) -> Option<&[DefId]> {
        if self.resolved.overloads.is_empty() {
            return None;
        }
        let node = &self.module.nodes()[id.0];
        if node.kind != HirKind::Call {
            return None;
        }
        let head = self.module.ungroup(node.children[0]);
        if let Some(def) = self.result.method_callees[head.0] {
            return self.resolved.overloads.get(&def.0).map(Vec::as_slice);
        }
        let Resolution::Definition(def) = self.resolved.references[head.0]? else {
            return None;
        };
        self.resolved.overloads.get(&def.0).map(Vec::as_slice)
    }

    // Reject impossible call shapes before contextualizing callback values.
    // A surviving generic or disagreeing signature still prevents a guess.
    fn common_callback_types(
        &mut self,
        call: HirId,
        deferred: Option<&[bool]>,
    ) -> Vec<Option<TypeId>> {
        let count = self.module.nodes()[call.0].children.len() - 1;
        let mut common = vec![None; count];
        let mut first = true;
        let Some(group) = self.overload_group(call).map(<[_]>::to_vec) else {
            return common;
        };
        for def in group {
            let Some(args) = self.bind_overload(call, def) else {
                continue;
            };
            let Some(signature) = &self.result.signatures[def.0] else {
                return vec![None; count];
            };
            if let Some(deferred) = deferred {
                if args
                    .iter()
                    .zip(deferred)
                    .any(|(&(at, value, mode), &skip)| {
                        if skip {
                            return false;
                        }
                        let actual = self.ty(self.result.type_table[value.0]);
                        let Some(&parameter) = signature.parameters.get(at) else {
                            return true;
                        };
                        let expected = self.ty(parameter);
                        actual != Type::Error
                            && actual != expected
                            && (mode == PassingMode::Change || !actual.widens_to(expected))
                    })
                {
                    continue;
                }
            }
            for (slot, (at, _, _)) in common.iter_mut().zip(args) {
                let expected = signature
                    .parameters
                    .get(at)
                    .copied()
                    .filter(|&ty| matches!(self.ty(ty), Type::FunctionPointer(_)));
                if first {
                    *slot = expected;
                } else if *slot != expected {
                    *slot = None;
                }
            }
            first = false;
        }
        common
    }

    pub(super) fn check_overload_declarations(&mut self) {
        for group in self.resolved.overloads.values() {
            let mut seen = BTreeMap::new();
            for &def in group {
                let definition = &self.resolved.definitions[def.0];
                let DefinitionKind::Function(item) = definition.kind else {
                    continue;
                };
                let span = definition.span.unwrap_or(self.module.nodes()[item.0].span);
                let Some(sig) = self.result.signatures[def.0].as_ref() else {
                    continue;
                };
                let key = self
                    .module
                    .function_parameters(item)
                    .iter()
                    .zip(&sig.parameters)
                    .map(|(p, &ty)| {
                        let kind = &self.module.nodes()[p.0].kind;
                        let label = match kind {
                            HirKind::Parameter { name, .. } => Some(*name),
                            _ => None,
                        };
                        (label, kind.passing_mode(), ty)
                    })
                    .collect::<Vec<_>>();
                if let Some(previous) = seen.insert(key, span) {
                    let message = if self.resolved.method_owners.contains_key(&def.0) {
                        "duplicate struct member".to_owned()
                    } else {
                        format!("duplicate definition {}", definition.name)
                    };
                    self.report(2002, span, &message, Some(previous));
                }
            }
        }
    }

    fn bind_overload(&mut self, id: HirId, def: DefId) -> Option<Vec<(usize, HirId, PassingMode)>> {
        let node = &self.module.nodes()[id.0];
        let DefinitionKind::Function(item) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        let head = node.children[0];
        let projection = &self.module.nodes()[head.0];
        let access = if let HirKind::Projection { name, .. } = projection.kind {
            self.check_constrained_method(head, projection.children[0], name, None, def)
        } else {
            interfaces::MethodAccess::Direct
        };
        if access == interfaces::MethodAccess::Denied
            || (access == interfaces::MethodAccess::Direct
                && !self.module.visible_from(item, node.span.file()))
        {
            return None;
        }
        let params = self.module.function_parameters(item);
        let mut arguments = Vec::new();
        let mut filled = vec![false; params.len()];
        let offset = usize::from(self.resolved.method_owners.contains_key(&def.0));
        if offset != 0 {
            *filled.first_mut()? = true;
        }
        let mut named = false;
        for (ordinal, &arg) in node.children[1..].iter().enumerate() {
            let at = match self.module.nodes()[arg.0].kind {
                HirKind::NamedArgument { name, .. } => {
                    named = true;
                    *self.parameter_indices.get(&def.0)?.get(&name)?
                }
                _ if named => return None,
                _ => ordinal + offset,
            };
            if std::mem::replace(filled.get_mut(at)?, true) {
                return None;
            }
            let value = self.argument_value(arg);
            let mode = match self.module.nodes()[self.module.ungroup(value).0].kind {
                HirKind::Take { .. } => PassingMode::Take,
                HirKind::Change { .. } => PassingMode::Change,
                _ => PassingMode::Read,
            };
            if self.module.nodes()[params[at].0].kind.passing_mode() != mode {
                return None;
            }
            arguments.push((at, value, mode));
        }
        if params
            .iter()
            .zip(filled)
            .any(|(p, used)| !used && self.module.nodes()[p.0].children.len() == 1)
        {
            return None;
        }
        Some(arguments)
    }

    fn overload_cost(
        &mut self,
        id: HirId,
        def: DefId,
    ) -> Option<(Vec<u8>, Option<generics::Request>)> {
        let node = &self.module.nodes()[id.0];
        let DefinitionKind::Function(item) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        let arguments = self
            .bind_overload(id, def)?
            .into_iter()
            .map(|(at, value, mode)| (at, self.result.type_table[value.0], mode))
            .collect::<Vec<_>>();
        if self.module.is_template_node(item) {
            return self
                .infer_overload(item, &arguments, node.children[0], None)
                .map(|(cost, request)| (cost, Some(request)));
        }
        let sig = self.result.signatures[def.0].as_ref()?;
        let mut costs = Vec::new();
        for (at, actual, mode) in arguments {
            let actual = self.ty(actual);
            let expected = self.ty(*sig.parameters.get(at)?);
            costs.push(if actual == expected {
                0
            } else if mode != PassingMode::Change && actual.widens_to(expected) {
                1
            } else {
                return None;
            });
        }
        Some((costs, None))
    }

    pub(super) fn specialized_overload(&mut self, request: generics::Request) -> Option<DefId> {
        let Some(instance) = self.module.specialization_target(request.head) else {
            self.result.specialization_requests.push(request);
            return None;
        };
        if self.module.specialization_template(instance) != Some(request.template)
            || self.module.specialization_arguments(instance) != Some(&request.types)
        {
            self.report(
                2101,
                self.module.nodes()[request.head.0].span,
                "inconsistent overload specialization",
                None,
            );
            return None;
        }
        self.resolved.declaration_ids[instance.0]
    }

    pub(super) fn select_overload(&mut self, id: HirId) -> bool {
        let node = &self.module.nodes()[id.0];
        if node.children[1..]
            .iter()
            .any(|a| self.ty(self.result.type_table[a.0]) == Type::Error)
        {
            return false;
        }
        // A unique Pareto minimum must attain every component minimum. Compare
        // costs in source order even when labels reorder formal parameters.
        let mut minima = vec![1; node.children.len() - 1];
        let mut winner = None;
        let mut tied = false;
        let mut viable = false;
        for def in self.overload_group(id).expect("overload set").to_vec() {
            let Some((cost, request)) = self.overload_cost(id, def) else {
                continue;
            };
            let improved = cost.iter().zip(&minima).any(|(a, b)| a < b);
            for (best, &current) in minima.iter_mut().zip(&cost) {
                *best = (*best).min(current);
            }
            if improved {
                winner = None;
                tied = false;
            }
            if cost == minima {
                tied = winner.replace((def, request)).is_some();
            }
            viable = true;
        }
        if let Some((mut def, request)) = winner.filter(|_| !tied) {
            if let Some(request) = request {
                let Some(target) = self.specialized_overload(request) else {
                    return false;
                };
                def = target;
            }
            let head = node.children[0];
            self.overload_targets.insert(head.0, def);
            if let HirKind::Projection { name, name_span } = self.module.nodes()[head.0].kind {
                self.result.method_callees[head.0] = None;
                self.projection(head, name, name_span, true);
                return self.result.method_callees[head.0] == Some(def);
            }
            true
        } else {
            self.report(
                2201,
                node.span,
                if viable {
                    "ambiguous overload: no unique best conversion"
                } else {
                    "no matching overload for these arguments"
                },
                None,
            );
            false
        }
    }
}
