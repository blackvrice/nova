use crate::generics::Pattern;
use crate::{Checker, DefId, DefinitionKind, HirId, HirKind, Resolution, Span, Type, TypeId};
use nova_hir::{PassingMode, SpecializationType, SymbolId, Visibility};
use nova_types::StructId;
use std::collections::BTreeMap;
use std::rc::Rc;

struct Requirement {
    declaration: HirId,
    receiver: PassingMode,
    parameters: Vec<(SymbolId, PassingMode, Pattern)>,
    returned: Pattern,
}

pub(super) struct Interface {
    methods: BTreeMap<SymbolId, Requirement>,
    valid: bool,
}

pub(super) struct Bound {
    index: usize,
    interface: DefId,
    span: Span,
}

enum Component {
    Element,
    Tuple(usize),
}

impl Checker<'_> {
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
            let self_type = self_symbol.map(|symbol| (symbol, node.span));
            let prior_diagnostics = self.result.diagnostics.len();
            let mut methods = BTreeMap::<SymbolId, Requirement>::new();
            for &method in &node.children {
                let signature = &self.module.nodes()[method.0];
                let HirKind::InterfaceMethod {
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
                    let pattern = self.generic_pattern(node.children[0], self_type.as_slice());
                    arguments.push((name, node.kind.passing_mode(), pattern));
                }
                let returned =
                    self.generic_pattern(signature.children[parameters], self_type.as_slice());
                methods.insert(
                    name,
                    Requirement {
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
                    methods,
                    valid: self.result.diagnostics.len() == prior_diagnostics,
                }),
            );
        }
        for (index, def) in self.resolved.definitions.iter().enumerate() {
            let DefinitionKind::Struct(declaration) = def.kind else {
                continue;
            };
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
                let Some(interface) = self.interface_definition(reference) else {
                    continue;
                };
                let span = self.module.nodes()[reference.0].span;
                if let Some(previous) = seen.insert(interface.0, span) {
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
                    self.check_implementation(index, interface, &contract, span);
                }
            }
        }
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

    fn check_implementation(
        &mut self,
        owner: usize,
        interface: DefId,
        contract: &Interface,
        span: Span,
    ) {
        let mut methods = BTreeMap::new();
        let self_type = self.result.types.intern(Type::Struct(StructId(owner)));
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
            if receiver.kind.passing_mode() != required.receiver {
                self.report(
                    2101,
                    receiver.span,
                    "interface receiver mode does not match",
                    Some(required_span),
                );
                continue;
            }
            let Some(signature) = self.result.signatures[def.0].clone() else {
                continue;
            };
            let mut self_argument = [Some(self_type)];
            let valid = parameters.len() == required.parameters.len() + 1
                && required.parameters.iter().zip(&parameters[1..]).zip(&signature.parameters[1..]).all(|((&(label, mode, ref pattern), parameter), &actual)| {
                    let actual_parameter = &self.module.nodes()[parameter.0];
                    matches!(actual_parameter.kind, HirKind::Parameter { name, .. } if name == label)
                        && actual_parameter.children.len() == 1
                        && actual_parameter.kind.passing_mode() == mode
                        && self.unify_generic(pattern, actual, &mut self_argument, false)
                })
                && self.unify_generic(&required.returned, signature.return_type, &mut self_argument, false);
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
        }
        if self.result.diagnostics.len() == prior_diagnostics {
            self.result
                .interface_implementations
                .insert((owner, interface.0), methods);
        }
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
                let Some(interface) = self.interface_definition(reference) else {
                    continue;
                };
                let span = self.module.nodes()[reference.0].span;
                if let Some(previous) = seen.insert((index, interface.0), span) {
                    self.report(2002, span, "duplicate interface constraint", Some(previous));
                } else {
                    bounds.push(Bound {
                        index,
                        interface,
                        span,
                    });
                }
            }
        }
        bounds
    }

    pub(super) fn check_interface_arguments(
        &mut self,
        call: HirId,
        bounds: &[Bound],
        variables: &[Option<TypeId>],
    ) -> bool {
        let mut valid = true;
        for bound in bounds {
            let Some(argument) = variables[bound.index] else {
                continue;
            };
            let ty = self.ty(argument);
            if matches!(ty, Type::Struct(owner) if self.result.interface_implementations.contains_key(&(owner.0, bound.interface.0)))
            {
                continue;
            }
            let name = &self.resolved.definitions[bound.interface.0].name;
            let actual = match ty {
                Type::Struct(id) => self.result.structs[&id].name.clone(),
                _ => format!("{ty:?}"),
            };
            self.report(
                2101,
                self.module.nodes()[call.0].span,
                &format!("{actual} does not implement {name}"),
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
            let signature = self.generic_signatures[&template].clone();
            for bound in &signature.bounds {
                let owner = match arguments.get(bound.index) {
                    Some(SpecializationType::Nominal(id)) => {
                        self.resolved.declaration_ids.get(id.0).and_then(|id| *id)
                    }
                    _ => None,
                };
                if !owner.is_some_and(|owner| {
                    self.result
                        .interface_implementations
                        .contains_key(&(owner.0, bound.interface.0))
                }) {
                    self.report(
                        2101,
                        self.module.nodes()[instance.0].span,
                        "specialized type does not satisfy its interface constraint",
                        Some(bound.span),
                    );
                }
            }
        }
    }

    pub(super) fn check_generic_member_uses(&mut self) {
        if !self.module.has_generic_functions() {
            return;
        }
        for template in self.module.items() {
            let Some(variables) = self.module.generic_parameters(template) else {
                continue;
            };
            let signature = self.generic_signatures[&template].clone();
            let body = *self.module.nodes()[template.0].children.last().unwrap();
            let mut pending = vec![body];
            while let Some(id) = pending.pop() {
                let node = &self.module.nodes()[id.0];
                if let HirKind::Projection { name, name_span } = node.kind {
                    if let Some(index) = self.generic_receiver_index(node.children[0], variables) {
                        if !signature.bounds.iter().any(|bound| {
                            bound.index == index
                                && self.interfaces[&bound.interface.0]
                                    .methods
                                    .contains_key(&name)
                        }) {
                            self.report(2101, name_span, "the type parameter needs an interface constraint declaring this method", Some(variables[index].1));
                        }
                    }
                }
                pending.extend(node.children.iter().rev().copied());
            }
        }
    }

    /// Trace template receivers through parameter annotations, local aliases and projections.
    fn generic_receiver_index(
        &self,
        mut receiver: HirId,
        variables: &[(SymbolId, Span)],
    ) -> Option<usize> {
        let mut components = Vec::new();
        let annotation = loop {
            receiver = self.module.ungroup(receiver);
            let node = &self.module.nodes()[receiver.0];
            match node.kind {
                HirKind::Index => {
                    components.push(Component::Element);
                    receiver = node.children[0];
                }
                HirKind::TupleProjection { index, .. } => {
                    components.push(Component::Tuple(self.module.symbol(index)?.parse().ok()?));
                    receiver = node.children[0];
                }
                HirKind::Tuple => {
                    let Component::Tuple(index) = components.pop()? else {
                        return None;
                    };
                    receiver = *node.children.get(index)?;
                }
                HirKind::Name(_) => {
                    let Some(Resolution::Definition(def)) = self.resolved.references[receiver.0]
                    else {
                        return None;
                    };
                    match self.resolved.definitions[def.0].kind {
                        DefinitionKind::Parameter(parameter) => {
                            break *self.module.nodes()[parameter.0].children.first()?
                        }
                        DefinitionKind::Local(local) => {
                            let binding = &self.module.nodes()[local.0];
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
        let mut ty = annotation;
        for component in components.into_iter().rev() {
            let node = &self.module.nodes()[ty.0];
            ty = match (component, &node.kind) {
                (Component::Element, HirKind::GenericType { name, .. })
                    if matches!(
                        self.module.symbol(*name),
                        Some("Array" | "Span" | "ReadOnlySpan")
                    ) =>
                {
                    *node.children.first()?
                }
                (Component::Tuple(index), HirKind::TupleType) => *node.children.get(index)?,
                _ => return None,
            };
        }
        let HirKind::TypeName(name) = self.module.nodes()[ty.0].kind else {
            return None;
        };
        variables.iter().position(|&(variable, _)| variable == name)
    }

    pub(super) fn check_constrained_method(
        &mut self,
        projection: HirId,
        receiver: HirId,
        method: SymbolId,
        span: Span,
        def: DefId,
    ) -> bool {
        let Some(template) = self.current_specialization else {
            return true;
        };
        let Some(original) = self.module.specialization_source(projection) else {
            return true;
        };
        let variables = self.module.generic_parameters(template).unwrap();
        let Some(index) =
            self.generic_receiver_index(self.module.nodes()[original.0].children[0], variables)
        else {
            return true;
        };
        let ty = self.ty(self.result.type_table[receiver.0]);
        let Type::Struct(owner) = ty else { return true };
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
                self.result
                    .interface_implementations
                    .get(&(owner.0, bound.interface.0))
                    .is_some_and(|methods| methods.get(&requirement.declaration.0) == Some(&def))
            });
        if !proven {
            self.report(
                2101,
                span,
                "the type parameter needs an interface constraint declaring this method",
                Some(variables[index].1),
            );
        }
        proven
    }
}
