use crate::{Checker, DefinitionKind, HirId, HirKind, Resolution};
use nova_hir::{LambdaChoices, LambdaSite, Module, PassingMode, SpecializationType};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CLOSURE_ALTERNATIVES: usize = 1024;
const MAX_CHOICE_SIGNATURE_NODES: usize = 262_144;

// Only direct lambda returns participate. Nested lambdas own their return sites.
fn returned_lambdas(module: &Module, item: HirId) -> Option<(HirId, Vec<HirId>)> {
    let node = module.node(item)?;
    let HirKind::Function { parameters, .. } = node.kind else {
        return None;
    };
    let signature = node.children[parameters];
    if module.node(signature)?.kind != HirKind::FunctionType
        || module.is_template_node(item)
        || module.method_owner(item).is_some()
        || module.specialization_template(item).is_some()
    {
        return None;
    }
    let mut returns = Vec::new();
    let mut pending = vec![*node.children.last()?];
    while let Some(id) = pending.pop() {
        let nested = module.node(id)?;
        match nested.kind {
            HirKind::Return => {
                let literal = module.ungroup(*nested.children.first()?);
                if !matches!(module.node(literal)?.kind, HirKind::Lambda { .. }) {
                    return None;
                }
                returns.push(literal);
            }
            HirKind::Lambda { .. } => {}
            _ => pending.extend(nested.children.iter().rev().copied()),
        }
    }
    (!returns.is_empty()).then_some((signature, returns))
}

/// The first returned literal supplies the caller-visible labels for every branch.
pub fn returned_lambda_labels(module: &Module) -> BTreeMap<HirId, HirId> {
    module
        .semantic_items()
        .into_iter()
        .filter_map(|item| {
            let (_, literals) = returned_lambdas(module, item)?;
            Some((item, *literals.first()?))
        })
        .collect()
}

/// The signature supplies missing types. Passing modes are part of the source
/// contract and must agree even when the type itself is omitted.
pub(super) fn lambda_annotations(module: &Module) -> BTreeMap<HirId, Result<(), &'static str>> {
    let mut annotations = BTreeMap::new();
    for (index, node) in module.nodes().iter().enumerate() {
        let (signature, literals) = match node.kind {
            HirKind::Binding {
                has_type: true,
                mutable: false,
                constant: false,
                ..
            } => (node.children[0], vec![module.ungroup(node.children[1])]),
            HirKind::Function { .. } => {
                let Some(pair) = returned_lambdas(module, HirId(index)) else {
                    continue;
                };
                pair
            }
            _ => continue,
        };
        let ty = &module.nodes()[signature.0];
        if ty.kind != HirKind::FunctionType {
            continue;
        }
        let alternatives = literals.len();
        let mut limit_hit = alternatives > MAX_CLOSURE_ALTERNATIVES;
        if alternatives > 1 && !limit_hit {
            let mut pending = vec![signature];
            let mut nodes = 0;
            while let Some(id) = pending.pop() {
                nodes += 1;
                if nodes > MAX_CHOICE_SIGNATURE_NODES / alternatives {
                    limit_hit = true;
                    break;
                }
                pending.extend(module.nodes()[id.0].children.iter().copied());
            }
        }
        for literal in literals {
            let lambda = &module.nodes()[literal.0];
            let HirKind::Lambda { captures, .. } = lambda.kind else {
                continue;
            };
            let parameters = &lambda.children[captures..lambda.children.len() - 1];
            let result = if limit_hit {
                Err("returned closure alternatives exceed the variant or signature expansion limit")
            } else if ty.children.len() != parameters.len() + 1 {
                Err("lambda parameter count does not match its function type")
            } else if parameters
                .iter()
                .zip(&ty.children)
                .any(|(actual, expected)| {
                    module.nodes()[actual.0].kind.passing_mode()
                        != module.nodes()[expected.0].kind.passing_mode()
                })
            {
                Err("lambda parameter mode does not match its function type")
            } else {
                Ok(())
            };
            annotations.insert(literal, result);
        }
    }
    annotations
}

/// Classify by binding identity before changing any names, including shadowed locals.
pub(super) fn lift_static_lambdas(
    module: &mut Module,
    resolved: &nova_resolve::Resolved,
    checked: &crate::Checked,
) -> Result<bool, crate::CheckError> {
    let annotations = lambda_annotations(module);
    let mut heads = BTreeMap::new();
    let mut arguments = BTreeMap::new();
    let mut spawns = BTreeMap::new();
    let mut bindings = BTreeMap::new();
    let mut blocks = BTreeMap::new();
    let mut factories = BTreeMap::new();
    let mut choices = Vec::new();
    for (i, node) in module.nodes().iter().enumerate() {
        match node.kind {
            HirKind::Function { .. } => {
                if let Some((signature, literals)) = returned_lambdas(module, HirId(i)) {
                    if let [literal] = literals.as_slice() {
                        factories.insert(*literal, HirId(i));
                    } else {
                        choices.push((HirId(i), signature, literals));
                    }
                }
            }
            HirKind::Call => {
                let head = module.ungroup(node.children[0]);
                heads.insert(head, HirId(i));
                for (index, &argument) in node.children[1..].iter().enumerate() {
                    let value = if matches!(
                        module.nodes()[argument.0].kind,
                        HirKind::NamedArgument { .. }
                    ) {
                        module.nodes()[argument.0].children[0]
                    } else {
                        argument
                    };
                    let parameter = checked.named_calls[i]
                        .as_ref()
                        .map_or(index, |mapping| mapping.parameters[index]);
                    arguments.insert(module.ungroup(value), (HirId(i), parameter, argument));
                }
                if checked.primitive_methods.get(&head)
                    == Some(&crate::PrimitiveMethod::ThreadSpawn)
                {
                    if let [_, argument] = node.children.as_slice() {
                        let operand = &module.nodes()[module.ungroup(*argument).0];
                        if matches!(operand.kind, HirKind::Take { .. }) {
                            spawns.insert(module.ungroup(operand.children[0]), HirId(i));
                        }
                    }
                }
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
                has_type,
                ..
            } => {
                if let Some(def) = resolved.declaration_ids[i] {
                    let initializer = module.ungroup(*node.children.last().unwrap());
                    if !has_type || matches!(annotations.get(&initializer), Some(Ok(_))) {
                        bindings.insert(initializer, (HirId(i), def));
                    }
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
    // Built-in forEach normally accepts a bare function pointer. Reuse the
    // checked callback lifting path for scalar collections. Only scalar captures
    // can be changed, so the visitor cannot resize its borrowed receiver.
    let mut traversals = BTreeMap::new();
    for (&literal, captures) in &resolved.captures {
        if captures.is_empty()
            || module.is_template_node(literal)
            || captures.iter().any(|c| {
                c.consumed
                    || match c.mode {
                        PassingMode::Read => false,
                        PassingMode::Change => checked
                            .types
                            .get(checked.definition_types[c.definition.0])
                            .and_then(crate::generics::scalar_name)
                            .is_none(),
                        PassingMode::Take => true,
                    }
            })
        {
            continue;
        }
        let references = match bindings.get(&literal) {
            Some((_, def)) => uses.get(&def.0).map_or(&[][..], Vec::as_slice),
            None => std::slice::from_ref(&literal),
        };
        for reference in references {
            let Some(&(call, 0, arg)) = arguments.get(reference) else {
                continue;
            };
            let &[head, _] = module.nodes()[call.0].children.as_slice() else {
                continue;
            };
            if checked.array_methods[head.0] != Some(crate::ArrayMethod::ForEach)
                || matches!(module.nodes()[arg.0].kind,HirKind::NamedArgument{name,..} if module.symbol(name)!=Some("visit"))
            {
                continue;
            }
            let receiver = module.nodes()[head.0].children[0];
            use crate::Type;
            use nova_hir::BuiltinType;
            // Preserve the exact view type so the generated call borrows the
            // original storage and the regular loan checks see its last use.
            let map_element = |ty| match ty {
                Type::String => Some("string"),
                other => crate::generics::scalar_name(other),
            };
            let (collection, key, item) = match checked.types.get(checked.type_table[receiver.0]) {
                Some(Type::Map(k, v)) => {
                    if !checked.scalar_environment(captures) {
                        continue;
                    }
                    let Some(key) = checked.types.get(k).and_then(map_element) else {
                        continue;
                    };
                    (BuiltinType::Map, Some(key), v)
                }
                Some(Type::Array(item)) => (BuiltinType::Array, None, item),
                Some(Type::Span(item)) => (BuiltinType::Span, None, item),
                Some(Type::ReadOnlySpan(item)) => (BuiltinType::ReadOnlySpan, None, item),
                _ => continue,
            };
            let Some(name) = checked.types.get(item).and_then(|ty| {
                if key.is_some() {
                    map_element(ty)
                } else {
                    crate::generics::scalar_name(ty)
                }
            }) else {
                continue;
            };
            traversals.insert(call, (collection, key, name));
        }
    }
    if !traversals.is_empty() {
        for (call, (collection, key, name)) in traversals {
            module
                .lower_collection_visitor(call, collection, key, name)
                .map_err(|_| crate::CheckError::InvalidResolution)?;
        }
        return Ok(true);
    }
    let mut static_choices = BTreeSet::new();
    choices.retain(|(factory, _, literals)| {
        let capture_free = literals
            .iter()
            .all(|literal| resolved.captures.get(literal).is_some_and(Vec::is_empty));
        let preserve = !capture_free
            || factory_calls(module, resolved, *factory, &uses, &heads, &bindings).is_some();
        if preserve {
            static_choices.extend(literals.iter().copied());
        }
        preserve
    });
    let mut changed = false;
    let mut lifted = BTreeSet::new();
    let mut callbacks = BTreeMap::<_, Vec<_>>::new();
    let mut callback_budget = MAX_CHOICE_SIGNATURE_NODES;
    let binding_of = |id: HirId| {
        let Resolution::Definition(def) = resolved.references.get(id.0).copied().flatten()? else {
            return None;
        };
        match resolved.definitions[def.0].kind {
            DefinitionKind::Local(binding) | DefinitionKind::Parameter(binding) => Some(binding),
            _ => None,
        }
    };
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
        } else if let Some(captures) = checked.lambda_captures.get(&literal) {
            captures.as_slice()
        } else {
            continue;
        };
        if module.is_template_node(literal) || matches!(annotations.get(&literal), Some(Err(_))) {
            continue;
        }
        let parameters = &node.children[count..node.children.len() - 1];
        let missing_type = parameters
            .iter()
            .any(|p| module.nodes()[p.0].children.is_empty());
        let signature = checked
            .lambda_pointer_contexts
            .get(&literal)
            .filter(|signature| {
                let SpecializationType::FunctionPointer(expected, _) = signature else {
                    return false;
                };
                expected.len() == parameters.len()
            });
        if missing_type && !annotations.contains_key(&literal) && signature.is_none() {
            continue;
        }
        if !environment.is_empty() {
            // Decide every use before changing the binding. A single escaping
            // reference disqualifies the entire static environment.
            let local = bindings.get(&literal);
            let references = match local {
                Some((_, def)) => uses.get(&def.0).map_or(&[][..], Vec::as_slice),
                None => std::slice::from_ref(&literal),
            };
            let mut direct = Vec::new();
            let mut passed = Vec::new();
            let scalar = checked.scalar_environment(captures);
            for &reference in references {
                if let Some(&call) = heads.get(&reference) {
                    direct.push((reference, call));
                    continue;
                }
                let mut analysis = CallbackAnalysis {
                    module,
                    resolved,
                    uses: &uses,
                    heads: &heads,
                    arguments: &arguments,
                    budget: &mut callback_budget,
                    fields: environment.len(),
                    checked,
                    scalar,
                };
                let Some(route) = analysis.route(reference, &mut Vec::new(), &mut BTreeSet::new())
                else {
                    break;
                };
                passed.push(route);
            }
            if !passed.is_empty() && direct.len() + passed.len() == references.len() {
                let site = if let Some(&(statement, _)) = local {
                    let Some(&block) = blocks.get(&statement) else {
                        continue;
                    };
                    LambdaSite::Local { block, statement }
                } else if let Some(signature) = signature {
                    LambdaSite::Callback {
                        signature: signature.clone(),
                    }
                } else {
                    continue;
                };
                let lifted = module
                    .lift_callback_value(literal, &direct, environment, site, binding_of)
                    .map_err(|_| crate::CheckError::InvalidResolution)?;
                for route in passed {
                    callbacks
                        .entry((route.call, route.function))
                        .or_default()
                        .push(nova_hir::CallbackSite {
                            route,
                            captures: environment,
                            lifted: lifted.clone(),
                        });
                }
                changed = true;
                continue;
            }
        }
        let mut site = LambdaSite::Direct;
        let worker = if let Some(&spawn) = spawns.get(&literal) {
            Some((None, vec![spawn]))
        } else {
            bindings.get(&literal).and_then(|&(statement, binding)| {
                let refs = uses.get(&binding.0)?;
                let sites = refs
                    .iter()
                    .map(|r| spawns.get(r).copied())
                    .collect::<Option<Vec<_>>>()?;
                (!sites.is_empty()).then_some((Some(statement), sites))
            })
        };
        let calls = if let Some((statement, spawns)) = worker {
            if node.children.len() != count + 1
                || !captures.iter().all(|capture| {
                    capture.mode == PassingMode::Take
                        && checked
                            .thread_safety(checked.definition_types[capture.definition.0])
                            .is_some_and(|safety| safety.sendable)
                })
            {
                continue;
            }
            site = LambdaSite::Worker { statement, spawns };
            Vec::new()
        } else if let Some(&call) = heads.get(&literal) {
            vec![(literal, call)]
        } else if let Some((&(statement, binding), calls)) =
            bindings
                .get(&literal)
                .and_then(|binding @ &(_, definition)| {
                    let references = uses.get(&definition.0).map_or(&[][..], Vec::as_slice);
                    let calls = references
                        .iter()
                        .map(|id| Some((*id, *heads.get(id)?)))
                        .collect::<Option<Vec<_>>>()?;
                    Some((binding, calls))
                })
        {
            if annotations.contains_key(&literal)
                || environment.iter().any(|c| c.mode == PassingMode::Take)
            {
                let Some(&block) = blocks.get(&statement) else {
                    continue;
                };
                site = LambdaSite::Local { block, statement };
            }
            if environment.is_empty() {
                lifted.insert(binding.0);
            }
            calls
        } else if let Some((function, FactoryCalls { calls, storage })) =
            factories.get(&literal).and_then(|&function| {
                if !matches!(annotations.get(&literal), Some(Ok(())))
                    || environment
                        .iter()
                        .any(|capture| capture.mode != PassingMode::Take)
                {
                    return None;
                }
                Some((
                    function,
                    factory_calls(module, resolved, function, &uses, &heads, &bindings)?,
                ))
            })
        {
            site = LambdaSite::Returned { function, storage };
            calls
        } else if captures.is_empty()
            && !static_choices.contains(&literal)
            && (!missing_type || signature.is_some())
        {
            site = LambdaSite::Pointer {
                signature: signature.cloned(),
            };
            Vec::new()
        } else {
            continue;
        };
        module
            .lift_static_lambda(literal, &calls, environment, site, binding_of)
            .map_err(|_| crate::CheckError::InvalidResolution)?;
        changed = true;
    }
    for ((call, function), sites) in callbacks {
        module
            .lift_callbacks(call, function, sites)
            .map_err(|_| crate::CheckError::InvalidResolution)?;
        changed = true;
    }
    for (factory, signature, literals) in choices {
        let alternatives = literals
            .into_iter()
            .map(|literal| {
                if !matches!(annotations.get(&literal), Some(Ok(()))) {
                    return None;
                }
                let captures = resolved.captures.get(&literal)?;
                let environment = if captures.is_empty() {
                    &[][..]
                } else {
                    checked.lambda_captures.get(&literal)?.as_slice()
                };
                environment
                    .iter()
                    .all(|capture| capture.mode == PassingMode::Take)
                    .then_some((literal, environment))
            })
            .collect::<Option<Vec<_>>>();
        let Some(alternatives) = alternatives else {
            continue;
        };
        let Some(FactoryCalls { calls, storage }) =
            factory_calls(module, resolved, factory, &uses, &heads, &bindings)
        else {
            continue;
        };
        module
            .lift_lambda_choices(
                LambdaChoices {
                    factory,
                    signature,
                    alternatives,
                    calls,
                    storage,
                },
                binding_of,
            )
            .map_err(|_| crate::CheckError::InvalidResolution)?;
        changed = true;
    }
    Ok(changed)
}

struct CallbackAnalysis<'a> {
    module: &'a Module,
    resolved: &'a nova_resolve::Resolved,
    uses: &'a BTreeMap<usize, Vec<HirId>>,
    heads: &'a BTreeMap<HirId, HirId>,
    arguments: &'a BTreeMap<HirId, (HirId, usize, HirId)>,
    budget: &'a mut usize,
    fields: usize,
    checked: &'a crate::Checked,
    scalar: bool,
}
impl CallbackAnalysis<'_> {
    fn route(
        &mut self,
        reference: HirId,
        path: &mut Vec<(HirId, HirId)>,
        cycles: &mut BTreeSet<HirId>,
    ) -> Option<nova_hir::CallbackRoute> {
        // Only new bodies count towards the forwarding depth limit.
        if path.len() >= 32 {
            return None;
        }
        let (module, resolved) = (self.module, self.resolved);
        let &(call, index, argument) = self.arguments.get(&reference)?;
        let args = &module.node(call)?.children;
        let head = module.ungroup(args[0]);
        let Resolution::Definition(def) = resolved.references.get(head.0).copied().flatten()?
        else {
            return None;
        };
        let DefinitionKind::Function(function) = resolved.definitions[def.0].kind else {
            return None;
        };
        // The original template may be shared by callbacks with different
        // environments. Copy only its resolved concrete body.
        let function = module.specialization_target(args[0]).unwrap_or(function);
        // A pending closure can prevent the final named-call certificate
        // from being built. Recover the slot from the declared label.
        let index = if let HirKind::NamedArgument { name, .. } = module.node(argument)?.kind {
            module.function_parameters(function).iter().position(|p|
                matches!(module.nodes()[p.0].kind, HirKind::Parameter {name: label,..} if label == name))?
        } else {
            index
        };
        let node = module.node(function)?;
        let HirKind::Function { parameters, .. } = node.kind else {
            return None;
        };
        if module.is_template_node(function)
            || index >= parameters
            || !matches!(module.node(*node.children.last()?)?.kind, HirKind::Block)
        {
            return None;
        }
        let parameter = node.children[index];
        let param = module.node(parameter)?;
        if param.kind.passing_mode() != PassingMode::Read
            || !matches!(
                module.node(*param.children.first()?)?.kind,
                HirKind::FunctionType
            )
        {
            return None;
        }
        let binding = resolved.declaration_ids[parameter.0]?;
        let references = self.uses.get(&binding.0).map_or(&[][..], Vec::as_slice);
        *self.budget = self
            .budget
            .checked_sub(self.fields.saturating_mul(references.len() + 1))?;
        // Template copying requires a postorder source tree. Do not duplicate
        // previously lifted environments or recursively expand nested closures.
        let mut pending = vec![function];
        while let Some(id) = pending.pop() {
            *self.budget = self.budget.checked_sub(1)?;
            let item = module.node(id)?;
            if matches!(item.kind, HirKind::Lambda { .. })
                || module.captured_local(id).is_some()
                || item.children.iter().any(|child| child.0 >= id.0)
            {
                return None;
            }
            pending.extend_from_slice(&item.children);
        }
        path.push((function, parameter));
        let mut recursive_calls = Vec::new();
        let mut traversals = Vec::new();
        let mut invocations = Vec::new();
        let mut forwards = Vec::new();
        for &id in references {
            if let Some(&target) = self.heads.get(&id) {
                invocations.push(target);
            } else if let Some(&(call, _, _)) = self.arguments.get(&id).filter(|(call, _, _)| {
                let head = module.nodes()[call.0].children[0];
                module.visitor_fields(*call).is_some()
                    || (self.scalar
                        && self.checked.array_methods[head.0] == Some(crate::ArrayMethod::ForEach))
            }) {
                traversals.push(call);
            } else {
                let &(target, slot, argument) = self.arguments.get(&id)?;
                let head = module.nodes()[target.0].children[0];
                let callee = module.specialization_target(head).or_else(|| {
                    let def = self.checked.calls[target.0]?;
                    match resolved.definitions[def.0].kind {
                        DefinitionKind::Function(id) => Some(id),
                        _ => None,
                    }
                });
                if let Some(callee) = callee {
                    if let Some(&(_, destination)) = path.iter().find(|(f, _)| *f == callee) {
                        // A recursive edge must return the same environment to
                        // its original parameter, regardless of intervening slots.
                        if !self.scalar
                            || module.function_parameters(callee).get(slot) != Some(&destination)
                        {
                            return None;
                        }
                        cycles.insert(destination);
                        recursive_calls.push((target, argument, destination));
                        continue;
                    }
                }
                forwards.push(self.route(id, path, cycles)?);
            }
        }
        path.pop();
        // A cycle that only passes the closure around has no proven use.
        // Preserve the unsupported-callback diagnostic for that case.
        if cycles.remove(&parameter)
            && invocations.is_empty()
            && traversals.is_empty()
            && !forwards.iter().any(has_callback_use)
        {
            return None;
        }
        Some(nova_hir::CallbackRoute {
            call,
            function,
            reference,
            argument,
            index,
            invocations,
            recursive_calls,
            traversals,
            forwards,
        })
    }
}

fn has_callback_use(route: &nova_hir::CallbackRoute) -> bool {
    !route.invocations.is_empty()
        || !route.traversals.is_empty()
        || route.forwards.iter().any(has_callback_use)
}

struct FactoryCalls {
    calls: Vec<(HirId, HirId)>,
    storage: BTreeMap<HirId, HirId>,
}

fn factory_calls(
    module: &Module,
    resolved: &nova_resolve::Resolved,
    function: HirId,
    uses: &BTreeMap<usize, Vec<HirId>>,
    heads: &BTreeMap<HirId, HirId>,
    bindings: &BTreeMap<HirId, (HirId, nova_resolve::DefId)>,
) -> Option<FactoryCalls> {
    let factory = resolved.declaration_ids[function.0]?;
    let mut storage = BTreeMap::new();
    let mut calls = Vec::new();
    for head in uses.get(&factory.0).into_iter().flatten() {
        let call = heads.get(head)?;
        let &(statement, instance) = bindings.get(call)?;
        if module.is_template_node(statement) {
            return None;
        }
        for reference in uses.get(&instance.0).into_iter().flatten() {
            storage.insert(*reference, statement);
            calls.push((*reference, *heads.get(reference)?));
        }
    }
    Some(FactoryCalls { calls, storage })
}

impl crate::Checked {
    fn scalar_environment(&self, captures: &[nova_resolve::Capture]) -> bool {
        captures.iter().all(|capture| {
            !capture.consumed
                && capture.mode != PassingMode::Take
                && self
                    .types
                    .get(self.definition_types[capture.definition.0])
                    .and_then(crate::generics::scalar_name)
                    .is_some()
        })
    }
}

#[derive(Default)]
pub(super) struct VisitorLoans {
    pub(super) pending: BTreeMap<HirId, usize>,
    changes: BTreeMap<(HirId, usize), HirId>,
    origins: Vec<Option<HirId>>,
    pub(super) traversals: BTreeMap<HirId, BTreeSet<HirId>>,
}

impl Checker<'_> {
    pub(super) fn pending_visitor(&self, argument: HirId) -> Option<HirId> {
        self.visitors
            .origins
            .get(argument.0)
            .copied()
            .flatten()
            .filter(|lambda| self.visitors.pending.contains_key(lambda))
    }

    pub(super) fn scalar_visitor(&self, argument: HirId, parameter: HirId) -> bool {
        if !self
            .visitors
            .traversals
            .values()
            .any(|targets| targets.contains(&parameter))
        {
            return false;
        }
        let Some(lambda) = self.pending_visitor(argument) else {
            return false;
        };
        self.result
            .scalar_environment(&self.resolved.captures[&lambda])
    }

    // Follow immutable aliases once, using binding identities rather than names.
    pub(super) fn index_visitor_loans(&mut self) {
        if self.visitors.pending.is_empty() {
            return;
        }
        let changes = &mut self.visitors.changes;
        for lambda in self.visitors.pending.keys() {
            for capture in &self.resolved.captures[lambda] {
                if capture.mode == PassingMode::Change {
                    changes.insert((*lambda, capture.definition.0), capture.source);
                }
            }
        }
        let nodes = self.module.nodes();
        self.visitors.origins = vec![None; nodes.len()];
        for (index, node) in nodes.iter().enumerate() {
            if node.kind == HirKind::Call && self.module.is_template_node(HirId(index)) {
                if let Some((source, visit)) = self.forwarded_visitor(&node.children) {
                    self.visitors
                        .traversals
                        .entry(source)
                        .or_default()
                        .insert(visit);
                }
            }
            self.visitors.origins[index] = match node.kind {
                HirKind::Lambda { .. } => Some(HirId(index)),
                HirKind::Binding { mutable: false, .. }
                | HirKind::Group
                | HirKind::NamedArgument { .. } => node
                    .children
                    .last()
                    .and_then(|id| self.visitors.origins[id.0]),
                HirKind::Name(_) => match self.resolved.references[index] {
                    Some(Resolution::Definition(def)) => {
                        match self.resolved.definitions[def.0].kind {
                            DefinitionKind::Local(binding) => self.visitors.origins[binding.0],
                            // Only function parameters carry visitor identity through
                            // let bindings. A local collection may be a separate value.
                            DefinitionKind::Parameter(param)
                                if nodes[param.0].children.first().is_some_and(|ty| {
                                    matches!(nodes[ty.0].kind, HirKind::FunctionType)
                                }) =>
                            {
                                Some(param)
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                },
                _ => None,
            };
        }
        self.propagate_visitors();
    }

    // Index candidate edges by declaration identity. The caller still has to
    // prove the Iterable contract and the concrete built-in receiver type.
    fn forwarded_visitor(&self, children: &[HirId]) -> Option<(HirId, HirId)> {
        let &[head, arg] = children else { return None };
        let head = self.module.node(head)?;
        let HirKind::Projection { name, .. } = head.kind else {
            return None;
        };
        if self.module.symbol(name) != Some("forEach") {
            return None;
        }
        if let HirKind::NamedArgument { name, .. } = self.module.node(arg)?.kind {
            if self.module.symbol(name) != Some("visit") {
                return None;
            }
        }
        Some((
            self.forwarded_parameter(head.children[0])?,
            self.forwarded_parameter(self.argument_value(arg))?,
        ))
    }

    fn forwarded_parameter(&self, value: HirId) -> Option<HirId> {
        let Resolution::Definition(def) = self.resolved.references[self.module.ungroup(value).0]?
        else {
            return None;
        };
        match self.resolved.definitions[def.0].kind {
            DefinitionKind::Parameter(id) => Some(id),
            DefinitionKind::Local(binding) => self.visitors.origins[binding.0]
                .filter(|id| matches!(self.module.nodes()[id.0].kind, HirKind::Parameter { .. })),
            _ => None,
        }
    }

    // Resolve only unambiguous calls with all required arguments. This diagnostic pass
    // must not emit speculative errors for uninstantiated generic bodies.
    fn forwarding_arguments(&self, children: &[HirId]) -> Option<BTreeMap<HirId, HirId>> {
        let (&head, args) = children.split_first()?;
        let def = self.callee_definition(head)?;
        let DefinitionKind::Function(function) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        if !self.generic_signatures.contains_key(&function) {
            return None;
        }
        let params = self.module.function_parameters(function);
        if args.len() > params.len() {
            return None;
        }
        let mut named = false;
        let mut seen = BTreeSet::new();
        let mut mapped = BTreeMap::new();
        for (index, &arg) in args.iter().enumerate() {
            let slot = match self.module.nodes()[arg.0].kind {
                HirKind::NamedArgument { name, .. } => {
                    named = true;
                    *self.parameter_indices.get(&def.0)?.get(&name)?
                }
                _ if named => return None,
                _ => index,
            };
            let param = *params.get(slot)?;
            if !seen.insert(param) {
                return None;
            }
            if let Some(actual) = self.forwarded_parameter(self.argument_value(arg)) {
                mapped.insert(param, actual);
            }
        }
        if args.len() < params.len()
            && params.iter().any(|param| {
                !seen.contains(param) && self.module.nodes()[param.0].children.len() != 2
            })
        {
            return None;
        }
        Some(mapped)
    }

    fn propagate_visitors(&mut self) {
        if self.visitors.traversals.is_empty() {
            return;
        }
        let (sources, visitors) = self.traversal_parameters();
        self.visitors.traversals.retain(|source, targets| {
            targets.retain(|target| visitors.contains(target));
            sources.contains(source) && !targets.is_empty()
        });
        if self.visitors.traversals.is_empty() {
            return;
        }
        let mut calls = Vec::new();
        let mut callers = BTreeMap::<HirId, Vec<usize>>::new();
        for (index, node) in self.module.nodes().iter().enumerate() {
            if node.kind != HirKind::Call || !self.module.is_template_node(HirId(index)) {
                continue;
            }
            let Some(mapping) = self.forwarding_arguments(&node.children) else {
                continue;
            };
            for (&param, actual) in &mapping {
                if sources.contains(&param) && sources.contains(actual) {
                    callers.entry(param).or_default().push(calls.len());
                }
            }
            calls.push(mapping);
        }
        // Propagate pairs through the same call site only. Deduplication
        // terminates cycles; cap fan-out on malformed or adversarial inputs.
        let mut work = Vec::new();
        for (&source, targets) in &self.visitors.traversals {
            work.extend(targets.iter().map(|&target| (source, target)));
        }
        const MAX_VISITOR_EDGES: usize = 262_144;
        let mut budget = MAX_VISITOR_EDGES;
        while let Some((source, target)) = work.pop() {
            for &index in callers.get(&source).into_iter().flatten() {
                if budget == 0 {
                    return;
                }
                budget -= 1;
                let mapping = &calls[index];
                let Some(&visit) = mapping.get(&target) else {
                    continue;
                };
                let receiver = mapping[&source];
                if visitors.contains(&visit)
                    && self
                        .visitors
                        .traversals
                        .entry(receiver)
                        .or_default()
                        .insert(visit)
                {
                    work.push((receiver, visit));
                }
            }
        }
    }

    // Called only after resolution identifies a built-in collection traversal.
    pub(super) fn visitor_conflict(&mut self, receiver: HirId, arg: HirId) -> bool {
        let receiver = self.module.ungroup(receiver);
        let (Some(Resolution::Definition(owner)), Some(&Some(lambda))) = (
            self.resolved.references[receiver.0],
            self.visitors.origins.get(arg.0),
        ) else {
            return false;
        };
        let Some(&source) = self.visitors.changes.get(&(lambda, owner.0)) else {
            return false;
        };
        if let Some(slot) = self.visitors.pending.remove(&lambda) {
            self.report(
                4201,
                self.module.nodes()[receiver.0].span,
                "cannot iterate a collection borrowed for change by its visitor",
                Some(self.module.nodes()[source.0].span),
            );
            // Replace the fallback in place, preserving diagnostic order.
            self.result.diagnostics.swap_remove(slot);
        }
        true
    }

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
                        mutable: def.mutable,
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
