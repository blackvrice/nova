use crate::{Checker, DefId, DefinitionKind, HirId, HirKind, Resolution, Type, TypeId};
use nova_hir::{ReceiverRole, SourceOrigin};

impl Checker<'_> {
    pub(super) fn initializer_return_type(&mut self, definition: DefId, id: HirId) -> TypeId {
        let owner = Type::Struct(nova_types::StructId(
            self.resolved.method_owners[&definition.0].0,
        ));
        let node = &self.module.nodes()[id.0];
        if matches!(
            node.origin,
            SourceOrigin::ImplicitReturn(_) | SourceOrigin::FileImplicitReturn(..)
        ) {
            self.set(id, owner);
            return self.result.type_table[id.0];
        }
        let ty = self.type_syntax(id);
        let valid = matches!(self.ty(ty), Type::Enum(sum) if self.result.sums.get(&sum).is_some_and(|key| {
            key.family == nova_types::SumFamily::Result && key.arguments[0] == owner
        }));
        if !valid && self.ty(ty) != Type::Error {
            self.report(
                2101,
                node.span,
                "fallible init must return Result<the enclosing struct, E>",
                None,
            );
        }
        ty
    }

    pub(super) fn is_initializer_error_return(&self, value: HirId, return_type: Type) -> bool {
        let value = self.module.ungroup(value);
        self.result.variants[value.0].is_some_and(|variant| {
            variant.index == 1
                && return_type == Type::Enum(variant.enumeration)
                && self
                    .result
                    .sums
                    .get(&variant.enumeration)
                    .is_some_and(|sum| sum.family == nova_types::SumFamily::Result)
        })
    }

    pub(super) fn is_initializer_self(&self, id: HirId) -> bool {
        let id = self.module.ungroup(id);
        let Some(Resolution::Definition(def)) = self.resolved.references[id.0] else {
            return false;
        };
        matches!(self.resolved.definitions[def.0].kind,
            DefinitionKind::Parameter(parameter) if matches!(self.module.nodes()[parameter.0].kind,
                HirKind::Receiver { role: ReceiverRole::Initializer, .. }))
    }

    pub(super) fn check_initializer_self(&mut self, body: HirId) {
        let mut pending = vec![body];
        while let Some(id) = pending.pop() {
            let node = &self.module.nodes()[id.0];
            if self.result.initializer_fields.contains_key(&id.0) {
                continue;
            }
            if matches!(node.kind, HirKind::Name(_)) && self.is_initializer_self(id) {
                self.report(
                    4202,
                    node.span,
                    "self cannot escape or receive method calls inside init",
                    None,
                );
            }
            pending.extend(node.children.iter().rev().copied());
        }
    }
}
