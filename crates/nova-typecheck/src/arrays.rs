use crate::Checker;
use nova_hir::{HirId, HirKind};
use nova_source::Span;
use nova_types::{IntKind, Type, TypeId};

impl Checker<'_> {
    pub(super) fn array_type_syntax(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        if self.module.symbol(name) != Some("Array") || self.type_definition(id, name).is_some() {
            return None;
        }
        let scope = self.resolved.node_scopes[self.module.units()[self.module.owner(id)?].root.0]?;
        if self.resolved.scopes[scope.0].failed_types.contains("Array") {
            return None;
        }
        let [element] = node.children.as_slice() else {
            self.report(2101, node.span, "Array requires one element type", None);
            return Some(Type::Error);
        };
        let element = self.result.type_table[element.0];
        Some(if self.ty(element) == Type::Error {
            Type::Error
        } else {
            Type::Array(element)
        })
    }

    pub(super) fn array_element(&self, expected: Option<TypeId>) -> Option<TypeId> {
        match self.ty(expected?) {
            Type::Array(element) => Some(element),
            Type::Error => expected,
            _ => None,
        }
    }

    pub(super) fn finish_array(
        &mut self,
        id: HirId,
        expected: Option<TypeId>,
        expected_span: Option<Span>,
    ) {
        let node = &self.module.nodes()[id.0];
        let element = if let Some(element) = self.array_element(expected) {
            element
        } else {
            let Some(&first) = node.children.first() else {
                self.report(
                    2103,
                    node.span,
                    "empty Array requires an expected element type",
                    expected_span,
                );
                self.set(id, Type::Error);
                return;
            };
            let types: Vec<_> = node
                .children
                .iter()
                .map(|child| self.ty(self.result.type_table[child.0]))
                .collect();
            let element = if types.contains(&Type::Error) {
                Type::Error
            } else if let Some(element) = common_element(&types) {
                element
            } else {
                let other = types
                    .iter()
                    .position(|&ty| ty != types[0])
                    .expect("mixed types");
                self.report(
                    2101,
                    self.module.nodes()[node.children[other].0].span,
                    "Array elements require a common type",
                    Some(self.module.nodes()[first.0].span),
                );
                Type::Error
            };
            self.result.types.intern(element)
        };
        let mut valid = self.ty(element) != Type::Error;
        for &child in &node.children {
            valid &= self.ty(self.result.type_table[child.0]) != Type::Error
                && !self.mismatch(child, element, expected_span);
        }
        self.set(
            id,
            if valid {
                Type::Array(element)
            } else {
                Type::Error
            },
        );
    }

    pub(super) fn finish_index(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let base = node.children[0];
        let index = node.children[1];
        let base_type = self.ty(self.result.type_table[base.0]);
        let index_type = self.ty(self.result.type_table[index.0]);
        if index_type != Type::Error && index_type.integer().is_none() {
            self.report(
                2101,
                self.module.nodes()[index.0].span,
                "Array index requires an integer",
                None,
            );
        }
        let element = match base_type {
            Type::Array(element) => {
                let ty = self.ty(element);
                if ty.numeric()
                    || matches!(ty, Type::Unit | Type::Bool | Type::Char)
                    || ty.aggregate().is_some()
                {
                    ty
                } else {
                    self.report(
                        1102,
                        node.span,
                        "reading a non-Copy Array element requires a view",
                        None,
                    );
                    Type::Error
                }
            }
            Type::Error => Type::Error,
            _ => {
                self.report(
                    2101,
                    self.module.nodes()[base.0].span,
                    "index receiver requires an Array",
                    None,
                );
                Type::Error
            }
        };
        self.set(
            id,
            if index_type.integer().is_some() {
                element
            } else {
                Type::Error
            },
        );
    }
}

fn common_element(types: &[Type]) -> Option<Type> {
    let (&first, rest) = types.split_first()?;
    if rest.iter().all(|&ty| ty == first) {
        return Some(first);
    }
    let accepts = |&candidate: &Type| {
        types
            .iter()
            .all(|&ty| ty == candidate || ty.widens_to(candidate))
    };
    if types.iter().any(|ty| ty.float().is_some()) {
        [Type::Float32, Type::Float64].into_iter().find(accepts)
    } else {
        IntKind::ALL.into_iter().map(IntKind::ty).find(accepts)
    }
}
