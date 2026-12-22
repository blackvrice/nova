//! P12 nominal aggregate identities and checked target-independent x64 layout.
use crate::{Type, TypeId};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct StructId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct FieldId {
    pub structure: StructId,
    pub index: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StructField {
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StructLayout {
    pub size: usize,
    pub align: usize,
    pub offsets: Vec<usize>,
    pub depth: usize,
    pub occurrences: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StructShape {
    pub name: String,
    pub fields: Vec<StructField>,
    pub layout: Option<StructLayout>,
    pub user_drop: bool,
    /// The fields describe heap storage. A class value holds only the object address.
    pub class: bool,
}
pub type StructRegistry = BTreeMap<StructId, StructShape>;

pub fn needs_drop(ty: Type, types: &StructRegistry) -> bool {
    let Some(root) = ty.aggregate() else {
        return matches!(
            ty,
            Type::Array(_)
                | Type::StringBuilder
                | Type::String
                | Type::Map(..)
                | Type::File
                | Type::Shared(_)
                | Type::Weak(_)
        );
    };
    let mut pending = vec![root];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !visited.insert(id) {
            continue;
        }
        if let Some(shape) = types.get(&id) {
            if shape.class || shape.user_drop {
                return true;
            }
            for field in &shape.fields {
                if matches!(
                    field.ty,
                    Type::Array(_)
                        | Type::StringBuilder
                        | Type::String
                        | Type::Map(..)
                        | Type::File
                        | Type::Shared(_)
                        | Type::Weak(_)
                ) {
                    return true;
                }
                pending.extend(field.ty.aggregate());
            }
        }
    }
    false
}

pub fn has_user_drop(
    ty: Type,
    types: &StructRegistry,
    array_element: impl Fn(TypeId) -> Option<Type>,
) -> bool {
    contains_owner(ty, types, array_element, false, true)
}

/// Handles and user destructors both require a transfer at a value boundary.
/// Only user destructors need the extra logical-drop flags in native storage.
pub fn requires_move(
    ty: Type,
    types: &StructRegistry,
    array_element: impl Fn(TypeId) -> Option<Type>,
) -> bool {
    contains_owner(ty, types, array_element, true, true)
}

pub fn contains_handle(
    ty: Type,
    types: &StructRegistry,
    array_element: impl Fn(TypeId) -> Option<Type>,
) -> bool {
    contains_owner(ty, types, array_element, true, false)
}

fn contains_owner(
    ty: Type,
    types: &StructRegistry,
    array_element: impl Fn(TypeId) -> Option<Type>,
    handles: bool,
    destructors: bool,
) -> bool {
    if ty.aggregate().is_none() && !matches!(ty, Type::Array(_)) {
        return handles
            && (ty.shared_payload().is_some() || matches!(ty, Type::File | Type::Map(..)));
    }
    let mut pending = vec![ty];
    let mut aggregates = std::collections::BTreeSet::new();
    let mut arrays = std::collections::BTreeSet::new();
    while let Some(ty) = pending.pop() {
        match ty {
            Type::Shared(_) | Type::Weak(_) | Type::Map(..) | Type::File if handles => return true,
            Type::Array(id) if arrays.insert(id) => pending.extend(array_element(id)),
            ty => {
                if let Some(shape) = ty
                    .aggregate()
                    .filter(|&id| aggregates.insert(id))
                    .and_then(|id| types.get(&id))
                {
                    if shape.class {
                        if handles {
                            return true;
                        }
                        // The object finalizer owns the fields, never the read snapshot.
                        continue;
                    }
                    if destructors && shape.user_drop {
                        return true;
                    }
                    pending.extend(shape.fields.iter().map(|field| field.ty));
                }
            }
        }
    }
    false
}

pub fn span_pair_element(ty: Type, types: &StructRegistry) -> Option<Type> {
    let Type::Tuple(id) = ty else { return None };
    let [left, right] = types.get(&id)?.fields.as_slice() else {
        return None;
    };
    (left.ty == right.ty && left.ty.span_element().is_some()).then_some(left.ty)
}

pub fn supports_span_element(ty: Type, mutable: bool, types: &StructRegistry) -> bool {
    is_copy_value(ty, types) || (!mutable && needs_drop(ty, types))
}

/// Copy depends on the fields of aggregate values, including every variant of
/// an enum. The registry stores the flattened fields of enum variants.
pub fn is_copy_value(ty: Type, types: &StructRegistry) -> bool {
    let Some(root) = ty.aggregate() else {
        return ty.is_copy_value();
    };
    let mut pending = vec![root];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !visited.insert(id) {
            continue;
        }
        let Some(shape) = types.get(&id) else {
            return false;
        };
        if shape.class || shape.user_drop {
            return false;
        }
        for field in &shape.fields {
            if let Some(id) = field.ty.aggregate() {
                pending.push(id);
            } else if !field.ty.is_copy_value() {
                return false;
            }
        }
    }
    true
}

impl StructShape {
    pub fn compute_layout(&self, types: &StructRegistry) -> Result<StructLayout, usize> {
        if self.class || !self.user_drop {
            return layout(&self.fields, types);
        }
        // The trailing flag distinguishes a live owner from an empty slot or read snapshot.
        let mut storage = self.fields.clone();
        storage.push(StructField {
            name: String::new(),
            ty: Type::Bool,
            mutable: false,
        });
        let mut result = layout(&storage, types)?;
        result.offsets.pop();
        Ok(result)
    }
}
/// Acyclic dependency order is established by the checker. Returns the field
/// causing an invalid dependency or a resource limit; never unchecked arithmetic.
pub fn layout(fields: &[StructField], types: &StructRegistry) -> Result<StructLayout, usize> {
    if fields.len() > 1024 {
        return Err(1024);
    }
    let mut out = StructLayout {
        size: 0,
        align: 1,
        offsets: vec![],
        depth: 1,
        occurrences: 0,
    };
    for (index, field) in fields.iter().enumerate() {
        let (size, align, depth, occurrences) = match field.ty {
            Type::Struct(id) if types.get(&id).is_some_and(|shape| shape.class) => (8, 8, 0, 0),
            t if t.aggregate().is_some() => {
                let id = t.aggregate().ok_or(index)?;
                let l = types
                    .get(&id)
                    .and_then(|s| s.layout.as_ref())
                    .ok_or(index)?;
                if !matches!(l.align, 1 | 2 | 4 | 8)
                    || !(1..=128).contains(&l.depth)
                    || l.size > 1_048_576
                    || l.occurrences > 65_536
                    || l.size % l.align != 0
                {
                    return Err(index);
                }
                (l.size, l.align, l.depth, l.occurrences)
            }
            Type::Unit => (0, 1, 0, 0),
            Type::Bool => (1, 1, 0, 0),
            Type::Char | Type::Float32 => (4, 4, 0, 0),
            Type::Float64 => (8, 8, 0, 0),
            // Both private x64 layouts contain three 8-byte fields.
            Type::Array(_) | Type::StringBuilder | Type::String => (24, 8, 0, 0),
            // Both supported targets use one opaque 64-bit handle.
            Type::Shared(_)
            | Type::Weak(_)
            | Type::Map(..)
            | Type::File
            | Type::RawPointer { .. }
            | Type::FunctionPointer(_) => (8, 8, 0, 0),
            t if t.integer().is_some() => {
                let n = t.integer().ok_or(index)?.bits() as usize / 8;
                (n, n, 0, 0)
            }
            _ => return Err(index),
        };
        out.size = out.size.checked_add(align - 1).ok_or(index)? / align * align;
        out.offsets.push(out.size);
        out.size = out.size.checked_add(size).ok_or(index)?;
        out.align = out.align.max(align);
        out.depth = out.depth.max(depth + 1);
        out.occurrences = out
            .occurrences
            .checked_add(1)
            .and_then(|v| v.checked_add(occurrences))
            .ok_or(index)?;
        if out.depth > 128 || out.occurrences > 65_536 || out.size > 1_048_576 {
            return Err(index);
        }
    }
    out.size = out
        .size
        .checked_add(out.align - 1)
        .ok_or(fields.len().saturating_sub(1))?
        / out.align
        * out.align;
    if out.size > 1_048_576 {
        return Err(fields.len().saturating_sub(1));
    }
    Ok(out)
}
