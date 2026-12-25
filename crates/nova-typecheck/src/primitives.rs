//! Read-only methods on built-in value types.
use crate::{Checker, Context};
use nova_hir::{HirId, HirKind, SymbolId};
use nova_source::Span;
use nova_syntax::Symbol;
use nova_types::{
    AtomicOp, ClockOp, IntKind, LockKind, StreamOp, StringSearch, SumFamily, SumKey, Type, TypeId,
    VariantId,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimitiveMethod {
    ArrayNew,
    BuilderNew,
    BuilderInsert,
    BuilderRemove,
    BuilderClear,
    StringClone,
    StringCapacity,
    StringEdit(nova_types::StringEdit),
    ToBuilder,
    BuilderClone,
    BuilderWrite(nova_types::BuilderWrite),
    BuilderLength,
    BuilderCapacity,
    BuilderText,
    MapNew,
    AtomicNew,
    Convert(Type),
    CloneHandle,
    Atomic(AtomicOp, IntKind),
    ThreadSpawn,
    ThreadJoin,
    MutexNew,
    MutexLock,
    GuardView {
        mutable: bool,
    },
    ByteLength,
    ScalarLength,
    GraphemeLength,
    Bytes,
    IsEmpty,
    IsBlank,
    Transform(nova_types::StringTransform),
    Chars,
    Split,
    SplitOnce,
    StringJoin(TypeId),
    StringFormat(TypeId),
    Lines,
    ScalarAt,
    SliceBytes,
    SliceScalars {
        by_count: bool,
    },
    FromUtf8,
    IsValidUtf8,
    ToUtf8,
    IntegerLimit(nova_types::IntegerValue),
    FloatLimit(nova_types::FloatValue),
    ParseInteger(IntKind),
    ParseFloat(nova_types::FloatKind),
    ParseRadix(IntKind),
    ToRadix,
    EnvironmentGet,
    DurationFrom(nova_types::DurationUnit),
    DurationAs(nova_types::DurationUnit),
    InstantElapsed,
    DurationSince,
    LocalOffset,
    Clock(ClockOp),
    RandomFillSecure,
    RandomSeeded,
    RandomNext,
    FilePath(nova_types::FilePathOp),
    FileOpen,
    FileClose,
    FileRead(TypeId),
    FileWrite(TypeId),
    FileCursor(nova_types::FileCursorOp),
    FileFlush,
    Stream(StreamOp),
    Concat,
    Search(StringSearch),
    StringIndex {
        last: bool,
    },
    StringCount,
    Repeat,
    Pad {
        left: bool,
    },
    Replace {
        first: bool,
    },
    Checked(Symbol),
    Wrapping(Symbol),
    Saturating(Symbol),
    BitCount(nova_types::BitCount),
    SwapBytes,
    Rotate {
        left: bool,
    },
    IsNan,
    IsInfinite,
    IsFinite,
    FloatMath(nova_types::FloatMath),
    FloatRound(nova_types::FloatRounding),
    Abs,
    IntegerAbs,
    Sign,
    Extremum {
        maximum: bool,
    },
    Clamp,
    IsAscii,
    ToString,
    SumIsVariant(VariantId),
    SumFilter(Type),
    SumOkOr,
    SumToOption {
        index: usize,
    },
    SumMap {
        index: usize,
        flatten: bool,
    },
    SumExtract {
        payload: Type,
        index: usize,
        expect: bool,
    },
    SumDefault {
        payload: Type,
        argument: Type,
        lazy: bool,
    },
}

impl PrimitiveMethod {
    pub fn is_static(self) -> bool {
        matches!(
            self,
            Self::MapNew
                | Self::BuilderNew
                | Self::ArrayNew
                | Self::Convert(_)
                | Self::AtomicNew
                | Self::ThreadSpawn
                | Self::ThreadJoin
                | Self::MutexNew
                | Self::IsValidUtf8
                | Self::FromUtf8
                | Self::FloatLimit(_)
                | Self::IntegerLimit(_)
                | Self::ParseRadix(_)
                | Self::ParseFloat(_)
                | Self::ParseInteger(_)
                | Self::EnvironmentGet
                | Self::DurationFrom(_)
                | Self::LocalOffset
                | Self::Clock(_)
                | Self::RandomFillSecure
                | Self::RandomSeeded
                | Self::RandomNext
                | Self::FilePath(_)
                | Self::FileOpen
                | Self::FileClose
                | Self::Stream(_)
        )
    }

    pub(super) fn arguments(self, receiver: Type) -> [Option<Type>; 4] {
        match self {
            Self::DurationFrom(_) => [Some(Type::UInt64), None, None, None],
            Self::DurationSince => [Some(Type::Enum(nova_types::INSTANT)), None, None, None],
            Self::SumExtract { expect: true, .. } => [Some(Type::String), None, None, None],
            Self::SumFilter(argument) | Self::SumDefault { argument, .. } => {
                [Some(argument), None, None, None]
            }
            Self::Atomic(operation, kind) => operation.arguments(kind),
            Self::Replace { .. } => [Some(Type::String), Some(Type::String), None, None],
            Self::Pad { .. } => [Some(Type::UInt64), Some(Type::Char), None, None],
            Self::Repeat | Self::ScalarAt => [Some(Type::UInt64), None, None, None],
            Self::SliceScalars { .. } | Self::SliceBytes => {
                [Some(Type::UInt64), Some(Type::UInt64), None, None]
            }
            Self::FilePath(op) if !op.needs_path() => [None; 4],
            Self::FilePath(op) => [
                Some(Type::String),
                op.has_input().then_some(receiver),
                None,
                None,
            ],
            Self::FileOpen => [
                Some(Type::String),
                Some(Type::Enum(nova_types::FILE_MODE)),
                None,
                None,
            ],
            Self::FloatMath(op) if op.binary() => [Some(receiver), None, None, None],
            Self::Extremum { .. } => [Some(receiver), None, None, None],
            Self::Clamp => [Some(receiver), Some(receiver), None, None],
            Self::ParseRadix(_) => [Some(Type::String), Some(Type::UInt64), None, None],
            Self::ToRadix | Self::Rotate { .. } => [Some(Type::UInt64), None, None, None],
            Self::BuilderInsert => [Some(Type::UInt64), Some(Type::String), None, None],
            Self::BuilderRemove => [Some(Type::UInt64), Some(Type::UInt64), None, None],
            Self::StringEdit(op) => std::array::from_fn(|i| op.arguments().get(i).copied()),
            Self::BuilderWrite(op) => [Some(op.argument()), None, None, None],
            Self::StringFormat(element) | Self::StringJoin(element) => {
                [Some(Type::Array(element)), None, None, None]
            }
            Self::FileCursor(nova_types::FileCursorOp::Seek) => {
                [Some(Type::UInt64), None, None, None]
            }
            Self::FileRead(byte) => [Some(Type::Span(byte)), None, None, None],
            Self::FileWrite(byte) => [Some(Type::ReadOnlySpan(byte)), None, None, None],
            Self::StringIndex { .. }
            | Self::SplitOnce
            | Self::Split
            | Self::StringCount
            | Self::Search(_)
            | Self::Concat
            | Self::ParseFloat(_)
            | Self::ParseInteger(_)
            | Self::EnvironmentGet => [Some(Type::String), None, None, None],
            Self::Convert(_)
            | Self::AtomicNew
            | Self::ThreadSpawn
            | Self::ThreadJoin
            | Self::MutexNew
            | Self::Checked(_)
            | Self::Saturating(_)
            | Self::Wrapping(_)
            | Self::IsValidUtf8
            | Self::FromUtf8
            | Self::LocalOffset
            | Self::Clock(ClockOp::Elapsed)
            | Self::RandomFillSecure
            | Self::RandomSeeded
            | Self::FileClose
            | Self::Stream(StreamOp::Read | StreamOp::Write { .. })
            | Self::RandomNext => [Some(receiver), None, None, None],
            _ => [None; 4],
        }
    }

    fn lookup(ty: Type, name: &str) -> Option<Self> {
        if ty == Type::String {
            use nova_types::StringEdit as Edit;
            let op = match name {
                "clone" => return Some(Self::StringClone),
                "toStringBuilder" => return Some(Self::ToBuilder),
                "capacity" => return Some(Self::StringCapacity),
                "append" => Some(Edit::Append),
                "appendChar" => Some(Edit::AppendChar),
                "insert" => Some(Edit::Insert),
                "remove" => Some(Edit::Remove),
                "clear" => Some(Edit::Clear),
                "truncate" => Some(Edit::Truncate),
                "reserve" => Some(Edit::Reserve),
                "shrinkToFit" => Some(Edit::ShrinkToFit),
                "replaceInPlace" => Some(Edit::Replace),
                "trimInPlace" => Some(Edit::Trim),
                "trimStartInPlace" => Some(Edit::TrimStart),
                "trimEndInPlace" => Some(Edit::TrimEnd),
                _ => None,
            };
            if let Some(op) = op {
                return Some(Self::StringEdit(op));
            }
        }
        Some(match name {
            "length" | "scalarLength" if ty == Type::String => Self::ScalarLength,
            "graphemeLength" if ty == Type::String => Self::GraphemeLength,
            "byteLength" if ty == Type::String => Self::ByteLength,
            "bytes" if ty == Type::String => Self::Bytes,
            "splitOnce" if ty == Type::String => Self::SplitOnce,
            "split" if ty == Type::String => Self::Split,
            "lines" if ty == Type::String => Self::Lines,
            "toUtf8" if ty == Type::String => Self::ToUtf8,
            "chars" if ty == Type::String => Self::Chars,
            "toUpper" if ty == Type::String => Self::Transform(nova_types::StringTransform::Upper),
            "toLower" if ty == Type::String => Self::Transform(nova_types::StringTransform::Lower),
            "trim" if ty == Type::String => Self::Transform(nova_types::StringTransform::Trim),
            "trimStart" if ty == Type::String => {
                Self::Transform(nova_types::StringTransform::TrimStart)
            }
            "trimEnd" if ty == Type::String => {
                Self::Transform(nova_types::StringTransform::TrimEnd)
            }
            "reverse" if ty == Type::String => {
                Self::Transform(nova_types::StringTransform::Reverse)
            }
            "isBlank" if ty == Type::String => Self::IsBlank,
            "isEmpty" if ty == Type::String => Self::IsEmpty,
            "scalarAt" if ty == Type::String => Self::ScalarAt,
            "slice" | "substring" if ty == Type::String => Self::SliceScalars {
                by_count: name == "substring",
            },
            "sliceBytes" if ty == Type::String => Self::SliceBytes,
            "indexOf" | "lastIndexOf" if ty == Type::String => Self::StringIndex {
                last: name == "lastIndexOf",
            },
            "padLeft" | "padRight" if ty == Type::String => Self::Pad {
                left: name == "padLeft",
            },
            "repeat" if ty == Type::String => Self::Repeat,
            "replace" | "replaceFirst" if ty == Type::String => Self::Replace {
                first: name == "replaceFirst",
            },
            "count" if ty == Type::String => Self::StringCount,
            "contains" if ty == Type::String => Self::Search(StringSearch::Contains),
            "startsWith" if ty == Type::String => Self::Search(StringSearch::StartsWith),
            "endsWith" if ty == Type::String => Self::Search(StringSearch::EndsWith),
            "concat" if ty == Type::String => Self::Concat,
            "toRadix" if ty.integer().is_some() => Self::ToRadix,
            "toString" if ty.numeric() || matches!(ty, Type::Char | Type::Bool | Type::String) => {
                Self::ToString
            }
            "checkedAdd" if ty.integer().is_some() => Self::Checked(Symbol::Plus),
            "checkedSub" if ty.integer().is_some() => Self::Checked(Symbol::Minus),
            "checkedMul" if ty.integer().is_some() => Self::Checked(Symbol::Star),
            "checkedDiv" if ty.integer().is_some() => Self::Checked(Symbol::Slash),
            "countOnes" if ty.integer().is_some() => Self::BitCount(nova_types::BitCount::Ones),
            "countZeros" if ty.integer().is_some() => Self::BitCount(nova_types::BitCount::Zeros),
            "leadingZeros" if ty.integer().is_some() => {
                Self::BitCount(nova_types::BitCount::LeadingZeros)
            }
            "trailingZeros" if ty.integer().is_some() => {
                Self::BitCount(nova_types::BitCount::TrailingZeros)
            }
            "swapBytes" if ty.integer().is_some() => Self::SwapBytes,
            "rotateLeft" if ty.integer().is_some() => Self::Rotate { left: true },
            "rotateRight" if ty.integer().is_some() => Self::Rotate { left: false },
            "saturatingAdd" if ty.integer().is_some() => Self::Saturating(Symbol::Plus),
            "saturatingSub" if ty.integer().is_some() => Self::Saturating(Symbol::Minus),
            "saturatingMul" if ty.integer().is_some() => Self::Saturating(Symbol::Star),
            "wrappingAdd" if ty.integer().is_some() => Self::Wrapping(Symbol::Plus),
            "wrappingSub" if ty.integer().is_some() => Self::Wrapping(Symbol::Minus),
            "wrappingMul" if ty.integer().is_some() => Self::Wrapping(Symbol::Star),
            "isNaN" if ty.float().is_some() => Self::IsNan,
            "isInfinite" if ty.float().is_some() => Self::IsInfinite,
            "isFinite" if ty.float().is_some() => Self::IsFinite,
            "sqrt" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Sqrt),
            "cbrt" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Cbrt),
            "pow" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Pow),
            "exp" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Exp),
            "exp2" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Exp2),
            "log" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Log),
            "log2" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Log2),
            "log10" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Log10),
            "remainder" if ty.float().is_some() => {
                Self::FloatMath(nova_types::FloatMath::Remainder)
            }
            "hypot" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Hypot),
            "sin" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Sin),
            "cos" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Cos),
            "tan" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Tan),
            "asin" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Asin),
            "acos" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Acos),
            "atan" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Atan),
            "atan2" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Atan2),
            "sinh" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Sinh),
            "cosh" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Cosh),
            "tanh" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Tanh),
            "radians" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Radians),
            "degrees" if ty.float().is_some() => Self::FloatMath(nova_types::FloatMath::Degrees),
            "floor" if ty.float().is_some() => Self::FloatRound(nova_types::FloatRounding::Floor),
            "ceil" if ty.float().is_some() => Self::FloatRound(nova_types::FloatRounding::Ceil),
            "round" if ty.float().is_some() => Self::FloatRound(nova_types::FloatRounding::Round),
            "trunc" if ty.float().is_some() => Self::FloatRound(nova_types::FloatRounding::Trunc),
            "fract" if ty.float().is_some() => Self::FloatRound(nova_types::FloatRounding::Fract),
            "abs" if ty.integer().is_some() => Self::IntegerAbs,
            "min" if ty.numeric() => Self::Extremum { maximum: false },
            "max" if ty.numeric() => Self::Extremum { maximum: true },
            "clamp" if ty.numeric() => Self::Clamp,
            "sign" if ty.numeric() => Self::Sign,
            "abs" if ty.float().is_some() => Self::Abs,
            "isAscii" if ty == Type::Char => Self::IsAscii,
            _ => return None,
        })
    }
}

impl Checker<'_> {
    pub(super) fn atomic_of(&mut self, origin: HirId, element: Type) -> Type {
        if let Some(kind) = element.integer() {
            return self.prelude_enum(nova_types::atomic_type(kind));
        }
        if element != Type::Error {
            self.report(
                2101,
                self.module.nodes()[origin.0].span,
                "Atomic requires a fixed-width integer type",
                None,
            );
        }
        Type::Error
    }

    pub(super) fn atomic_type_syntax(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        if self.module.symbol(name) != Some("Atomic") || self.type_definition(id, name).is_some() {
            return None;
        }
        let [element] = node.children.as_slice() else {
            self.report(2101, node.span, "Atomic requires one type argument", None);
            return Some(Type::Error);
        };
        Some(self.atomic_of(id, self.ty(self.result.type_table[element.0])))
    }

    pub(super) fn atomic_initializer_expected(&self, context: Context) -> Type {
        match context.expected.map(|ty| self.ty(ty)) {
            Some(Type::Enum(id)) => nova_types::atomic_kind(id).map_or(Type::Error, IntKind::ty),
            _ => Type::Error,
        }
    }

    pub(super) fn byte_array_type(&mut self) -> Type {
        Type::Array(self.result.types.intern(Type::UInt8))
    }

    pub(super) fn static_primitive_method(&self, id: HirId) -> Option<PrimitiveMethod> {
        let HirKind::VariantPath { owner, name, .. } = self.module.nodes()[id.0].kind else {
            return None;
        };
        if self.module.symbol(name) == Some("new") && self.builtin_array(id, owner) {
            return Some(PrimitiveMethod::ArrayNew);
        }
        if self.type_definition(id, owner).is_some() {
            return None;
        }
        if self.module.symbol(name) == Some("new") && self.module.symbol(owner) == Some("Map") {
            return Some(PrimitiveMethod::MapNew);
        }
        let owner_symbol = owner;
        let owner = self.module.symbol(owner_symbol)?;
        if matches!(owner, "Thread" | "Mutex" | "Convert")
            && self
                .module
                .owner(id)
                .is_some_and(|unit| self.foreign_modules.contains(&(unit, owner_symbol)))
        {
            return None;
        }
        if owner == "Convert" {
            let dest = match self.module.symbol(name)? {
                "toInt8" => Type::Int8,
                "toInt16" => Type::Int16,
                "toInt32" | "toInt" => Type::Int32,
                "toInt64" => Type::Int64,
                "toUInt8" | "toByte" => Type::UInt8,
                "toUInt16" => Type::UInt16,
                "toUInt32" | "toUInt" => Type::UInt32,
                "toUInt64" => Type::UInt64,
                "toFloat32" | "toFloat" => Type::Float32,
                "toFloat64" | "toDouble" => Type::Float64,
                _ => return None,
            };
            return Some(PrimitiveMethod::Convert(dest));
        }
        match self.module.symbol(name)? {
            "new" if owner == "Atomic" => Some(PrimitiveMethod::AtomicNew),
            "spawn" if owner == "Thread" => Some(PrimitiveMethod::ThreadSpawn),
            "join" if owner == "Thread" => Some(PrimitiveMethod::ThreadJoin),
            "new" if owner == "Mutex" => Some(PrimitiveMethod::MutexNew),
            "isValidUtf8" if owner == "string" => Some(PrimitiveMethod::IsValidUtf8),
            "new" if owner == "StringBuilder" => Some(PrimitiveMethod::BuilderNew),
            "fromUtf8" if owner == "string" => Some(PrimitiveMethod::FromUtf8),
            "get" if owner == "Env" => Some(PrimitiveMethod::EnvironmentGet),
            "monotonicNow" if owner == "Clock" => {
                Some(PrimitiveMethod::Clock(ClockOp::MonotonicNow))
            }
            "fromNanos" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Nanos,
            )),
            "fromMicros" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Micros,
            )),
            "fromMillis" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Millis,
            )),
            "fromSeconds" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Seconds,
            )),
            "fromMinutes" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Minutes,
            )),
            "fromHours" if owner == "Duration" => Some(PrimitiveMethod::DurationFrom(
                nova_types::DurationUnit::Hours,
            )),
            "now" if owner == "Instant" => Some(PrimitiveMethod::Clock(ClockOp::MonotonicNow)),
            "localOffsetMinutes" if owner == "Clock" => Some(PrimitiveMethod::LocalOffset),
            "wallNow" if owner == "Clock" => Some(PrimitiveMethod::Clock(ClockOp::WallNow)),
            "elapsed" if owner == "Clock" => Some(PrimitiveMethod::Clock(ClockOp::Elapsed)),
            "fillSecure" if owner == "Random" => Some(PrimitiveMethod::RandomFillSecure),
            "seed" | "seeded" if owner == "Random" => Some(PrimitiveMethod::RandomSeeded),
            "next" if owner == "Random" => Some(PrimitiveMethod::RandomNext),
            "create" if owner == "Directory" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::DirCreate))
            }
            "createAll" if owner == "Directory" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::DirCreateAll,
            )),
            "exists" if owner == "Directory" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::DirExists))
            }
            "list" if owner == "Directory" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::DirList))
            }
            "listFiles" if owner == "Directory" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::DirListFiles,
            )),
            "listDirectories" if owner == "Directory" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::DirListDirectories,
            )),
            "remove" if owner == "Directory" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::DirRemove))
            }
            "removeAll" if owner == "Directory" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::DirRemoveAll,
            )),
            "current" if owner == "Directory" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::DirCurrent,
            )),
            "temp" if owner == "Directory" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::DirTemp))
            }
            "join" if owner == "Path" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::PathJoin))
            }
            "combine" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathCombine,
            )),
            "normalize" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathNormalize,
            )),
            "parent" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathParent,
            )),
            "fileName" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathFileName,
            )),
            "fileStem" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathFileStem,
            )),
            "extension" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathExtension,
            )),
            "changeExtension" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathChangeExtension,
            )),
            "isAbsolute" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathIsAbsolute,
            )),
            "isRelative" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathIsRelative,
            )),
            "absolute" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathAbsolute,
            )),
            "relative" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathRelative,
            )),
            "canonicalize" if owner == "Path" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::PathCanonicalize,
            )),
            "readAllText" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::ReadText))
            }
            "readAllBytes" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::ReadBytes))
            }
            "readLines" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::ReadLines))
            }
            "writeAllText" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::WriteText))
            }
            "writeAllBytes" if owner == "File" => Some(PrimitiveMethod::FilePath(
                nova_types::FilePathOp::WriteBytes,
            )),
            "append" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Append))
            }
            "create" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Create))
            }
            "exists" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Exists))
            }
            "copy" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Copy))
            }
            "move" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Move))
            }
            "remove" if owner == "File" => {
                Some(PrimitiveMethod::FilePath(nova_types::FilePathOp::Remove))
            }
            "open" if owner == "File" => Some(PrimitiveMethod::FileOpen),
            "close" if owner == "File" => Some(PrimitiveMethod::FileClose),
            "readLine" if owner == "Stdin" => Some(PrimitiveMethod::Stream(StreamOp::ReadLine)),
            "readChar" if owner == "Stdin" => Some(PrimitiveMethod::Stream(StreamOp::ReadChar)),
            "readToEnd" if owner == "Stdin" => Some(PrimitiveMethod::Stream(StreamOp::ReadToEnd)),
            "read" if owner == "Stdin" => Some(PrimitiveMethod::Stream(StreamOp::Read)),
            "write" if matches!(owner, "Stdout" | "Stderr") => {
                Some(PrimitiveMethod::Stream(StreamOp::Write {
                    stderr: owner == "Stderr",
                }))
            }
            "flush" if matches!(owner, "Stdout" | "Stderr") => {
                Some(PrimitiveMethod::Stream(StreamOp::Flush {
                    stderr: owner == "Stderr",
                }))
            }
            method @ ("minValue" | "maxValue" | "epsilon")
                if matches!(owner, "float" | "float32" | "double" | "float64") =>
            {
                use nova_types::FloatValue;
                let value = if matches!(owner, "float" | "float32") {
                    FloatValue::from_f32(match method {
                        "minValue" => f32::MIN,
                        "maxValue" => f32::MAX,
                        _ => f32::EPSILON,
                    })
                } else {
                    FloatValue::from_f64(match method {
                        "minValue" => f64::MIN,
                        "maxValue" => f64::MAX,
                        _ => f64::EPSILON,
                    })
                };
                Some(PrimitiveMethod::FloatLimit(value))
            }
            "parse" if matches!(owner, "float" | "float32") => {
                Some(PrimitiveMethod::ParseFloat(nova_types::FloatKind::F32))
            }
            "parse" if matches!(owner, "double" | "float64") => {
                Some(PrimitiveMethod::ParseFloat(nova_types::FloatKind::F64))
            }
            method @ ("parseRadix" | "parse" | "minValue" | "maxValue") => {
                let kind = match owner {
                    "int8" => IntKind::I8,
                    "int16" => IntKind::I16,
                    "int" | "int32" => IntKind::I32,
                    "int64" => IntKind::I64,
                    "byte" | "uint8" => IntKind::U8,
                    "uint16" => IntKind::U16,
                    "uint" | "uint32" => IntKind::U32,
                    "uint64" => IntKind::U64,
                    _ => return None,
                };
                if method == "parseRadix" {
                    return Some(PrimitiveMethod::ParseRadix(kind));
                }
                if method == "parse" {
                    return Some(PrimitiveMethod::ParseInteger(kind));
                }
                let value = if method == "minValue" {
                    kind.min()
                } else {
                    kind.max()
                };
                nova_types::IntegerValue::new(kind, value).map(PrimitiveMethod::IntegerLimit)
            }
            _ => None,
        }
    }

    pub(super) fn static_argument_type(&mut self, method: PrimitiveMethod) -> Type {
        match method {
            PrimitiveMethod::FloatLimit(_)
            | PrimitiveMethod::IntegerLimit(_)
            | PrimitiveMethod::BuilderNew
            | PrimitiveMethod::MapNew
            | PrimitiveMethod::ArrayNew => Type::Unit,
            PrimitiveMethod::Convert(_)
            | PrimitiveMethod::AtomicNew
            | PrimitiveMethod::ThreadSpawn
            | PrimitiveMethod::MutexNew => Type::Error,
            PrimitiveMethod::ThreadJoin => self.prelude_enum(nova_types::THREAD_HANDLE),
            PrimitiveMethod::IsValidUtf8 | PrimitiveMethod::FromUtf8 => self.byte_array_type(),
            PrimitiveMethod::ParseRadix(_)
            | PrimitiveMethod::ParseFloat(_)
            | PrimitiveMethod::ParseInteger(_)
            | PrimitiveMethod::EnvironmentGet => Type::String,
            PrimitiveMethod::DurationFrom(_) => Type::UInt64,
            PrimitiveMethod::Clock(ClockOp::Elapsed) => self.prelude_enum(nova_types::INSTANT),
            PrimitiveMethod::LocalOffset => Type::Int64,
            PrimitiveMethod::Clock(_) => Type::Unit,
            PrimitiveMethod::RandomFillSecure => Type::Span(self.result.types.intern(Type::UInt8)),
            PrimitiveMethod::RandomSeeded => Type::UInt64,
            PrimitiveMethod::RandomNext => self.prelude_enum(nova_types::RANDOM_STATE),
            PrimitiveMethod::FilePath(nova_types::FilePathOp::WriteBytes) => self.byte_array_type(),
            PrimitiveMethod::FilePath(_) => Type::String,
            PrimitiveMethod::FileOpen => {
                self.prelude_enum(nova_types::FILE_MODE);
                Type::String
            }
            PrimitiveMethod::FileClose => Type::File,
            PrimitiveMethod::Stream(StreamOp::Read) => {
                Type::Span(self.result.types.intern(Type::UInt8))
            }
            PrimitiveMethod::Stream(StreamOp::Write { .. }) => {
                Type::ReadOnlySpan(self.result.types.intern(Type::UInt8))
            }
            PrimitiveMethod::Stream(_) => Type::Unit,
            _ => unreachable!("primitive instance method"),
        }
    }

    pub(super) fn primitive_projection(
        &mut self,
        id: HirId,
        name: SymbolId,
        span: Span,
        direct: bool,
        ty: Type,
    ) {
        let method = self.module.symbol(name).and_then(|name| {
            if ty == Type::StringBuilder {
                use nova_types::BuilderWrite as Op;
                return Some(match name {
                    "clone" => PrimitiveMethod::BuilderClone,
                    "length" => PrimitiveMethod::BuilderLength,
                    "capacity" => PrimitiveMethod::BuilderCapacity,
                    "toString" => PrimitiveMethod::BuilderText,
                    "insert" => PrimitiveMethod::BuilderInsert,
                    "remove" => PrimitiveMethod::BuilderRemove,
                    "clear" => PrimitiveMethod::BuilderClear,
                    "append" => PrimitiveMethod::BuilderWrite(Op::Append),
                    "appendLine" => PrimitiveMethod::BuilderWrite(Op::AppendLine),
                    "appendChar" => PrimitiveMethod::BuilderWrite(Op::AppendChar),
                    "reserve" => PrimitiveMethod::BuilderWrite(Op::Reserve),
                    _ => return None,
                });
            }
            if ty.display_time() && name == "toString" {
                return Some(PrimitiveMethod::ToString);
            }
            if ty == Type::Enum(nova_types::DURATION) {
                return match name {
                    "asNanos" => Some(PrimitiveMethod::DurationAs(nova_types::DurationUnit::Nanos)),
                    "asMicros" => Some(PrimitiveMethod::DurationAs(
                        nova_types::DurationUnit::Micros,
                    )),
                    "asMillis" => Some(PrimitiveMethod::DurationAs(
                        nova_types::DurationUnit::Millis,
                    )),
                    "asSeconds" => Some(PrimitiveMethod::DurationAs(
                        nova_types::DurationUnit::Seconds,
                    )),
                    _ => None,
                };
            }
            if ty == Type::Enum(nova_types::INSTANT) {
                return match name {
                    "elapsed" => Some(PrimitiveMethod::InstantElapsed),
                    "durationSince" => Some(PrimitiveMethod::DurationSince),
                    _ => None,
                };
            }
            if ty == Type::File {
                return match name {
                    "read" => Some(PrimitiveMethod::FileRead(
                        self.result.types.intern(Type::UInt8),
                    )),
                    "write" => Some(PrimitiveMethod::FileWrite(
                        self.result.types.intern(Type::UInt8),
                    )),
                    "seek" => Some(PrimitiveMethod::FileCursor(nova_types::FileCursorOp::Seek)),
                    "position" => Some(PrimitiveMethod::FileCursor(
                        nova_types::FileCursorOp::Position,
                    )),
                    "size" => Some(PrimitiveMethod::FileCursor(nova_types::FileCursorOp::Size)),
                    "flush" => Some(PrimitiveMethod::FileFlush),
                    _ => None,
                };
            }
            if let Type::Enum(enumeration) = ty {
                if self.result.lock_payloads.contains_key(&enumeration) {
                    return match (LockKind::of(enumeration)?, name) {
                        (LockKind::Mutex, "lock") => Some(PrimitiveMethod::MutexLock),
                        (LockKind::Mutex, "clone") => Some(PrimitiveMethod::CloneHandle),
                        (LockKind::Guard, "asReadOnlySpan") => {
                            Some(PrimitiveMethod::GuardView { mutable: false })
                        }
                        (LockKind::Guard, "asSpan") => {
                            Some(PrimitiveMethod::GuardView { mutable: true })
                        }
                        _ => None,
                    };
                }
                if let Some(kind) = nova_types::atomic_kind(enumeration) {
                    let operation = match name {
                        "load" => AtomicOp::Load,
                        "store" => AtomicOp::Store,
                        "compareExchange" => AtomicOp::CompareExchange,
                        "clone" => return Some(PrimitiveMethod::CloneHandle),
                        _ => return None,
                    };
                    self.prelude_enum(nova_types::MEMORY_ORDER);
                    return Some(PrimitiveMethod::Atomic(operation, kind));
                }
                let sum = self.result.sums.get(&enumeration)?;
                match (sum.family, name) {
                    (SumFamily::Option, "filter") => {
                        let parameter = self.result.types.intern(sum.arguments[0]);
                        let result = self.result.types.intern(Type::Bool);
                        let callback = self.intern_function_pointer(
                            id,
                            crate::FunctionPointerSignature {
                                parameters: vec![(nova_hir::PassingMode::Read, parameter)],
                                result,
                            },
                        );
                        return Some(PrimitiveMethod::SumFilter(callback));
                    }
                    (SumFamily::Option, "okOr") => return Some(PrimitiveMethod::SumOkOr),
                    (SumFamily::Result, "ok" | "err") => {
                        return Some(PrimitiveMethod::SumToOption {
                            index: usize::from(name == "err"),
                        })
                    }
                    _ => {}
                }
                if matches!(name, "map" | "andThen" | "orElse")
                    || (name == "mapErr" && sum.family == SumFamily::Result)
                {
                    return Some(PrimitiveMethod::SumMap {
                        index: usize::from(matches!(name, "mapErr" | "orElse")),
                        flatten: matches!(name, "andThen" | "orElse"),
                    });
                }
                if matches!(name, "unwrap" | "expect")
                    || (name == "unwrapErr" && sum.family == SumFamily::Result)
                {
                    let index = usize::from(name == "unwrapErr");
                    return Some(PrimitiveMethod::SumExtract {
                        payload: sum.arguments[index],
                        index,
                        expect: name == "expect",
                    });
                }
                if matches!(name, "unwrapOr" | "unwrapOrElse") {
                    let payload = sum.arguments[0];
                    let lazy = name == "unwrapOrElse";
                    let argument = if lazy {
                        let result = self.result.types.intern(payload);
                        self.intern_function_pointer(
                            id,
                            crate::FunctionPointerSignature {
                                parameters: vec![],
                                result,
                            },
                        )
                    } else {
                        payload
                    };
                    return Some(PrimitiveMethod::SumDefault {
                        payload,
                        argument,
                        lazy,
                    });
                }
                let index = match (sum.family, name) {
                    (SumFamily::Option, "isSome") | (SumFamily::Result, "isSuccess" | "isOk") => 0,
                    (SumFamily::Option, "isNone") | (SumFamily::Result, "isError" | "isErr") => 1,
                    _ => return None,
                };
                return Some(PrimitiveMethod::SumIsVariant(VariantId {
                    enumeration,
                    index,
                }));
            }
            if ty == Type::String && name == "format" {
                return Some(PrimitiveMethod::StringFormat(
                    self.result.types.intern(Type::String),
                ));
            }
            if ty == Type::String && name == "join" {
                return Some(PrimitiveMethod::StringJoin(
                    self.result.types.intern(Type::String),
                ));
            }
            PrimitiveMethod::lookup(ty, name)
        });
        let Some(method) = method else {
            if ty == Type::String {
                self.report(2001, span, "unknown string method", None);
            } else {
                self.report(
                    2101,
                    if direct {
                        self.module.nodes()[id.0].span
                    } else {
                        span
                    },
                    "unknown builtin method",
                    None,
                );
            }
            self.set(id, Type::Error);
            return;
        };
        if !direct {
            self.report(1102, span, "primitive methods require a direct call", None);
            self.set(id, Type::Error);
            return;
        }
        self.result.primitive_methods.insert(id, method);
        self.set(id, Type::Function);
    }

    // An annotated destination can disambiguate an overloaded callback.
    // Otherwise the callback itself determines the transformed payload.
    pub(super) fn sum_map_callback_type(
        &mut self,
        site: HirId,
        receiver: HirId,
        index: usize,
        flatten: bool,
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let Type::Enum(src) = self.ty(self.result.type_table[receiver.0]) else {
            return None;
        };
        let Type::Enum(dst) = self.ty(expected?) else {
            return None;
        };
        let input = self.result.sums.get(&src)?;
        let output = self.result.sums.get(&dst)?;
        if input.family != output.family {
            return None;
        }
        let parameters = input
            .arguments
            .get(index)
            .map(|&ty| (nova_hir::PassingMode::Read, self.result.types.intern(ty)))
            .into_iter()
            .collect();
        let result = if flatten {
            expected?
        } else {
            self.result.types.intern(output.arguments[index])
        };
        let callback = self
            .intern_function_pointer(site, crate::FunctionPointerSignature { parameters, result });
        Some(self.result.types.intern(callback))
    }
    pub(super) fn finish_primitive_call(&mut self, id: HirId, context: Context) {
        let node = &self.module.nodes()[id.0];
        let head = node.children[0];
        let method = self.result.primitive_methods[&head];
        let ty = if method.is_static() {
            self.static_argument_type(method)
        } else {
            let receiver = self.module.nodes()[head.0].children[0];
            self.ty(self.result.type_table[receiver.0])
        };
        // These methods take one argument even without a contextual type.
        let arity = if matches!(
            method,
            PrimitiveMethod::SumMap { .. } | PrimitiveMethod::SumOkOr
        ) {
            1
        } else {
            method.arguments(ty).into_iter().flatten().count()
        };
        let default_fill =
            matches!(method, PrimitiveMethod::Pad { .. }) && node.children.len() == 2;
        let empty_line = matches!(
            method,
            PrimitiveMethod::BuilderWrite(nova_types::BuilderWrite::AppendLine)
        ) && node.children.len() == 1;
        if !default_fill && !empty_line && node.children.len() != 1 + arity {
            self.report(
                2201,
                node.span,
                "incorrect argument count for primitive method",
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        if method == PrimitiveMethod::ThreadSpawn && self.module.worker_entry(id).is_none() {
            let argument = self.module.ungroup(node.children[1]);
            if matches!(self.module.nodes()[argument.0].kind, HirKind::Take { .. }) {
                self.report(4202, node.span, "Thread::spawn requires a zero-argument closure with only owned Sendable captures", None);
            } else {
                self.report(
                    2201,
                    self.module.nodes()[argument.0].span,
                    "Thread::spawn requires explicit take",
                    None,
                );
            }
            self.set(id, Type::Error);
            return;
        }
        for &arg in &node.children[1..] {
            let argument = &self.module.nodes()[arg.0];
            if matches!(argument.kind, HirKind::NamedArgument { .. }) {
                self.report(
                    1102,
                    argument.span,
                    "primitive methods require positional arguments",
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
        let take_message = match method {
            PrimitiveMethod::FromUtf8 => Some("string::fromUtf8 requires explicit take"),
            PrimitiveMethod::FileClose => Some("File::close requires explicit take"),
            PrimitiveMethod::ThreadSpawn => Some("Thread::spawn requires explicit take"),
            PrimitiveMethod::ThreadJoin => Some("Thread::join requires explicit take"),
            _ => None,
        };
        if let Some(message) = take_message.filter(|_| {
            !matches!(
                self.module.nodes()[self.module.ungroup(node.children[1]).0].kind,
                HirKind::Take { .. }
            )
        }) {
            self.report(
                2201,
                self.module.nodes()[node.children[1].0].span,
                message,
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        let result = match method {
            PrimitiveMethod::SumFilter(_)
            | PrimitiveMethod::SumOkOr
            | PrimitiveMethod::SumToOption { .. } => {
                let Type::Enum(input) = ty else {
                    self.set(id, Type::Error);
                    return;
                };
                let sum = &self.result.sums[&input];
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                if sum
                    .arguments
                    .iter()
                    .any(|&t| !nova_types::is_copy_value(t, &self.result.structs))
                    && !matches!(self.module.nodes()[receiver.0].kind, HirKind::Take { .. })
                {
                    self.report(
                        2101,
                        node.span,
                        "converting an owned sum requires (take receiver)",
                        None,
                    );
                    Type::Error
                } else if let PrimitiveMethod::SumToOption { index } = method {
                    self.intern_sum(
                        id,
                        SumKey {
                            family: SumFamily::Option,
                            arguments: vec![sum.arguments[index]],
                        },
                        true,
                    )
                } else if method == PrimitiveMethod::SumOkOr {
                    let arg = self.module.ungroup(node.children[1]);
                    let error = self.ty(self.result.type_table[arg.0]);
                    if self.result.requires_move(error)
                        && !matches!(
                            self.module.nodes()[arg.0].kind,
                            HirKind::Take { .. } | HirKind::Call
                        )
                    {
                        self.report(
                            2101,
                            self.module.nodes()[arg.0].span,
                            "okOr requires explicit take for an owned error",
                            None,
                        );
                        Type::Error
                    } else {
                        self.intern_sum(
                            id,
                            SumKey {
                                family: SumFamily::Result,
                                arguments: vec![sum.arguments[0], error],
                            },
                            true,
                        )
                    }
                } else {
                    ty
                }
            }
            PrimitiveMethod::SumMap { index, flatten } => {
                let Type::Enum(input) = ty else {
                    self.set(id, Type::Error);
                    return;
                };
                let mut sum = self.result.sums[&input].clone();
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                let arg = node.children[1];
                let Type::FunctionPointer(sig) = self.ty(self.result.type_table[arg.0]) else {
                    self.report(
                        2101,
                        self.module.nodes()[arg.0].span,
                        "expected a transformation function",
                        None,
                    );
                    self.set(id, Type::Error);
                    return;
                };
                let signature = &self.result.function_pointer_signatures[sig.0];
                let result = self.ty(signature.result);
                let compatible = match sum.arguments.get(index) {
                    Some(&ty) => {
                        matches!(signature.parameters.as_slice(),[(nova_hir::PassingMode::Read,param)] if self.ty(*param)==ty)
                    }
                    None => signature.parameters.is_empty(),
                };
                if !compatible {
                    self.report(
                        2101,
                        self.module.nodes()[arg.0].span,
                        if index == 1 && sum.family == SumFamily::Option {
                            "Option.orElse requires a zero-argument callback"
                        } else if flatten {
                            "chain callback must read one matching payload"
                        } else {
                            "map callback must read one matching payload"
                        },
                        None,
                    );
                    Type::Error
                } else if sum
                    .arguments
                    .iter()
                    .any(|&t| !nova_types::is_copy_value(t, &self.result.structs))
                    && !matches!(self.module.nodes()[receiver.0].kind, HirKind::Take { .. })
                {
                    self.report(
                        2101,
                        node.span,
                        "mapping an owned sum requires (take receiver)",
                        None,
                    );
                    Type::Error
                } else if flatten {
                    let compatible = match result {
                        Type::Enum(e) => self.result.sums.get(&e).is_some_and(|out| {
                            out.family == sum.family
                                && sum
                                    .arguments
                                    .iter()
                                    .enumerate()
                                    .all(|(i, t)| i == index || out.arguments.get(i) == Some(t))
                        }),
                        _ => false,
                    };
                    if compatible {
                        result
                    } else {
                        self.report(
2101,
self.module.nodes()[arg.0].span,
"chain callback must return the same sum family and preserve the unselected payload type",
None,
);
                        Type::Error
                    }
                } else {
                    sum.arguments[index] = result;
                    self.intern_sum(id, sum, true)
                }
            }
            PrimitiveMethod::SumExtract { payload, .. } => {
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                if !nova_types::is_copy_value(payload, &self.result.structs)
                    && (!self.needs_drop(payload)
                        || !matches!(self.module.nodes()[receiver.0].kind, HirKind::Take { .. }))
                {
                    self.report(
                        2101,
                        node.span,
                        "extracting a non-Copy payload requires (take receiver)",
                        None,
                    );
                    Type::Error
                } else {
                    payload
                }
            }
            PrimitiveMethod::SumDefault { payload, lazy, .. } => {
                let taken = |site| {
                    matches!(
                        self.module.nodes()[self.module.ungroup(site).0].kind,
                        HirKind::Take { .. }
                    )
                };
                let receiver = self.module.nodes()[head.0].children[0];
                if !nova_types::is_copy_value(payload, &self.result.structs)
                    && (!self.needs_drop(payload)
                        || !taken(receiver)
                        || (!lazy && !taken(node.children[1])))
                {
                    self.report(
                        2101,
                        node.span,
                        "non-Copy defaults require (take receiver) and an explicit take for an eager fallback",
                        None,
                    );
                    Type::Error
                } else {
                    payload
                }
            }
            PrimitiveMethod::MapNew => match context.expected.map(|t| self.ty(t)) {
                Some(ty @ (Type::Map(..) | Type::Error)) => ty,
                _ => {
                    self.report(
                        2103,
                        node.span,
                        "Map::new requires an expected Map<K, V> type",
                        context.expected_span,
                    );
                    Type::Error
                }
            },
            PrimitiveMethod::StringClone => Type::String,
            PrimitiveMethod::StringCapacity => Type::UInt64,
            PrimitiveMethod::StringEdit(_) => {
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                    self.report(
                        3004,
                        node.span,
                        "string mutation requires a mutable variable",
                        None,
                    );
                    Type::Error
                } else if self.assignment_target(receiver) {
                    for &arg in &node.children[1..] {
                        self.check_update_loan(receiver, arg, true);
                    }
                    Type::Bool
                } else {
                    Type::Error
                }
            }
            PrimitiveMethod::ToBuilder
            | PrimitiveMethod::BuilderClone
            | PrimitiveMethod::BuilderNew => Type::StringBuilder,
            PrimitiveMethod::BuilderLength | PrimitiveMethod::BuilderCapacity => Type::UInt64,
            PrimitiveMethod::BuilderText => Type::String,
            PrimitiveMethod::BuilderInsert
            | PrimitiveMethod::BuilderRemove
            | PrimitiveMethod::BuilderClear
            | PrimitiveMethod::BuilderWrite(_) => {
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                    self.report(
                        3004,
                        node.span,
                        "StringBuilder mutation requires a mutable variable",
                        None,
                    );
                    Type::Error
                } else if self.assignment_target(receiver) {
                    if matches!(
                        method,
                        PrimitiveMethod::BuilderInsert | PrimitiveMethod::BuilderRemove
                    ) {
                        Type::Bool
                    } else {
                        Type::Unit
                    }
                } else {
                    Type::Error
                }
            }
            PrimitiveMethod::ArrayNew => {
                self.empty_array_type(node.span, context.expected, context.expected_span)
            }
            PrimitiveMethod::Convert(dest) => {
                let arg = node.children[1];
                let source = self.ty(self.result.type_table[arg.0]);
                if !source.numeric() {
                    if source != Type::Error {
                        self.report(
                            2101,
                            self.module.nodes()[arg.0].span,
                            "Convert requires a numeric value",
                            None,
                        );
                    }
                    Type::Error
                } else {
                    self.intern_sum(
                        id,
                        SumKey {
                            family: SumFamily::Option,
                            arguments: vec![dest],
                        },
                        true,
                    )
                }
            }
            PrimitiveMethod::AtomicNew => {
                let value = node.children[1];
                let expected = self.atomic_initializer_expected(context);
                if expected == Type::Error {
                    self.atomic_of(id, self.ty(self.result.type_table[value.0]))
                } else {
                    let required = self.result.types.intern(expected);
                    if self.mismatch(value, required, context.expected_span) {
                        Type::Error
                    } else {
                        self.atomic_of(id, expected)
                    }
                }
            }
            PrimitiveMethod::ThreadSpawn | PrimitiveMethod::ThreadJoin => {
                let result = if method == PrimitiveMethod::ThreadSpawn {
                    let entry = self.module.worker_entry(id).expect("checked worker entry");
                    let definition =
                        self.resolved.declaration_ids[entry.0].expect("worker declaration");
                    let signature = self.result.signatures[definition.0]
                        .as_ref()
                        .expect("worker signature");
                    if self.ty(signature.return_type) != Type::Unit {
                        self.report(
                            2101,
                            node.span,
                            "a thread closure must return Unit",
                            signature.return_span,
                        );
                        self.set(id, Type::Error);
                        return;
                    }
                    self.prelude_enum(nova_types::THREAD_HANDLE)
                } else {
                    let handle = self.result.types.intern(ty);
                    if self.mismatch(node.children[1], handle, None) {
                        self.set(id, Type::Error);
                        return;
                    }
                    Type::Unit
                };
                let error = self.prelude_enum(nova_types::THREAD_ERROR);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![result, error],
                    },
                    true,
                )
            }
            PrimitiveMethod::Atomic(operation, kind) => {
                let expected = method.arguments(ty).into_iter().flatten();
                let mut valid = true;
                for (&argument, ty) in node.children[1..].iter().zip(expected) {
                    let required = self.result.types.intern(ty);
                    valid &= !self.mismatch(argument, required, None);
                }
                if !valid {
                    Type::Error
                } else {
                    let value = match operation {
                        AtomicOp::Load => kind.ty(),
                        AtomicOp::Store => Type::Unit,
                        AtomicOp::CompareExchange => {
                            self.intern_tuple(id, vec![Type::Bool, kind.ty()], true)
                        }
                    };
                    let error = self.prelude_enum(nova_types::ATOMIC_ORDER_ERROR);
                    self.intern_sum(
                        id,
                        SumKey {
                            family: SumFamily::Result,
                            arguments: vec![value, error],
                        },
                        true,
                    )
                }
            }
            PrimitiveMethod::StringCount
            | PrimitiveMethod::ByteLength
            | PrimitiveMethod::ScalarLength
            | PrimitiveMethod::GraphemeLength => Type::UInt64,
            PrimitiveMethod::SplitOnce => {
                let pair = self.intern_tuple(id, vec![Type::String, Type::String], true);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Option,
                        arguments: vec![pair],
                    },
                    true,
                )
            }
            PrimitiveMethod::Split | PrimitiveMethod::Lines => {
                Type::Array(self.result.types.intern(Type::String))
            }
            PrimitiveMethod::IsValidUtf8 => Type::Bool,
            PrimitiveMethod::ToUtf8 => self.byte_array_type(),
            PrimitiveMethod::Chars => Type::Array(self.result.types.intern(Type::Char)),
            PrimitiveMethod::Bytes => {
                use nova_resolve::{DefinitionKind, Resolution};
                let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
                let local = matches!(self.resolved.references[receiver.0], Some(Resolution::Definition(def))
                    if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::Local(_) | DefinitionKind::Parameter(_))
                    && !self.resolved.definitions[def.0].constant);
                if local {
                    Type::ReadOnlySpan(self.result.types.intern(Type::UInt8))
                } else {
                    self.report(
                        4202,
                        node.span,
                        "string byte views require a local string owner",
                        None,
                    );
                    Type::Error
                }
            }
            PrimitiveMethod::Search(_)
            | PrimitiveMethod::IsBlank
            | PrimitiveMethod::IsEmpty
            | PrimitiveMethod::IsAscii
            | PrimitiveMethod::IsNan
            | PrimitiveMethod::IsFinite
            | PrimitiveMethod::IsInfinite
            | PrimitiveMethod::SumIsVariant(_) => Type::Bool,
            PrimitiveMethod::StringIndex { .. }
            | PrimitiveMethod::ScalarAt
            | PrimitiveMethod::ToRadix
            | PrimitiveMethod::Checked(_) => self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Option,
                    arguments: vec![match method {
                        PrimitiveMethod::ToRadix => Type::String,
                        PrimitiveMethod::ScalarAt => Type::Char,
                        PrimitiveMethod::StringIndex { .. } => Type::UInt64,
                        _ => ty,
                    }],
                },
                true,
            ),
            PrimitiveMethod::StringFormat(_) => self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Result,
                    arguments: vec![Type::String, Type::UInt64],
                },
                true,
            ),
            PrimitiveMethod::Replace { .. }
            | PrimitiveMethod::StringJoin(_)
            | PrimitiveMethod::Pad { .. }
            | PrimitiveMethod::Repeat
            | PrimitiveMethod::Transform(_)
            | PrimitiveMethod::Concat
            | PrimitiveMethod::ToString => Type::String,
            PrimitiveMethod::SliceScalars { .. }
            | PrimitiveMethod::SliceBytes
            | PrimitiveMethod::FromUtf8 => {
                let error = self.prelude_enum(if method != PrimitiveMethod::FromUtf8 {
                    nova_types::BOUNDARY_ERROR
                } else {
                    nova_types::UTF8_ERROR
                });
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![Type::String, error],
                    },
                    true,
                )
            }
            PrimitiveMethod::IntegerAbs => ty.integer().expect("integer receiver").unsigned().ty(),
            PrimitiveMethod::BitCount(_) => Type::UInt64,
            PrimitiveMethod::SwapBytes
            | PrimitiveMethod::Rotate { .. }
            | PrimitiveMethod::Saturating(_)
            | PrimitiveMethod::Wrapping(_)
            | PrimitiveMethod::FloatMath(_)
            | PrimitiveMethod::FloatRound(_)
            | PrimitiveMethod::Extremum { .. }
            | PrimitiveMethod::Clamp
            | PrimitiveMethod::Sign
            | PrimitiveMethod::Abs
            | PrimitiveMethod::CloneHandle => ty,
            PrimitiveMethod::MutexNew => self.finish_mutex_new(id, context),
            PrimitiveMethod::MutexLock => self.finish_mutex_lock(id, ty),
            PrimitiveMethod::GuardView { mutable } => self.finish_guard_view(id, ty, mutable),
            PrimitiveMethod::DurationFrom(_)
            | PrimitiveMethod::InstantElapsed
            | PrimitiveMethod::DurationSince => self.prelude_enum(nova_types::DURATION),
            PrimitiveMethod::DurationAs(_) => Type::UInt64,
            PrimitiveMethod::LocalOffset => self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Option,
                    arguments: vec![Type::Int64],
                },
                true,
            ),
            PrimitiveMethod::Clock(op) => self.prelude_enum(op.result()),
            PrimitiveMethod::RandomSeeded => self.prelude_enum(nova_types::RANDOM_STATE),
            PrimitiveMethod::RandomNext => {
                let state = self.prelude_enum(nova_types::RANDOM_STATE);
                self.intern_tuple(id, vec![Type::UInt64, state], true)
            }
            PrimitiveMethod::RandomFillSecure => {
                let error = self.prelude_enum(nova_types::RANDOM_ERROR);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![Type::Unit, error],
                    },
                    true,
                )
            }
            PrimitiveMethod::FilePath(_)
            | PrimitiveMethod::FileOpen
            | PrimitiveMethod::FileClose
            | PrimitiveMethod::FileRead(_)
            | PrimitiveMethod::FileWrite(_)
            | PrimitiveMethod::FileCursor(_)
            | PrimitiveMethod::FileFlush
            | PrimitiveMethod::Stream(_) => {
                let success = match method {
                    PrimitiveMethod::FilePath(op) => {
                        use nova_types::FilePathOp::*;
                        match op {
                            Create => Type::File,
                            Exists | DirExists | PathIsAbsolute | PathIsRelative => Type::Bool,
                            ReadText | DirCurrent | DirTemp | PathJoin | PathCombine
                            | PathNormalize | PathParent | PathFileName | PathFileStem
                            | PathExtension | PathChangeExtension | PathAbsolute | PathRelative
                            | PathCanonicalize => Type::String,
                            ReadBytes => self.byte_array_type(),
                            ReadLines | DirList | DirListFiles | DirListDirectories => {
                                Type::Array(self.result.types.intern(Type::String))
                            }
                            _ => Type::Unit,
                        }
                    }
                    PrimitiveMethod::FileOpen => Type::File,
                    PrimitiveMethod::FileCursor(_)
                    | PrimitiveMethod::FileRead(_)
                    | PrimitiveMethod::FileWrite(_) => Type::UInt64,
                    PrimitiveMethod::Stream(op) if op.text_mode().is_some() => self.intern_sum(
                        id,
                        SumKey {
                            family: SumFamily::Option,
                            arguments: vec![op.value_type()],
                        },
                        true,
                    ),
                    PrimitiveMethod::Stream(operation) => operation.value_type(),
                    _ => Type::Unit,
                };
                let error = self.prelude_enum(nova_types::IO_ERROR);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![success, error],
                    },
                    true,
                )
            }
            PrimitiveMethod::FloatLimit(value) => value.kind().ty(),
            PrimitiveMethod::IntegerLimit(value) => value.kind().ty(),
            PrimitiveMethod::ParseFloat(_)
            | PrimitiveMethod::ParseRadix(_)
            | PrimitiveMethod::ParseInteger(_) => {
                let parsed = match method {
                    PrimitiveMethod::ParseFloat(kind) => kind.ty(),
                    PrimitiveMethod::ParseRadix(kind) | PrimitiveMethod::ParseInteger(kind) => {
                        kind.ty()
                    }
                    _ => unreachable!(),
                };
                let error = self.prelude_enum(nova_types::PARSE_ERROR);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![parsed, error],
                    },
                    true,
                )
            }
            PrimitiveMethod::EnvironmentGet => {
                let value = self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Option,
                        arguments: vec![Type::String],
                    },
                    true,
                );
                let error = self.prelude_enum(nova_types::ENV_ERROR);
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Result,
                        arguments: vec![value, error],
                    },
                    true,
                )
            }
        };
        self.set(id, result);
    }
}
