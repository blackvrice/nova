use crate::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedCall {
    pub callee: DefId,
    pub arguments: Vec<HirId>,
    /// Source argument index -> parameter index.
    pub parameters: Vec<usize>,
    /// Omitted defaults in declaration order; provided arguments remain source ordered.
    pub defaults: Vec<DefaultArgument>,
}

/// P23 provided source arguments mapped to original declaration storage fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedConstructor {
    pub structure: nova_types::StructId,
    pub arguments: Vec<HirId>,
    pub fields: Vec<nova_types::FieldId>,
}

pub(super) struct ArgumentMapping {
    pub parameters: Vec<Option<usize>>,
    pub valid: bool,
}

pub(super) struct LoanPlace {
    pub root: DefId,
    // An array index is represented by None and conservatively overlaps another index.
    fields: Vec<Option<nova_types::FieldId>>,
}

impl LoanPlace {
    pub(super) fn overlaps(&self, other: &Self) -> bool {
        if self.root != other.root {
            return false;
        }
        for (left, right) in self.fields.iter().zip(&other.fields) {
            match (left, right) {
                (Some(left), Some(right)) if left != right => return false,
                (None, None) => return true,
                _ => {}
            }
        }
        true
    }
}

impl Checker<'_> {
    pub(super) fn collect_parameter_indices(&mut self) {
        for (index, definition) in self.resolved.definitions.iter().enumerate() {
            let parameters = match definition.kind {
                DefinitionKind::Function(id) => self.module.function_parameters(id).to_vec(),
                DefinitionKind::Struct(id) if self.module.is_template_node(id) => {
                    self.generic_constructor_parameters(DefId(index), id)
                }
                DefinitionKind::Struct(_) => {
                    self.result.field_sources[&nova_types::StructId(index)].clone()
                }
                _ => continue,
            };
            let names = parameters
                .iter()
                .enumerate()
                .filter_map(|(at, id)| {
                    let (HirKind::Parameter { name, .. } | HirKind::Field { name, .. }) =
                        self.module.nodes()[id.0].kind
                    else {
                        return None;
                    };
                    Some((name, at))
                })
                .collect();
            self.parameter_indices.insert(index, names);
            if matches!(definition.kind, DefinitionKind::Function(_))
                && parameters
                    .iter()
                    .any(|p| self.module.nodes()[p.0].children.len() == 2)
            {
                self.default_functions.insert(index);
            }
        }
    }

    pub(super) fn has_named(&self, id: HirId) -> bool {
        self.module.nodes()[id.0].children[1..]
            .iter()
            .any(|c| matches!(self.module.nodes()[c.0].kind, HirKind::NamedArgument { .. }))
    }

    pub(super) fn argument_value(&self, id: HirId) -> HirId {
        let node = &self.module.nodes()[id.0];
        if matches!(node.kind, HirKind::NamedArgument { .. }) {
            node.children[0]
        } else {
            id
        }
    }

    pub(super) fn reject_named_constructor(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let label =
            node.children[1..]
                .iter()
                .find_map(|arg| match self.module.nodes()[arg.0].kind {
                    HirKind::NamedArgument { name_span, .. } => Some(name_span),
                    _ => None,
                });
        if let Some(span) = label {
            self.report(
                2201,
                span,
                "this callee accepts positional arguments only",
                None,
            );
            self.argument_mappings[id.0] = Some(ArgumentMapping {
                parameters: vec![None; node.children.len() - 1],
                valid: false,
            });
        }
    }

    pub(super) fn prepare_named_call(&mut self, id: HirId) {
        let named = self.has_named(id);
        let node = &self.module.nodes()[id.0];
        let Some(def) = self.callee_definition(node.children[0]) else {
            return;
        };
        let constructor = matches!(
            self.resolved.definitions[def.0].kind,
            DefinitionKind::Struct(_)
        ) && !self.resolved.initializers.contains_key(&def.0);
        let (declaration_id, declaration_parameters) = match self.resolved.definitions[def.0].kind {
            DefinitionKind::Function(function) => {
                (function, self.module.function_parameters(function).to_vec())
            }
            DefinitionKind::Struct(structure) if self.module.is_template_node(structure) => {
                let target = self
                    .resolved
                    .initializers
                    .get(&def.0)
                    .copied()
                    .unwrap_or(def);
                if !self.constructor_visible(target, node.span) {
                    self.argument_mappings[id.0] = Some(ArgumentMapping {
                        parameters: vec![None; node.children.len() - 1],
                        valid: false,
                    });
                    return;
                }
                (
                    structure,
                    self.generic_constructor_parameters(def, structure),
                )
            }
            DefinitionKind::Struct(structure) if named => {
                // Check every storage field before exposing labels or expected types.
                if !self.constructor_visible(def, node.span) {
                    self.argument_mappings[id.0] = Some(ArgumentMapping {
                        parameters: vec![None; node.children.len() - 1],
                        valid: false,
                    });
                    return;
                }
                (
                    structure,
                    self.result.field_sources[&nova_types::StructId(def.0)].clone(),
                )
            }
            _ => {
                if named {
                    self.reject_named_constructor(id);
                }
                return;
            }
        };
        let offset = usize::from(self.result.method_callees[node.children[0].0].is_some());
        if !named
            && offset == 0
            && !self.default_functions.contains(&def.0)
            && self.module.generic_parameters(declaration_id).is_none()
        {
            return;
        }
        let declaration = &self.module.nodes()[declaration_id.0];
        let parameters = declaration_parameters.len();
        let subject = if constructor { "field" } else { "parameter" };
        if !named && node.children.len() - 1 > parameters - offset {
            self.report(
                2201,
                node.span,
                "too many positional arguments",
                Some(declaration.span),
            );
            self.argument_mappings[id.0] = Some(ArgumentMapping {
                parameters: (0..node.children.len() - 1)
                    .map(|i| (i + offset < parameters).then_some(i + offset))
                    .collect(),
                valid: false,
            });
            return;
        }
        let mut filled: Vec<Option<HirId>> = vec![None; parameters];
        if offset == 1 {
            filled[0] = Some(self.module.nodes()[node.children[0].0].children[0]);
        }
        let mut mapping = Vec::with_capacity(node.children.len() - 1);
        let mut first_label = None;
        let mut valid = true;
        for (ordinal, &arg) in node.children[1..].iter().enumerate() {
            let argument = &self.module.nodes()[arg.0];
            let parameter = if let HirKind::NamedArgument {
                name, name_span, ..
            } = argument.kind
            {
                first_label.get_or_insert(name_span);
                let at = self
                    .parameter_indices
                    .get(&def.0)
                    .and_then(|names| names.get(&name))
                    .copied();
                if at.is_none() {
                    self.report(
                        2201,
                        name_span,
                        &format!("unknown {subject} label"),
                        Some(declaration.span),
                    );
                    let mut visible_labels = declaration_parameters.iter().filter_map(|p| {
                        let (HirKind::Parameter { name, .. } | HirKind::Field { name, .. }) =
                            self.module.nodes()[p.0].kind
                        else {
                            return None;
                        };
                        self.module
                            .symbol(name)
                            .filter(|label| !label.starts_with('$'))
                    });
                    let labels = visible_labels
                        .by_ref()
                        .take(8)
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.result
                        .diagnostics
                        .last_mut()
                        .expect("reported diagnostic")
                        .notes
                        .push(format!(
                            "known {subject} labels: {labels}{}",
                            if visible_labels.next().is_some() {
                                ", ... (see declaration)"
                            } else {
                                ""
                            }
                        ));
                    valid = false;
                }
                at
            } else if let Some(label) = first_label {
                self.report(
                    2201,
                    argument.span,
                    "positional argument follows a named argument",
                    Some(label),
                );
                valid = false;
                None
            } else if ordinal + offset >= parameters {
                self.report(
                    2201,
                    argument.span,
                    "too many positional arguments",
                    Some(declaration.span),
                );
                valid = false;
                None
            } else {
                Some(ordinal + offset)
            };
            let parameter = parameter.and_then(|at| {
                if let Some(first) = filled[at] {
                    self.report(
                        2201,
                        match argument.kind {
                            HirKind::NamedArgument { name_span, .. } => name_span,
                            _ => argument.span,
                        },
                        &format!("{subject} is supplied more than once"),
                        Some(self.module.nodes()[first.0].span),
                    );
                    let parameter_span = self.module.nodes()[declaration_parameters[at].0].span;
                    self.result
                        .diagnostics
                        .last_mut()
                        .expect("reported diagnostic")
                        .secondary
                        .push(Label {
                            span: parameter_span,
                            message: format!("{subject} declared here"),
                        });
                    valid = false;
                    None
                } else {
                    filled[at] = Some(arg);
                    Some(at)
                }
            });
            mapping.push(parameter);
        }
        if valid {
            if let Some(at) = filled.iter().enumerate().find_map(|(at, value)| {
                (value.is_none()
                    && (constructor
                        || self.module.nodes()[declaration_parameters[at].0]
                            .children
                            .len()
                            == 1))
                    .then_some(at)
            }) {
                self.report(
                    2201,
                    node.span,
                    "missing required argument",
                    Some(self.module.nodes()[declaration_parameters[at].0].span),
                );
                if let HirKind::Parameter { name, .. } | HirKind::Field { name, .. } =
                    self.module.nodes()[declaration_parameters[at].0].kind
                {
                    let name = self.module.symbol(name).unwrap_or("?");
                    self.result
                        .diagnostics
                        .last_mut()
                        .expect("reported diagnostic")
                        .notes
                        .push(format!("required {subject}: {name}"));
                }
                valid = false;
            }
        }
        self.argument_mappings[id.0] = Some(ArgumentMapping {
            parameters: mapping,
            valid,
        });
    }

    pub(super) fn argument_expected_span(
        &self,
        def: DefId,
        at: usize,
        constructor: bool,
    ) -> Option<Span> {
        if constructor {
            let field = *self
                .result
                .field_sources
                .get(&nova_types::StructId(def.0))?
                .get(at)?;
            let ty = *self.module.nodes()[field.0].children.first()?;
            Some(self.module.nodes()[ty.0].span)
        } else {
            self.result.signatures[def.0]
                .as_ref()?
                .parameter_spans
                .get(at)
                .copied()
                .flatten()
        }
    }

    pub(super) fn parameter(&self, def: DefId, at: usize) -> Option<HirId> {
        let DefinitionKind::Function(function) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        self.module.function_parameters(function).get(at).copied()
    }

    pub(super) fn method_receiver_mode(&self, head: HirId) -> PassingMode {
        self.result.method_callees[head.0]
            .and_then(|definition| self.parameter(definition, 0))
            .map_or(PassingMode::Read, |parameter| {
                self.module.nodes()[parameter.0].kind.passing_mode()
            })
    }

    pub(super) fn check_change_place(&mut self, target: HirId) -> bool {
        let target = self.module.ungroup(target);
        let span = self.module.nodes()[target.0].span;
        if self.loan_place(target).is_none() {
            self.report(3004, span, "change requires a mutable local place", None);
            false
        } else if self.place_uses_span(target) {
            self.report(4202, span, "change cannot borrow through a span", None);
            false
        } else {
            self.assignment_target(target)
        }
    }

    pub(super) fn is_destructor_self(&self, target: HirId) -> bool {
        let target = self.module.ungroup(target);
        matches!(self.resolved.references[target.0], Some(Resolution::Definition(definition))
            if matches!(self.resolved.definitions[definition.0].kind, DefinitionKind::Parameter(parameter)
                if matches!(self.module.nodes()[parameter.0].kind, HirKind::Receiver { role: nova_hir::ReceiverRole::Destructor, .. })))
    }

    pub(super) fn allow_change_argument(
        &mut self,
        argument: HirId,
        callee: Option<DefId>,
        at: Option<usize>,
    ) {
        let Some(parameter) = callee.zip(at).and_then(|(def, at)| self.parameter(def, at)) else {
            return;
        };
        if matches!(
            self.module.nodes()[parameter.0].kind,
            HirKind::Parameter {
                change: Some(_),
                ..
            }
        ) {
            let argument = self.module.ungroup(self.argument_value(argument));
            if matches!(self.module.nodes()[argument.0].kind, HirKind::Change { .. }) {
                self.change_arguments.insert(argument.0);
            }
        }
    }

    pub(super) fn loan_place(&self, mut place: HirId) -> Option<LoanPlace> {
        let mut fields = vec![];
        loop {
            place = self.module.ungroup(place);
            let node = &self.module.nodes()[place.0];
            match node.kind {
                HirKind::Name(_) => break,
                HirKind::Index => fields.push(None),
                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {
                    fields.push(Some(self.result.projections[place.0]?));
                }
                _ => return None,
            }
            place = node.children[0];
        }
        let Resolution::Definition(root) = self.resolved.references[place.0]? else {
            return None;
        };
        if !matches!(
            self.resolved.definitions[root.0].kind,
            DefinitionKind::Local(_) | DefinitionKind::Parameter(_)
        ) {
            return None;
        }
        fields.reverse();
        Some(LoanPlace { root, fields })
    }

    pub(super) fn place_uses_span(&self, mut place: HirId) -> bool {
        loop {
            place = self.module.ungroup(place);
            if self
                .ty(self.result.type_table[place.0])
                .span_element()
                .is_some()
            {
                return true;
            }
            let node = &self.module.nodes()[place.0];
            match node.kind {
                HirKind::Index | HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {
                    place = node.children[0]
                }
                _ => return false,
            }
        }
    }

    pub(super) fn check_argument_mode(
        &mut self,
        def: DefId,
        index: usize,
        argument: HirId,
    ) -> bool {
        let Some(parameter) = self.parameter(def, index) else {
            return false;
        };
        if self.ty(self.result.type_table[argument.0]) == Type::Error {
            return false;
        }
        let span = self.module.nodes()[argument.0].span;
        let argument = self.module.ungroup(argument);
        let kind = &self.module.nodes()[argument.0].kind;
        let (keyword, message) = match self.module.nodes()[parameter.0].kind {
            HirKind::Parameter {
                take: Some(keyword),
                ..
            } if !matches!(kind, HirKind::Take { .. }) => (
                keyword,
                "argument for a take parameter requires explicit take",
            ),
            HirKind::Parameter {
                change: Some(keyword),
                ..
            } if !matches!(kind, HirKind::Change { .. }) => (
                keyword,
                "argument for a change parameter requires explicit change",
            ),
            _ => return false,
        };
        self.report(2201, span, message, Some(keyword));
        true
    }

    pub(super) fn check_call_loans(
        &mut self,
        def: DefId,
        arguments: impl Iterator<Item = (HirId, usize)>,
    ) -> bool {
        let DefinitionKind::Function(function) = self.resolved.definitions[def.0].kind else {
            return false;
        };
        let parameters = self.module.function_parameters(function);
        let arguments = arguments
            .map(|(argument, at)| {
                let kind = &self.module.nodes()[parameters[at].0].kind;
                (
                    argument,
                    kind.passing_mode(),
                    matches!(kind, HirKind::Receiver { .. }),
                )
            })
            .collect::<Vec<_>>();
        self.check_argument_loans(arguments)
    }

    pub(super) fn check_argument_loans(
        &mut self,
        arguments: impl IntoIterator<Item = (HirId, PassingMode, bool)>,
    ) -> bool {
        // A direct Read argument holds its loan through the call. Computed
        // arguments have already produced independent values at this point.
        let mut changes = Vec::<(LoanPlace, Span)>::new();
        let mut read_places = Vec::<(LoanPlace, Span)>::new();
        let mut conflict = false;
        for (argument, mode, is_receiver) in arguments {
            let argument = self.argument_value(argument);
            let span = self.module.nodes()[argument.0].span;
            let value = self.module.ungroup(argument);
            let change_target = if is_receiver && mode == PassingMode::Change {
                Some(value)
            } else if matches!(self.module.nodes()[value.0].kind, HirKind::Change { .. }) {
                Some(self.module.nodes()[value.0].children[0])
            } else {
                None
            };
            if !changes.is_empty() || !read_places.is_empty() {
                let mut pending = vec![value];
                while let Some(expression) = pending.pop() {
                    let expression = self.module.ungroup(expression);
                    let node = &self.module.nodes()[expression.0];
                    let write = self.ownership_write_place(expression);
                    let read = self.loan_place(expression);
                    let reads_place = read.is_some();
                    if let Some(place) = write.and_then(|p| self.loan_place(p)).or(read) {
                        let conflicting_change =
                            changes.iter().find(|(earlier, _)| earlier.overlaps(&place));
                        // Preserve direct take expressions passed to legacy Read parameters.
                        let conflicting_read = write
                            .filter(|_| {
                                !matches!(node.kind, HirKind::Take { .. })
                                    || mode == PassingMode::Take
                                    || expression != value
                            })
                            .and_then(|_| {
                                read_places
                                    .iter()
                                    .find(|(earlier, _)| earlier.overlaps(&place))
                            });
                        if let Some((_, origin)) = conflicting_change.or(conflicting_read) {
                            self.report(
                                4201,
                                node.span,
                                "argument access overlaps a loan held by an earlier argument",
                                Some(*origin),
                            );
                            conflict = true;
                        }
                    }
                    if reads_place
                        || matches!(node.kind, HirKind::Change { .. } | HirKind::Take { .. })
                    {
                        let mut place =
                            if matches!(node.kind, HirKind::Change { .. } | HirKind::Take { .. }) {
                                node.children[0]
                            } else {
                                expression
                            };
                        loop {
                            place = self.module.ungroup(place);
                            let step = &self.module.nodes()[place.0];
                            match step.kind {
                                HirKind::Index => pending.push(step.children[1]),
                                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {}
                                _ => break,
                            }
                            place = step.children[0];
                        }
                    } else {
                        pending.extend(node.children.iter().rev().copied());
                    }
                }
            }
            if let Some(target) = change_target {
                if let Some(place) = self.loan_place(target) {
                    changes.push((place, span));
                }
            } else if mode != PassingMode::Take {
                if let Some(place) = self.loan_place(value) {
                    read_places.push((place, span));
                }
            }
        }
        conflict
    }

    pub(super) fn finish_named_call(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let Some(def) = self.callee_definition(node.children[0]) else {
            self.set(id, Type::Error);
            return;
        };
        let signature = self.result.signatures[def.0]
            .clone()
            .expect("collected signature");
        let mapping = self.argument_mappings[id.0]
            .as_ref()
            .expect("prepared named call");
        let parameters = mapping.parameters.clone();
        let constructor = matches!(
            self.resolved.definitions[def.0].kind,
            DefinitionKind::Struct(_)
        );
        let mut wrong = !mapping.valid || !constructor && !self.constructor_visible(def, node.span);
        for (&argument, parameter) in node.children[1..].iter().zip(&parameters) {
            if let Some(at) = parameter {
                let value = self.argument_value(argument);
                let mismatch = self.mismatch(
                    value,
                    signature.parameters[*at],
                    self.argument_expected_span(def, *at, constructor),
                );
                wrong |= mismatch;
                if !mismatch {
                    if value != argument {
                        if let Some(widened) = self.result.coercions[value.0] {
                            self.result.type_table[argument.0] = widened;
                        }
                    }
                    wrong |= self.check_argument_mode(def, *at, value);
                    if constructor {
                        wrong |= self.check_read_owned_move(value, false);
                    }
                }
            }
            wrong |= self.ty(self.result.type_table[argument.0]) == Type::Error;
        }
        if !wrong {
            wrong = self.check_call_loans(
                def,
                self.result.method_callees[node.children[0].0]
                    .is_some()
                    .then(|| (self.module.nodes()[node.children[0].0].children[0], 0))
                    .into_iter()
                    .chain(
                        node.children[1..]
                            .iter()
                            .copied()
                            .zip(parameters.iter().flatten().copied()),
                    ),
            );
        }
        self.result.calls[id.0] = Some(def);
        if wrong {
            self.set(id, Type::Error)
        } else if constructor {
            let structure = nova_types::StructId(def.0);
            self.result.named_constructors[id.0] = Some(NamedConstructor {
                structure,
                arguments: node.children[1..].to_vec(),
                fields: parameters
                    .into_iter()
                    .map(|p| nova_types::FieldId {
                        structure,
                        index: p.expect("complete field mapping"),
                    })
                    .collect(),
            });
            self.result.type_table[id.0] = signature.return_type;
        } else {
            let DefinitionKind::Function(function) = self.resolved.definitions[def.0].kind else {
                self.set(id, Type::Error);
                return;
            };
            let declaration_parameters = self.module.function_parameters(function);
            let mut supplied = vec![false; signature.parameters.len()];
            if self.result.method_callees[node.children[0].0].is_some() {
                supplied[0] = true;
            }
            for at in parameters.iter().flatten() {
                supplied[*at] = true;
            }
            let defaults = supplied
                .iter()
                .enumerate()
                .filter_map(|(index, &supplied)| {
                    if supplied {
                        return None;
                    }
                    let parameter = declaration_parameters[index];
                    let wrapper = self.module.nodes()[parameter.0].children[1];
                    Some(DefaultArgument {
                        index,
                        parameter,
                        initializer: self.module.nodes()[wrapper.0].children[0],
                    })
                })
                .collect();
            self.result.named_calls[id.0] = Some(NamedCall {
                callee: def,
                defaults,
                arguments: node.children[1..].to_vec(),
                parameters: parameters
                    .into_iter()
                    .map(|p| p.expect("valid complete mapping"))
                    .collect(),
            });
            self.result.type_table[id.0] = signature.return_type;
        }
    }
}
