//! D14 observable effects, inferred after static dispatch and cleanup lowering.
use crate::*;
use nova_hir::HirKind;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurityError {
    pub declaration: Span,
    pub source: SourceInfo,
    pub writes_parameter: bool,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Effect {
    Io(usize),
    Write(usize, LocalId),
    Panic(usize),
}

fn reachable(body: &Body) -> impl Iterator<Item = &BasicBlockData> {
    let mut pending = vec![body.entry];
    let mut visited = vec![false; body.blocks.len()];
    std::iter::from_fn(move || {
        while let Some(id) = pending.pop() {
            if !std::mem::replace(&mut visited[id.0], true) {
                let block = &body.blocks[id.0];
                pending.extend(
                    block
                        .terminator
                        .as_ref()
                        .expect("validated terminator")
                        .kind
                        .successors(),
                );
                return Some(block);
            }
        }
        None
    })
}

impl Module {
    /// D14 analysis for validated MIR. Each body with a potentially trapping
    /// operation gets one local witness (the call site for transitive risks).
    /// Unclassified operations and unknown calls are conservative barriers.
    /// Includes user destructors on MIR ownership paths. Stack exhaustion and
    /// backend-only faults are outside this analysis.
    pub fn panic_risks(&self) -> Vec<(CalleeId, SourceInfo)> {
        let mut effects = Effects::default();
        let mut defined = vec![false; self.callees.len()];
        for body in &self.bodies {
            defined[body.callee.0] = true;
        }
        for body in &self.bodies {
            let caller = Effect::Panic(body.callee.0);
            effects.collect_cleanup(self, body, Effect::Panic);
            for block in reachable(body) {
                for statement in &block.statements {
                    let StatementKind::Assign(_, value) = &statement.kind;
                    match value {
                        Rvalue::Use(_)
                        | Rvalue::Take(_)
                        | Rvalue::Project(..)
                        | Rvalue::Enum(..)
                        | Rvalue::DropProduct(_)
                        | Rvalue::DropEnum(_)
                        | Rvalue::DropOption(_)
                        | Rvalue::DropResult(_)
                        | Rvalue::DropArray(_)
                        | Rvalue::DropString(_)
                        | Rvalue::DurationAs(..)
                        | Rvalue::DurationSince(..)
                        | Rvalue::DurationFrom(nova_types::DurationUnit::Nanos, _)
                        | Rvalue::FunctionPointer(..)
                        | Rvalue::Binary(Symbol::BitAnd | Symbol::BitXor | Symbol::BitOr, ..)
                        | Rvalue::Unary(Symbol::BitNot | Symbol::Bang, _)
                        | Rvalue::Binary(
                            Symbol::EqualEqual
                            | Symbol::BangEqual
                            | Symbol::Less
                            | Symbol::LessEqual
                            | Symbol::Greater
                            | Symbol::GreaterEqual,
                            ..,
                        )
                        | Rvalue::IntegerChecked(..)
                        | Rvalue::IntegerAbs(_)
                        | Rvalue::Extremum { .. }
                        | Rvalue::Clamp(..)
                        | Rvalue::Sign(_)
                        | Rvalue::BitCount(..)
                        | Rvalue::SwapBytes(_)
                        | Rvalue::Rotate { .. }
                        | Rvalue::IntegerSaturating(..)
                        | Rvalue::IntegerWrapping(..)
                        | Rvalue::Widen(..)
                        | Rvalue::ExactConvert(..)
                        | Rvalue::NumericConvert(..)
                        | Rvalue::CollectionSearch(_, _, SearchMode::First | SearchMode::Last | SearchMode::Binary, _)
                        | Rvalue::CollectionIsEmpty(_)
                        | Rvalue::ArrayLength(_)
                        | Rvalue::ArrayCapacity(_)
                        | Rvalue::PointerIsNull(_)
                        | Rvalue::SumIsVariant(..)
                        // Validation proves the active variant for reads and
                        // the first step of a move. Cleanup is tracked separately.
                        | Rvalue::EnumPayload(..) => {}
                        Rvalue::TakePayload(_, path) if path.len() == 1 => {}
                        // Field-only change borrows compute an address. Index
                        // projections also check bounds and may detach storage.
                        Rvalue::BorrowChange(_, path)
                            if path.iter().all(|step| matches!(step, PlaceProjection::Field(..))) => {}
                        // Classes allocate through nova_class_new. RemoveFirst
                        // may detach a shared buffer even without growing it.
                        Rvalue::Aggregate(id, _) if !self.structs[id].class => {}
                        _ => effects.record(caller, statement.source),
                    }
                }
                let term = block.terminator.as_ref().expect("validated terminator");
                match &term.kind {
                    TerminatorKind::Call {
                        callee: CallTarget::Direct(id),
                        ..
                    } if defined[id.0] => {
                        effects.link(Effect::Panic(id.0), caller, Some(term.source));
                    }
                    TerminatorKind::Call { .. } | TerminatorKind::SumPanic { .. } => {
                        effects.record(caller, term.source);
                    }
                    TerminatorKind::Try { .. }
                    | TerminatorKind::Match { .. }
                    | TerminatorKind::Goto(_)
                    | TerminatorKind::Branch { .. }
                    | TerminatorKind::Return(_)
                    | TerminatorKind::Unreachable => {}
                }
            }
        }
        effects.propagate();
        self.bodies
            .iter()
            .filter_map(|body| {
                let source = effects.known.get(&Effect::Panic(body.callee.0))?;
                Some((body.callee, *source))
            })
            .collect()
    }
}

/// A contract needs positive evidence. Prove leaves first and discharge each
/// direct call only after proving its target. Recursive components stay pending.
pub(super) fn check_no_panic(hir: &nova_hir::Module, module: &Module) -> Vec<(Span, SourceInfo)> {
    let contracts: Vec<_> = module
        .bodies
        .iter()
        .filter_map(|body| match hir.nodes()[body.source.hir.0].kind {
            HirKind::Function {
                no_panic: Some(span),
                ..
            } => Some((body, span)),
            _ => None,
        })
        .collect();
    if contracts.is_empty() {
        return vec![];
    }

    let n = module.callees.len();
    let mut blocked = vec![None; n];
    for (id, witness) in module.panic_risks() {
        blocked[id.0] = Some(witness);
    }
    let mut callers = vec![Vec::new(); n];
    let mut pending = vec![0usize; n];
    let mut ready = VecDeque::new();
    for body in &module.bodies {
        let id = body.callee.0;
        if blocked[id].is_some() {
            continue;
        }
        // Exclude hidden ownership operations, allocation and handle lifetimes.
        if let Some(local) = body.locals.iter().find(|l| {
            !(l.ty.integer().is_some()
                || matches!(l.ty, Type::Unit | Type::Bool | Type::Char)
                || matches!(l.ty, Type::Enum(_)) && !module.needs_drop(l.ty))
        }) {
            blocked[id] = Some(local.source);
            continue;
        }
        for block in reachable(body) {
            let term = block.terminator.as_ref().expect("validated terminator");
            if let TerminatorKind::Call {
                callee: CallTarget::Direct(target),
                ..
            } = term.kind
            {
                callers[target.0].push(id);
                pending[id] += 1;
            }
        }
        if pending[id] == 0 {
            ready.push_back(id);
        }
    }
    let mut proven = vec![false; n];
    while let Some(id) = ready.pop_front() {
        proven[id] = true;
        for &caller in &callers[id] {
            pending[caller] -= 1;
            if pending[caller] == 0 {
                ready.push_back(caller);
            }
        }
    }
    contracts
        .into_iter()
        .filter_map(|(body, span)| {
            let id = body.callee.0;
            if proven[id] {
                return None;
            }
            let witness = blocked[id]
                .or_else(|| {
                    reachable(body).find_map(|block| {
                        let term = block.terminator.as_ref()?;
                        match term.kind {
                            TerminatorKind::Call {
                                callee: CallTarget::Direct(target),
                                ..
                            } if !proven[target.0] => Some(term.source),
                            _ => None,
                        }
                    })
                })
                .unwrap_or(body.source);
            Some((span, witness))
        })
        .collect()
}

#[derive(Default)]
struct Effects {
    edges: BTreeMap<Effect, Vec<(Effect, Option<SourceInfo>)>>,
    queue: VecDeque<(Effect, SourceInfo)>,
    known: BTreeMap<Effect, SourceInfo>,
}

impl Effects {
    // Each node enters the work list at most once, including recursive call cycles.
    fn record(&mut self, effect: Effect, source: SourceInfo) {
        if let std::collections::btree_map::Entry::Vacant(entry) = self.known.entry(effect) {
            entry.insert(source);
            self.queue.push_back((effect, source));
        }
    }

    fn link(&mut self, from: Effect, to: Effect, source: Option<SourceInfo>) {
        self.edges.entry(from).or_default().push((to, source));
    }

    fn propagate(&mut self) {
        while let Some((effect, source)) = self.queue.pop_front() {
            for (target, call) in self.edges.remove(&effect).unwrap_or_default() {
                self.record(target, call.unwrap_or(source));
            }
        }
    }

    fn cleanup(
        &mut self,
        module: &Module,
        caller: usize,
        ty: Type,
        source: SourceInfo,
        effect: fn(usize) -> Effect,
    ) {
        let mut pending = vec![ty];
        let mut seen = HashSet::new();
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if ty == Type::File
                || matches!(ty, Type::Enum(id) if id == nova_types::THREAD_HANDLE
                    || nova_types::LockKind::of(id) == Some(nova_types::LockKind::Guard))
            {
                self.record(effect(caller), source);
            } else if let Some(id) = ty.aggregate() {
                if let Some(drop) = module.destructor(id) {
                    self.link(effect(drop.0), effect(caller), Some(source));
                }
                pending.extend(module.structs[&id].fields.iter().map(|field| field.ty));
            } else if let Type::Map(k, v) = ty {
                if let Some((key, value)) = module.map_types(k, v) {
                    pending.extend([key, value]);
                }
            } else if let Type::Array(id) = ty {
                pending.extend(module.array_element(id));
            } else if let Type::Shared(id) = ty {
                pending.extend(module.shared_payload(id));
            }
        }
    }

    // Drop instructions are also emitted for cleared slots and read snapshots.
    // Union the possibly owned slots at joins so a move on just one branch cannot
    // hide cleanup on another. Use the same transfer rules as MIR validation.
    fn collect_cleanup(&mut self, module: &Module, body: &Body, effect: fn(usize) -> Effect) {
        let caller = body.callee.0;
        let signature = &module.callees[caller];
        let tracked = body
            .locals
            .iter()
            .map(|local| module.requires_move(local.ty))
            .collect::<Vec<_>>();
        if !tracked.iter().any(|&owned| owned) {
            return;
        }
        let mut entry = BTreeSet::new();
        for &at in signature
            .take_parameters
            .iter()
            .chain(&signature.change_parameters)
        {
            let local = body.parameters[at];
            if tracked[local.0] {
                entry.insert(local);
            }
        }
        let mut incoming = vec![None; body.blocks.len()];
        incoming[body.entry.0] = Some(entry);
        let mut queue = VecDeque::from([body.entry]);
        let mut linked = BTreeSet::new();
        let mut release = |place: Place, source: SourceInfo| {
            if linked.insert((place.0, source.hir)) {
                self.cleanup(module, caller, body.locals[place.0 .0].ty, source, effect);
            }
        };
        while let Some(block) = queue.pop_front() {
            let mut owned = incoming[block.0].as_ref().unwrap().clone();
            let block = &body.blocks[block.0];
            for statement in &block.statements {
                let StatementKind::Assign(place, value) = &statement.kind;
                let moved = match value {
                    Rvalue::Take(source) => owned.remove(&source.0),
                    _ => false,
                };
                for operand in validate::stored_owners(module, body, value) {
                    // set destroys either the old slot or the rejected input,
                    // even when the array itself escapes the function.
                    if matches!(value, Rvalue::ArraySet(..) | Rvalue::ArrayInsert(..)) {
                        release(operand, statement.source);
                    }
                    owned.remove(&operand.0);
                }
                if let Rvalue::ArrayRetain(root, _) | Rvalue::ArrayRemoveRange(root, ..) = value {
                    release(*root, statement.source);
                }
                if matches!(value, Rvalue::ArrayClear(_)) {
                    release(*place, statement.source);
                    continue;
                }
                if !tracked[place.0 .0] {
                    continue;
                }
                if matches!(
                    value,
                    Rvalue::BuilderClear(_)
                        | Rvalue::BuilderWrite(..)
                        | Rvalue::ArrayFill(..)
                        | Rvalue::ArraySort(..)
                        | Rvalue::ArrayShrink(..)
                        | Rvalue::ArrayReverse(..)
                        | Rvalue::ArrayPush(..)
                        | Rvalue::ArrayReserve(..)
                ) {
                    continue;
                }
                if owned.remove(&place.0) {
                    release(*place, statement.source);
                }
                if validate::dropped_owner(value).is_some() {
                    continue;
                }
                let acquires = match value {
                    Rvalue::Take(_) => moved,
                    Rvalue::Use(_)
                    | Rvalue::Project(..)
                    | Rvalue::EnumPayload(..)
                    | Rvalue::BorrowChange(..) => false,
                    _ => true,
                };
                if acquires {
                    owned.insert(place.0);
                }
            }
            let term = block.terminator.as_ref().expect("validated terminator");
            if let TerminatorKind::Call {
                callee,
                arguments,
                destination,
                ..
            } = &term.kind
            {
                let signature = module.call_signature(callee).expect("validated signature");
                for at in module.owned_argument_transfers(signature) {
                    if let Operand::Place(place) = arguments[at] {
                        owned.remove(&place.0);
                    }
                }
                if tracked[destination.0 .0] && !owned.insert(destination.0) {
                    release(*destination, term.source);
                }
            }
            for next in term.kind.successors() {
                let slot = &mut incoming[next.0];
                let fresh = slot.is_none();
                let set = slot.get_or_insert_with(BTreeSet::new);
                let count = set.len();
                set.extend(owned.iter().copied());
                if fresh || count != set.len() {
                    queue.push_back(next);
                }
            }
        }
    }

    fn collect(&mut self, module: &Module, body: &Body, bodies: &[Option<&Body>]) {
        let caller = body.callee.0;
        let signature = &module.callees[caller];
        let write = |place: Place| Effect::Write(caller, place.0);
        for block in reachable(body) {
            for statement in &block.statements {
                let StatementKind::Assign(dest, value) = &statement.kind;
                let ty = body.locals[dest.0 .0].ty;
                if signature
                    .change_parameters
                    .iter()
                    .any(|&at| body.parameters[at] == dest.0)
                {
                    self.record(write(*dest), statement.source);
                }
                match value {
                    Rvalue::ArrayRetain(root, _) => {
                        self.record(write(*root), statement.source);
                        self.record(Effect::Io(caller), statement.source);
                    }
                    Rvalue::SpanGet(_, crate::SpanIndex::Find { .. }, _)
                    | Rvalue::CollectionFold { .. }
                    | Rvalue::CollectionMap(..)
                    | Rvalue::CollectionPredicate(..)
                    | Rvalue::ForEach(..)
                    | Rvalue::ForeignCall(..)
                    | Rvalue::EnvironmentGet(..)
                    | Rvalue::LocalOffset(..)
                    | Rvalue::Clock(..)
                    | Rvalue::Atomic(..)
                    | Rvalue::ThreadSpawn(..)
                    | Rvalue::ThreadJoin(..)
                    | Rvalue::MutexLock(..)
                    | Rvalue::FilePath(..)
                    | Rvalue::FileOpen(..)
                    | Rvalue::FileClose(..)
                    | Rvalue::FileWrite(..)
                    | Rvalue::FileCursor(..)
                    | Rvalue::FileFlush(..) => {
                        self.record(Effect::Io(caller), statement.source);
                    }
                    Rvalue::RandomFillSecure(buffer, _)
                    | Rvalue::FileRead(_, buffer, _)
                    | Rvalue::Stream(nova_types::StreamOp::Read, Some(buffer), _) => {
                        self.record(Effect::Io(caller), statement.source);
                        if let Operand::Place(root) = buffer {
                            self.record(write(*root), statement.source);
                        }
                    }
                    Rvalue::Stream(..) => self.record(Effect::Io(caller), statement.source),
                    Rvalue::BorrowGuard(root, _, mutable) => {
                        self.record(Effect::Io(caller), statement.source);
                        if *mutable {
                            self.link(write(*dest), write(*root), None);
                        }
                    }
                    Rvalue::MapUpdate(root, ..) => {
                        self.record(write(*root), statement.source);
                        // Removal and replacement can run the stored key destructor even
                        // when the map itself is transferred to the caller.
                        if let Type::Map(k, v) = body.locals[root.0 .0].ty {
                            if let Some((key, _)) = module.map_types(k, v) {
                                self.cleanup(module, caller, key, statement.source, Effect::Io);
                            }
                        }
                    }
                    Rvalue::ArrayRemove(root, ..)
                    | Rvalue::ArrayPop(root, _)
                    | Rvalue::ArrayFill(root, ..)
                    | Rvalue::ArraySort(root)
                    | Rvalue::ArrayReverse(root)
                    | Rvalue::ArrayInsertRange(_, root, _)
                    | Rvalue::ArrayCopyTo(_, root)
                    | Rvalue::ArrayClear(root)
                    | Rvalue::ArrayShrink(root)
                    | Rvalue::ArraySwap(root, ..)
                    | Rvalue::ArrayResize(root, ..)
                    | Rvalue::ArrayInsert(root, ..)
                    | Rvalue::CollectionSearch(
                        Operand::Place(root),
                        _,
                        crate::SearchMode::RemoveFirst,
                        _,
                    )
                    | Rvalue::ArrayRemoveRange(root, ..)
                    | Rvalue::ArraySet(root, ..)
                    | Rvalue::ArrayPush(root, _)
                    | Rvalue::BuilderClear(root)
                    | Rvalue::StringEdit(root, ..)
                    | Rvalue::BuilderInsert(root, ..)
                    | Rvalue::BuilderRemove(root, ..)
                    | Rvalue::BuilderWrite(root, ..)
                    | Rvalue::ArrayReserve(root, _)
                    | Rvalue::WriteSpan(root, ..) => {
                        self.record(write(*root), statement.source);
                    }
                    // Back-propagate writes only through actual references. A copy or
                    // an owned argument must never turn a local update into an effect.
                    Rvalue::BorrowChange(root, _)
                    | Rvalue::BorrowArrayMut(root)
                    | Rvalue::SpanIter(Operand::Place(root))
                    | Rvalue::SpanWindow(Operand::Place(root), ..)
                    | Rvalue::SpanSlice(Operand::Place(root), ..)
                    | Rvalue::SpanSplit(Operand::Place(root), ..)
                    | Rvalue::SpanAt(Operand::Place(root), ..)
                    | Rvalue::SpanGet(Operand::Place(root), ..) => {
                        self.link(write(*dest), write(*root), None);
                    }
                    Rvalue::Use(Operand::Place(root))
                    | Rvalue::Project(Operand::Place(root), _)
                    | Rvalue::EnumPayload(Operand::Place(root), ..)
                        if matches!(ty, Type::Span(_))
                            || nova_types::span_option_payload(ty, &module.sums).is_some()
                            || nova_types::span_pair_element(ty, &module.structs).is_some() =>
                    {
                        self.link(write(*dest), write(*root), None);
                    }
                    _ => {}
                }
            }
            let term = block.terminator.as_ref().expect("validated terminator");
            let TerminatorKind::Call {
                callee,
                arguments,
                destination,
                ..
            } = &term.kind
            else {
                continue;
            };
            let CallTarget::Direct(callee) = callee else {
                self.record(Effect::Io(caller), term.source);
                continue;
            };
            let target = &module.callees[callee.0];
            if target.builtin.is_some() {
                self.record(Effect::Io(caller), term.source);
                continue;
            }
            self.link(Effect::Io(callee.0), Effect::Io(caller), Some(term.source));
            let Some(called) = bodies[callee.0] else {
                // No body means no proof that an external operation is pure.
                self.record(Effect::Io(caller), term.source);
                continue;
            };
            for (at, argument) in arguments.iter().enumerate() {
                let Operand::Place(place) = argument else {
                    continue;
                };
                if target.change_parameters.contains(&at)
                    || matches!(target.parameters[at], Type::Span(_))
                {
                    self.link(
                        Effect::Write(callee.0, called.parameters[at]),
                        write(*place),
                        Some(term.source),
                    );
                }
            }
            if let Some(Operand::Place(origin)) =
                target.span_return_origin().and_then(|at| arguments.get(at))
            {
                self.link(write(*destination), write(*origin), None);
            }
        }
    }
}

pub(super) fn check(hir: &nova_hir::Module, module: &Module) -> Vec<PurityError> {
    let mut pure = vec![];
    let mut bodies = vec![None; module.callees.len()];
    for body in &module.bodies {
        bodies[body.callee.0] = Some(body);
        if let HirKind::Function {
            pure: Some(span), ..
        } = hir.nodes()[body.source.hir.0].kind
        {
            pure.push((body, span));
        }
    }
    if pure.is_empty() {
        return vec![];
    }
    let mut effects = Effects::default();
    let has_cleanup_effects = !module.destructors.is_empty()
        || module.has_file_handles()
        || module.thread_handle_storage().is_some()
        || module.has_locks();
    for body in &module.bodies {
        if has_cleanup_effects {
            effects.collect_cleanup(module, body, Effect::Io);
        }
        effects.collect(module, body, &bodies);
    }
    effects.propagate();
    let mut errors = vec![];
    for (body, declaration) in pure {
        let id = body.callee.0;
        if let Some(&source) = effects.known.get(&Effect::Io(id)) {
            errors.push(PurityError {
                declaration,
                source,
                writes_parameter: false,
            });
        }
        let signature = &module.callees[id];
        for (at, &parameter) in body.parameters.iter().enumerate() {
            if !signature.change_parameters.contains(&at)
                && !matches!(signature.parameters[at], Type::Span(_))
            {
                continue;
            }
            if let Some(&source) = effects.known.get(&Effect::Write(id, parameter)) {
                errors.push(PurityError {
                    declaration,
                    source,
                    writes_parameter: true,
                });
            }
        }
    }
    errors
}
