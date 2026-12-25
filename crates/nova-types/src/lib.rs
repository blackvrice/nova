//! P02 Stage A semantic types. No LLVM or target host type dependency.
mod aggregate;
pub use aggregate::{
    contains_handle, has_user_drop, is_copy_value, layout as struct_layout, needs_drop,
    requires_move, span_pair_element, supports_span_element, FieldId, StructField, StructId,
    StructLayout, StructRegistry, StructShape,
};
mod enumeration;
pub use enumeration::{atomic_kind, atomic_type, AtomicOp, ATOMIC_ORDER_ERROR, MEMORY_ORDER};
pub use enumeration::{
    enum_layout, span_option_layout, span_option_payload, ClockOp, EnumId, EnumRegistry, EnumShape,
    EnumVariant, SumFamily, SumKey, SumRegistry, VariantId, BOUNDARY_ERROR, DURATION, ENV_ERROR,
    INSTANT, PARSE_ERROR, RANDOM_ERROR, RANDOM_STATE, TIMESTAMP, UTF8_ERROR,
};
pub use enumeration::{
    LockKind, FILE_MODE, IO_ERROR, IO_ERROR_KIND, MUTEX_ERROR, THREAD_ERROR, THREAD_HANDLE,
};
mod float;
mod integer;
mod thread_safety;
/// Fixed operation numbers for the private nova_float_math ABI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FloatMath {
    Sqrt = 0,
    Cbrt = 1,
    Pow = 2,
    Exp = 3,
    Exp2 = 4,
    Log = 5,
    Log2 = 6,
    Log10 = 7,
    Remainder = 8,
    Hypot = 9,
    Sin = 10,
    Cos = 11,
    Tan = 12,
    Asin = 13,
    Acos = 14,
    Atan = 15,
    Atan2 = 16,
    Sinh = 17,
    Cosh = 18,
    Tanh = 19,
    Radians = 20,
    Degrees = 21,
}
impl FloatMath {
    pub fn binary(self) -> bool {
        matches!(
            self,
            Self::Pow | Self::Remainder | Self::Hypot | Self::Atan2
        )
    }
}
pub use float::{
    float_host_supported, FloatComparison, FloatError, FloatKind, FloatOp, FloatRounding,
    FloatValue,
};
pub use integer::{BitCount, IntKind, IntegerOp, IntegerValue};
pub use thread_safety::ThreadSafety;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum StringSearch {
    Contains = 0,
    StartsWith = 1,
    EndsWith = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum StringEdit {
    Append = 0,
    AppendChar = 1,
    Insert = 2,
    Remove = 3,
    Clear = 4,
    Truncate = 5,
    Reserve = 6,
    ShrinkToFit = 7,
    Replace = 8,
    Trim = 9,
    TrimStart = 10,
    TrimEnd = 11,
}
impl StringEdit {
    pub fn arguments(self) -> &'static [Type] {
        match self {
            Self::Append => &[Type::String],
            Self::AppendChar => &[Type::Char],
            Self::Insert => &[Type::UInt64, Type::String],
            Self::Remove => &[Type::UInt64, Type::UInt64],
            Self::Truncate | Self::Reserve => &[Type::UInt64],
            Self::Replace => &[Type::String, Type::String],
            Self::Clear | Self::ShrinkToFit | Self::Trim | Self::TrimStart | Self::TrimEnd => &[],
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum BuilderWrite {
    Append = 0,
    AppendLine = 1,
    AppendChar = 2,
    Reserve = 3,
}
impl BuilderWrite {
    pub fn argument(self) -> Type {
        match self {
            Self::Append | Self::AppendLine => Type::String,
            Self::AppendChar => Type::Char,
            Self::Reserve => Type::UInt64,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum StringTransform {
    Upper = 0,
    Lower = 1,
    Trim = 2,
    TrimStart = 3,
    TrimEnd = 4,
    Reverse = 5,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum DurationUnit {
    Nanos = 1,
    Micros = 1_000,
    Millis = 1_000_000,
    Seconds = 1_000_000_000,
    Minutes = 60_000_000_000,
    Hours = 3_600_000_000_000,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FilePathOp {
    ReadText = 0,
    ReadBytes = 1,
    ReadLines = 2,
    WriteText = 3,
    WriteBytes = 4,
    Append = 5,
    Create = 6,
    Exists = 7,
    Copy = 8,
    Move = 9,
    Remove = 10,
    DirCreate = 11,
    DirCreateAll = 12,
    DirExists = 13,
    DirList = 14,
    DirListFiles = 15,
    DirListDirectories = 16,
    DirRemove = 17,
    DirRemoveAll = 18,
    DirCurrent = 19,
    DirTemp = 20,
    PathJoin = 21,
    PathCombine = 22,
    PathNormalize = 23,
    PathParent = 24,
    PathFileName = 25,
    PathFileStem = 26,
    PathExtension = 27,
    PathChangeExtension = 28,
    PathIsAbsolute = 29,
    PathIsRelative = 30,
    PathAbsolute = 31,
    PathRelative = 32,
    PathCanonicalize = 33,
}
impl FilePathOp {
    pub fn needs_path(self) -> bool {
        !matches!(self, Self::DirCurrent | Self::DirTemp)
    }
    pub fn has_input(self) -> bool {
        matches!(
            self,
            Self::WriteText
                | Self::WriteBytes
                | Self::Append
                | Self::Copy
                | Self::Move
                | Self::PathJoin
                | Self::PathCombine
                | Self::PathChangeExtension
                | Self::PathRelative
        )
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FileCursorOp {
    Seek = 0,
    Position = 1,
    Size = 2,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamOp {
    ReadLine,
    ReadChar,
    ReadToEnd,
    Read,
    Write { stderr: bool },
    Flush { stderr: bool },
}

impl StreamOp {
    pub const fn text_mode(self) -> Option<u32> {
        match self {
            Self::ReadLine => Some(0),
            Self::ReadChar => Some(1),
            Self::ReadToEnd => Some(2),
            _ => None,
        }
    }
    pub const fn value_type(self) -> Type {
        match self {
            Self::ReadLine | Self::ReadToEnd => Type::String,
            Self::ReadChar => Type::Char,
            Self::Read | Self::Write { .. } => Type::UInt64,
            Self::Flush { .. } => Type::Unit,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FunctionTypeId(pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Type {
    Error,
    Unit,
    Int32,
    Int8,
    Int16,
    Int64,
    UInt8,
    UInt16,
    UInt32,
    UInt64,
    Float32,
    Float64,
    Bool,
    Char,
    String,
    StringBuilder,
    File,
    Function,
    FunctionPointer(FunctionTypeId),
    Struct(StructId),
    Tuple(StructId),
    Enum(EnumId),
    Array(TypeId),
    Map(TypeId, TypeId),
    Shared(TypeId),
    Weak(TypeId),
    /// Nullable foreign address. Copying it never transfers ownership of its allocation.
    RawPointer {
        pointee: TypeId,
        mutable: bool,
    },
    ReadOnlySpan(TypeId),
    Span(TypeId),
}
impl Type {
    pub const fn shared_payload(self) -> Option<TypeId> {
        match self {
            Self::Shared(payload) | Self::Weak(payload) => Some(payload),
            _ => None,
        }
    }
    pub const fn span_element(self) -> Option<TypeId> {
        match self {
            Self::ReadOnlySpan(element) | Self::Span(element) => Some(element),
            _ => None,
        }
    }
    /// A returned span borrows from the unique compatible span parameter.
    pub fn span_return_origin(self, parameters: impl IntoIterator<Item = Type>) -> Option<usize> {
        let element = self.span_element()?;
        let mut compatible = parameters.into_iter().enumerate().filter(|(_, parameter)| {
            parameter.span_element() == Some(element)
                && (!matches!(self, Self::Span(_)) || matches!(parameter, Self::Span(_)))
        });
        let (index, _) = compatible.next()?;
        compatible.next().is_none().then_some(index)
    }

    pub const fn aggregate(self) -> Option<StructId> {
        match self {
            Self::Struct(id) | Self::Tuple(id) => Some(id),
            Self::Enum(id) => Some(StructId(id.0)),
            _ => None,
        }
    }
    pub const fn float(self) -> Option<FloatKind> {
        match self {
            Self::Float32 => Some(FloatKind::F32),
            Self::Float64 => Some(FloatKind::F64),
            _ => None,
        }
    }
    pub const fn display_time(self) -> bool {
        matches!(self, Self::Enum(DURATION | TIMESTAMP))
    }
    pub const fn numeric(self) -> bool {
        self.integer().is_some() || self.float().is_some()
    }
    pub const fn c_scalar(self) -> bool {
        self.numeric() || matches!(self, Self::RawPointer { .. })
    }
    const fn is_copy_value(self) -> bool {
        self.c_scalar()
            || matches!(
                self,
                Self::Unit | Self::Bool | Self::Char | Self::FunctionPointer(_)
            )
    }
    pub fn widens_to(self, dest: Self) -> bool {
        if let (Some(source), Some(dest)) = (self.integer(), dest.integer()) {
            return source.widens_to(dest);
        }
        if let Some(dest) = dest.float() {
            return self == dest.ty()
                || self == Type::Float32 && dest == FloatKind::F64
                || self
                    .integer()
                    .is_some_and(|source| dest.accepts_integer(source));
        }
        false
    }
    pub fn common_numeric(self, other: Self) -> Option<Self> {
        if let (Some(a), Some(b)) = (self.integer(), other.integer()) {
            return a.common(b).map(IntKind::ty);
        }
        if self.float().is_some() || other.float().is_some() {
            return [Self::Float32, Self::Float64]
                .into_iter()
                .find(|&dest| self.widens_to(dest) && other.widens_to(dest));
        }
        None
    }
    pub fn map_key(self) -> bool {
        self.integer().is_some() || matches!(self, Self::Bool | Self::Char | Self::String)
    }

    pub const fn integer(self) -> Option<IntKind> {
        match self {
            Self::Int8 => Some(IntKind::I8),
            Self::Int16 => Some(IntKind::I16),
            Self::Int32 => Some(IntKind::I32),
            Self::Int64 => Some(IntKind::I64),
            Self::UInt8 => Some(IntKind::U8),
            Self::UInt16 => Some(IntKind::U16),
            Self::UInt32 => Some(IntKind::U32),
            Self::UInt64 => Some(IntKind::U64),
            _ => None,
        }
    }
}

/// P05 target-independent fixed-width values; no runtime or LLVM representation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConstValue {
    Int32(i32),
    Integer(IntegerValue),
    Float(FloatValue),
    Bool(bool),
    Char(char),
    String(String),
    Unit,
    Struct(StructId, Vec<ConstValue>),
    Tuple(StructId, Vec<ConstValue>),
    Enum(VariantId, Vec<ConstValue>),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CastError {
    InvalidTypes,
    OutOfRange,
    UnsupportedHost,
}
impl ConstValue {
    /// P10 explicit numeric conversion; never wrapping or saturating.
    pub fn checked_cast(&self, dest: Type) -> Result<Self, CastError> {
        if !self.ty().numeric() || !dest.numeric() {
            return Err(CastError::InvalidTypes);
        }
        if let Some(value) = self.integer() {
            if let Some(kind) = dest.integer() {
                return IntegerValue::new(kind, value.value())
                    .map(Self::from_integer)
                    .ok_or(CastError::OutOfRange);
            }
            return FloatValue::cast_integer(value, dest.float().expect("numeric target"))
                .map(Self::Float);
        }
        let Self::Float(value) = self else {
            unreachable!("numeric value")
        };
        if let Some(kind) = dest.integer() {
            value.truncated_integer(kind).map(Self::from_integer)
        } else {
            value
                .cast_float(dest.float().expect("numeric target"))
                .map(Self::Float)
        }
    }

    pub const fn ty(&self) -> Type {
        match self {
            Self::Int32(_) => Type::Int32,
            Self::Integer(value) => value.kind().ty(),
            Self::Float(value) => value.kind().ty(),
            Self::Bool(_) => Type::Bool,
            Self::Char(_) => Type::Char,
            Self::String(_) => Type::String,
            Self::Unit => Type::Unit,
            Self::Struct(id, _) => Type::Struct(*id),
            Self::Tuple(id, _) => Type::Tuple(*id),
            Self::Enum(id, _) => Type::Enum(id.enumeration),
        }
    }
    pub fn from_integer(value: IntegerValue) -> Self {
        if value.kind() == IntKind::I32 {
            Self::Int32(value.value() as i32)
        } else {
            Self::Integer(value)
        }
    }
    pub fn integer(&self) -> Option<IntegerValue> {
        match self {
            Self::Int32(value) => IntegerValue::new(IntKind::I32, *value as i128),
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }
    pub fn widen(&self, dest: Type) -> Option<Self> {
        if let Some(dest) = dest.float() {
            return match self {
                Self::Float(value) => value.widen(dest).map(Self::Float),
                _ => self
                    .integer()
                    .and_then(|value| FloatValue::from_integer(value, dest))
                    .map(Self::Float),
            };
        }
        self.integer()
            .and_then(|value| dest.integer().and_then(|dest| value.widen(dest)))
            .map(Self::from_integer)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct TypeId(usize);
impl TypeId {
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct TypeInterner {
    types: Vec<Type>,
}
impl TypeInterner {
    pub fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(index) = self.types.iter().position(|existing| *existing == ty) {
            return TypeId(index);
        }
        let id = TypeId(self.types.len());
        self.types.push(ty);
        id
    }
    pub fn get(&self, id: TypeId) -> Option<Type> {
        self.types.get(id.0).copied()
    }
    /// ErrorType suppresses errors originating in an earlier check.
    pub fn compatible(&self, actual: TypeId, expected: TypeId) -> bool {
        match (self.get(actual), self.get(expected)) {
            (Some(Type::Error), Some(_)) | (Some(_), Some(Type::Error)) => true,
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }
}

impl Drop for ConstValue {
    fn drop(&mut self) {
        let mut pending = match self {
            Self::Struct(_, fields) | Self::Tuple(_, fields) | Self::Enum(_, fields) => {
                std::mem::take(fields)
            }
            _ => return,
        };
        while let Some(mut value) = pending.pop() {
            if let Self::Struct(_, fields) | Self::Tuple(_, fields) | Self::Enum(_, fields) =
                &mut value
            {
                pending.append(fields);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_interning_and_error_compatibility() {
        let mut types = TypeInterner::default();
        let int = types.intern(Type::Int32);
        let string = types.intern(Type::String);
        let error = types.intern(Type::Error);
        for _ in 0..100 {
            assert_eq!(types.intern(Type::Int32), int);
        }
        assert!(!types.compatible(int, string));
        assert!(types.compatible(error, string));
        assert!(types.compatible(int, error));
        assert_eq!(types.get(TypeId(100)), None);
        assert!(!types.compatible(TypeId(100), error));
    }
}
