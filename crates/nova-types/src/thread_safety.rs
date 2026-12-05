use std::collections::HashSet;

use crate::{StructRegistry, Type, TypeId, TypeInterner};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThreadSafety {
    pub sendable: bool,
    pub shareable: bool,
}

impl TypeInterner {
    /// Classifies transfer of ownership and sharing under a read borrow.
    /// `None` denotes an unresolved or erroneous type, not a safety rejection.
    pub fn thread_safety(&self, ty: TypeId, aggregates: &StructRegistry) -> Option<ThreadSafety> {
        let mut safety = ThreadSafety {
            sendable: true,
            shareable: true,
        };
        let mut pending = vec![self.get(ty)?];
        let mut visited = HashSet::new();
        while let Some(ty) = pending.pop() {
            if !visited.insert(ty) {
                continue;
            }
            // Enum shapes already flatten every variant's fields, including Option and Result.
            if let Some(id) = ty.aggregate() {
                let shape = aggregates.get(&id)?;
                shape.layout.as_ref()?;
                // A user destructor has no thread-affinity analysis. A read borrow cannot run it.
                safety.sendable &= !shape.user_drop;
                pending.extend(shape.fields.iter().map(|field| field.ty));
                continue;
            }
            match ty {
                Type::Error => return None,
                Type::Array(element) | Type::ReadOnlySpan(element) | Type::Span(element) => {
                    pending.push(self.get(element)?);
                }
                _ => {}
            }
            // Array and String may retain aliases through non-atomic reference counts.
            // Spans can point into another owner's storage, and functions need capture analysis.
            safety.sendable &= ty.is_copy_value();
            safety.shareable &= ty.is_copy_value();
        }
        Some(safety)
    }
}
