use crate::generics::{Pattern, Request, MAX_TYPE_ARGUMENT_NODES};
use crate::{Checker, DefId, DefinitionKind, HirId, HirKind, Span, Type, TypeId};
use nova_hir::{SourceOrigin, SymbolId};
use nova_types::{EnumId, StructId};
use std::collections::BTreeMap;

impl Checker<'_> {
    pub(super) fn nominal_template(&self, id: HirId, name: SymbolId) -> Option<HirId> {
        let def = self.type_definition(id, name)?;
        let (DefinitionKind::Struct(template) | DefinitionKind::Enum(template)) =
            self.resolved.definitions[def.0].kind
        else {
            return None;
        };
        self.module.generic_parameters(template).map(|_| template)
    }

    pub(super) fn check_nominal_arity(&mut self, id: HirId, template: HirId) -> bool {
        let node = &self.module.nodes()[id.0];
        let arity = self.module.generic_parameters(template).unwrap().len();
        if node.children.len() == arity {
            return true;
        }
        self.report(
            2101,
            node.span,
            &format!(
                "generic {} expects {arity} type arguments, got {}",
                self.nominal_kind(template),
                node.children.len()
            ),
            Some(self.module.nodes()[template.0].span),
        );
        false
    }

    pub(super) fn nominal_kind(&self, template: HirId) -> &'static str {
        match self.module.nodes()[template.0].kind {
            HirKind::Enum { .. } => "enum",
            HirKind::Struct { .. } => "struct",
            _ => unreachable!(),
        }
    }

    pub(super) fn generic_nominal_type(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        let template = self.nominal_template(id, name)?;
        if !self.check_nominal_arity(id, template) {
            return Some(Type::Error);
        }
        let args: Vec<_> = node
            .children
            .iter()
            .map(|arg| self.result.type_table[arg.0])
            .collect();
        Some(self.nominal_instance(template, &args, id))
    }

    pub(super) fn nominal_type(&self, declaration: HirId) -> Type {
        let Some(&Some(def)) = self.resolved.declaration_ids.get(declaration.0) else {
            return Type::Error;
        };
        match self.resolved.definitions[def.0].kind {
            DefinitionKind::Enum(_) => Type::Enum(EnumId(def.0)),
            DefinitionKind::Struct(_) => Type::Struct(StructId(def.0)),
            _ => Type::Error,
        }
    }

    pub(super) fn nominal_instance(
        &mut self,
        template: HirId,
        args: &[TypeId],
        origin: HirId,
    ) -> Type {
        if args.iter().any(|&arg| self.ty(arg) == Type::Error) {
            return Type::Error;
        }
        let mut budget = MAX_TYPE_ARGUMENT_NODES;
        let types = args
            .iter()
            .map(|&arg| self.specialization_type(self.ty(arg), 0, &mut budget))
            .collect::<Option<Vec<_>>>();
        let Some(types) = types else {
            self.report(
                8901,
                self.module.nodes()[origin.0].span,
                &format!(
                    "generic {} type arguments are too deeply nested or too large",
                    self.nominal_kind(template)
                ),
                Some(self.module.nodes()[template.0].span),
            );
            return Type::Error;
        };
        if let Some(instance) = self.module.specialization_instance(template, &types) {
            return self.nominal_type(instance);
        }
        self.result.specialization_requests.push(Request {
            template,
            types,
            head: origin,
            type_only: true,
        });
        Type::Error
    }

    pub(super) fn generic_constructor_parameters(&self, def: DefId, template: HirId) -> Vec<HirId> {
        if let Some(init) = self.resolved.initializers.get(&def.0) {
            let DefinitionKind::Function(function) = self.resolved.definitions[init.0].kind else {
                unreachable!();
            };
            return self.module.function_parameters(function).to_vec();
        }
        self.module.nodes()[template.0]
            .children
            .iter()
            .copied()
            .filter(|child| matches!(self.module.nodes()[child.0].kind, HirKind::Field { .. }))
            .collect()
    }

    pub(super) fn generic_constructor_result(
        &mut self,
        def: DefId,
        template: HirId,
        variables: &[(SymbolId, Span)],
    ) -> Pattern {
        if let Some(init) = self.resolved.initializers.get(&def.0) {
            let DefinitionKind::Function(function) = self.resolved.definitions[init.0].kind else {
                unreachable!();
            };
            let node = &self.module.nodes()[function.0];
            let returned = node.children[node.children.len() - 2];
            if !matches!(
                self.module.nodes()[returned.0].origin,
                SourceOrigin::ImplicitReturn(_) | SourceOrigin::FileImplicitReturn(..)
            ) {
                return self.generic_pattern(returned, variables);
            }
        }
        Pattern::Nominal(
            template,
            (0..variables.len()).map(Pattern::Variable).collect(),
        )
    }

    /// Check the declaration even when no call ever creates a concrete layout.
    pub(super) fn check_nominal_template(
        &mut self,
        def: DefId,
        template: HirId,
        variables: &[(SymbolId, Span)],
    ) {
        let members = &self.module.nodes()[template.0].children;
        let has_initializer = members
            .iter()
            .any(|&member| self.module.is_initializer(member));
        let mut fields = BTreeMap::new();
        for &member in members {
            let node = &self.module.nodes()[member.0];
            match node.kind {
                HirKind::Variant { name, name_span } => {
                    if let Some(previous) = fields.insert(name, name_span) {
                        self.report(2002, name_span, "duplicate variant", Some(previous));
                    }
                    self.collect_variant_signature(template, member, variables);
                }
                HirKind::Field {
                    name, name_span, ..
                } => {
                    if let Some(previous) = fields.insert(name, name_span) {
                        self.report(2002, name_span, "duplicate field", Some(previous));
                    }
                    // For an implicit constructor, its parameters check the field types.
                    if has_initializer {
                        self.generic_pattern(node.children[0], variables);
                    }
                }
                HirKind::Function { parameters, .. } if !self.module.is_initializer(member) => {
                    for &parameter in &node.children[1..parameters] {
                        self.generic_pattern(
                            self.module.nodes()[parameter.0].children[0],
                            variables,
                        );
                    }
                    self.generic_pattern(node.children[parameters], variables);
                }
                HirKind::Implements { .. } => {
                    self.check_template_implementations(def, template, &node.children, variables);
                }
                _ => {}
            }
        }
    }
}
