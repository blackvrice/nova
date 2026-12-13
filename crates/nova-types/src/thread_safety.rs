use std::collections::HashSet;

use crate::{LockKind, StructRegistry, Type, TypeId, TypeInterner};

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
        // A shared handle can be cloned from a read and its final owner may
        // run the payload destructor on another thread. Apply both predicates
        // below that handle, without affecting unrelated fields.
        let mut pending = vec![(self.get(ty)?, false)];
        let mut visited = HashSet::new();
        while let Some((ty, through_handle)) = pending.pop() {
            if !visited.insert((ty, through_handle)) {
                continue;
            }
            // Enum shapes already flatten every variant's fields, including Option and Result.
            if let Some(id) = ty.aggregate() {
                let shape = aggregates.get(&id)?;
                shape.layout.as_ref()?;
                // A user destructor has no thread-affinity analysis. A read borrow cannot run it.
                safety.sendable &= !shape.user_drop && !shape.class;
                safety.shareable &= !shape.class && (!through_handle || !shape.user_drop);
                if matches!(ty, Type::Enum(id) if LockKind::of(id) == Some(LockKind::Guard)) {
                    safety.sendable = false;
                    safety.shareable = false;
                }
                pending.extend(shape.fields.iter().map(|field| (field.ty, through_handle)));
                continue;
            }
            match ty {
                Type::Error => return None,
                Type::RawPointer { pointee, .. } => {
                    // Foreign allocations have no inferred thread or lifetime contract.
                    self.get(pointee)?;
                    safety.sendable = false;
                    safety.shareable = false;
                }
                Type::Shared(payload) | Type::Weak(payload) => {
                    pending.push((self.get(payload)?, true));
                    continue;
                }
                Type::Array(element) | Type::ReadOnlySpan(element) | Type::Span(element) => {
                    pending.push((self.get(element)?, through_handle));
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
