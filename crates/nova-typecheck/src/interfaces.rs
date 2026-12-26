use crate::generics::{Pattern, MAX_TYPE_ARGUMENT_NODES};
use crate::{Checker, DefId, DefinitionKind, HirId, HirKind, Resolution, Span, Type, TypeId};
use nova_hir::{BuiltinType, PassingMode, SpecializationType, SymbolId, Visibility};
use nova_types::{EnumId, StructId};
use std::collections::BTreeMap;
use std::rc::Rc;

struct Requirement {
    pure: bool,
    declaration: HirId,
    receiver: PassingMode,
    parameters: Vec<(SymbolId, PassingMode, Pattern)>,
    returned: Pattern,
}

pub(super) struct Interface {
    parameters: usize,
    methods: BTreeMap<SymbolId, Requirement>,
    valid: bool,
}

type Witness = BTreeMap<usize, DefId>;
type Contracts = BTreeMap<Vec<SpecializationType>, Witness>;
pub(super) type Implementations = BTreeMap<(usize, usize), Contracts>;

pub(super) struct Bound {
    index: usize,
    interface: DefId,
    arguments: Vec<Argument>,
    span: Span,
}

impl Bound {
    fn dependencies(&self) -> Vec<usize> {
        let mut result = Vec::new();
        let mut stack = self.arguments.iter().rev().collect::<Vec<_>>();
        while let Some(arg) = stack.pop() {
            match arg {
                Argument::Variable(i) => result.push(*i),
                Argument::Concrete(_) => {}
                Argument::Tuple(args)
                | Argument::Function(_, args)
                | Argument::Builtin(_, args)
                | Argument::Nominal(_, args) => stack.extend(args.iter().rev()),
            }
        }
        result
    }

    // A cycle is context for a missing witness, never an error by itself.
    // Only the failing constraint may supply the first edge of the path.
    fn cycle_path(&self, bounds: &[Self], count: usize) -> Option<Vec<usize>> {
        let first = self.dependencies();
        if first.is_empty() {
            return None;
        }
        let mut edges = vec![Vec::new(); count];
        edges[self.index] = first;
        for other in bounds {
            if other.index != self.index {
                edges[other.index].extend(other.dependencies());
            }
        }
        let mut parent = vec![None; count];
        let mut queue = std::collections::VecDeque::from([self.index]);
        while let Some(at) = queue.pop_front() {
            for &next in &edges[at] {
                if next == self.index {
                    let mut path = vec![next, at];
                    let mut cursor = at;
                    while let Some(prev) = parent[cursor] {
                        path.push(prev);
                        cursor = prev;
                    }
                    path.reverse();
                    return Some(path);
                }
                if parent[next].is_none() {
                    parent[next] = Some(at);
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

/// Canonical interface arguments retain references to generic function parameters.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
enum Argument {
    Variable(usize),
    Concrete(SpecializationType),
    Tuple(Vec<Self>),
    Function(Vec<PassingMode>, Vec<Self>),
    Builtin(BuiltinType, Vec<Self>),
    Nominal(HirId, Vec<Self>),
}

impl Argument {
    /// Different concrete constructors prove that two implementations are disjoint.
    fn may_overlap(&self, other: &Self) -> bool {
        let (left, right) = match (self, other) {
            (Self::Variable(_), _) | (_, Self::Variable(_)) => return true,
            (Self::Concrete(a), Self::Concrete(b)) => return a == b,
            (Self::Function(x, a), Self::Function(y, b)) if x == y => (a, b),
            (Self::Tuple(a), Self::Tuple(b)) => (a, b),
            (Self::Builtin(x, a), Self::Builtin(y, b)) if x == y => (a, b),
            (Self::Nominal(x, a), Self::Nominal(y, b)) if x == y => (a, b),
            _ => return false,
        };
        left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a.may_overlap(b))
    }

    fn concrete(ty: SpecializationType) -> Self {
        match ty {
            SpecializationType::FunctionPointer(parameters, result) => {
                let (modes, mut args): (Vec<_>, Vec<_>) = parameters
                    .into_iter()
                    .map(|(m, t)| (m, Self::concrete(t)))
                    .unzip();
                args.push(Self::concrete(*result));
                Self::Function(modes, args)
            }
            SpecializationType::Tuple(types) => {
                Self::Tuple(types.into_iter().map(Self::concrete).collect())
            }
            SpecializationType::Builtin(kind, types) => {
                Self::Builtin(kind, types.into_iter().map(Self::concrete).collect())
            }
            _ => Self::Concrete(ty),
        }
    }

    fn matches(
        &self,
        module: &nova_hir::Module,
        actual: &SpecializationType,
        variables: &[SpecializationType],
    ) -> bool {
        match (self, actual) {
            (Self::Variable(index), _) => &variables[*index] == actual,
            (Self::Concrete(expected), _) => expected == actual,
            (
                Self::Function(modes, patterns),
                SpecializationType::FunctionPointer(parameters, result),
            ) => {
                modes.len() == parameters.len()
                    && modes
                        .iter()
                        .zip(patterns)
                        .zip(parameters)
                        .all(|((m, p), (mode, t))| m == mode && p.matches(module, t, variables))
                    && patterns[modes.len()].matches(module, result, variables)
            }
            (Self::Tuple(patterns), SpecializationType::Tuple(types)) => {
                Self::match_list(module, patterns, types, variables)
            }
            (Self::Builtin(kind, patterns), SpecializationType::Builtin(other, types)) => {
                kind == other && Self::match_list(module, patterns, types, variables)
            }
            (Self::Nominal(template, patterns), SpecializationType::Nominal(instance)) => {
                module.specialization_template(*instance) == Some(*template)
                    && module
                        .specialization_arguments(*instance)
                        .is_some_and(|args| Self::match_list(module, patterns, args, variables))
            }
            _ => false,
        }
    }

    fn match_list(
        module: &nova_hir::Module,
        patterns: &[Self],
        types: &[SpecializationType],
        variables: &[SpecializationType],
    ) -> bool {
        patterns.len() == types.len()
            && patterns
                .iter()
                .zip(types)
                .all(|(pattern, ty)| pattern.matches(module, ty, variables))
    }
}

#[derive(Default)]
struct ReceiverPaths {
    parents: BTreeMap<HirId, (HirId, usize)>,
    annotations: BTreeMap<HirId, Pattern>,
}

pub(super) enum GenericReceiver {
    Constrained(usize),
    Rejected,
}

enum Component {
    Element,
    Tuple(Position),
    Field(SymbolId),
    StructField(Position),
    Payload(SymbolId, Position),
}

enum Position {
    Start(usize),
    End(usize),
}

impl Position {
    fn index(self, len: usize) -> Option<usize> {
        match self {
            Self::Start(at) => (at < len).then_some(at),
            Self::End(offset) => len.checked_sub(offset),
        }
    }
}

impl Checker<'_> {
    // Map types can occur in declarations before interface collection. Resolve
    // the two witnesses only after all concrete signatures have been checked.
    pub(super) fn check_map_keys(&mut self) {
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..self.result.type_table.len() {
            let Type::Map(key, _) = self.ty(self.result.type_table[i]) else {
                continue;
            };
            let Type::Struct(owner) = self.ty(key) else {
                continue;
            };
            if !seen.insert(owner) {
                continue;
            }
            let hash = self.map_method(owner, "Hash", "hash", &[key], Type::UInt64);
            let equals = self.map_method(owner, "Equality", "equals", &[key, key], Type::Bool);
            if let (Some(hash), Some(equals)) = (hash, equals) {
                if self
                    .result
                    .structs
                    .get(&owner)
                    .is_some_and(|shape| !shape.class)
                {
                    self.result.map_key_methods.insert(owner, (hash, equals));
                    continue;
                }
            }
            self.report(2101,self.module.nodes()[i].span,
                "Map struct keys require pure Hash.hash(self) -> uint64 and Equality.equals(self, other: Self) -> bool implementations",None);
        }
    }

    fn map_method(
        &self,
        owner: StructId,
        contract: &str,
        name: &str,
        parameters: &[TypeId],
        result: Type,
    ) -> Option<DefId> {
        let mut found = None;
        for (&(_, interface), contracts) in self
            .result
            .interface_implementations
            .range((owner.0, 0)..=(owner.0, usize::MAX))
        {
            if self.resolved.definitions[interface].name != contract {
                continue;
            }
            let Some(witness) = contracts.get(&Vec::new()) else {
                continue;
            };
            for &method in witness.values() {
                let definition = &self.resolved.definitions[method.0];
                if definition.name != name {
                    continue;
                }
                let DefinitionKind::Function(item) = definition.kind else {
                    return None;
                };
                let signature = self.result.signatures[method.0].as_ref()?;
                if found.is_some()
                    || signature.parameters != parameters
                    || self.ty(signature.return_type) != result
                    || !matches!(
                        self.module.nodes()[item.0].kind,
                        HirKind::Function { pure: Some(_), .. }
                    )
                    || self
                        .module
                        .function_parameters(item)
                        .iter()
                        .any(|p| self.module.nodes()[p.0].kind.passing_mode() != PassingMode::Read)
                {
                    return None;
                }
                found = Some(method);
            }
        }
        found
    }

    pub(super) fn collect_interfaces(&mut self) {
        if !self.module.has_interface_declarations() {
            return;
        }
        let self_symbol = self.module.nodes().iter().find_map(|node| match node.kind {
            HirKind::TypeName(name) if self.module.symbol(name) == Some("Self") => Some(name),
            _ => None,
        });
        for (index, def) in self.resolved.definitions.iter().enumerate() {
            let DefinitionKind::Interface(declaration) = def.kind else {
                continue;
            };
            let node = &self.module.nodes()[declaration.0];
            let HirKind::Interface {
                type_parameters, ..
            } = node.kind
            else {
                unreachable!();
            };
            let prior_diagnostics = self.result.diagnostics.len();
            let mut variables: Vec<_> = node.children[..type_parameters]
                .iter()
                .map(|&child| {
                    let HirKind::TypeParameter { name, name_span } =
                        self.module.nodes()[child.0].kind
                    else {
                        unreachable!();
                    };
                    (name, name_span)
                })
                .collect();
            self.check_type_parameters(&variables, "interface");
            if let Some(&(_, span)) = variables
                .iter()
                .find(|&&(name, _)| self.module.symbol(name) == Some("Self"))
            {
                self.report(
                    2002,
                    span,
                    "an interface type parameter cannot hide Self",
                    None,
                );
            }
            variables.extend(self_symbol.map(|symbol| (symbol, node.span)));
            let mut methods = BTreeMap::<SymbolId, Requirement>::new();
            for &method in &node.children[type_parameters..] {
                let signature = &self.module.nodes()[method.0];
                let HirKind::InterfaceMethod {
                    pure,
                    name,
                    name_span,
                    parameters,
                } = signature.kind
                else {
                    continue;
                };
                if let Some(previous) = methods.get(&name) {
                    self.report(
                        2002,
                        name_span,
                        "duplicate interface method",
                        Some(self.module.nodes()[previous.declaration.0].span),
                    );
                    continue;
                }
                let receiver = self.module.nodes()[signature.children[0].0]
                    .kind
                    .passing_mode();
                let mut arguments = Vec::new();
                let mut labels = BTreeMap::new();
                for &argument in &signature.children[1..parameters] {
                    let node = &self.module.nodes()[argument.0];
                    let HirKind::Parameter {
                        name, name_span, ..
                    } = node.kind
                    else {
                        continue;
                    };
                    if let Some(previous) = labels.insert(name, name_span) {
                        self.report(
                            2002,
                            name_span,
                            "duplicate interface parameter",
                            Some(previous),
                        );
                    }
                    let pattern = self.generic_pattern(node.children[0], &variables);
                    arguments.push((name, node.kind.passing_mode(), pattern));
                }
                let returned = self.generic_pattern(signature.children[parameters], &variables);
                methods.insert(
                    name,
                    Requirement {
                        pure: pure.is_some(),
                        declaration: method,
                        receiver,
                        parameters: arguments,
                        returned,
                    },
                );
            }
            self.interfaces.insert(
                index,
                Rc::new(Interface {
                    parameters: type_parameters,
                    methods,
                    valid: self.result.diagnostics.len() == prior_diagnostics,
                }),
            );
        }
        for (index, def) in self.resolved.definitions.iter().enumerate() {
            let (declaration, owner) = match def.kind {
                DefinitionKind::Struct(declaration) => (declaration, Type::Struct(StructId(index))),
                DefinitionKind::Enum(declaration) => (declaration, Type::Enum(EnumId(index))),
                _ => continue,
            };
            if self.module.is_template_node(declaration) {
                continue;
            }
            let node = &self.module.nodes()[declaration.0];
            let Some(clause) = node.children.iter().find(|&&child| {
                matches!(
                    self.module.nodes()[child.0].kind,
                    HirKind::Implements { .. }
                )
            }) else {
                continue;
            };
            let mut seen = BTreeMap::new();
            for &reference in &self.module.nodes()[clause.0].children {
                let Some(interface) = self.interface_reference(reference) else {
                    continue;
                };
                let span = self.module.nodes()[reference.0].span;
                let mut budget = MAX_TYPE_ARGUMENT_NODES;
                let args = &self.module.nodes()[reference.0].children;
                let prior_diagnostics = self.result.diagnostics.len();
                let types = args
                    .iter()
                    .map(|&arg| {
                        let pattern = self.generic_pattern(arg, &[]);
                        self.generic_hint(&pattern, &[], arg, true)
                    })
                    .collect::<Option<Vec<_>>>();
                let Some(types) = types else { continue };
                let arguments = types
                    .iter()
                    .map(|&ty| self.specialization_type(self.ty(ty), 0, &mut budget))
                    .collect::<Option<Vec<_>>>();
                let Some(arguments) = arguments else {
                    if !types.iter().any(|&ty| self.ty(ty) == Type::Error)
                        && self.result.diagnostics.len() == prior_diagnostics
                    {
                        self.report(
                            8901,
                            span,
                            "interface type argument is too deeply nested or too large",
                            None,
                        );
                    }
                    continue;
                };
                if let Some(previous) = seen.insert((interface.0, arguments.clone()), span) {
                    self.report(
                        2002,
                        span,
                        "duplicate interface implementation",
                        Some(previous),
                    );
                    continue;
                }
                let contract = self.interfaces[&interface.0].clone();
                if contract.valid && self.result.structs[&StructId(index)].layout.is_some() {
                    let self_type = self.result.types.intern(owner);
                    let mut variables: Vec<_> = types
                        .into_iter()
                        .map(Some)
                        .chain([Some(self_type)])
                        .collect();
                    if let Some(witness) = self.check_implementation(
                        index,
                        &contract,
                        span,
                        |checker, pattern, actual| {
                            checker.unify_generic(
                                pattern,
                                checker.result.type_table[actual.0],
                                &mut variables,
                                false,
                            )
                        },
                    ) {
                        self.result
                            .interface_implementations
                            .entry((index, interface.0))
                            .or_default()
                            .insert(arguments, witness);
                    }
                }
            }
        }
    }

    fn interface_reference(&mut self, id: HirId) -> Option<DefId> {
        let interface = self.interface_definition(id)?;
        let node = &self.module.nodes()[id.0];
        let expected = self.interfaces[&interface.0].parameters;
        if node.children.len() == expected {
            return Some(interface);
        }
        let def = &self.resolved.definitions[interface.0];
        self.report(
            2101,
            node.span,
            &format!(
                "interface {} expects {expected} type arguments, got {}",
                def.name,
                node.children.len()
            ),
            def.span,
        );
        None
    }

    fn interface_definition(&mut self, id: HirId) -> Option<DefId> {
        let node = &self.module.nodes()[id.0];
        let HirKind::InterfaceName(name) = node.kind else {
            return None;
        };
        if let Some(def) = self.type_definition(id, name) {
            if matches!(
                self.resolved.definitions[def.0].kind,
                DefinitionKind::Interface(_)
            ) {
                return Some(def);
            }
            self.report(
                2101,
                node.span,
                "expected an interface name",
                self.resolved.definitions[def.0].span,
            );
        } else {
            let owner = self.module.owner(id).expect("interface reference owner");
            let scope =
                self.resolved.node_scopes[self.module.units()[owner].root.0].expect("module scope");
            if !self.resolved.scopes[scope.0]
                .failed_types
                .contains(self.module.symbol(name).unwrap())
            {
                self.report(2001, node.span, "undefined interface name", None);
            }
        }
        None
    }

    pub(super) fn check_template_implementations(
        &mut self,
        def: DefId,
        template: HirId,
        references: &[HirId],
        variables: &[(SymbolId, Span)],
    ) {
        let mut seen = BTreeMap::<usize, Vec<(Vec<Argument>, Span)>>::new();
        for &reference in references {
            let Some(interface) = self.interface_reference(reference) else {
                continue;
            };
            let node = &self.module.nodes()[reference.0];
            let mut args: Vec<_> = node
                .children
                .iter()
                .map(|&arg| self.generic_pattern(arg, variables))
                .collect();
            let mut budget = MAX_TYPE_ARGUMENT_NODES;
            let Some(key) = args
                .iter()
                .cloned()
                .map(|arg| self.bound_argument(arg, &mut budget, 0))
                .collect::<Option<Vec<_>>>()
            else {
                self.report(
                    2101,
                    node.span,
                    "cannot normalize interface implementation arguments",
                    None,
                );
                continue;
            };
            let implementations = seen.entry(interface.0).or_default();
            if let Some((previous, span)) = implementations
                .iter()
                .find(|(previous, _)| previous.iter().zip(&key).all(|(a, b)| a.may_overlap(b)))
            {
                let message = if *previous == key {
                    "duplicate interface implementation"
                } else {
                    "overlapping generic interface implementations"
                };
                self.report(2002, node.span, message, Some(*span));
                continue;
            }
            implementations.push((key, node.span));
            let contract = self.interfaces[&interface.0].clone();
            if !contract.valid {
                continue;
            }
            args.push(Pattern::Nominal(
                template,
                (0..variables.len()).map(Pattern::Variable).collect(),
            ));
            let witness = self.check_implementation(
                def.0,
                &contract,
                node.span,
                |checker, required, actual| {
                    let mut budget = MAX_TYPE_ARGUMENT_NODES;
                    let Some(required) = required.substitute(Some(&args), 0, &mut budget) else {
                        return false;
                    };
                    let provided = checker.generic_pattern(actual, variables);
                    let mut left_budget = MAX_TYPE_ARGUMENT_NODES;
                    let mut right_budget = MAX_TYPE_ARGUMENT_NODES;
                    let expected = checker.bound_argument(required, &mut left_budget, 0);
                    expected.is_some()
                        && expected == checker.bound_argument(provided, &mut right_budget, 0)
                },
            );
            if self.module.generic_where(template).is_some() {
                if let Some(witness) = witness {
                    for method in witness.values() {
                        if let DefinitionKind::Function(member) =
                            self.resolved.definitions[method.0].kind
                        {
                            self.result.conditional_methods.insert(member);
                        }
                    }
                }
            }
        }
    }

    fn check_implementation(
        &mut self,
        owner: usize,
        contract: &Interface,
        span: Span,
        mut type_matches: impl FnMut(&mut Self, &Pattern, HirId) -> bool,
    ) -> Option<Witness> {
        let mut methods = BTreeMap::new();
        let prior_diagnostics = self.result.diagnostics.len();
        for (&name, required) in &contract.methods {
            let spelling = self.module.symbol(name).unwrap();
            let required_span = self.module.nodes()[required.declaration.0].span;
            let Some(&def) = self.resolved.methods.get(&(owner, spelling.to_owned())) else {
                self.report(
                    2101,
                    span,
                    &format!("implementation is missing method {spelling}"),
                    Some(required_span),
                );
                continue;
            };
            let mut matches_signature = |checker: &mut Self, method: HirId| {
                let parameters = checker.module.function_parameters(method);
                let returned = checker.module.nodes()[method.0].children[parameters.len()];
                parameters.len() == required.parameters.len() + 1
                    && required.parameters.iter().zip(&parameters[1..]).all(
                        |(&(label, mode, ref pattern), parameter)| {
                            let actual = &checker.module.nodes()[parameter.0];
                            matches!(actual.kind,HirKind::Parameter{name,..} if name==label)
                                && actual.children.len() == 1
                                && actual.kind.passing_mode() == mode
                                && type_matches(checker, pattern, actual.children[0])
                        },
                    )
                    && type_matches(checker, &required.returned, returned)
            };
            let mut selected = None;
            if let Some(group) = self.resolved.overloads.get(&def.0) {
                for &candidate in group {
                    let DefinitionKind::Function(item) =
                        self.resolved.definitions[candidate.0].kind
                    else {
                        continue;
                    };
                    let receiver = self.module.function_parameters(item)[0];
                    if self.module.visibility(item) != Visibility::Private
                        && (!required.pure
                            || matches!(
                                self.module.nodes()[item.0].kind,
                                HirKind::Function { pure: Some(_), .. }
                            ))
                        && self.module.nodes()[receiver.0].kind.passing_mode() == required.receiver
                        && matches_signature(self, item)
                    {
                        selected = Some(candidate);
                        break;
                    }
                }
            }
            let def = selected.unwrap_or(def);
            let DefinitionKind::Function(method) = self.resolved.definitions[def.0].kind else {
                continue;
            };
            let parameters = self.module.function_parameters(method);
            let receiver = &self.module.nodes()[parameters[0].0];
            if self.module.visibility(method) == Visibility::Private {
                self.report(
                    2004,
                    self.resolved.definitions[def.0]
                        .span
                        .unwrap_or(receiver.span),
                    "a private method cannot satisfy an interface",
                    Some(required_span),
                );
                continue;
            }
            if required.pure
                && !matches!(
                    self.module.nodes()[method.0].kind,
                    HirKind::Function { pure: Some(_), .. }
                )
            {
                self.report(
                    2101,
                    receiver.span,
                    "a pure interface method requires a pure implementation",
                    Some(required_span),
                );
                continue;
            }
            if receiver.kind.passing_mode() != required.receiver {
                self.report(
                    2101,
                    receiver.span,
                    "interface receiver mode does not match",
                    Some(required_span),
                );
                continue;
            }
            let valid = selected.is_some() || matches_signature(self, method);
            if !valid {
                self.report(
                    2101,
                    self.resolved.definitions[def.0]
                        .span
                        .unwrap_or(receiver.span),
                    "method signature does not match its interface",
                    Some(required_span),
                );
                continue;
            }
            methods.insert(required.declaration.0, def);
            self.result
                .interface_method_sites
                .push((required.declaration, method));
        }
        (self.result.diagnostics.len() == prior_diagnostics).then_some(methods)
    }

    pub(super) fn interface_bounds(
        &mut self,
        function: HirId,
        variables: &[(SymbolId, Span)],
    ) -> Vec<Bound> {
        let Some(clause) = self.module.generic_where(function) else {
            return vec![];
        };
        let mut bounds = vec![];
        let mut seen = BTreeMap::new();
        for &constraint in &self.module.nodes()[clause.0].children {
            let node = &self.module.nodes()[constraint.0];
            let HirKind::Constraint {
                parameter,
                parameter_span,
            } = node.kind
            else {
                continue;
            };
            let Some(index) = variables
                .iter()
                .position(|&(variable, _)| variable == parameter)
            else {
                self.report(
                    2101,
                    parameter_span,
                    "where must constrain a declared type parameter",
                    Some(self.module.nodes()[function.0].span),
                );
                continue;
            };
            for &reference in &node.children {
                let Some(interface) = self.interface_reference(reference) else {
                    continue;
                };
                let span = self.module.nodes()[reference.0].span;
                let mut budget = MAX_TYPE_ARGUMENT_NODES;
                let arguments = self.module.nodes()[reference.0]
                    .children
                    .iter()
                    .map(|&arg| {
                        let prior_diagnostics = self.result.diagnostics.len();
                        let pattern = self.generic_pattern(arg, variables);
                        let argument = self.bound_argument(pattern, &mut budget, 0);
                        if argument.is_none() && self.result.diagnostics.len() == prior_diagnostics
                        {
                            self.report(
                                2101,
                                self.module.nodes()[arg.0].span,
                                "cannot resolve interface constraint type argument",
                                None,
                            );
                        }
                        argument
                    })
                    .collect::<Option<Vec<_>>>();
                let Some(arguments) = arguments else { continue };
                if let Some(previous) = seen.insert((index, interface.0, arguments.clone()), span) {
                    self.report(2002, span, "duplicate interface constraint", Some(previous));
                } else {
                    bounds.push(Bound {
                        index,
                        interface,
                        arguments,
                        span,
                    });
                }
            }
        }
        bounds
    }

    fn bound_argument(
        &self,
        pattern: Pattern,
        budget: &mut usize,
        depth: usize,
    ) -> Option<Argument> {
        if depth >= 64 || *budget == 0 {
            return None;
        }
        if let Pattern::Concrete(ty) = pattern {
            return self
                .specialization_type(self.ty(ty), depth, budget)
                .map(Argument::concrete);
        }
        *budget -= 1;
        match pattern {
            Pattern::Variable(index) => Some(Argument::Variable(index)),
            Pattern::Tuple(fields) => fields
                .into_iter()
                .map(|field| self.bound_argument(field, budget, depth + 1))
                .collect::<Option<_>>()
                .map(Argument::Tuple),
            Pattern::Function(modes, args) => args
                .into_iter()
                .map(|arg| self.bound_argument(arg, budget, depth + 1))
                .collect::<Option<_>>()
                .map(|args| Argument::Function(modes, args)),
            Pattern::Builtin(kind, args) => args
                .into_iter()
                .map(|arg| self.bound_argument(arg, budget, depth + 1))
                .collect::<Option<_>>()
                .map(|args| Argument::Builtin(kind, args)),
            Pattern::Nominal(template, args) => args
                .into_iter()
                .map(|arg| self.bound_argument(arg, budget, depth + 1))
                .collect::<Option<_>>()
                .map(|args| Argument::Nominal(template, args)),
            Pattern::Concrete(_) => unreachable!(),
        }
    }

    pub(super) fn has_indexed_visitor(&self, bounds: &[Bound], variable: usize) -> bool {
        bounds
            .iter()
            .any(|bound| bound.index == variable && self.indexed_visitor_contract(bound))
    }

    fn indexed_visitor_contract(&self, bound: &Bound) -> bool {
        // Builtin collections provide just the indexed, synchronous Read visitor.
        // Never accept a same-named interface with a stronger contract.
        if self.resolved.definitions[bound.interface.0].name != "Iterable" {
            return false;
        }
        let interface = &self.interfaces[&bound.interface.0];
        if !interface.valid || interface.parameters != 2 || interface.methods.len() != 1 {
            return false;
        }
        let (&name, method) = interface.methods.first_key_value().expect("one method");
        let [(label, PassingMode::Read, Pattern::Function(modes, types))] =
            method.parameters.as_slice()
        else {
            return false;
        };
        self.module.symbol(name) == Some("forEach")
            && self.module.symbol(*label) == Some("visit")
            && !method.pure
            && method.receiver == PassingMode::Read
            && modes.as_slice() == [PassingMode::Read; 2]
            && matches!(types.as_slice(),[Pattern::Variable(0),Pattern::Variable(1),Pattern::Concrete(t)] if self.ty(*t)==Type::Unit)
            && matches!(method.returned,Pattern::Concrete(t) if self.ty(t)==Type::Unit)
    }

    // These are contextual hints only. The actual callback still participates
    // in unification and the complete bound is checked after inference.
    pub(super) fn visitor_hints(
        &mut self,
        bounds: &[Bound],
        variables: &[Option<TypeId>],
    ) -> Option<Vec<Option<TypeId>>> {
        let mut hints = variables.to_vec();
        for bound in bounds {
            let Some(owner) = variables[bound.index] else {
                continue;
            };
            if !self.indexed_visitor_contract(bound) {
                continue;
            }
            let pair = match self.ty(owner) {
                Type::Map(k, v) => [k, v],
                Type::Array(v) | Type::Span(v) | Type::ReadOnlySpan(v) => {
                    [self.result.types.intern(Type::UInt64), v]
                }
                ty if ty.aggregate().is_some() => {
                    let id = ty.aggregate()?;
                    let Some(contracts) = self
                        .result
                        .interface_implementations
                        .get(&(id.0, bound.interface.0))
                    else {
                        continue;
                    };
                    // Multiple implementations cannot provide a unique context.
                    if contracts.len() != 1 {
                        continue;
                    }
                    let method = contracts.values().next()?.values().next()?;
                    let signature = self.result.signatures[method.0].as_ref()?;
                    let Type::FunctionPointer(callback) = self.ty(*signature.parameters.last()?)
                    else {
                        continue;
                    };
                    let [(PassingMode::Read, k), (PassingMode::Read, v)] =
                        self.result.function_pointer_signatures[callback.0]
                            .parameters
                            .as_slice()
                    else {
                        continue;
                    };
                    [*k, *v]
                }
                _ => continue,
            };
            for (argument, ty) in bound.arguments.iter().zip(pair) {
                if let Argument::Variable(i) = argument {
                    if hints[*i].is_some_and(|known| known != ty) {
                        return None;
                    }
                    hints[*i] = Some(ty);
                }
            }
        }
        (hints != variables).then_some(hints)
    }

    pub(super) fn satisfies_bound(&self, bound: &Bound, variables: &[SpecializationType]) -> bool {
        if self.interface_witness(bound, variables).is_some() {
            return true;
        }
        if !self.indexed_visitor_contract(bound) {
            return false;
        }
        let [key, value] = bound.arguments.as_slice() else {
            return false;
        };
        let SpecializationType::Builtin(kind, args) = &variables[bound.index] else {
            return false;
        };
        let index = SpecializationType::Primitive("uint64");
        let (k, v) = match (kind, args.as_slice()) {
            (BuiltinType::Map, [k, v]) => (k, v),
            (BuiltinType::Array | BuiltinType::Span | BuiltinType::ReadOnlySpan, [v]) => {
                (&index, v)
            }
            _ => return false,
        };
        key.matches(self.module, k, variables) && value.matches(self.module, v, variables)
    }

    fn interface_contracts(
        &self,
        bound: &Bound,
        variables: &[SpecializationType],
    ) -> Option<&Contracts> {
        let SpecializationType::Nominal(declaration) = variables[bound.index] else {
            return None;
        };
        let owner = self
            .resolved
            .declaration_ids
            .get(declaration.0)
            .copied()
            .flatten()?;
        self.result
            .interface_implementations
            .get(&(owner.0, bound.interface.0))
    }

    fn interface_witness(
        &self,
        bound: &Bound,
        variables: &[SpecializationType],
    ) -> Option<&Witness> {
        let contracts = self.interface_contracts(bound, variables)?;
        if bound.arguments.is_empty() {
            return contracts.get(&Vec::new());
        }
        contracts.iter().find_map(|(args, methods)| {
            Argument::match_list(self.module, &bound.arguments, args, variables).then_some(methods)
        })
    }

    // Render the required contract without instantiating a missing nominal type.
    fn bound_argument_name(
        &self,
        arg: &Argument,
        variable: &impl Fn(usize, &mut usize) -> Option<String>,
        budget: &mut usize,
    ) -> Option<String> {
        let children = match arg {
            Argument::Variable(i) => return variable(*i, budget),
            Argument::Concrete(ty) => return self.argument_name(ty, budget),
            Argument::Tuple(args)
            | Argument::Builtin(_, args)
            | Argument::Nominal(_, args)
            | Argument::Function(_, args) => args,
        };
        *budget = budget.checked_sub(1)?;
        let mut names = children
            .iter()
            .map(|a| self.bound_argument_name(a, variable, budget))
            .collect::<Option<Vec<_>>>()?;
        Some(match arg {
            Argument::Tuple(_) => format!("({})", names.join(", ")),
            Argument::Builtin(BuiltinType::Pointer { mutable }, _) => format!(
                "*{}{}",
                if *mutable { "change " } else { "" },
                names.first()?
            ),
            Argument::Builtin(kind, _) if names.is_empty() => format!("{kind:?}"),
            Argument::Builtin(kind, _) => format!("{kind:?}<{}>", names.join(", ")),
            Argument::Nominal(id, _) => {
                let name = self.argument_name(&SpecializationType::Nominal(*id), budget)?;
                format!("{name}<{}>", names.join(", "))
            }
            Argument::Function(modes, _) => {
                let result = names.pop()?;
                for (mode, name) in modes.iter().zip(&mut names) {
                    match mode {
                        PassingMode::Read => (),
                        PassingMode::Take => name.insert_str(0, "take "),
                        PassingMode::Change => name.insert_str(0, "change "),
                    }
                }
                format!("func({}) -> {result}", names.join(", "))
            }
            Argument::Variable(_) | Argument::Concrete(_) => unreachable!(),
        })
    }

    // Show only constraints involving the missing variable. An implementation
    // is not proof of a unique solution, so keep unknowns symbolic.
    pub(super) fn inference_constraints(
        &self,
        template: HirId,
        bounds: &[Bound],
        variables: &[Option<TypeId>],
        missing: usize,
    ) -> String {
        let Some(parameters) = self.module.generic_parameters(template) else {
            return String::new();
        };
        let variable = |i: usize, budget: &mut usize| {
            if let Some(id) = *variables.get(i)? {
                let ty = self.specialization_type(self.ty(id), 0, &mut 64)?;
                self.argument_name(&ty, budget)
            } else {
                *budget = budget.checked_sub(1)?;
                Some(self.module.symbol(parameters.get(i)?.0)?.to_owned())
            }
        };
        let mut message = String::new();
        for bound in bounds
            .iter()
            .filter(|b| b.index == missing || b.dependencies().contains(&missing))
            .take(3)
        {
            let mut budget = 64;
            let owner = variable(bound.index, &mut budget).unwrap_or_else(|| "...".into());
            let name = &self.resolved.definitions[bound.interface.0].name;
            message.push_str(&format!(". Required: {owner} implements {name}"));
            if !bound.arguments.is_empty() {
                let arguments = bound
                    .arguments
                    .iter()
                    .map(|arg| self.bound_argument_name(arg, &variable, &mut budget))
                    .collect::<Option<Vec<_>>>()
                    .map(|names| names.join(", "))
                    .unwrap_or_else(|| "...".into());
                message.push_str(&format!("<{arguments}>"));
            }
        }
        message
    }

    pub(super) fn check_interface_arguments(
        &mut self,
        call: HirId,
        template: HirId,
        bounds: &[Bound],
        types: &[SpecializationType],
    ) -> bool {
        let mut valid = true;
        for bound in bounds {
            if self.satisfies_bound(bound, types) {
                continue;
            }
            let actual = self
                .argument_name(&types[bound.index], &mut 64)
                .unwrap_or_else(|| "...".into());
            let name = &self.resolved.definitions[bound.interface.0].name;
            let mut message = format!("{actual} does not implement {name}");
            if !bound.arguments.is_empty() {
                let mut budget = 64;
                let required = bound
                    .arguments
                    .iter()
                    .map(|arg| {
                        self.bound_argument_name(
                            arg,
                            &|i, remaining| self.argument_name(types.get(i)?, remaining),
                            &mut budget,
                        )
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(|args| args.join(", "))
                    .unwrap_or_else(|| "...".into());
                message.push_str(&format!("<{required}>"));
                if let Some(contracts) = self.interface_contracts(bound, types) {
                    let available = contracts
                        .keys()
                        .take(3)
                        .filter_map(|args| {
                            let mut budget = 64;
                            let names = args
                                .iter()
                                .map(|ty| self.argument_name(ty, &mut budget))
                                .collect::<Option<Vec<_>>>()?;
                            Some(format!("{name}<{}>", names.join(", ")))
                        })
                        .collect::<Vec<_>>();
                    if !available.is_empty() {
                        message.push_str(&format!(
                            ". Implementations include {}",
                            available.join(", ")
                        ));
                    }
                }
                if let Some(parameters) = self.module.generic_parameters(template) {
                    if let Some(path) = bound.cycle_path(bounds, parameters.len()) {
                        let names = path
                            .iter()
                            .map(|&i| self.module.symbol(parameters[i].0).unwrap_or("?"))
                            .collect::<Vec<_>>();
                        message.push_str(&format!(". Constraint cycle: {}", names.join(" -> ")));
                    }
                }
            }
            message.push_str(". Check the type arguments against the where clause");
            self.report(
                2101,
                self.module.nodes()[call.0].span,
                &message,
                Some(bound.span),
            );
            valid = false;
        }
        valid
    }

    pub(super) fn verify_specialized_bounds(&mut self) {
        if self.module.specialization_count() == 0 || !self.module.has_interface_declarations() {
            return;
        }
        for instance in self.module.items() {
            let Some(template) = self.module.specialization_template(instance) else {
                continue;
            };
            let arguments = self.module.specialization_arguments(instance).unwrap();
            // Enum signatures belong to individual variants. Enums have no where clause.
            if matches!(self.module.nodes()[template.0].kind, HirKind::Enum { .. }) {
                continue;
            }
            let signature = self.generic_signatures[&template].clone();
            if self.module.deferred_implementation(instance).is_some() {
                if signature.valid
                    && signature
                        .bounds
                        .iter()
                        .all(|bound| self.satisfies_bound(bound, arguments))
                {
                    self.result.implementation_activations.push(instance);
                }
                continue;
            }
            self.check_interface_arguments(instance, template, &signature.bounds, arguments);
        }
    }

    pub(super) fn check_generic_member_uses(&mut self) {
        if !self.module.has_generic_templates() {
            return;
        }
        for template in self.module.items() {
            let Some(variables) = self.module.generic_parameters(template) else {
                continue;
            };
            let Some(signature) = self.generic_signatures.get(&template).cloned() else {
                continue;
            };
            let mut paths = ReceiverPaths::default();
            let mut pending = vec![(template, true)];
            while let Some((id, mut guarded)) = pending.pop() {
                let node = &self.module.nodes()[id.0];
                if id != template && matches!(node.kind, HirKind::Function { .. }) {
                    guarded = self.result.conditional_methods.contains(&id);
                }
                // Visit the pattern before its guard or body. Keep each edge only once,
                // including for nested patterns with many binders.
                if matches!(
                    node.kind,
                    HirKind::Match { .. }
                        | HirKind::Arm
                        | HirKind::DestructuringBinding { .. }
                        | HirKind::PatternGroup
                        | HirKind::PatternField { .. }
                        | HirKind::PatternTuple
                        | HirKind::PatternStruct { .. }
                        | HirKind::PatternVariant { .. }
                ) {
                    for (index, &child) in node.children.iter().enumerate() {
                        paths.parents.insert(child, (id, index));
                    }
                }
                if let HirKind::Projection { name, name_span } = node.kind {
                    if let Some(index) = self.generic_receiver_index(
                        node.children[0],
                        template,
                        variables,
                        &mut paths,
                    ) {
                        if !guarded
                            || !signature.bounds.iter().any(|bound| {
                                bound.index == index
                                    && self.interfaces[&bound.interface.0]
                                        .methods
                                        .contains_key(&name)
                            })
                        {
                            self.generic_receivers.insert(id, GenericReceiver::Rejected);
                            self.report(2101, name_span, "the type parameter needs an interface constraint declaring this method", Some(variables[index].1));
                        } else {
                            for bound in
                                signature.bounds.iter().filter(|bound| bound.index == index)
                            {
                                if let Some(requirement) =
                                    self.interfaces[&bound.interface.0].methods.get(&name)
                                {
                                    self.result
                                        .interface_method_sites
                                        .push((requirement.declaration, id));
                                }
                            }
                            self.generic_receivers
                                .insert(id, GenericReceiver::Constrained(index));
                        }
                    }
                }
                pending.extend(node.children.iter().rev().map(|&child| (child, guarded)));
            }
        }
    }

    /// Follow a binder back to its scrutinee or annotated initializer. Components are
    /// collected from the inside out, just like ordinary field projections.
    fn generic_binder_source(
        &self,
        mut child: HirId,
        paths: &ReceiverPaths,
        components: &mut Vec<Component>,
    ) -> Option<(HirId, bool)> {
        loop {
            let &(parent, at) = paths.parents.get(&child)?;
            let node = &self.module.nodes()[parent.0];
            let position = || {
                if node.children[..at]
                    .iter()
                    .any(|id| self.module.nodes()[id.0].kind == HirKind::PatternRest)
                {
                    let suffix = node.children[at..]
                        .iter()
                        .take_while(|id| {
                            !matches!(self.module.nodes()[id.0].kind, HirKind::PatternField { .. })
                        })
                        .count();
                    Position::End(suffix)
                } else {
                    Position::Start(at)
                }
            };
            match node.kind {
                HirKind::Match { .. } => return Some((node.children[0], false)),
                HirKind::DestructuringBinding { colon, .. } => {
                    return Some((node.children[1], colon.is_some()));
                }
                HirKind::Arm | HirKind::PatternGroup => {}
                HirKind::PatternTuple => components.push(Component::Tuple(position())),
                HirKind::PatternField { name, .. } => components.push(Component::Field(name)),
                HirKind::PatternStruct { .. } => {
                    if !matches!(
                        self.module.nodes()[child.0].kind,
                        HirKind::PatternField { .. }
                    ) {
                        components.push(Component::StructField(position()));
                    }
                }
                HirKind::PatternVariant { name, .. } => {
                    components.push(Component::Payload(name, position()));
                }
                _ => return None,
            }
            child = parent;
        }
    }

    /// Trace template receivers through parameter annotations, local aliases and projections.
    fn generic_receiver_index(
        &mut self,
        mut receiver: HirId,
        template: HirId,
        variables: &[(SymbolId, Span)],
        paths: &mut ReceiverPaths,
    ) -> Option<usize> {
        let mut components = Vec::new();
        let annotation = loop {
            receiver = self.module.ungroup(receiver);
            let node = &self.module.nodes()[receiver.0];
            match node.kind {
                HirKind::Projection { name, .. } => {
                    components.push(Component::Field(name));
                    receiver = node.children[0];
                }
                HirKind::Index => {
                    components.push(Component::Element);
                    receiver = node.children[0];
                }
                HirKind::TupleProjection { index, .. } => {
                    components.push(Component::Tuple(Position::Start(
                        self.module.symbol(index)?.parse().ok()?,
                    )));
                    receiver = node.children[0];
                }
                HirKind::Tuple => {
                    let Component::Tuple(index) = components.pop()? else {
                        return None;
                    };
                    receiver = node.children[index.index(node.children.len())?];
                }
                HirKind::Take { .. } => {
                    receiver = node.children[0];
                }
                HirKind::Name(_) => {
                    let Some(Resolution::Definition(def)) = self.resolved.references[receiver.0]
                    else {
                        return None;
                    };
                    match self.resolved.definitions[def.0].kind {
                        DefinitionKind::Parameter(parameter) => {
                            if matches!(
                                self.module.nodes()[parameter.0].kind,
                                HirKind::Receiver { .. }
                            ) {
                                break parameter;
                            }
                            break *self.module.nodes()[parameter.0].children.first()?;
                        }
                        DefinitionKind::Local(local) => {
                            let binding = &self.module.nodes()[local.0];
                            if matches!(binding.kind, HirKind::Binder { .. }) {
                                let (source, annotated) =
                                    self.generic_binder_source(local, paths, &mut components)?;
                                if annotated {
                                    break source;
                                }
                                if source.0 >= receiver.0 {
                                    return None;
                                }
                                receiver = source;
                                continue;
                            }
                            let HirKind::Binding { has_type, .. } = binding.kind else {
                                return None;
                            };
                            if has_type {
                                break binding.children[0];
                            }
                            let initializer = *binding.children.last()?;
                            if initializer.0 >= receiver.0 {
                                return None;
                            }
                            receiver = initializer;
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        };
        let mut ty = paths
            .annotations
            .entry(annotation)
            .or_insert_with(|| {
                if matches!(
                    self.module.nodes()[annotation.0].kind,
                    HirKind::Receiver { .. }
                ) {
                    Pattern::Nominal(
                        template,
                        (0..variables.len()).map(Pattern::Variable).collect(),
                    )
                } else {
                    self.generic_pattern(annotation, variables)
                }
            })
            .clone();
        for component in components.into_iter().rev() {
            ty = match (component, ty) {
                (
                    Component::Element,
                    Pattern::Builtin(
                        BuiltinType::Array | BuiltinType::Span | BuiltinType::ReadOnlySpan,
                        args,
                    ),
                ) => args.into_iter().next()?,
                (Component::Tuple(index), Pattern::Tuple(fields)) => {
                    fields.get(index.index(fields.len())?)?.clone()
                }
                (Component::Payload(name, position), Pattern::Builtin(kind, args)) => {
                    position.index(1)?;
                    let slot = match (kind, self.module.symbol(name)?) {
                        (BuiltinType::Option, "Some") | (BuiltinType::Result, "Success") => 0,
                        (BuiltinType::Result, "Error") => 1,
                        _ => return None,
                    };
                    args.get(slot)?.clone()
                }
                (component, Pattern::Nominal(declaration, args)) => {
                    let members = &self.module.nodes()[declaration.0].children;
                    let field = match component {
                        Component::Field(name) => members.iter().find_map(|id| {
                            let field = &self.module.nodes()[id.0];
                            matches!(field.kind, HirKind::Field { name: field_name, .. } if field_name == name)
                                .then(|| field.children[0])
                        })?,
                        Component::StructField(position) => {
                            let mut fields = members.iter().filter(|id| matches!(self.module.nodes()[id.0].kind, HirKind::Field { .. }));
                            let at = position.index(fields.clone().count())?;
                            self.module.nodes()[fields.nth(at)?.0].children[0]
                        }
                        Component::Payload(name, position) => {
                            let variant = members.iter().find(|id| matches!(self.module.nodes()[id.0].kind, HirKind::Variant { name: n, .. } if n == name))?;
                            let fields = &self.module.nodes()[variant.0].children;
                            fields[position.index(fields.len())?]
                        }
                        _ => return None,
                    };
                    let params = self.module.generic_parameters(declaration)?;
                    let mut budget = MAX_TYPE_ARGUMENT_NODES;
                    self.generic_pattern(field, params)
                        .substitute(Some(&args), 0, &mut budget)?
                }
                _ => return None,
            };
        }
        match ty {
            Pattern::Variable(index) => Some(index),
            _ => None,
        }
    }

    pub(super) fn check_constrained_method(
        &mut self,
        projection: HirId,
        receiver: HirId,
        method: SymbolId,
        span: Option<Span>,
        def: DefId,
    ) -> MethodAccess {
        let Some((instance, template)) = self.current_specialization else {
            return MethodAccess::Direct;
        };
        let Some(original) = self.module.specialization_source(projection) else {
            return MethodAccess::Direct;
        };
        let index = match self.generic_receivers.get(&original) {
            Some(GenericReceiver::Constrained(index)) => *index,
            Some(GenericReceiver::Rejected) => return MethodAccess::Denied,
            None => return MethodAccess::Direct,
        };
        let variables = self.module.generic_parameters(template).unwrap();
        if !matches!(self.ty(self.result.type_table[receiver.0]), Type::Struct(_)) {
            return MethodAccess::Direct;
        }
        let arguments = self.module.specialization_arguments(instance).unwrap();
        let signature = &self.generic_signatures[&template];
        let proven = signature
            .bounds
            .iter()
            .filter(|bound| bound.index == index)
            .any(|bound| {
                let Some(requirement) = self.interfaces[&bound.interface.0].methods.get(&method)
                else {
                    return false;
                };
                self.interface_witness(bound, arguments)
                    .is_some_and(|methods| methods.get(&requirement.declaration.0) == Some(&def))
            });
        if proven {
            return MethodAccess::Interface;
        }
        if let Some(span) = span {
            self.report(
                2101,
                span,
                "the type parameter needs an interface constraint declaring this method",
                Some(variables[index].1),
            );
        }
        MethodAccess::Denied
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MethodAccess {
    Direct,
    Interface,
    Denied,
}
