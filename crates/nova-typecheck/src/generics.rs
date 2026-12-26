use crate::*;
use nova_hir::{BuiltinType, SpecializationType};
use nova_types::{EnumId, LockKind, SumFamily, SumKey};
use std::collections::BTreeSet;
use std::rc::Rc;

const MAX_SPECIALIZATIONS: usize = 256;
const MAX_SPECIALIZATION_ROUNDS: usize = 64;
const MAX_SPECIALIZATION_NODES: usize = 262_144;
pub(super) const MAX_TYPE_ARGUMENT_NODES: usize = 4096;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Request {
    pub(super) template: HirId,
    pub(super) types: Vec<SpecializationType>,
    pub(super) head: HirId,
    pub(super) type_only: bool,
}

pub struct Specialized {
    pub module: Module,
    pub resolved: Resolved,
    pub checked: Checked,
}

/// Shared access keeps the module and both analysis tables together.
/// Extracting mutable tables consumes the wrapper.
pub struct Analysis(Specialized);

impl Analysis {
    pub fn view(&self) -> &Specialized {
        &self.0
    }
    pub fn into_parts(self) -> Specialized {
        self.0
    }
}

pub fn analyze(module: Module) -> Result<Analysis, CheckError> {
    specialize(module).map(Analysis)
}

/// Resolve inferred calls and validate the concrete bodies with the ordinary checker.
pub fn specialize(mut module: Module) -> Result<Specialized, CheckError> {
    let starting_nodes = module.nodes().len();
    let mut round = 0;
    loop {
        let resolved = nova_resolve::resolve(&module);
        check_host(&module)?;
        let mut checked = check_resolved(&module, &resolved)?;
        if !resolved.captures.is_empty()
            && resolved.diagnostics.is_empty()
            && crate::closures::lift_static_lambdas(&mut module, &resolved, &checked)?
        {
            continue;
        }
        if !checked.implementation_activations.is_empty() {
            for instance in checked.implementation_activations {
                module
                    .activate_implementation(instance)
                    .map_err(|_| CheckError::InvalidResolution)?;
            }
            continue;
        }
        if checked.specialization_requests.is_empty() {
            return Ok(Specialized {
                module,
                resolved,
                checked,
            });
        }
        let mut requests = std::mem::take(&mut checked.specialization_requests);
        // Resolve annotations before committing calls whose literal types depend on them.
        if requests.iter().any(|request| request.type_only) {
            requests.retain(|request| request.type_only);
        }
        requests.sort_unstable();
        let first = HirId(module.nodes().len());
        for request in requests {
            let exceeds_size = module.specialization_count() >= MAX_SPECIALIZATIONS
                || module.nodes().len().saturating_sub(starting_nodes) >= MAX_SPECIALIZATION_NODES;
            if round == MAX_SPECIALIZATION_ROUNDS
                || (exceeds_size && !module.has_specialization(request.template, &request.types))
            {
                return specialization_limit(module, request);
            }
            if request.type_only {
                module.specialize_type(request.head, request.template, request.types)
            } else {
                module.specialize_call(request.head, request.template, request.types)
            }
            .map_err(|_| CheckError::InvalidResolution)?;
        }
        module.defer_implementations(first, &checked.conditional_methods);
        round += 1;
    }
}

fn specialization_limit(module: Module, request: Request) -> Result<Specialized, CheckError> {
    // Earlier requests in the batch may already have changed the module's IDs.
    let resolved = nova_resolve::resolve(&module);
    let mut checked = check(&module, &resolved)?;
    let message = "generic specialization exceeds the instance, expansion, or code size limit";
    let trace = module.specialization_trace(request.head);
    let mut secondary = vec![Label {
        span: module.nodes()[request.template.0].span,
        message: "generic declaration here".into(),
    }];
    if trace.len() > 1 {
        secondary.push(Label {
            span: *trace.last().unwrap(),
            message: "specialization chain starts here".into(),
        });
    }
    checked.diagnostics.push(Diagnostic {
        code: DiagnosticCode::new(8901).expect("registered limit code"),
        severity: Severity::Error,
        message: message.into(),
        primary: Label { span: module.nodes()[request.head.0].span, message: message.into() },
        secondary,
        notes: vec![format!("expansion chain contains {} requests", trace.len()), format!("limits: {MAX_SPECIALIZATIONS} specializations, {MAX_SPECIALIZATION_ROUNDS} inference rounds, {MAX_SPECIALIZATION_NODES} generated HIR nodes")],
        suggestions: vec![],
    });
    Ok(Specialized {
        module,
        resolved,
        checked,
    })
}

#[derive(Clone)]
pub(super) enum Pattern {
    Variable(usize),
    Concrete(TypeId),
    Tuple(Vec<Self>),
    Function(Vec<PassingMode>, Vec<Self>),
    Builtin(BuiltinType, Vec<Self>),
    Nominal(HirId, Vec<Self>),
}

impl Pattern {
    pub(super) fn substitute(
        &self,
        arguments: Option<&[Self]>,
        depth: usize,
        budget: &mut usize,
    ) -> Option<Self> {
        if depth >= 64 || *budget == 0 {
            return None;
        }
        if let (Self::Variable(index), Some(arguments)) = (self, arguments) {
            return arguments[*index].substitute(None, depth, budget);
        }
        *budget -= 1;
        let substitute = |children: &[Self], budget: &mut usize| {
            children
                .iter()
                .map(|child| child.substitute(arguments, depth + 1, budget))
                .collect::<Option<Vec<_>>>()
        };
        match self {
            Self::Variable(index) => Some(Self::Variable(*index)),
            Self::Concrete(ty) => Some(Self::Concrete(*ty)),
            Self::Function(modes, types) => {
                substitute(types, budget).map(|args| Self::Function(modes.clone(), args))
            }
            Self::Tuple(fields) => substitute(fields, budget).map(Self::Tuple),
            Self::Builtin(kind, children) => {
                substitute(children, budget).map(|args| Self::Builtin(*kind, args))
            }
            Self::Nominal(template, children) => {
                substitute(children, budget).map(|args| Self::Nominal(*template, args))
            }
        }
    }
}

pub(super) struct GenericSignature {
    parameters: Vec<Pattern>,
    returned: Pattern,
    variables: usize,
    pub(super) valid: bool,
    pub(super) bounds: Vec<crate::interfaces::Bound>,
}

pub(super) struct Call {
    id: HirId,
    template: HirId,
    definition: DefId,
    arguments: std::vec::IntoIter<(HirId, Option<usize>)>,
    signature: Rc<GenericSignature>,
    variables: Vec<Option<TypeId>>,
    context: Context,
    valid: bool,
}

impl Checker<'_> {
    pub(super) fn check_generic_declarations(&mut self) {
        for item in self.module.items() {
            let Some(parameters) = self.module.generic_parameters(item) else {
                continue;
            };
            if matches!(
                self.module.nodes()[item.0].kind,
                HirKind::Struct { .. } | HirKind::Enum { .. }
            ) {
                self.check_type_parameters(parameters, self.nominal_kind(item));
                continue;
            }
            self.check_type_parameters(parameters, "function");
            let HirKind::Function { name, .. } = self.module.nodes()[item.0].kind else {
                continue;
            };
            if self.module.symbol(name) == Some("main") && self.module.owner(item) == Some(0) {
                self.report(
                    1102,
                    self.module.nodes()[item.0].span,
                    "the entry function cannot be generic",
                    None,
                );
            }
        }
    }

    pub(super) fn check_type_parameters(
        &mut self,
        parameters: &[(nova_hir::SymbolId, Span)],
        declaration: &str,
    ) {
        let mut names = std::collections::HashMap::new();
        for &(name, span) in parameters {
            if let Some(previous) = names.insert(name, span) {
                self.report(
                    2002,
                    span,
                    "duplicate generic type parameter",
                    Some(previous),
                );
            }
            if matches!(
                self.module.symbol(name),
                Some(
                    "int8"
                        | "int16"
                        | "int32"
                        | "int64"
                        | "uint8"
                        | "uint16"
                        | "uint32"
                        | "uint64"
                        | "float32"
                        | "float64"
                        | "void"
                        | "bool"
                        | "char"
                        | "string"
                        | "Array"
                        | "Map"
                        | "Span"
                        | "ReadOnlySpan"
                        | "Option"
                        | "Result"
                        | "never"
                )
            ) {
                self.report(
                    2002,
                    span,
                    "a type parameter cannot hide a builtin type",
                    None,
                );
            }
        }
        if parameters.len() > 32 {
            self.report(
                8901,
                parameters[32].1,
                &format!("{declaration} declarations may have at most 32 type parameters"),
                None,
            );
        }
    }

    pub(super) fn collect_generic_signatures(&mut self) {
        if !self.module.has_generic_templates() {
            return;
        }
        for item in self.module.items() {
            let Some(variables) = self.module.generic_parameters(item) else {
                continue;
            };
            let declaration = &self.module.nodes()[item.0];
            let prior_diagnostics = self.result.diagnostics.len();
            let (parameters, returned) = match declaration.kind {
                HirKind::Function { parameters, .. } => (
                    declaration.children[..parameters].to_vec(),
                    self.generic_pattern(declaration.children[parameters], variables),
                ),
                HirKind::Struct { .. } | HirKind::Enum { .. } => {
                    let Some(def) = self.resolved.declaration_ids[item.0] else {
                        continue;
                    };
                    self.check_nominal_template(def, item, variables);
                    if matches!(declaration.kind, HirKind::Enum { .. }) {
                        continue;
                    }
                    (
                        self.generic_constructor_parameters(def, item),
                        self.generic_constructor_result(def, item, variables),
                    )
                }
                _ => continue,
            };
            let patterns = parameters
                .iter()
                .map(|parameter| {
                    self.generic_pattern(self.module.nodes()[parameter.0].children[0], variables)
                })
                .collect();
            let bounds = self.interface_bounds(item, variables);
            self.generic_signatures.insert(
                item,
                Rc::new(GenericSignature {
                    parameters: patterns,
                    returned,
                    variables: variables.len(),
                    valid: self.result.diagnostics.len() == prior_diagnostics,
                    bounds,
                }),
            );
        }
    }

    pub(super) fn collect_variant_signature(
        &mut self,
        template: HirId,
        variant: HirId,
        variables: &[(nova_hir::SymbolId, Span)],
    ) {
        let before = self.result.diagnostics.len();
        let parameters = self.module.nodes()[variant.0]
            .children
            .iter()
            .map(|&ty| self.generic_pattern(ty, variables))
            .collect();
        self.generic_signatures.insert(
            variant,
            Rc::new(GenericSignature {
                parameters,
                returned: Pattern::Nominal(
                    template,
                    (0..variables.len()).map(Pattern::Variable).collect(),
                ),
                variables: variables.len(),
                valid: self.result.diagnostics.len() == before,
                bounds: vec![],
            }),
        );
    }

    pub(super) fn prepare_generic_call(
        &mut self,
        id: HirId,
        context: Context,
    ) -> Option<Box<Call>> {
        let node = &self.module.nodes()[id.0];
        let head = node.children[0];
        let (definition, template, signature, slots, valid) = if let HirKind::VariantPath {
            owner,
            name,
            ..
        } =
            self.module.nodes()[head.0].kind
        {
            if self.module.specialization_target(head).is_some() {
                return None;
            }
            let definition = self.type_definition(head, owner)?;
            let DefinitionKind::Enum(template) = self.resolved.definitions[definition.0].kind
            else {
                return None;
            };
            self.module.generic_parameters(template)?;
            let variant = self.module.nodes()[template.0].children.iter().find(|&&child| {
                matches!(self.module.nodes()[child.0].kind, HirKind::Variant { name: candidate, .. } if name == candidate)
            })?;
            let signature = self.generic_signatures.get(variant)?.clone();
            let arity = signature.parameters.len();
            let valid = node.children.len() == arity + 1;
            if !valid {
                self.report(
                    2201,
                    node.span,
                    "variant argument arity does not match",
                    None,
                );
            }
            let named = self.has_named(id);
            if named {
                self.reject_named_constructor(id);
            }
            let slots = (0..node.children.len() - 1)
                .map(|i| (i < arity).then_some(i))
                .collect();
            (definition, template, signature, slots, valid && !named)
        } else {
            let definition = self.callee_definition(head)?;
            let (DefinitionKind::Function(template) | DefinitionKind::Struct(template)) =
                self.resolved.definitions[definition.0].kind
            else {
                return None;
            };
            let signature = self.generic_signatures.get(&template)?.clone();
            self.prepare_named_call(id);
            let mapping = self.argument_mappings[id.0].as_ref()?;
            (
                definition,
                template,
                signature,
                mapping.parameters.clone(),
                mapping.valid,
            )
        };
        let valid = valid && signature.valid;
        let mut arguments = node.children[1..]
            .iter()
            .copied()
            .zip(slots)
            .collect::<Vec<_>>();
        // Check contextual literals after expressions that contribute their own type.
        arguments.sort_by_key(|&(argument, slot)| {
            let callback = !signature.bounds.is_empty()
                && slot.is_some_and(|at| matches!(signature.parameters[at], Pattern::Function(..)));
            self.generic_argument_priority(argument, callback)
        });
        let mut inferred = vec![None; signature.variables];
        if let Some(expected) = context.expected.filter(|&ty| self.ty(ty) != Type::Error) {
            if !self.unify_generic(&signature.returned, expected, &mut inferred, true) {
                inferred.fill(None);
            }
        }
        Some(Box::new(Call {
            id,
            template,
            definition: self
                .resolved
                .initializers
                .get(&definition.0)
                .copied()
                .unwrap_or(definition),
            arguments: arguments.into_iter(),
            signature,
            variables: inferred,
            context,
            valid,
        }))
    }

    fn overloaded_argument(&self, argument: HirId) -> bool {
        let id = self.module.ungroup(self.argument_value(argument));
        matches!(self.module.nodes()[id.0].kind, HirKind::Name(_))
            && matches!(self.resolved.references[id.0],
                Some(Resolution::Definition(def)) if self.resolved.overloads.contains_key(&def.0))
    }

    fn generic_argument_priority(&self, id: HirId, callback: bool) -> u8 {
        if callback && self.pending_visitor(id).is_some() {
            // Infer the collection first even when a visitor label appears first.
            return 3;
        }
        if callback && self.overloaded_argument(id) {
            return 1;
        }
        let id = self.module.ungroup(self.argument_value(id));
        let node = &self.module.nodes()[id.0];
        match node.kind {
            HirKind::VariantPath { owner, .. } if self.module.symbol(owner) == Some("Result") || self.nominal_template(id, owner).is_some() => 2,
            HirKind::Call if matches!(self.module.nodes()[node.children[0].0].kind, HirKind::VariantPath { owner, .. } if self.module.symbol(owner) == Some("Result") || node.children.len() == 1 && self.nominal_template(node.children[0], owner).is_some()) => 2,
            HirKind::Call if node.children.len() == 1 && self.callee_definition(node.children[0]).is_some_and(|id| {
                matches!(self.resolved.definitions[id.0].kind, DefinitionKind::Function(declaration) if self.module.generic_parameters(declaration).is_some())
            }) => 2,
            _ => self.array_priorities[id.0],
        }
    }

    // Keep the same receiver and callback requirements at each forwarding hop.
    pub(super) fn traversal_parameters(&self) -> (BTreeSet<HirId>, BTreeSet<HirId>) {
        let mut sources = BTreeSet::new();
        let mut visitors = BTreeSet::new();
        for (&function, signature) in &self.generic_signatures {
            if !signature.valid
                || !matches!(
                    self.module.nodes()[function.0].kind,
                    HirKind::Function { .. }
                )
            {
                continue;
            }
            for (&param, pattern) in self
                .module
                .function_parameters(function)
                .iter()
                .zip(&signature.parameters)
            {
                if self.module.nodes()[param.0].kind.passing_mode() != PassingMode::Read {
                    continue;
                }
                match pattern {
                    Pattern::Variable(i) if self.has_indexed_visitor(&signature.bounds, *i) => {
                        sources.insert(param);
                    }
                    Pattern::Function(modes, types)
                        if modes.as_slice() == [PassingMode::Read; 2]
                            && matches!(types.last(), Some(Pattern::Concrete(t)) if self.ty(*t) == Type::Unit) =>
                    {
                        visitors.insert(param);
                    }
                    _ => {}
                }
            }
        }
        (sources, visitors)
    }

    // A capturing callback can stop inference before specialization. Refine
    // its diagnostic without inventing a type or enabling code generation.
    fn check_forwarded_visitors(&mut self, call: &Call) {
        let Some(mapping) = self.argument_mappings[call.id.0].as_ref() else {
            return;
        };
        if !mapping.valid || !call.signature.valid {
            return;
        }
        let args = &self.module.nodes()[call.id.0].children[1..];
        let mut actuals = std::collections::BTreeMap::new();
        for (&arg, &slot) in args.iter().zip(&mapping.parameters) {
            let Some(at) = slot else { return };
            let Some(param) = self.parameter(call.definition, at) else {
                return;
            };
            actuals.insert(param, self.argument_value(arg));
        }
        for (&source, &receiver) in &actuals {
            let Some(targets) = self.visitors.traversals.get(&source) else {
                continue;
            };
            if !matches!(
                self.ty(self.result.type_table[receiver.0]),
                Type::Array(_) | Type::Map(..) | Type::Span(_) | Type::ReadOnlySpan(_)
            ) {
                continue;
            }
            let visitors = targets
                .iter()
                .filter_map(|param| actuals.get(param).copied())
                .collect::<Vec<_>>();
            for arg in visitors {
                self.visitor_conflict(receiver, arg);
            }
        }
    }

    pub(super) fn schedule_generic_argument(
        &mut self,
        mut call: Box<Call>,
        pending: &mut Vec<Work>,
    ) {
        let Some((argument, slot)) = call.arguments.next() else {
            if !call.valid && !self.visitors.traversals.is_empty() {
                self.check_forwarded_visitors(&call);
            }
            if call.valid {
                let mut budget = MAX_TYPE_ARGUMENT_NODES;
                let types = call
                    .variables
                    .iter()
                    .map(|&id| self.specialization_type(self.ty(id?), 0, &mut budget))
                    .collect::<Option<Vec<_>>>();
                if let Some(types) = types {
                    if matches!(
                        self.module.nodes()[call.template.0].kind,
                        HirKind::Struct { .. }
                    ) || self.check_interface_arguments(
                        call.id,
                        call.template,
                        &call.signature.bounds,
                        &types,
                    ) {
                        self.result.specialization_requests.push(Request {
                            template: call.template,
                            types,
                            head: self.module.nodes()[call.id.0].children[0],
                            type_only: false,
                        });
                    }
                } else {
                    let span = self.module.nodes()[call.id.0].span;
                    let declaration = self.module.generic_parameters(call.template);
                    let unresolved = call.variables.iter().position(Option::is_none);
                    if let Some((i, (symbol, declared))) =
                        unresolved.and_then(|i| Some((i, declaration?.get(i)?)))
                    {
                        let name = self.module.symbol(*symbol).unwrap_or("?");
                        let constraints = self.inference_constraints(
                            call.template,
                            &call.signature.bounds,
                            &call.variables,
                            i,
                        );
                        self.report(2101, span, &format!("cannot infer type argument {name}; annotate an argument or the result{constraints}"), Some(*declared));
                    } else {
                        self.report(
                            8901,
                            span,
                            "generic type argument is too deeply nested or too large",
                            Some(self.module.nodes()[call.template.0].span),
                        );
                        let trace = self
                            .module
                            .specialization_trace(self.module.nodes()[call.id.0].children[0]);
                        if trace.len() > 1 {
                            let diagnostic = self.result.diagnostics.last_mut().unwrap();
                            diagnostic.secondary.push(Label {
                                span: *trace.last().unwrap(),
                                message: "specialization chain starts here".into(),
                            });
                            diagnostic
                                .notes
                                .push(format!("expansion chain contains {} requests", trace.len()));
                        }
                    }
                }
            }
            self.set(call.id, Type::Error);
            return;
        };
        let argument_kind =
            &self.module.nodes()[self.module.ungroup(self.argument_value(argument)).0].kind;
        let expected = slot.and_then(|at| {
            let pattern = &call.signature.parameters[at];
            if matches!(argument_kind, HirKind::Name(_))
                && !matches!(pattern, Pattern::Concrete(_) | Pattern::Function(..))
            {
                return None;
            }
            self.generic_hint(pattern, &call.variables, argument, true)
                .or_else(|| {
                    if !matches!(pattern, Pattern::Function(..))
                        || call.signature.bounds.is_empty()
                        || !self.overloaded_argument(argument)
                    {
                        return None;
                    }
                    let hints = self.visitor_hints(&call.signature.bounds, &call.variables)?;
                    self.generic_hint(pattern, &hints, argument, true)
                })
        });
        let cx = Context {
            expected,
            expected_span: None,
            direct_callee: false,
            ..call.context
        };
        self.allow_change_argument(argument, Some(call.definition), slot);
        if let Some(slot) = slot {
            pending.push(Work::GenericArgumentResult(call, argument, slot));
        } else {
            pending.push(Work::GenericArgument(call));
        }
        pending.push(Work::Enter(argument, cx));
    }

    pub(super) fn infer_overload(
        &mut self,
        template: HirId,
        arguments: &[(usize, TypeId, PassingMode)],
        head: HirId,
        pointer_result: Option<TypeId>,
    ) -> Option<(Vec<u8>, Request)> {
        let signature = self.generic_signatures.get(&template)?.clone();
        if !signature.valid {
            return None;
        }
        let mut variables = vec![None; signature.variables];
        if let Some(result) = pointer_result {
            if !self.unify_generic(&signature.returned, result, &mut variables, false) {
                return None;
            }
        }
        let mut costs = Vec::new();
        for &(at, actual, mode) in arguments {
            let pattern = signature.parameters.get(at)?;
            if let Pattern::Concrete(expected) = pattern {
                if actual == *expected {
                    costs.push(0);
                } else if pointer_result.is_none()
                    && mode != PassingMode::Change
                    && self.ty(actual).widens_to(self.ty(*expected))
                {
                    costs.push(1);
                } else {
                    return None;
                }
            } else if self.unify_generic(pattern, actual, &mut variables, false) {
                costs.push(0);
            } else {
                return None;
            }
        }
        let mut budget = MAX_TYPE_ARGUMENT_NODES;
        let types = variables
            .into_iter()
            .map(|id| self.specialization_type(self.ty(id?), 0, &mut budget))
            .collect::<Option<Vec<_>>>()?;
        if !signature
            .bounds
            .iter()
            .all(|bound| self.satisfies_bound(bound, &types))
        {
            return None;
        }
        Some((
            costs,
            Request {
                template,
                types,
                head,
                type_only: false,
            },
        ))
    }

    pub(super) fn infer_generic_argument(&mut self, call: &mut Call, argument: HirId, at: usize) {
        let value = self.argument_value(argument);
        let mut actual = self.result.type_table[value.0];
        // A capturing visitor has no bare pointer type before lifting. Use the
        // collection's contract to request a concrete body. The next round
        // checks the lifted pointer, including its real parameters and result.
        if self.ty(actual) == Type::Error
            && call.valid
            && matches!(call.signature.parameters[at], Pattern::Function(..))
            && self
                .parameter(call.definition, at)
                .is_some_and(|param| self.scalar_visitor(value, param))
        {
            let hints = self.visitor_hints(&call.signature.bounds, &call.variables);
            let variables = hints.as_deref().unwrap_or(&call.variables);
            if let Some(expected) =
                self.generic_hint(&call.signature.parameters[at], variables, argument, true)
            {
                actual = expected;
            }
        }
        if self.ty(actual) == Type::Error {
            call.valid = false;
            return;
        }
        let mut conflict = None;
        if call.signature.valid
            && !self.unify_with_conflict(
                &call.signature.parameters[at],
                actual,
                &mut call.variables,
                true,
                &mut conflict,
            )
        {
            let mut message =
                String::from("incompatible type argument inferred from this argument");
            if let Some((expected, found)) = conflict {
                message.push_str(&format!(
                    ": expected {}, found {}. Check the other arguments and the result annotation",
                    self.inferred_name(expected),
                    self.inferred_name(found)
                ));
            }
            self.report(
                2101,
                self.module.nodes()[argument.0].span,
                &message,
                self.argument_expected_span(call.definition, at, false),
            );
            call.valid = false;
        }
    }

    pub(super) fn inferred_name(&self, id: TypeId) -> String {
        // Reuse canonical specialization types with a small diagnostic budget.
        self.specialization_type(self.ty(id), 0, &mut 64)
            .and_then(|ty| self.argument_name(&ty, &mut 64))
            .unwrap_or_else(|| "...".into())
    }

    pub(super) fn argument_name(
        &self,
        ty: &SpecializationType,
        remaining: &mut usize,
    ) -> Option<String> {
        // Nominal arguments form a shared graph outside the canonical type tree.
        *remaining = remaining.checked_sub(1)?;
        let mut list = |args: &[SpecializationType]| {
            args.iter()
                .map(|t| self.argument_name(t, remaining))
                .collect::<Option<Vec<_>>>()
                .map(|names| names.join(", "))
        };
        Some(match ty {
            SpecializationType::Primitive(name) => (*name).into(),
            SpecializationType::Tuple(fields) => format!("({})", list(fields)?),
            SpecializationType::Nominal(id) => {
                let name = self
                    .resolved
                    .declaration_ids
                    .get(id.0)
                    .copied()
                    .flatten()
                    .map(|def| {
                        self.resolved.definitions[def.0]
                            .name
                            .split("$mono")
                            .next()
                            .unwrap_or_default()
                            .to_owned()
                    })?;
                match self.module.specialization_arguments(*id) {
                    Some(args) if !args.is_empty() => format!("{name}<{}>", list(args)?),
                    _ => name,
                }
            }
            SpecializationType::Builtin(BuiltinType::Pointer { mutable }, args) => {
                format!("*{}{}", if *mutable { "change " } else { "" }, list(args)?)
            }
            SpecializationType::Builtin(BuiltinType::FixedArray(n), args) => {
                format!("FixedArray<{}, {n}>", list(args)?)
            }
            SpecializationType::Builtin(kind, args) if args.is_empty() => format!("{kind:?}"),
            SpecializationType::Builtin(kind, args) => format!("{kind:?}<{}>", list(args)?),
            SpecializationType::FunctionPointer(args, result) => {
                let parameters = args
                    .iter()
                    .map(|(mode, ty)| {
                        let prefix = match mode {
                            PassingMode::Read => "",
                            PassingMode::Take => "take ",
                            PassingMode::Change => "change ",
                        };
                        Some(format!("{prefix}{}", self.argument_name(ty, remaining)?))
                    })
                    .collect::<Option<Vec<_>>>()?;
                format!(
                    "func({}) -> {}",
                    parameters.join(", "),
                    self.argument_name(result, remaining)?
                )
            }
        })
    }

    pub(super) fn generic_pattern(
        &mut self,
        id: HirId,
        variables: &[(nova_hir::SymbolId, Span)],
    ) -> Pattern {
        let node = &self.module.nodes()[id.0];
        if let HirKind::TypeName(name) = node.kind {
            if let Some(index) = variables.iter().position(|&(variable, _)| variable == name) {
                return Pattern::Variable(index);
            }
        }
        if node.kind == HirKind::FunctionType {
            let (&result, params) = node.children.split_last().expect("function result");
            let mut modes = Vec::new();
            let mut types = Vec::new();
            for p in params {
                let param = &self.module.nodes()[p.0];
                modes.push(param.kind.passing_mode());
                types.push(self.generic_pattern(param.children[0], variables));
            }
            types.push(self.generic_pattern(result, variables));
            return Pattern::Function(modes, types);
        }
        if node.kind == HirKind::TupleType {
            return Pattern::Tuple(
                node.children
                    .iter()
                    .map(|&child| self.generic_pattern(child, variables))
                    .collect(),
            );
        }
        if let HirKind::GenericType { name, .. } = node.kind {
            if let Some(index) = variables.iter().position(|&(variable, _)| variable == name) {
                self.report(
                    2101,
                    node.span,
                    "a type parameter cannot take type arguments",
                    Some(variables[index].1),
                );
                return Pattern::Concrete(self.result.types.intern(Type::Error));
            }
            if let Some(pattern) = self.generic_alias_pattern(id, name, variables) {
                return pattern;
            }
            if let Some(template) = self.nominal_template(id, name) {
                if !self.check_nominal_arity(id, template) {
                    return Pattern::Concrete(self.result.types.intern(Type::Error));
                }
                return Pattern::Nominal(
                    template,
                    node.children
                        .iter()
                        .map(|&arg| self.generic_pattern(arg, variables))
                        .collect(),
                );
            }
        }
        let builtin = match node.kind {
            HirKind::FixedArrayType { length, .. } => Some(BuiltinType::FixedArray(length)),
            HirKind::BuiltinType(kind) => Some(kind),
            HirKind::NullableType => Some(BuiltinType::Option),
            HirKind::GenericType { name, .. } if self.builtin_array(id, name) => {
                Some(BuiltinType::Array)
            }
            HirKind::GenericType { name, .. } if self.type_definition(id, name).is_none() => {
                match self.module.symbol(name) {
                    Some("Atomic") => Some(BuiltinType::Atomic),
                    Some("Mutex") => Some(BuiltinType::Mutex),
                    Some("Guard") => Some(BuiltinType::Guard),
                    Some("Span") => Some(BuiltinType::Span),
                    Some("ReadOnlySpan") => Some(BuiltinType::ReadOnlySpan),
                    Some("Option") => Some(BuiltinType::Option),
                    Some("Map") => Some(BuiltinType::Map),
                    Some("Result") => Some(BuiltinType::Result),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(builtin) = builtin {
            if node.children.len()
                != if matches!(builtin, BuiltinType::Result | BuiltinType::Map) {
                    2
                } else {
                    1
                }
            {
                self.report(
                    2101,
                    node.span,
                    "type constructor arguments do not match its arity",
                    None,
                );
                return Pattern::Concrete(self.result.types.intern(Type::Error));
            }
            return Pattern::Builtin(
                builtin,
                node.children
                    .iter()
                    .map(|&child| self.generic_pattern(child, variables))
                    .collect(),
            );
        }
        Pattern::Concrete(self.type_syntax(id))
    }

    pub(super) fn unify_generic(
        &mut self,
        pattern: &Pattern,
        actual: TypeId,
        variables: &mut [Option<TypeId>],
        allow_widening: bool,
    ) -> bool {
        self.unify_with_conflict(pattern, actual, variables, allow_widening, &mut None)
    }

    fn unify_with_conflict(
        &mut self,
        pattern: &Pattern,
        actual: TypeId,
        variables: &mut [Option<TypeId>],
        allow_widening: bool,
        conflict: &mut Option<(TypeId, TypeId)>,
    ) -> bool {
        let ty = self.ty(actual);
        let (patterns, types) = match pattern {
            Pattern::Variable(index) => {
                let expected = *variables[*index].get_or_insert(actual);
                if expected != actual {
                    *conflict = Some((expected, actual));
                    return false;
                }
                return true;
            }
            Pattern::Concrete(expected) => {
                return *expected == actual || allow_widening && ty.widens_to(self.ty(*expected))
            }
            Pattern::Function(modes, children) => {
                let Type::FunctionPointer(id) = ty else {
                    return false;
                };
                let sig = &self.result.function_pointer_signatures[id.0];
                if !sig.parameters.iter().map(|p| p.0).eq(modes.iter().copied()) {
                    return false;
                }
                let actuals = sig
                    .parameters
                    .iter()
                    .map(|p| p.1)
                    .chain([sig.result])
                    .collect::<Vec<_>>();
                // Function pointer ABI requires exact parameter and return types.
                return children.iter().zip(actuals).all(|(child, actual)| {
                    self.unify_with_conflict(child, actual, variables, false, conflict)
                });
            }
            Pattern::Tuple(fields) => {
                let Type::Tuple(id) = ty else { return false };
                if self.result.fixed_arrays.contains_key(&id) {
                    return false;
                }
                (
                    fields,
                    self.result.structs[&id]
                        .fields
                        .iter()
                        .map(|field| field.ty)
                        .collect(),
                )
            }
            Pattern::Builtin(kind, children) => {
                let Some(types) = self.builtin_components(ty, *kind) else {
                    return false;
                };
                (children, types)
            }
            Pattern::Nominal(template, children) => {
                let index = match ty {
                    Type::Struct(id) => id.0,
                    Type::Enum(id) if !self.result.sums.contains_key(&id) => id.0,
                    _ => return false,
                };
                let Some(DefinitionKind::Struct(instance) | DefinitionKind::Enum(instance)) = self
                    .resolved
                    .definitions
                    .get(index)
                    .map(|definition| definition.kind)
                else {
                    return false;
                };
                if self.module.specialization_template(instance) != Some(*template) {
                    return false;
                }
                let arguments = self
                    .module
                    .nominal_arguments(instance)
                    .expect("concrete nominal type");
                return arguments.len() == children.len()
                    && children.iter().zip(arguments).all(|(child, arg)| {
                        self.unify_with_conflict(
                            child,
                            self.result.type_table[arg.0],
                            variables,
                            false,
                            conflict,
                        )
                    });
            }
        };
        patterns.len() == types.len()
            && patterns.iter().zip(types).all(|(child, ty)| {
                let id = self.result.types.intern(ty);
                self.unify_with_conflict(child, id, variables, allow_widening, conflict)
            })
    }

    pub(super) fn generic_hint(
        &mut self,
        pattern: &Pattern,
        variables: &[Option<TypeId>],
        origin: HirId,
        ready: bool,
    ) -> Option<TypeId> {
        match pattern {
            Pattern::Variable(index) => variables[*index],
            Pattern::Concrete(ty) => Some(*ty),
            Pattern::Tuple(fields) => {
                let elements = fields
                    .iter()
                    .map(|field| {
                        self.generic_hint(field, variables, origin, ready)
                            .map(|id| self.ty(id))
                    })
                    .collect::<Option<Vec<_>>>()?;
                let ty = self.intern_tuple(origin, elements, ready);
                Some(self.result.types.intern(ty))
            }
            Pattern::Function(modes, children) => {
                let mut types = children
                    .iter()
                    .map(|child| self.generic_hint(child, variables, origin, ready))
                    .collect::<Option<Vec<_>>>()?;
                let result = types.pop()?;
                let parameters = modes.iter().copied().zip(types).collect();
                let ty = self.intern_function_pointer(
                    origin,
                    FunctionPointerSignature { parameters, result },
                );
                Some(self.result.types.intern(ty))
            }
            Pattern::Builtin(kind, children) => {
                let args = children
                    .iter()
                    .map(|child| self.generic_hint(child, variables, origin, ready))
                    .collect::<Option<Vec<_>>>()?;
                Some(self.instantiate_builtin(*kind, &args, origin, ready))
            }
            Pattern::Nominal(template, children) => {
                let args = children
                    .iter()
                    .map(|child| self.generic_hint(child, variables, origin, ready))
                    .collect::<Option<Vec<_>>>()?;
                let ty = self.nominal_instance(*template, &args, origin);
                Some(self.result.types.intern(ty))
            }
        }
    }

    pub(super) fn instantiate_builtin(
        &mut self,
        kind: BuiltinType,
        arguments: &[TypeId],
        origin: HirId,
        ready: bool,
    ) -> TypeId {
        let ty = match (kind, arguments) {
            (BuiltinType::File, &[]) => Type::File,
            (BuiltinType::FileMode, &[]) => self.prelude_enum(nova_types::FILE_MODE),
            (BuiltinType::IoErrorKind, &[]) => self.prelude_enum(nova_types::IO_ERROR_KIND),
            (BuiltinType::IoError, &[]) => self.prelude_enum(nova_types::IO_ERROR),
            (BuiltinType::MemoryOrder, &[]) => self.prelude_enum(nova_types::MEMORY_ORDER),
            (BuiltinType::AtomicOrderError, &[]) => {
                self.prelude_enum(nova_types::ATOMIC_ORDER_ERROR)
            }
            (BuiltinType::ThreadHandle, &[]) => self.prelude_enum(nova_types::THREAD_HANDLE),
            (BuiltinType::ThreadError, &[]) => self.prelude_enum(nova_types::THREAD_ERROR),
            (BuiltinType::MutexError, &[]) => self.prelude_enum(nova_types::MUTEX_ERROR),
            (BuiltinType::Mutex, &[payload]) => {
                self.intern_lock_handle(origin, LockKind::Mutex, payload)
            }
            (BuiltinType::Guard, &[payload]) => {
                self.intern_lock_handle(origin, LockKind::Guard, payload)
            }
            (BuiltinType::BoundaryError, &[]) => self.prelude_enum(nova_types::BOUNDARY_ERROR),
            (BuiltinType::Utf8Error, &[]) => self.prelude_enum(nova_types::UTF8_ERROR),
            (BuiltinType::ParseError, &[]) => self.prelude_enum(nova_types::PARSE_ERROR),
            (BuiltinType::EnvError, &[]) => self.prelude_enum(nova_types::ENV_ERROR),
            (BuiltinType::Instant, &[]) => self.prelude_enum(nova_types::INSTANT),
            (BuiltinType::Duration, &[]) => self.prelude_enum(nova_types::DURATION),
            (BuiltinType::Timestamp, &[]) => self.prelude_enum(nova_types::TIMESTAMP),
            (BuiltinType::RandomError, &[]) => self.prelude_enum(nova_types::RANDOM_ERROR),
            (BuiltinType::RandomState, &[]) => self.prelude_enum(nova_types::RANDOM_STATE),
            (BuiltinType::Map, &[key, value]) => self.map_type(origin, key, value),
            (BuiltinType::FixedArray(length), &[element]) => {
                self.intern_fixed_array(origin, element, length, self.module.nodes()[origin.0].span)
            }
            (BuiltinType::Array, &[element]) => Type::Array(element),
            (BuiltinType::Atomic, &[element]) => self.atomic_of(origin, self.ty(element)),
            (BuiltinType::Pointer { mutable }, &[pointee]) => {
                let element = self.ty(pointee);
                if element == Type::Error {
                    Type::Error
                } else if element.numeric() || element == Type::Unit {
                    Type::RawPointer { pointee, mutable }
                } else {
                    self.report(
                        5101,
                        self.module.nodes()[origin.0].span,
                        "C pointers require a fixed-width numeric or void pointee",
                        None,
                    );
                    Type::Error
                }
            }
            (BuiltinType::Shared | BuiltinType::Weak, &[element]) => {
                self.handle_type(origin, element, kind == BuiltinType::Weak)
            }
            (BuiltinType::Span, &[element]) => Type::Span(element),
            (BuiltinType::ReadOnlySpan, &[element]) => Type::ReadOnlySpan(element),
            (BuiltinType::Option | BuiltinType::Result, arguments) => self.intern_sum(
                origin,
                SumKey {
                    family: if kind == BuiltinType::Option {
                        SumFamily::Option
                    } else {
                        SumFamily::Result
                    },
                    arguments: arguments.iter().map(|&id| self.ty(id)).collect(),
                },
                ready,
            ),
            _ => {
                self.report(
                    2101,
                    self.module.nodes()[origin.0].span,
                    "type constructor arguments do not match its arity",
                    None,
                );
                Type::Error
            }
        };
        self.result.types.intern(ty)
    }

    fn builtin_components(&self, ty: Type, kind: BuiltinType) -> Option<Vec<Type>> {
        match (ty, kind) {
            (Type::Enum(id), BuiltinType::Atomic) => Some(vec![nova_types::atomic_kind(id)?.ty()]),
            (Type::Enum(id), BuiltinType::Mutex | BuiltinType::Guard) => {
                let expected = if kind == BuiltinType::Mutex {
                    LockKind::Mutex
                } else {
                    LockKind::Guard
                };
                if LockKind::of(id)? != expected {
                    return None;
                }
                Some(vec![self.ty(*self.result.lock_payloads.get(&id)?)])
            }
            (Type::RawPointer { pointee, mutable }, BuiltinType::Pointer { mutable: expected })
                if mutable == expected =>
            {
                Some(vec![self.ty(pointee)])
            }
            (Type::Tuple(id), BuiltinType::FixedArray(n))
                if self.result.structs[&id].fields.len() == n =>
            {
                Some(vec![self.ty(*self.result.fixed_arrays.get(&id)?)])
            }
            (Type::Map(k, v), BuiltinType::Map) => Some(vec![self.ty(k), self.ty(v)]),
            (Type::Shared(element), BuiltinType::Shared)
            | (Type::Weak(element), BuiltinType::Weak)
            | (Type::Array(element), BuiltinType::Array)
            | (Type::Span(element), BuiltinType::Span)
            | (Type::ReadOnlySpan(element), BuiltinType::ReadOnlySpan) => {
                Some(vec![self.ty(element)])
            }
            (Type::Enum(id), BuiltinType::Option | BuiltinType::Result) => {
                let key = self.result.sums.get(&id)?;
                ((kind == BuiltinType::Option) == (key.family == SumFamily::Option))
                    .then(|| key.arguments.clone())
            }
            _ => None,
        }
    }

    pub(super) fn specialization_type(
        &self,
        ty: Type,
        depth: usize,
        budget: &mut usize,
    ) -> Option<SpecializationType> {
        if depth >= 64 || *budget == 0 {
            return None;
        }
        *budget -= 1;
        let primitive = match ty {
            Type::Unit => "void",
            Type::String => "string",
            Type::File => return Some(SpecializationType::Builtin(BuiltinType::File, vec![])),
            Type::Enum(nova_types::BOUNDARY_ERROR) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::BoundaryError,
                    vec![],
                ));
            }
            Type::Enum(nova_types::UTF8_ERROR) => {
                return Some(SpecializationType::Builtin(BuiltinType::Utf8Error, vec![]));
            }
            Type::Enum(nova_types::PARSE_ERROR) => {
                return Some(SpecializationType::Builtin(BuiltinType::ParseError, vec![]));
            }
            Type::Enum(nova_types::ENV_ERROR) => {
                return Some(SpecializationType::Builtin(BuiltinType::EnvError, vec![]));
            }
            Type::Enum(nova_types::INSTANT) => {
                return Some(SpecializationType::Builtin(BuiltinType::Instant, vec![]));
            }
            Type::Enum(nova_types::DURATION) => {
                return Some(SpecializationType::Builtin(BuiltinType::Duration, vec![]));
            }
            Type::Enum(nova_types::TIMESTAMP) => {
                return Some(SpecializationType::Builtin(BuiltinType::Timestamp, vec![]));
            }
            Type::Enum(nova_types::RANDOM_ERROR) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::RandomError,
                    vec![],
                ));
            }
            Type::Enum(nova_types::RANDOM_STATE) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::RandomState,
                    vec![],
                ));
            }
            Type::Enum(nova_types::FILE_MODE) => {
                return Some(SpecializationType::Builtin(BuiltinType::FileMode, vec![]));
            }
            Type::Enum(nova_types::IO_ERROR_KIND) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::IoErrorKind,
                    vec![],
                ));
            }
            Type::Enum(nova_types::IO_ERROR) => {
                return Some(SpecializationType::Builtin(BuiltinType::IoError, vec![]));
            }
            Type::Enum(nova_types::MEMORY_ORDER) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::MemoryOrder,
                    vec![],
                ));
            }
            Type::Enum(nova_types::ATOMIC_ORDER_ERROR) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::AtomicOrderError,
                    vec![],
                ));
            }
            Type::Enum(nova_types::THREAD_HANDLE) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::ThreadHandle,
                    vec![],
                ));
            }
            Type::Enum(nova_types::THREAD_ERROR) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::ThreadError,
                    vec![],
                ));
            }
            Type::Enum(nova_types::MUTEX_ERROR) => {
                return Some(SpecializationType::Builtin(BuiltinType::MutexError, vec![]));
            }
            Type::Struct(_) | Type::Enum(_) => {
                let id = ty.aggregate()?.0;
                if let Some(kind) = nova_types::atomic_kind(EnumId(id)) {
                    return Some(SpecializationType::Builtin(
                        BuiltinType::Atomic,
                        vec![self.specialization_type(kind.ty(), depth + 1, budget)?],
                    ));
                }
                if let Some(&payload) = self.result.lock_payloads.get(&EnumId(id)) {
                    let builtin = match LockKind::of(EnumId(id))? {
                        LockKind::Mutex => BuiltinType::Mutex,
                        LockKind::Guard => BuiltinType::Guard,
                    };
                    return Some(SpecializationType::Builtin(
                        builtin,
                        vec![self.specialization_type(self.ty(payload), depth + 1, budget)?],
                    ));
                }
                if let Some(sum) = self.result.sums.get(&EnumId(id)) {
                    let kind = if sum.family == SumFamily::Option {
                        BuiltinType::Option
                    } else {
                        BuiltinType::Result
                    };
                    let children = sum
                        .arguments
                        .iter()
                        .map(|&ty| self.specialization_type(ty, depth + 1, budget))
                        .collect::<Option<Vec<_>>>()?;
                    return Some(SpecializationType::Builtin(kind, children));
                }
                let (DefinitionKind::Struct(declaration) | DefinitionKind::Enum(declaration)) =
                    self.resolved.definitions.get(id)?.kind
                else {
                    return None;
                };
                return Some(SpecializationType::Nominal(declaration));
            }
            Type::Tuple(id) => {
                if let Some(&element) = self.result.fixed_arrays.get(&id) {
                    let n = self.result.structs[&id].fields.len();
                    return Some(SpecializationType::Builtin(
                        BuiltinType::FixedArray(n),
                        vec![self.specialization_type(self.ty(element), depth + 1, budget)?],
                    ));
                }
                let fields = self
                    .result
                    .structs
                    .get(&id)?
                    .fields
                    .iter()
                    .map(|field| self.specialization_type(field.ty, depth + 1, budget))
                    .collect::<Option<Vec<_>>>()?;
                return Some(SpecializationType::Tuple(fields));
            }
            Type::RawPointer { pointee, mutable } => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::Pointer { mutable },
                    vec![self.specialization_type(self.ty(pointee), depth + 1, budget)?],
                ));
            }
            Type::Map(k, v) => {
                return Some(SpecializationType::Builtin(
                    BuiltinType::Map,
                    vec![
                        self.specialization_type(self.ty(k), depth + 1, budget)?,
                        self.specialization_type(self.ty(v), depth + 1, budget)?,
                    ],
                ))
            }
            Type::Array(id)
            | Type::Shared(id)
            | Type::Weak(id)
            | Type::Span(id)
            | Type::ReadOnlySpan(id) => {
                let kind = match ty {
                    Type::Array(_) => BuiltinType::Array,
                    Type::Shared(_) => BuiltinType::Shared,
                    Type::Weak(_) => BuiltinType::Weak,
                    Type::Span(_) => BuiltinType::Span,
                    _ => BuiltinType::ReadOnlySpan,
                };
                return Some(SpecializationType::Builtin(
                    kind,
                    vec![self.specialization_type(self.ty(id), depth + 1, budget)?],
                ));
            }
            Type::FunctionPointer(id) => {
                let signature = &self.result.function_pointer_signatures[id.0];
                let parameters = signature
                    .parameters
                    .iter()
                    .map(|&(mode, id)| {
                        Some((
                            mode,
                            self.specialization_type(self.ty(id), depth + 1, budget)?,
                        ))
                    })
                    .collect::<Option<_>>()?;
                let result =
                    self.specialization_type(self.ty(signature.result), depth + 1, budget)?;
                return Some(SpecializationType::FunctionPointer(
                    parameters,
                    Box::new(result),
                ));
            }
            other => scalar_name(other)?,
        };
        Some(SpecializationType::Primitive(primitive))
    }
}

pub(super) fn scalar_name(ty: Type) -> Option<&'static str> {
    Some(match ty {
        Type::Bool => "bool",
        Type::Char => "char",
        Type::Int8 => "int8",
        Type::Int16 => "int16",
        Type::Int32 => "int32",
        Type::Int64 => "int64",
        Type::UInt8 => "uint8",
        Type::UInt16 => "uint16",
        Type::UInt32 => "uint32",
        Type::UInt64 => "uint64",
        Type::Float32 => "float32",
        Type::Float64 => "float64",
        _ => return None,
    })
}
