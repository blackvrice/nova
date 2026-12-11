use crate::generics::{Pattern, Request, MAX_TYPE_ARGUMENT_NODES};
use crate::{Checker, DefId, DefinitionKind, HirId, HirKind, Span, Type, TypeId};
use nova_hir::{SourceOrigin, SymbolId};
use nova_types::StructId;
use std::collections::BTreeMap;

impl Checker<'_> {
    pub(super) fn struct_template(&self, id: HirId, name: SymbolId) -> Option<HirId> {
        let def = self.type_definition(id, name)?;
        let DefinitionKind::Struct(template) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        self.module.generic_parameters(template).map(|_| template)
    }

    pub(super) fn check_struct_arity(&mut self, id: HirId, template: HirId) -> bool {
        let node = &self.module.nodes()[id.0];
        let arity = self.module.generic_parameters(template).unwrap().len();
        if node.children.len() == arity {
            return true;
        }
        self.report(
            2101,
            node.span,
            &format!(
                "generic struct expects {arity} type arguments, got {}",
                node.children.len()
            ),
            Some(self.module.nodes()[template.0].span),
        );
        false
    }

    pub(super) fn generic_struct_type(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        let template = self.struct_template(id, name)?;
        if !self.check_struct_arity(id, template) {
            return Some(Type::Error);
        }
        let args: Vec<_> = node
            .children
            .iter()
            .map(|arg| self.result.type_table[arg.0])
            .collect();
        Some(self.struct_instance(template, &args, id))
    }

    pub(super) fn struct_instance(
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
                "generic struct type arguments are too deeply nested or too large",
                Some(self.module.nodes()[template.0].span),
            );
            return Type::Error;
        };
        if let Some(instance) = self.module.specialization_instance(template, &types) {
            return self.resolved.declaration_ids[instance.0]
                .map_or(Type::Error, |def| Type::Struct(StructId(def.0)));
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
        Pattern::Struct(
            template,
            (0..variables.len()).map(Pattern::Variable).collect(),
        )
    }

    /// Check the declaration even when no call ever creates a concrete layout.
    pub(super) fn check_struct_template(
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
