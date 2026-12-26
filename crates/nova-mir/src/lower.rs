use crate::*;
use nova_hir::{HirKind, Module as HirModule, PassingMode};
use nova_resolve::{DefId, DefinitionKind, Resolution, Resolved};
use nova_typecheck::{ArrayMethod, Checked, ConstEvaluation, PrimitiveMethod, SharedMethod};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoweringError {
    FrontendErrors,
    InvalidAnalysis,
    InvalidMir(Vec<ValidationError>),
    Impure(Vec<PurityError>),
    UnprovenNoPanic(Vec<(Span, SourceInfo)>),
}
impl fmt::Display for LoweringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MIR lowering rejected input: {self:?}")
    }
}
impl std::error::Error for LoweringError {}

fn implicit_move(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
    statement: HirId,
) -> Option<(HirId, DefId)> {
    let node = &hir.nodes()[statement.0];
    let source = match node.kind {
        HirKind::Binding {
            constant: false, ..
        } => *node.children.last()?,
        HirKind::Assignment
            if matches!(hir.nodes()[node.children[0].0].kind, HirKind::Name(_))
                || checked.initializer_fields.contains_key(&node.children[0].0) =>
        {
            node.children[1]
        }
        _ => return None,
    };
    let (source, def) = local_source(hir, resolved, source)?;
    let ty = checked.types.get(checked.type_table[source.0])?;
    needs_drop(ty, checked).then_some((source, def))
}

fn local_source(hir: &HirModule, resolved: &Resolved, source: HirId) -> Option<(HirId, DefId)> {
    let source = hir.ungroup(source);
    let Some(Resolution::Definition(def)) = resolved.references[source.0] else {
        return None;
    };
    let definition = &resolved.definitions[def.0];
    (matches!(
        definition.kind,
        DefinitionKind::Local(_) | DefinitionKind::Parameter(_)
    ) && !definition.constant)
        .then_some((source, def))
}

fn needs_drop(ty: Type, checked: &Checked) -> bool {
    nova_types::needs_drop(ty, &checked.structs)
}

fn is_struct_constructor(checked: &Checked, resolved: &Resolved, call: HirId) -> bool {
    checked.calls[call.0]
        .is_some_and(|def| matches!(resolved.definitions[def.0].kind, DefinitionKind::Struct(_)))
}

fn is_constructor(checked: &Checked, resolved: &Resolved, call: HirId) -> bool {
    checked.variants[call.0].is_some() || is_struct_constructor(checked, resolved, call)
}

fn method_receiver(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
    head: HirId,
) -> Option<(HirId, PassingMode)> {
    let definition = checked.method_callees[head.0]?;
    let DefinitionKind::Function(method) = resolved.definitions[definition.0].kind else {
        return None;
    };
    let parameter = hir.nodes()[method.0].children[0];
    Some((
        hir.nodes()[head.0].children[0],
        hir.nodes()[parameter.0].kind.passing_mode(),
    ))
}

fn owned_operand_move(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
    element: HirId,
) -> Option<(HirId, DefId)> {
    let site = hir.ungroup(element);
    let value = if matches!(hir.nodes()[site.0].kind, HirKind::NamedArgument { .. }) {
        hir.nodes()[site.0].children[0]
    } else {
        site
    };
    let (source, def) = local_source(hir, resolved, value)?;
    let ty = checked.types.get(checked.type_table[source.0])?;
    needs_drop(ty, checked).then_some((source, def))
}

/// Constructed only after validation and effect checks have succeeded.
pub struct VerifiedModule(Module);

impl VerifiedModule {
    pub fn into_module(self) -> Module {
        self.0
    }
}

/// The caller still supplies lexer and parser error state.
pub fn lower_analysis(
    analysis: &nova_typecheck::Analysis,
    upstream_has_errors: bool,
) -> Result<VerifiedModule, LoweringError> {
    let typed = analysis.view();
    check_frontend(
        &typed.module,
        &typed.resolved,
        &typed.checked,
        upstream_has_errors,
    )?;
    lower_checked(&typed.module, &typed.resolved, &typed.checked)
}

fn check_frontend(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
    upstream_has_errors: bool,
) -> Result<(), LoweringError> {
    if upstream_has_errors
        || hir.has_errors()
        || checked.has_errors()
        || !resolved.diagnostics.is_empty()
    {
        return Err(LoweringError::FrontendErrors);
    }
    Ok(())
}

/// `upstream_has_errors` MUST include Lexer and Parser diagnostics. Recovery HIR
/// alone cannot prove that the source had no inserted punctuation.
/// Public, mutable side tables are verified before they can become successful MIR.
pub fn lower(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
    upstream_has_errors: bool,
) -> Result<Module, LoweringError> {
    check_frontend(hir, resolved, checked, upstream_has_errors)?;
    // Recompute to establish exact module/table correspondence, not merely lengths.
    // This also protects all indexing below from malformed external side tables.
    if nova_resolve::resolve(hir) != *resolved
        || nova_typecheck::check(hir, resolved).map_err(|_| LoweringError::InvalidAnalysis)?
            != *checked
    {
        return Err(LoweringError::InvalidAnalysis);
    }
    lower_checked(hir, resolved, checked).map(VerifiedModule::into_module)
}

fn lower_checked(
    hir: &HirModule,
    resolved: &Resolved,
    checked: &Checked,
) -> Result<VerifiedModule, LoweringError> {
    let sources = hir
        .nodes()
        .iter()
        .enumerate()
        .map(|(index, n)| SourceInfo {
            hir: HirId(index),
            span: n.span,
            origin: n.origin,
        })
        .collect::<Vec<_>>();
    let ty = |id| checked.types.get(id).ok_or(LoweringError::InvalidAnalysis);
    let mut taken_definitions: std::collections::BTreeSet<_> = hir
        .nodes()
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            let place = match node.kind {
                HirKind::Step { .. } | HirKind::Take { .. } | HirKind::Change { .. } => {
                    Some(node.children[0])
                }
                HirKind::Try { .. }
                    if checked
                        .types
                        .get(checked.type_table[node.children[0].0])
                        .is_some_and(|ty| checked.requires_move(ty)) =>
                {
                    Some(node.children[0])
                }
                HirKind::Call => method_receiver(hir, resolved, checked, node.children[0])
                    .and_then(|(receiver, mode)| (mode != PassingMode::Read).then_some(receiver)),
                _ => None,
            };
            if let Some(place) = place {
                let mut root = hir.ungroup(place);
                while matches!(
                    hir.nodes()[root.0].kind,
                    HirKind::Index | HirKind::Projection { .. } | HirKind::TupleProjection { .. }
                ) {
                    root = hir.ungroup(hir.nodes()[root.0].children[0]);
                }
                match resolved.references[root.0] {
                    Some(Resolution::Definition(def)) => Some(def.0),
                    _ => None,
                }
            } else {
                implicit_move(hir, resolved, checked, HirId(index)).map(|(_, def)| def.0)
            }
        })
        .collect();
    for (index, node) in hir.nodes().iter().enumerate() {
        if hir.is_abstract_node(HirId(index)) {
            continue;
        }
        let id = HirId(index);
        let operands = match node.kind {
            HirKind::FillNone | HirKind::Conditional => &node.children[1..],
            HirKind::Coalesce => node.children.as_slice(),
            HirKind::Array | HirKind::Tuple => node.children.as_slice(),
            HirKind::Assignment
                if matches!(
                    hir.nodes()[node.children[0].0].kind,
                    HirKind::Index | HirKind::Projection { .. } | HirKind::TupleProjection { .. }
                ) =>
            {
                &node.children[1..]
            }
            HirKind::Call if is_constructor(checked, resolved, id) => &node.children[1..],
            _ => &[],
        };
        taken_definitions.extend(operands.iter().filter_map(|&child| {
            owned_operand_move(hir, resolved, checked, child).map(|(_, def)| def.0)
        }));
    }
    let mut array_source = None;
    let mut unsupported_array_source = None;
    let mut map_types = BTreeMap::new();
    let mut array_elements = BTreeMap::new();
    for &id in checked.fixed_arrays.values() {
        array_elements.insert(id, ty(id)?);
    }
    let mut shared_payloads = BTreeMap::new();
    let mut pointer_pointees = std::collections::BTreeSet::new();
    for (index, &id) in checked.type_table.iter().enumerate() {
        if hir.is_abstract_node(HirId(index)) {
            continue;
        }
        let ty = ty(id)?;
        if let Type::RawPointer { pointee, .. } = ty {
            if !checked
                .types
                .get(pointee)
                .is_some_and(|t| t.numeric() || t == Type::Unit)
            {
                return Err(LoweringError::InvalidAnalysis);
            }
            pointer_pointees.insert(pointee);
        }
        if let Type::Map(k, v) = ty {
            map_types.insert(
                (k, v),
                (
                    checked.types.get(k).ok_or(LoweringError::InvalidAnalysis)?,
                    checked.types.get(v).ok_or(LoweringError::InvalidAnalysis)?,
                ),
            );
        }
        if let Some(payload) = ty.shared_payload() {
            shared_payloads.insert(
                payload,
                checked
                    .types
                    .get(payload)
                    .ok_or(LoweringError::InvalidAnalysis)?,
            );
        }
        if let Some(element) = ty.span_element() {
            array_elements.insert(
                element,
                checked
                    .types
                    .get(element)
                    .ok_or(LoweringError::InvalidAnalysis)?,
            );
        }
        if ty == Type::StringBuilder {
            array_source.get_or_insert(sources[index]);
        }
        if let Type::Array(element) = ty {
            array_source.get_or_insert(sources[index]);
            let element_type = checked
                .types
                .get(element)
                .ok_or(LoweringError::InvalidAnalysis)?;
            if !nova_types::is_copy_value(element_type, &checked.structs)
                && !needs_drop(element_type, checked)
            {
                unsupported_array_source.get_or_insert(sources[index]);
            }
            array_elements.insert(element, element_type);
        }
    }
    for (_, shape) in checked
        .enums
        .iter()
        .filter(|(&id, _)| nova_types::atomic_kind(id).is_some() || id == nova_types::THREAD_HANDLE)
    {
        let [variant] = shape.variants.as_slice() else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let [field] = variant.fields.as_slice() else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let Type::Shared(payload) = field.ty else {
            return Err(LoweringError::InvalidAnalysis);
        };
        if checked.types.get(payload) != Some(Type::UInt64) {
            return Err(LoweringError::InvalidAnalysis);
        }
        shared_payloads.insert(payload, Type::UInt64);
    }
    for &payload in checked.lock_payloads.values() {
        if !checked
            .thread_safety(payload)
            .is_some_and(|safety| safety.sendable)
        {
            return Err(LoweringError::InvalidAnalysis);
        }
        shared_payloads.insert(payload, ty(payload)?);
    }
    let has_handles =
        !shared_payloads.is_empty() || checked.structs.values().any(|shape| shape.class);
    let mut result = Module {
        assertions: Default::default(),
        assertion_sites: Default::default(),
        entry: sources[hir.root().0],
        array_source,
        unsupported_array_source,
        map_types,
        array_elements,
        shared_payloads,
        lock_payloads: checked.lock_payloads.clone(),
        pointer_pointees,
        foreign_calls: checked.foreign_calls.clone(),
        foreign_bodies: BTreeMap::new(),
        foreign_exports: BTreeMap::new(),
        worker_entries: BTreeMap::new(),
        function_signatures: checked
            .function_pointer_signatures
            .iter()
            .map(|signature| {
                let mut parameters = Vec::with_capacity(signature.parameters.len());
                let mut take_parameters = vec![];
                let mut change_parameters = vec![];
                for (index, &(mode, parameter)) in signature.parameters.iter().enumerate() {
                    parameters.push(ty(parameter)?);
                    match mode {
                        PassingMode::Take => take_parameters.push(index),
                        PassingMode::Change => change_parameters.push(index),
                        PassingMode::Read => {}
                    }
                }
                Ok(PointerSignature {
                    parameters,
                    take_parameters,
                    change_parameters,
                    return_type: ty(signature.result)?,
                })
            })
            .collect::<Result<_, LoweringError>>()?,
        function_values: BTreeMap::new(),
        indirect_call_bodies: BTreeMap::new(),
        ownership_bodies: BTreeMap::new(),
        capture_accesses: BTreeMap::new(),
        structs: checked.structs.clone(),
        enums: checked.enums.clone(),
        enums_original: checked.enums.clone(),
        sums: checked.sums.clone(),
        sums_original: checked.sums.clone(),
        sum_origins: checked
            .sum_origins
            .iter()
            .map(|(&id, at)| (id, sources[at.0]))
            .collect(),
        safe_none:BTreeMap::new(),variant_provenance: checked
            .variants
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| v.map(|v| (i, v)))
            .collect(),
        binder_provenance: BTreeMap::new(),
        match_provenance: BTreeMap::new(),
        try_certificates: BTreeMap::new(),
        named_calls: BTreeMap::new(),
        named_constructors: BTreeMap::new(),
        default_sources: BTreeMap::new(),
        named_bodies: BTreeMap::new(),
        loop_bodies: BTreeMap::new(),
        exists_bodies: BTreeMap::new(),
        nested_bodies: BTreeMap::new(),
        nested_sinks: Default::default(),
        try_controls: BTreeMap::new(),
        structs_original: checked.structs.clone(),
        tuple_ids: checked.tuple_ids.clone(),
        fixed_arrays: checked.fixed_arrays.iter().map(|(&id,&element_id)|{
            let element=ty(element_id)?;
            let shape=checked.structs.get(&id).ok_or(LoweringError::InvalidAnalysis)?;
            if !checked.tuple_ids.contains(&id) || !(element.numeric() || matches!(element,Type::Bool|Type::Char)) || shape.fields.iter().any(|f|f.ty!=element) {return Err(LoweringError::InvalidAnalysis);}
            Ok((id,element_id))
        }).collect::<Result<_,_>>()?,
        callee_provenance: vec![],
        projection_provenance: checked
            .projections
            .iter()
            .enumerate()
            .filter_map(|(i, &f)| f.map(|f| (i, f)))
            .collect(),
        constructor_provenance: checked
            .calls
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                d.filter(|d| matches!(resolved.definitions[d.0].kind, DefinitionKind::Struct(_)))
                    .map(|d| (i, StructId(d.0)))
            })
            .collect(),
        mutation_provenance: BTreeMap::new(),
        mutable_definitions: resolved
            .definitions
            .iter()
            .enumerate()
            .filter(|(_, d)| d.mutable)
            .map(|(i, _)| i)
            .collect(),
        method_owners: resolved
            .method_owners
            .iter()
            .filter(|&(definition, owner)| {
                resolved.initializers.get(&owner.0) != Some(&DefId(*definition))
                    && !matches!(resolved.definitions[*definition].kind, DefinitionKind::Function(id) if hir.is_template_node(id))
            })
            .map(|(&d, o)| (d, StructId(o.0)))
            .collect(),
        method_bodies: BTreeMap::new(),
        map_key_methods:BTreeMap::new(),
        destructors: BTreeMap::new(),
        initializer_slots: BTreeMap::new(),
        entry_main: None,
        callees: vec![],
        bodies: vec![],
        sources,
    };
    let mut callees = BTreeMap::new();
    for (index, definition) in resolved.definitions.iter().enumerate() {
        if definition.kind == DefinitionKind::BuiltinArgs
            && !resolved.references.iter().enumerate().any(|(i, r)| {
                !hir.is_abstract_node(HirId(i))
                    && *r == Some(nova_resolve::Resolution::Definition(DefId(index)))
            })
        {
            continue;
        }
        if matches!(definition.kind, DefinitionKind::Function(id) if hir.is_template_node(id)) {
            continue;
        }
        if !matches!(
            definition.kind,
            DefinitionKind::BuiltinPrint
                | DefinitionKind::BuiltinOutput
                | DefinitionKind::BuiltinArgs
                | DefinitionKind::Function(_)
        ) {
            continue;
        }
        let signature = checked.signatures[index]
            .as_ref()
            .ok_or(LoweringError::InvalidAnalysis)?;
        callees.insert(index, CalleeId(result.callees.len()));
        let mut take_parameters = vec![];
        let mut change_parameters = vec![];
        if let DefinitionKind::Function(function) = definition.kind {
            if let Some(symbol) = checked.foreign_exports.get(&function) {
                result
                    .foreign_exports
                    .insert(symbol.clone(), CalleeId(result.callees.len()));
            }
            if hir.is_destructor(function) {
                result.destructors.insert(
                    StructId(resolved.method_owners[&index].0),
                    CalleeId(result.callees.len()),
                );
            }
            for (index, node) in hir.function_parameters(function).iter().enumerate() {
                match hir.nodes()[node.0].kind.passing_mode() {
                    PassingMode::Take => take_parameters.push(index),
                    PassingMode::Change => change_parameters.push(index),
                    PassingMode::Read => {}
                }
            }
        }
        result.callees.push(Callee {
            definition: DefId(index),
            name: definition.name.clone(),
            parameters: signature
                .parameters
                .iter()
                .copied()
                .map(ty)
                .collect::<Result<_, _>>()?,
            take_parameters,
            change_parameters,
            return_type: ty(signature.return_type)?,
            builtin: match definition.kind {
                DefinitionKind::BuiltinPrint => Some(crate::Builtin::Print),
                DefinitionKind::BuiltinOutput if definition.name == "assert" => {
                    Some(crate::Builtin::Assert)
                }
                DefinitionKind::BuiltinOutput => Some(crate::Builtin::Output),
                DefinitionKind::BuiltinArgs => Some(crate::Builtin::Args),
                _ => None,
            },
        });
    }
    for (&key, &(hash, equals)) in &checked.map_key_methods {
        result.map_key_methods.insert(
            key,
            (
                *callees.get(&hash.0).ok_or(LoweringError::InvalidAnalysis)?,
                *callees
                    .get(&equals.0)
                    .ok_or(LoweringError::InvalidAnalysis)?,
            ),
        );
    }
    result.callee_provenance = result.callees.clone();
    for (&site, &definition) in &checked.function_values {
        let Type::FunctionPointer(signature) = ty(checked.type_table[site.0])? else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let callee = *callees
            .get(&definition.0)
            .ok_or(LoweringError::InvalidAnalysis)?;
        result.function_values.insert(site, (callee, signature));
    }
    for (index, node) in hir.nodes().iter().enumerate() {
        if hir.is_abstract_node(HirId(index)) {
            continue;
        }
        if let Some(worker) = hir.worker_entry(HirId(index)) {
            let def = resolved.declaration_ids[worker.0].ok_or(LoweringError::InvalidAnalysis)?;
            let Some(Type::Shared(payload)) =
                checked.types.get(checked.type_table[node.children[1].0])
            else {
                return Err(LoweringError::InvalidAnalysis);
            };
            if !checked
                .thread_safety(payload)
                .is_some_and(|safety| safety.sendable)
            {
                return Err(LoweringError::InvalidAnalysis);
            }
            result
                .worker_entries
                .insert(HirId(index), (callees[&def.0], payload));
        }
        if matches!(node.kind, HirKind::Match { .. }) && !checked.nested_matches.contains(&index) {
            let mut patterns = vec![];
            for &arm in &node.children[1..] {
                let pattern = hir.nodes()[arm.0].children[0];
                let info = checked.patterns[pattern.0].ok_or(LoweringError::InvalidAnalysis)?;
                patterns.push(info);
                if let nova_typecheck::MatchPattern::Variant(v) = info {
                    for (at, &binder) in hir.nodes()[pattern.0].children.iter().enumerate() {
                        if matches!(hir.nodes()[binder.0].kind, HirKind::Binder { .. }) {
                            result.binder_provenance.insert(binder.0, (v, at));
                        }
                    }
                }
            }
            if !checked.exhaustive_matches.contains(&index) {
                return Err(LoweringError::InvalidAnalysis);
            }
            result.match_provenance.insert(
                index,
                (ty(checked.type_table[node.children[0].0])?, patterns),
            );
        }
        if node.kind == HirKind::Tuple
            || (node.kind == HirKind::Array
                && result.fixed_array(ty(checked.type_table[index])?).is_some())
        {
            result.constructor_provenance.insert(
                index,
                ty(checked.type_table[index])?
                    .aggregate()
                    .ok_or(LoweringError::InvalidAnalysis)?,
            );
        }
        if matches!(node.kind, HirKind::SafeField { .. }) {
            let Type::Enum(enumeration) = ty(checked.type_table[index])? else {
                return Err(LoweringError::InvalidAnalysis);
            };
            result.variant_provenance.insert(
                index,
                nova_types::VariantId {
                    enumeration,
                    index: 0,
                },
            );
            result.safe_none.insert(
                index,
                nova_types::VariantId {
                    enumeration,
                    index: 1,
                },
            );
        }
        // Each mapped arm has its own source for payload and constructor validation.
        if node.kind == HirKind::Call {
            let head = node.children[0];
            if matches!(
                checked.primitive_methods.get(&head),
                Some(
                    PrimitiveMethod::SumMap { .. }
                        | PrimitiveMethod::SumFilter(_)
                        | PrimitiveMethod::SumOkOr
                        | PrimitiveMethod::SumToOption { .. }
                )
            ) {
                let recv = hir.nodes()[head.0].children[0];
                let input = ty(checked.type_table[recv.0])?;
                let (Type::Enum(src), Type::Enum(dst)) = (input, ty(checked.type_table[index])?)
                else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                let mut patterns = vec![];
                for (tag, key) in [index, head.0].into_iter().enumerate() {
                    let v = nova_types::VariantId {
                        enumeration: src,
                        index: tag,
                    };
                    patterns.push(nova_typecheck::MatchPattern::Variant(v));
                    if tag < checked.sums[&src].arguments.len() {
                        result.binder_provenance.insert(key, (v, 0));
                    }
                    result.variant_provenance.insert(
                        key,
                        nova_types::VariantId {
                            enumeration: dst,
                            index: match checked.primitive_methods[&head] {
                                PrimitiveMethod::SumToOption { index } => usize::from(tag != index),
                                _ => tag,
                            },
                        },
                    );
                }
                result.match_provenance.insert(index, (input, patterns));
            }
        }
        let default_receiver = if node.kind == HirKind::Call
            && matches!(
                checked.primitive_methods.get(&node.children[0]),
                Some(PrimitiveMethod::SumDefault { .. } | PrimitiveMethod::SumExtract { .. })
            ) {
            Some(hir.nodes()[node.children[0].0].children[0])
        } else {
            None
        };
        if default_receiver.is_some()
            || matches!(
                node.kind,
                HirKind::SafeField { .. } | HirKind::FillNone | HirKind::Coalesce
            )
        {
            let Type::Enum(enumeration) =
                ty(checked.type_table[default_receiver.unwrap_or(node.children[0]).0])?
            else {
                return Err(LoweringError::InvalidAnalysis);
            };
            let some = nova_types::VariantId {
                enumeration,
                index: match checked.primitive_methods.get(&node.children[0]) {
                    Some(PrimitiveMethod::SumExtract { index, .. })
                        if default_receiver.is_some() =>
                    {
                        *index
                    }
                    _ => 0,
                },
            };
            if node.kind == HirKind::FillNone {
                result.variant_provenance.insert(index, some);
            } else {
                result.binder_provenance.insert(index, (some, 0));
            }
        }
        if default_receiver.is_some()
            || matches!(
                node.kind,
                HirKind::SafeField { .. } | HirKind::Coalesce | HirKind::Exists { .. }
            )
        {
            let operand = ty(checked.type_table[default_receiver.unwrap_or(node.children[0]).0])?;
            let Type::Enum(enumeration) = operand else {
                return Err(LoweringError::InvalidAnalysis);
            };
            if default_receiver.is_none()
                && checked.sums.get(&enumeration).map(|k| k.family)
                    != Some(nova_types::SumFamily::Option)
            {
                return Err(LoweringError::InvalidAnalysis);
            }
            result.match_provenance.insert(
                index,
                (
                    operand,
                    (0..2)
                        .map(|index| {
                            nova_typecheck::MatchPattern::Variant(nova_types::VariantId {
                                enumeration,
                                index,
                            })
                        })
                        .collect(),
                ),
            );
        }
        if matches!(
            node.kind,
            HirKind::Step { .. }
                | HirKind::Assignment
                | HirKind::FillNone
                | HirKind::CompoundAssignment(_)
        ) {
            let mut root = node.children[0];
            let mut path = vec![];
            while matches!(
                hir.nodes()[root.0].kind,
                HirKind::Projection { .. } | HirKind::TupleProjection { .. }
            ) {
                path.push(checked.projections[root.0].ok_or(LoweringError::InvalidAnalysis)?);
                root = hir.nodes()[root.0].children[0];
            }
            if !path.is_empty() && hir.nodes()[root.0].kind != HirKind::Index {
                path.reverse();
                let Some(Resolution::Definition(def)) = resolved.references[root.0] else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                result.mutation_provenance.insert(index, (def, path));
            }
        }
    }
    for (index, p) in checked.recursive_patterns.iter().enumerate() {
        let Some(p) = p else {
            continue;
        };
        use nova_typecheck::RecursivePatternKind as Kind;
        let patterns = match p.kind {
            Kind::Bool(_) => Some(vec![
                nova_typecheck::MatchPattern::Bool(false),
                nova_typecheck::MatchPattern::Bool(true),
            ]),
            Kind::Variant(v) => Some(
                (0..checked.enums[&v.enumeration].variants.len())
                    .map(|index| {
                        nova_typecheck::MatchPattern::Variant(nova_types::VariantId {
                            enumeration: v.enumeration,
                            index,
                        })
                    })
                    .collect(),
            ),
            _ => None,
        };
        if let Some(patterns) = patterns {
            result.match_provenance.insert(index, (p.ty, patterns));
        }
        for (at, child) in p.children.iter().enumerate() {
            match p.kind {
                Kind::Variant(v) => {
                    result
                        .binder_provenance
                        .insert(child.0, (v, p.field_indices[at]));
                }
                Kind::Struct(structure) | Kind::Tuple(structure) => {
                    result.projection_provenance.insert(
                        child.0,
                        nova_types::FieldId {
                            structure,
                            index: p.field_indices[at],
                        },
                    );
                }
                _ => {}
            }
        }
    }
    for callee in &result.callees {
        let DefinitionKind::Function(id) = resolved.definitions[callee.definition.0].kind else {
            continue;
        };
        if callee.name == "main"
            && hir.method_owner(id).is_none()
            && result.sources[id.0].span.file() == result.entry.span.file()
        {
            result.entry_main = Some((callee.clone(), result.sources[id.0]));
        }
    }
    // HIR IDs are module-wide and function trees are disjoint. Allocate the
    // expression result table once, rather than once per function.
    let mut values = vec![None; hir.nodes().len()];
    for id in hir.semantic_items() {
        if hir.is_abstract_node(id) {
            continue;
        }
        if matches!(
            hir.nodes()[id.0].kind,
            HirKind::Binding { constant: true, .. }
                | HirKind::DestructuringBinding { constant: true, .. }
                | HirKind::Import { .. }
                | HirKind::Foreign { .. }
                | HirKind::Struct { .. }
                | HirKind::Enum { .. }
                | HirKind::TypeAlias { .. }
        ) {
            continue;
        }
        let HirKind::Function { .. } = hir.nodes()[id.0].kind else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let definition = resolved.declaration_ids[id.0].ok_or(LoweringError::InvalidAnalysis)?;
        let callee = *callees
            .get(&definition.0)
            .ok_or(LoweringError::InvalidAnalysis)?;
        if hir.is_assertion(hir.nodes()[id.0].span, &result.callees[callee.0].name) {
            result.assertions.insert(callee.0);
        }
        let body = Body {
            callee,
            source: result.sources[id.0],
            parameters: vec![],
            locals: vec![],
            blocks: vec![],
            entry: BlockId(0),
        };
        let mut builder = Builder {
            hir,
            resolved,
            checked,
            taken_definitions: &taken_definitions,
            sources: &result.sources,
            callees: &callees,
            body,
            declarations: BTreeMap::new(),
            accesses: captures::Accesses::default(),
            initializer: None,
            initializer_returns: vec![],
            values: &mut values,
            current: None,
            loops: vec![],
            scoped_owners: vec![],
            deferred: BTreeMap::new(),
            defer_site: None,
            has_handles,
            match_falls: Default::default(),
            tries: vec![],
            named_snapshots: BTreeMap::new(),
            named_calls: vec![],
            named_constructors: vec![],
            has_range_loop: false,
            has_exists: false,
            has_nested_match: false,
            nested_sinks: vec![],
        };
        builder.current = Some(builder.block());
        for &parameter in hir.function_parameters(id) {
            let definition =
                resolved.declaration_ids[parameter.0].ok_or(LoweringError::InvalidAnalysis)?;
            let local = builder.local(parameter, Some(definition))?;
            if hir.nodes()[parameter.0].kind.passing_mode() == PassingMode::Change
                && needs_drop(builder.body.locals[local.0].ty, checked)
            {
                builder.scoped_owners.pop();
            }
            builder.declarations.insert(definition.0, local);
            builder.body.parameters.push(local);
        }
        if hir.is_initializer(id) {
            let owner = StructId(resolved.method_owners[&definition.0].0);
            let fields = checked.structs[&owner]
                .fields
                .iter()
                .zip(&checked.field_sources[&owner]);
            let slots = fields
                .map(|(field, &source)| builder.temporary(field.ty, source))
                .collect();
            builder.initializer = Some(Initializer {
                owner,
                slots,
                return_type: result.callees[callee.0].return_type,
            });
        }
        let body_id = *hir.nodes()[id.0]
            .children
            .last()
            .ok_or(LoweringError::InvalidAnalysis)?;
        let signature = &result.callees[callee.0];
        if let Some(value) = hir
            .is_debug_source(hir.nodes()[id.0].span)
            .then(|| debug_query(signature, checked))
            .transpose()?
            .flatten()
        {
            builder.end(TerminatorKind::Return(Operand::Constant(value)), body_id)?;
        } else {
            builder.walk(body_id)?;
        }
        if builder.current.is_some() {
            if builder.initializer.is_some() {
                builder.finish_initializer(body_id)?;
            } else if result.callees[callee.0].return_type != Type::Unit {
                return Err(LoweringError::InvalidAnalysis);
            } else {
                builder.end(
                    TerminatorKind::Return(Operand::Constant(Constant::Unit)),
                    id,
                )?;
            }
        }
        if !builder.tries.is_empty() {
            result.try_controls.insert(
                callee.0,
                TryControlCertificate {
                    source: builder.body.source,
                    entry: builder.body.entry,
                    terminators: builder
                        .body
                        .blocks
                        .iter()
                        .map(|b| b.terminator.clone())
                        .collect(),
                },
            );
            result.try_certificates.extend(
                builder
                    .tries
                    .into_iter()
                    .map(|c| ((c.callee.0, c.source.hir.0), c)),
            );
        }
        if builder.has_range_loop {
            result.loop_bodies.insert(callee.0, builder.body.clone());
        }
        if builder.accesses.has_loans() {
            result.capture_accesses.insert(callee.0, builder.accesses);
        }
        if builder.initializer.is_some()
            || result.capture_accesses.contains_key(&callee.0)
            || !result.callees[callee.0].change_parameters.is_empty()
            || builder
                .body
                .locals
                .iter()
                .any(|local| needs_drop(local.ty, checked) || local.ty.span_element().is_some())
            || builder.body.blocks.iter().any(|block| {
                block.statements.iter().any(|statement| {
                    matches!(
                        statement.kind,
                        StatementKind::Assign(_, Rvalue::Take(_) | Rvalue::BorrowChange(..))
                    )
                })
            })
        {
            result
                .ownership_bodies
                .insert(callee.0, builder.body.clone());
        }
        if let Some(Initializer { owner, slots, .. }) = builder.initializer {
            for (site, variant) in builder.initializer_returns {
                result.constructor_provenance.insert(site.0, owner);
                if let Some(variant) = variant {
                    result.variant_provenance.insert(site.0, variant);
                }
            }
            result.initializer_slots.insert(callee.0, (owner, slots));
        }
        if builder.has_nested_match {
            result.nested_bodies.insert(callee.0, builder.body.clone());
            result
                .nested_sinks
                .extend(builder.nested_sinks.iter().map(|b| (callee.0, b.0)));
        }
        if builder.has_exists {
            result.exists_bodies.insert(callee.0, builder.body.clone());
        }
        if builder.body.blocks.iter().any(|block| {
            matches!(
                &block.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Call {
                        callee: CallTarget::Indirect { .. },
                        ..
                    },
                    ..
                })
            )
        }) {
            result
                .indirect_call_bodies
                .insert(callee.0, builder.body.clone());
        }
        if !builder.named_calls.is_empty() || !builder.named_constructors.is_empty() {
            result.named_bodies.insert(callee.0, builder.body.clone());
            for certificate in &builder.named_calls {
                for (_, _, _, snapshot) in &certificate.defaults {
                    result
                        .default_sources
                        .insert((callee.0, snapshot.source.hir.0), snapshot.source);
                }
            }
            result.named_calls.extend(
                builder
                    .named_calls
                    .into_iter()
                    .map(|c| ((callee.0, c.source.hir.0), c)),
            );
            result.named_constructors.extend(
                builder
                    .named_constructors
                    .into_iter()
                    .map(|c| ((callee.0, c.source.hir.0), c)),
            );
        }
        if result
            .method_owners
            .contains_key(&result.callees[callee.0].definition.0)
        {
            result.method_bodies.insert(callee.0, builder.body.clone());
        }
        if !result.foreign_calls.is_empty()
            && builder
                .body
                .blocks
                .iter()
                .flat_map(|b| &b.statements)
                .any(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::ForeignCall(..))))
        {
            result.foreign_bodies.insert(callee.0, builder.body.clone());
        }
        result.bodies.push(builder.body);
    }
    if !result.assertions.is_empty() {
        for term in result
            .bodies
            .iter()
            .flat_map(|b| &b.blocks)
            .filter_map(|b| b.terminator.as_ref())
        {
            if let TerminatorKind::Call {
                callee: CallTarget::Direct(id),
                ..
            } = &term.kind
            {
                if result.is_assertion(*id) {
                    if let Some(site) = hir.call_location(term.source.span) {
                        result
                            .assertion_sites
                            .insert(term.source.hir.0, site.to_owned());
                    }
                }
            }
        }
    }
    let errors = validate(&result);
    if !errors.is_empty() {
        return Err(LoweringError::InvalidMir(errors));
    }
    let effects = effects::check(hir, &result);
    if !effects.is_empty() {
        return Err(LoweringError::Impure(effects));
    }
    let rejected = effects::check_no_panic(hir, &result);
    if !rejected.is_empty() {
        return Err(LoweringError::UnprovenNoPanic(rejected));
    }
    Ok(VerifiedModule(result))
}

struct PatternComponents {
    values: BTreeMap<usize, Place>,
    payloads: BTreeMap<LocalId, (Place, nova_types::VariantId, usize)>,
}

struct PatternMove {
    binder: HirId,
    destination: Place,
    value: Rvalue,
}

enum Work {
    RangeStart(HirId),
    RangeEnd {
        id: HirId,
        counter: Place,
    },
    RangeDone {
        id: HirId,
        counter: Place,
        end: Place,
        header: BlockId,
        advance: BlockId,
        exit: BlockId,
    },
    Statement(HirId),
    EndCallTemps {
        all_owners: bool,
        id: HirId,
        base: usize,
        keep_result: bool,
    },
    ScopeExit {
        id: HirId,
        owner_base: usize,
    },
    Expression(HirId),
    Convert(HirId),
    FinishExpression(HirId),
    FinishConcat(HirId, Vec<HirId>),
    BorrowElementOwner {
        receiver: HirId,
        call: HirId,
        mutable: bool,
    },
    MoveOwner {
        element: HirId,
        source: HirId,
        definition: DefId,
    },
    SnapshotArgument {
        call: HirId,
        argument: HirId,
        mode: PassingMode,
    },
    BorrowChange {
        argument: HirId,
        target: HirId,
    },
    Try(HirId),
    Exists(HirId),
    Binding(HirId),
    Destructuring(HirId),
    Assignment(HirId),
    Return(HirId),
    While {
        id: HirId,
        condition: BlockId,
        body: BlockId,
        exit: BlockId,
    },
    AfterLoop {
        id: HirId,
        condition: BlockId,
        exit: BlockId,
    },
    Match {
        id: HirId,
        owner_base: usize,
    },
    GuardBranch {
        arm: HirId,
        join: BlockId,
        failure: BlockId,
        owner_base: usize,
        moves: Vec<PatternMove>,
    },
    ArmEntry {
        failure: Option<BlockId>,
        arm: HirId,
        block: BlockId,
        snapshot: Place,
        join: BlockId,
        components: Option<PatternComponents>,
    },
    ArmDone {
        arm: HirId,
        join: BlockId,
        owner_base: usize,
    },
    MatchDone {
        id: HirId,
        join: BlockId,
        owner_base: usize,
    },
    If(HirId),
    AfterThen {
        id: HirId,
        otherwise: BlockId,
        join: BlockId,
    },
    AfterElse {
        id: HirId,
        join: BlockId,
        then_falls: bool,
    },
    SafeField(HirId),
    DefaultValue(HirId),
    EndDefault {
        join: BlockId,
        base: usize,
        id: HirId,
    },
    Conditional(HirId),
    EndChoice {
        id: HirId,
        destination: Place,
        join: BlockId,
        other: Option<BlockId>,
        base: usize,
    },
    Logical(HirId),
    AfterRhs {
        id: HirId,
        destination: Place,
        join: BlockId,
    },
}
struct Initializer {
    owner: StructId,
    slots: Vec<Place>,
    return_type: Type,
}

struct Builder<'a> {
    hir: &'a HirModule,
    resolved: &'a Resolved,
    checked: &'a Checked,
    taken_definitions: &'a std::collections::BTreeSet<usize>,
    sources: &'a [SourceInfo],
    callees: &'a BTreeMap<usize, CalleeId>,
    body: Body,
    declarations: BTreeMap<usize, LocalId>,
    accesses: captures::Accesses,
    initializer: Option<Initializer>,
    initializer_returns: Vec<(HirId, Option<nova_types::VariantId>)>,
    values: &'a mut [Option<Operand>],
    current: Option<BlockId>,
    /// Active lexical loops: continue target, break target, and array scope boundary.
    loops: Vec<(BlockId, BlockId, usize)>,
    scoped_owners: Vec<Place>,
    deferred: BTreeMap<LocalId, (HirId, CallTarget, Vec<Operand>)>,
    defer_site: Option<HirId>,
    has_handles: bool,
    match_falls: std::collections::BTreeSet<usize>,
    tries: Vec<TryCertificate>,
    named_snapshots: BTreeMap<usize, Vec<(BlockId, usize, Statement)>>,
    named_calls: Vec<NamedCallCertificate>,
    named_constructors: Vec<NamedConstructorCertificate>,
    has_range_loop: bool,
    has_exists: bool,
    has_nested_match: bool,
    nested_sinks: Vec<BlockId>,
}
impl Builder<'_> {
    fn is_discard_pattern(&self, mut id: HirId) -> bool {
        loop {
            let node = &self.hir.nodes()[id.0];
            match node.kind {
                HirKind::PatternGroup | HirKind::PatternField { .. } => id = node.children[0],
                HirKind::Wildcard => return true,
                _ => return false,
            }
        }
    }

    fn pattern_test(
        &mut self,
        root: HirId,
        snapshot: Place,
        failure: BlockId,
        discard_wildcards: bool,
    ) -> Result<PatternComponents, LoweringError> {
        enum Step {
            Test(HirId, Place),
            Project(HirId, Rvalue),
        }
        use nova_typecheck::RecursivePatternKind as Kind;
        let mut work = vec![Step::Test(root, snapshot)];
        let mut components = PatternComponents {
            values: BTreeMap::new(),
            payloads: BTreeMap::new(),
        };
        while let Some(step) = work.pop() {
            let (id, value) = match step {
                Step::Project(id, rvalue) => {
                    let value = Place(self.local(id, None)?);
                    if let Rvalue::EnumPayload(Operand::Place(parent), variant, index) = &rvalue {
                        components
                            .payloads
                            .insert(value.0, (*parent, *variant, *index));
                    }
                    self.assign(value, rvalue, id)?;
                    (id, value)
                }
                Step::Test(id, value) => (id, value),
            };
            components.values.insert(id.0, value);
            let p = self.checked.recursive_patterns[id.0]
                .as_ref()
                .ok_or(LoweringError::InvalidAnalysis)?;
            match p.kind {
                Kind::Integer(_) | Kind::IntegerRange(..) => {
                    let (first, second) = match p.kind {
                        Kind::Integer(wanted) => ((Symbol::EqualEqual, wanted), None),
                        Kind::IntegerRange(low, high) => {
                            ((Symbol::GreaterEqual, low), Some((Symbol::LessEqual, high)))
                        }
                        _ => unreachable!("integer pattern"),
                    };
                    for (op, wanted) in std::iter::once(first).chain(second) {
                        let condition = self.temporary(Type::Bool, id);
                        self.assign(
                            condition,
                            Rvalue::Binary(
                                op,
                                Operand::Place(value),
                                Operand::Constant(Constant::from_integer(wanted)),
                            ),
                            id,
                        )?;
                        let success = self.block();
                        self.end(
                            TerminatorKind::Branch {
                                condition: Operand::Place(condition),
                                then_block: success,
                                else_block: failure,
                            },
                            id,
                        )?;
                        self.current = Some(success);
                    }
                }
                Kind::Char(wanted) => {
                    let condition = self.temporary(Type::Bool, id);
                    self.assign(
                        condition,
                        Rvalue::Binary(
                            Symbol::EqualEqual,
                            Operand::Place(value),
                            Operand::Constant(Constant::Char(wanted)),
                        ),
                        id,
                    )?;
                    let success = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: Operand::Place(condition),
                            then_block: success,
                            else_block: failure,
                        },
                        id,
                    )?;
                    self.current = Some(success);
                }
                Kind::Float(wanted) => {
                    let condition = self.temporary(Type::Bool, id);
                    self.assign(
                        condition,
                        Rvalue::Binary(
                            Symbol::EqualEqual,
                            Operand::Place(value),
                            Operand::Constant(Constant::Float(wanted)),
                        ),
                        id,
                    )?;
                    let success = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: Operand::Place(condition),
                            then_block: success,
                            else_block: failure,
                        },
                        id,
                    )?;
                    self.current = Some(success);
                }
                Kind::Bool(wanted) => {
                    let success = self.block();
                    self.end(
                        TerminatorKind::Match {
                            scrutinee: Operand::Place(value),
                            arms: (0..2)
                                .map(|index| {
                                    (
                                        nova_typecheck::MatchPattern::Bool(index == 1),
                                        if (index == 1) == wanted {
                                            success
                                        } else {
                                            failure
                                        },
                                    )
                                })
                                .collect(),
                        },
                        id,
                    )?;
                    self.current = Some(success);
                }
                Kind::Variant(variant) => {
                    let success = self.block();
                    self.end(
                        TerminatorKind::Match {
                            scrutinee: Operand::Place(value),
                            arms: (0..self.checked.enums[&variant.enumeration].variants.len())
                                .map(|index| {
                                    (
                                        nova_typecheck::MatchPattern::Variant(
                                            nova_types::VariantId {
                                                enumeration: variant.enumeration,
                                                index,
                                            },
                                        ),
                                        if index == variant.index {
                                            success
                                        } else {
                                            failure
                                        },
                                    )
                                })
                                .collect(),
                        },
                        id,
                    )?;
                    self.current = Some(success);
                }
                _ => {}
            }
            for (index, &child) in p.children.iter().enumerate().rev() {
                if discard_wildcards && self.is_discard_pattern(child) {
                    continue;
                }
                if matches!(p.kind, Kind::NamedField | Kind::Group) {
                    work.push(Step::Test(child, value));
                    continue;
                }
                let projection = match p.kind {
                    Kind::Struct(structure) | Kind::Tuple(structure) => Rvalue::Project(
                        Operand::Place(value),
                        nova_types::FieldId {
                            structure,
                            index: p.field_indices[index],
                        },
                    ),
                    Kind::Variant(v) => {
                        Rvalue::EnumPayload(Operand::Place(value), v, p.field_indices[index])
                    }
                    _ => return Err(LoweringError::InvalidAnalysis),
                };
                work.push(Step::Project(child, projection));
            }
        }
        Ok(components)
    }

    fn bind_pattern_components(
        &mut self,
        components: PatternComponents,
        snapshot: Place,
        guarded: bool,
    ) -> Result<Vec<PatternMove>, LoweringError> {
        let mut moves = vec![];
        for (pattern, component) in components.values {
            let Some(def) = self.resolved.declaration_ids[pattern] else {
                continue;
            };
            let binder = HirId(pattern);
            let local = self.local(binder, Some(def))?;
            let destination = Place(local);
            self.declarations.insert(def.0, local);
            if self.checked.requires_move(self.body.locals[local.0].ty)
                && !self.hir.borrows_closure_payload(binder)
            {
                let mut path = vec![];
                let mut place = component;
                while place != snapshot {
                    let &(parent, variant, index) = components
                        .payloads
                        .get(&place.0)
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    path.push((variant, index));
                    place = parent;
                }
                path.reverse();
                let value = if path.is_empty() {
                    Rvalue::Take(snapshot)
                } else {
                    Rvalue::TakePayload(snapshot, path)
                };
                if guarded {
                    self.assign(destination, Rvalue::Use(Operand::Place(component)), binder)?;
                    moves.push(PatternMove {
                        binder,
                        destination,
                        value,
                    });
                } else {
                    self.assign(destination, value, binder)?;
                }
            } else {
                self.assign(destination, Rvalue::Use(Operand::Place(component)), binder)?;
            }
        }
        Ok(moves)
    }
    fn block(&mut self) -> BlockId {
        let id = BlockId(self.body.blocks.len());
        self.body.blocks.push(BasicBlockData {
            statements: vec![],
            terminator: None,
        });
        id
    }
    fn local(&mut self, id: HirId, definition: Option<DefId>) -> Result<LocalId, LoweringError> {
        // A binding statement has Unit type; its declared local has the
        // initializer/annotation type in the definition table.
        let type_id = match definition {
            Some(def) => self.checked.definition_types[def.0],
            None => self.checked.type_table[id.0],
        };
        let ty = self
            .checked
            .types
            .get(type_id)
            .ok_or(LoweringError::InvalidAnalysis)?;
        let local = self.temporary(ty, id).0;
        self.body.locals[local.0].definition = definition;
        Ok(local)
    }
    fn temporary(&mut self, ty: Type, id: HirId) -> Place {
        let local = LocalId(self.body.locals.len());
        self.body.locals.push(Local {
            ty,
            definition: None,
            source: self.sources[id.0],
        });
        let place = Place(local);
        if needs_drop(ty, self.checked) {
            self.scoped_owners.push(place);
        }
        place
    }
    fn drop_owners_since(&mut self, base: usize, id: HirId) -> Result<(), LoweringError> {
        for index in (base..self.scoped_owners.len()).rev() {
            let place = self.scoped_owners[index];
            if let Some((call, callee, arguments)) = self.deferred.get(&place.0).cloned() {
                let target = self.block();
                self.end(
                    TerminatorKind::Call {
                        callee,
                        arguments,
                        destination: place,
                        target,
                    },
                    call,
                )?;
                self.current = Some(target);
            } else {
                self.drop_owner(place, id)?;
            }
        }
        Ok(())
    }
    fn drop_owner(&mut self, place: Place, id: HirId) -> Result<(), LoweringError> {
        let drop = match self.body.locals[place.0 .0].ty {
            Type::Array(_) => Rvalue::DropArray(place),
            Type::String => Rvalue::DropString(place),
            Type::StringBuilder | Type::Shared(_) | Type::Weak(_) | Type::File | Type::Map(..) => {
                Rvalue::DropHandle(place)
            }
            Type::Enum(id) => match self.checked.sums.get(&id).map(|sum| sum.family) {
                Some(nova_types::SumFamily::Option) => Rvalue::DropOption(place),
                Some(nova_types::SumFamily::Result) => Rvalue::DropResult(place),
                None => Rvalue::DropEnum(place),
            },
            Type::Struct(_) | Type::Tuple(_) => Rvalue::DropProduct(place),
            _ => return Err(LoweringError::InvalidAnalysis),
        };
        self.assign(place, drop, id)
    }
    fn end(&mut self, mut kind: TerminatorKind, id: HirId) -> Result<(), LoweringError> {
        if let TerminatorKind::Return(value) = &mut kind {
            if let Operand::Place(source) = *value {
                let ty = self.body.locals[source.0 .0].ty;
                if needs_drop(ty, self.checked) {
                    // The return slot transfers its reference to the caller.
                    let returned = self.temporary(ty, id);
                    self.scoped_owners.pop();
                    self.assign(returned, Rvalue::Take(source), id)?;
                    *value = Operand::Place(returned);
                }
            }
            self.drop_owners_since(0, id)?;
        }
        let block = self.current.take().ok_or(LoweringError::InvalidAnalysis)?;
        self.body.blocks[block.0].terminator = Some(Terminator {
            kind,
            source: self.sources[id.0],
        });
        Ok(())
    }
    fn access(&mut self, block: BlockId, place: Place, id: HirId, write: bool) {
        if !self.hir.has_capture_loans() {
            return;
        }
        if let Some(def) = self.body.locals[place.0 .0].definition {
            if self.resolved.definitions[def.0].mutable {
                self.accesses.record(
                    block,
                    self.body.blocks[block.0].statements.len(),
                    place.0,
                    self.sources[id.0],
                    write,
                    self.hir.capture_loans(id),
                );
            }
        }
    }
    fn assign(&mut self, place: Place, value: Rvalue, id: HirId) -> Result<(), LoweringError> {
        let block = self.current.ok_or(LoweringError::InvalidAnalysis)?;
        if self.hir.has_capture_loans() {
            self.access(block, place, id, true);
            // These operations address the source place without evaluating a Name.
            match &value {
                Rvalue::Take(root)
                | Rvalue::BorrowChange(root, _)
                | Rvalue::StringEdit(root, ..)
                | Rvalue::ArrayInsertRange(_, root, _)
                | Rvalue::ArrayCopyTo(_, root)
                | Rvalue::ArraySwap(root, ..)
                | Rvalue::ArrayRetain(root, _)
                | Rvalue::ArrayResize(root, ..)
                | Rvalue::ArrayInsert(root, ..)
                | Rvalue::CollectionSearch(
                    Operand::Place(root),
                    _,
                    crate::SearchMode::RemoveFirst,
                    _,
                )
                | Rvalue::ArrayRemoveRange(root, ..)
                | Rvalue::ArraySet(root, ..)
                | Rvalue::MapUpdate(root, ..)
                | Rvalue::ArrayRemove(root, ..)
                | Rvalue::ArrayPop(root, _)
                | Rvalue::BorrowArrayMut(root) => self.access(block, *root, id, true),
                Rvalue::BorrowArray(root) | Rvalue::BorrowString(root, _) => {
                    self.access(block, *root, id, false)
                }
                Rvalue::BorrowGuard(root, _, mutable) => self.access(block, *root, id, *mutable),
                _ => {}
            }
        }
        self.body.blocks[block.0].statements.push(Statement {
            kind: StatementKind::Assign(place, value),
            source: self.sources[id.0],
        });
        Ok(())
    }
    fn value(&self, id: HirId) -> Result<Operand, LoweringError> {
        self.values[id.0]
            .clone()
            .ok_or(LoweringError::InvalidAnalysis)
    }
    fn initializer_slot(&self, id: HirId) -> Option<Place> {
        let initializer = self.initializer.as_ref()?;
        let field = self.checked.initializer_fields.get(&id.0)?;
        if initializer.owner != field.structure {
            return None;
        }
        initializer.slots.get(field.index).copied()
    }
    fn finish_initializer(&mut self, id: HirId) -> Result<(), LoweringError> {
        let initializer = self
            .initializer
            .as_ref()
            .ok_or(LoweringError::InvalidAnalysis)?;
        let owner = initializer.owner;
        let return_type = initializer.return_type;
        let operands = initializer
            .slots
            .iter()
            .copied()
            .map(Operand::Place)
            .collect();
        let aggregate = self.temporary(Type::Struct(owner), id);
        self.assign(aggregate, Rvalue::Aggregate(owner, operands), id)?;
        let (returned, variant) = if let Type::Enum(enumeration) = return_type {
            let variant = nova_types::VariantId {
                enumeration,
                index: 0,
            };
            let result = self.temporary(return_type, id);
            self.assign(
                result,
                Rvalue::Enum(variant, vec![Operand::Place(aggregate)]),
                id,
            )?;
            (result, Some(variant))
        } else {
            (aggregate, None)
        };
        self.initializer_returns.push((id, variant));
        self.end(TerminatorKind::Return(Operand::Place(returned)), id)
    }
    fn place_path(&self, mut root: HirId) -> Result<(Place, Vec<PlaceProjection>), LoweringError> {
        let mut path = vec![];
        loop {
            root = self.hir.ungroup(root);
            if let Some(slot) = self.initializer_slot(root) {
                path.reverse();
                return Ok((slot, path));
            }
            let node = &self.hir.nodes()[root.0];
            let source = self.sources[root.0];
            path.push(match node.kind {
                HirKind::Index => PlaceProjection::Index(self.value(node.children[1])?, source),
                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {
                    let field =
                        self.checked.projections[root.0].ok_or(LoweringError::InvalidAnalysis)?;
                    PlaceProjection::Field(field, source)
                }
                _ => break,
            });
            root = node.children[0];
        }
        path.reverse();
        let Some(Resolution::Definition(def)) = self.resolved.references[root.0] else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let local = *self
            .declarations
            .get(&def.0)
            .ok_or(LoweringError::InvalidAnalysis)?;
        Ok((Place(local), path))
    }

    fn schedule_place_indices(&self, mut target: HirId, work: &mut Vec<Work>) {
        loop {
            target = self.hir.ungroup(target);
            let node = &self.hir.nodes()[target.0];
            match node.kind {
                HirKind::Index => work.push(Work::Expression(node.children[1])),
                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {}
                _ => break,
            }
            target = node.children[0];
        }
    }

    fn argument_expression(&self, argument: HirId) -> HirId {
        let node = &self.hir.nodes()[argument.0];
        self.hir
            .ungroup(if matches!(node.kind, HirKind::NamedArgument { .. }) {
                node.children[0]
            } else {
                argument
            })
    }
    fn owner_expression(&self, element: HirId) -> Work {
        match owned_operand_move(self.hir, self.resolved, self.checked, element) {
            Some((source, definition)) => Work::MoveOwner {
                element,
                source,
                definition,
            },
            None => Work::Expression(element),
        }
    }

    fn storage_value(&self, value: Operand) -> Rvalue {
        match value {
            Operand::Place(place)
                if self.checked.requires_move(self.body.locals[place.0 .0].ty) =>
            {
                Rvalue::Take(place)
            }
            _ => Rvalue::Use(value),
        }
    }
    fn lower_sum_transform(
        &mut self,
        id: HirId,
        receiver: Operand,
        method: PrimitiveMethod,
    ) -> Result<(), LoweringError> {
        self.has_nested_match = true;
        let node = &self.hir.nodes()[id.0];
        let head = node.children[0];
        let recv = self.hir.nodes()[head.0].children[0];
        let Some(Type::Enum(src)) = self.checked.types.get(self.checked.type_table[recv.0]) else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let destination = Place(self.local(id, None)?);
        let Type::Enum(dst) = self.body.locals[destination.0 .0].ty else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let callback = match method {
            PrimitiveMethod::SumMap { index, flatten } => Some((index, flatten)),
            PrimitiveMethod::SumFilter(_) => Some((0, false)),
            _ => None,
        };
        let blocks = [self.block(), self.block()];
        let join = self.block();
        let variant = |index| nova_types::VariantId {
            enumeration: src,
            index,
        };
        let arms = blocks
            .into_iter()
            .enumerate()
            .map(|(i, b)| (nova_typecheck::MatchPattern::Variant(variant(i)), b))
            .collect();
        self.end(
            TerminatorKind::Match {
                scrutinee: receiver.clone(),
                arms,
            },
            id,
        )?;
        for (index, block) in blocks.into_iter().enumerate() {
            self.current = Some(block);
            let site = if index == 0 { id } else { head };
            let base = self.scoped_owners.len();
            let mut fields = vec![];
            let output_index = match method {
                PrimitiveMethod::SumToOption { index: selected } => usize::from(index != selected),
                _ => index,
            };
            // Discarded Result payloads remain in the receiver for call cleanup.
            if method == PrimitiveMethod::SumOkOr && index == 1 {
                fields.push(self.value(node.children[1])?);
            } else if let Some(&payload) = self.checked.sums[&src]
                .arguments
                .get(index)
                .filter(|_| output_index < self.checked.sums[&dst].arguments.len())
            {
                let value = self.temporary(payload, site);
                let extract = if self.checked.requires_move(payload) {
                    let Operand::Place(owner) = receiver else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    Rvalue::TakePayload(owner, vec![(variant(index), 0)])
                } else {
                    Rvalue::EnumPayload(receiver.clone(), variant(index), 0)
                };
                self.assign(value, extract, site)?;
                fields.push(Operand::Place(value));
            }
            // The None arm of Option.orElse has no payload. A chain callback
            // writes the entire sum, while map only replaces a single field.
            let mut constructed = false;
            if let Some((_, flatten)) = callback.filter(|(selected, _)| *selected == index) {
                let Operand::Place(pointer) = self.value(node.children[1])? else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                let Type::FunctionPointer(signature) = self.body.locals[pointer.0 .0].ty else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                let filter = matches!(method, PrimitiveMethod::SumFilter(_));
                let mapped = if filter {
                    self.temporary(Type::Bool, id)
                } else if flatten {
                    destination
                } else {
                    self.temporary(self.checked.sums[&dst].arguments[index], id)
                };
                let target = self.block();
                self.end(
                    TerminatorKind::Call {
                        callee: CallTarget::Indirect { pointer, signature },
                        arguments: if filter {
                            fields.clone()
                        } else {
                            std::mem::take(&mut fields)
                        },
                        destination: mapped,
                        target,
                    },
                    id,
                )?;
                self.current = Some(target);
                constructed = flatten;
                if filter {
                    let keep = self.block();
                    let discard = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: Operand::Place(mapped),
                            then_block: keep,
                            else_block: discard,
                        },
                        id,
                    )?;
                    self.current = Some(discard);
                    self.assign(
                        destination,
                        Rvalue::Enum(
                            nova_types::VariantId {
                                enumeration: dst,
                                index: 1,
                            },
                            vec![],
                        ),
                        head,
                    )?;
                    self.drop_owners_since(base, id)?;
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(keep);
                } else if !flatten {
                    fields.push(Operand::Place(mapped));
                }
            }
            if !constructed {
                self.assign(
                    destination,
                    Rvalue::Enum(
                        nova_types::VariantId {
                            enumeration: dst,
                            index: output_index,
                        },
                        fields,
                    ),
                    site,
                )?;
            }
            self.drop_owners_since(base, id)?;
            self.scoped_owners.truncate(base);
            self.end(TerminatorKind::Goto(join), id)?;
        }
        self.current = Some(join);
        self.values[id.0] = Some(Operand::Place(destination));
        Ok(())
    }
    // The argument expression is evaluated before the match. Only the
    // invocation of a lazy fallback belongs in the missing/error arm.
    fn lower_sum_extraction(
        &mut self,
        id: HirId,
        receiver: Operand,
        method: PrimitiveMethod,
    ) -> Result<(), LoweringError> {
        let selected = match method {
            PrimitiveMethod::SumExtract { index, .. } => index,
            _ => 0,
        };
        let node = &self.hir.nodes()[id.0];
        let head = node.children[0];
        self.has_nested_match = true;
        let recv = self.hir.nodes()[head.0].children[0];
        let Type::Enum(enumeration) = self
            .checked
            .types
            .get(self.checked.type_table[recv.0])
            .ok_or(LoweringError::InvalidAnalysis)?
        else {
            return Err(LoweringError::InvalidAnalysis);
        };
        let destination = Place(self.local(id, None)?);
        let present = self.block();
        let fallback = self.block();
        let join = self.block();
        let mut targets = [present, fallback];
        targets.swap(0, selected);
        let arms = targets
            .into_iter()
            .enumerate()
            .map(|(index, block)| {
                (
                    nova_typecheck::MatchPattern::Variant(nova_types::VariantId {
                        enumeration,
                        index,
                    }),
                    block,
                )
            })
            .collect();
        self.end(
            TerminatorKind::Match {
                scrutinee: receiver.clone(),
                arms,
            },
            id,
        )?;
        self.current = Some(present);
        let variant = nova_types::VariantId {
            enumeration,
            index: selected,
        };
        let value = if self
            .checked
            .requires_move(self.body.locals[destination.0 .0].ty)
        {
            let Operand::Place(place) = receiver else {
                return Err(LoweringError::InvalidAnalysis);
            };
            Rvalue::TakePayload(place, vec![(variant, 0)])
        } else {
            Rvalue::EnumPayload(receiver, variant, 0)
        };
        self.assign(destination, value, id)?;
        self.end(TerminatorKind::Goto(join), id)?;
        self.current = Some(fallback);
        if let PrimitiveMethod::SumExtract { expect, .. } = method {
            let message = if expect {
                Some(self.value(node.children[1])?)
            } else {
                None
            };
            self.end(
                TerminatorKind::SumPanic {
                    expected: variant,
                    message,
                },
                id,
            )?;
        } else {
            let default = self.value(node.children[1])?;
            if matches!(method, PrimitiveMethod::SumDefault { lazy: true, .. }) {
                let Operand::Place(pointer) = default else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                let Type::FunctionPointer(signature) = self.body.locals[pointer.0 .0].ty else {
                    return Err(LoweringError::InvalidAnalysis);
                };
                self.end(
                    TerminatorKind::Call {
                        callee: CallTarget::Indirect { pointer, signature },
                        arguments: vec![],
                        destination,
                        target: join,
                    },
                    id,
                )?;
            } else {
                self.assign(destination, self.storage_value(default), id)?;
                self.end(TerminatorKind::Goto(join), id)?;
            }
        }
        self.current = Some(join);
        self.values[id.0] = Some(Operand::Place(destination));
        Ok(())
    }
    fn walk(&mut self, root: HirId) -> Result<(), LoweringError> {
        let mut work = vec![Work::Statement(root)];
        while let Some(task) = work.pop() {
            match task {
                Work::EndCallTemps {
                    all_owners,
                    id,
                    base,
                    keep_result,
                } => {
                    // A read snapshot pins the allocation only through evaluation.
                    // Keeping it until block exit would make an expired Weak upgrade succeed.
                    let result = if keep_result {
                        self.values[id.0].as_ref().and_then(|v| match v {
                            Operand::Place(place) => Some(*place),
                            _ => None,
                        })
                    } else {
                        None
                    };
                    let owners = self.scoped_owners.split_off(base);
                    for place in owners.into_iter().rev() {
                        let local = &self.body.locals[place.0 .0];
                        if local.definition.is_none()
                            && Some(place) != result
                            && (all_owners
                                || nova_types::contains_handle(
                                    local.ty,
                                    &self.checked.structs,
                                    |id| self.checked.types.get(id),
                                ))
                        {
                            self.drop_owner(place, id)?;
                        } else {
                            self.scoped_owners.push(place);
                        }
                    }
                    self.scoped_owners[base..].reverse();
                }
                Work::Statement(id) => {
                    if self.current.is_none() {
                        continue;
                    }
                    let node = &self.hir.nodes()[id.0];
                    if self.has_handles
                        && matches!(
                            node.kind,
                            HirKind::Binding { .. }
                                | HirKind::Assignment
                                | HirKind::FillNone
                                | HirKind::CompoundAssignment(_)
                                | HirKind::ExpressionStatement
                        )
                    {
                        work.push(Work::EndCallTemps {
                            all_owners: false,
                            id,
                            base: self.scoped_owners.len(),
                            keep_result: false,
                        });
                    }
                    match node.kind {
                        HirKind::ForIter { .. } | HirKind::For { .. } => {
                            self.has_range_loop = true;
                            work.push(Work::RangeStart(id));
                            work.push(Work::Expression(node.children[1]));
                        }
                        HirKind::Loop { .. } => {
                            self.has_range_loop = true;
                            let body = self.block();
                            let exit = self.block();
                            self.end(TerminatorKind::Goto(body), id)?;
                            self.current = Some(body);
                            self.loops.push((body, exit, self.scoped_owners.len()));
                            work.push(Work::AfterLoop {
                                id,
                                condition: body,
                                exit,
                            });
                            work.push(Work::Statement(node.children[0]));
                        }
                        HirKind::Defer => {
                            self.defer_site = Some(node.children[0]);
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Using | HirKind::Unsafe => {
                            work.push(Work::Statement(node.children[0]))
                        }
                        HirKind::Block => {
                            work.push(Work::ScopeExit {
                                id,
                                owner_base: self.scoped_owners.len(),
                            });
                            work.extend(node.children.iter().rev().copied().map(Work::Statement));
                        }
                        HirKind::DestructuringBinding { constant, .. } => {
                            work.push(Work::Destructuring(id));
                            if !constant {
                                work.push(Work::Expression(
                                    *node.children.last().ok_or(LoweringError::InvalidAnalysis)?,
                                ));
                            }
                        }
                        HirKind::Binding { constant, .. } => {
                            work.push(Work::Binding(id));
                            if !constant
                                && implicit_move(self.hir, self.resolved, self.checked, id)
                                    .is_none()
                            {
                                work.push(Work::Expression(
                                    *node.children.last().ok_or(LoweringError::InvalidAnalysis)?,
                                ));
                            }
                        }
                        HirKind::Return => {
                            work.push(Work::Return(id));
                            if let Some(&value) = node.children.first() {
                                let ty = self
                                    .checked
                                    .types
                                    .get(self.checked.type_table[value.0])
                                    .ok_or(LoweringError::InvalidAnalysis)?;
                                work.push(if self.checked.requires_move(ty) {
                                    self.owner_expression(value)
                                } else {
                                    Work::Expression(value)
                                });
                            }
                        }
                        HirKind::Match { .. } => {
                            work.push(Work::Match {
                                id,
                                owner_base: self.scoped_owners.len(),
                            });
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::If => {
                            work.push(Work::If(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::FillNone => {
                            work.push(Work::DefaultValue(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::CompoundAssignment(_) => {
                            work.push(Work::Assignment(id));
                            work.push(Work::Expression(node.children[1]));
                            let target = node.children[0];
                            if self.checked.types.get(self.checked.type_table[target.0])
                                != Some(Type::String)
                                || !matches!(
                                    self.hir.nodes()[self.hir.ungroup(target).0].kind,
                                    HirKind::Name(_)
                                )
                            {
                                work.push(Work::Expression(target));
                            }
                        }
                        HirKind::Assignment => {
                            work.push(Work::Assignment(id));
                            if implicit_move(self.hir, self.resolved, self.checked, id).is_none() {
                                work.push(self.owner_expression(node.children[1]));
                                self.schedule_place_indices(node.children[0], &mut work);
                            }
                        }
                        HirKind::While => {
                            let condition = self.block();
                            let body = self.block();
                            let exit = self.block();
                            self.end(TerminatorKind::Goto(condition), id)?;
                            self.current = Some(condition);
                            work.push(Work::While {
                                id,
                                condition,
                                body,
                                exit,
                            });
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Break | HirKind::Continue => {
                            let &(condition, exit, owner_base) =
                                self.loops.last().ok_or(LoweringError::InvalidAnalysis)?;
                            self.drop_owners_since(owner_base, id)?;
                            self.end(
                                TerminatorKind::Goto(if node.kind == HirKind::Break {
                                    exit
                                } else {
                                    condition
                                }),
                                id,
                            )?;
                        }
                        HirKind::ExpressionStatement => {
                            work.push(Work::Expression(node.children[0]))
                        }
                        _ => return Err(LoweringError::InvalidAnalysis),
                    }
                }
                Work::ScopeExit { id, owner_base } => {
                    if self.current.is_some() {
                        self.drop_owners_since(owner_base, id)?;
                    }
                    self.scoped_owners.truncate(owner_base);
                }
                Work::Match { id, owner_base } => {
                    let node = &self.hir.nodes()[id.0];
                    let expression = node.children[0];
                    let snapshot = Place(self.local(expression, None)?);
                    let operand = self.value(expression)?;
                    let value = match operand {
                        Operand::Place(source)
                            if needs_drop(self.body.locals[source.0 .0].ty, self.checked)
                                && self.body.locals[source.0 .0].definition.is_none() =>
                        {
                            Rvalue::Take(source)
                        }
                        _ => Rvalue::Use(operand),
                    };
                    self.assign(snapshot, value, expression)?;
                    let join = self.block();
                    if self.checked.nested_matches.contains(&id.0) {
                        self.has_nested_match = true;
                        let mut entries = vec![];
                        for &arm in &node.children[1..] {
                            let pattern = self.hir.nodes()[arm.0].children[0];
                            let failure = self.block();
                            let components =
                                self.pattern_test(pattern, snapshot, failure, false)?;
                            let block = self.current.ok_or(LoweringError::InvalidAnalysis)?;
                            entries.push(Work::ArmEntry {
                                failure: Some(failure),
                                arm,
                                block,
                                snapshot,
                                join,
                                components: Some(components),
                            });
                            self.current = Some(failure);
                        }
                        self.nested_sinks
                            .push(self.current.ok_or(LoweringError::InvalidAnalysis)?);
                        self.end(TerminatorKind::Unreachable, id)?;
                        work.push(Work::MatchDone {
                            id,
                            join,
                            owner_base,
                        });
                        work.extend(entries.into_iter().rev());
                        continue;
                    }
                    let mut arms = vec![];
                    let mut entries = vec![];
                    for &arm in &node.children[1..] {
                        let pattern = self.hir.nodes()[arm.0].children[0];
                        let block = self.block();
                        arms.push((
                            self.checked.patterns[pattern.0]
                                .ok_or(LoweringError::InvalidAnalysis)?,
                            block,
                        ));
                        entries.push(Work::ArmEntry {
                            failure: None,
                            arm,
                            block,
                            snapshot,
                            join,
                            components: None,
                        });
                    }
                    self.end(
                        TerminatorKind::Match {
                            scrutinee: Operand::Place(snapshot),
                            arms,
                        },
                        id,
                    )?;
                    work.push(Work::MatchDone {
                        id,
                        join,
                        owner_base,
                    });
                    work.extend(entries.into_iter().rev());
                }
                Work::ArmEntry {
                    failure,
                    arm,
                    block,
                    snapshot,
                    join,
                    components,
                } => {
                    self.current = Some(block);
                    let owner_base = self.scoped_owners.len();
                    let pattern = self.hir.nodes()[arm.0].children[0];
                    let guard = self.checked.guards[arm.0];
                    let mut moves = vec![];
                    if let Some(components) = components {
                        moves =
                            self.bind_pattern_components(components, snapshot, guard.is_some())?;
                    } else if let Some(nova_typecheck::MatchPattern::Variant(v)) =
                        self.checked.patterns[pattern.0]
                    {
                        for (at, &binder) in self.hir.nodes()[pattern.0].children.iter().enumerate()
                        {
                            if let Some(def) = self.resolved.declaration_ids[binder.0] {
                                let local = self.local(binder, Some(def))?;
                                self.declarations.insert(def.0, local);
                                self.assign(
                                    Place(local),
                                    Rvalue::EnumPayload(Operand::Place(snapshot), v, at),
                                    binder,
                                )?;
                            }
                        }
                    }
                    if let Some(guard) = guard {
                        work.push(Work::GuardBranch {
                            arm,
                            join,
                            failure: failure.ok_or(LoweringError::InvalidAnalysis)?,
                            owner_base,
                            moves,
                        });
                        work.push(Work::Expression(guard.condition));
                    } else {
                        work.push(Work::ArmDone {
                            arm,
                            join,
                            owner_base,
                        });
                        work.push(Work::Statement(
                            *self.hir.nodes()[arm.0]
                                .children
                                .last()
                                .ok_or(LoweringError::InvalidAnalysis)?,
                        ));
                    }
                }
                Work::GuardBranch {
                    arm,
                    join,
                    failure,
                    owner_base,
                    moves,
                } => {
                    let guard = self.checked.guards[arm.0].ok_or(LoweringError::InvalidAnalysis)?;
                    let body = self.block();
                    let failed = if self.scoped_owners.len() == owner_base {
                        failure
                    } else {
                        self.block()
                    };
                    self.end(
                        TerminatorKind::Branch {
                            condition: self.value(guard.condition)?,
                            then_block: body,
                            else_block: failed,
                        },
                        guard.node,
                    )?;
                    if failed != failure {
                        self.current = Some(failed);
                        self.drop_owners_since(owner_base, guard.node)?;
                        self.end(TerminatorKind::Goto(failure), guard.node)?;
                    }
                    self.current = Some(body);
                    for movement in moves {
                        self.assign(movement.destination, movement.value, movement.binder)?;
                    }
                    work.push(Work::ArmDone {
                        arm,
                        join,
                        owner_base,
                    });
                    work.push(Work::Statement(guard.body));
                }
                Work::ArmDone {
                    arm,
                    join,
                    owner_base,
                } => {
                    if self.current.is_some() {
                        self.drop_owners_since(owner_base, arm)?;
                        self.match_falls.insert(join.0);
                        self.end(TerminatorKind::Goto(join), arm)?;
                    }
                    self.scoped_owners.truncate(owner_base);
                }
                Work::MatchDone {
                    id,
                    join,
                    owner_base,
                } => {
                    self.current = Some(join);
                    if self.match_falls.remove(&join.0) {
                        self.drop_owners_since(owner_base, id)?;
                    } else {
                        self.end(TerminatorKind::Unreachable, id)?;
                    }
                    self.scoped_owners.truncate(owner_base);
                }
                Work::Destructuring(id) => {
                    let plan = self.checked.destructuring_bindings[id.0]
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    self.has_nested_match = true;
                    if plan.constant {
                        if !matches!(
                            self.checked.const_destructuring_values[id.0],
                            ConstEvaluation::Value { .. }
                        ) {
                            return Err(LoweringError::InvalidAnalysis);
                        }
                        let mut patterns = vec![plan.pattern];
                        while let Some(pattern) = patterns.pop() {
                            if let Some(def) = self.resolved.declaration_ids[pattern.0] {
                                let ConstEvaluation::Value { value, .. } =
                                    &self.checked.const_values[def.0]
                                else {
                                    return Err(LoweringError::InvalidAnalysis);
                                };
                                let value = Constant::from_const(value);
                                let local = self.local(pattern, Some(def))?;
                                self.declarations.insert(def.0, local);
                                self.assign(
                                    Place(local),
                                    Rvalue::Use(Operand::Constant(value)),
                                    pattern,
                                )?;
                            }
                            patterns
                                .extend(self.hir.nodes()[pattern.0].children.iter().rev().copied());
                        }
                        continue;
                    }
                    if self.is_discard_pattern(plan.pattern) {
                        // The initializer has already been lowered, including any effects.
                        continue;
                    }
                    let ty = self
                        .checked
                        .types
                        .get(
                            self.checked.coercions[plan.initializer.0]
                                .unwrap_or(self.checked.type_table[plan.initializer.0]),
                        )
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let snapshot = self.temporary(ty, plan.initializer);
                    let initializer = self.value(plan.initializer)?;
                    let value = match initializer {
                        Operand::Place(place)
                            if self.body.locals[place.0 .0].definition.is_none() =>
                        {
                            self.storage_value(Operand::Place(place))
                        }
                        _ => Rvalue::Use(initializer),
                    };
                    self.assign(snapshot, value, plan.initializer)?;
                    let failure = self.block();
                    let components = self.pattern_test(plan.pattern, snapshot, failure, true)?;
                    let success = self.current;
                    self.current = Some(failure);
                    self.end(TerminatorKind::Unreachable, id)?;
                    self.nested_sinks.push(failure);
                    self.current = success;
                    self.bind_pattern_components(components, snapshot, false)?;
                }
                Work::BorrowElementOwner {
                    receiver,
                    call,
                    mutable,
                } => {
                    let (_, def) = local_source(self.hir, self.resolved, receiver)
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let owner = Place(
                        *self
                            .declarations
                            .get(&def.0)
                            .ok_or(LoweringError::InvalidAnalysis)?,
                    );
                    let ty = self
                        .checked
                        .types
                        .get(self.checked.type_table[call.0])
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let place = self.temporary(
                        nova_types::span_option_payload(ty, &self.checked.sums).unwrap_or(ty),
                        call,
                    );
                    let value = if mutable {
                        Rvalue::BorrowArrayMut(owner)
                    } else {
                        Rvalue::BorrowArray(owner)
                    };
                    self.assign(place, value, call)?;
                    self.values[receiver.0] = Some(Operand::Place(place));
                }
                Work::Convert(id) => {
                    if let Some(dest) = self.checked.coercions[id.0] {
                        let ty = self
                            .checked
                            .types
                            .get(dest)
                            .ok_or(LoweringError::InvalidAnalysis)?;
                        let local = LocalId(self.body.locals.len());
                        self.body.locals.push(Local {
                            ty,
                            definition: None,
                            source: self.sources[id.0],
                        });
                        let destination = Place(local);
                        let value = self.value(id)?;
                        self.assign(
                            destination,
                            if ty.float().is_some() {
                                Rvalue::NumericConvert(value, ty)
                            } else {
                                Rvalue::Widen(value, ty)
                            },
                            id,
                        )?;
                        self.values[id.0] = Some(Operand::Place(destination));
                    }
                }
                Work::Expression(id) => {
                    work.push(Work::Convert(id));
                    if let Some(slot) = self.initializer_slot(id) {
                        let snapshot = Place(self.local(id, None)?);
                        self.assign(snapshot, Rvalue::Use(Operand::Place(slot)), id)?;
                        self.values[id.0] = Some(Operand::Place(snapshot));
                        continue;
                    }
                    let node = &self.hir.nodes()[id.0];
                    if let Some(value) = self.checked.float_literals[id.0] {
                        self.values[id.0] = Some(Operand::Constant(Constant::Float(value)));
                        continue;
                    }
                    // Direct -2147483648 has a checked signed value on the prefix,
                    // while its magnitude child deliberately has no Int32 value.
                    if let Some(value) = self.checked.integer_literals[id.0] {
                        self.values[id.0] = Some(Operand::Constant(Constant::from_integer(value)));
                        continue;
                    }
                    match &node.kind {
                        HirKind::Character(value) => {
                            self.values[id.0] = Some(Operand::Constant(Constant::Char(*value)))
                        }
                        HirKind::String(text) => {
                            self.values[id.0] =
                                Some(Operand::Constant(Constant::String(text.clone())))
                        }
                        HirKind::Boolean(value) => {
                            self.values[id.0] = Some(Operand::Constant(Constant::Bool(*value)))
                        }
                        HirKind::Unit | HirKind::ClosureEnvironment => {
                            // A captured place which can move needs the same initialization
                            // check at creation as an ordinary read, even without a call.
                            work.extend(node.children.iter().rev().copied().map(Work::Expression));
                            self.values[id.0] = Some(Operand::Constant(Constant::Unit))
                        }
                        HirKind::WorkerEnvironment => {
                            work.push(Work::FinishExpression(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        _ if self.checked.function_values.contains_key(&id) => {
                            let definition = self.checked.function_values[&id];
                            let Type::FunctionPointer(signature) = self
                                .checked
                                .types
                                .get(self.checked.type_table[id.0])
                                .ok_or(LoweringError::InvalidAnalysis)?
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            let callee = *self
                                .callees
                                .get(&definition.0)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let destination = Place(self.local(id, None)?);
                            self.assign(
                                destination,
                                Rvalue::FunctionPointer(callee, signature),
                                id,
                            )?;
                            self.values[id.0] = Some(Operand::Place(destination));
                        }
                        HirKind::Name(_) => {
                            let Some(Resolution::Definition(def)) = self.resolved.references[id.0]
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            if matches!(
                                self.resolved.definitions[def.0].kind,
                                DefinitionKind::GlobalConst(_)
                            ) {
                                let ConstEvaluation::Value { value, .. } =
                                    &self.checked.const_values[def.0]
                                else {
                                    return Err(LoweringError::InvalidAnalysis);
                                };
                                self.values[id.0] =
                                    Some(Operand::Constant(Constant::from_const(value)));
                                continue;
                            }
                            let local = *self
                                .declarations
                                .get(&def.0)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let mut place = Place(local);
                            self.access(
                                self.current.ok_or(LoweringError::InvalidAnalysis)?,
                                place,
                                id,
                                false,
                            );
                            // A deferred read uses the original slot until the lexical cleanup.
                            if self.defer_site.is_none() && self.taken_definitions.contains(&def.0)
                            {
                                let snapshot = Place(self.local(id, None)?);
                                self.assign(snapshot, Rvalue::Use(Operand::Place(place)), id)?;
                                place = snapshot;
                            }
                            self.values[id.0] = Some(Operand::Place(place));
                        }
                        HirKind::Take { .. } => {
                            let target = self.hir.ungroup(node.children[0]);
                            if self.hir.nodes()[target.0].kind == HirKind::WorkerEnvironment {
                                work.push(Work::FinishExpression(id));
                                work.push(Work::Expression(node.children[0]));
                                continue;
                            }
                            let Some(Resolution::Definition(def)) =
                                self.resolved.references[target.0]
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            let source = Place(
                                *self
                                    .declarations
                                    .get(&def.0)
                                    .ok_or(LoweringError::InvalidAnalysis)?,
                            );
                            let destination = Place(self.local(id, None)?);
                            self.assign(destination, Rvalue::Take(source), id)?;
                            self.values[id.0] = Some(Operand::Place(destination));
                        }
                        HirKind::Step { .. } => {
                            work.push(Work::Assignment(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::SafeField { .. } => {
                            work.push(Work::SafeField(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Coalesce => {
                            work.push(Work::DefaultValue(id));
                            work.push(self.owner_expression(node.children[0]));
                        }
                        HirKind::Conditional => {
                            work.push(Work::Conditional(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Binary(Symbol::Plus)
                            if self.checked.types.get(self.checked.type_table[id.0])
                                == Some(Type::String) =>
                        {
                            let mut stack = vec![id];
                            let mut parts = Vec::new();
                            while let Some(next) = stack.pop() {
                                let n = &self.hir.nodes()[next.0];
                                if matches!(n.kind, HirKind::Binary(Symbol::Plus))
                                    && self.checked.types.get(self.checked.type_table[next.0])
                                        == Some(Type::String)
                                {
                                    stack.extend(n.children.iter().rev().copied());
                                } else {
                                    parts.push(next);
                                }
                            }
                            let pending = parts
                                .iter()
                                .rev()
                                .copied()
                                .map(Work::Expression)
                                .collect::<Vec<_>>();
                            work.push(Work::FinishConcat(id, parts));
                            work.extend(pending);
                        }
                        HirKind::Binary(Symbol::AndAnd | Symbol::OrOr) => {
                            work.push(Work::Logical(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::VariantPath { .. } | HirKind::None => {
                            let v = self.checked.variants[id.0]
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            self.values[id.0] = Some(Operand::Constant(Constant::Enum(v, vec![])));
                        }
                        HirKind::Call => {
                            // A default call owns its explicit take arguments. Drop any
                            // unselected temporary at the join, retaining only the result.
                            let all_owners = matches!(
                                self.checked.primitive_methods.get(&node.children[0]),
                                Some(
                                    PrimitiveMethod::SumMap { .. }
                                        | PrimitiveMethod::SumFilter(_)
                                        | PrimitiveMethod::SumToOption { .. }
                                        | PrimitiveMethod::SumOkOr
                                        | PrimitiveMethod::SumDefault { .. }
                                        | PrimitiveMethod::SumExtract { .. }
                                )
                            );
                            if self.has_handles || all_owners {
                                work.push(Work::EndCallTemps {
                                    all_owners,
                                    id,
                                    base: self.scoped_owners.len(),
                                    keep_result: true,
                                });
                            }
                            work.push(Work::FinishExpression(id));
                            if let Some(function) = self.checked.foreign_calls.get(&id) {
                                for (index, &child) in node.children[1..].iter().enumerate().rev() {
                                    if !function.callbacks.contains_key(&index) {
                                        work.push(Work::Expression(child));
                                    }
                                }
                                continue;
                            }
                            if let Some(method) =
                                self.checked.primitive_methods.get(&node.children[0])
                            {
                                if matches!(
                                    method,
                                    PrimitiveMethod::Bytes | PrimitiveMethod::GuardView { .. }
                                ) {
                                    continue;
                                }
                                work.extend(
                                    node.children[1..]
                                        .iter()
                                        .rev()
                                        .copied()
                                        .map(Work::Expression),
                                );
                                if !method.is_static()
                                    && !matches!(
                                        method,
                                        PrimitiveMethod::BuilderInsert
                                            | PrimitiveMethod::BuilderRemove
                                            | PrimitiveMethod::BuilderClear
                                            | PrimitiveMethod::StringEdit(_)
                                            | PrimitiveMethod::BuilderWrite(_)
                                    )
                                {
                                    let recv = self.hir.nodes()[node.children[0].0].children[0];
                                    work.push(Work::Expression(recv));
                                }
                                continue;
                            }
                            if self.checked.pointer_null_tests.contains(&node.children[0]) {
                                let recv = self.hir.nodes()[node.children[0].0].children[0];
                                work.push(Work::Expression(recv));
                                continue;
                            }
                            if let Some(method) = self.checked.shared_methods[node.children[0].0] {
                                let operand = if method == SharedMethod::New {
                                    node.children[1]
                                } else {
                                    self.hir.nodes()[node.children[0].0].children[0]
                                };
                                work.push(Work::Expression(operand));
                                continue;
                            }
                            if let Some(method) = self.checked.array_methods[node.children[0].0] {
                                if method == ArrayMethod::CopyTo {
                                    let arg = self.hir.ungroup(node.children[1]);
                                    if !matches!(
                                        self.hir.nodes()[arg.0].kind,
                                        HirKind::Change { .. }
                                    ) {
                                        work.push(Work::Expression(arg));
                                    }
                                    work.push(Work::Expression(
                                        self.hir.nodes()[node.children[0].0].children[0],
                                    ));
                                    continue;
                                }
                                if matches!(
                                    method,
                                    ArrayMethod::MapInsert
                                        | ArrayMethod::InsertRange
                                        | ArrayMethod::Resize
                                        | ArrayMethod::Insert
                                        | ArrayMethod::RemoveRange
                                        | ArrayMethod::Swap
                                        | ArrayMethod::Set
                                ) {
                                    // Preserve the first argument before evaluating the second.
                                    let key = node.children[1];
                                    work.push(Work::Expression(node.children[2]));
                                    work.push(Work::SnapshotArgument {
                                        call: id,
                                        argument: key,
                                        mode: PassingMode::Take,
                                    });
                                    work.push(Work::Expression(key));
                                    continue;
                                }
                                work.extend(
                                    node.children[1..]
                                        .iter()
                                        .rev()
                                        .copied()
                                        .map(Work::Expression),
                                );
                                let receiver = self.hir.nodes()[node.children[0].0].children[0];
                                if matches!(
                                    method,
                                    ArrayMethod::Iter
                                        | ArrayMethod::Take
                                        | ArrayMethod::Skip
                                        | ArrayMethod::Slice
                                        | ArrayMethod::ReadAt
                                        | ArrayMethod::ChangeAt
                                        | ArrayMethod::First
                                        | ArrayMethod::Find
                                        | ArrayMethod::FindLast
                                        | ArrayMethod::Last
                                        | ArrayMethod::Get
                                        | ArrayMethod::GetChange
                                ) && matches!(
                                    self.checked.types.get(self.checked.type_table[receiver.0]),
                                    Some(Type::Array(_) | Type::Tuple(_))
                                ) {
                                    work.push(Work::BorrowElementOwner {
                                        receiver,
                                        call: id,
                                        mutable: matches!(
                                            method,
                                            ArrayMethod::ChangeAt | ArrayMethod::GetChange
                                        ),
                                    });
                                } else if !method.mutates()
                                    && !matches!(
                                        method,
                                        ArrayMethod::AsReadOnlySpan | ArrayMethod::AsSpan
                                    )
                                {
                                    work.push(Work::Expression(receiver));
                                }
                                continue;
                            }
                            let constructor = is_constructor(self.checked, self.resolved, id);
                            let indirect = self.checked.function_pointer_calls.contains_key(&id);
                            let named = self.checked.named_calls[id.0].is_some()
                                || self.checked.named_constructors[id.0].is_some();
                            for &argument in node.children[1..].iter().rev() {
                                let expression =
                                    &self.hir.nodes()[self.argument_expression(argument).0];
                                let mode = match expression.kind {
                                    HirKind::Change { .. } => PassingMode::Change,
                                    HirKind::Take { .. } => PassingMode::Take,
                                    _ => PassingMode::Read,
                                };
                                if named || indirect {
                                    work.push(Work::SnapshotArgument {
                                        call: id,
                                        argument,
                                        mode,
                                    });
                                }
                                if mode == PassingMode::Change {
                                    let target = expression.children[0];
                                    work.push(Work::BorrowChange { argument, target });
                                    self.schedule_place_indices(target, &mut work);
                                } else {
                                    work.push(if constructor {
                                        self.owner_expression(argument)
                                    } else {
                                        Work::Expression(argument)
                                    });
                                }
                            }
                            if indirect {
                                let head = node.children[0];
                                work.push(Work::SnapshotArgument {
                                    call: id,
                                    argument: head,
                                    mode: PassingMode::Read,
                                });
                                work.push(Work::Expression(head));
                            } else if let Some((receiver, mode)) = method_receiver(
                                self.hir,
                                self.resolved,
                                self.checked,
                                node.children[0],
                            ) {
                                work.push(Work::SnapshotArgument {
                                    call: id,
                                    argument: receiver,
                                    mode,
                                });
                                match mode {
                                    PassingMode::Change => {
                                        work.push(Work::BorrowChange {
                                            argument: receiver,
                                            target: receiver,
                                        });
                                        self.schedule_place_indices(receiver, &mut work);
                                    }
                                    PassingMode::Take => work.push(self.owner_expression(receiver)),
                                    PassingMode::Read => work.push(Work::Expression(receiver)),
                                }
                            }
                        }
                        HirKind::Try { .. } => {
                            work.push(Work::Try(id));
                            let operand = node.children[0];
                            let ty = self
                                .checked
                                .types
                                .get(self.checked.type_table[operand.0])
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            work.push(if self.checked.requires_move(ty) {
                                self.owner_expression(operand)
                            } else {
                                Work::Expression(operand)
                            });
                        }
                        HirKind::Exists { .. } => {
                            self.has_exists = true;
                            work.push(Work::Exists(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Cast { .. } => {
                            work.push(Work::FinishExpression(id));
                            work.push(Work::Expression(node.children[0]));
                        }
                        HirKind::Array | HirKind::Tuple => {
                            work.push(Work::FinishExpression(id));
                            work.extend(
                                node.children
                                    .iter()
                                    .rev()
                                    .map(|&element| self.owner_expression(element)),
                            );
                        }
                        HirKind::Group
                        | HirKind::NamedArgument { .. }
                        | HirKind::FormattedInterpolation(_)
                        | HirKind::Interpolation
                        | HirKind::Index
                        | HirKind::TupleProjection { .. }
                        | HirKind::Projection { .. }
                        | HirKind::Prefix(_)
                        | HirKind::Binary(_)
                        | HirKind::InterpolatedString => {
                            work.push(Work::FinishExpression(id));
                            work.extend(node.children.iter().rev().copied().map(Work::Expression));
                        }
                        _ => return Err(LoweringError::InvalidAnalysis),
                    }
                }
                Work::MoveOwner {
                    element,
                    source,
                    definition,
                } => {
                    let origin = *self
                        .declarations
                        .get(&definition.0)
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let destination = Place(self.local(element, None)?);
                    self.assign(destination, Rvalue::Take(Place(origin)), source)?;
                    self.values[element.0] = Some(Operand::Place(destination));
                }
                Work::BorrowChange { argument, target } => {
                    let (root, path) = self.place_path(target)?;
                    let destination = Place(self.local(argument, None)?);
                    if needs_drop(self.body.locals[destination.0 .0].ty, self.checked) {
                        self.scoped_owners.pop();
                    }
                    self.assign(destination, Rvalue::BorrowChange(root, path), argument)?;
                    self.values[argument.0] = Some(Operand::Place(destination));
                }
                Work::SnapshotArgument {
                    call,
                    argument,
                    mode,
                } => {
                    let ty = self
                        .checked
                        .types
                        .get(
                            self.checked.coercions[argument.0]
                                .unwrap_or(self.checked.type_table[argument.0]),
                        )
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let operand = self.value(argument)?;
                    let snapshot = match (mode, operand) {
                        (PassingMode::Change, Operand::Place(place)) => place,
                        (mode, operand) => {
                            let snapshot = self.temporary(ty, argument);
                            let value = match operand {
                                Operand::Place(place)
                                    if mode == PassingMode::Take
                                        && needs_drop(ty, self.checked)
                                        || self.checked.named_constructors[call.0].is_some()
                                            && self.checked.requires_move(ty) =>
                                {
                                    Rvalue::Take(place)
                                }
                                _ => Rvalue::Use(operand),
                            };
                            self.assign(snapshot, value, argument)?;
                            snapshot
                        }
                    };
                    if self.checked.named_calls[call.0].is_some()
                        || self.checked.named_constructors[call.0].is_some()
                    {
                        let block = self.current.ok_or(LoweringError::InvalidAnalysis)?;
                        let statement = self.body.blocks[block.0]
                            .statements
                            .last()
                            .ok_or(LoweringError::InvalidAnalysis)?
                            .clone();
                        let at = self.body.blocks[block.0].statements.len() - 1;
                        self.named_snapshots
                            .entry(call.0)
                            .or_default()
                            .push((block, at, statement));
                    }
                    self.values[argument.0] = Some(Operand::Place(snapshot));
                }
                Work::Exists(id) => {
                    let operand = self.hir.nodes()[id.0].children[0];
                    let snapshot = Place(self.local(operand, None)?);
                    self.assign(snapshot, Rvalue::Use(self.value(operand)?), operand)?;
                    let Type::Enum(enumeration) = self.body.locals[snapshot.0 .0].ty else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let destination = self.temporary(Type::Bool, id);
                    let some = self.block();
                    let none = self.block();
                    let join = self.block();
                    self.end(
                        TerminatorKind::Match {
                            scrutinee: Operand::Place(snapshot),
                            arms: [some, none]
                                .into_iter()
                                .enumerate()
                                .map(|(index, block)| {
                                    (
                                        nova_typecheck::MatchPattern::Variant(
                                            nova_types::VariantId { enumeration, index },
                                        ),
                                        block,
                                    )
                                })
                                .collect(),
                        },
                        id,
                    )?;
                    for (block, value) in [(some, true), (none, false)] {
                        self.current = Some(block);
                        self.assign(
                            destination,
                            Rvalue::Use(Operand::Constant(Constant::Bool(value))),
                            id,
                        )?;
                        self.end(TerminatorKind::Goto(join), id)?;
                    }
                    self.current = Some(join);
                    self.values[id.0] = Some(Operand::Place(destination));
                }
                Work::Try(id) => {
                    let node = &self.hir.nodes()[id.0];
                    let HirKind::Try { keyword } = node.kind else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let from = self
                        .checked
                        .types
                        .get(self.checked.type_table[node.children[0].0])
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let def = self.resolved.declaration_ids[self.body.source.hir.0]
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let to = self
                        .checked
                        .types
                        .get(
                            self.checked.signatures[def.0]
                                .as_ref()
                                .ok_or(LoweringError::InvalidAnalysis)?
                                .return_type,
                        )
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let (Type::Enum(source_result), Type::Enum(destination_result)) = (from, to)
                    else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let source_key = &self.checked.sums[&source_result];
                    let success_type = source_key.arguments[0];
                    let error_type = source_key.arguments[1];
                    let snapshot = self.temporary(from, id);
                    self.assign(
                        snapshot,
                        self.storage_value(self.value(node.children[0])?),
                        id,
                    )?;
                    let dispatch = self.current.ok_or(LoweringError::InvalidAnalysis)?;
                    let snapshot_statement = self.body.blocks[dispatch.0]
                        .statements
                        .last()
                        .unwrap()
                        .clone();
                    let success = self.block();
                    let error = self.block();
                    self.end(
                        TerminatorKind::Try {
                            snapshot,
                            success,
                            error,
                        },
                        id,
                    )?;
                    let variant = |index| nova_types::VariantId {
                        enumeration: source_result,
                        index,
                    };
                    self.current = Some(error);
                    let error_value = self.temporary(error_type, id);
                    let payload = |index, ty| {
                        if self.checked.requires_move(from) && needs_drop(ty, self.checked) {
                            Rvalue::TakePayload(snapshot, vec![(variant(index), 0)])
                        } else {
                            Rvalue::EnumPayload(Operand::Place(snapshot), variant(index), 0)
                        }
                    };
                    let error_payload = payload(1, error_type);
                    let success_payload = payload(0, success_type);
                    self.assign(error_value, error_payload, id)?;
                    let result = self.temporary(to, id);
                    self.assign(
                        result,
                        Rvalue::Enum(
                            nova_types::VariantId {
                                enumeration: destination_result,
                                index: 1,
                            },
                            vec![Operand::Place(error_value)],
                        ),
                        id,
                    )?;
                    self.end(TerminatorKind::Return(Operand::Place(result)), id)?;
                    let error_body = self.body.blocks[error.0].clone();
                    self.current = Some(success);
                    let value = self.temporary(success_type, id);
                    self.assign(value, success_payload, id)?;
                    let success_read = self.body.blocks[success.0].statements[0].clone();
                    self.values[id.0] = Some(Operand::Place(value));
                    self.tries.push(TryCertificate {
                        callee: self.body.callee,
                        source: self.sources[id.0],
                        keyword,
                        source_result,
                        destination_result,
                        dispatch,
                        snapshot: snapshot_statement,
                        success,
                        success_read,
                        error,
                        error_body,
                    });
                }
                Work::FinishConcat(id, parts) => {
                    let mut merged = Vec::new();
                    for part in parts {
                        match self.value(part)? {
                            Operand::Constant(Constant::String(ref mut s)) => {
                                let s = std::mem::take(s);
                                if let Some(Operand::Constant(Constant::String(prev))) =
                                    merged.last_mut()
                                {
                                    prev.push_str(&s);
                                } else if !s.is_empty() {
                                    merged.push(Operand::Constant(Constant::String(s)));
                                }
                            }
                            Operand::Constant(Constant::Char(ch)) => {
                                if let Some(Operand::Constant(Constant::String(prev))) =
                                    merged.last_mut()
                                {
                                    prev.push(ch);
                                } else {
                                    merged
                                        .push(Operand::Constant(Constant::String(ch.to_string())));
                                }
                            }
                            other => merged.push(other),
                        }
                    }
                    if merged.is_empty() {
                        merged.push(Operand::Constant(Constant::String(String::new())));
                    }
                    if merged.len() == 1
                        && matches!(&merged[0], Operand::Constant(Constant::String(_)))
                    {
                        self.values[id.0] = merged.pop();
                    } else {
                        let dest = Place(self.local(id, None)?);
                        self.assign(dest, Rvalue::Interpolate(merged), id)?;
                        self.values[id.0] = Some(Operand::Place(dest));
                    }
                }
                Work::FinishExpression(id) => {
                    let node = &self.hir.nodes()[id.0];
                    let value = match node.kind {
                        HirKind::Group
                        | HirKind::FormattedInterpolation(_)
                        | HirKind::Interpolation
                        | HirKind::NamedArgument { .. } => {
                            self.values[id.0] = Some(self.value(node.children[0])?);
                            continue;
                        }
                        HirKind::Cast { .. } => Rvalue::CheckedCast(
                            self.value(node.children[0])?,
                            self.checked
                                .types
                                .get(self.checked.type_table[id.0])
                                .ok_or(LoweringError::InvalidAnalysis)?,
                        ),
                        HirKind::WorkerEnvironment => {
                            let Some(Type::Shared(payload)) =
                                self.checked.types.get(self.checked.type_table[id.0])
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            Rvalue::SharedNew(payload, self.value(node.children[0])?)
                        }
                        HirKind::Take { .. }
                            if self.hir.nodes()[self.hir.ungroup(node.children[0]).0].kind
                                == HirKind::WorkerEnvironment =>
                        {
                            self.values[id.0] = Some(self.value(node.children[0])?);
                            continue;
                        }
                        HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {
                            Rvalue::Project(
                                self.value(node.children[0])?,
                                self.checked.projections[id.0]
                                    .ok_or(LoweringError::InvalidAnalysis)?,
                            )
                        }
                        HirKind::Tuple | HirKind::Array
                            if self
                                .checked
                                .types
                                .get(self.checked.type_table[id.0])
                                .is_some_and(|t| matches!(t, Type::Tuple(_))) =>
                        {
                            Rvalue::Aggregate(
                                self.checked
                                    .types
                                    .get(self.checked.type_table[id.0])
                                    .and_then(Type::aggregate)
                                    .ok_or(LoweringError::InvalidAnalysis)?,
                                node.children
                                    .iter()
                                    .map(|&c| self.value(c))
                                    .collect::<Result<_, _>>()?,
                            )
                        }
                        HirKind::Array => {
                            let Some(Type::Array(element)) =
                                self.checked.types.get(self.checked.type_table[id.0])
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            Rvalue::Array(
                                element,
                                node.children
                                    .iter()
                                    .map(|&child| self.value(child))
                                    .collect::<Result<_, _>>()?,
                            )
                        }
                        HirKind::Index => Rvalue::CheckedIndex(
                            self.value(node.children[0])?,
                            self.value(node.children[1])?,
                        ),
                        HirKind::Prefix(op) => Rvalue::Unary(op, self.value(node.children[0])?),
                        HirKind::Binary(op) => Rvalue::Binary(
                            op,
                            self.value(node.children[0])?,
                            self.value(node.children[1])?,
                        ),
                        HirKind::InterpolatedString => {
                            let parts = node
                                .children
                                .iter()
                                .map(|&c| self.value(c))
                                .collect::<Result<_, _>>()?;
                            let modern = self
                                .hir
                                .owner(id)
                                .is_some_and(|unit| self.hir.units()[unit].edition_02);
                            // Width one never pads a decimal integer, including zero.
                            // Reuse the borrowed digits path without changing legacy IR.
                            let width = |c: &HirId| {
                                let part = &self.hir.nodes()[c.0];
                                match part.kind {
                                    HirKind::FormattedInterpolation(w) => w,
                                    HirKind::Interpolation
                                        if modern
                                            && self
                                                .checked
                                                .types
                                                .get(self.checked.type_table[part.children[0].0])
                                                .and_then(Type::integer)
                                                .is_some() =>
                                    {
                                        1
                                    }
                                    _ => 0,
                                }
                            };
                            if node.children.iter().any(|c| width(c) != 0) {
                                // Bound extra frame storage for unannotated integers to
                                // 1 KiB. Explicit widths still require their own slots.
                                let mut automatic_slots = 1024 / 64;
                                let widths = node
                                    .children
                                    .iter()
                                    .map(|c| {
                                        let w = width(c);
                                        if w == 1
                                            && matches!(
                                                self.hir.nodes()[c.0].kind,
                                                HirKind::Interpolation
                                            )
                                        {
                                            if automatic_slots == 0 {
                                                return 0;
                                            }
                                            automatic_slots -= 1;
                                        }
                                        w
                                    })
                                    .collect();
                                Rvalue::FormattedInterpolate(parts, widths)
                            } else {
                                Rvalue::Interpolate(parts)
                            }
                        }
                        HirKind::Call
                            if self.checked.pointer_null_tests.contains(&node.children[0]) =>
                        {
                            let recv = self.hir.nodes()[node.children[0].0].children[0];
                            Rvalue::PointerIsNull(self.value(recv)?)
                        }
                        HirKind::Call
                            if self.checked.primitive_methods.get(&node.children[0])
                                == Some(&PrimitiveMethod::Bytes) =>
                        {
                            let receiver = self.hir.nodes()[node.children[0].0].children[0];
                            let (_, def) = local_source(self.hir, self.resolved, receiver)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let owner = *self
                                .declarations
                                .get(&def.0)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let Some(Type::ReadOnlySpan(element)) =
                                self.checked.types.get(self.checked.type_table[id.0])
                            else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            Rvalue::BorrowString(Place(owner), element)
                        }
                        HirKind::Call
                            if self
                                .checked
                                .primitive_methods
                                .get(&node.children[0])
                                .is_some_and(|method| {
                                    matches!(method, PrimitiveMethod::GuardView { .. })
                                }) =>
                        {
                            let head = node.children[0];
                            let PrimitiveMethod::GuardView { mutable } =
                                self.checked.primitive_methods[&head]
                            else {
                                unreachable!("checked guard view");
                            };
                            let receiver = self.hir.nodes()[head.0].children[0];
                            let (_, def) = local_source(self.hir, self.resolved, receiver)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let owner = *self
                                .declarations
                                .get(&def.0)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let element = self
                                .checked
                                .types
                                .get(self.checked.type_table[id.0])
                                .and_then(Type::span_element)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            Rvalue::BorrowGuard(Place(owner), element, mutable)
                        }
                        HirKind::Call
                            if self
                                .checked
                                .primitive_methods
                                .get(&node.children[0])
                                .is_some_and(|method| method.is_static()) =>
                        {
                            let result = self.checked.types.get(self.checked.type_table[id.0]);
                            let argument =
                                node.children.get(1).map(|&id| self.value(id)).transpose()?;
                            match (
                                self.checked.primitive_methods[&node.children[0]],
                                argument,
                                result,
                            ) {
                                (PrimitiveMethod::BuilderNew, None, Some(Type::StringBuilder)) => {
                                    Rvalue::BuilderNew
                                }
                                (PrimitiveMethod::MapNew, None, Some(Type::Map(k, v))) => {
                                    Rvalue::MapNew(k, v)
                                }
                                (PrimitiveMethod::ArrayNew, None, Some(Type::Array(element))) => {
                                    Rvalue::Array(element, vec![])
                                }
                                (
                                    PrimitiveMethod::Convert(dest),
                                    Some(value),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::ExactConvert(value, dest, result),
                                (
                                    PrimitiveMethod::AtomicNew,
                                    Some(value),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::AtomicNew(value, result),
                                (
                                    PrimitiveMethod::ThreadSpawn,
                                    Some(environment),
                                    Some(Type::Enum(result)),
                                ) => {
                                    let entry = self
                                        .hir
                                        .worker_entry(id)
                                        .ok_or(LoweringError::InvalidAnalysis)?;
                                    let def = self.resolved.declaration_ids[entry.0]
                                        .ok_or(LoweringError::InvalidAnalysis)?;
                                    Rvalue::ThreadSpawn(self.callees[&def.0], environment, result)
                                }
                                (
                                    PrimitiveMethod::ThreadJoin,
                                    Some(handle),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::ThreadJoin(handle, result),
                                (
                                    PrimitiveMethod::MutexNew,
                                    Some(payload),
                                    Some(Type::Enum(mutex)),
                                ) => Rvalue::MutexNew(payload, mutex),
                                (
                                    PrimitiveMethod::FromUtf8,
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::StringFromUtf8(argument, result),
                                (
                                    PrimitiveMethod::IsValidUtf8,
                                    Some(argument),
                                    Some(Type::Bool),
                                ) => Rvalue::StringIsValidUtf8(argument),
                                (
                                    PrimitiveMethod::DurationFrom(unit),
                                    Some(value),
                                    Some(Type::Enum(nova_types::DURATION)),
                                ) => Rvalue::DurationFrom(unit, value),
                                (PrimitiveMethod::FloatLimit(value), None, Some(ty))
                                    if ty == value.kind().ty() =>
                                {
                                    Rvalue::Use(Operand::Constant(Constant::Float(value)))
                                }
                                (PrimitiveMethod::IntegerLimit(value), None, Some(ty))
                                    if ty == value.kind().ty() =>
                                {
                                    Rvalue::Use(Operand::Constant(Constant::from_integer(value)))
                                }
                                (
                                    PrimitiveMethod::ParseFloat(kind),
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::FloatParse(argument, kind, result),
                                (
                                    PrimitiveMethod::ParseInteger(kind),
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::IntegerParse(argument, None, kind, result),
                                (
                                    PrimitiveMethod::ParseRadix(kind),
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::IntegerParse(
                                    argument,
                                    Some(self.value(node.children[2])?),
                                    kind,
                                    result,
                                ),
                                (
                                    PrimitiveMethod::EnvironmentGet,
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::EnvironmentGet(argument, result),
                                (
                                    PrimitiveMethod::LocalOffset,
                                    Some(stamp),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::LocalOffset(stamp, result),
                                (
                                    PrimitiveMethod::Clock(operation),
                                    argument,
                                    Some(Type::Enum(result)),
                                ) if result == operation.result() => {
                                    Rvalue::Clock(operation, argument)
                                }
                                (
                                    PrimitiveMethod::RandomFillSecure,
                                    Some(argument),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::RandomFillSecure(argument, result),
                                (
                                    PrimitiveMethod::RandomSeeded,
                                    Some(seed),
                                    Some(Type::Enum(nova_types::RANDOM_STATE)),
                                ) => Rvalue::RandomSeeded(seed),
                                (
                                    PrimitiveMethod::RandomNext,
                                    Some(state),
                                    Some(Type::Tuple(pair)),
                                ) => Rvalue::RandomNext(state, pair),
                                (PrimitiveMethod::FilePath(op), None, Some(Type::Enum(result)))
                                    if !op.needs_path() =>
                                {
                                    Rvalue::FilePath(
                                        op,
                                        Operand::Constant(Constant::String(String::new())),
                                        None,
                                        result,
                                    )
                                }
                                (
                                    PrimitiveMethod::FilePath(op),
                                    Some(path),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::FilePath(
                                    op,
                                    path,
                                    node.children.get(2).map(|&x| self.value(x)).transpose()?,
                                    result,
                                ),
                                (
                                    PrimitiveMethod::FileOpen,
                                    Some(path),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::FileOpen(path, self.value(node.children[2])?, result),
                                (
                                    PrimitiveMethod::FileClose,
                                    Some(file),
                                    Some(Type::Enum(result)),
                                ) => Rvalue::FileClose(file, result),
                                (
                                    PrimitiveMethod::Stream(operation),
                                    buffer,
                                    Some(Type::Enum(result)),
                                ) => Rvalue::Stream(operation, buffer, result),
                                _ => return Err(LoweringError::InvalidAnalysis),
                            }
                        }
                        HirKind::Call
                            if self
                                .checked
                                .primitive_methods
                                .contains_key(&node.children[0]) =>
                        {
                            let head = node.children[0];
                            let receiver_id = self.hir.nodes()[head.0].children[0];
                            let method = self.checked.primitive_methods[&head];
                            if matches!(
                                method,
                                PrimitiveMethod::BuilderInsert
                                    | PrimitiveMethod::BuilderRemove
                                    | PrimitiveMethod::BuilderClear
                                    | PrimitiveMethod::StringEdit(_)
                                    | PrimitiveMethod::BuilderWrite(_)
                            ) {
                                let Some(Resolution::Definition(def)) =
                                    self.resolved.references[self.hir.ungroup(receiver_id).0]
                                else {
                                    return Err(LoweringError::InvalidAnalysis);
                                };
                                let place = Place(
                                    *self
                                        .declarations
                                        .get(&def.0)
                                        .ok_or(LoweringError::InvalidAnalysis)?,
                                );
                                if let PrimitiveMethod::StringEdit(op) = method {
                                    let args = node.children[1..]
                                        .iter()
                                        .map(|&arg| self.value(arg))
                                        .collect::<Result<_, _>>()?;
                                    let dest = Place(self.local(id, None)?);
                                    self.assign(dest, Rvalue::StringEdit(place, op, args), id)?;
                                    self.values[id.0] = Some(Operand::Place(dest));
                                    continue;
                                }
                                if matches!(
                                    method,
                                    PrimitiveMethod::BuilderInsert | PrimitiveMethod::BuilderRemove
                                ) {
                                    let index = self.value(node.children[1])?;
                                    let arg = self.value(node.children[2])?;
                                    let edit = if method == PrimitiveMethod::BuilderInsert {
                                        Rvalue::BuilderInsert(place, index, arg)
                                    } else {
                                        Rvalue::BuilderRemove(place, index, arg)
                                    };
                                    let destination = Place(self.local(id, None)?);
                                    self.assign(destination, edit, id)?;
                                    self.values[id.0] = Some(Operand::Place(destination));
                                    continue;
                                }
                                if let PrimitiveMethod::BuilderWrite(op) = method {
                                    let arg = if let Some(&arg) = node.children.get(1) {
                                        self.value(arg)?
                                    } else {
                                        Operand::Constant(Constant::String(String::new()))
                                    };
                                    self.assign(place, Rvalue::BuilderWrite(place, op, arg), id)?;
                                } else {
                                    self.assign(place, Rvalue::BuilderClear(place), id)?;
                                }
                                self.values[id.0] = Some(Operand::Constant(Constant::Unit));
                                continue;
                            }
                            let receiver = self.value(receiver_id)?;
                            match self.checked.primitive_methods[&head] {
                                PrimitiveMethod::StringClone | PrimitiveMethod::BuilderClone => {
                                    Rvalue::Use(receiver)
                                }
                                PrimitiveMethod::StringCapacity => Rvalue::StringCapacity(receiver),
                                PrimitiveMethod::ToBuilder => Rvalue::ToBuilder(receiver),
                                PrimitiveMethod::BuilderLength => Rvalue::BuilderLength(receiver),
                                PrimitiveMethod::BuilderCapacity => {
                                    Rvalue::BuilderCapacity(receiver)
                                }
                                PrimitiveMethod::BuilderText => Rvalue::BuilderText(receiver),
                                PrimitiveMethod::BuilderNew
                                | PrimitiveMethod::BuilderInsert
                                | PrimitiveMethod::BuilderRemove
                                | PrimitiveMethod::BuilderClear
                                | PrimitiveMethod::StringEdit(_)
                                | PrimitiveMethod::BuilderWrite(_)
                                | PrimitiveMethod::MapNew
                                | PrimitiveMethod::ArrayNew
                                | PrimitiveMethod::Convert(_)
                                | PrimitiveMethod::AtomicNew
                                | PrimitiveMethod::ThreadSpawn
                                | PrimitiveMethod::ThreadJoin
                                | PrimitiveMethod::MutexNew
                                | PrimitiveMethod::GuardView { .. }
                                | PrimitiveMethod::Bytes
                                | PrimitiveMethod::IsValidUtf8
                                | PrimitiveMethod::FromUtf8
                                | PrimitiveMethod::EnvironmentGet
                                | PrimitiveMethod::DurationFrom(_)
                                | PrimitiveMethod::LocalOffset
                                | PrimitiveMethod::Clock(_)
                                | PrimitiveMethod::RandomFillSecure
                                | PrimitiveMethod::RandomSeeded
                                | PrimitiveMethod::RandomNext
                                | PrimitiveMethod::FilePath(_)
                                | PrimitiveMethod::FileOpen
                                | PrimitiveMethod::FileClose
                                | PrimitiveMethod::Stream(_)
                                | PrimitiveMethod::FloatLimit(_)
                                | PrimitiveMethod::IntegerLimit(_)
                                | PrimitiveMethod::ParseRadix(_)
                                | PrimitiveMethod::ParseFloat(_)
                                | PrimitiveMethod::ParseInteger(_) => {
                                    return Err(LoweringError::InvalidAnalysis);
                                }
                                PrimitiveMethod::Atomic(operation, _) => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let arguments = node.children[1..]
                                        .iter()
                                        .map(|&argument| self.value(argument))
                                        .collect::<Result<_, _>>()?;
                                    Rvalue::Atomic(operation, receiver, arguments, result)
                                }
                                PrimitiveMethod::CloneHandle => Rvalue::HandleClone(receiver),
                                PrimitiveMethod::MutexLock => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::MutexLock(receiver, result)
                                }
                                PrimitiveMethod::Checked(op) => {
                                    let Some(Type::Enum(option)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::IntegerChecked(
                                        op,
                                        receiver,
                                        self.value(node.children[1])?,
                                        option,
                                    )
                                }
                                PrimitiveMethod::BitCount(mode) => Rvalue::BitCount(receiver, mode),
                                PrimitiveMethod::SwapBytes => Rvalue::SwapBytes(receiver),
                                PrimitiveMethod::Rotate { left } => Rvalue::Rotate {
                                    value: receiver,
                                    amount: self.value(node.children[1])?,
                                    left,
                                },
                                PrimitiveMethod::Saturating(op) => Rvalue::IntegerSaturating(
                                    op,
                                    receiver,
                                    self.value(node.children[1])?,
                                ),
                                PrimitiveMethod::Wrapping(op) => Rvalue::IntegerWrapping(
                                    op,
                                    receiver,
                                    self.value(node.children[1])?,
                                ),
                                PrimitiveMethod::IsNan => Rvalue::FloatIsNan(receiver),
                                PrimitiveMethod::IsInfinite => Rvalue::FloatIsInfinite(receiver),
                                PrimitiveMethod::IntegerAbs => Rvalue::IntegerAbs(receiver),
                                PrimitiveMethod::Extremum { maximum } => Rvalue::Extremum {
                                    left: receiver,
                                    right: self.value(node.children[1])?,
                                    maximum,
                                },
                                PrimitiveMethod::Clamp => Rvalue::Clamp(
                                    receiver,
                                    self.value(node.children[1])?,
                                    self.value(node.children[2])?,
                                ),
                                PrimitiveMethod::Sign => Rvalue::Sign(receiver),
                                PrimitiveMethod::Abs => Rvalue::FloatAbs(receiver),
                                PrimitiveMethod::IsFinite => Rvalue::FloatIsFinite(receiver),
                                PrimitiveMethod::FloatMath(op) => Rvalue::FloatMath(
                                    receiver,
                                    if op.binary() {
                                        Some(self.value(node.children[1])?)
                                    } else {
                                        None
                                    },
                                    op,
                                ),
                                PrimitiveMethod::FloatRound(mode) => {
                                    Rvalue::FloatRound(receiver, mode)
                                }
                                PrimitiveMethod::IsAscii => Rvalue::CharIsAscii(receiver),
                                PrimitiveMethod::DurationAs(unit) => {
                                    Rvalue::DurationAs(unit, receiver)
                                }
                                PrimitiveMethod::InstantElapsed => {
                                    Rvalue::Clock(nova_types::ClockOp::Elapsed, Some(receiver))
                                }
                                PrimitiveMethod::DurationSince => {
                                    Rvalue::DurationSince(receiver, self.value(node.children[1])?)
                                }
                                PrimitiveMethod::ToRadix => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::IntegerFormat(
                                        receiver,
                                        self.value(node.children[1])?,
                                        result,
                                    )
                                }
                                PrimitiveMethod::ToString => Rvalue::Interpolate(vec![receiver]),
                                method @ (PrimitiveMethod::SumMap { .. }
                                | PrimitiveMethod::SumFilter(_)
                                | PrimitiveMethod::SumOkOr
                                | PrimitiveMethod::SumToOption { .. }) => {
                                    self.lower_sum_transform(id, receiver, method)?;
                                    continue;
                                }
                                method @ (PrimitiveMethod::SumDefault { .. }
                                | PrimitiveMethod::SumExtract { .. }) => {
                                    self.lower_sum_extraction(id, receiver, method)?;
                                    continue;
                                }
                                PrimitiveMethod::SumIsVariant(variant) => {
                                    Rvalue::SumIsVariant(receiver, variant)
                                }
                                PrimitiveMethod::ScalarLength => {
                                    Rvalue::StringScalarLength(receiver)
                                }
                                PrimitiveMethod::GraphemeLength => {
                                    Rvalue::StringGraphemeLength(receiver)
                                }
                                PrimitiveMethod::ByteLength => Rvalue::StringByteLength(receiver),
                                method @ (PrimitiveMethod::Split
                                | PrimitiveMethod::Lines
                                | PrimitiveMethod::ToUtf8
                                | PrimitiveMethod::Chars) => {
                                    let Some(Type::Array(element)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    match method {
                                        PrimitiveMethod::Split => Rvalue::StringSplit(
                                            receiver,
                                            Some(self.value(node.children[1])?),
                                            element,
                                        ),
                                        PrimitiveMethod::Lines => {
                                            Rvalue::StringSplit(receiver, None, element)
                                        }
                                        PrimitiveMethod::ToUtf8 => {
                                            Rvalue::StringToUtf8(receiver, element)
                                        }
                                        _ => Rvalue::StringChars(receiver, element),
                                    }
                                }
                                PrimitiveMethod::Transform(kind) => {
                                    Rvalue::StringTransform(receiver, kind)
                                }
                                PrimitiveMethod::IsBlank => Rvalue::StringIsBlank(receiver),
                                PrimitiveMethod::IsEmpty => Rvalue::StringIsEmpty(receiver),
                                PrimitiveMethod::StringFormat(_) => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::StringFormat(
                                        receiver,
                                        self.value(node.children[1])?,
                                        result,
                                    )
                                }
                                PrimitiveMethod::StringJoin(_) => {
                                    Rvalue::StringJoin(receiver, self.value(node.children[1])?)
                                }
                                PrimitiveMethod::Pad { left } => {
                                    let width = self.value(node.children[1])?;
                                    let fill = if let Some(&id) = node.children.get(2) {
                                        self.value(id)?
                                    } else {
                                        Operand::Constant(Constant::Char(' '))
                                    };
                                    Rvalue::StringPad(receiver, width, fill, left)
                                }
                                PrimitiveMethod::Repeat => {
                                    Rvalue::StringRepeat(receiver, self.value(node.children[1])?)
                                }
                                PrimitiveMethod::Replace { first } => Rvalue::StringReplace(
                                    receiver,
                                    self.value(node.children[1])?,
                                    self.value(node.children[2])?,
                                    first,
                                ),
                                PrimitiveMethod::StringCount => {
                                    Rvalue::StringCount(receiver, self.value(node.children[1])?)
                                }
                                PrimitiveMethod::SplitOnce => {
                                    let Some(Type::Enum(option)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::StringSplitOnce(
                                        receiver,
                                        self.value(node.children[1])?,
                                        option,
                                    )
                                }
                                PrimitiveMethod::StringIndex { last } => {
                                    let Some(Type::Enum(option)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::StringIndex(
                                        receiver,
                                        self.value(node.children[1])?,
                                        last,
                                        option,
                                    )
                                }
                                PrimitiveMethod::Search(kind) => Rvalue::StringSearch(
                                    receiver,
                                    self.value(node.children[1])?,
                                    kind,
                                ),
                                PrimitiveMethod::Concat => Rvalue::Interpolate(vec![
                                    receiver,
                                    self.value(node.children[1])?,
                                ]),
                                PrimitiveMethod::ScalarAt => {
                                    let Some(Type::Enum(option)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::StringScalarAt(
                                        receiver,
                                        self.value(node.children[1])?,
                                        option,
                                    )
                                }
                                method @ (PrimitiveMethod::SliceScalars { .. }
                                | PrimitiveMethod::SliceBytes) => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let first = self.value(node.children[1])?;
                                    let second = self.value(node.children[2])?;
                                    if let PrimitiveMethod::SliceScalars { by_count } = method {
                                        Rvalue::StringSliceScalars(
                                            receiver, first, second, result, by_count,
                                        )
                                    } else {
                                        Rvalue::StringSliceBytes(receiver, first, second, result)
                                    }
                                }
                                operation @ (PrimitiveMethod::FileRead(_)
                                | PrimitiveMethod::FileWrite(_)
                                | PrimitiveMethod::FileCursor(_)
                                | PrimitiveMethod::FileFlush) => {
                                    let Some(Type::Enum(result)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    match operation {
                                        PrimitiveMethod::FileRead(_) => Rvalue::FileRead(
                                            receiver,
                                            self.value(node.children[1])?,
                                            result,
                                        ),
                                        PrimitiveMethod::FileWrite(_) => Rvalue::FileWrite(
                                            receiver,
                                            self.value(node.children[1])?,
                                            result,
                                        ),
                                        PrimitiveMethod::FileCursor(op) => Rvalue::FileCursor(
                                            op,
                                            receiver,
                                            node.children
                                                .get(1)
                                                .map(|&x| self.value(x))
                                                .transpose()?,
                                            result,
                                        ),
                                        PrimitiveMethod::FileFlush => {
                                            Rvalue::FileFlush(receiver, result)
                                        }
                                        _ => return Err(LoweringError::InvalidAnalysis),
                                    }
                                }
                            }
                        }
                        HirKind::Call if self.checked.foreign_calls.contains_key(&id) => {
                            let callbacks = &self.checked.foreign_calls[&id].callbacks;
                            Rvalue::ForeignCall(
                                id,
                                node.children[1..]
                                    .iter()
                                    .enumerate()
                                    .filter(|(index, _)| !callbacks.contains_key(index))
                                    .map(|(_, &child)| self.value(child))
                                    .collect::<Result<_, _>>()?,
                            )
                        }
                        HirKind::Call
                            if self.checked.shared_methods[node.children[0].0].is_some() =>
                        {
                            let head = node.children[0];
                            let method = self.checked.shared_methods[head.0].unwrap();
                            let output = self
                                .checked
                                .types
                                .get(self.checked.type_table[id.0])
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            if method == SharedMethod::New {
                                let Type::Shared(payload) = output else {
                                    return Err(LoweringError::InvalidAnalysis);
                                };
                                Rvalue::SharedNew(payload, self.value(node.children[1])?)
                            } else {
                                let receiver = self.value(self.hir.nodes()[head.0].children[0])?;
                                match method {
                                    SharedMethod::Clone => Rvalue::HandleClone(receiver),
                                    SharedMethod::Downgrade => Rvalue::Downgrade(receiver),
                                    SharedMethod::Upgrade => {
                                        let Type::Enum(option) = output else {
                                            return Err(LoweringError::InvalidAnalysis);
                                        };
                                        Rvalue::Upgrade(receiver, option)
                                    }
                                    SharedMethod::Get => Rvalue::SharedGet(receiver),
                                    SharedMethod::New => unreachable!(),
                                }
                            }
                        }
                        HirKind::Call
                            if self.checked.array_methods[node.children[0].0].is_some() =>
                        {
                            let receiver = self.hir.nodes()[node.children[0].0].children[0];
                            match self.checked.array_methods[node.children[0].0].unwrap() {
                                method @ (ArrayMethod::AsReadOnlySpan | ArrayMethod::AsSpan) => {
                                    let (_, def) = local_source(self.hir, self.resolved, receiver)
                                        .ok_or(LoweringError::InvalidAnalysis)?;
                                    let owner = *self
                                        .declarations
                                        .get(&def.0)
                                        .ok_or(LoweringError::InvalidAnalysis)?;
                                    if method == ArrayMethod::AsSpan {
                                        Rvalue::BorrowArrayMut(Place(owner))
                                    } else {
                                        Rvalue::BorrowArray(Place(owner))
                                    }
                                }
                                method @ (ArrayMethod::First
                                | ArrayMethod::Find
                                | ArrayMethod::FindLast
                                | ArrayMethod::Last
                                | ArrayMethod::Get
                                | ArrayMethod::GetChange) => {
                                    let Some(Type::Enum(option)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let index = match method {
                                        ArrayMethod::First => {
                                            SpanIndex::At(Operand::Constant(Constant::Int32(0)))
                                        }
                                        ArrayMethod::Find | ArrayMethod::FindLast => {
                                            SpanIndex::Find {
                                                predicate: self.value(node.children[1])?,
                                                reverse: method == ArrayMethod::FindLast,
                                            }
                                        }
                                        ArrayMethod::Last => SpanIndex::Last,
                                        _ => SpanIndex::At(self.value(node.children[1])?),
                                    };
                                    Rvalue::SpanGet(self.value(receiver)?, index, option)
                                }
                                method @ (ArrayMethod::ReadAt | ArrayMethod::ChangeAt) => {
                                    Rvalue::SpanAt(
                                        self.value(receiver)?,
                                        self.value(node.children[1])?,
                                        method == ArrayMethod::ChangeAt,
                                    )
                                }
                                ArrayMethod::SplitAt => {
                                    let Type::Tuple(pair) = self
                                        .checked
                                        .types
                                        .get(self.checked.type_table[id.0])
                                        .ok_or(LoweringError::InvalidAnalysis)?
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::SpanSplit(
                                        self.value(receiver)?,
                                        self.value(node.children[1])?,
                                        pair,
                                    )
                                }
                                ArrayMethod::CopyTo => {
                                    let arg = self.hir.ungroup(node.children[1]);
                                    let dest = if matches!(
                                        self.hir.nodes()[arg.0].kind,
                                        HirKind::Change { .. }
                                    ) {
                                        let target =
                                            self.hir.ungroup(self.hir.nodes()[arg.0].children[0]);
                                        let (_, def) =
                                            local_source(self.hir, self.resolved, target)
                                                .ok_or(LoweringError::InvalidAnalysis)?;
                                        Place(
                                            *self
                                                .declarations
                                                .get(&def.0)
                                                .ok_or(LoweringError::InvalidAnalysis)?,
                                        )
                                    } else {
                                        let Operand::Place(place) = self.value(arg)? else {
                                            return Err(LoweringError::InvalidAnalysis);
                                        };
                                        place
                                    };
                                    Rvalue::ArrayCopyTo(self.value(receiver)?, dest)
                                }
                                ArrayMethod::Iter => Rvalue::SpanIter(self.value(receiver)?),
                                method @ (ArrayMethod::Take | ArrayMethod::Skip) => {
                                    Rvalue::SpanWindow(
                                        self.value(receiver)?,
                                        self.value(node.children[1])?,
                                        if method == ArrayMethod::Take {
                                            WindowKind::Take
                                        } else {
                                            WindowKind::Skip
                                        },
                                    )
                                }
                                ArrayMethod::Slice => Rvalue::SpanSlice(
                                    self.value(receiver)?,
                                    self.value(node.children[1])?,
                                    self.value(node.children[2])?,
                                ),
                                ArrayMethod::Clone => Rvalue::Use(self.value(receiver)?),
                                method @ (ArrayMethod::Enumerate | ArrayMethod::Zip) => {
                                    let Some(Type::Array(output)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let right = if method == ArrayMethod::Zip {
                                        Some(self.value(node.children[1])?)
                                    } else {
                                        None
                                    };
                                    Rvalue::CollectionPairs(self.value(receiver)?, right, output)
                                }
                                ArrayMethod::Map => {
                                    let Some(Type::Array(output)) =
                                        self.checked.types.get(self.checked.type_table[id.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    Rvalue::CollectionMap(
                                        self.value(receiver)?,
                                        self.value(node.children[1])?,
                                        output,
                                    )
                                }
                                method @ (ArrayMethod::Fold | ArrayMethod::Reduce) => {
                                    let (seed, option) = if method == ArrayMethod::Fold {
                                        (Some(self.value(node.children[1])?), None)
                                    } else {
                                        let Some(Type::Enum(option)) =
                                            self.checked.types.get(self.checked.type_table[id.0])
                                        else {
                                            return Err(LoweringError::InvalidAnalysis);
                                        };
                                        (None, Some(option))
                                    };
                                    Rvalue::CollectionFold {
                                        source: self.value(receiver)?,
                                        seed,
                                        callback: self.value(
                                            *node
                                                .children
                                                .last()
                                                .ok_or(LoweringError::InvalidAnalysis)?,
                                        )?,
                                        option,
                                    }
                                }
                                method @ (ArrayMethod::Any
                                | ArrayMethod::All
                                | ArrayMethod::Filter
                                | ArrayMethod::Count) => Rvalue::CollectionPredicate(
                                    self.value(receiver)?,
                                    self.value(node.children[1])?,
                                    match method {
                                        ArrayMethod::Any => PredicateMode::Any,
                                        ArrayMethod::All => PredicateMode::All,
                                        ArrayMethod::Filter => PredicateMode::Filter,
                                        _ => PredicateMode::Count,
                                    },
                                ),
                                ArrayMethod::ForEach => Rvalue::ForEach(
                                    self.value(receiver)?,
                                    self.value(node.children[1])?,
                                    self.hir
                                        .visitor_fields(id)
                                        .unwrap_or_default()
                                        .iter()
                                        .map(|field| {
                                            let def = self.resolved.declaration_ids[field.0]
                                                .ok_or(LoweringError::InvalidAnalysis)?;
                                            self.declarations
                                                .get(&def.0)
                                                .copied()
                                                .ok_or(LoweringError::InvalidAnalysis)
                                        })
                                        .collect::<Result<Vec<_>, _>>()?,
                                ),
                                ArrayMethod::MapLength => Rvalue::MapLength(self.value(receiver)?),
                                method @ (ArrayMethod::Contains
                                | ArrayMethod::IndexOf
                                | ArrayMethod::BinarySearch
                                | ArrayMethod::LastIndexOf) => {
                                    let option =
                                        match self.checked.types.get(self.checked.type_table[id.0])
                                        {
                                            Some(Type::Bool) => None,
                                            Some(Type::Enum(e)) => Some(e),
                                            _ => return Err(LoweringError::InvalidAnalysis),
                                        };
                                    Rvalue::CollectionSearch(
                                        self.value(receiver)?,
                                        self.value(node.children[1])?,
                                        match method {
                                            ArrayMethod::BinarySearch => SearchMode::Binary,
                                            ArrayMethod::LastIndexOf => SearchMode::Last,
                                            _ => SearchMode::First,
                                        },
                                        option,
                                    )
                                }
                                method @ (ArrayMethod::Length | ArrayMethod::IsEmpty)
                                    if matches!(
                                        self.checked.types.get(self.checked.type_table[receiver.0]),
                                        Some(Type::Tuple(_))
                                    ) =>
                                {
                                    let Some(Type::Tuple(sid)) =
                                        self.checked.types.get(self.checked.type_table[receiver.0])
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let n = self.checked.structs[&sid].fields.len();
                                    Rvalue::Use(match method {
                                        ArrayMethod::Length => {
                                            Operand::Constant(Constant::Integer(
                                                nova_types::IntegerValue::new(
                                                    nova_types::IntKind::U64,
                                                    n as i128,
                                                )
                                                .unwrap(),
                                            ))
                                        }
                                        ArrayMethod::IsEmpty => {
                                            Operand::Constant(Constant::Bool(n == 0))
                                        }
                                        _ => unreachable!(),
                                    })
                                }
                                ArrayMethod::IsEmpty => {
                                    Rvalue::CollectionIsEmpty(self.value(receiver)?)
                                }
                                ArrayMethod::Length => Rvalue::ArrayLength(self.value(receiver)?),
                                ArrayMethod::Capacity => {
                                    Rvalue::ArrayCapacity(self.value(receiver)?)
                                }
                                method @ (ArrayMethod::MapInsert
                                | ArrayMethod::MapRemove
                                | ArrayMethod::Fill
                                | ArrayMethod::Sort
                                | ArrayMethod::Reverse
                                | ArrayMethod::Swap
                                | ArrayMethod::Clear
                                | ArrayMethod::Retain
                                | ArrayMethod::Extend
                                | ArrayMethod::InsertRange
                                | ArrayMethod::ShrinkToFit
                                | ArrayMethod::Resize
                                | ArrayMethod::Insert
                                | ArrayMethod::Remove
                                | ArrayMethod::RemoveRange
                                | ArrayMethod::Set
                                | ArrayMethod::Push
                                | ArrayMethod::Reserve
                                | ArrayMethod::RemoveAt
                                | ArrayMethod::SwapRemove
                                | ArrayMethod::Pop) => {
                                    let Some(Resolution::Definition(definition)) =
                                        self.resolved.references[receiver.0]
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let place = Place(
                                        *self
                                            .declarations
                                            .get(&definition.0)
                                            .ok_or(LoweringError::InvalidAnalysis)?,
                                    );
                                    if method == ArrayMethod::Retain {
                                        let callback = self.value(node.children[1])?;
                                        let destination = Place(self.local(id, None)?);
                                        self.assign(
                                            destination,
                                            Rvalue::ArrayRetain(place, callback),
                                            id,
                                        )?;
                                        self.values[id.0] = Some(Operand::Constant(Constant::Unit));
                                        continue;
                                    }
                                    if method == ArrayMethod::Remove {
                                        let needle = self.value(node.children[1])?;
                                        let destination = Place(self.local(id, None)?);
                                        self.assign(
                                            destination,
                                            Rvalue::CollectionSearch(
                                                Operand::Place(place),
                                                needle,
                                                SearchMode::RemoveFirst,
                                                None,
                                            ),
                                            id,
                                        )?;
                                        self.values[id.0] = Some(Operand::Place(destination));
                                        continue;
                                    }
                                    if matches!(
                                        method,
                                        ArrayMethod::InsertRange | ArrayMethod::Extend
                                    ) {
                                        let src = self.value(
                                            *node
                                                .children
                                                .last()
                                                .ok_or(LoweringError::InvalidAnalysis)?,
                                        )?;
                                        let index = if method == ArrayMethod::InsertRange {
                                            Some(self.value(node.children[1])?)
                                        } else {
                                            None
                                        };
                                        let destination = Place(self.local(id, None)?);
                                        self.assign(
                                            destination,
                                            Rvalue::ArrayInsertRange(src, place, index),
                                            id,
                                        )?;
                                        self.values[id.0] = Some(Operand::Place(destination));
                                        continue;
                                    }
                                    if matches!(
                                        method,
                                        ArrayMethod::Sort
                                            | ArrayMethod::Fill
                                            | ArrayMethod::Reverse
                                    ) {
                                        let edit = if method == ArrayMethod::Sort {
                                            Rvalue::ArraySort(place)
                                        } else if method == ArrayMethod::Fill {
                                            Rvalue::ArrayFill(place, self.value(node.children[1])?)
                                        } else {
                                            Rvalue::ArrayReverse(place)
                                        };
                                        self.assign(place, edit, id)?;
                                        self.values[id.0] = Some(Operand::Constant(Constant::Unit));
                                        continue;
                                    }
                                    if matches!(
                                        method,
                                        ArrayMethod::Clear | ArrayMethod::ShrinkToFit
                                    ) {
                                        let edit = if method == ArrayMethod::Clear {
                                            Rvalue::ArrayClear(place)
                                        } else {
                                            Rvalue::ArrayShrink(place)
                                        };
                                        self.assign(place, edit, id)?;
                                        self.values[id.0] = Some(Operand::Constant(Constant::Unit));
                                        continue;
                                    }
                                    if matches!(
                                        method,
                                        ArrayMethod::Resize
                                            | ArrayMethod::Insert
                                            | ArrayMethod::RemoveRange
                                            | ArrayMethod::Set
                                            | ArrayMethod::Swap
                                    ) {
                                        let make = match method {
                                            ArrayMethod::Resize => Rvalue::ArrayResize,
                                            ArrayMethod::Insert => Rvalue::ArrayInsert,
                                            ArrayMethod::RemoveRange => Rvalue::ArrayRemoveRange,
                                            ArrayMethod::Set => Rvalue::ArraySet,
                                            _ => Rvalue::ArraySwap,
                                        };
                                        let destination = Place(self.local(id, None)?);
                                        self.assign(
                                            destination,
                                            make(
                                                place,
                                                self.value(node.children[1])?,
                                                self.value(node.children[2])?,
                                            ),
                                            id,
                                        )?;
                                        self.values[id.0] = Some(Operand::Place(destination));
                                        continue;
                                    }
                                    if matches!(
                                        method,
                                        ArrayMethod::Pop
                                            | ArrayMethod::RemoveAt
                                            | ArrayMethod::SwapRemove
                                            | ArrayMethod::MapInsert
                                            | ArrayMethod::MapRemove
                                    ) {
                                        let Some(Type::Enum(option)) =
                                            self.checked.types.get(self.checked.type_table[id.0])
                                        else {
                                            return Err(LoweringError::InvalidAnalysis);
                                        };
                                        let destination = Place(self.local(id, None)?);
                                        self.assign(
                                            destination,
                                            if method == ArrayMethod::Pop {
                                                Rvalue::ArrayPop(place, option)
                                            } else if matches!(
                                                method,
                                                ArrayMethod::RemoveAt | ArrayMethod::SwapRemove
                                            ) {
                                                Rvalue::ArrayRemove(
                                                    place,
                                                    self.value(node.children[1])?,
                                                    method == ArrayMethod::SwapRemove,
                                                    option,
                                                )
                                            } else {
                                                Rvalue::MapUpdate(
                                                    place,
                                                    self.value(node.children[1])?,
                                                    node.children
                                                        .get(2)
                                                        .map(|&arg| self.value(arg))
                                                        .transpose()?,
                                                    option,
                                                )
                                            },
                                            id,
                                        )?;
                                        self.values[id.0] = Some(Operand::Place(destination));
                                        continue;
                                    }
                                    let argument = self.value(node.children[1])?;
                                    let value = if method == ArrayMethod::Push {
                                        Rvalue::ArrayPush(place, argument)
                                    } else {
                                        Rvalue::ArrayReserve(place, argument)
                                    };
                                    self.assign(place, value, id)?;
                                    self.values[id.0] = Some(Operand::Constant(Constant::Unit));
                                    continue;
                                }
                            }
                        }
                        HirKind::Call if self.checked.variants[id.0].is_some() => Rvalue::Enum(
                            self.checked.variants[id.0].expect("variant"),
                            node.children[1..]
                                .iter()
                                .map(|&c| self.value(c))
                                .collect::<Result<_, _>>()?,
                        ),
                        HirKind::Call if self.checked.function_pointer_calls.contains_key(&id) => {
                            let signature = self.checked.function_pointer_calls[&id];
                            let Operand::Place(pointer) = self.value(node.children[0])? else {
                                return Err(LoweringError::InvalidAnalysis);
                            };
                            let arguments = node.children[1..]
                                .iter()
                                .map(|&child| self.value(child))
                                .collect::<Result<_, _>>()?;
                            let destination = Place(self.local(id, None)?);
                            let target = self.block();
                            self.end(
                                TerminatorKind::Call {
                                    callee: CallTarget::Indirect { pointer, signature },
                                    arguments,
                                    destination,
                                    target,
                                },
                                id,
                            )?;
                            self.current = Some(target);
                            self.values[id.0] = Some(Operand::Place(destination));
                            continue;
                        }
                        HirKind::Call => {
                            let definition =
                                self.checked.calls[id.0].ok_or(LoweringError::InvalidAnalysis)?;
                            let def = &self.resolved.definitions[definition.0];
                            if def.name == "sourceLocation" {
                                if let Some(location) = def
                                    .span
                                    .and_then(|span| self.hir.debug_location(span, node.span))
                                {
                                    self.values[id.0] = Some(Operand::Constant(Constant::String(
                                        location.to_owned(),
                                    )));
                                    continue;
                                }
                            }
                            if matches!(
                                self.resolved.definitions[definition.0].kind,
                                DefinitionKind::Struct(_)
                            ) {
                                let mut fields = node.children[1..]
                                    .iter()
                                    .map(|&c| self.value(c))
                                    .collect::<Result<Vec<_>, _>>()?;
                                if let Some(mapping) = &self.checked.named_constructors[id.0] {
                                    let mut slots = vec![None; fields.len()];
                                    for (field, value) in mapping.fields.iter().zip(fields) {
                                        slots[field.index] = Some(value);
                                    }
                                    fields = slots
                                        .into_iter()
                                        .map(|v| v.ok_or(LoweringError::InvalidAnalysis))
                                        .collect::<Result<_, _>>()?;
                                }
                                let value = Rvalue::Aggregate(StructId(definition.0), fields);
                                let dest = Place(self.local(id, None)?);
                                self.assign(dest, value, id)?;
                                if let Some(mapping) = &self.checked.named_constructors[id.0] {
                                    let block =
                                        self.current.ok_or(LoweringError::InvalidAnalysis)?;
                                    let at = self.body.blocks[block.0].statements.len() - 1;
                                    self.named_constructors.push(NamedConstructorCertificate {
                                        mapping: mapping.clone(),
                                        source: self.sources[id.0],
                                        block,
                                        at,
                                        aggregate: self.body.blocks[block.0].statements[at].clone(),
                                        snapshots: self
                                            .named_snapshots
                                            .remove(&id.0)
                                            .unwrap_or_default(),
                                    });
                                }
                                self.values[id.0] = Some(Operand::Place(dest));
                                continue;
                            }
                            let callee = *self
                                .callees
                                .get(&definition.0)
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let mut arguments = node.children[1..]
                                .iter()
                                .map(|&c| self.value(c))
                                .collect::<Result<Vec<_>, _>>()?;
                            if matches!(
                                self.resolved.definitions[definition.0].kind,
                                DefinitionKind::BuiltinOutput
                            ) && !matches!(
                                self.resolved.definitions[definition.0].name.as_str(),
                                "flush" | "assert" | "panic"
                            ) {
                                if arguments.is_empty() {
                                    arguments
                                        .push(Operand::Constant(Constant::String(String::new())));
                                } else if self
                                    .checked
                                    .types
                                    .get(self.checked.type_table[node.children[1].0])
                                    != Some(Type::String)
                                {
                                    let text = self.temporary(Type::String, id);
                                    self.assign(text, Rvalue::Interpolate(arguments), id)?;
                                    arguments = vec![Operand::Place(text)];
                                }
                            }
                            let mut default_snapshots = vec![];
                            if let Some(mapping) = self.checked.named_calls[id.0].clone() {
                                let count = self.checked.signatures[definition.0]
                                    .as_ref()
                                    .ok_or(LoweringError::InvalidAnalysis)?
                                    .parameters
                                    .len();
                                let mut slots = vec![None; count];
                                if self.checked.method_callees[node.children[0].0].is_some() {
                                    slots[0] =
                                        Some(self.value(
                                            self.hir.nodes()[node.children[0].0].children[0],
                                        )?);
                                }
                                for (source, &parameter) in mapping.parameters.iter().enumerate() {
                                    slots[parameter] = Some(arguments[source].clone());
                                }
                                for omitted in &mapping.defaults {
                                    let default = self.checked.defaults[omitted.parameter.0]
                                        .as_ref()
                                        .ok_or(LoweringError::InvalidAnalysis)?
                                        .clone();
                                    let nova_typecheck::ConstEvaluation::Value { value, .. } =
                                        &default.evaluation
                                    else {
                                        return Err(LoweringError::InvalidAnalysis);
                                    };
                                    let constant = Constant::from_const(value);
                                    let snapshot =
                                        self.temporary(constant.ty(), omitted.initializer);
                                    self.assign(
                                        snapshot,
                                        Rvalue::Use(Operand::Constant(constant)),
                                        omitted.initializer,
                                    )?;
                                    let block =
                                        self.current.ok_or(LoweringError::InvalidAnalysis)?;
                                    let at = self.body.blocks[block.0].statements.len() - 1;
                                    default_snapshots.push((
                                        default,
                                        block,
                                        at,
                                        self.body.blocks[block.0].statements[at].clone(),
                                    ));
                                    slots[omitted.index] = Some(Operand::Place(snapshot));
                                }
                                arguments = slots
                                    .into_iter()
                                    .map(|slot| slot.ok_or(LoweringError::InvalidAnalysis))
                                    .collect::<Result<Vec<_>, _>>()?;
                            }
                            let destination = Place(self.local(id, None)?);
                            if self.defer_site == Some(id) {
                                self.defer_site = None;
                                // A unique unit slot records the call's position among lexical drops.
                                self.deferred.insert(
                                    destination.0,
                                    (id, CallTarget::Direct(callee), arguments),
                                );
                                self.scoped_owners.push(destination);
                                continue;
                            }
                            let source_block =
                                self.current.ok_or(LoweringError::InvalidAnalysis)?;
                            let target = self.block();
                            self.end(
                                TerminatorKind::Call {
                                    callee: CallTarget::Direct(callee),
                                    arguments,
                                    destination,
                                    target,
                                },
                                id,
                            )?;
                            if let Some(mapping) = &self.checked.named_calls[id.0] {
                                self.named_calls.push(NamedCallCertificate {
                                    mapping: {
                                        let mut mapping = mapping.clone();
                                        if self.checked.method_callees[node.children[0].0].is_some()
                                        {
                                            mapping.arguments.insert(
                                                0,
                                                self.hir.nodes()[node.children[0].0].children[0],
                                            );
                                            mapping.parameters.insert(0, 0);
                                        }
                                        mapping
                                    },
                                    defaults: default_snapshots,
                                    source: self.sources[id.0],
                                    block: source_block,
                                    call: self.body.blocks[source_block.0]
                                        .terminator
                                        .clone()
                                        .ok_or(LoweringError::InvalidAnalysis)?,
                                    snapshots: self
                                        .named_snapshots
                                        .remove(&id.0)
                                        .unwrap_or_default(),
                                });
                            }
                            self.current = Some(target);
                            self.values[id.0] = Some(Operand::Place(destination));
                            continue;
                        }
                        _ => return Err(LoweringError::InvalidAnalysis),
                    };
                    let destination = Place(self.local(id, None)?);
                    self.assign(destination, value, id)?;
                    self.values[id.0] = Some(Operand::Place(destination));
                }
                Work::Binding(id) => {
                    let definition = self.resolved.declaration_ids[id.0]
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let local = self.local(id, Some(definition))?;
                    let initializer = *self.hir.nodes()[id.0]
                        .children
                        .last()
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    if let Some((source, def)) =
                        implicit_move(self.hir, self.resolved, self.checked, id)
                    {
                        let origin = *self
                            .declarations
                            .get(&def.0)
                            .ok_or(LoweringError::InvalidAnalysis)?;
                        self.assign(Place(local), Rvalue::Take(Place(origin)), source)?;
                    } else {
                        let value = if let ConstEvaluation::Value { value, .. } =
                            &self.checked.const_values[definition.0]
                        {
                            Operand::Constant(Constant::from_const(value))
                        } else {
                            self.value(initializer)?
                        };
                        self.assign(Place(local), self.storage_value(value), id)?;
                    }
                    self.declarations.insert(definition.0, local);
                }
                Work::Return(id) => {
                    if self.initializer.is_some() && self.hir.nodes()[id.0].children.is_empty() {
                        self.finish_initializer(id)?;
                        continue;
                    }
                    let value = match self.hir.nodes()[id.0].children.first() {
                        Some(&child) => self.value(child)?,
                        None => Operand::Constant(Constant::Unit),
                    };
                    self.end(TerminatorKind::Return(value), id)?;
                }
                Work::If(id) => {
                    // Both branches preserve the enclosing lexical loop stack.
                    let node = &self.hir.nodes()[id.0];
                    let then_block = self.block();
                    let otherwise = self.block();
                    let join = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: self.value(node.children[0])?,
                            then_block,
                            else_block: otherwise,
                        },
                        id,
                    )?;
                    self.current = Some(then_block);
                    work.push(Work::AfterThen {
                        id,
                        otherwise,
                        join,
                    });
                    work.push(Work::Statement(node.children[1]));
                }
                Work::Assignment(id) => {
                    let children = &self.hir.nodes()[id.0].children;
                    let (root, mut path) = self.place_path(children[0])?;
                    let index_count = path
                        .iter()
                        .filter(|step| matches!(step, PlaceProjection::Index(..)))
                        .count();
                    if let Some((source, def)) =
                        implicit_move(self.hir, self.resolved, self.checked, id)
                    {
                        let origin = *self
                            .declarations
                            .get(&def.0)
                            .ok_or(LoweringError::InvalidAnalysis)?;
                        self.assign(root, Rvalue::Take(Place(origin)), source)?;
                        continue;
                    }
                    let mut rhs =
                        if let HirKind::Step { increment, postfix } = self.hir.nodes()[id.0].kind {
                            let target = children[0];
                            let old = self.value(target)?;
                            let ty = self
                                .checked
                                .types
                                .get(self.checked.type_table[target.0])
                                .ok_or(LoweringError::InvalidAnalysis)?;
                            let kind = ty.integer().ok_or(LoweringError::InvalidAnalysis)?;
                            let one = Constant::from_integer(
                                IntegerValue::new(kind, 1).ok_or(LoweringError::InvalidAnalysis)?,
                            );
                            let op = if increment {
                                Symbol::Plus
                            } else {
                                Symbol::Minus
                            };
                            let result = self.temporary(ty, id);
                            self.assign(
                                result,
                                Rvalue::Binary(op, old.clone(), Operand::Constant(one)),
                                id,
                            )?;
                            self.values[id.0] =
                                Some(if postfix { old } else { Operand::Place(result) });
                            Operand::Place(result)
                        } else {
                            self.value(children[1])?
                        };
                    if self.hir.nodes()[id.0].kind == HirKind::FillNone {
                        let ty = self
                            .checked
                            .types
                            .get(self.checked.type_table[children[0].0])
                            .ok_or(LoweringError::InvalidAnalysis)?;
                        let Type::Enum(enumeration) = ty else {
                            return Err(LoweringError::InvalidAnalysis);
                        };
                        let result = self.temporary(ty, id);
                        self.assign(
                            result,
                            Rvalue::Enum(
                                nova_types::VariantId {
                                    enumeration,
                                    index: 0,
                                },
                                vec![rhs],
                            ),
                            id,
                        )?;
                        rhs = Operand::Place(result);
                    }
                    if let HirKind::CompoundAssignment(op) = self.hir.nodes()[id.0].kind {
                        let target = children[0];
                        let ty = self
                            .checked
                            .types
                            .get(self.checked.type_table[target.0])
                            .ok_or(LoweringError::InvalidAnalysis)?;
                        if ty == Type::String && path.is_empty() {
                            let edit = if self
                                .checked
                                .types
                                .get(self.checked.type_table[children[1].0])
                                == Some(Type::Char)
                            {
                                nova_types::StringEdit::AppendChar
                            } else {
                                nova_types::StringEdit::Append
                            };
                            let dest = self.temporary(Type::Bool, id);
                            self.assign(dest, Rvalue::StringEdit(root, edit, vec![rhs]), id)?;
                            continue;
                        }
                        let result = self.temporary(ty, id);
                        let update = if ty == Type::String {
                            Rvalue::Interpolate(vec![self.value(target)?, rhs])
                        } else {
                            Rvalue::Binary(op, self.value(target)?, rhs)
                        };
                        self.assign(result, update, id)?;
                        rhs = Operand::Place(result);
                    }
                    let value = if path.is_empty() {
                        self.storage_value(rhs)
                    } else if index_count == 0
                        && !self.checked.requires_move(self.body.locals[root.0 .0].ty)
                    {
                        let fields = path
                            .into_iter()
                            .filter_map(|step| match step {
                                PlaceProjection::Field(field, _) => Some(field),
                                PlaceProjection::Index(..) => None,
                            })
                            .collect();
                        Rvalue::Update(Operand::Place(root), fields, rhs)
                    } else if index_count != path.len() {
                        Rvalue::UpdatePlace(root, path, rhs)
                    } else if index_count == 1 {
                        let Some(PlaceProjection::Index(index, _)) = path.pop() else {
                            return Err(LoweringError::InvalidAnalysis);
                        };
                        if matches!(self.body.locals[root.0 .0].ty, Type::Span(_)) {
                            Rvalue::WriteSpan(root, index, rhs)
                        } else {
                            Rvalue::ArrayUpdate(root, index, rhs)
                        }
                    } else {
                        let indices = path
                            .into_iter()
                            .filter_map(|step| match step {
                                PlaceProjection::Index(index, source) => Some((index, source)),
                                PlaceProjection::Field(..) => None,
                            })
                            .collect();
                        Rvalue::ArrayUpdatePath(root, indices, rhs)
                    };
                    self.assign(root, value, if index_count == 0 { id } else { children[0] })?;
                }
                Work::RangeStart(id) => {
                    let start = self.hir.nodes()[id.0].children[1];
                    let info = self.checked.ranges[id.0].ok_or(LoweringError::InvalidAnalysis)?;
                    let ty = self
                        .checked
                        .types
                        .get(info.ty)
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let counter = self.temporary(ty, start);
                    if matches!(self.hir.nodes()[id.0].kind, HirKind::ForIter { .. }) {
                        let zero = nova_types::IntegerValue::new(
                            ty.integer().ok_or(LoweringError::InvalidAnalysis)?,
                            0,
                        )
                        .ok_or(LoweringError::InvalidAnalysis)?;
                        self.assign(
                            counter,
                            Rvalue::Use(Operand::Constant(Constant::Integer(zero))),
                            start,
                        )?;
                        work.push(Work::RangeEnd { id, counter });
                        continue;
                    }
                    self.assign(counter, Rvalue::Use(self.value(start)?), start)?;
                    work.push(Work::RangeEnd { id, counter });
                    work.push(Work::Expression(self.hir.nodes()[id.0].children[2]));
                }
                Work::RangeEnd { id, counter } => {
                    let node = &self.hir.nodes()[id.0];
                    let iter = matches!(node.kind, HirKind::ForIter { .. });
                    let inclusive = matches!(
                        node.kind,
                        HirKind::For {
                            inclusive: true,
                            ..
                        }
                    );
                    let info = self.checked.ranges[id.0].ok_or(LoweringError::InvalidAnalysis)?;
                    let ty = self
                        .checked
                        .types
                        .get(info.ty)
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let end = self.temporary(ty, id);
                    let enters = if iter {
                        self.assign(end, Rvalue::ArrayLength(self.value(node.children[1])?), id)?;
                        false
                    } else {
                        let bound = self.value(node.children[2])?;
                        let integer = |operand: &Operand| match operand {
                            Operand::Constant(Constant::Int32(value)) => Some(i128::from(*value)),
                            Operand::Constant(Constant::Integer(value)) => Some(value.value()),
                            _ => None,
                        };
                        let enters = integer(&self.value(node.children[1])?)
                            .zip(integer(&bound))
                            .is_some_and(|(start, end)| start < end || (inclusive && start == end));
                        self.assign(end, Rvalue::Use(bound), node.children[2])?;
                        enters
                    };
                    let header = self.block();
                    let body = self.block();
                    let advance = self.block();
                    let exit = self.block();
                    // With a provably nonempty range the initial edge reaches
                    // the body. Only the backedge needs the runtime guard.
                    self.end(TerminatorKind::Goto(if enters { body } else { header }), id)?;
                    self.current = Some(header);
                    let guard = self.temporary(Type::Bool, id);
                    self.assign(
                        guard,
                        Rvalue::Binary(
                            if inclusive {
                                Symbol::LessEqual
                            } else {
                                Symbol::Less
                            },
                            Operand::Place(counter),
                            Operand::Place(end),
                        ),
                        id,
                    )?;
                    self.end(
                        TerminatorKind::Branch {
                            condition: Operand::Place(guard),
                            then_block: body,
                            else_block: exit,
                        },
                        id,
                    )?;
                    self.current = Some(body);
                    let binder = self.local(node.children[0], Some(info.binder))?;
                    self.declarations.insert(info.binder.0, binder);
                    self.assign(
                        Place(binder),
                        if iter {
                            Rvalue::CheckedIndex(
                                self.value(node.children[1])?,
                                Operand::Place(counter),
                            )
                        } else {
                            Rvalue::Use(Operand::Place(counter))
                        },
                        node.children[0],
                    )?;
                    self.loops.push((advance, exit, self.scoped_owners.len()));
                    work.push(Work::RangeDone {
                        id,
                        counter,
                        end,
                        header,
                        advance,
                        exit,
                    });
                    work.push(Work::Statement(*node.children.last().expect("loop body")));
                }
                Work::RangeDone {
                    id,
                    counter,
                    end,
                    header,
                    advance,
                    exit,
                } => {
                    if self.current.is_some() {
                        self.end(TerminatorKind::Goto(advance), id)?;
                    }
                    if self.loops.pop().map(|(target, exit, _)| (target, exit))
                        != Some((advance, exit))
                    {
                        return Err(LoweringError::InvalidAnalysis);
                    }
                    self.current = Some(advance);
                    if matches!(
                        self.hir.nodes()[id.0].kind,
                        HirKind::For {
                            inclusive: true,
                            ..
                        }
                    ) {
                        let guard = self.temporary(Type::Bool, id);
                        let increment = self.block();
                        self.assign(
                            guard,
                            Rvalue::Binary(
                                Symbol::EqualEqual,
                                Operand::Place(counter),
                                Operand::Place(end),
                            ),
                            id,
                        )?;
                        self.end(
                            TerminatorKind::Branch {
                                condition: Operand::Place(guard),
                                then_block: exit,
                                else_block: increment,
                            },
                            id,
                        )?;
                        self.current = Some(increment);
                    }
                    let ty = self.body.locals[counter.0 .0].ty;
                    let one = Constant::from_const(&nova_types::ConstValue::Integer(
                        nova_types::IntegerValue::new(
                            ty.integer().ok_or(LoweringError::InvalidAnalysis)?,
                            1,
                        )
                        .ok_or(LoweringError::InvalidAnalysis)?,
                    ));
                    self.assign(
                        counter,
                        Rvalue::Binary(
                            Symbol::Plus,
                            Operand::Place(counter),
                            Operand::Constant(one),
                        ),
                        id,
                    )?;
                    self.end(TerminatorKind::Goto(header), id)?;
                    self.current = Some(exit);
                }
                Work::While {
                    id,
                    condition,
                    body,
                    exit,
                } => {
                    let children = &self.hir.nodes()[id.0].children;
                    self.end(
                        TerminatorKind::Branch {
                            condition: self.value(children[0])?,
                            then_block: body,
                            else_block: exit,
                        },
                        id,
                    )?;
                    self.loops.push((condition, exit, self.scoped_owners.len()));
                    self.current = Some(body);
                    work.push(Work::AfterLoop {
                        id,
                        condition,
                        exit,
                    });
                    work.push(Work::Statement(children[1]));
                }
                Work::AfterLoop {
                    id,
                    condition,
                    exit,
                } => {
                    if self.current.is_some() {
                        self.end(TerminatorKind::Goto(condition), id)?;
                    }
                    if self.loops.pop().map(|(target, exit, _)| (target, exit))
                        != Some((condition, exit))
                    {
                        return Err(LoweringError::InvalidAnalysis);
                    }
                    self.current = Some(exit);
                }
                Work::AfterThen {
                    id,
                    otherwise,
                    join,
                } => {
                    let then_falls = self.current.is_some();
                    if then_falls {
                        self.end(TerminatorKind::Goto(join), id)?;
                    }
                    self.current = Some(otherwise);
                    work.push(Work::AfterElse {
                        id,
                        join,
                        then_falls,
                    });
                    if let Some(&child) = self.hir.nodes()[id.0].children.get(2) {
                        work.push(Work::Statement(child));
                    }
                }
                Work::AfterElse {
                    id,
                    join,
                    then_falls,
                } => {
                    let else_falls = self.current.is_some();
                    if else_falls {
                        self.end(TerminatorKind::Goto(join), id)?;
                    }
                    self.current = Some(join);
                    if !then_falls && !else_falls {
                        self.end(TerminatorKind::Unreachable, id)?;
                    }
                }
                Work::SafeField(id) => {
                    self.has_exists = true;
                    let recv = self.hir.nodes()[id.0].children[0];
                    let snapshot = Place(self.local(recv, None)?);
                    let destination = Place(self.local(id, None)?);
                    self.assign(snapshot, Rvalue::Use(self.value(recv)?), recv)?;
                    let Type::Enum(enumeration) = self.body.locals[snapshot.0 .0].ty else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let Type::Enum(output) = self.body.locals[destination.0 .0].ty else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let some = self.block();
                    let none = self.block();
                    let join = self.block();
                    let arms = [some, none]
                        .into_iter()
                        .enumerate()
                        .map(|(index, block)| {
                            (
                                nova_typecheck::MatchPattern::Variant(nova_types::VariantId {
                                    enumeration,
                                    index,
                                }),
                                block,
                            )
                        })
                        .collect();
                    self.end(
                        TerminatorKind::Match {
                            scrutinee: Operand::Place(snapshot),
                            arms,
                        },
                        id,
                    )?;
                    self.current = Some(some);
                    let field =
                        self.checked.projections[id.0].ok_or(LoweringError::InvalidAnalysis)?;
                    let payload = self.temporary(Type::Struct(field.structure), id);
                    self.assign(
                        payload,
                        Rvalue::EnumPayload(
                            Operand::Place(snapshot),
                            nova_types::VariantId {
                                enumeration,
                                index: 0,
                            },
                            0,
                        ),
                        id,
                    )?;
                    let value = self.temporary(self.checked.sums[&output].arguments[0], id);
                    self.assign(value, Rvalue::Project(Operand::Place(payload), field), id)?;
                    self.assign(
                        destination,
                        Rvalue::Enum(
                            nova_types::VariantId {
                                enumeration: output,
                                index: 0,
                            },
                            vec![Operand::Place(value)],
                        ),
                        id,
                    )?;
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(none);
                    self.assign(
                        destination,
                        Rvalue::Enum(
                            nova_types::VariantId {
                                enumeration: output,
                                index: 1,
                            },
                            vec![],
                        ),
                        id,
                    )?;
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(join);
                    self.values[id.0] = Some(Operand::Place(destination));
                }
                Work::DefaultValue(id) => {
                    self.has_nested_match = true;
                    let node = &self.hir.nodes()[id.0];
                    let lhs = node.children[0];
                    let ty = self
                        .checked
                        .types
                        .get(self.checked.type_table[lhs.0])
                        .ok_or(LoweringError::InvalidAnalysis)?;
                    let Type::Enum(enumeration) = ty else {
                        return Err(LoweringError::InvalidAnalysis);
                    };
                    let some = nova_types::VariantId {
                        enumeration,
                        index: 0,
                    };
                    let join = self.block();
                    let fallback = self.block();
                    if node.kind == HirKind::FillNone {
                        let present = self.temporary(Type::Bool, id);
                        self.assign(present, Rvalue::SumIsVariant(self.value(lhs)?, some), id)?;
                        self.end(
                            TerminatorKind::Branch {
                                condition: Operand::Place(present),
                                then_block: join,
                                else_block: fallback,
                            },
                            id,
                        )?;
                        work.push(Work::EndDefault {
                            join,
                            base: self.scoped_owners.len(),
                            id,
                        });
                        work.push(Work::Assignment(id));
                    } else {
                        let snapshot = self.temporary(ty, id);
                        self.assign(snapshot, self.storage_value(self.value(lhs)?), lhs)?;
                        let destination = Place(self.local(id, None)?);
                        let present = self.block();
                        let arms = [present, fallback]
                            .into_iter()
                            .enumerate()
                            .map(|(index, block)| {
                                (
                                    nova_typecheck::MatchPattern::Variant(nova_types::VariantId {
                                        enumeration,
                                        index,
                                    }),
                                    block,
                                )
                            })
                            .collect();
                        self.end(
                            TerminatorKind::Match {
                                scrutinee: Operand::Place(snapshot),
                                arms,
                            },
                            id,
                        )?;
                        self.current = Some(present);
                        let value = if self
                            .checked
                            .requires_move(self.body.locals[destination.0 .0].ty)
                        {
                            Rvalue::TakePayload(snapshot, vec![(some, 0)])
                        } else {
                            Rvalue::EnumPayload(Operand::Place(snapshot), some, 0)
                        };
                        self.assign(destination, value, id)?;
                        self.end(TerminatorKind::Goto(join), id)?;
                        work.push(Work::EndChoice {
                            id,
                            destination,
                            join,
                            other: None,
                            base: self.scoped_owners.len(),
                        });
                    }
                    self.current = Some(fallback);
                    work.push(self.owner_expression(node.children[1]));
                }
                Work::EndDefault { join, base, id } => {
                    self.drop_owners_since(base, id)?;
                    self.scoped_owners.truncate(base);
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(join);
                }
                Work::Conditional(id) => {
                    let children = &self.hir.nodes()[id.0].children;
                    let destination = Place(self.local(id, None)?);
                    let then_block = self.block();
                    let else_block = self.block();
                    let join = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: self.value(children[0])?,
                            then_block,
                            else_block,
                        },
                        id,
                    )?;
                    self.current = Some(then_block);
                    work.push(Work::EndChoice {
                        id,
                        destination,
                        join,
                        other: Some(else_block),
                        base: self.scoped_owners.len(),
                    });
                    work.push(self.owner_expression(children[1]));
                }
                Work::EndChoice {
                    id,
                    destination,
                    join,
                    other,
                    base,
                } => {
                    let children = &self.hir.nodes()[id.0].children;
                    let branch = children[if other.is_some() || children.len() == 2 {
                        1
                    } else {
                        2
                    }];
                    self.assign(destination, self.storage_value(self.value(branch)?), branch)?;
                    self.drop_owners_since(base, branch)?;
                    self.scoped_owners.truncate(base);
                    self.end(TerminatorKind::Goto(join), branch)?;
                    if let Some(block) = other {
                        self.current = Some(block);
                        work.push(Work::EndChoice {
                            id,
                            destination,
                            join,
                            other: None,
                            base,
                        });
                        work.push(self.owner_expression(children[2]));
                    } else {
                        self.current = Some(join);
                        self.values[id.0] = Some(Operand::Place(destination));
                    }
                }
                Work::Logical(id) => {
                    let node = &self.hir.nodes()[id.0];
                    let is_and = node.kind == HirKind::Binary(Symbol::AndAnd);
                    let destination = Place(self.local(id, None)?);
                    let rhs = self.block();
                    let short = self.block();
                    let join = self.block();
                    self.end(
                        TerminatorKind::Branch {
                            condition: self.value(node.children[0])?,
                            then_block: if is_and { rhs } else { short },
                            else_block: if is_and { short } else { rhs },
                        },
                        id,
                    )?;
                    self.current = Some(short);
                    self.assign(
                        destination,
                        Rvalue::Use(Operand::Constant(Constant::Bool(!is_and))),
                        id,
                    )?;
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(rhs);
                    work.push(Work::AfterRhs {
                        id,
                        destination,
                        join,
                    });
                    work.push(Work::Expression(node.children[1]));
                }
                Work::AfterRhs {
                    id,
                    destination,
                    join,
                } => {
                    let rhs = self.hir.nodes()[id.0].children[1];
                    self.assign(destination, Rvalue::Use(self.value(rhs)?), id)?;
                    self.end(TerminatorKind::Goto(join), id)?;
                    self.current = Some(join);
                    self.values[id.0] = Some(Operand::Place(destination));
                }
            }
        }
        Ok(())
    }
}

fn debug_query(callee: &Callee, checked: &Checked) -> Result<Option<Constant>, LoweringError> {
    let [ty] = callee.parameters.as_slice() else {
        return Ok(None);
    };
    let Some((op, _)) = callee.name.split_once("$mono") else {
        return Ok(None);
    };
    match op {
        "typeName" => Ok(Some(Constant::String(
            debug_type_name(*ty, checked).ok_or(LoweringError::InvalidAnalysis)?,
        ))),
        "sizeOf" | "alignOf" => {
            let (size, align) = if ty.span_element().is_some() {
                (16, 8)
            } else {
                let field = nova_types::StructField {
                    name: String::new(),
                    ty: *ty,
                    mutable: false,
                };
                let layout = nova_types::struct_layout(&[field], &checked.structs)
                    .map_err(|_| LoweringError::InvalidAnalysis)?;
                (layout.size, layout.align)
            };
            Ok(Some(Constant::Int32(
                if op == "sizeOf" { size } else { align } as i32,
            )))
        }
        _ => Ok(None),
    }
}

fn debug_type_name(ty: Type, checked: &Checked) -> Option<String> {
    let child = |id| debug_type_name(checked.types.get(id)?, checked);
    Some(match ty {
        Type::Int32 => "int".into(),
        Type::StringBuilder | Type::File => format!("{ty:?}"),
        Type::Array(id) => format!("Array<{}>", child(id)?),
        Type::Map(k, v) => format!("Map<{}, {}>", child(k)?, child(v)?),
        Type::Shared(id) => format!("Shared<{}>", child(id)?),
        Type::Weak(id) => format!("Weak<{}>", child(id)?),
        Type::Span(id) => format!("Span<{}>", child(id)?),
        Type::ReadOnlySpan(id) => format!("ReadOnlySpan<{}>", child(id)?),
        Type::RawPointer { .. } => "pointer".into(),
        Type::FunctionPointer(_) => "func".into(),
        Type::Tuple(id) => format!(
            "({})",
            checked
                .structs
                .get(&id)?
                .fields
                .iter()
                .map(|f| debug_type_name(f.ty, checked))
                .collect::<Option<Vec<_>>>()?
                .join(", ")
        ),
        Type::Enum(id) if checked.sums.contains_key(&id) => {
            let key = &checked.sums[&id];
            format!(
                "{:?}<{}>",
                key.family,
                key.arguments
                    .iter()
                    .map(|t| debug_type_name(*t, checked))
                    .collect::<Option<Vec<_>>>()?
                    .join(", ")
            )
        }
        Type::Struct(_) | Type::Enum(_) => checked.structs.get(&ty.aggregate()?)?.name.clone(),
        _ => format!("{ty:?}").to_ascii_lowercase(),
    })
}
