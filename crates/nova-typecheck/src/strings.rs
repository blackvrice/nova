use crate::Checker;
use nova_hir::{HirId, HirKind, SymbolId};
use nova_source::Span;
use nova_types::{SumFamily, SumKey, Type};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StringMethod {
    ByteLength,
    IsEmpty,
    ScalarAt,
    Concat,
}

impl StringMethod {
    pub(super) fn argument(self) -> Option<Type> {
        match self {
            Self::ByteLength | Self::IsEmpty => None,
            Self::ScalarAt => Some(Type::UInt64),
            Self::Concat => Some(Type::String),
        }
    }
}

impl Checker<'_> {
    pub(super) fn string_projection(
        &mut self,
        id: HirId,
        name: SymbolId,
        span: Span,
        direct: bool,
    ) {
        let method = match self.module.symbol(name) {
            Some("byteLength") => StringMethod::ByteLength,
            Some("isEmpty") => StringMethod::IsEmpty,
            Some("scalarAt") => StringMethod::ScalarAt,
            Some("concat") => StringMethod::Concat,
            _ => {
                self.report(2001, span, "unknown string method", None);
                self.set(id, Type::Error);
                return;
            }
        };
        if !direct {
            self.report(1102, span, "string methods require a direct call", None);
            self.set(id, Type::Error);
            return;
        }
        self.result.string_methods.insert(id, method);
        self.set(id, Type::Function);
    }

    pub(super) fn finish_string_call(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let method = self.result.string_methods[&node.children[0]];
        if node.children.len() != 1 + usize::from(method.argument().is_some()) {
            self.report(
                2201,
                node.span,
                "incorrect argument count for string method",
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        if let Some(&arg) = node.children.get(1) {
            let argument = &self.module.nodes()[arg.0];
            if matches!(argument.kind, HirKind::NamedArgument { .. }) {
                self.report(
                    1102,
                    argument.span,
                    "string methods require positional arguments",
                    None,
                );
                self.set(id, Type::Error);
                return;
            }
            if self.ty(self.result.type_table[arg.0]) == Type::Error {
                self.set(id, Type::Error);
                return;
            }
        }
        let ty = match method {
            StringMethod::ByteLength => Type::UInt64,
            StringMethod::IsEmpty => Type::Bool,
            StringMethod::ScalarAt => self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Option,
                    arguments: vec![Type::Char],
                },
                true,
            ),
            StringMethod::Concat => Type::String,
        };
        self.set(id, ty);
    }
}
