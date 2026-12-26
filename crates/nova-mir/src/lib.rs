//! Stage A non-SSA MIR. Arithmetic and formatting remain abstract Nova operations.
//! This IR is not permission to select a runtime overflow, print, or ABI policy.
pub use nova_typecheck::MatchPattern;
mod captures;
mod effects;
mod lower;
mod validate;

pub use effects::PurityError;
pub use lower::{lower, lower_analysis, LoweringError, VerifiedModule};
use nova_hir::{HirId, SourceOrigin};
use nova_resolve::DefId;
use nova_source::Span;
use nova_syntax::Symbol;
use nova_types::{
    ConstValue, FieldId, FloatValue, FunctionTypeId, IntKind, IntegerValue, StructId,
    StructRegistry, Type,
};
use std::fmt::Write;
pub use validate::{validate, validate_with_stats, LoanStats, ValidationError, Violation};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BlockId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct LocalId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CalleeId(pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceInfo {
    pub hir: HirId,
    pub span: Span,
    pub origin: SourceOrigin,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Builtin {
    Assert,
    Output,
    Print,
    Args,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Callee {
    pub definition: DefId,
    pub name: String,
    pub parameters: Vec<Type>,
    pub take_parameters: Vec<usize>,
    pub change_parameters: Vec<usize>,
    pub return_type: Type,
    pub builtin: Option<Builtin>,
}
impl Callee {
    pub fn span_return_origin(&self) -> Option<usize> {
        self.signature().span_return_origin()
    }

    pub fn signature(&self) -> CallSignature<'_> {
        CallSignature {
            parameters: &self.parameters,
            take_parameters: &self.take_parameters,
            change_parameters: &self.change_parameters,
            return_type: self.return_type,
            builtin: self.builtin,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PointerSignature {
    parameters: Vec<Type>,
    take_parameters: Vec<usize>,
    change_parameters: Vec<usize>,
    return_type: Type,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CallSignature<'a> {
    pub parameters: &'a [Type],
    pub take_parameters: &'a [usize],
    pub change_parameters: &'a [usize],
    pub return_type: Type,
    pub builtin: Option<Builtin>,
}

impl CallSignature<'_> {
    pub fn span_return_origin(&self) -> Option<usize> {
        self.return_type
            .span_return_origin(self.parameters.iter().copied())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Local {
    pub ty: Type,
    /// None denotes a compiler temporary, not a source declaration.
    pub definition: Option<DefId>,
    pub source: SourceInfo,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place(pub LocalId);
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Constant {
    Int32(i32),
    Integer(IntegerValue),
    Float(FloatValue),
    Bool(bool),
    Char(char),
    String(String),
    Unit,
    Struct(StructId, Vec<Constant>),
    Tuple(StructId, Vec<Constant>),
    Enum(nova_types::VariantId, Vec<Constant>),
}
impl Constant {
    pub fn from_const(value: &ConstValue) -> Self {
        enum Work<'a> {
            Value(&'a ConstValue),
            Aggregate(StructId, usize, bool),
            Enumeration(nova_types::VariantId, usize),
        }
        let mut work = vec![Work::Value(value)];
        let mut values = vec![];
        while let Some(task) = work.pop() {
            match task {
                Work::Enumeration(id, count) => {
                    let fields = values.split_off(values.len() - count);
                    values.push(Self::Enum(id, fields));
                }
                Work::Aggregate(id, count, tuple) => {
                    let fields = values.split_off(values.len() - count);
                    values.push(if tuple {
                        Self::Tuple(id, fields)
                    } else {
                        Self::Struct(id, fields)
                    });
                }
                Work::Value(value) => match value {
                    ConstValue::Int32(v) => values.push(Self::Int32(*v)),
                    ConstValue::Integer(v) => values.push(Self::from_integer(*v)),
                    ConstValue::Float(v) => values.push(Self::Float(*v)),
                    ConstValue::Bool(v) => values.push(Self::Bool(*v)),
                    ConstValue::Char(v) => values.push(Self::Char(*v)),
                    ConstValue::String(v) => values.push(Self::String(v.clone())),
                    ConstValue::Unit => values.push(Self::Unit),
                    ConstValue::Enum(id, fields) => {
                        work.push(Work::Enumeration(*id, fields.len()));
                        work.extend(fields.iter().rev().map(Work::Value));
                    }
                    ConstValue::Struct(id, fields) | ConstValue::Tuple(id, fields) => {
                        work.push(Work::Aggregate(
                            *id,
                            fields.len(),
                            matches!(value, ConstValue::Tuple(..)),
                        ));
                        work.extend(fields.iter().rev().map(Work::Value));
                    }
                },
            }
        }
        values.pop().expect("one converted constant")
    }
    pub fn from_integer(value: IntegerValue) -> Self {
        if value.kind() == IntKind::I32 {
            Self::Int32(value.value() as i32)
        } else {
            Self::Integer(value)
        }
    }
    pub fn ty(&self) -> Type {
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
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operand {
    Place(Place),
    Constant(Constant),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlaceProjection {
    Field(FieldId, SourceInfo),
    Index(Operand, SourceInfo),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PredicateMode {
    Filter,
    Any,
    All,
    Count,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchMode {
    RemoveFirst,
    First,
    Last,
    Binary,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WindowKind {
    Take,
    Skip,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SpanIndex {
    Find { predicate: Operand, reverse: bool },
    At(Operand),
    Last,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Rvalue {
    Enum(nova_types::VariantId, Vec<Operand>),
    EnumPayload(Operand, nova_types::VariantId, usize),
    /// Move a payload along proven active variants and clear its original slot.
    TakePayload(Place, Vec<(nova_types::VariantId, usize)>),
    Use(Operand),
    FunctionPointer(CalleeId, FunctionTypeId),
    Aggregate(StructId, Vec<Operand>),
    /// Construct an owning array, consuming Array operands in source order.
    MapNew(nova_types::TypeId, nova_types::TypeId),
    Array(nova_types::TypeId, Vec<Operand>),
    /// Read a Copy element, trapping for a negative or out-of-bounds index.
    CheckedIndex(Operand, Operand),
    /// Replace an element in the destination array, consuming an Array operand.
    ArrayUpdate(Place, Operand, Operand),
    ArrayUpdatePath(Place, Vec<(Operand, SourceInfo)>, Operand),
    /// Replace a projected leaf without releasing the surrounding aggregate.
    UpdatePlace(Place, Vec<PlaceProjection>, Operand),
    /// Materialize a mutable place address for an upcoming call.
    BorrowChange(Place, Vec<PlaceProjection>),
    BorrowArray(Place),
    BorrowString(Place, nova_types::TypeId),
    BorrowGuard(Place, nova_types::TypeId, bool),
    BorrowArrayMut(Place),
    WriteSpan(Place, Operand, Operand),
    SpanSlice(Operand, Operand, Operand),
    SpanWindow(Operand, Operand, WindowKind),
    SpanIter(Operand),
    SpanSplit(Operand, Operand, StructId),
    SpanAt(Operand, Operand, bool),
    SpanGet(Operand, SpanIndex, nova_types::EnumId),
    /// Collection, callback and borrowed adapter parameters preceding key/value.
    ForEach(Operand, Operand, Vec<LocalId>),
    ArrayRetain(Place, Operand),
    CollectionPredicate(Operand, Operand, PredicateMode),
    CollectionMap(Operand, Operand, nova_types::TypeId),
    /// With no right input, pair each item with its zero-based index.
    CollectionPairs(Operand, Option<Operand>, nova_types::TypeId),
    /// Seeded folds return the accumulator, unseeded reductions return Option<T>.
    CollectionFold {
        source: Operand,
        seed: Option<Operand>,
        callback: Operand,
        option: Option<nova_types::EnumId>,
    },
    MapLength(Operand),
    MapUpdate(Place, Operand, Option<Operand>, nova_types::EnumId),
    CollectionIsEmpty(Operand),
    CollectionSearch(Operand, Operand, SearchMode, Option<nova_types::EnumId>),
    ArrayLength(Operand),
    ArrayCapacity(Operand),
    /// Append an evaluated element, consuming an Array operand.
    ArrayFill(Place, Operand),
    ArraySort(Place),
    ArrayReverse(Place),
    ArrayCopyTo(Operand, Place),
    /// None inserts at the end. The source remains borrowed.
    ArrayInsertRange(Operand, Place, Option<Operand>),
    ArrayClear(Place),
    ArrayShrink(Place),
    ArraySwap(Place, Operand, Operand),
    ArraySet(Place, Operand, Operand),
    ArrayInsert(Place, Operand, Operand),
    ArrayResize(Place, Operand, Operand),
    ArrayRemoveRange(Place, Operand, Operand),
    ArrayPush(Place, Operand),
    ArrayReserve(Place, Operand),
    BuilderNew,
    BuilderInsert(Place, Operand, Operand),
    BuilderRemove(Place, Operand, Operand),
    StringEdit(Place, nova_types::StringEdit, Vec<Operand>),
    StringCapacity(Operand),
    ToBuilder(Operand),
    BuilderClear(Place),
    BuilderWrite(Place, nova_types::BuilderWrite, Operand),
    BuilderLength(Operand),
    BuilderCapacity(Operand),
    BuilderText(Operand),
    /// Shorten an array and return its last element as an owning Option.
    /// Remove at an index. The flag selects replacement by the last slot.
    ArrayRemove(Place, Operand, bool, nova_types::EnumId),
    ArrayPop(Place, nova_types::EnumId),
    Take(Place),
    DropArray(Place),
    DropOption(Place),
    DropResult(Place),
    DropProduct(Place),
    DropEnum(Place),
    DropString(Place),
    DropHandle(Place),
    ForeignCall(HirId, Vec<Operand>),
    SharedNew(nova_types::TypeId, Operand),
    HandleClone(Operand),
    Downgrade(Operand),
    Upgrade(Operand, nova_types::EnumId),
    SharedGet(Operand),
    PointerIsNull(Operand),
    IntegerChecked(Symbol, Operand, Operand, nova_types::EnumId),
    BitCount(Operand, nova_types::BitCount),
    SwapBytes(Operand),
    Rotate {
        value: Operand,
        amount: Operand,
        left: bool,
    },
    IntegerSaturating(Symbol, Operand, Operand),
    IntegerWrapping(Symbol, Operand, Operand),
    FloatIsNan(Operand),
    FloatIsInfinite(Operand),
    IntegerAbs(Operand),
    Sign(Operand),
    Extremum {
        left: Operand,
        right: Operand,
        maximum: bool,
    },
    Clamp(Operand, Operand, Operand),
    FloatAbs(Operand),
    FloatIsFinite(Operand),
    FloatMath(Operand, Option<Operand>, nova_types::FloatMath),
    FloatRound(Operand, nova_types::FloatRounding),
    CharIsAscii(Operand),
    SumIsVariant(Operand, nova_types::VariantId),
    StringByteLength(Operand),
    StringScalarLength(Operand),
    StringGraphemeLength(Operand),
    StringIsEmpty(Operand),
    StringIsBlank(Operand),
    StringTransform(Operand, nova_types::StringTransform),
    StringSearch(Operand, Operand, nova_types::StringSearch),
    StringIndex(Operand, Operand, bool, nova_types::EnumId),
    StringSplitOnce(Operand, Operand, nova_types::EnumId),
    StringCount(Operand, Operand),
    StringReplace(Operand, Operand, Operand, bool),
    StringRepeat(Operand, Operand),
    StringPad(Operand, Operand, Operand, bool),
    StringJoin(Operand, Operand),
    StringFormat(Operand, Operand, nova_types::EnumId),
    StringChars(Operand, nova_types::TypeId),
    StringToUtf8(Operand, nova_types::TypeId),
    StringIsValidUtf8(Operand),
    StringSplit(Operand, Option<Operand>, nova_types::TypeId),
    StringScalarAt(Operand, Operand, nova_types::EnumId),
    StringSliceBytes(Operand, Operand, Operand, nova_types::EnumId),
    StringSliceScalars(Operand, Operand, Operand, nova_types::EnumId, bool),
    StringFromUtf8(Operand, nova_types::EnumId),
    IntegerFormat(Operand, Operand, nova_types::EnumId),
    ExactConvert(Operand, Type, nova_types::EnumId),
    FloatParse(Operand, nova_types::FloatKind, nova_types::EnumId),
    IntegerParse(
        Operand,
        Option<Operand>,
        nova_types::IntKind,
        nova_types::EnumId,
    ),
    EnvironmentGet(Operand, nova_types::EnumId),
    DurationFrom(nova_types::DurationUnit, Operand),
    DurationAs(nova_types::DurationUnit, Operand),
    DurationSince(Operand, Operand),
    LocalOffset(Operand, nova_types::EnumId),
    Clock(nova_types::ClockOp, Option<Operand>),
    RandomFillSecure(Operand, nova_types::EnumId),
    RandomSeeded(Operand),
    RandomNext(Operand, nova_types::StructId),
    AtomicNew(Operand, nova_types::EnumId),
    ThreadSpawn(CalleeId, Operand, nova_types::EnumId),
    ThreadJoin(Operand, nova_types::EnumId),
    MutexNew(Operand, nova_types::EnumId),
    MutexLock(Operand, nova_types::EnumId),
    Atomic(
        nova_types::AtomicOp,
        Operand,
        Vec<Operand>,
        nova_types::EnumId,
    ),
    FilePath(
        nova_types::FilePathOp,
        Operand,
        Option<Operand>,
        nova_types::EnumId,
    ),
    FileOpen(Operand, Operand, nova_types::EnumId),
    FileClose(Operand, nova_types::EnumId),
    FileRead(Operand, Operand, nova_types::EnumId),
    FileWrite(Operand, Operand, nova_types::EnumId),
    FileCursor(
        nova_types::FileCursorOp,
        Operand,
        Option<Operand>,
        nova_types::EnumId,
    ),
    FileFlush(Operand, nova_types::EnumId),
    Stream(nova_types::StreamOp, Option<Operand>, nova_types::EnumId),
    Project(Operand, FieldId),
    /// Whole-root reconstruction through a checked mutable field path.
    Update(Operand, Vec<FieldId>, Operand),
    /// P07 whole-range lossless sign/zero extension, never narrowing.
    Widen(Operand, Type),
    /// P09 whole-type lossless integer-to-float or float widening.
    NumericConvert(Operand, Type),
    /// P10 explicit checked conversion, distinct from lossless coercion.
    CheckedCast(Operand, Type),
    Unary(Symbol, Operand),
    /// Never contains && or ||; those are CFG branches.
    Binary(Symbol, Operand, Operand),
    /// Ordered, already evaluated components. Runtime formatting is deferred.
    Interpolate(Vec<Operand>),
    /// One width per part. Zero preserves the normal formatting path.
    FormattedInterpolate(Vec<Operand>, Vec<u8>),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StatementKind {
    Assign(Place, Rvalue),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Statement {
    pub kind: StatementKind,
    pub source: SourceInfo,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum CallTarget {
    Direct(CalleeId),
    Indirect {
        pointer: Place,
        signature: FunctionTypeId,
    },
}

impl std::fmt::Debug for CallTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Direct(id) => id.fmt(formatter),
            Self::Indirect { pointer, signature } => formatter
                .debug_struct("Indirect")
                .field("pointer", pointer)
                .field("signature", signature)
                .finish(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TerminatorKind {
    /// Intrinsic Result tag dispatch; payload reads occur only on their active edge.
    Try {
        snapshot: Place,
        success: BlockId,
        error: BlockId,
    },
    Match {
        scrutinee: Operand,
        arms: Vec<(nova_typecheck::MatchPattern, BlockId)>,
    },
    Goto(BlockId),
    Branch {
        condition: Operand,
        then_block: BlockId,
        else_block: BlockId,
    },
    Call {
        callee: CallTarget,
        arguments: Vec<Operand>,
        destination: Place,
        target: BlockId,
    },
    Return(Operand),
    SumPanic {
        expected: nova_types::VariantId,
        message: Option<Operand>,
    },
    /// Structural orphan join after two returning branches; never a panic operation.
    Unreachable,
}

impl TerminatorKind {
    fn successors(&self) -> Vec<BlockId> {
        match self {
            Self::Goto(target) | Self::Call { target, .. } => vec![*target],
            Self::Match { arms, .. } => arms.iter().map(|(_, block)| *block).collect(),
            Self::Try { success, error, .. } => vec![*success, *error],
            Self::Branch {
                then_block,
                else_block,
                ..
            } => vec![*then_block, *else_block],
            Self::SumPanic { .. } | Self::Return(_) | Self::Unreachable => vec![],
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terminator {
    pub kind: TerminatorKind,
    pub source: SourceInfo,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasicBlockData {
    pub statements: Vec<Statement>,
    pub terminator: Option<Terminator>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Body {
    pub callee: CalleeId,
    pub source: SourceInfo,
    pub parameters: Vec<LocalId>,
    pub locals: Vec<Local>,
    pub blocks: Vec<BasicBlockData>,
    pub entry: BlockId,
}
impl Body {
    pub fn change_references(&self) -> std::collections::BTreeSet<LocalId> {
        self.blocks
            .iter()
            .flat_map(|block| &block.statements)
            .filter_map(|statement| {
                let StatementKind::Assign(place, value) = &statement.kind;
                matches!(value, Rvalue::BorrowChange(..)).then_some(place.0)
            })
            .collect()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct TryCertificate {
    callee: CalleeId,
    source: SourceInfo,
    keyword: Span,
    source_result: nova_types::EnumId,
    destination_result: nova_types::EnumId,
    dispatch: BlockId,
    snapshot: Statement,
    success: BlockId,
    success_read: Statement,
    error: BlockId,
    error_body: BasicBlockData,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct TryControlCertificate {
    source: SourceInfo,
    entry: BlockId,
    terminators: Vec<Option<Terminator>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct NamedCallCertificate {
    mapping: nova_typecheck::NamedCall,
    source: SourceInfo,
    snapshots: Vec<(BlockId, usize, Statement)>,
    defaults: Vec<(nova_typecheck::ParameterDefault, BlockId, usize, Statement)>,
    block: BlockId,
    call: Terminator,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct NamedConstructorCertificate {
    mapping: nova_typecheck::NamedConstructor,
    source: SourceInfo,
    snapshots: Vec<(BlockId, usize, Statement)>,
    block: BlockId,
    at: usize,
    aggregate: Statement,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Module {
    assertions: std::collections::BTreeSet<usize>,
    assertion_sites: std::collections::BTreeMap<usize, String>,
    map_key_methods: std::collections::BTreeMap<StructId, (CalleeId, CalleeId)>,
    destructors: std::collections::BTreeMap<StructId, CalleeId>,
    initializer_slots: std::collections::BTreeMap<usize, (StructId, Vec<Place>)>,
    entry: SourceInfo,
    array_source: Option<SourceInfo>,
    unsupported_array_source: Option<SourceInfo>,
    map_types: std::collections::BTreeMap<(nova_types::TypeId, nova_types::TypeId), (Type, Type)>,
    array_elements: std::collections::BTreeMap<nova_types::TypeId, Type>,
    shared_payloads: std::collections::BTreeMap<nova_types::TypeId, Type>,
    lock_payloads: std::collections::BTreeMap<nova_types::EnumId, nova_types::TypeId>,
    pointer_pointees: std::collections::BTreeSet<nova_types::TypeId>,
    foreign_calls: std::collections::BTreeMap<HirId, nova_typecheck::ForeignFunction>,
    foreign_bodies: std::collections::BTreeMap<usize, Body>,
    foreign_exports: std::collections::BTreeMap<String, CalleeId>,
    worker_entries: std::collections::BTreeMap<HirId, (CalleeId, nova_types::TypeId)>,
    function_signatures: Vec<PointerSignature>,
    function_values: std::collections::BTreeMap<HirId, (CalleeId, FunctionTypeId)>,
    indirect_call_bodies: std::collections::BTreeMap<usize, Body>,
    ownership_bodies: std::collections::BTreeMap<usize, Body>,
    capture_accesses: std::collections::BTreeMap<usize, captures::Accesses>,
    pub structs: StructRegistry,
    pub enums: nova_types::EnumRegistry,
    enums_original: nova_types::EnumRegistry,
    pub sums: nova_types::SumRegistry,
    sums_original: nova_types::SumRegistry,
    sum_origins: std::collections::BTreeMap<nova_types::EnumId, SourceInfo>,
    safe_none: std::collections::BTreeMap<usize, nova_types::VariantId>,
    variant_provenance: std::collections::BTreeMap<usize, nova_types::VariantId>,
    binder_provenance: std::collections::BTreeMap<usize, (nova_types::VariantId, usize)>,
    try_certificates: std::collections::BTreeMap<(usize, usize), TryCertificate>,
    try_controls: std::collections::BTreeMap<usize, TryControlCertificate>,
    named_calls: std::collections::BTreeMap<(usize, usize), NamedCallCertificate>,
    named_constructors: std::collections::BTreeMap<(usize, usize), NamedConstructorCertificate>,
    default_sources: std::collections::BTreeMap<(usize, usize), SourceInfo>,
    /// P17 freezes evaluation CFG and writes until a transform can preserve the proof.
    named_bodies: std::collections::BTreeMap<usize, Body>,
    /// P19 retains a private full-body proof of bound evaluation and loop CFG.
    loop_bodies: std::collections::BTreeMap<usize, Body>,
    /// P20 freezes predicate snapshots, tag direction, effects and enclosing CFG.
    exists_bodies: std::collections::BTreeMap<usize, Body>,
    /// P24 freezes recursive tag/projection ancestry, binder paths and effects.
    nested_bodies: std::collections::BTreeMap<usize, Body>,
    nested_sinks: std::collections::BTreeSet<(usize, usize)>,
    match_provenance: std::collections::BTreeMap<usize, (Type, Vec<nova_typecheck::MatchPattern>)>,
    structs_original: StructRegistry,
    tuple_ids: std::collections::BTreeSet<StructId>,
    fixed_arrays: std::collections::BTreeMap<StructId, nova_types::TypeId>,
    callee_provenance: Vec<Callee>,
    projection_provenance: std::collections::BTreeMap<usize, FieldId>,
    constructor_provenance: std::collections::BTreeMap<usize, StructId>,
    mutation_provenance: std::collections::BTreeMap<usize, (DefId, Vec<FieldId>)>,
    mutable_definitions: std::collections::BTreeSet<usize>,
    method_owners: std::collections::BTreeMap<usize, StructId>,
    method_bodies: std::collections::BTreeMap<usize, Body>,
    entry_main: Option<(Callee, SourceInfo)>,
    pub callees: Vec<Callee>,
    pub bodies: Vec<Body>,
    /// An immutable provenance table retained for independent MIR validation.
    pub sources: Vec<SourceInfo>,
}
impl Module {
    pub fn is_assertion(&self, id: CalleeId) -> bool {
        self.assertions.contains(&id.0)
    }
    pub fn assertion_site(&self, source: SourceInfo) -> Option<&str> {
        self.assertion_sites.get(&source.hir.0).map(String::as_str)
    }
    pub fn array_source(&self) -> Option<SourceInfo> {
        self.array_source
    }

    pub fn unsupported_native_array(&self) -> Option<SourceInfo> {
        self.unsupported_array_source
    }

    pub fn call_signature(&self, target: &CallTarget) -> Option<CallSignature<'_>> {
        match target {
            CallTarget::Direct(id) => Some(self.callees.get(id.0)?.signature()),
            CallTarget::Indirect { signature, .. } => self.pointer_signature(*signature),
        }
    }

    fn pointer_signature(&self, id: FunctionTypeId) -> Option<CallSignature<'_>> {
        let signature = self.function_signatures.get(id.0)?;
        Some(CallSignature {
            parameters: &signature.parameters,
            take_parameters: &signature.take_parameters,
            change_parameters: &signature.change_parameters,
            return_type: signature.return_type,
            builtin: None,
        })
    }

    pub fn owned_argument_transfers<'a>(
        &'a self,
        callee: CallSignature<'a>,
    ) -> impl Iterator<Item = usize> + 'a {
        callee.take_parameters.iter().copied().filter(|&index| {
            callee
                .parameters
                .get(index)
                .is_some_and(|&ty| self.needs_drop(ty))
        })
    }

    pub fn needs_drop(&self, ty: Type) -> bool {
        nova_types::needs_drop(ty, &self.structs)
    }

    pub fn destructor(&self, structure: StructId) -> Option<CalleeId> {
        self.destructors.get(&structure).copied()
    }

    pub fn has_user_drop(&self, ty: Type) -> bool {
        nova_types::has_user_drop(ty, &self.structs, |id| self.array_element(id))
    }

    pub fn requires_move(&self, ty: Type) -> bool {
        nova_types::requires_move(ty, &self.structs, |id| self.array_element(id))
    }

    pub fn shared_payload(&self, id: nova_types::TypeId) -> Option<Type> {
        self.shared_payloads.get(&id).copied()
    }

    pub fn atomic_storage(&self, id: nova_types::EnumId) -> Option<Type> {
        nova_types::atomic_kind(id)?;
        self.opaque_shared_storage(id, Type::UInt64)
    }

    pub fn thread_handle_storage(&self) -> Option<Type> {
        self.opaque_shared_storage(nova_types::THREAD_HANDLE, Type::UInt64)
    }

    pub fn worker_entries(&self) -> impl Iterator<Item = (CalleeId, nova_types::TypeId)> + '_ {
        self.worker_entries.values().copied()
    }

    pub fn lock_payload(&self, id: nova_types::EnumId) -> Option<nova_types::TypeId> {
        self.lock_payloads.get(&id).copied()
    }

    pub fn lock_storage(&self, id: nova_types::EnumId) -> Option<Type> {
        nova_types::LockKind::of(id)?;
        let payload = self.lock_payload(id)?;
        let storage = self.opaque_shared_storage(id, self.shared_payload(payload)?)?;
        (storage == Type::Shared(payload)).then_some(storage)
    }

    pub fn has_locks(&self) -> bool {
        !self.lock_payloads.is_empty()
    }

    fn opaque_shared_storage(&self, id: nova_types::EnumId, expected: Type) -> Option<Type> {
        let [variant] = self.enums.get(&id)?.variants.as_slice() else {
            return None;
        };
        let [field] = variant.fields.as_slice() else {
            return None;
        };
        let Type::Shared(payload) = field.ty else {
            return None;
        };
        (self.shared_payload(payload) == Some(expected)).then_some(field.ty)
    }

    pub fn foreign_call(&self, site: HirId) -> Option<&nova_typecheck::ForeignFunction> {
        self.foreign_calls.get(&site)
    }
    pub fn foreign_functions(&self) -> impl Iterator<Item = &nova_typecheck::ForeignFunction> {
        self.foreign_calls.values()
    }

    pub fn foreign_exports(&self) -> impl Iterator<Item = (&str, CalleeId)> {
        self.foreign_exports
            .iter()
            .map(|(name, &callee)| (name.as_str(), callee))
    }

    pub fn has_shared_handles(&self) -> bool {
        !self.shared_payloads.is_empty()
    }

    pub fn has_file_handles(&self) -> bool {
        self.map_types.values().any(|&(_, v)| v == Type::File)
            || self
                .array_elements
                .values()
                .chain(self.shared_payloads.values())
                .any(|&ty| ty == Type::File)
            || self
                .structs
                .values()
                .any(|shape| shape.fields.iter().any(|field| field.ty == Type::File))
            || self
                .bodies
                .iter()
                .flat_map(|body| &body.locals)
                .any(|local| local.ty == Type::File)
    }

    pub fn map_types(&self, k: nova_types::TypeId, v: nova_types::TypeId) -> Option<(Type, Type)> {
        self.map_types.get(&(k, v)).copied()
    }
    pub fn map_key_methods(&self) -> impl Iterator<Item = (StructId, CalleeId, CalleeId)> + '_ {
        self.map_key_methods
            .iter()
            .map(|(&id, &(hash, equals))| (id, hash, equals))
    }
    pub fn has_maps(&self) -> bool {
        !self.map_types.is_empty()
    }
    pub fn array_types(&self) -> impl Iterator<Item = Type> + '_ {
        self.array_elements.keys().copied().map(Type::Array)
    }

    pub fn fixed_array(&self, ty: Type) -> Option<(Type, usize)> {
        let Type::Tuple(id) = ty else {
            return None;
        };
        Some((
            self.array_element(*self.fixed_arrays.get(&id)?)?,
            self.structs.get(&id)?.fields.len(),
        ))
    }

    pub fn array_element(&self, id: nova_types::TypeId) -> Option<Type> {
        self.array_elements.get(&id).copied()
    }

    pub fn aggregate_type(&self, id: StructId) -> Type {
        if self.enums_original.contains_key(&nova_types::EnumId(id.0)) {
            Type::Enum(nova_types::EnumId(id.0))
        } else if self.tuple_ids.contains(&id) {
            Type::Tuple(id)
        } else {
            Type::Struct(id)
        }
    }
    pub fn entry_definition(&self) -> Option<DefId> {
        self.entry_main
            .as_ref()
            .map(|(callee, _)| callee.definition)
    }
    pub fn entry_source(&self) -> SourceInfo {
        self.entry
    }
    /// Deterministic, versioned debug representation, not a serialized ABI.
    pub fn dump(&self) -> String {
        self.dump_selected(None)
    }

    /// Dump one function body and its call target declarations.
    pub fn dump_body(&self, callee: CalleeId) -> String {
        self.dump_selected(Some(callee))
    }

    fn dump_selected(&self, selected: Option<CalleeId>) -> String {
        let bodies = self
            .bodies
            .iter()
            .filter(|body| selected.map_or(true, |callee| body.callee == callee));
        let callees = selected.map(|callee| {
            let mut ids = std::collections::BTreeSet::from([callee.0]);
            for body in bodies.clone() {
                for block in &body.blocks {
                    if let Some(Terminator {
                        kind:
                            TerminatorKind::Call {
                                callee: CallTarget::Direct(callee),
                                ..
                            },
                        ..
                    }) = &block.terminator
                    {
                        ids.insert(callee.0);
                    }
                }
            }
            ids
        });
        let mut text = String::from("nova-mir v1 (abstract-runtime)\n");
        for (id, payload) in &self.shared_payloads {
            let _ = writeln!(text, "handle {id:?} payload {payload:?}");
        }
        for (id, element) in &self.array_elements {
            let _ = writeln!(text, "array {id:?} element {element:?}");
        }
        for (id, callee) in self.callees.iter().enumerate() {
            if callees.as_ref().map_or(true, |ids| ids.contains(&id)) {
                // Preserve the v1 spelling for existing consumers independently
                // of the enum used to dispatch builtins internally.
                let args = if callee.builtin == Some(Builtin::Args) {
                    ", builtin_args: true"
                } else {
                    ""
                };
                let _ = writeln!(
                    text,
                    concat!(
                        "callee {} Callee {{ definition: {:?}, name: {:?}, parameters: {:?}, ",
                        "take_parameters: {:?}, change_parameters: {:?}, return_type: {:?}, ",
                        "builtin_print: {}{} }}"
                    ),
                    id,
                    callee.definition,
                    callee.name,
                    callee.parameters,
                    callee.take_parameters,
                    callee.change_parameters,
                    callee.return_type,
                    callee.builtin == Some(Builtin::Print),
                    args
                );
            }
        }
        for body in bodies {
            let _ = writeln!(
                text,
                "body {} entry {} {:?}",
                body.callee.0, body.entry.0, body.source
            );
            for (id, local) in body.locals.iter().enumerate() {
                let _ = writeln!(text, "  local {id} {local:?}");
            }
            let _ = writeln!(text, "  parameters {:?}", body.parameters);
            for (id, block) in body.blocks.iter().enumerate() {
                let _ = writeln!(text, "  bb{id}:");
                for statement in &block.statements {
                    let _ = writeln!(text, "    {:?} @ {:?}", statement.kind, statement.source);
                }
                let _ = writeln!(text, "    {:?}", block.terminator);
            }
        }
        text
    }

    /// Render the control-flow graph of each function as a DOT subgraph.
    pub fn dump_dot(&self) -> String {
        self.dump_selected_dot(None)
    }

    /// Render the control-flow graph of one function.
    pub fn dump_body_dot(&self, callee: CalleeId) -> String {
        self.dump_selected_dot(Some(callee))
    }

    fn dump_selected_dot(&self, selected: Option<CalleeId>) -> String {
        let mut text = String::from("digraph nova_mir {\n");
        for body in self
            .bodies
            .iter()
            .filter(|body| selected.map_or(true, |callee| body.callee == callee))
        {
            let function = body.callee.0;
            let _ = writeln!(text, "  subgraph cluster_{function} {{");
            if let Some(callee) = self.callees.get(function) {
                let _ = writeln!(text, "    label = {:?};", callee.name);
            }
            for (index, block) in body.blocks.iter().enumerate() {
                let detail = match block.terminator.as_ref().map(|term| &term.kind) {
                    Some(TerminatorKind::Return(_)) => "\\nreturn",
                    Some(TerminatorKind::SumPanic { .. }) => "\\nsum panic",
                    Some(TerminatorKind::Unreachable) => "\\nunreachable",
                    _ => "",
                };
                let entry = if index == body.entry.0 {
                    ", shape=doubleoctagon"
                } else {
                    ""
                };
                let _ = writeln!(
                    text,
                    "    f{function}_bb{index} [label=\"bb{index}{detail}\"{entry}];"
                );
                let Some(terminator) = &block.terminator else {
                    continue;
                };
                for (edge, target) in terminator.kind.successors().into_iter().enumerate() {
                    let label = match &terminator.kind {
                        TerminatorKind::Branch { .. } if edge == 0 => "true".into(),
                        TerminatorKind::Branch { .. } => "false".into(),
                        TerminatorKind::Try { .. } if edge == 0 => "success".into(),
                        TerminatorKind::Try { .. } => "error".into(),
                        TerminatorKind::Match { arms, .. } => format!("{:?}", arms[edge].0),
                        TerminatorKind::Call { .. } => "continue".into(),
                        _ => "goto".into(),
                    };
                    let _ = writeln!(
                        text,
                        "    f{function}_bb{index} -> f{function}_bb{} [label={label:?}];",
                        target.0
                    );
                }
            }
            text.push_str("  }\n");
        }
        text.push_str("}\n");
        text
    }
}

impl Drop for Constant {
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
