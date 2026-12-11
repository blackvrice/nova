use crate::Checker;
use nova_hir::{HirId, HirKind, SymbolId};
use nova_source::Span;
use nova_types::{SumFamily, SumKey, Type, TypeId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedMethod {
    New,
    Clone,
    Downgrade,
    Upgrade,
    Get,
}

impl Checker<'_> {
    pub(super) fn handle_type(&mut self, id: HirId, payload: TypeId, weak: bool) -> Type {
        let mut ty = self.ty(payload);
        // Nested arrays must not smuggle a borrowed view into the allocation.
        while let Type::Array(element) = ty {
            ty = self.ty(element);
        }
        if ty == Type::Error {
            return Type::Error;
        }
        if ty.span_element().is_some() || ty == Type::Function {
            self.report(
                2101,
                self.module.nodes()[id.0].span,
                "shared storage requires an owned value or a Copy value",
                None,
            );
            return Type::Error;
        }
        if weak {
            Type::Weak(payload)
        } else {
            Type::Shared(payload)
        }
    }

    pub(super) fn is_shared_new(&self, id: HirId) -> bool {
        let HirKind::VariantPath { owner, name, .. } = self.module.nodes()[id.0].kind else {
            return false;
        };
        self.module.symbol(owner) == Some("Shared")
            && self.module.symbol(name) == Some("new")
            && self.type_definition(id, owner).is_none()
            && self
                .module
                .owner(id)
                .and_then(|unit| self.resolved.node_scopes[self.module.units()[unit].root.0])
                .is_some_and(|scope| {
                    !self.resolved.scopes[scope.0]
                        .failed_types
                        .contains("Shared")
                })
    }

    pub(super) fn shared_projection(
        &mut self,
        id: HirId,
        name: SymbolId,
        span: Span,
        direct: bool,
        ty: Type,
    ) {
        let method = match (ty, self.module.symbol(name)) {
            (_, Some("clone")) => SharedMethod::Clone,
            (Type::Shared(_), Some("downgrade")) => SharedMethod::Downgrade,
            (Type::Weak(_), Some("upgrade")) => SharedMethod::Upgrade,
            (Type::Shared(_), Some("get")) => SharedMethod::Get,
            _ => {
                self.report(2001, span, "unknown shared or weak handle method", None);
                self.set(id, Type::Error);
                return;
            }
        };
        if !direct {
            self.report(1102, span, "handle methods require a direct call", None);
            self.set(id, Type::Error);
            return;
        }
        self.result.shared_methods[id.0] = Some(method);
        self.set(id, Type::Function);
    }

    pub(super) fn finish_shared_call(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let head = node.children[0];
        let method = self.result.shared_methods[head.0].expect("checked handle operation");
        if node.children.len() != 1 + usize::from(method == SharedMethod::New) {
            self.report(
                2201,
                node.span,
                "incorrect argument count for handle operation",
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        if method == SharedMethod::New {
            let arg = node.children[1];
            if self.has_named(id) {
                self.reject_named_constructor(id);
                self.set(id, Type::Error);
                return;
            }
            let payload = self.result.coercions[arg.0].unwrap_or(self.result.type_table[arg.0]);
            let mut ty = self.handle_type(id, payload, false);
            if ty != Type::Error
                && self.needs_drop(self.ty(payload))
                && !matches!(
                    self.module.nodes()[self.module.ungroup(arg).0].kind,
                    HirKind::Take { .. }
                )
            {
                self.report(
                    2201,
                    self.module.nodes()[arg.0].span,
                    "Shared::new requires explicit take for an owned payload",
                    None,
                );
                ty = Type::Error;
            }
            self.set(id, ty);
            return;
        }
        let recv = self.module.nodes()[head.0].children[0];
        let ty = self.ty(self.result.type_table[recv.0]);
        let payload = ty.shared_payload().expect("checked handle receiver");
        let result = match method {
            SharedMethod::New => unreachable!(),
            SharedMethod::Clone => ty,
            SharedMethod::Downgrade => Type::Weak(payload),
            SharedMethod::Upgrade => self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Option,
                    arguments: vec![Type::Shared(payload)],
                },
                true,
            ),
            SharedMethod::Get
                if nova_types::is_copy_value(self.ty(payload), &self.result.structs) =>
            {
                self.ty(payload)
            }
            SharedMethod::Get => {
                self.report(2101, node.span, "get requires a Copy payload", None);
                Type::Error
            }
        };
        self.set(id, result);
    }
}
