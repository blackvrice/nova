use crate::Checker;
use nova_hir::{HirId, HirKind, PassingMode, SymbolId};
use nova_source::Span;
use nova_types::{IntKind, SumFamily, SumKey, Type, TypeId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArrayMethod {
    Length,
    IsEmpty,
    Remove,
    Contains,
    IndexOf,
    LastIndexOf,
    BinarySearch,
    Sort,
    First,
    Last,
    Capacity,
    Clone,
    AsReadOnlySpan,
    AsSpan,
    CopyTo,
    Take,
    Skip,
    Iter,
    Slice,
    SplitAt,
    ReadAt,
    ChangeAt,
    Get,
    GetChange,
    Fill,
    Reverse,
    Swap,
    Clear,
    ShrinkToFit,
    Extend,
    InsertRange,
    Resize,
    Insert,
    RemoveRange,
    Set,
    Push,
    Reserve,
    RemoveAt,
    SwapRemove,
    Pop,
    MapLength,
    Any,
    All,
    Find,
    FindLast,
    Fold,
    Reduce,
    Map,
    Enumerate,
    Zip,
    Filter,
    Count,
    Retain,
    ForEach,
    MapInsert,
    MapRemove,
}
impl ArrayMethod {
    pub fn mutates(self) -> bool {
        matches!(
            self,
            Self::Fill
                | Self::Sort
                | Self::Reverse
                | Self::Swap
                | Self::Clear
                | Self::ShrinkToFit
                | Self::Remove
                | Self::Extend
                | Self::InsertRange
                | Self::Retain
                | Self::Resize
                | Self::Insert
                | Self::RemoveRange
                | Self::Set
                | Self::Push
                | Self::Reserve
                | Self::RemoveAt
                | Self::SwapRemove
                | Self::Pop
                | Self::MapInsert
                | Self::MapRemove
        )
    }
    pub fn argument_count(self) -> usize {
        match self {
            Self::Fill
            | Self::Remove
            | Self::Contains
            | Self::IndexOf
            | Self::BinarySearch
            | Self::LastIndexOf
            | Self::Push
            | Self::Reserve
            | Self::RemoveAt
            | Self::SwapRemove
            | Self::Extend
            | Self::CopyTo
            | Self::Take
            | Self::Skip
            | Self::SplitAt
            | Self::ReadAt
            | Self::ChangeAt
            | Self::Get
            | Self::GetChange => 1,
            Self::Fold
            | Self::InsertRange
            | Self::Resize
            | Self::Insert
            | Self::RemoveRange
            | Self::Swap
            | Self::Set
            | Self::Slice
            | Self::MapInsert => 2,
            Self::Any
            | Self::All
            | Self::Find
            | Self::FindLast
            | Self::Reduce
            | Self::Map
            | Self::Zip
            | Self::Filter
            | Self::Count
            | Self::Retain
            | Self::ForEach
            | Self::MapRemove => 1,
            _ => 0,
        }
    }
}

impl Checker<'_> {
    pub(super) fn array_method_projection(
        &mut self,
        id: HirId,
        name: SymbolId,
        span: Span,
        direct: bool,
    ) {
        let receiver = self.module.nodes()[id.0].children[0];
        let receiver_type = self.ty(self.result.type_table[receiver.0]);
        let is_span = receiver_type.span_element().is_some();
        let is_map = matches!(receiver_type, Type::Map(..));
        let method = match self.module.symbol(name) {
            Some("isEmpty") => ArrayMethod::IsEmpty,
            Some("forEach") => ArrayMethod::ForEach,
            Some("insert") if is_map => ArrayMethod::MapInsert,
            Some("remove") if is_map => ArrayMethod::MapRemove,
            Some("length") if is_map => ArrayMethod::MapLength,
            _ if is_map => {
                self.report(2001, span, "unknown Map method", None);
                self.set(id, Type::Error);
                return;
            }

            Some("length") => ArrayMethod::Length,
            Some("capacity") if !is_span => ArrayMethod::Capacity,
            Some("clone") if !is_span => ArrayMethod::Clone,
            Some("asReadOnlySpan") if !is_span => ArrayMethod::AsReadOnlySpan,
            Some("copyTo") => ArrayMethod::CopyTo,
            Some("take") => ArrayMethod::Take,
            Some("skip") => ArrayMethod::Skip,
            Some("iter") => ArrayMethod::Iter,
            Some("slice") => ArrayMethod::Slice,
            Some("splitAt") if is_span => ArrayMethod::SplitAt,
            Some("first") => ArrayMethod::First,
            Some("last") => ArrayMethod::Last,
            Some("fill") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => ArrayMethod::Fill,
            Some("binarySearch") => ArrayMethod::BinarySearch,
            Some("sort") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => ArrayMethod::Sort,
            Some("reverse") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => {
                ArrayMethod::Reverse
            }
            Some("clear") if !is_span => ArrayMethod::Clear,
            Some("shrinkToFit") if !is_span => ArrayMethod::ShrinkToFit,
            Some("swap") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => ArrayMethod::Swap,
            Some("extend") if !is_span => ArrayMethod::Extend,
            Some("insertRange") if !is_span => ArrayMethod::InsertRange,
            Some("any") => ArrayMethod::Any,
            Some("all") => ArrayMethod::All,
            Some("find") => ArrayMethod::Find,
            Some("findLast") => ArrayMethod::FindLast,
            Some("fold") => ArrayMethod::Fold,
            Some("reduce") => ArrayMethod::Reduce,
            Some("map") => ArrayMethod::Map,
            Some("enumerate") => ArrayMethod::Enumerate,
            Some("zip") => ArrayMethod::Zip,
            Some("filter") => ArrayMethod::Filter,
            Some("count") => ArrayMethod::Count,
            Some("retain") if !is_span => ArrayMethod::Retain,
            Some("resize") if !is_span => ArrayMethod::Resize,
            Some("insert") if !is_span => ArrayMethod::Insert,
            Some("removeRange") if !is_span => ArrayMethod::RemoveRange,
            Some("set") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => ArrayMethod::Set,
            Some("remove") if !is_span => ArrayMethod::Remove,
            Some("contains") => ArrayMethod::Contains,
            Some("indexOf") => ArrayMethod::IndexOf,
            Some("lastIndexOf") => ArrayMethod::LastIndexOf,
            Some("get") => ArrayMethod::Get,
            Some("getChange") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => {
                ArrayMethod::GetChange
            }
            Some("readAt") => ArrayMethod::ReadAt,
            Some("changeAt") if !matches!(receiver_type, Type::ReadOnlySpan(_)) => {
                ArrayMethod::ChangeAt
            }
            Some("asSpan") if !is_span => ArrayMethod::AsSpan,
            Some("push") if !is_span => ArrayMethod::Push,
            Some("reserve") if !is_span => ArrayMethod::Reserve,
            Some("removeAt") if !is_span => ArrayMethod::RemoveAt,
            Some("swapRemove") if !is_span => ArrayMethod::SwapRemove,
            Some("pop") if !is_span => ArrayMethod::Pop,
            _ => {
                self.report(2001, span, "unknown Array method", None);
                self.set(id, Type::Error);
                return;
            }
        };
        if !direct {
            self.report(1102, span, "Array methods require a direct call", None);
            self.set(id, Type::Error);
            return;
        }
        self.result.array_methods[id.0] = Some(method);
        self.set(id, Type::Function);
    }

    pub(super) fn visitor_type(&mut self, id: HirId, receiver: HirId) -> Type {
        let (key, value) = match self.ty(self.result.type_table[receiver.0]) {
            Type::Map(k, v) => (k, v),
            Type::Array(v) | Type::Span(v) | Type::ReadOnlySpan(v) => {
                (self.result.types.intern(Type::UInt64), v)
            }
            _ => return Type::Error,
        };
        let call = &self.module.nodes()[id.0];
        if let Some(method @ (ArrayMethod::Fold | ArrayMethod::Reduce)) =
            self.result.array_methods[call.children[0].0]
        {
            let result = if method == ArrayMethod::Fold {
                self.result.type_table[call.children[1].0]
            } else {
                value
            };
            return self.intern_function_pointer(
                id,
                crate::FunctionPointerSignature {
                    parameters: vec![(PassingMode::Read, result), (PassingMode::Read, value)],
                    result,
                },
            );
        }
        if matches!(
            self.result.array_methods[self.module.nodes()[id.0].children[0].0],
            Some(
                ArrayMethod::Find
                    | ArrayMethod::FindLast
                    | ArrayMethod::Retain
                    | ArrayMethod::Any
                    | ArrayMethod::All
                    | ArrayMethod::Filter
                    | ArrayMethod::Count
            )
        ) {
            let result = self.result.types.intern(Type::Bool);
            return self.intern_function_pointer(
                id,
                crate::FunctionPointerSignature {
                    parameters: vec![(PassingMode::Read, value)],
                    result,
                },
            );
        }
        let result = self.result.types.intern(Type::Unit);
        let mut parameters = Vec::new();
        for &field in self.module.visitor_fields(id).unwrap_or_default() {
            let Some(def) = self.resolved.declaration_ids[field.0] else {
                return Type::Error;
            };
            parameters.push((
                self.module.nodes()[field.0].kind.passing_mode(),
                self.result.definition_types[def.0],
            ));
        }
        parameters.extend([(PassingMode::Read, key), (PassingMode::Read, value)]);
        self.intern_function_pointer(id, crate::FunctionPointerSignature { parameters, result })
    }

    pub(super) fn finish_array_method(&mut self, id: HirId) {
        let node = &self.module.nodes()[id.0];
        let method = self.result.array_methods[node.children[0].0].expect("checked Array method");
        let args = &node.children[1..];
        if args.len() != method.argument_count() {
            self.report(
                2201,
                node.span,
                if matches!(
                    method,
                    ArrayMethod::MapLength | ArrayMethod::MapInsert | ArrayMethod::MapRemove
                ) {
                    "Map method argument arity does not match"
                } else {
                    "collection method argument arity does not match"
                },
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        // These methods pass a bare function pointer. A pending lambda already
        // has an N1102 diagnostic at its definition, including through aliases.
        if matches!(
            method,
            ArrayMethod::Any
                | ArrayMethod::All
                | ArrayMethod::Count
                | ArrayMethod::Find
                | ArrayMethod::FindLast
                | ArrayMethod::Filter
                | ArrayMethod::Map
                | ArrayMethod::Retain
                | ArrayMethod::Fold
                | ArrayMethod::Reduce
        ) {
            if let Some(lambda) = self
                .pending_visitor(*args.last().expect("checked callback arity"))
                .filter(|lambda| !self.resolved.captures[lambda].is_empty())
            {
                let slot = self.visitors.pending[&lambda];
                let diagnostic = &mut self.result.diagnostics[slot];
                let message =
                    "this collection method requires a named function or a capture-free lambda";
                diagnostic.message = message.into();
                diagnostic.primary.message = message.into();
                self.set(id, Type::Error);
                return;
            }
        }
        let receiver = self.module.nodes()[node.children[0].0].children[0];
        if matches!(method, ArrayMethod::Enumerate | ArrayMethod::Zip) {
            let element = |arg: HirId| match self.ty(self.result.type_table[arg.0]) {
                Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e) => Some(self.ty(e)),
                _ => None,
            };
            let left = element(receiver).expect("verified receiver");
            let pair = if method == ArrayMethod::Zip {
                let Some(right) = element(args[0]) else {
                    self.report(2101, node.span, "zip requires an array or span", None);
                    self.set(id, Type::Error);
                    return;
                };
                self.check_receiver_loan(
                    receiver,
                    args[0],
                    true,
                    "zip cannot move or change its receiver while evaluating the second input",
                );
                [left, right]
            } else {
                [Type::UInt64, left]
            };
            let ty = if pair.iter().any(|&t| self.result.requires_move(t))
                || args.iter().any(|a| {
                    matches!(
                        self.module.nodes()[self.module.ungroup(*a).0].kind,
                        HirKind::NamedArgument { .. }
                            | HirKind::Take { .. }
                            | HirKind::Change { .. }
                    )
                }) {
                self.report(
                    2101,
                    node.span,
                    "pair construction requires positional borrowed inputs with clonable elements",
                    None,
                );
                Type::Error
            } else {
                let tuple = self.intern_tuple(id, pair.to_vec(), true);
                if tuple == Type::Error {
                    Type::Error
                } else {
                    Type::Array(self.result.types.intern(tuple))
                }
            };
            self.set(id, ty);
            return;
        }
        if method == ArrayMethod::Map {
            let (Type::Array(item) | Type::Span(item) | Type::ReadOnlySpan(item)) =
                self.ty(self.result.type_table[receiver.0])
            else {
                unreachable!()
            };
            let arg = args[0];
            let result = match self.ty(self.result.type_table[arg.0]) {
                Type::FunctionPointer(sig) => {
                    let signature = &self.result.function_pointer_signatures[sig.0];
                    let output = self.ty(signature.result);
                    (signature.parameters == [(PassingMode::Read, item)]
                        && !matches!(output, Type::Unit | Type::Error)
                        && output.span_element().is_none()
                        && !matches!(
                            self.module.nodes()[arg.0].kind,
                            HirKind::NamedArgument { .. }
                        ))
                    .then_some(signature.result)
                }
                _ => None,
            };
            let ty = if let Some(output) = result {
                if self.visitor_conflict(receiver, arg)
                    || self.array_receiver_conflict(receiver, args)
                {
                    Type::Error
                } else {
                    Type::Array(output)
                }
            } else {
                self.report(
                    2101,
                    node.span,
                    "map requires a positional (Read T) -> U function returning a storable value",
                    None,
                );
                Type::Error
            };
            self.set(id, ty);
            return;
        }
        if matches!(method, ArrayMethod::Fold | ArrayMethod::Reduce) {
            let arg = *args.last().expect("checked arity");
            let callback = self.visitor_type(id, receiver);
            let (Type::Array(item) | Type::Span(item) | Type::ReadOnlySpan(item)) =
                self.ty(self.result.type_table[receiver.0])
            else {
                unreachable!()
            };
            let acc = if method == ArrayMethod::Fold {
                self.ty(self.result.type_table[args[0].0])
            } else {
                self.ty(item)
            };
            if method == ArrayMethod::Fold {
                self.check_receiver_loan(
                    receiver,
                    args[0],
                    true,
                    "cannot move or change the collection while evaluating the initial accumulator",
                );
            }
            let result = if self.result.requires_move(acc)
                || acc.span_element().is_some()
                || matches!(acc, Type::Unit | Type::Error)
                || self.ty(self.result.type_table[arg.0]) != callback
                || args.iter().any(|a| {
                    matches!(
                        self.module.nodes()[self.module.ungroup(*a).0].kind,
                        HirKind::NamedArgument { .. }
                            | HirKind::Take { .. }
                            | HirKind::Change { .. }
                    )
                }) {
                self.report(2101,node.span,"expected a clonable accumulator and a positional (Read A, Read T) -> A callback",None);
                Type::Error
            } else if self.visitor_conflict(receiver, arg)
                || self.array_receiver_conflict(receiver, &[arg])
            {
                Type::Error
            } else if method == ArrayMethod::Reduce {
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Option,
                        arguments: vec![acc],
                    },
                    true,
                )
            } else {
                acc
            };
            self.set(id, result);
            return;
        }
        if matches!(
            method,
            ArrayMethod::Find
                | ArrayMethod::FindLast
                | ArrayMethod::Retain
                | ArrayMethod::Any
                | ArrayMethod::All
                | ArrayMethod::Filter
                | ArrayMethod::Count
        ) {
            let mutating = method == ArrayMethod::Retain;
            let callback = self.visitor_type(id, receiver);
            let arg = args[0];
            let valid =
                if mutating && !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                    self.report(
                        3004,
                        node.span,
                        "retain requires a mutable local array",
                        None,
                    );
                    false
                } else if self.ty(self.result.type_table[arg.0]) != callback
                    || matches!(
                        self.module.nodes()[arg.0].kind,
                        HirKind::NamedArgument { .. }
                    )
                {
                    self.report(
                        2101,
                        node.span,
                        "collection method requires a positional (Read T) -> bool predicate",
                        None,
                    );
                    false
                } else {
                    (!mutating || self.assignment_target(receiver))
                        && !self.visitor_conflict(receiver, arg)
                        && !self.array_receiver_conflict(receiver, args)
                };
            let result = match method {
                ArrayMethod::Retain => Type::Unit,
                ArrayMethod::Find | ArrayMethod::FindLast if valid => {
                    let receiver_ty = self.ty(self.result.type_table[receiver.0]);
                    let view = if let Some(element) = receiver_ty.span_element() {
                        Type::ReadOnlySpan(element)
                    } else {
                        self.array_span_type(receiver, false, node.span)
                    };
                    self.intern_span_option(id, view)
                }
                ArrayMethod::Filter if valid => {
                    let (Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) =
                        self.ty(self.result.type_table[receiver.0])
                    else {
                        unreachable!()
                    };
                    if self.result.requires_move(self.ty(id)) {
                        self.report(2101, node.span, "filter requires clonable elements", None);
                        Type::Error
                    } else {
                        Type::Array(id)
                    }
                }
                ArrayMethod::Count => Type::UInt64,
                _ => Type::Bool,
            };
            self.set(id, if valid { result } else { Type::Error });
            return;
        }
        if method == ArrayMethod::ForEach {
            let callback = self.visitor_type(id, receiver);
            let arg = args[0];
            let valid = if matches!(
                self.module.nodes()[arg.0].kind,
                HirKind::NamedArgument { name, .. } if self.module.symbol(name) != Some("visit")
            ) {
                self.report(
                    1102,
                    node.span,
                    "forEach callback argument must be named visit",
                    None,
                );
                false
            } else if self.visitor_conflict(receiver, arg) {
                false
            } else if self.ty(self.result.type_table[arg.0]) != callback {
                self.report(
                    2101,
                    node.span,
                    "forEach requires a (Read K, Read V) -> void callback",
                    None,
                );
                false
            } else {
                !self.array_receiver_conflict(receiver, args)
            };
            self.set(id, if valid { Type::Unit } else { Type::Error });
            return;
        }
        if let Type::Map(k, v) = self.ty(self.result.type_table[receiver.0]) {
            if method == ArrayMethod::IsEmpty {
                self.set(id, Type::Bool);
                return;
            }
            if method == ArrayMethod::MapLength {
                self.set(id, Type::UInt64);
                return;
            }
            let mut valid = if matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                self.assignment_target(receiver)
            } else {
                self.report(
                    3004,
                    node.span,
                    "Map mutation requires a mutable local var",
                    None,
                );
                false
            };
            for (&arg, expected) in args.iter().zip([k, v]) {
                let argument = &self.module.nodes()[arg.0];
                if matches!(argument.kind, HirKind::NamedArgument { .. }) {
                    self.report(
                        1102,
                        argument.span,
                        "Map methods require positional arguments",
                        None,
                    );
                    valid = false;
                }
                valid &= !self.mismatch(arg, expected, None)
                    && self.ty(self.result.type_table[arg.0]) != Type::Error;
                let take = matches!(
                    self.module.nodes()[self.module.ungroup(arg).0].kind,
                    HirKind::Take { .. }
                );
                if method == ArrayMethod::MapInsert && self.needs_drop(self.ty(expected)) && !take {
                    self.report(
                        2201,
                        argument.span,
                        "inserting an owned key or value requires explicit take",
                        None,
                    );
                    valid = false;
                } else if method == ArrayMethod::MapRemove && take {
                    self.report(2201, argument.span, "Map.remove borrows its key", None);
                    valid = false;
                }
            }
            let result = if valid && !self.array_receiver_conflict(receiver, args) {
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Option,
                        arguments: vec![self.ty(v)],
                    },
                    true,
                )
            } else {
                Type::Error
            };
            self.set(id, result);
            return;
        }
        if matches!(
            method,
            ArrayMethod::Take
                | ArrayMethod::Skip
                | ArrayMethod::Slice
                | ArrayMethod::SplitAt
                | ArrayMethod::ReadAt
                | ArrayMethod::ChangeAt
                | ArrayMethod::First
                | ArrayMethod::Last
                | ArrayMethod::Get
                | ArrayMethod::GetChange
        ) {
            let mut valid = true;
            for &argument in args {
                let ty = self.ty(self.result.type_table[argument.0]);
                if matches!(
                    self.module.nodes()[argument.0].kind,
                    HirKind::NamedArgument { .. }
                ) || (ty != Type::Error && ty.integer().is_none())
                {
                    self.report(
                        2101,
                        self.module.nodes()[argument.0].span,
                        "span indices must be positional integers",
                        None,
                    );
                    valid = false;
                }
                valid &= ty != Type::Error;
            }
            let receiver_ty = self.ty(self.result.type_table[receiver.0]);
            let ty = if !valid {
                Type::Error
            } else {
                match method {
                    ArrayMethod::SplitAt => self.intern_span_pair(id, receiver_ty),
                    ArrayMethod::ReadAt
                    | ArrayMethod::ChangeAt
                    | ArrayMethod::First
                    | ArrayMethod::Last
                    | ArrayMethod::Get
                    | ArrayMethod::GetChange => {
                        let mutable =
                            matches!(method, ArrayMethod::ChangeAt | ArrayMethod::GetChange);
                        let view = if let Some(element) = receiver_ty.span_element() {
                            if mutable {
                                Type::Span(element)
                            } else {
                                Type::ReadOnlySpan(element)
                            }
                        } else {
                            self.array_span_type(receiver, mutable, node.span)
                        };
                        if matches!(
                            method,
                            ArrayMethod::First
                                | ArrayMethod::Last
                                | ArrayMethod::Get
                                | ArrayMethod::GetChange
                        ) {
                            self.intern_span_option(id, view)
                        } else {
                            view
                        }
                    }
                    ArrayMethod::Take | ArrayMethod::Skip | ArrayMethod::Slice
                        if receiver_ty.span_element().is_none() =>
                    {
                        self.array_span_type(receiver, false, node.span)
                    }
                    _ => receiver_ty,
                }
            };
            self.set(id, ty);
            return;
        }
        if matches!(method, ArrayMethod::Extend | ArrayMethod::InsertRange) {
            let Type::Array(element) = self.ty(self.result.type_table[receiver.0]) else {
                unreachable!()
            };
            let src = *args.last().expect("checked arity");
            let mut valid = if matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                self.assignment_target(receiver)
            } else {
                self.report(
                    3004,
                    node.span,
                    "range insertion requires a mutable array local",
                    None,
                );
                false
            };
            if method == ArrayMethod::InsertRange
                && self
                    .ty(self.result.type_table[args[0].0])
                    .integer()
                    .is_none()
            {
                self.report(
                    2101,
                    node.span,
                    "insertRange requires an integer index",
                    None,
                );
                valid = false;
            }
            let input = self.ty(self.result.type_table[src.0]);
            if !matches!(input,Type::Array(e)|Type::Span(e)|Type::ReadOnlySpan(e) if e==element)
                || self.result.requires_move(self.ty(element))
                || args.iter().any(|&arg| {
                    matches!(
                        self.module.nodes()[self.module.ungroup(arg).0].kind,
                        HirKind::NamedArgument { .. }
                            | HirKind::Take { .. }
                            | HirKind::Change { .. }
                    )
                })
            {
                self.report(2101,node.span,"range insertion requires a positional array or span of matching clonable elements",None);
                valid = false;
            }
            valid &= !self.array_receiver_conflict(receiver, args);
            self.set(id, if valid { Type::Bool } else { Type::Error });
            return;
        }
        if method == ArrayMethod::CopyTo {
            let src = self.ty(self.result.type_table[receiver.0]);
            let element = match src {
                Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e) => e,
                Type::Tuple(sid) => self.result.fixed_arrays[&sid],
                _ => unreachable!(),
            };
            let arg = self.module.ungroup(args[0]);
            let dest = self.ty(self.result.type_table[arg.0]);
            let change = matches!(self.module.nodes()[arg.0].kind, HirKind::Change { .. });
            let target = if change {
                self.module.ungroup(self.module.nodes()[arg.0].children[0])
            } else {
                arg
            };
            if !change {
                self.check_receiver_loan(
                    receiver,
                    arg,
                    true,
                    "cannot move or change the source while evaluating the destination",
                );
            }
            let valid = (if change {
                matches!(self.module.nodes()[target.0].kind, HirKind::Name(_))
                    && (dest == Type::Array(element)
                        || matches!(dest,Type::Tuple(sid) if self.result.fixed_arrays.get(&sid)==Some(&element)))
            } else {
                dest == Type::Span(element)
            }) && !self.result.requires_move(self.ty(element));
            if !valid && dest != Type::Error {
                self.report(2101,node.span,"copyTo requires clonable elements and a matching change Array or FixedArray local or writable Span",None);
            }
            self.set(id, if valid { Type::Bool } else { Type::Error });
            return;
        }
        if method == ArrayMethod::Iter {
            let ty = match self.ty(self.result.type_table[receiver.0]).span_element() {
                Some(item) => Type::ReadOnlySpan(item),
                None => self.array_span_type(receiver, false, node.span),
            };
            self.set(id, ty);
            return;
        }
        if matches!(method, ArrayMethod::AsReadOnlySpan | ArrayMethod::AsSpan) {
            let ty = self.array_span_type(receiver, method == ArrayMethod::AsSpan, node.span);
            self.set(id, ty);
            return;
        }
        if matches!(
            method,
            ArrayMethod::BinarySearch
                | ArrayMethod::Remove
                | ArrayMethod::Contains
                | ArrayMethod::IndexOf
                | ArrayMethod::LastIndexOf
        ) {
            let arg = args[0];
            let element = match self.ty(self.result.type_table[receiver.0]) {
                Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e) => self.ty(e),
                Type::Tuple(sid) => self.ty(self.result.fixed_arrays[&sid]),
                _ => unreachable!(),
            };
            if !(element.map_key() || element.float().is_some())
                || matches!(
                    self.module.nodes()[arg.0].kind,
                    HirKind::NamedArgument { .. }
                )
            {
                self.report(2101,node.span,"collection search requires one positional scalar or string with built-in equality",None);
                self.set(id, Type::Error);
                return;
            }
            self.check_receiver_loan(
                receiver,
                arg,
                true,
                "cannot move or change the collection while evaluating a search argument",
            );
            if method == ArrayMethod::Remove {
                if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                    self.report(
                        3004,
                        node.span,
                        "remove requires a mutable local array",
                        None,
                    );
                    self.set(id, Type::Error);
                    return;
                }
                if !self.assignment_target(receiver) || self.array_receiver_conflict(receiver, args)
                {
                    self.set(id, Type::Error);
                    return;
                }
            }
            let ty = if matches!(method, ArrayMethod::Remove | ArrayMethod::Contains) {
                Type::Bool
            } else {
                self.intern_sum(
                    id,
                    SumKey {
                        family: SumFamily::Option,
                        arguments: vec![Type::UInt64],
                    },
                    true,
                )
            };
            self.set(id, ty);
            return;
        }
        if matches!(
            method,
            ArrayMethod::Sort | ArrayMethod::Fill | ArrayMethod::Reverse
        ) {
            let receiver_ty = self.ty(self.result.type_table[receiver.0]);
            if method == ArrayMethod::Sort {
                let element = match receiver_ty {
                    Type::Array(e) | Type::Span(e) => self.ty(e),
                    Type::Tuple(sid) => self.ty(self.result.fixed_arrays[&sid]),
                    _ => unreachable!(),
                };
                if !(element.map_key() || element.float().is_some()) {
                    self.report(
                        2101,
                        node.span,
                        "sort requires elements with built-in ordering",
                        None,
                    );
                    self.set(id, Type::Error);
                    return;
                }
            }
            let mut valid = if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                self.report(
                    3004,
                    node.span,
                    "bulk mutation requires a local Array, FixedArray or Span",
                    None,
                );
                false
            } else {
                matches!(receiver_ty, Type::Span(_)) || self.assignment_target(receiver)
            };
            if let Some(&arg) = args.first() {
                if matches!(
                    self.module.nodes()[arg.0].kind,
                    HirKind::NamedArgument { .. }
                ) || self.result.requires_move(receiver_ty)
                {
                    self.report(
                        2101,
                        node.span,
                        "fill requires one positional value that can be copied without moving",
                        None,
                    );
                    valid = false;
                }
                self.check_receiver_loan(
                    receiver,
                    arg,
                    true,
                    "cannot move or change the collection while evaluating fill",
                );
            }
            self.set(id, if valid { Type::Unit } else { Type::Error });
            return;
        }
        if matches!(
            method,
            ArrayMethod::Resize
                | ArrayMethod::Insert
                | ArrayMethod::RemoveRange
                | ArrayMethod::Set
                | ArrayMethod::Swap
        ) {
            let receiver_ty = self.ty(self.result.type_table[receiver.0]);
            let (element, span) = match receiver_ty {
                Type::Array(e) => (e, false),
                Type::Span(e) => (e, true),
                Type::Tuple(sid) => (self.result.fixed_arrays[&sid], false),
                _ => unreachable!(),
            };
            let index = args[0];
            let value = args[1];
            let mut valid = true;
            let two_indices = matches!(method, ArrayMethod::Swap | ArrayMethod::RemoveRange);
            if two_indices && self.ty(self.result.type_table[value.0]).integer().is_none() {
                self.report(
                    2101,
                    node.span,
                    "expected two positional integer indices",
                    None,
                );
                valid = false;
            }
            if args
                .iter()
                .any(|a| matches!(self.module.nodes()[a.0].kind, HirKind::NamedArgument { .. }))
                || self.ty(self.result.type_table[index.0]).integer().is_none()
            {
                self.report(
                    2101,
                    node.span,
                    if two_indices {
                        "expected two positional integer indices"
                    } else {
                        "expected a positional integer index and a positional value"
                    },
                    None,
                );
                valid = false;
            }
            if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
                self.report(
                    3004,
                    node.span,
                    "element mutation requires a local Array, FixedArray or Span",
                    None,
                );
                valid = false;
            } else if !span {
                valid &= self.assignment_target(receiver);
            }
            if method == ArrayMethod::Resize {
                if self.result.requires_move(self.ty(element))
                    || matches!(
                        self.module.nodes()[self.module.ungroup(value).0].kind,
                        HirKind::Take { .. } | HirKind::Change { .. }
                    )
                {
                    self.report(
                        2101,
                        node.span,
                        "resize requires a clonable fill value passed by borrowing",
                        None,
                    );
                    valid = false;
                }
            } else if !two_indices
                && self.needs_drop(self.ty(element))
                && !matches!(
                    self.module.nodes()[self.module.ungroup(value).0].kind,
                    HirKind::Take { .. }
                )
            {
                self.report(
                    2201,
                    node.span,
                    "storing an owned element requires explicit take",
                    None,
                );
                valid = false;
            }
            valid &= !self.array_receiver_conflict(receiver, args);
            self.set(id, if valid { Type::Bool } else { Type::Error });
            return;
        }
        if !method.mutates() {
            let ty = if method == ArrayMethod::IsEmpty {
                Type::Bool
            } else if method == ArrayMethod::Clone {
                let receiver_type = self.ty(self.result.type_table[receiver.0]);
                if self.result.requires_move(receiver_type) {
                    self.report(
                        1102,
                        node.span,
                        if self.result.has_user_drop(receiver_type) {
                            "cloning an array with user Drop requires an element clone implementation"
                        } else {
                            "an array of handles requires explicit element clones"
                        },
                        None,
                    );
                    Type::Error
                } else {
                    receiver_type
                }
            } else {
                Type::UInt64
            };
            self.set(id, ty);
            return;
        }
        self.finish_array_mutation(id, receiver, method, args);
    }

    fn array_span_type(&mut self, receiver: HirId, mutable: bool, source: Span) -> Type {
        let place = self.module.ungroup(receiver);
        let local = matches!(self.resolved.references[place.0],
                Some(nova_resolve::Resolution::Definition(def))
                if matches!(self.resolved.definitions[def.0].kind,
                    nova_resolve::DefinitionKind::Local(_) | nova_resolve::DefinitionKind::Parameter(_))
                    && (!mutable || self.resolved.definitions[def.0].mutable));
        let ty = self.result.type_table[receiver.0];
        let element = match self.ty(ty) {
            Type::Array(e) => Some(e),
            _ => self.fixed_element(Some(ty)),
        };
        match element {
            Some(element)
                if local
                    && nova_types::supports_span_element(
                        self.ty(element),
                        mutable,
                        &self.result.structs,
                    ) =>
            {
                if mutable {
                    if let Some(nova_resolve::Resolution::Definition(def)) =
                        self.resolved.references[place.0]
                    {
                        if let nova_resolve::DefinitionKind::Local(binding) =
                            self.resolved.definitions[def.0].kind
                        {
                            self.result.mutable_uses.insert(binding);
                        }
                    }
                    Type::Span(element)
                } else {
                    Type::ReadOnlySpan(element)
                }
            }
            _ => {
                self.report(
                    4202,
                    source,
                    if mutable {
                        "mutable array views require a mutable local Array of Copy elements"
                    } else {
                        "read-only array views require a local Array"
                    },
                    None,
                );
                Type::Error
            }
        }
    }

    fn finish_array_mutation(
        &mut self,
        id: HirId,
        receiver: HirId,
        method: ArrayMethod,
        args: &[HirId],
    ) {
        let node = &self.module.nodes()[id.0];
        let element = self
            .array_element(Some(self.result.type_table[receiver.0]))
            .expect("Array receiver");
        let owned = self.needs_drop(self.ty(element));
        let valid = if args.first().is_some_and(|arg| {
            matches!(
                self.module.nodes()[arg.0].kind,
                HirKind::NamedArgument { .. }
            )
        }) {
            self.report(
                1102,
                self.module.nodes()[args[0].0].span,
                "Array mutation requires a positional argument",
                None,
            );
            false
        } else if !nova_types::is_copy_value(self.ty(element), &self.result.structs) && !owned {
            self.report(
                1102,
                node.span,
                "Array mutation of a non-Copy element requires ownership support",
                None,
            );
            false
        } else if !matches!(self.module.nodes()[receiver.0].kind, HirKind::Name(_)) {
            self.report(
                3004,
                self.module.nodes()[receiver.0].span,
                "Array mutation requires a mutable local var",
                None,
            );
            false
        } else {
            self.assignment_target(receiver)
                && args.first().map_or(true, |arg| {
                    self.ty(self.result.type_table[arg.0]) != Type::Error
                })
        };
        let indexed = matches!(method, ArrayMethod::RemoveAt | ArrayMethod::SwapRemove);
        if valid
            && indexed
            && self
                .ty(self.result.type_table[args[0].0])
                .integer()
                .is_none()
        {
            self.report(
                2101,
                self.module.nodes()[args[0].0].span,
                "removal requires an integer index",
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        let missing_take = valid
            && owned
            && method == ArrayMethod::Push
            && !matches!(
                self.module.nodes()[self.module.ungroup(args[0]).0].kind,
                HirKind::Take { .. }
            );
        if missing_take {
            self.report(
                2201,
                self.module.nodes()[args[0].0].span,
                "pushing an owned element requires explicit take",
                Some(self.module.nodes()[receiver.0].span),
            );
        }
        let ty = if !valid || missing_take || self.array_receiver_conflict(receiver, args) {
            Type::Error
        } else if indexed || method == ArrayMethod::Pop {
            self.intern_sum(
                id,
                SumKey {
                    family: SumFamily::Option,
                    arguments: vec![self.ty(element)],
                },
                true,
            )
        } else {
            Type::Unit
        };
        self.set(id, ty);
    }

    fn array_receiver_conflict(&mut self, receiver: HirId, arguments: &[HirId]) -> bool {
        let Some(nova_resolve::Resolution::Definition(owner)) =
            self.resolved.references[receiver.0]
        else {
            return false;
        };
        let origin = self.module.nodes()[receiver.0].span;
        let mut pending: Vec<_> = arguments.iter().rev().copied().collect();
        while let Some(expression) = pending.pop() {
            let node = &self.module.nodes()[expression.0];
            if matches!(node.kind, HirKind::Name(_))
                && self.resolved.references[expression.0]
                    == Some(nova_resolve::Resolution::Definition(owner))
            {
                self.report(
                    4201,
                    node.span,
                    "cannot access an array while its mutation receiver is borrowed",
                    Some(origin),
                );
                return true;
            }
            pending.extend(node.children.iter().rev().copied());
        }
        false
    }

    pub(super) fn needs_drop(&self, ty: Type) -> bool {
        nova_types::needs_drop(ty, &self.result.structs)
    }

    pub(super) fn owned_projection(&self, value: HirId) -> Option<HirId> {
        let place = self.module.ungroup(value);
        (matches!(
            self.module.nodes()[place.0].kind,
            HirKind::Projection { .. } | HirKind::TupleProjection { .. }
        ) && self.needs_drop(self.ty(self.result.type_table[place.0])))
        .then_some(place)
    }

    pub(super) fn report_partial_move(&mut self, place: HirId) {
        let mut owner = place;
        while matches!(
            self.module.nodes()[owner.0].kind,
            HirKind::Group
                | HirKind::Projection { .. }
                | HirKind::TupleProjection { .. }
                | HirKind::Index
        ) {
            owner = self.module.nodes()[owner.0].children[0];
        }
        self.report(
            4103,
            self.module.nodes()[place.0].span,
            "cannot take part of a value; move the whole owner instead",
            Some(self.module.nodes()[owner.0].span),
        );
    }

    pub(super) fn check_read_owned_move(&mut self, value: HirId, returning: bool) -> bool {
        let ty = self.ty(self.result.type_table[value.0]);
        if !self.needs_drop(ty) {
            return false;
        }
        if let Some(place) = self.owned_projection(value) {
            self.report_partial_move(place);
            return true;
        }
        let place = self.module.ungroup(value);
        let Some(nova_resolve::Resolution::Definition(owner)) = self.resolved.references[place.0]
        else {
            return false;
        };
        if self.check_deferred_read(place) {
            return true;
        }
        if self.guard_read_only.contains(&owner.0) {
            self.report(
                4201,
                self.module.nodes()[value.0].span,
                "cannot move this binding before the match guard succeeds",
                self.resolved.definitions[owner.0].span,
            );
            return true;
        }
        let nova_resolve::DefinitionKind::Parameter(parameter) =
            self.resolved.definitions[owner.0].kind
        else {
            return false;
        };
        let mode = self.module.nodes()[parameter.0].kind.passing_mode();
        if mode == PassingMode::Take {
            return false;
        }
        // A Read string parameter has its own retained reference for the call.
        if ty == Type::String && mode == PassingMode::Read {
            return false;
        }
        let (code, message) = if returning {
            (
                4202,
                "cannot return a borrowed value as owned; use a take parameter",
            )
        } else {
            (4201, "cannot move a borrowed value; use a take parameter")
        };
        self.report(
            code,
            self.module.nodes()[value.0].span,
            message,
            self.resolved.definitions[owner.0].span,
        );
        true
    }

    pub(super) fn check_update_loan(&mut self, target: HirId, value: HirId, compound: bool) {
        self.check_receiver_loan(
            target,
            value,
            compound,
            if compound {
                "cannot move or change the target during compound assignment"
            } else {
                "cannot move or change the array during indexed assignment"
            },
        );
    }
    fn check_receiver_loan(
        &mut self,
        target: HirId,
        value: HirId,
        include_root: bool,
        message: &'static str,
    ) {
        if self.ty(self.result.type_table[target.0]) == Type::Error
            || self.ty(self.result.type_table[value.0]) == Type::Error
        {
            return;
        }
        let mut receiver = target;
        let mut pending = vec![value];
        loop {
            let node = &self.module.nodes()[receiver.0];
            match node.kind {
                HirKind::Index => pending.push(node.children[1]),
                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => {}
                _ => break,
            }
            receiver = node.children[0];
        }
        if !include_root && pending.len() == 1 {
            return;
        }
        let Some(destination) = self.loan_place(target) else {
            return;
        };
        if !self.resolved.definitions[destination.root.0].mutable {
            return;
        }
        let origin = self.module.nodes()[target.0].span;
        while let Some(expression) = pending.pop() {
            let node = &self.module.nodes()[expression.0];
            if let Some(place) = self.ownership_write_place(expression) {
                if self
                    .loan_place(place)
                    .is_some_and(|place| destination.overlaps(&place))
                {
                    self.report(4201, node.span, message, Some(origin));
                    return;
                }
            }
            pending.extend(node.children.iter().rev().copied());
        }
    }

    pub(super) fn ownership_write_place(&self, expression: HirId) -> Option<HirId> {
        let node = &self.module.nodes()[expression.0];
        match node.kind {
            HirKind::Coalesce
            | HirKind::Step { .. }
            | HirKind::Take { .. }
            | HirKind::Change { .. } => Some(self.module.ungroup(node.children[0])),
            HirKind::Try { .. }
                if self
                    .result
                    .requires_move(self.ty(self.result.type_table[node.children[0].0])) =>
            {
                Some(self.module.ungroup(node.children[0]))
            }
            HirKind::Call => {
                let head = node.children[0];
                let projection = &self.module.nodes()[head.0];
                if matches!(
                    self.result.primitive_methods.get(&head),
                    Some(crate::PrimitiveMethod::StringEdit(_))
                ) {
                    return Some(projection.children[0]);
                }
                if self.result.array_methods[head.0] == Some(ArrayMethod::CopyTo) {
                    let target = self.module.ungroup(*node.children.get(1)?);
                    return Some(
                        if matches!(self.module.nodes()[target.0].kind, HirKind::Change { .. }) {
                            self.module
                                .ungroup(self.module.nodes()[target.0].children[0])
                        } else {
                            target
                        },
                    );
                }
                if self.result.array_methods[head.0].is_some_and(|method| {
                    method.mutates()
                        || matches!(
                            method,
                            ArrayMethod::AsSpan | ArrayMethod::ChangeAt | ArrayMethod::GetChange
                        )
                }) {
                    return Some(projection.children[0]);
                }
                let mode = self.method_receiver_mode(head);
                if mode == PassingMode::Read {
                    return None;
                }
                let receiver = projection.children[0];
                (mode == PassingMode::Change
                    || self.needs_drop(self.ty(self.result.type_table[receiver.0])))
                .then_some(receiver)
            }
            _ => None,
        }
    }

    pub(super) fn array_type_syntax(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        if self.module.symbol(name) == Some("Map") && self.type_definition(id, name).is_none() {
            let [key, value] = node.children.as_slice() else {
                self.report(2101, node.span, "Map requires a key and a value type", None);
                return Some(Type::Error);
            };
            return Some(self.map_type(
                id,
                self.result.type_table[key.0],
                self.result.type_table[value.0],
            ));
        }
        if !self.builtin_array(id, name) {
            return None;
        }
        let [element] = node.children.as_slice() else {
            let name = self.module.symbol(name).expect("builtin collection name");
            self.report(
                2101,
                node.span,
                &format!("{name} requires one element type"),
                None,
            );
            return Some(Type::Error);
        };
        let element = self.result.type_table[element.0];
        Some(if self.ty(element) == Type::Error {
            Type::Error
        } else {
            Type::Array(element)
        })
    }

    pub(super) fn map_type(&mut self, id: HirId, key: TypeId, value: TypeId) -> Type {
        if self.ty(key) == Type::Error || self.ty(value) == Type::Error {
            return Type::Error;
        }
        if !self.ty(key).map_key() && !matches!(self.ty(key), Type::Struct(_)) {
            self.report(
                2101,
                self.module.nodes()[id.0].span,
                "Map key must be an integer, bool, char, string or a struct implementing Hash and Equality",
                None,
            );
            return Type::Error;
        }
        if self.ty(value).span_element().is_some()
            || matches!(self.ty(value), Type::Unit | Type::Function)
        {
            self.report(
                2101,
                self.module.nodes()[id.0].span,
                "Map requires a storable value type",
                None,
            );
            return Type::Error;
        }
        Type::Map(key, value)
    }

    pub(super) fn builtin_array(&self, id: HirId, name: SymbolId) -> bool {
        let Some(spelling @ ("Array" | "List")) = self.module.symbol(name) else {
            return false;
        };
        self.type_definition(id, name).is_none()
            && self.module.owner(id).is_some_and(|owner| {
                let root = self.module.units()[owner].root;
                self.resolved.node_scopes[root.0].is_some_and(|scope| {
                    !self.resolved.scopes[scope.0]
                        .failed_types
                        .contains(spelling)
                })
            })
    }

    pub(super) fn fixed_element(&self, expected: Option<TypeId>) -> Option<TypeId> {
        let Type::Tuple(sid) = self.ty(expected?) else {
            return None;
        };
        self.result.fixed_arrays.get(&sid).copied()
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
        if let Some(element) = self.fixed_element(expected) {
            let ty = self.ty(expected.unwrap());
            let length = self.result.structs[&ty.aggregate().unwrap()].fields.len();
            let mut valid = node.children.len() == length;
            if !valid {
                self.report(
                    2101,
                    node.span,
                    &format!(
                        "FixedArray requires {length} elements, found {}",
                        node.children.len()
                    ),
                    expected_span,
                );
            }
            for &child in &node.children {
                valid &= !self.mismatch(child, element, expected_span);
            }
            self.set(id, if valid { ty } else { Type::Error });
            return;
        }
        if node.children.is_empty() {
            let ty = self.empty_array_type(node.span, expected, expected_span);
            self.set(id, ty);
            return;
        }
        let element = if let Some(element) = self.array_element(expected) {
            element
        } else {
            let first = node.children[0];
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
                && !self.mismatch(child, element, expected_span)
                && !self.check_read_owned_move(child, false);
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

    pub(super) fn empty_array_type(
        &mut self,
        span: Span,
        expected: Option<TypeId>,
        expected_span: Option<Span>,
    ) -> Type {
        match self
            .array_element(expected)
            .map(|element| (element, self.ty(element)))
        {
            Some((_, Type::Error)) => Type::Error,
            Some((element, _)) => Type::Array(element),
            None => {
                self.report(
                    2103,
                    span,
                    "empty Array requires an expected element type",
                    expected_span,
                );
                Type::Error
            }
        }
    }

    pub(super) fn span_type_syntax(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        let mutable = match self.module.symbol(name)? {
            "Span" => true,
            "ReadOnlySpan" => false,
            _ => return None,
        };
        let owner = self.module.owner(id)?;
        let scope = self.resolved.node_scopes[self.module.units()[owner].root.0]?;
        if self.type_definition(id, name).is_some()
            || self.resolved.scopes[scope.0]
                .failed_types
                .contains(self.module.symbol(name)?)
        {
            return None;
        }
        let [element] = node.children.as_slice() else {
            self.report(2101, node.span, "a span requires one element type", None);
            return Some(Type::Error);
        };
        let element_type = self.result.type_table[element.0];
        let ty = self.ty(element_type);
        if ty == Type::Error {
            return Some(Type::Error);
        }
        if !nova_types::supports_span_element(ty, mutable, &self.result.structs) {
            self.report(
                1102,
                self.module.nodes()[element.0].span,
                if mutable {
                    "mutable span element type must be Copy"
                } else {
                    "unsupported read-only span element type"
                },
                None,
            );
            return Some(Type::Error);
        }
        Some(if mutable {
            Type::Span(element_type)
        } else {
            Type::ReadOnlySpan(element_type)
        })
    }

    pub(super) fn check_span_uses(&mut self) {
        for (parent, node) in self.module.nodes().iter().enumerate() {
            for (index, &child) in node.children.iter().enumerate() {
                let ty = self.ty(self.result.type_table[child.0]);
                if nova_types::span_pair_element(ty, &self.result.structs).is_some() {
                    let destructures = matches!(
                        node.kind,
                        HirKind::DestructuringBinding {
                            mutable: false,
                            constant: false,
                            ..
                        }
                    ) && self.result.recursive_patterns[node.children[0].0]
                        .as_ref()
                        .is_some_and(|pattern| {
                            matches!(pattern.kind, crate::RecursivePatternKind::Tuple(_))
                        });
                    if !destructures && !matches!(node.kind, HirKind::Group) {
                        self.report(
                            4202,
                            self.module.nodes()[child.0].span,
                            "splitAt must be destructured in an immutable local binding",
                            None,
                        );
                    }
                    continue;
                }
                if nova_types::span_option_payload(ty, &self.result.sums).is_some() {
                    let allowed = match node.kind {
                        HirKind::Match { .. } => index == 0,
                        HirKind::Group => true,
                        HirKind::Binding {
                            mutable: false,
                            constant: false,
                            ..
                        } => matches!(
                            self.module.nodes()[self.module.ungroup(child).0].kind,
                            HirKind::Call
                        ),
                        _ => false,
                    };
                    if !allowed {
                        self.report(
                            4202,
                            self.module.nodes()[child.0].span,
                            "an optional view must be matched within its borrowing scope",
                            None,
                        );
                    }
                    continue;
                }
                if ty.span_element().is_none() {
                    continue;
                }
                let allowed = match node.kind {
                    HirKind::ForIter { .. } => index == 1,
                    HirKind::Group
                    | HirKind::PatternVariant { .. }
                    | HirKind::PatternTuple
                    | HirKind::PatternGroup
                    | HirKind::FunctionType
                    | HirKind::FunctionParameterType { .. }
                    | HirKind::NamedArgument { .. } => true,
                    HirKind::Parameter { .. } => index == 0,
                    HirKind::Function { parameters, .. } => index <= parameters,
                    HirKind::Return => true,
                    HirKind::Call => {
                        matches!(
                            (index, self.result.array_methods[node.children[0].0]),
                            (
                                1,
                                Some(ArrayMethod::Zip | ArrayMethod::CopyTo | ArrayMethod::Extend)
                            ) | (2, Some(ArrayMethod::InsertRange))
                        ) || (index > 0
                            && (self.result.calls[parent].is_some()
                                || self
                                    .result
                                    .function_pointer_calls
                                    .contains_key(&HirId(parent))))
                            || (index == 1
                                && matches!(
                                    self.result.primitive_methods.get(&node.children[0]),
                                    Some(
                                        crate::PrimitiveMethod::RandomFillSecure
                                            | crate::PrimitiveMethod::FileRead(_)
                                            | crate::PrimitiveMethod::FileWrite(_)
                                            | crate::PrimitiveMethod::Stream(_)
                                    )
                                ))
                    }
                    HirKind::Index => index == 0,
                    HirKind::Projection { .. } => {
                        matches!(
                            self.result.array_methods[parent],
                            Some(
                                ArrayMethod::Length
                                    | ArrayMethod::IsEmpty
                                    | ArrayMethod::CopyTo
                                    | ArrayMethod::Contains
                                    | ArrayMethod::IndexOf
                                    | ArrayMethod::LastIndexOf
                                    | ArrayMethod::BinarySearch
                                    | ArrayMethod::Sort
                                    | ArrayMethod::Any
                                    | ArrayMethod::All
                                    | ArrayMethod::Find
                                    | ArrayMethod::FindLast
                                    | ArrayMethod::Fold
                                    | ArrayMethod::Reduce
                                    | ArrayMethod::Map
                                    | ArrayMethod::Iter
                                    | ArrayMethod::Enumerate
                                    | ArrayMethod::Zip
                                    | ArrayMethod::Filter
                                    | ArrayMethod::Count
                                    | ArrayMethod::ForEach
                                    | ArrayMethod::Take
                                    | ArrayMethod::Skip
                                    | ArrayMethod::Slice
                                    | ArrayMethod::SplitAt
                                    | ArrayMethod::ReadAt
                                    | ArrayMethod::ChangeAt
                                    | ArrayMethod::First
                                    | ArrayMethod::Last
                                    | ArrayMethod::Get
                                    | ArrayMethod::Fill
                                    | ArrayMethod::Reverse
                                    | ArrayMethod::Swap
                                    | ArrayMethod::Set
                                    | ArrayMethod::GetChange
                            )
                        )
                    }
                    HirKind::Binding {
                        mutable: false,
                        constant: false,
                        has_type,
                        ..
                    } => {
                        if has_type && index == 0 {
                            continue;
                        }
                        let source = self.module.ungroup(child);
                        let source_node = &self.module.nodes()[source.0];
                        source_node.kind == HirKind::Call
                            && (self.result.calls[source.0].is_some()
                                || self.result.function_pointer_calls.contains_key(&source)
                                || matches!(
                                    self.result.primitive_methods.get(&source_node.children[0]),
                                    Some(
                                        crate::PrimitiveMethod::Bytes
                                            | crate::PrimitiveMethod::GuardView { .. }
                                    )
                                )
                                || matches!(
                                    self.result.array_methods[source_node.children[0].0],
                                    Some(
                                        ArrayMethod::AsReadOnlySpan
                                            | ArrayMethod::AsSpan
                                            | ArrayMethod::Iter
                                            | ArrayMethod::Take
                                            | ArrayMethod::Skip
                                            | ArrayMethod::Slice
                                            | ArrayMethod::ReadAt
                                            | ArrayMethod::ChangeAt
                                    )
                                ))
                    }
                    _ => false,
                };
                if !allowed {
                    self.report(
                        4202,
                        self.module.nodes()[child.0].span,
                        "a span must stay local to its borrowing scope",
                        None,
                    );
                }
            }
        }
    }

    pub(super) fn mark_nested_read(&mut self, receiver: HirId) {
        let receiver = self.module.ungroup(receiver);
        if self.module.nodes()[receiver.0].kind == HirKind::Index {
            self.nested_read_indices.insert(receiver.0);
        }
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
            Type::Tuple(sid) if self.result.fixed_arrays.contains_key(&sid) => {
                self.ty(self.result.fixed_arrays[&sid])
            }
            Type::Array(element) | Type::ReadOnlySpan(element) | Type::Span(element) => {
                let ty = self.ty(element);
                // CheckedIndex retains immutable strings before the array can be
                // released or mutated. This does not move a slot out of its owner.
                if nova_types::is_copy_value(ty, &self.result.structs)
                    || (ty == Type::String && matches!(base_type, Type::Array(_)))
                    || (self.needs_drop(ty) && self.nested_read_indices.contains(&id.0))
                {
                    ty
                } else {
                    self.report(
                        1102,
                        node.span,
                        if matches!(base_type, Type::ReadOnlySpan(_)) {
                            "a non-Copy span element cannot be used as an owned value"
                        } else {
                            "reading a non-Copy Array element requires a view"
                        },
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
