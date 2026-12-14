//! P14 finite nominal tagged values, independent of LLVM.
use crate::{struct_layout, StructField, StructLayout, StructRegistry, Type};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EnumId(pub usize);

/// Prelude enums live above the range of source and instantiated aggregate IDs.
pub const BOUNDARY_ERROR: EnumId = EnumId(usize::MAX);
pub const UTF8_ERROR: EnumId = EnumId(usize::MAX - 1);
pub const PARSE_ERROR: EnumId = EnumId(usize::MAX - 2);
pub const ENV_ERROR: EnumId = EnumId(usize::MAX - 3);
pub const INSTANT: EnumId = EnumId(usize::MAX - 4);
pub const DURATION: EnumId = EnumId(usize::MAX - 5);
pub const TIMESTAMP: EnumId = EnumId(usize::MAX - 6);
pub const RANDOM_ERROR: EnumId = EnumId(usize::MAX - 7);
pub const RANDOM_STATE: EnumId = EnumId(usize::MAX - 8);
pub const FILE_MODE: EnumId = EnumId(usize::MAX - 9);
pub const IO_ERROR_KIND: EnumId = EnumId(usize::MAX - 10);
pub const IO_ERROR: EnumId = EnumId(usize::MAX - 11);
pub const MEMORY_ORDER: EnumId = EnumId(usize::MAX - 12);
pub const ATOMIC_ORDER_ERROR: EnumId = EnumId(usize::MAX - 13);
const FIRST_ATOMIC: usize = usize::MAX - 14;
pub const THREAD_HANDLE: EnumId = EnumId(FIRST_ATOMIC - crate::IntKind::ALL.len());
pub const THREAD_ERROR: EnumId = EnumId(THREAD_HANDLE.0 - 1);
pub const MUTEX_ERROR: EnumId = EnumId(THREAD_ERROR.0 - 1);

const FIRST_LOCK_HANDLE: usize = MUTEX_ERROR.0 - 1;
const MAX_LOCK_HANDLES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LockKind {
    Mutex,
    Guard,
}

impl LockKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mutex => "Mutex",
            Self::Guard => "Guard",
        }
    }

    pub fn of(id: EnumId) -> Option<Self> {
        let offset = FIRST_LOCK_HANDLE.checked_sub(id.0)?;
        (offset < MAX_LOCK_HANDLES).then_some(if offset % 2 == 0 {
            Self::Mutex
        } else {
            Self::Guard
        })
    }

    pub fn id(self, instance: usize) -> Option<EnumId> {
        let start = instance.checked_mul(2)?;
        let offset = start.checked_add(usize::from(self == Self::Guard))?;
        (offset < MAX_LOCK_HANDLES).then(|| EnumId(FIRST_LOCK_HANDLE - offset))
    }
}

pub const fn atomic_type(kind: crate::IntKind) -> EnumId {
    EnumId(FIRST_ATOMIC - kind as usize)
}

pub fn atomic_kind(id: EnumId) -> Option<crate::IntKind> {
    crate::IntKind::ALL
        .get(FIRST_ATOMIC.checked_sub(id.0)?)
        .copied()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AtomicOp {
    Load,
    Store,
    CompareExchange,
}

impl AtomicOp {
    pub const fn arguments(self, kind: crate::IntKind) -> [Option<crate::Type>; 4] {
        let order = Some(crate::Type::Enum(MEMORY_ORDER));
        match self {
            Self::Load => [order, None, None, None],
            Self::Store => [Some(kind.ty()), order, None, None],
            Self::CompareExchange => [Some(kind.ty()), Some(kind.ty()), order, order],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClockOp {
    MonotonicNow,
    WallNow,
    Elapsed,
}

impl ClockOp {
    pub const fn result(self) -> EnumId {
        match self {
            Self::MonotonicNow => INSTANT,
            Self::WallNow => TIMESTAMP,
            Self::Elapsed => DURATION,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VariantId {
    pub enumeration: EnumId,
    pub index: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<StructField>,
    pub layout: Option<StructLayout>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnumShape {
    pub name: String,
    pub variants: Vec<EnumVariant>,
}
pub type EnumRegistry = BTreeMap<EnumId, EnumShape>;

/// Returns the flattened payload edge causing invalid layout or a limit.
pub fn enum_layout(shape: &mut EnumShape, types: &StructRegistry) -> Result<StructLayout, usize> {
    layout(shape, types, false)
}

/// Compiler-generated Option of a single borrowed span. Ordinary source enums
/// still cannot store borrowed fields, irrespective of their variant names.
pub fn span_option_layout(
    shape: &mut EnumShape,
    types: &StructRegistry,
) -> Result<StructLayout, usize> {
    if !matches!(shape.variants.as_slice(), [some, none]
        if some.name == "Some" && none.name == "None" && none.fields.is_empty()
            && matches!(some.fields.as_slice(), [field] if field.ty.span_element().is_some()))
    {
        return Err(0);
    }
    layout(shape, types, true)
}

fn layout(
    shape: &mut EnumShape,
    types: &StructRegistry,
    span_option: bool,
) -> Result<StructLayout, usize> {
    if shape.variants.is_empty() || shape.variants.len() > 1024 {
        return Err(0);
    }
    let mut align = 1usize;
    let mut size = 0usize;
    let mut depth = 1usize;
    let mut occurrences = 0usize;
    let mut edge = 0;
    for variant in &mut shape.variants {
        let layout = match variant.fields.as_slice() {
            [_] if span_option => StructLayout {
                size: 16,
                align: 8,
                offsets: vec![0],
                depth: 1,
                occurrences: 1,
            },
            fields => struct_layout(fields, types).map_err(|at| edge + at)?,
        };
        occurrences = occurrences.checked_add(layout.occurrences).ok_or(edge)?;
        if occurrences > 65_536 {
            return Err(edge);
        }
        align = align.max(layout.align);
        size = size.max(layout.size);
        depth = depth.max(layout.depth);
        variant.layout = Some(layout);
        edge += variant.fields.len();
    }
    let offset = (4usize.checked_add(align - 1).ok_or(edge)? / align) * align;
    align = align.max(4);
    size = offset
        .checked_add(size)
        .and_then(|s| s.checked_add(align - 1))
        .ok_or(edge)?
        / align
        * align;
    if size > 1_048_576 {
        return Err(edge.saturating_sub(1));
    }
    Ok(StructLayout {
        size,
        align,
        depth,
        occurrences,
        offsets: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StructId, StructShape, Type};
    #[test]
    fn array_option_uses_aligned_payload_storage_and_is_not_copy() {
        let array = Type::Array(crate::TypeId(0));
        let fields = vec![StructField {
            name: "0".into(),
            ty: array,
            mutable: false,
        }];
        let mut shape = EnumShape {
            name: "Option<Array<int>>".into(),
            variants: vec![
                EnumVariant {
                    name: "Some".into(),
                    fields: fields.clone(),
                    layout: None,
                },
                EnumVariant {
                    name: "None".into(),
                    fields: vec![],
                    layout: None,
                },
            ],
        };
        let mut registry = StructRegistry::new();
        let layout = enum_layout(&mut shape, &registry).unwrap();
        assert_eq!((layout.size, layout.align), (32, 8));
        let payload = shape.variants[0].layout.as_ref().unwrap();
        assert_eq!(
            (payload.size, payload.align, payload.offsets.as_slice()),
            (24, 8, &[0][..])
        );
        registry.insert(
            StructId(0),
            StructShape {
                name: shape.name,
                fields,
                class: false,
                user_drop: false,
                layout: Some(layout),
            },
        );
        assert!(!crate::is_copy_value(Type::Enum(EnumId(0)), &registry));
        assert!(crate::is_copy_value(Type::Int32, &registry));
    }

    #[test]
    fn p14_layout_tag_padding_and_payload_size_limit_are_checked() {
        let sid = StructId(1);
        let mut types = StructRegistry::new();
        types.insert(
            sid,
            StructShape {
                name: "cached".into(),
                fields: vec![],
                class: false,
                user_drop: false,
                layout: Some(StructLayout {
                    size: 1_048_568,
                    align: 8,
                    depth: 1,
                    occurrences: 0,
                    offsets: vec![],
                }),
            },
        );
        let mut shape = EnumShape {
            name: "E".into(),
            variants: vec![EnumVariant {
                name: "A".into(),
                fields: vec![StructField {
                    name: "0".into(),
                    ty: Type::Struct(sid),
                    mutable: false,
                }],
                layout: None,
            }],
        };
        let layout = enum_layout(&mut shape, &types).unwrap();
        assert_eq!(
            (layout.size, layout.align, layout.depth, layout.occurrences),
            (1_048_576, 8, 2, 1)
        );
        types.get_mut(&sid).unwrap().layout.as_mut().unwrap().size = 1_048_576;
        assert_eq!(enum_layout(&mut shape, &types), Err(0));
        types.get_mut(&sid).unwrap().layout.as_mut().unwrap().align = 0;
        assert_eq!(enum_layout(&mut shape, &types), Err(0));
        shape.variants.clear();
        assert_eq!(enum_layout(&mut shape, &types), Err(0));
    }
}

/// P15 identity is independent of user Enum names and structural lookalikes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum SumFamily {
    Option,
    Result,
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct SumKey {
    pub family: SumFamily,
    pub arguments: Vec<crate::Type>,
}
pub type SumRegistry = BTreeMap<EnumId, SumKey>;

/// Only compiler-produced conditional views carry a span inside an Option.
pub fn span_option_payload(ty: Type, sums: &SumRegistry) -> Option<Type> {
    let Type::Enum(id) = ty else { return None };
    let key = sums.get(&id)?;
    let [view] = key.arguments.as_slice() else {
        return None;
    };
    (key.family == SumFamily::Option && view.span_element().is_some()).then_some(*view)
}
