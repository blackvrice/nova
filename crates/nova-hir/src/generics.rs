use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BuiltinType {
    Atomic,
    MemoryOrder,
    AtomicOrderError,
    ThreadHandle,
    ThreadError,
    Mutex,
    Guard,
    MutexError,
    Array,
    FixedArray(usize),
    Map,
    Shared,
    Weak,
    Pointer { mutable: bool },
    ReadOnlySpan,
    Span,
    Option,
    Result,
    BoundaryError,
    Utf8Error,
    ParseError,
    EnvError,
    Instant,
    Duration,
    Timestamp,
    RandomError,
    RandomState,
    File,
    FileMode,
    IoErrorKind,
    IoError,
}

/// Canonical type arguments refer to declaration HIR IDs, not names in the caller's scope.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SpecializationType {
    Primitive(&'static str),
    Nominal(HirId),
    Tuple(Vec<Self>),
    FunctionPointer(Vec<(PassingMode, Self)>, Box<Self>),
    Builtin(BuiltinType, Vec<Self>),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Generics {
    pub(super) templates: BTreeMap<HirId, Vec<(SymbolId, Span)>>,
    pub(super) template_nodes: BTreeSet<HirId>,
    pub(super) constraints: BTreeMap<HirId, HirId>,
    pub(super) instances: BTreeMap<(HirId, Vec<SpecializationType>), HirId>,
    nominal_arguments: BTreeMap<HirId, Vec<HirId>>,
    deferred_implementations: BTreeMap<HirId, Vec<HirId>>,
    targets: BTreeMap<HirId, HirId>,
    sources: BTreeMap<HirId, HirId>,
    instance_ranges: BTreeMap<HirId, (HirId, HirId)>,
}

pub(super) fn validate_header(
    sources: &SourceDatabase,
    arena: &Arena,
    node: &AstNode,
) -> Result<(), LoweringError> {
    let NodeKind::GenericFunction {
        name,
        left_angle,
        right_angle,
        type_parameters,
        ..
    } = node.kind
    else {
        return Err(LoweringError::MalformedAst);
    };
    if !valid_shape(arena, node) {
        return Err(LoweringError::MalformedAst);
    }
    validate_angle_list(
        sources,
        arena,
        node.span,
        name,
        (left_angle, right_angle),
        &node.children[..type_parameters],
    )
}

pub(super) fn validate_angle_list(
    sources: &SourceDatabase,
    arena: &Arena,
    span: Span,
    name: Span,
    (left_angle, right_angle): (Span, Span),
    elements: &[AstNodeId],
) -> Result<(), LoweringError> {
    if elements.is_empty()
        || !inside(span, name)
        || !inside(span, left_angle)
        || !inside(span, right_angle)
        || sources.slice(left_angle)? != "<"
        || sources.slice(right_angle)? != ">"
    {
        return Err(LoweringError::MalformedAst);
    }
    let text = sources.file(span.file())?.text();
    let gap = |a: Span, b: Span, expected: &[&str]| -> Result<bool, LoweringError> {
        Ok(a.file() == b.file()
            && a.end() <= b.start()
            && type_punctuation(
                sources.slice(Span::new(a.file(), a.end(), b.start())?)?,
                expected,
            ))
    };
    if !identifier(sources.slice(name)?)
        || !token_boundary(text, name)
        || !gap(name, left_angle, &[""])?
    {
        return Err(LoweringError::MalformedAst);
    }
    let mut previous = left_angle;
    for (index, &child) in elements.iter().enumerate() {
        let child = arena.get(child).ok_or(LoweringError::MalformedAst)?;
        if let NodeKind::TypeParameter { name } = child.kind {
            if child.span != name
                || !identifier(sources.slice(name)?)
                || !token_boundary(text, name)
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if !inside(span, child.span)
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
    if !gap(previous, right_angle, &["", ","])? {
        return Err(LoweringError::MalformedAst);
    }
    Ok(())
}

impl Module {
    pub(super) fn register_template(
        &mut self,
        declaration: HirId,
        parameters: impl Iterator<Item = HirId>,
    ) -> Result<(), LoweringError> {
        let mut names = Vec::new();
        for id in parameters {
            let HirKind::TypeParameter { name, name_span } = self.nodes[id.0].kind else {
                return Err(LoweringError::MalformedAst);
            };
            names.push((name, name_span));
            self.generics.template_nodes.insert(id);
        }
        self.generics.templates.insert(declaration, names);
        Ok(())
    }

    pub fn has_generic_templates(&self) -> bool {
        !self.generics.templates.is_empty()
    }

    pub fn has_generic_functions(&self) -> bool {
        self.generics
            .templates
            .keys()
            .any(|id| matches!(self.nodes[id.0].kind, HirKind::Function { .. }))
    }

    pub fn struct_arguments(&self, instance: HirId) -> Option<&[HirId]> {
        if !matches!(self.node(instance)?.kind, HirKind::Struct { .. }) {
            return None;
        }
        self.nominal_arguments(instance)
    }

    pub fn nominal_arguments(&self, instance: HirId) -> Option<&[HirId]> {
        self.generics
            .nominal_arguments
            .get(&instance)
            .map(Vec::as_slice)
    }

    pub fn deferred_implementation(&self, instance: HirId) -> Option<&[HirId]> {
        self.generics
            .deferred_implementations
            .get(&instance)
            .map(Vec::as_slice)
    }

    /// A conditional conformance starts unavailable. Only proofs from already available
    /// implementations can activate it, so a dependency cycle cannot prove itself.
    pub fn defer_implementations(&mut self, first: HirId, methods: &BTreeSet<HirId>) {
        let instances = self
            .generics
            .nominal_arguments
            .range(first..)
            .map(|(&id, _)| id)
            .collect::<Vec<_>>();
        for instance in instances {
            let template = self
                .specialization_template(instance)
                .expect("nominal specialization");
            if self.generic_where(template).is_none()
                || self.deferred_implementation(instance).is_some()
            {
                continue;
            }
            let (gated, available): (Vec<_>, Vec<_>) = self.nodes[instance.0]
                .children
                .iter()
                .copied()
                .partition(|&member| {
                    matches!(self.nodes[member.0].kind, HirKind::Implements { .. })
                        || self.method_owner(member) == Some(instance)
                            && self
                                .specialization_source(member)
                                .is_some_and(|original| methods.contains(&original))
                });
            self.nodes[instance.0].children = available;
            self.set_deferred_nodes(&gated, true);
            self.generics
                .deferred_implementations
                .insert(instance, gated);
        }
    }

    pub fn activate_implementation(&mut self, instance: HirId) -> Result<(), LoweringError> {
        let gated = self
            .generics
            .deferred_implementations
            .remove(&instance)
            .ok_or(LoweringError::MalformedAst)?;
        self.set_deferred_nodes(&gated, false);
        let mut members = std::mem::take(&mut self.nodes[instance.0].children);
        members.extend(gated);
        members.sort_by_key(|id| self.nodes[id.0].span.start());
        self.nodes[instance.0].children = members;
        Ok(())
    }

    fn set_deferred_nodes(&mut self, members: &[HirId], deferred: bool) {
        let mut pending = members.to_vec();
        while let Some(id) = pending.pop() {
            let changed = if deferred {
                self.generics.template_nodes.insert(id)
            } else {
                self.generics.template_nodes.remove(&id)
            };
            if changed {
                pending.extend(self.nodes[id.0].children.iter().copied());
            }
        }
    }

    pub fn specialization_instance(
        &self,
        template: HirId,
        arguments: &[SpecializationType],
    ) -> Option<HirId> {
        self.generics
            .instances
            .get(&(template, arguments.to_vec()))
            .copied()
    }

    pub fn generic_parameters(&self, declaration: HirId) -> Option<&[(SymbolId, Span)]> {
        self.generics.templates.get(&declaration).map(Vec::as_slice)
    }

    pub fn generic_where(&self, declaration: HirId) -> Option<HirId> {
        self.generics.constraints.get(&declaration).copied()
    }

    pub fn specialization_template(&self, instance: HirId) -> Option<HirId> {
        self.specialization_source(instance)
            .filter(|id| self.generics.templates.contains_key(id))
    }

    pub fn specialization_source(&self, id: HirId) -> Option<HirId> {
        self.generics.sources.get(&id).copied()
    }

    pub fn specialization_arguments(&self, instance: HirId) -> Option<&[SpecializationType]> {
        self.generics
            .instances
            .iter()
            .find_map(|((_, arguments), &body)| (body == instance).then_some(arguments.as_slice()))
    }

    pub fn is_template_node(&self, id: HirId) -> bool {
        self.generics.template_nodes.contains(&id)
    }

    pub fn is_abstract_node(&self, id: HirId) -> bool {
        self.is_template_node(id) || self.interface_nodes.contains(&id)
    }

    pub fn has_abstract_nodes(&self) -> bool {
        !self.generics.template_nodes.is_empty() || !self.interface_nodes.is_empty()
    }

    pub fn has_interface_declarations(&self) -> bool {
        !self.interface_nodes.is_empty()
    }

    pub(super) fn mark_interface_nodes(&mut self) {
        let mut pending = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                matches!(
                    node.kind,
                    HirKind::Interface { .. } | HirKind::Implements { .. }
                )
            })
            .map(|(index, _)| HirId(index))
            .collect::<Vec<_>>();
        while let Some(id) = pending.pop() {
            if self.interface_nodes.insert(id) {
                pending.extend(self.nodes[id.0].children.iter().copied());
            }
        }
    }

    pub fn specialization_count(&self) -> usize {
        self.generics.instances.len()
    }

    pub(super) fn clear_specialization_target(&mut self, head: HirId) {
        self.generics.targets.remove(&head);
    }

    pub fn specialization_target(&self, head: HirId) -> Option<HirId> {
        self.generics.targets.get(&head).copied()
    }

    pub fn has_specialization(&self, declaration: HirId, arguments: &[SpecializationType]) -> bool {
        self.generics
            .instances
            .keys()
            .any(|(owner, args)| *owner == declaration && args == arguments)
    }

    pub fn specialization_trace(&self, mut call: HirId) -> Vec<Span> {
        let mut trace = vec![];
        while let Some(node) = self.node(call) {
            trace.push(node.span);
            let Some((_, &(end, parent))) =
                self.generics.instance_ranges.range(..=call).next_back()
            else {
                break;
            };
            if call > end || parent >= call {
                break;
            }
            call = parent;
        }
        trace
    }

    pub(super) fn mark_template_nodes(&mut self) {
        let mut pending = self
            .generics
            .templates
            .keys()
            .chain(self.generics.constraints.values())
            .copied()
            .chain(self.nodes.iter().enumerate().filter_map(|(index, node)| {
                matches!(
                    node.kind,
                    HirKind::TypeAlias {
                        type_parameters: 1..,
                        ..
                    }
                )
                .then_some(HirId(index))
            }))
            .collect::<Vec<_>>();
        while let Some(id) = pending.pop() {
            if self.generics.template_nodes.insert(id) {
                pending.extend(self.nodes[id.0].children.iter().copied());
            }
        }
    }

    /// Reuse an existing body or clone the template into its original module.
    pub fn specialize_call(
        &mut self,
        head: HirId,
        declaration: HirId,
        arguments: Vec<SpecializationType>,
    ) -> Result<(), LoweringError> {
        let instance = self.specialize(head, declaration, arguments)?;
        self.generics.targets.insert(head, instance);
        Ok(())
    }

    pub fn specialize_type(
        &mut self,
        origin: HirId,
        declaration: HirId,
        arguments: Vec<SpecializationType>,
    ) -> Result<(), LoweringError> {
        if !matches!(
            self.node(declaration).map(|node| &node.kind),
            Some(HirKind::Struct { .. } | HirKind::Enum { .. })
        ) {
            return Err(LoweringError::MalformedAst);
        }
        self.specialize(origin, declaration, arguments).map(|_| ())
    }

    fn specialize(
        &mut self,
        head: HirId,
        declaration: HirId,
        arguments: Vec<SpecializationType>,
    ) -> Result<HirId, LoweringError> {
        let parameters = self
            .generic_parameters(declaration)
            .ok_or(LoweringError::MalformedAst)?;
        if parameters.len() != arguments.len() || self.node(head).is_none() {
            return Err(LoweringError::MalformedAst);
        }
        let key = (declaration, arguments);
        let instance = if let Some(&instance) = self.generics.instances.get(&key) {
            instance
        } else {
            let substitutions: Vec<_> = parameters
                .iter()
                .zip(&key.1)
                .map(|(&(name, _), ty)| (name, ty))
                .collect();
            let first = HirId(self.nodes.len());
            let instance = self.instantiate_template(declaration, &substitutions)?;
            self.generics
                .instance_ranges
                .insert(first, (instance, head));
            self.generics.instances.insert(key, instance);
            instance
        };
        Ok(instance)
    }

    pub(super) fn instantiate_template(
        &mut self,
        declaration: HirId,
        substitutions: &[(SymbolId, &SpecializationType)],
    ) -> Result<HirId, LoweringError> {
        let unit = self.owner(declaration).ok_or(LoweringError::MalformedAst)?;
        let template = &self.nodes[declaration.0];
        let nominal = matches!(template.kind, HirKind::Struct { .. } | HirKind::Enum { .. });
        let (span, origin) = (template.span, template.origin);
        let mut arguments = Vec::new();
        if nominal {
            for &(_, ty) in substitutions {
                arguments.push(self.append_specialization_type(ty, span, origin));
            }
        }
        let mut originals = BTreeSet::new();
        let mut pending = vec![declaration];
        while let Some(id) = pending.pop() {
            if originals.insert(id) {
                pending.extend(self.nodes[id.0].children.iter().copied());
            }
        }
        let mut mapping = BTreeMap::new();
        for id in originals {
            let mut node = self.nodes[id.0].clone();
            for child in &mut node.children {
                *child = *mapping.get(child).ok_or(LoweringError::MalformedAst)?;
            }
            if let HirKind::TypeName(name) = node.kind {
                if let Some((_, ty)) = substitutions
                    .iter()
                    .find(|(parameter, _)| *parameter == name)
                {
                    let typed = self.append_specialization_type(ty, node.span, node.origin);
                    mapping.insert(id, typed);
                    continue;
                }
            }
            if id == declaration {
                let (HirKind::Function { ref mut name, .. }
                | HirKind::Struct { ref mut name, .. }
                | HirKind::Enum { ref mut name, .. }) = node.kind
                else {
                    return Err(LoweringError::MalformedAst);
                };
                let spelling = if substitutions.is_empty() {
                    format!("$callback{}", self.nodes.len())
                } else {
                    format!(
                        "{}$mono{}",
                        self.symbol(*name).ok_or(LoweringError::MalformedAst)?,
                        self.generics.instances.len()
                    )
                };
                *name = self.append_symbol(&spelling);
            }
            let fresh = HirId(self.nodes.len());
            self.nodes.push(node);
            mapping.insert(id, fresh);
            self.generics.sources.insert(fresh, id);
        }
        let instance = mapping[&declaration];
        if nominal {
            self.generics.nominal_arguments.insert(instance, arguments);
            for &member in &self.nodes[declaration.0].children {
                if let Some(mut method) = self.method_sources.get(&member.0).cloned() {
                    method.owner = instance;
                    self.method_sources.insert(mapping[&member].0, method);
                }
            }
            self.mark_interface_nodes();
        }
        self.nodes[self.units[unit].root.0].children.push(instance);
        Ok(instance)
    }

    pub(super) fn append_symbol(&mut self, spelling: &str) -> SymbolId {
        if let Some(index) = self.symbols.iter().position(|symbol| symbol == spelling) {
            return SymbolId(index);
        }
        let id = SymbolId(self.symbols.len());
        self.symbols.push(spelling.to_owned());
        id
    }

    pub(super) fn append_specialization_type(
        &mut self,
        ty: &SpecializationType,
        span: Span,
        origin: SourceOrigin,
    ) -> HirId {
        let (kind, elements) = match ty {
            SpecializationType::Primitive("void") => (HirKind::UnitType, &[][..]),
            SpecializationType::Primitive(name) => {
                (HirKind::TypeName(self.append_symbol(name)), &[][..])
            }
            SpecializationType::Nominal(declaration) => (HirKind::BoundType(*declaration), &[][..]),
            SpecializationType::Tuple(elements) => (HirKind::TupleType, elements.as_slice()),
            SpecializationType::FunctionPointer(parameters, result) => {
                let mut children = Vec::with_capacity(parameters.len() + 1);
                for (mode, parameter) in parameters {
                    let ty = self.append_specialization_type(parameter, span, origin);
                    let id = HirId(self.nodes.len());
                    self.nodes.push(HirNode {
                        kind: HirKind::FunctionParameterType {
                            take: (*mode == PassingMode::Take).then_some(span),
                            change: (*mode == PassingMode::Change).then_some(span),
                        },
                        span,
                        origin,
                        children: vec![ty],
                    });
                    children.push(id);
                }
                children.push(self.append_specialization_type(result, span, origin));
                let id = HirId(self.nodes.len());
                self.nodes.push(HirNode {
                    kind: HirKind::FunctionType,
                    span,
                    origin,
                    children,
                });
                return id;
            }
            SpecializationType::Builtin(constructor, elements) => {
                (HirKind::BuiltinType(*constructor), elements.as_slice())
            }
        };
        let children = elements
            .iter()
            .map(|element| self.append_specialization_type(element, span, origin))
            .collect();
        let id = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind,
            span,
            origin,
            children,
        });
        id
    }
}
