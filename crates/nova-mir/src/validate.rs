use crate::*;
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Violation {
    InvalidSource,
    InvalidCallee,
    DuplicateDefinition,
    InvalidBody,
    InvalidLocal,
    InvalidType,
    InactivePayload,
    MissingTerminator,
    InvalidTarget,
    InvalidOperator,
    TypeMismatch,
    InvalidArguments,
    UninitializedRead,
    UninitializedField,
    RepeatedFieldInitialization,
    MovedRead,
    BorrowConflict,
    CaptureConflict,
    EscapingSpan,
    ReachableUnreachable,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationError {
    pub body: Option<usize>,
    pub block: Option<BlockId>,
    pub source: Option<SourceInfo>,
    pub violation: Violation,
    pub move_origin: Option<SourceInfo>,
}

/// Independent verification for both lowering output and future MIR transformations.
/// Invariant failures are compiler/API errors, not additional user diagnostics.
pub fn validate(module: &Module) -> Vec<ValidationError> {
    validate_with_stats(module).0
}

/// Span dataflow work across all bodies in one validation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LoanStats {
    /// Reachable blocks processed, including fixed-point revisits.
    pub block_visits: usize,
    /// Maximum simultaneously live span-bearing MIR locals at a program point.
    pub peak_live_views: usize,
}

/// Run the same checks as validate and return per-invocation loan analysis costs.
pub fn validate_with_stats(module: &Module) -> (Vec<ValidationError>, LoanStats) {
    let mut validator = Validator {
        stats: LoanStats::default(),
        module,
        errors: vec![],
        body: None,
        block: None,
        source: None,
    };
    // Finish declaration checks before descending into body/dataflow checks
    // so the two phases do not share one large stack frame in debug builds.
    let definitions = validate_declarations(module, &mut validator);
    validate_bodies(module, &mut validator, definitions);
    (validator.errors, validator.stats)
}

fn validate_declarations(module: &Module, validator: &mut Validator<'_>) -> BTreeSet<usize> {
    if module.enums != module.enums_original
        || module.structs != module.structs_original
        || module.sums != module.sums_original
    {
        validator.report(Violation::InvalidType);
    }
    let mut sum_keys = std::collections::HashSet::new();
    for (&id, key) in &module.sums {
        let names = if key.family == nova_types::SumFamily::Option {
            ["Some", "None"]
        } else {
            ["Success", "Error"]
        };
        let arity = if key.family == nova_types::SumFamily::Option {
            1
        } else {
            2
        };
        let origin_valid = module
            .sum_origins
            .get(&id)
            .is_some_and(|at| module.sources.get(at.hir.0) == Some(at));
        let valid = key.arguments.len() == arity
            && sum_keys.insert(key)
            && origin_valid
            && !module.tuple_ids.contains(&StructId(id.0))
            && module.enums.get(&id).is_some_and(|shape| {
                shape.variants.len() == 2
                    && shape.variants.iter().enumerate().all(|(at, v)| {
                        v.name == names[at]
                            && match key.arguments.get(at) {
                                Some(ty) => {
                                    v.fields.len() == 1
                                        && v.fields[0].ty == *ty
                                        && !v.fields[0].mutable
                                }
                                None => v.fields.is_empty(),
                            }
                    })
            });
        if !valid {
            validator.report(Violation::InvalidType);
        }
    }
    if module.sums.len() > 4096 {
        validator.report(Violation::InvalidType);
    }
    if module.sources.get(module.entry.hir.0) != Some(&module.entry) {
        validator.report(Violation::InvalidSource);
    }
    if let Some((callee, source)) = &module.entry_main {
        if source.span.file() != module.entry.span.file()
            || module.sources.get(source.hir.0) != Some(source)
            || !module.callees.contains(callee)
            || !module.bodies.iter().any(|body| {
                body.source == *source && module.callees.get(body.callee.0) == Some(callee)
            })
        {
            validator.report(Violation::InvalidCallee);
        }
    }
    for function in module.foreign_functions() {
        if function
            .parameters
            .iter()
            .enumerate()
            .any(|(index, ty)| (*ty == Type::Function) != function.callbacks.contains_key(&index))
        {
            validator.report(Violation::InvalidArguments);
        }
        for (&index, callback) in &function.callbacks {
            let target = callback
                .symbol
                .as_ref()
                .and_then(|name| module.foreign_exports.get(name))
                .and_then(|id| module.callees.get(id.0));
            if index >= function.parameters.len()
                || !target.is_some_and(|callee| {
                    callee.parameters == callback.parameters
                        && callee.return_type == callback.result
                        && callee.take_parameters.is_empty()
                        && callee.change_parameters.is_empty()
                })
            {
                validator.report(Violation::InvalidCallee);
            }
        }
    }
    if module.callees != module.callee_provenance {
        validator.report(Violation::InvalidCallee);
    }
    for (&id, shape) in &module.structs {
        let destructor = module.destructor(id);
        if shape.user_drop != destructor.is_some()
            || destructor.is_some_and(|callee| {
                !module.callees.get(callee.0).is_some_and(|signature| {
                    signature.parameters == [Type::Struct(id)]
                        && signature.change_parameters == [0]
                        && signature.return_type == Type::Unit
                })
            })
        {
            validator.report(Violation::InvalidCallee);
        }
    }
    let body_ids = module
        .bodies
        .iter()
        .map(|b| b.callee.0)
        .collect::<BTreeSet<_>>();
    if module
        .named_bodies
        .keys()
        .chain(module.loop_bodies.keys())
        .chain(module.exists_bodies.keys())
        .chain(module.method_bodies.keys())
        .chain(module.ownership_bodies.keys())
        .chain(module.indirect_call_bodies.keys())
        .chain(module.foreign_bodies.keys())
        .any(|id| !body_ids.contains(id))
    {
        validator.report(Violation::InvalidBody);
    }
    let mut definitions = module.structs.keys().map(|s| s.0).collect::<BTreeSet<_>>();
    for (index, source) in module.sources.iter().enumerate() {
        if source.hir.0 != index {
            validator.report(Violation::InvalidSource);
        }
    }
    for (&callee, original) in &module.nested_bodies {
        if module
            .bodies
            .iter()
            .filter(|b| b.callee.0 == callee)
            .count()
            != 1
            || !module.bodies.iter().any(|b| b == original)
        {
            validator.report(Violation::InvalidBody);
        }
    }
    for callee in &module.callees {
        if !definitions.insert(callee.definition.0) {
            validator.report(Violation::DuplicateDefinition);
        }
        if !value_type(callee.return_type, module)
            || (callee.return_type.span_element().is_some()
                && callee.span_return_origin().is_none())
            || nova_types::span_pair_element(callee.return_type, &module.structs).is_some()
            || callee.parameters.iter().any(|&ty| {
                !value_type(ty, module)
                    || nova_types::span_pair_element(ty, &module.structs).is_some()
            })
        {
            validator.report(Violation::InvalidType);
        }
        if let Some(builtin) = callee.builtin {
            let valid = match builtin {
                crate::Builtin::Print => {
                    callee.name == "print"
                        && callee.parameters == [Type::String]
                        && callee.return_type == Type::Unit
                }
                crate::Builtin::Assert => {
                    callee.name == "assert"
                        && callee.parameters == [Type::Bool]
                        && callee.return_type == Type::Unit
                }
                crate::Builtin::Output if callee.name == "flush" => {
                    callee.parameters.is_empty() && callee.return_type == Type::Unit
                }
                crate::Builtin::Output => {
                    matches!(
                        callee.name.as_str(),
                        "print" | "println" | "eprint" | "eprintln" | "panicMessage" | "panic"
                    ) && callee.parameters == [Type::String]
                        && callee.return_type == Type::Unit
                }
                crate::Builtin::Args => {
                    callee.name == "args"
                        && callee.parameters.is_empty()
                        && matches!(callee.return_type, Type::Array(id) if module.array_element(id) == Some(Type::String))
                }
            };
            if !valid || !callee.take_parameters.is_empty() || !callee.change_parameters.is_empty()
            {
                validator.report(Violation::InvalidCallee);
            }
        }
    }
    definitions
}

fn validate_bodies(
    module: &Module,
    validator: &mut Validator<'_>,
    mut definitions: BTreeSet<usize>,
) {
    let mut owners = vec![0usize; module.callees.len()];
    for (index, body) in module.bodies.iter().enumerate() {
        validator.body = Some(index);
        validator.block = None;
        validator.source = Some(body.source);
        validator.check_source(body, body.source);
        let Some(callee) = module.callees.get(body.callee.0) else {
            validator.report(Violation::InvalidCallee);
            continue;
        };
        if let Some(owner) = module.method_owners.get(&callee.definition.0) {
            if callee.parameters.first() != Some(&Type::Struct(*owner))
                || !module.structs.contains_key(owner)
                || module.method_bodies.get(&body.callee.0) != Some(body)
            {
                validator.report(Violation::InvalidBody);
            }
        }
        let actual_entry = callee.builtin.is_none()
            && !module.method_owners.contains_key(&callee.definition.0)
            && callee.name == "main"
            && body.source.span.file() == module.entry.span.file();
        let certified_entry = module
            .entry_main
            .as_ref()
            .is_some_and(|(original, source)| original == callee && *source == body.source);
        if actual_entry != certified_entry {
            validator.report(Violation::InvalidCallee);
        }
        owners[body.callee.0] += 1;
        if callee.builtin.is_some() || body.entry.0 >= body.blocks.len() {
            validator.report(Violation::InvalidBody);
        }
        if body.parameters.len() != callee.parameters.len() {
            validator.report(Violation::InvalidArguments);
        }
        let mut parameters = BTreeSet::new();
        for (position, parameter) in body.parameters.iter().enumerate() {
            if !parameters.insert(parameter.0) {
                validator.report(Violation::InvalidLocal);
            }
            match body.locals.get(parameter.0) {
                Some(local)
                    if local.definition.is_some()
                        && callee.parameters.get(position) == Some(&local.ty) => {}
                _ => validator.report(Violation::InvalidLocal),
            }
        }
        for (index, local) in body.locals.iter().enumerate() {
            validator.source = Some(local.source);
            validator.check_local_source(body, LocalId(index), local);
            if !value_type(local.ty, module) {
                validator.report(Violation::InvalidType);
            }
            if let Some(def) = local.definition {
                if !definitions.insert(def.0) {
                    validator.report(Violation::DuplicateDefinition);
                }
            }
        }
        validator.check_tries(body);
        validator.check_named_calls(body);
        validator.check_named_constructors(body);
        if module
            .loop_bodies
            .get(&body.callee.0)
            .is_some_and(|original| original != body)
        {
            validator.report(Violation::InvalidBody);
        }
        if module
            .exists_bodies
            .get(&body.callee.0)
            .is_some_and(|original| original != body)
        {
            validator.report(Violation::InvalidBody);
        }
        if module
            .foreign_bodies
            .get(&body.callee.0)
            .is_some_and(|original| original != body)
        {
            validator.report(Violation::InvalidBody);
        }
        let change_references = body.change_references();
        if module
            .indirect_call_bodies
            .get(&body.callee.0)
            .is_some_and(|original| original != body)
        {
            validator.report(Violation::InvalidBody);
        }
        if let Some(original) = module.ownership_bodies.get(&body.callee.0) {
            if original != body {
                validator.report(Violation::InvalidBody);
            }
        } else if !callee.change_parameters.is_empty()
            || !change_references.is_empty()
            || body
                .locals
                .iter()
                .any(|local| module.needs_drop(local.ty) || local.ty.span_element().is_some())
        {
            validator.report(Violation::InvalidBody);
        }
        for (block_index, block) in body.blocks.iter().enumerate() {
            validator.block = Some(BlockId(block_index));
            for statement in &block.statements {
                validator.check_statement(body, statement);
            }
            let Some(terminator) = &block.terminator else {
                validator.source = Some(body.source);
                validator.report(Violation::MissingTerminator);
                continue;
            };
            validator.source = Some(terminator.source);
            validator.check_source(body, terminator.source);
            for target in terminator.kind.successors() {
                if target.0 >= body.blocks.len() {
                    validator.report(Violation::InvalidTarget);
                }
            }
            match &terminator.kind {
                TerminatorKind::Try { snapshot, .. } => {
                    let actual = validator.place_type(body, *snapshot);
                    if !matches!(actual, Some(Type::Enum(e)) if module.sums.get(&e)
                        .is_some_and(|k| k.family == nova_types::SumFamily::Result))
                        || !module
                            .try_certificates
                            .contains_key(&(body.callee.0, terminator.source.hir.0))
                    {
                        validator.report(Violation::InvalidType);
                    }
                }
                TerminatorKind::Match { scrutinee, arms } => {
                    let actual = validator.operand_type(body, scrutinee);
                    let patterns = arms.iter().map(|(p, _)| *p).collect::<Vec<_>>();
                    if !module
                        .match_provenance
                        .get(&terminator.source.hir.0)
                        .is_some_and(|(t, p)| Some(*t) == actual && p == &patterns)
                    {
                        validator.report(Violation::InvalidSource);
                    }
                    let domain = match actual {
                        Some(Type::Bool) => 2,
                        Some(Type::Enum(e)) => module.enums.get(&e).map_or(0, |s| s.variants.len()),
                        _ => 0,
                    };
                    let mut covered = vec![false; domain];
                    for (p, _) in arms {
                        match p {
                            nova_typecheck::MatchPattern::Wildcard => {
                                if covered.iter().all(|b| *b) {
                                    validator.report(Violation::InvalidArguments);
                                }
                                covered.fill(true);
                            }
                            nova_typecheck::MatchPattern::Bool(b) if actual == Some(Type::Bool) => {
                                if covered[usize::from(*b)] {
                                    validator.report(Violation::InvalidArguments);
                                }
                                covered[usize::from(*b)] = true;
                            }
                            nova_typecheck::MatchPattern::Variant(v)
                                if actual == Some(Type::Enum(v.enumeration))
                                    && v.index < domain =>
                            {
                                if covered[v.index] {
                                    validator.report(Violation::InvalidArguments);
                                }
                                covered[v.index] = true;
                            }
                            _ => validator.report(Violation::InvalidType),
                        }
                    }
                    if domain == 0 || !covered.iter().all(|b| *b) {
                        validator.report(Violation::InvalidArguments);
                    }
                }
                TerminatorKind::Branch { condition, .. } => {
                    let ty = validator.operand_type(body, condition);
                    validator.same_type(Some(Type::Bool), ty);
                }
                TerminatorKind::Return(operand) => {
                    let ty = validator.operand_type(body, operand);
                    validator.same_type(Some(callee.return_type), ty);
                }
                TerminatorKind::Call {
                    callee,
                    arguments,
                    destination,
                    ..
                } => validator.check_call_types(
                    body,
                    callee,
                    arguments,
                    *destination,
                    &change_references,
                ),
                TerminatorKind::SumPanic { expected, message } => {
                    if module.binder_provenance.get(&terminator.source.hir.0)
                        != Some(&(*expected, 0))
                        || message.as_ref().is_some_and(|op| {
                            validator.operand_type(body, op) != Some(Type::String)
                        })
                        || !module.sums.contains_key(&expected.enumeration)
                        || !module.nested_bodies.contains_key(&body.callee.0)
                    {
                        validator.report(Violation::InvalidType);
                    }
                }
                TerminatorKind::Goto(_) | TerminatorKind::Unreachable => {}
            }
        }
        validator.check_initialization(body);
        validator.check_enum_proofs(body);
    }
    validator.body = None;
    validator.block = None;
    validator.source = None;
    for (index, callee) in module.callees.iter().enumerate() {
        if owners[index] != usize::from(callee.builtin.is_none()) {
            validator.report(Violation::InvalidBody);
        }
    }
}

fn value_type(mut ty: Type, module: &Module) -> bool {
    if let Some(element) = ty.span_element() {
        let Some(element) = module.array_element(element) else {
            return false;
        };
        if !nova_types::supports_span_element(element, matches!(ty, Type::Span(_)), &module.structs)
        {
            return false;
        }
        ty = element;
    }
    let mut remaining =
        module.map_types.len() + module.array_elements.len() + module.shared_payloads.len();
    while let Type::Array(element)
    | Type::Shared(element)
    | Type::Weak(element)
    | Type::Map(_, element) = ty
    {
        let inner = if let Type::Map(k, v) = ty {
            module
                .map_types(k, v)
                .filter(|(key, value)| (key.map_key() || matches!(key, Type::Struct(id) if module.map_key_methods.contains_key(id))) && *value != Type::Unit)
                .map(|(_, value)| value)
        } else if matches!(ty, Type::Array(_)) {
            module.array_element(element)
        } else {
            module.shared_payload(element)
        };
        let Some(element) = inner else {
            return false;
        };
        if remaining == 0 {
            return false;
        }
        remaining -= 1;
        ty = element;
    }
    ty.numeric()
        || matches!(ty, Type::FunctionPointer(id) if module.pointer_signature(id).is_some())
        || matches!(ty, Type::RawPointer { pointee, .. } if module.pointer_pointees.contains(&pointee))
        || matches!(
            ty,
            Type::Unit | Type::Bool | Type::Char | Type::String | Type::StringBuilder | Type::File
        )
        || ty.aggregate().is_some_and(|id| {
            module.aggregate_type(id) == ty
                && module.structs.get(&id).is_some_and(|s| s.layout.is_some())
        })
}
fn try_statement(module: &Module, body: &Body, statement: &Statement) -> bool {
    module
        .try_certificates
        .get(&(body.callee.0, statement.source.hir.0))
        .is_some_and(|c| {
            c.success_read == *statement || c.error_body.statements.contains(statement)
        })
}
struct Validator<'a> {
    stats: LoanStats,
    module: &'a Module,
    errors: Vec<ValidationError>,
    body: Option<usize>,
    block: Option<BlockId>,
    source: Option<SourceInfo>,
}
impl Validator<'_> {
    fn valid_io_result(&self, result: nova_types::EnumId, success: Type) -> bool {
        self.module.sums.get(&result).is_some_and(|key| {
            key.family == nova_types::SumFamily::Result
                && key.arguments == [success, Type::Enum(nova_types::IO_ERROR)]
        })
    }

    fn valid_thread_result(&self, result: nova_types::EnumId, success: Type) -> bool {
        self.module.sums.get(&result).is_some_and(|key| {
            key.family == nova_types::SumFamily::Result
                && key.arguments == [success, Type::Enum(nova_types::THREAD_ERROR)]
        })
    }

    fn valid_predicate(&mut self, body: &Body, receiver: Option<Type>, callback: &Operand) -> bool {
        match (receiver, self.operand_type(body, callback)) {
            (
                Some(Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)),
                Some(Type::FunctionPointer(sig)),
            ) => self
                .module
                .array_element(id)
                .zip(self.module.pointer_signature(sig))
                .is_some_and(|(item, s)| {
                    s.parameters == [item]
                        && s.take_parameters.is_empty()
                        && s.change_parameters.is_empty()
                        && s.return_type == Type::Bool
                }),
            _ => false,
        }
    }
    fn byte_span(&mut self, body: &Body, value: &Operand, mutable: bool) -> bool {
        let element = match self.operand_type(body, value) {
            Some(Type::Span(element)) if mutable => element,
            Some(Type::ReadOnlySpan(element)) if !mutable => element,
            _ => return false,
        };
        self.module.array_element(element) == Some(Type::UInt8)
    }

    fn check_call_types(
        &mut self,
        body: &Body,
        callee: &CallTarget,
        arguments: &[Operand],
        destination: Place,
        change_references: &BTreeSet<LocalId>,
    ) {
        let destination_type = self.place_type(body, destination);
        let Some(signature) = self.module.call_signature(callee) else {
            self.report(Violation::InvalidCallee);
            return;
        };
        match callee {
            CallTarget::Direct(callee) => {
                if self
                    .module
                    .destructors
                    .values()
                    .any(|destructor| destructor == callee)
                {
                    self.report(Violation::InvalidCallee);
                }
            }
            CallTarget::Indirect { pointer, signature } => {
                let actual = self.place_type(body, *pointer);
                self.same_type(Some(Type::FunctionPointer(*signature)), actual);
                if !self
                    .module
                    .indirect_call_bodies
                    .contains_key(&body.callee.0)
                    || change_references.contains(&pointer.0)
                {
                    self.report(Violation::InvalidCallee);
                }
            }
        }
        self.same_type(Some(signature.return_type), destination_type);
        if arguments.len() != signature.parameters.len() {
            self.report(Violation::InvalidArguments);
        }
        for (index, argument) in arguments.iter().enumerate() {
            let actual = self.operand_type(body, argument);
            self.same_type(signature.parameters.get(index).copied(), actual);
            let borrows =
                matches!(argument, Operand::Place(place) if change_references.contains(&place.0));
            if borrows != signature.change_parameters.contains(&index) {
                self.report(Violation::InvalidArguments);
            }
        }
        let mut transferred = BTreeSet::new();
        for index in self.module.owned_argument_transfers(signature) {
            if !matches!(arguments.get(index), Some(Operand::Place(place))
                if transferred.insert(place.0) && body.locals.get(place.0.0)
                    .is_some_and(|local| local.definition.is_none()))
            {
                self.report(Violation::InvalidArguments);
            }
        }
    }

    fn take_payload_type(
        &mut self,
        body: &Body,
        root: Place,
        path: &[(nova_types::VariantId, usize)],
    ) -> Option<Type> {
        let mut ty = self.place_type(body, root);
        if !body
            .locals
            .get(root.0 .0)
            .is_some_and(|local| local.definition.is_none())
            || path.is_empty()
            || path.len() > 128
            || !ty.is_some_and(|ty| self.module.requires_move(ty))
        {
            self.report(Violation::InvalidArguments);
            return None;
        }
        for (variant, index) in path {
            self.same_type(Some(Type::Enum(variant.enumeration)), ty);
            ty = self
                .module
                .enums
                .get(&variant.enumeration)
                .and_then(|schema| schema.variants.get(variant.index))
                .and_then(|variant| variant.fields.get(*index))
                .map(|field| field.ty);
        }
        if !ty.is_some_and(|ty| self.module.needs_drop(ty)) {
            self.report(Violation::InvalidType);
        }
        ty
    }

    fn report(&mut self, violation: Violation) {
        self.errors.push(ValidationError {
            body: self.body,
            block: self.block,
            source: self.source,
            violation,
            move_origin: None,
        });
    }
    fn check_source(&mut self, body: &Body, info: SourceInfo) {
        if self.module.sources.get(info.hir.0) != Some(&info)
            || (self
                .module
                .default_sources
                .get(&(body.callee.0, info.hir.0))
                != Some(&info)
                && (info.span.file() != body.source.span.file()
                    || info.span.start() < body.source.span.start()
                    || info.span.end() > body.source.span.end()))
        {
            self.report(Violation::InvalidSource);
        }
    }
    fn check_statement(&mut self, body: &Body, statement: &Statement) {
        let module = self.module;
        self.source = Some(statement.source);
        self.check_source(body, statement.source);
        let StatementKind::Assign(place, value) = &statement.kind;
        let expected = self.place_type(body, *place);
        let mut transferred = BTreeSet::new();
        for operand in stored_owners(module, body, value) {
            if operand == *place
                || body.locals[operand.0 .0].definition.is_some()
                || !transferred.insert(operand.0)
            {
                self.report(Violation::InvalidArguments);
            }
        }
        if dropped_owner(value).is_some_and(|source| source != *place)
            || matches!(value, Rvalue::ArrayFill(source,_)|Rvalue::ArraySort(source) | Rvalue::ArrayReverse(source)|Rvalue::WriteSpan(source, _, _) if source != place)
        {
            self.report(Violation::InvalidLocal);
        }
        if let Rvalue::Update(Operand::Place(root), _, _)
        | Rvalue::ArrayUpdate(root, _, _)
        | Rvalue::ArrayUpdatePath(root, _, _)
        | Rvalue::UpdatePlace(root, _, _)
        | Rvalue::ArrayPush(root, _)
        | Rvalue::BuilderClear(root)
        | Rvalue::BuilderWrite(root, ..)
        | Rvalue::ArrayClear(root)
        | Rvalue::ArrayShrink(root)
        | Rvalue::ArrayReserve(root, _) = value
        {
            if *root != *place
                || !body
                    .locals
                    .get(root.0 .0)
                    .and_then(|l| l.definition)
                    .is_some_and(|d| module.mutable_definitions.contains(&d.0))
            {
                self.report(Violation::InvalidLocal);
            }
        }
        if let Rvalue::StringEdit(root, ..)
        | Rvalue::BuilderInsert(root, ..)
        | Rvalue::BuilderRemove(root, ..)
        | Rvalue::MapUpdate(root, ..)
        | Rvalue::ArrayRemove(root, ..)
        | Rvalue::ArrayPop(root, _) = value
        {
            if !body
                .locals
                .get(root.0 .0)
                .and_then(|local| local.definition)
                .is_some_and(|def| module.mutable_definitions.contains(&def.0))
            {
                self.report(Violation::InvalidLocal);
            }
        }
        let key = statement.source.hir.0;
        match value {
            Rvalue::Enum(v, _)
                if module.variant_provenance.get(&key) != Some(v)
                    && module.safe_none.get(&key) != Some(v)
                    && !try_statement(module, body, statement) =>
            {
                self.report(Violation::InvalidSource);
            }
            Rvalue::EnumPayload(_, v, at)
                if module.binder_provenance.get(&key) != Some(&(*v, *at))
                    && !try_statement(module, body, statement) =>
            {
                self.report(Violation::InvalidSource);
            }
            Rvalue::TakePayload(..)
                if module.nested_bodies.get(&body.callee.0) != Some(body)
                    && !try_statement(module, body, statement) =>
            {
                self.report(Violation::InvalidSource);
            }
            Rvalue::ForeignCall(site, _)
                if *site != statement.source.hir
                    || !module.foreign_bodies.contains_key(&body.callee.0) =>
            {
                self.report(Violation::InvalidSource)
            }
            Rvalue::Aggregate(id, _) if module.constructor_provenance.get(&key) != Some(id) => {
                self.report(Violation::InvalidSource)
            }
            Rvalue::Project(_, field) if module.projection_provenance.get(&key) != Some(field) => {
                self.report(Violation::InvalidSource)
            }
            Rvalue::Update(Operand::Place(root), path, _)
                if !module
                    .mutation_provenance
                    .get(&key)
                    .is_some_and(|(def, original)| {
                        body.locals
                            .get(root.0 .0)
                            .is_some_and(|l| l.definition == Some(*def))
                            && original == path
                    }) =>
            {
                self.report(Violation::InvalidSource);
            }
            _ => {}
        }
        // Constant validation has its own work list and does not need the
        // large debug stack frame for computed operations.
        let actual = match value {
            Rvalue::Use(operand) => self.operand_type(body, operand),
            _ => self.operation_type(body, value),
        };
        self.same_type(expected, actual);
    }

    fn check_local_source(&mut self, body: &Body, id: LocalId, local: &Local) {
        let field = self
            .module
            .initializer_slots
            .get(&body.callee.0)
            .and_then(|(owner, slots)| {
                let field = slots.binary_search_by_key(&id, |slot| slot.0).ok()?;
                self.module.structs.get(owner)?.fields.get(field)
            });
        if let Some(field) = field {
            // Initializer slots point at the field declaration outside the function body.
            if local.definition.is_some()
                || local.ty != field.ty
                || self.module.sources.get(local.source.hir.0) != Some(&local.source)
                || local.source.span.file() != body.source.span.file()
            {
                self.report(Violation::InvalidSource);
            }
        } else {
            self.check_source(body, local.source);
        }
    }
    fn place_type(&mut self, body: &Body, place: Place) -> Option<Type> {
        match body.locals.get(place.0 .0) {
            Some(local) => Some(local.ty),
            None => {
                self.report(Violation::InvalidLocal);
                None
            }
        }
    }
    fn operand_type(&mut self, body: &Body, operand: &Operand) -> Option<Type> {
        match operand {
            Operand::Place(place) => self.place_type(body, *place),
            Operand::Constant(constant) => {
                let mut work = vec![(constant, constant.ty(), 0usize)];
                let mut count = 0;
                while let Some((v, expected, depth)) = work.pop() {
                    count += 1;
                    if depth > 128 || count > 65_537 {
                        self.report(Violation::InvalidType);
                        break;
                    }
                    if v.ty() != expected {
                        self.report(Violation::TypeMismatch);
                    }
                    if let Constant::Enum(variant, fields) = v {
                        if let Some(shape) = self
                            .module
                            .enums
                            .get(&variant.enumeration)
                            .and_then(|s| s.variants.get(variant.index))
                        {
                            if fields.len() != shape.fields.len() {
                                self.report(Violation::InvalidArguments);
                            }
                            work.extend(
                                fields
                                    .iter()
                                    .zip(&shape.fields)
                                    .map(|(v, f)| (v, f.ty, depth + 1)),
                            );
                        } else {
                            self.report(Violation::InvalidType);
                        }
                    }
                    if let Constant::Struct(id, fields) | Constant::Tuple(id, fields) = v {
                        if v.ty() != self.module.aggregate_type(*id) {
                            self.report(Violation::InvalidType);
                        }
                        if let Some(shape) = self.module.structs.get(id) {
                            if fields.len() != shape.fields.len() {
                                self.report(Violation::InvalidArguments);
                            }
                            work.extend(
                                fields
                                    .iter()
                                    .zip(&shape.fields)
                                    .map(|(v, f)| (v, f.ty, depth + 1)),
                            );
                        } else {
                            self.report(Violation::InvalidType);
                        }
                    }
                }
                Some(constant.ty())
            }
        }
    }
    fn same_type(&mut self, expected: Option<Type>, actual: Option<Type>) {
        if let (Some(expected), Some(actual)) = (expected, actual) {
            if expected != actual {
                self.report(Violation::TypeMismatch);
            }
        }
    }
    fn indexed_type(
        &mut self,
        body: &Body,
        receiver: Option<Type>,
        index: &Operand,
    ) -> Option<Type> {
        if self
            .operand_type(body, index)
            .and_then(Type::integer)
            .is_none()
        {
            self.report(Violation::InvalidType);
        }
        let element = match receiver {
            Some(Type::Array(element)) => self.module.array_element(element),
            Some(t @ Type::Tuple(_)) => self.module.fixed_array(t).map(|(element, _)| element),
            _ => None,
        }
        .filter(|ty| {
            nova_types::is_copy_value(*ty, &self.module.structs) || self.module.needs_drop(*ty)
        });
        if element.is_none() {
            self.report(Violation::InvalidType);
        }
        element
    }

    fn mutable_field_type(&mut self, receiver: Option<Type>, field: FieldId) -> Option<Type> {
        let aggregate = self.module.aggregate_type(field.structure);
        if matches!(aggregate, Type::Enum(_)) {
            self.report(Violation::InvalidType);
        }
        self.same_type(Some(aggregate), receiver);
        match self
            .module
            .structs
            .get(&field.structure)
            .and_then(|s| s.fields.get(field.index))
        {
            Some(field) => {
                if !field.mutable {
                    self.report(Violation::InvalidLocal);
                }
                Some(field.ty)
            }
            None => {
                self.report(Violation::InvalidType);
                None
            }
        }
    }

    fn projected_place_type(
        &mut self,
        body: &Body,
        mut ty: Option<Type>,
        path: &[PlaceProjection],
    ) -> (Option<Type>, usize) {
        let mut indices = 0;
        if path.len() > self.module.sources.len() {
            self.report(Violation::InvalidArguments);
            return (None, indices);
        }
        for step in path {
            ty = match step {
                PlaceProjection::Field(field, source) => {
                    self.check_source(body, *source);
                    if self.module.projection_provenance.get(&source.hir.0) != Some(field) {
                        self.report(Violation::InvalidSource);
                    }
                    self.mutable_field_type(ty, *field)
                }
                PlaceProjection::Index(index, source) => {
                    self.check_source(body, *source);
                    indices += 1;
                    self.indexed_type(body, ty, index)
                }
            };
        }
        (ty, indices)
    }

    fn operation_type(&mut self, body: &Body, value: &Rvalue) -> Option<Type> {
        match value {
            Rvalue::Extremum { left, right, .. } | Rvalue::Clamp(left, right, _) => {
                let ty = self.operand_type(body, left);
                if !ty.is_some_and(Type::numeric)
                    || self.operand_type(body, right) != ty
                    || matches!(value,Rvalue::Clamp(_,_,upper) if self.operand_type(body,upper)!=ty)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                ty
            }
            Rvalue::Sign(input) => {
                let ty = self.operand_type(body, input);
                if ty.and_then(Type::integer).is_none() && ty.and_then(Type::float).is_none() {
                    self.report(Violation::InvalidType);
                    return None;
                }
                ty
            }
            Rvalue::IntegerAbs(input)
            | Rvalue::BitCount(input, _)
            | Rvalue::SwapBytes(input)
            | Rvalue::Rotate { value: input, .. } => {
                let ty = self.operand_type(body, input);
                if ty.and_then(Type::integer).is_none()
                    || matches!(value,Rvalue::Rotate{amount,..} if self.operand_type(body,amount)!=Some(Type::UInt64))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                if matches!(value, Rvalue::IntegerAbs(_)) {
                    ty.and_then(Type::integer).map(|kind| kind.unsigned().ty())
                } else if matches!(value, Rvalue::BitCount(..)) {
                    Some(Type::UInt64)
                } else {
                    ty
                }
            }
            Rvalue::IntegerChecked(op, left, right, _)
            | Rvalue::IntegerSaturating(op, left, right)
            | Rvalue::IntegerWrapping(op, left, right) => {
                let ty = self.operand_type(body, left);
                let other = self.operand_type(body, right);
                let valid_op = matches!(op, Symbol::Plus | Symbol::Minus | Symbol::Star)
                    || matches!(value, Rvalue::IntegerChecked(Symbol::Slash, ..));
                if !valid_op || ty.and_then(Type::integer).is_none() || ty != other {
                    self.report(Violation::InvalidType);
                    return None;
                }
                if let Rvalue::IntegerChecked(_, _, _, option) = value {
                    if !self.module.sums.get(option).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Option
                            && key.arguments == [ty.unwrap()]
                    }) {
                        self.report(Violation::InvalidType);
                        return None;
                    }
                    Some(Type::Enum(*option))
                } else {
                    ty
                }
            }
            Rvalue::FloatMath(left, right, op) => {
                let ty = self.operand_type(body, left);
                if ty.and_then(Type::float).is_none()
                    || right.is_some() != op.binary()
                    || right
                        .as_ref()
                        .is_some_and(|r| self.operand_type(body, r) != ty)
                {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::FloatRound(op, _)
            | Rvalue::FloatIsFinite(op)
            | Rvalue::FloatAbs(op)
            | Rvalue::FloatIsNan(op)
            | Rvalue::FloatIsInfinite(op) => {
                let ty = self.operand_type(body, op);
                if ty.and_then(Type::float).is_none() {
                    self.report(Violation::InvalidType);
                    return None;
                }
                if matches!(value, Rvalue::FloatAbs(_) | Rvalue::FloatRound(_, _)) {
                    ty
                } else {
                    Some(Type::Bool)
                }
            }
            Rvalue::CharIsAscii(op) => {
                if self.operand_type(body, op) != Some(Type::Char) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Bool)
            }
            Rvalue::SumIsVariant(op, variant) => {
                if self.operand_type(body, op) != Some(Type::Enum(variant.enumeration))
                    || !self.module.sums.contains_key(&variant.enumeration)
                    || variant.index >= 2
                {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Bool)
            }
            Rvalue::StringReplace(text, pattern, replacement, _) => {
                if [text, pattern, replacement]
                    .into_iter()
                    .any(|op| self.operand_type(body, op) != Some(Type::String))
                {
                    self.report(Violation::InvalidType);
                }
                Some(Type::String)
            }
            Rvalue::StringFormat(separator, fields, _) | Rvalue::StringJoin(separator, fields) => {
                if self.operand_type(body, separator) != Some(Type::String)
                    || !matches!(self.operand_type(body,fields),Some(Type::Array(element)) if self.module.array_element(element)==Some(Type::String))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                if let Rvalue::StringFormat(_, _, result) = value {
                    if !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments == [Type::String, Type::UInt64]
                    }) {
                        self.report(Violation::InvalidType);
                        return None;
                    }
                    Some(Type::Enum(*result))
                } else {
                    Some(Type::String)
                }
            }
            Rvalue::StringPad(text, width, fill, _) => {
                if self.operand_type(body, text) != Some(Type::String)
                    || self.operand_type(body, width) != Some(Type::UInt64)
                    || self.operand_type(body, fill) != Some(Type::Char)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::String)
            }
            Rvalue::StringRepeat(text, count) => {
                if self.operand_type(body, text) != Some(Type::String)
                    || self.operand_type(body, count) != Some(Type::UInt64)
                {
                    self.report(Violation::InvalidType);
                }
                Some(Type::String)
            }
            Rvalue::StringTransform(op, _) => {
                if self.operand_type(body, op) != Some(Type::String) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::String)
            }
            Rvalue::StringSplit(op, separator, element) => {
                if self.operand_type(body, op) != Some(Type::String)
                    || separator
                        .as_ref()
                        .is_some_and(|sep| self.operand_type(body, sep) != Some(Type::String))
                    || self.module.array_element(*element) != Some(Type::String)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Array(*element))
            }
            Rvalue::StringIsValidUtf8(bytes) => {
                if !matches!(self.operand_type(body,bytes),Some(Type::Array(element)) if self.module.array_element(element)==Some(Type::UInt8))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Bool)
            }
            Rvalue::StringToUtf8(op, element) | Rvalue::StringChars(op, element) => {
                let expected = if matches!(value, Rvalue::StringToUtf8(..)) {
                    Type::UInt8
                } else {
                    Type::Char
                };
                if self.operand_type(body, op) != Some(Type::String)
                    || self.module.array_element(*element) != Some(expected)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Array(*element))
            }
            Rvalue::StringScalarLength(op)
            | Rvalue::StringGraphemeLength(op)
            | Rvalue::StringByteLength(op)
            | Rvalue::StringIsBlank(op)
            | Rvalue::StringIsEmpty(op) => {
                if self.operand_type(body, op) != Some(Type::String) {
                    self.report(Violation::InvalidType);
                }
                Some(
                    if matches!(value, Rvalue::StringIsBlank(_) | Rvalue::StringIsEmpty(_)) {
                        Type::Bool
                    } else {
                        Type::UInt64
                    },
                )
            }
            Rvalue::StringCount(text, pattern)
            | Rvalue::StringSplitOnce(text, pattern, _)
            | Rvalue::StringIndex(text, pattern, ..)
            | Rvalue::StringSearch(text, pattern, _) => {
                if self.operand_type(body, text) != Some(Type::String)
                    || self.operand_type(body, pattern) != Some(Type::String)
                {
                    self.report(Violation::InvalidType);
                }
                match value {
                    Rvalue::StringCount(..) => Some(Type::UInt64),
                    Rvalue::StringSplitOnce(_, _, option) => {
                        let valid = self.module.sums.get(option).is_some_and(|key| {
                            let [Type::Tuple(pair)] = key.arguments.as_slice() else {
                                return false;
                            };
                            key.family == nova_types::SumFamily::Option
                                && self.module.tuple_ids.contains(pair)
                                && self.module.structs.get(pair).is_some_and(|shape| {
                                    shape
                                        .fields
                                        .iter()
                                        .map(|f| f.ty)
                                        .eq([Type::String, Type::String])
                                })
                        });
                        if !valid {
                            self.report(Violation::InvalidType);
                            return None;
                        }
                        Some(Type::Enum(*option))
                    }
                    Rvalue::StringIndex(_, _, _, option) => {
                        if !self.module.sums.get(option).is_some_and(|key| {
                            key.family == nova_types::SumFamily::Option
                                && key.arguments == [Type::UInt64]
                        }) {
                            self.report(Violation::InvalidType);
                            return None;
                        }
                        Some(Type::Enum(*option))
                    }
                    _ => Some(Type::Bool),
                }
            }
            Rvalue::StringScalarAt(op, index, option) => {
                if self.operand_type(body, op) != Some(Type::String)
                    || self.operand_type(body, index) != Some(Type::UInt64)
                    || !self.module.sums.get(option).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Option && key.arguments == [Type::Char]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*option))
            }
            Rvalue::StringSliceScalars(op, start, end, result, _)
            | Rvalue::StringSliceBytes(op, start, end, result) => {
                if self.operand_type(body, op) != Some(Type::String)
                    || self.operand_type(body, start) != Some(Type::UInt64)
                    || self.operand_type(body, end) != Some(Type::UInt64)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments
                                == [Type::String, Type::Enum(nova_types::BOUNDARY_ERROR)]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::StringFromUtf8(bytes, result) => {
                if !matches!(self.operand_type(body, bytes), Some(Type::Array(element))
                    if self.module.array_element(element) == Some(Type::UInt8))
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments == [Type::String, Type::Enum(nova_types::UTF8_ERROR)]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::IntegerFormat(input, base, result) => {
                if self
                    .operand_type(body, input)
                    .and_then(Type::integer)
                    .is_none()
                    || self.operand_type(body, base) != Some(Type::UInt64)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Option
                            && key.arguments == [Type::String]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::ExactConvert(input, dest, result) => {
                if !dest.numeric()
                    || !self.operand_type(body, input).is_some_and(Type::numeric)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Option && key.arguments == [*dest]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FloatParse(text, kind, result) => {
                if self.operand_type(body, text) != Some(Type::String)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments == [kind.ty(), Type::Enum(nova_types::PARSE_ERROR)]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::IntegerParse(text, base, kind, result) => {
                if let Some(base) = base {
                    if self.operand_type(body, base) != Some(Type::UInt64) {
                        self.report(Violation::InvalidType);
                        return None;
                    }
                }
                if self.operand_type(body, text) != Some(Type::String)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments == [kind.ty(), Type::Enum(nova_types::PARSE_ERROR)]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::EnvironmentGet(name, result) => {
                let valid = self.module.sums.get(result).is_some_and(|key| {
                    let [Type::Enum(option), Type::Enum(nova_types::ENV_ERROR)] =
                        key.arguments.as_slice()
                    else {
                        return false;
                    };
                    key.family == nova_types::SumFamily::Result
                        && self.module.sums.get(option).is_some_and(|key| {
                            key.family == nova_types::SumFamily::Option
                                && key.arguments == [Type::String]
                        })
                });
                if self.operand_type(body, name) != Some(Type::String) || !valid {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::DurationFrom(_, value) => {
                if self.operand_type(body, value) != Some(Type::UInt64) {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(nova_types::DURATION))
            }
            Rvalue::DurationAs(_, value) => {
                if self.operand_type(body, value) != Some(Type::Enum(nova_types::DURATION)) {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::UInt64)
            }
            Rvalue::DurationSince(a, b) => {
                if self.operand_type(body, a) != Some(Type::Enum(nova_types::INSTANT))
                    || self.operand_type(body, b) != Some(Type::Enum(nova_types::INSTANT))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(nova_types::DURATION))
            }
            Rvalue::LocalOffset(stamp, result) => {
                if self.operand_type(body, stamp) != Some(Type::Int64)
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Option
                            && key.arguments == [Type::Int64]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::Clock(operation, argument) => {
                let valid = match (operation, argument) {
                    (nova_types::ClockOp::Elapsed, Some(start)) => {
                        self.operand_type(body, start) == Some(Type::Enum(nova_types::INSTANT))
                    }
                    (nova_types::ClockOp::MonotonicNow | nova_types::ClockOp::WallNow, None) => {
                        true
                    }
                    _ => false,
                };
                let result = operation.result();
                if !valid || !self.module.enums.contains_key(&result) {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(result))
            }
            Rvalue::RandomFillSecure(buffer, result) => {
                if !matches!(self.operand_type(body, buffer), Some(Type::Span(element))
                    if self.module.array_element(element) == Some(Type::UInt8))
                    || !self.module.sums.get(result).is_some_and(|key| {
                        key.family == nova_types::SumFamily::Result
                            && key.arguments == [Type::Unit, Type::Enum(nova_types::RANDOM_ERROR)]
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::RandomSeeded(seed) => {
                if self.operand_type(body, seed) != Some(Type::UInt64)
                    || !self.module.enums.contains_key(&nova_types::RANDOM_STATE)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(nova_types::RANDOM_STATE))
            }
            Rvalue::RandomNext(state, pair) => {
                let state_type = Type::Enum(nova_types::RANDOM_STATE);
                if self.operand_type(body, state) != Some(state_type)
                    || !self.module.tuple_ids.contains(pair)
                    || !self.module.structs.get(pair).is_some_and(|shape| {
                        shape
                            .fields
                            .iter()
                            .map(|field| field.ty)
                            .eq([Type::UInt64, state_type])
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Tuple(*pair))
            }
            Rvalue::AtomicNew(input, atomic) => {
                let kind = nova_types::atomic_kind(*atomic);
                if self.module.atomic_storage(*atomic).is_none()
                    || self.operand_type(body, input) != kind.map(nova_types::IntKind::ty)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*atomic))
            }
            Rvalue::ThreadSpawn(entry, environment, result) => {
                let Some(Type::Shared(payload)) = self.operand_type(body, environment) else {
                    self.report(Violation::InvalidType);
                    return None;
                };
                let confirmed = self
                    .source
                    .and_then(|source| self.module.worker_entries.get(&source.hir));
                if confirmed != Some(&(*entry, payload)) {
                    self.report(Violation::InvalidCallee);
                    return None;
                }
                let ty = self.module.shared_payload(payload);
                let shape = self.module.callees.get(entry.0).is_some_and(|callee| {
                    callee.builtin.is_none()
                        && callee.return_type == Type::Unit
                        && callee.change_parameters.is_empty()
                        && match ty {
                            Some(Type::Unit) => {
                                callee.parameters.is_empty() && callee.take_parameters.is_empty()
                            }
                            Some(ty) => callee.parameters == [ty] && callee.take_parameters == [0],
                            None => false,
                        }
                });
                if !shape
                    || self.module.thread_handle_storage().is_none()
                    || !self.valid_thread_result(*result, Type::Enum(nova_types::THREAD_HANDLE))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::ThreadJoin(handle, result) => {
                if self.operand_type(body, handle) != Some(Type::Enum(nova_types::THREAD_HANDLE))
                    || self.module.thread_handle_storage().is_none()
                    || !self.valid_thread_result(*result, Type::Unit)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::MutexNew(input, id) => {
                let payload = self
                    .module
                    .lock_payload(*id)
                    .and_then(|payload| self.module.shared_payload(payload));
                if nova_types::LockKind::of(*id) != Some(nova_types::LockKind::Mutex)
                    || self.module.lock_storage(*id).is_none()
                    || self.operand_type(body, input) != payload
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*id))
            }
            Rvalue::MutexLock(input, result) => {
                let Some(Type::Enum(mutex)) = self.operand_type(body, input) else {
                    self.report(Violation::InvalidType);
                    return None;
                };
                let valid = self.module.sums.get(result).is_some_and(|key| {
                    let [Type::Enum(guard), Type::Enum(nova_types::MUTEX_ERROR)] =
                        key.arguments.as_slice()
                    else {
                        return false;
                    };
                    key.family == nova_types::SumFamily::Result
                        && nova_types::LockKind::of(mutex) == Some(nova_types::LockKind::Mutex)
                        && nova_types::LockKind::of(*guard) == Some(nova_types::LockKind::Guard)
                        && self.module.lock_storage(mutex).is_some()
                        && self.module.lock_storage(*guard).is_some()
                        && self.module.lock_payload(mutex) == self.module.lock_payload(*guard)
                });
                if !valid {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::Atomic(operation, receiver, arguments, result) => {
                use nova_types::AtomicOp;
                let receiver = self.operand_type(body, receiver);
                let kind = receiver.and_then(|ty| {
                    let Type::Enum(id) = ty else { return None };
                    self.module.atomic_storage(id)?;
                    nova_types::atomic_kind(id)
                });
                let Some(kind) = kind else {
                    self.report(Violation::InvalidType);
                    return None;
                };
                let expected = operation.arguments(kind).into_iter().flatten().map(Some);
                let valid_arguments = arguments
                    .iter()
                    .map(|argument| self.operand_type(body, argument))
                    .eq(expected);
                let valid_result = self.module.sums.get(result).is_some_and(|key| {
                    let [success, Type::Enum(nova_types::ATOMIC_ORDER_ERROR)] =
                        key.arguments.as_slice()
                    else {
                        return false;
                    };
                    key.family == nova_types::SumFamily::Result
                        && match (operation, *success) {
                            (AtomicOp::Load, ty) => ty == kind.ty(),
                            (AtomicOp::Store, ty) => ty == Type::Unit,
                            (AtomicOp::CompareExchange, Type::Tuple(pair)) => {
                                self.module.tuple_ids.contains(&pair)
                                    && self.module.structs.get(&pair).is_some_and(|shape| {
                                        shape
                                            .fields
                                            .iter()
                                            .map(|field| field.ty)
                                            .eq([Type::Bool, kind.ty()])
                                    })
                            }
                            _ => false,
                        }
                });
                if !valid_result || !valid_arguments {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FilePath(op, path, data, result) => {
                use nova_types::FilePathOp::*;
                let data_type = data.as_ref().and_then(|v| self.operand_type(body, v));
                let success = self
                    .module
                    .sums
                    .get(result)
                    .and_then(|k| k.arguments.first())
                    .copied();
                let valid = match (op, success) {
                    (Create, Some(Type::File))
                    | (Exists | DirExists | PathIsAbsolute | PathIsRelative, Some(Type::Bool))
                    | (
                        Remove | DirCreate | DirCreateAll | DirRemove | DirRemoveAll,
                        Some(Type::Unit),
                    )
                    | (
                        ReadText | DirCurrent | DirTemp | PathJoin | PathCombine | PathNormalize
                        | PathParent | PathFileName | PathFileStem | PathExtension
                        | PathChangeExtension | PathAbsolute | PathRelative | PathCanonicalize,
                        Some(Type::String),
                    ) => !op.has_input() || data_type == Some(Type::String),
                    (ReadBytes, Some(Type::Array(id))) => {
                        self.module.array_element(id) == Some(Type::UInt8)
                    }
                    (
                        ReadLines | DirList | DirListFiles | DirListDirectories,
                        Some(Type::Array(id)),
                    ) => self.module.array_element(id) == Some(Type::String),
                    (WriteText | Append | Copy | Move, Some(Type::Unit)) => {
                        data_type == Some(Type::String)
                    }
                    (WriteBytes, Some(Type::Unit)) => {
                        matches!(data_type,Some(Type::Array(id)) if self.module.array_element(id)==Some(Type::UInt8))
                    }
                    _ => false,
                };
                if !valid
                    || (!op.needs_path()
                        && !matches!(path,Operand::Constant(Constant::String(s)) if s.is_empty()))
                    || op.has_input() != data.is_some()
                    || self.operand_type(body, path) != Some(Type::String)
                    || !success.is_some_and(|t| self.valid_io_result(*result, t))
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FileOpen(path, mode, result) => {
                if self.operand_type(body, path) != Some(Type::String)
                    || self.operand_type(body, mode) != Some(Type::Enum(nova_types::FILE_MODE))
                    || !self.valid_io_result(*result, Type::File)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FileCursor(op, file, offset, result) => {
                let valid = match (op, offset) {
                    (nova_types::FileCursorOp::Seek, Some(value)) => {
                        self.operand_type(body, value) == Some(Type::UInt64)
                    }
                    (nova_types::FileCursorOp::Position | nova_types::FileCursorOp::Size, None) => {
                        true
                    }
                    _ => false,
                };
                if !valid
                    || self.operand_type(body, file) != Some(Type::File)
                    || !self.valid_io_result(*result, Type::UInt64)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FileClose(file, result) | Rvalue::FileFlush(file, result) => {
                if self.operand_type(body, file) != Some(Type::File)
                    || !self.valid_io_result(*result, Type::Unit)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::FileRead(file, buffer, result) | Rvalue::FileWrite(file, buffer, result) => {
                if self.operand_type(body, file) != Some(Type::File)
                    || !self.byte_span(body, buffer, matches!(value, Rvalue::FileRead(..)))
                    || !self.valid_io_result(*result, Type::UInt64)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::Stream(operation, buffer, result) => {
                use nova_types::StreamOp;
                let valid = match (operation, buffer) {
                    (StreamOp::Read, Some(buffer)) => self.byte_span(body, buffer, true),
                    (StreamOp::Write { .. }, Some(buffer)) => self.byte_span(body, buffer, false),
                    (op, None) if op.text_mode().is_some() => true,
                    (StreamOp::Flush { .. }, None) => true,
                    _ => false,
                };
                let valid_result = if operation.text_mode().is_some() {
                    self.module
                        .sums
                        .get(result)
                        .and_then(|key| key.arguments.first())
                        .is_some_and(|&success| {
                            let Type::Enum(option) = success else {
                                return false;
                            };
                            self.valid_io_result(*result, success)
                                && self.module.sums.get(&option).is_some_and(|key| {
                                    key.family == nova_types::SumFamily::Option
                                        && key.arguments == [operation.value_type()]
                                })
                        })
                } else {
                    self.valid_io_result(*result, operation.value_type())
                };
                if !valid || !valid_result {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Enum(*result))
            }
            Rvalue::PointerIsNull(op) => {
                if !matches!(self.operand_type(body, op), Some(Type::RawPointer { .. })) {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::Bool)
            }
            Rvalue::ForeignCall(site, args) => {
                let Some(function) = self.module.foreign_call(*site) else {
                    self.report(Violation::InvalidCallee);
                    return None;
                };
                if function.value_parameters().count() != args.len() {
                    self.report(Violation::InvalidArguments);
                }
                for (arg, ty) in args.iter().zip(function.value_parameters()) {
                    let actual = self.operand_type(body, arg);
                    self.same_type(Some(ty), actual);
                }
                Some(function.result)
            }
            Rvalue::SharedNew(payload, operand) => {
                let expected = self.module.shared_payload(*payload);
                let actual = self.operand_type(body, operand);
                self.same_type(expected, actual);
                if expected.is_none() {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Shared(*payload))
            }
            Rvalue::HandleClone(op)
            | Rvalue::Downgrade(op)
            | Rvalue::SharedGet(op)
            | Rvalue::Upgrade(op, _) => {
                let receiver = self.operand_type(body, op);
                let result = match (value, receiver) {
                    (Rvalue::HandleClone(_), Some(Type::Shared(_) | Type::Weak(_))) => receiver,
                    (Rvalue::HandleClone(_), Some(Type::Enum(atomic)))
                        if self.module.atomic_storage(atomic).is_some() =>
                    {
                        receiver
                    }
                    (Rvalue::HandleClone(_), Some(Type::Enum(mutex)))
                        if nova_types::LockKind::of(mutex) == Some(nova_types::LockKind::Mutex)
                            && self.module.lock_storage(mutex).is_some() =>
                    {
                        receiver
                    }
                    (Rvalue::Downgrade(_), Some(Type::Shared(id))) => Some(Type::Weak(id)),
                    (Rvalue::SharedGet(_), Some(Type::Shared(id))) => self
                        .module
                        .shared_payload(id)
                        .filter(|&ty| nova_types::is_copy_value(ty, &self.module.structs)),
                    (Rvalue::Upgrade(_, option), Some(Type::Weak(id)))
                        if self.module.sums.get(option).is_some_and(|key| {
                            key.family == nova_types::SumFamily::Option
                                && key.arguments == [Type::Shared(id)]
                        }) =>
                    {
                        Some(Type::Enum(*option))
                    }
                    _ => None,
                };
                if result.is_none() {
                    self.report(Violation::InvalidType);
                }
                result
            }
            Rvalue::BuilderNew => Some(Type::StringBuilder),
            Rvalue::BuilderClear(root) => {
                let actual = self.place_type(body, *root);
                self.same_type(Some(Type::StringBuilder), actual);
                actual
            }
            Rvalue::StringEdit(root, op, args) => {
                let actual = self.place_type(body, *root);
                self.same_type(Some(Type::String), actual);
                if args.len() != op.arguments().len() {
                    self.report(Violation::InvalidType);
                }
                for (arg, &expected) in args.iter().zip(op.arguments()) {
                    let actual = self.operand_type(body, arg);
                    self.same_type(Some(expected), actual);
                }
                Some(Type::Bool)
            }
            Rvalue::StringCapacity(op) | Rvalue::ToBuilder(op) => {
                let actual = self.operand_type(body, op);
                self.same_type(Some(Type::String), actual);
                Some(if matches!(value, Rvalue::ToBuilder(_)) {
                    Type::StringBuilder
                } else {
                    Type::UInt64
                })
            }
            Rvalue::BuilderInsert(root, index, arg) | Rvalue::BuilderRemove(root, index, arg) => {
                let receiver = self.place_type(body, *root);
                self.same_type(Some(Type::StringBuilder), receiver);
                let position = self.operand_type(body, index);
                self.same_type(Some(Type::UInt64), position);
                let actual = self.operand_type(body, arg);
                let expected = if matches!(value, Rvalue::BuilderInsert(..)) {
                    Type::String
                } else {
                    Type::UInt64
                };
                self.same_type(Some(expected), actual);
                Some(Type::Bool)
            }
            Rvalue::BuilderWrite(place, op, arg) => {
                let receiver = self.place_type(body, *place);
                self.same_type(Some(Type::StringBuilder), receiver);
                let actual = self.operand_type(body, arg);
                self.same_type(Some(op.argument()), actual);
                receiver
            }
            Rvalue::BuilderLength(op) | Rvalue::BuilderCapacity(op) | Rvalue::BuilderText(op) => {
                let actual = self.operand_type(body, op);
                self.same_type(Some(Type::StringBuilder), actual);
                Some(if matches!(value, Rvalue::BuilderText(_)) {
                    Type::String
                } else {
                    Type::UInt64
                })
            }
            Rvalue::MapNew(k, v) => Some(Type::Map(*k, *v)),
            Rvalue::Array(element, elements) => {
                let expected = self.module.array_element(*element);
                if expected.is_none() {
                    self.report(Violation::InvalidType);
                }
                for value in elements {
                    let actual = self.operand_type(body, value);
                    self.same_type(expected, actual);
                }
                Some(Type::Array(*element))
            }
            Rvalue::CheckedIndex(array, index) => {
                let base = self.operand_type(body, array);
                if let Some((element, _)) = base.and_then(|t| self.module.fixed_array(t)) {
                    if !matches!(array, Operand::Place(_))
                        || self
                            .operand_type(body, index)
                            .and_then(Type::integer)
                            .is_none()
                    {
                        self.report(Violation::InvalidType);
                    }
                    return Some(element);
                }
                let receiver = match base {
                    Some(Type::ReadOnlySpan(element) | Type::Span(element)) => {
                        Some(Type::Array(element))
                    }
                    other => other,
                };
                self.indexed_type(body, receiver, index)
            }
            Rvalue::ArrayFill(root, _) | Rvalue::ArraySort(root) | Rvalue::ArrayReverse(root) => {
                let receiver = self.place_type(body, *root);
                let element = match receiver {
                    Some(Type::Span(e)) => self.module.array_element(e),
                    Some(t @ (Type::Array(_) | Type::Tuple(_))) => {
                        if !body
                            .locals
                            .get(root.0 .0)
                            .and_then(|l| l.definition)
                            .is_some_and(|d| self.module.mutable_definitions.contains(&d.0))
                        {
                            self.report(Violation::InvalidLocal);
                        }
                        if let Type::Array(e) = t {
                            self.module.array_element(e)
                        } else {
                            self.module.fixed_array(t).map(|(item, _)| item)
                        }
                    }
                    _ => None,
                };
                if element.is_none() {
                    self.report(Violation::InvalidType);
                }
                if matches!(value, Rvalue::ArraySort(_))
                    && !element.is_some_and(|e| e.map_key() || e.float().is_some())
                {
                    self.report(Violation::InvalidType);
                }
                if let Rvalue::ArrayFill(_, arg) = value {
                    if element.is_some_and(|ty| self.module.requires_move(ty)) {
                        self.report(Violation::InvalidType);
                    }
                    let actual = self.operand_type(body, arg);
                    self.same_type(element, actual);
                }
                receiver
            }
            Rvalue::ArrayInsertRange(src, dest, _) | Rvalue::ArrayCopyTo(src, dest) => {
                if let Rvalue::ArrayInsertRange(_, _, index) = value {
                    if *src == Operand::Place(*dest)
                        || !matches!(self.place_type(body, *dest), Some(Type::Array(_)))
                        || index.as_ref().is_some_and(|i| {
                            self.operand_type(body, i).and_then(Type::integer).is_none()
                        })
                    {
                        self.report(Violation::InvalidArguments);
                    }
                }
                let source = match self.operand_type(body, src) {
                    Some(Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e)) => {
                        self.module.array_element(e)
                    }
                    Some(t @ Type::Tuple(_))
                        if matches!(value, Rvalue::ArrayCopyTo(..))
                            && matches!(src, Operand::Place(_)) =>
                    {
                        self.module.fixed_array(t).map(|(item, _)| item)
                    }
                    _ => None,
                };
                let mutable = body
                    .locals
                    .get(dest.0 .0)
                    .and_then(|l| l.definition)
                    .is_some_and(|d| self.module.mutable_definitions.contains(&d.0));
                let target = match self.place_type(body, *dest) {
                    Some(Type::Span(e)) => self.module.array_element(e),
                    Some(Type::Array(e)) if mutable => self.module.array_element(e),
                    Some(t @ Type::Tuple(_)) if mutable => {
                        self.module.fixed_array(t).map(|(item, _)| item)
                    }
                    _ => None,
                };
                if source != target || !source.is_some_and(|item| !self.module.requires_move(item))
                {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Bool)
            }
            Rvalue::ArrayClear(root) | Rvalue::ArrayShrink(root) => {
                let receiver = self.place_type(body, *root);
                if !matches!(receiver, Some(Type::Array(_))) {
                    self.report(Violation::InvalidType);
                }
                receiver
            }
            Rvalue::ArrayResize(array, index, arg)
            | Rvalue::ArrayInsert(array, index, arg)
            | Rvalue::ArrayRemoveRange(array, index, arg)
            | Rvalue::ArraySet(array, index, arg)
            | Rvalue::ArraySwap(array, index, arg) => {
                if matches!(
                    value,
                    Rvalue::ArrayResize(..)
                        | Rvalue::ArrayInsert(..)
                        | Rvalue::ArrayRemoveRange(..)
                ) && !matches!(self.place_type(body, *array), Some(Type::Array(_)))
                {
                    self.report(Violation::InvalidType);
                }
                let receiver = self.place_type(body, *array);
                let element = match receiver {
                    Some(Type::Span(e)) => self.indexed_type(body, Some(Type::Array(e)), index),
                    _ => {
                        if !body
                            .locals
                            .get(array.0 .0)
                            .and_then(|l| l.definition)
                            .is_some_and(|d| self.module.mutable_definitions.contains(&d.0))
                        {
                            self.report(Violation::InvalidLocal);
                        }
                        self.indexed_type(body, receiver, index)
                    }
                };
                if matches!(value, Rvalue::ArrayResize(..))
                    && element.is_some_and(|ty| self.module.requires_move(ty))
                {
                    self.report(Violation::InvalidType);
                }
                let actual = self.operand_type(body, arg);
                if matches!(value, Rvalue::ArraySwap(..) | Rvalue::ArrayRemoveRange(..)) {
                    if actual.and_then(Type::integer).is_none() {
                        self.report(Violation::InvalidType);
                    }
                } else {
                    self.same_type(element, actual);
                }
                Some(Type::Bool)
            }
            Rvalue::ArrayUpdate(array, index, value) => {
                let receiver = self.place_type(body, *array);
                let element = self.indexed_type(body, receiver, index);
                let actual = self.operand_type(body, value);
                self.same_type(element, actual);
                receiver
            }
            Rvalue::ArrayUpdatePath(array, indices, value) => {
                let receiver = self.place_type(body, *array);
                if indices.len() < 2 {
                    self.report(Violation::InvalidArguments);
                }
                let mut element = receiver;
                for (index, source) in indices {
                    self.check_source(body, *source);
                    element = self.indexed_type(body, element, index);
                }
                let actual = self.operand_type(body, value);
                self.same_type(element, actual);
                receiver
            }
            Rvalue::UpdatePlace(place, path, value) => {
                let root = self.place_type(body, *place);
                let (leaf, indices) = self.projected_place_type(body, root, path);
                if indices == path.len()
                    || (indices == 0 && !root.is_some_and(|ty| self.module.requires_move(ty)))
                {
                    self.report(Violation::InvalidArguments);
                }
                let actual = self.operand_type(body, value);
                self.same_type(leaf, actual);
                root
            }
            Rvalue::BorrowChange(place, path) => {
                let root = self.place_type(body, *place);
                if !body
                    .locals
                    .get(place.0 .0)
                    .and_then(|local| local.definition)
                    .is_some_and(|definition| {
                        self.module.mutable_definitions.contains(&definition.0)
                    })
                {
                    self.report(Violation::InvalidLocal);
                }
                self.projected_place_type(body, root, path).0
            }
            Rvalue::SpanGet(receiver, index, option) => {
                let span = self.operand_type(body, receiver);
                let result = Type::Enum(*option);
                let view = nova_types::span_option_payload(result, &self.module.sums);
                let valid_index = match index {
                    SpanIndex::At(i) => {
                        self.operand_type(body, i).and_then(Type::integer).is_some()
                    }
                    SpanIndex::Find { predicate, .. } => {
                        matches!(view, Some(Type::ReadOnlySpan(_)))
                            && self.valid_predicate(body, span, predicate)
                    }
                    SpanIndex::Last => matches!(view, Some(Type::ReadOnlySpan(_))),
                };
                if !valid_index
                    || view.is_none()
                    || span.and_then(Type::span_element) != view.and_then(Type::span_element)
                    || (matches!(view, Some(Type::Span(_))) && span != view)
                {
                    self.report(Violation::InvalidType);
                }
                Some(result)
            }
            Rvalue::SpanAt(receiver, index, mutable) => {
                let span = self.operand_type(body, receiver);
                let index = self.operand_type(body, index);
                if index.and_then(Type::integer).is_none()
                    || (*mutable && !matches!(span, Some(Type::Span(_))))
                {
                    self.report(Violation::InvalidType);
                }
                match span.and_then(Type::span_element) {
                    Some(element) if *mutable => Some(Type::Span(element)),
                    Some(element) => Some(Type::ReadOnlySpan(element)),
                    None => {
                        self.report(Violation::InvalidType);
                        None
                    }
                }
            }
            Rvalue::SpanSplit(receiver, index, pair) => {
                let ty = Type::Tuple(*pair);
                let receiver_ty = self.operand_type(body, receiver);
                let index_ty = self.operand_type(body, index);
                if receiver_ty.is_none()
                    || nova_types::span_pair_element(ty, &self.module.structs) != receiver_ty
                    || index_ty.and_then(Type::integer).is_none()
                {
                    self.report(Violation::InvalidType);
                }
                Some(ty)
            }
            Rvalue::SpanIter(source) => {
                let item = self.operand_type(body, source).and_then(Type::span_element);
                if item.is_none() {
                    self.report(Violation::InvalidType);
                }
                item.map(Type::ReadOnlySpan)
            }
            Rvalue::SpanWindow(receiver, count, _) => {
                let ty = self.operand_type(body, receiver);
                if ty.and_then(Type::span_element).is_none()
                    || self
                        .operand_type(body, count)
                        .and_then(Type::integer)
                        .is_none()
                {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::SpanSlice(receiver, start, end) => {
                let ty = self.operand_type(body, receiver);
                if !ty.is_some_and(|ty| ty.span_element().is_some()) {
                    self.report(Violation::InvalidType);
                }
                for bound in [start, end] {
                    if self
                        .operand_type(body, bound)
                        .and_then(Type::integer)
                        .is_none()
                    {
                        self.report(Violation::InvalidType);
                    }
                }
                ty
            }
            Rvalue::WriteSpan(span, index, value) => {
                let receiver = self.place_type(body, *span);
                if let Some(Type::Span(element)) = receiver {
                    let element = self.indexed_type(body, Some(Type::Array(element)), index);
                    let actual = self.operand_type(body, value);
                    self.same_type(element, actual);
                } else {
                    self.report(Violation::InvalidType);
                }
                receiver
            }
            Rvalue::BorrowString(owner, element) => {
                if self.place_type(body, *owner) != Some(Type::String)
                    || self.module.array_element(*element) != Some(Type::UInt8)
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                Some(Type::ReadOnlySpan(*element))
            }
            Rvalue::BorrowGuard(owner, element, mutable) => {
                let Some(Type::Enum(guard)) = self.place_type(body, *owner) else {
                    self.report(Violation::InvalidType);
                    return None;
                };
                if nova_types::LockKind::of(guard) != Some(nova_types::LockKind::Guard)
                    || self.module.lock_payload(guard) != Some(*element)
                    || !self.module.array_element(*element).is_some_and(|ty| {
                        nova_types::supports_span_element(ty, *mutable, &self.module.structs)
                    })
                {
                    self.report(Violation::InvalidType);
                    return None;
                }
                if *mutable
                    && !body.locals[owner.0 .0]
                        .definition
                        .is_some_and(|def| self.module.mutable_definitions.contains(&def.0))
                {
                    self.report(Violation::InvalidLocal);
                }
                Some(if *mutable {
                    Type::Span(*element)
                } else {
                    Type::ReadOnlySpan(*element)
                })
            }
            Rvalue::BorrowArray(owner) | Rvalue::BorrowArrayMut(owner) => {
                let element = match self.place_type(body, *owner) {
                    Some(Type::Array(e)) => Some(e),
                    Some(Type::Tuple(id)) => self.module.fixed_arrays.get(&id).copied(),
                    _ => None,
                };
                if let Some(element) = element {
                    if matches!(value, Rvalue::BorrowArrayMut(_)) {
                        if !body.locals[owner.0 .0]
                            .definition
                            .is_some_and(|def| self.module.mutable_definitions.contains(&def.0))
                        {
                            self.report(Violation::InvalidLocal);
                        }
                        Some(Type::Span(element))
                    } else {
                        Some(Type::ReadOnlySpan(element))
                    }
                } else {
                    self.report(Violation::InvalidType);
                    None
                }
            }
            Rvalue::CollectionSearch(op, needle, mode, option) => {
                if *mode == SearchMode::RemoveFirst
                    && (option.is_some()
                        || !matches!(op,Operand::Place(p) if matches!(self.place_type(body,*p),Some(Type::Array(_))) && body.locals.get(p.0.0).and_then(|l|l.definition).is_some_and(|d|self.module.mutable_definitions.contains(&d.0))))
                {
                    self.report(Violation::InvalidArguments);
                }
                let element = match self.operand_type(body, op) {
                    Some(Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e)) => {
                        self.module.array_element(e)
                    }
                    Some(t @ Type::Tuple(_)) if matches!(op, Operand::Place(_)) => {
                        self.module.fixed_array(t).map(|(e, _)| e)
                    }
                    _ => None,
                };
                if !element.is_some_and(|e| e.map_key() || e.float().is_some())
                    || self.operand_type(body, needle) != element
                {
                    self.report(Violation::InvalidType);
                }
                match option {
                    Some(e)
                        if self.module.sums.get(e).is_some_and(|key| {
                            key.family == nova_types::SumFamily::Option
                                && key.arguments == [Type::UInt64]
                        }) =>
                    {
                        Some(Type::Enum(*e))
                    }
                    None if matches!(mode, SearchMode::First | SearchMode::RemoveFirst) => {
                        Some(Type::Bool)
                    }
                    _ => {
                        self.report(Violation::InvalidType);
                        None
                    }
                }
            }
            Rvalue::CollectionIsEmpty(op) => {
                if !matches!(
                    self.operand_type(body, op),
                    Some(Type::Array(_) | Type::Span(_) | Type::ReadOnlySpan(_) | Type::Map(..))
                ) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Bool)
            }
            Rvalue::ArrayLength(array) | Rvalue::ArrayCapacity(array) => {
                let receiver = self.operand_type(body, array);
                if !matches!(receiver, Some(Type::Array(_)))
                    && !(receiver.is_some_and(|ty| ty.span_element().is_some())
                        && matches!(value, Rvalue::ArrayLength(_)))
                {
                    self.report(Violation::InvalidType);
                }
                Some(Type::UInt64)
            }
            Rvalue::CollectionFold {
                source,
                seed,
                callback,
                option,
            } => {
                let item = match self.operand_type(body, source) {
                    Some(Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) => {
                        self.module.array_element(id)
                    }
                    _ => None,
                };
                let acc = match seed {
                    Some(init) => self.operand_type(body, init),
                    None => item,
                };
                let valid = match (item, acc, self.operand_type(body, callback)) {
                    (Some(t), Some(a), Some(Type::FunctionPointer(sig))) => {
                        !self.module.requires_move(a)
                            && a.span_element().is_none()
                            && !matches!(a, Type::Unit | Type::Error)
                            && self.module.pointer_signature(sig).is_some_and(|s| {
                                s.parameters == [a, t]
                                    && s.take_parameters.is_empty()
                                    && s.change_parameters.is_empty()
                                    && s.return_type == a
                            })
                    }
                    _ => false,
                };
                if !valid
                    || seed.is_some() == option.is_some()
                    || option.is_some_and(|e| {
                        !self.module.sums.get(&e).is_some_and(|k| {
                            k.family == nova_types::SumFamily::Option
                                && k.arguments.len() == 1
                                && Some(k.arguments[0]) == item
                        })
                    })
                {
                    self.report(Violation::InvalidArguments);
                }
                option.map(Type::Enum).or(acc)
            }
            Rvalue::CollectionPairs(source, right, output) => {
                let element = |ty| match ty {
                    Some(Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e)) => Some(e),
                    _ => None,
                };
                let a = element(self.operand_type(body, source))
                    .and_then(|e| self.module.array_element(e));
                let expected = if let Some(other) = right {
                    let b = element(self.operand_type(body, other))
                        .and_then(|e| self.module.array_element(e));
                    a.zip(b)
                } else {
                    a.map(|item| (Type::UInt64, item))
                };
                let valid =
                    match (expected, self.module.array_element(*output)) {
                        (Some((first, second)), Some(Type::Tuple(pair))) => {
                            !self.module.requires_move(first)
                                && !self.module.requires_move(second)
                                && self.module.structs.get(&pair).is_some_and(|t| {
                                    t.fields.iter().map(|f| f.ty).eq([first, second])
                                })
                        }
                        _ => false,
                    };
                if !valid {
                    self.report(Violation::InvalidArguments);
                }
                Some(Type::Array(*output))
            }
            Rvalue::CollectionMap(source, callback, output) => {
                let input = match self.operand_type(body, source) {
                    Some(Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) => {
                        self.module.array_element(id)
                    }
                    _ => None,
                };
                let valid = match (
                    input,
                    self.operand_type(body, callback),
                    self.module.array_element(*output),
                ) {
                    (Some(item), Some(Type::FunctionPointer(sig)), Some(result)) => {
                        !matches!(result, Type::Unit | Type::Error)
                            && result.span_element().is_none()
                            && self.module.pointer_signature(sig).is_some_and(|s| {
                                s.parameters == [item]
                                    && s.change_parameters.is_empty()
                                    && s.take_parameters.is_empty()
                                    && s.return_type == result
                            })
                    }
                    _ => false,
                };
                if !valid {
                    self.report(Violation::InvalidArguments);
                }
                Some(Type::Array(*output))
            }
            Rvalue::ArrayRetain(_, callback) | Rvalue::CollectionPredicate(_, callback, _) => {
                let receiver = match value {
                    Rvalue::ArrayRetain(root, _) => self.place_type(body, *root),
                    Rvalue::CollectionPredicate(array, ..) => self.operand_type(body, array),
                    _ => unreachable!(),
                };
                let valid = self.valid_predicate(body, receiver, callback);
                if let Rvalue::CollectionPredicate(_, _, mode) = value {
                    if !valid {
                        self.report(Violation::InvalidArguments);
                    }
                    if *mode == PredicateMode::Filter {
                        let Some(Type::Array(id) | Type::Span(id) | Type::ReadOnlySpan(id)) =
                            receiver
                        else {
                            return None;
                        };
                        if !self
                            .module
                            .array_element(id)
                            .is_some_and(|t| !self.module.requires_move(t))
                        {
                            self.report(Violation::InvalidType);
                        }
                        return Some(Type::Array(id));
                    }
                    return Some(if *mode == PredicateMode::Count {
                        Type::UInt64
                    } else {
                        Type::Bool
                    });
                }
                let Rvalue::ArrayRetain(root, _) = value else {
                    unreachable!()
                };
                if !valid
                    || !matches!(receiver, Some(Type::Array(_)))
                    || !body
                        .locals
                        .get(root.0 .0)
                        .and_then(|l| l.definition)
                        .is_some_and(|d| self.module.mutable_definitions.contains(&d.0))
                {
                    self.report(Violation::InvalidArguments);
                }
                Some(Type::Unit)
            }
            Rvalue::ForEach(map, callback, fields) => {
                let pair = match self.operand_type(body, map) {
                    Some(Type::Map(k, v)) => self.module.map_types(k, v),
                    Some(Type::Array(v) | Type::Span(v) | Type::ReadOnlySpan(v)) => {
                        self.module.array_element(v).map(|t| (Type::UInt64, t))
                    }
                    _ => None,
                };
                // Hidden fields must be the contiguous parameters immediately
                // preceding the invoked visitor, even with extra user arguments.
                let start = match callback {
                    Operand::Place(place) if !fields.is_empty() => body
                        .parameters
                        .iter()
                        .position(|p| *p == place.0)
                        .and_then(|end| end.checked_sub(fields.len())),
                    _ if fields.is_empty() => Some(0),
                    _ => None,
                };
                let valid = match self.operand_type(body, callback) {
                    Some(Type::FunctionPointer(sig)) => pair
                        .zip(self.module.pointer_signature(sig))
                        .is_some_and(|((key, value), signature)| {
                            signature.parameters.get(fields.len()..) == Some(&[key, value][..])
                                && signature.take_parameters.is_empty()
                                && signature
                                    .change_parameters
                                    .iter()
                                    .all(|i| *i < fields.len())
                                && start.is_some_and(|start| {
                                    body.parameters[start..start + fields.len()] == fields[..]
                                })
                                && fields.iter().enumerate().all(|(i, field)| {
                                    let at = start.unwrap_or_default() + i;
                                    let Some(owner) = self.module.callees.get(body.callee.0) else {
                                        return false;
                                    };
                                    let ty = signature.parameters[i];
                                    (ty.integer().is_some()
                                        || ty.float().is_some()
                                        || matches!(ty, Type::Bool | Type::Char))
                                        && body
                                            .locals
                                            .get(field.0)
                                            .is_some_and(|local| local.ty == ty)
                                        && !owner.take_parameters.contains(&at)
                                        && owner.change_parameters.contains(&at)
                                            == signature.change_parameters.contains(&i)
                                })
                                && signature.return_type == Type::Unit
                        }),
                    _ => false,
                };
                if !valid {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Unit)
            }
            Rvalue::MapLength(op) => {
                if !matches!(self.operand_type(body, op), Some(Type::Map(..))) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::UInt64)
            }
            Rvalue::MapUpdate(root, key, item, option) => {
                let types = match self.place_type(body, *root) {
                    Some(Type::Map(k, v)) => self.module.map_types(k, v),
                    _ => None,
                };
                if !types.is_some_and(|(k, v)| {
                    self.operand_type(body, key) == Some(k)
                        && item
                            .as_ref()
                            .map_or(true, |op| self.operand_type(body, op) == Some(v))
                        && self.module.sums.get(option).is_some_and(|sum| {
                            sum.family == nova_types::SumFamily::Option && sum.arguments == [v]
                        })
                }) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Enum(*option))
            }
            Rvalue::ArrayRemove(array, _, _, option) | Rvalue::ArrayPop(array, option) => {
                if let Rvalue::ArrayRemove(_, index, ..) = value {
                    if self
                        .operand_type(body, index)
                        .and_then(Type::integer)
                        .is_none()
                    {
                        self.report(Violation::InvalidType);
                    }
                }
                let element = match self.place_type(body, *array) {
                    Some(Type::Array(element)) => self.module.array_element(element),
                    _ => None,
                };
                if !element.is_some_and(|element| {
                    (nova_types::is_copy_value(element, &self.module.structs)
                        || self.module.needs_drop(element))
                        && self.module.sums.get(option).is_some_and(|key| {
                            key.family == nova_types::SumFamily::Option
                                && key.arguments == [element]
                        })
                }) {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Enum(*option))
            }
            Rvalue::DropArray(place) => {
                let ty = self.place_type(body, *place);
                if !matches!(ty, Some(Type::Array(_))) {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::DropOption(place) | Rvalue::DropResult(place) => {
                let ty = self.place_type(body, *place);
                let family = if matches!(value, Rvalue::DropOption(_)) {
                    nova_types::SumFamily::Option
                } else {
                    nova_types::SumFamily::Result
                };
                if !matches!(ty, Some(Type::Enum(id)) if self.module.sums.get(&id)
                    .is_some_and(|key| key.family == family) && self.module.needs_drop(Type::Enum(id)))
                {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::DropProduct(place) => {
                let ty = self.place_type(body, *place);
                if !matches!(ty, Some(t @ (Type::Struct(_) | Type::Tuple(_))) if self.module.needs_drop(t))
                {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::DropEnum(place) => {
                let ty = self.place_type(body, *place);
                if !matches!(ty, Some(t @ Type::Enum(id)) if !self.module.sums.contains_key(&id) && self.module.needs_drop(t))
                {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::DropHandle(place) => {
                let ty = self.place_type(body, *place);
                if !matches!(
                    ty,
                    Some(
                        Type::StringBuilder
                            | Type::Shared(_)
                            | Type::Weak(_)
                            | Type::File
                            | Type::Map(..)
                    )
                ) {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::DropString(place) => {
                let ty = self.place_type(body, *place);
                if ty != Some(Type::String) {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::Take(source) => {
                let ty = self.place_type(body, *source);
                if !ty.is_some_and(|ty| self.module.needs_drop(ty)) {
                    self.report(Violation::InvalidType);
                }
                ty
            }
            Rvalue::ArrayPush(array, argument) | Rvalue::ArrayReserve(array, argument) => {
                let receiver = self.place_type(body, *array);
                let element = match receiver {
                    Some(Type::Array(element)) => self.module.array_element(element),
                    _ => None,
                }
                .filter(|ty| {
                    nova_types::is_copy_value(*ty, &self.module.structs)
                        || self.module.needs_drop(*ty)
                });
                if element.is_none() {
                    self.report(Violation::InvalidType);
                }
                let expected = if matches!(value, Rvalue::ArrayReserve(..)) {
                    Some(Type::UInt64)
                } else {
                    element
                };
                let actual = self.operand_type(body, argument);
                self.same_type(expected, actual);
                receiver
            }
            Rvalue::Enum(v, fields) => {
                let expected = self
                    .module
                    .enums
                    .get(&v.enumeration)
                    .and_then(|s| s.variants.get(v.index))
                    .map(|v| v.fields.iter().map(|f| f.ty).collect::<Vec<_>>());
                if let Some(expected) = expected {
                    if fields.len() != expected.len() {
                        self.report(Violation::InvalidArguments);
                    }
                    for (&ty, op) in expected.iter().zip(fields) {
                        let actual = self.operand_type(body, op);
                        self.same_type(Some(ty), actual);
                    }
                } else {
                    self.report(Violation::InvalidType);
                }
                Some(Type::Enum(v.enumeration))
            }
            Rvalue::EnumPayload(receiver, v, at) => {
                let actual = self.operand_type(body, receiver);
                self.same_type(Some(Type::Enum(v.enumeration)), actual);
                let field = self
                    .module
                    .enums
                    .get(&v.enumeration)
                    .and_then(|s| s.variants.get(v.index))
                    .and_then(|v| v.fields.get(*at));
                if field.is_none() {
                    self.report(Violation::InvalidType);
                }
                field.map(|f| f.ty)
            }
            Rvalue::TakePayload(root, path) => self.take_payload_type(body, *root, path),
            Rvalue::Use(_) => unreachable!("plain operands are checked by check_statement"),
            Rvalue::FunctionPointer(callee, signature) => {
                if self
                    .source
                    .and_then(|site| self.module.function_values.get(&site.hir))
                    != Some(&(*callee, *signature))
                    || self.module.pointer_signature(*signature)
                        != self.module.callees.get(callee.0).map(Callee::signature)
                {
                    self.report(Violation::InvalidCallee);
                }
                Some(Type::FunctionPointer(*signature))
            }
            Rvalue::Aggregate(id, fields) => {
                if matches!(self.module.aggregate_type(*id), Type::Enum(_)) {
                    self.report(Violation::InvalidType);
                }
                if let Some(shape) = self.module.structs.get(id) {
                    let expected = shape.fields.iter().map(|f| f.ty).collect::<Vec<_>>();
                    if expected.len() != fields.len() {
                        self.report(Violation::InvalidArguments);
                    }
                    for (&ty, field) in expected.iter().zip(fields) {
                        let actual = self.operand_type(body, field);
                        self.same_type(Some(ty), actual);
                    }
                } else {
                    self.report(Violation::InvalidType);
                }
                Some(self.module.aggregate_type(*id))
            }
            Rvalue::Project(receiver, field) => {
                if matches!(self.module.aggregate_type(field.structure), Type::Enum(_)) {
                    self.report(Violation::InvalidType);
                }
                let recv = self.operand_type(body, receiver);
                self.same_type(Some(self.module.aggregate_type(field.structure)), recv);
                match self
                    .module
                    .structs
                    .get(&field.structure)
                    .and_then(|s| s.fields.get(field.index))
                {
                    Some(f) => Some(f.ty),
                    None => {
                        self.report(Violation::InvalidType);
                        None
                    }
                }
            }
            Rvalue::Update(receiver, path, value) => {
                let root = self.operand_type(body, receiver);
                let mut ty = root;
                // A class field lives behind the handle. LLVM insertvalue may
                // only reconstruct inline value aggregates.
                if path.is_empty()
                    || path.len() > self.module.sources.len()
                    || root.is_some_and(|ty| self.module.requires_move(ty))
                {
                    self.report(Violation::InvalidArguments);
                }
                for field in path {
                    ty = self.mutable_field_type(ty, *field);
                }
                let actual = self.operand_type(body, value);
                self.same_type(ty, actual);
                root
            }
            Rvalue::CheckedCast(operand, dest) => {
                if !dest.numeric() || !self.operand_type(body, operand).is_some_and(Type::numeric) {
                    self.report(Violation::TypeMismatch);
                }
                Some(*dest)
            }
            Rvalue::NumericConvert(operand, dest) => {
                let source = self.operand_type(body, operand);
                if dest.float().is_none() || !source.is_some_and(|source| source.widens_to(*dest)) {
                    self.report(Violation::TypeMismatch);
                }
                Some(*dest)
            }
            Rvalue::Widen(operand, dest) => {
                let source = self.operand_type(body, operand);
                if !source
                    .and_then(Type::integer)
                    .zip(dest.integer())
                    .is_some_and(|(s, d)| s.widens_to(d))
                {
                    self.report(Violation::TypeMismatch);
                }
                Some(*dest)
            }
            Rvalue::Unary(op, operand) => {
                let ty = self.operand_type(body, operand);
                let valid = match op {
                    Symbol::Plus => ty.is_some_and(Type::numeric),
                    Symbol::Minus => {
                        ty.and_then(Type::float).is_some()
                            || ty.and_then(Type::integer).is_some_and(|k| k.signed())
                    }
                    Symbol::BitNot => ty.and_then(Type::integer).is_some(),
                    Symbol::Bang => ty == Some(Type::Bool),
                    _ => {
                        self.report(Violation::InvalidOperator);
                        return None;
                    }
                };
                if !valid {
                    self.report(Violation::TypeMismatch);
                }
                ty
            }
            Rvalue::Binary(op, left, right) => {
                let left = self.operand_type(body, left);
                let right = self.operand_type(body, right);
                let integer = left.and_then(Type::integer).is_some();
                let numeric = left.is_some_and(Type::numeric);
                let comparison = matches!(
                    op,
                    Symbol::Less
                        | Symbol::LessEqual
                        | Symbol::Greater
                        | Symbol::GreaterEqual
                        | Symbol::EqualEqual
                        | Symbol::BangEqual
                );
                let valid = match op {
                    Symbol::Plus | Symbol::Minus | Symbol::Star | Symbol::Power | Symbol::Slash => {
                        numeric
                    }
                    Symbol::ShiftLeft
                    | Symbol::ShiftRight
                    | Symbol::BitAnd
                    | Symbol::BitXor
                    | Symbol::BitOr
                    | Symbol::Percent => integer,
                    Symbol::Less | Symbol::LessEqual | Symbol::Greater | Symbol::GreaterEqual => {
                        numeric || left == Some(Type::Char)
                    }
                    Symbol::EqualEqual | Symbol::BangEqual => {
                        numeric || matches!(left, Some(Type::Bool | Type::Char))
                    }
                    _ => {
                        self.report(Violation::InvalidOperator);
                        return None;
                    }
                };
                if !valid {
                    self.report(Violation::TypeMismatch);
                }
                self.same_type(left, right);
                if comparison {
                    Some(Type::Bool)
                } else {
                    left
                }
            }
            Rvalue::Interpolate(parts) | Rvalue::FormattedInterpolate(parts, _) => {
                if let Rvalue::FormattedInterpolate(_, widths) = value {
                    if widths.len() != parts.len() || !widths.iter().any(|w| *w != 0) {
                        self.report(Violation::TypeMismatch);
                    }
                    for (part, &width) in parts.iter().zip(widths) {
                        if width > 64
                            || (width != 0
                                && self
                                    .operand_type(body, part)
                                    .and_then(Type::integer)
                                    .is_none())
                        {
                            self.report(Violation::TypeMismatch);
                        }
                    }
                }
                for part in parts {
                    let ty = self.operand_type(body, part);
                    if !ty.is_some_and(Type::numeric)
                        && !ty.is_some_and(Type::display_time)
                        && !matches!(ty, Some(Type::Bool | Type::Char | Type::String))
                    {
                        self.report(Violation::TypeMismatch);
                    }
                }
                Some(Type::String)
            }
        }
    }

    fn check_named_calls(&mut self, body: &Body) {
        let module = self.module;
        if let Some(original) = module.named_bodies.get(&body.callee.0) {
            if original != body {
                self.report(Violation::InvalidSource);
            }
        }
        let mut writes = vec![0usize; body.locals.len()];
        for block in &body.blocks {
            for statement in &block.statements {
                let StatementKind::Assign(place, ref value) = statement.kind;
                if dropped_owner(value).is_some() {
                    continue;
                }
                if let Some(n) = writes.get_mut(place.0 .0) {
                    *n += 1;
                }
            }
            if let Some(Terminator {
                kind: TerminatorKind::Call { destination, .. },
                ..
            }) = &block.terminator
            {
                if let Some(n) = writes.get_mut(destination.0 .0) {
                    *n += 1;
                }
            }
        }
        for (_, c) in module
            .named_calls
            .range((body.callee.0, 0)..=(body.callee.0, usize::MAX))
        {
            self.source = Some(c.source);
            self.block = Some(c.block);
            let TerminatorKind::Call {
                callee: CallTarget::Direct(callee),
                arguments,
                ..
            } = &c.call.kind
            else {
                self.report(Violation::InvalidArguments);
                continue;
            };
            let Some(signature) = module.callees.get(callee.0) else {
                self.report(Violation::InvalidCallee);
                continue;
            };
            if signature.definition != c.mapping.callee
                || signature.builtin.is_some()
                || module.sources.get(c.source.hir.0) != Some(&c.source)
                || body
                    .blocks
                    .get(c.block.0)
                    .and_then(|b| b.terminator.as_ref())
                    != Some(&c.call)
                || c.snapshots.len() + c.defaults.len() != arguments.len()
                || c.mapping.parameters.len() != c.snapshots.len()
                || c.mapping.arguments.len() != c.snapshots.len()
                || c.mapping.defaults.len() != c.defaults.len()
                || signature.parameters.len() != arguments.len()
            {
                self.report(Violation::InvalidArguments);
                continue;
            }
            let mut seen = vec![false; arguments.len()];
            for (source, ((block, at, snapshot), argument)) in
                c.snapshots.iter().zip(&c.mapping.arguments).enumerate()
            {
                let parameter = c.mapping.parameters[source];
                let StatementKind::Assign(
                    place,
                    Rvalue::Use(_) | Rvalue::Take(_) | Rvalue::BorrowChange(..),
                ) = &snapshot.kind
                else {
                    self.report(Violation::InvalidArguments);
                    continue;
                };
                let valid = seen.get_mut(parameter).is_some_and(|s| {
                    let valid = !*s;
                    *s = true;
                    valid
                }) && module.sources.get(argument.0) == Some(&snapshot.source)
                    && snapshot.source.span.file() == c.source.span.file()
                    && snapshot.source.span.start() >= c.source.span.start()
                    && snapshot.source.span.end() <= c.source.span.end()
                    && body.blocks.get(block.0).and_then(|b| b.statements.get(*at))
                        == Some(snapshot)
                    && writes.get(place.0 .0) == Some(&1)
                    && arguments.get(parameter) == Some(&Operand::Place(*place))
                    && body.locals.get(place.0 .0).is_some_and(|l| {
                        l.definition.is_none()
                            && l.source == snapshot.source
                            && signature.parameters.get(parameter) == Some(&l.ty)
                    });
                if !valid {
                    self.report(Violation::InvalidArguments);
                }
            }
            let mut previous = None;
            for (omitted, (default, block, at, snapshot)) in
                c.mapping.defaults.iter().zip(&c.defaults)
            {
                let parameter = omitted.index;
                let StatementKind::Assign(place, Rvalue::Use(Operand::Constant(constant))) =
                    &snapshot.kind
                else {
                    self.report(Violation::InvalidArguments);
                    continue;
                };
                let nova_typecheck::ConstEvaluation::Value { value, .. } = &default.evaluation
                else {
                    self.report(Violation::InvalidArguments);
                    continue;
                };
                let valid = seen.get_mut(parameter).is_some_and(|s| {
                    let new = !*s;
                    *s = true;
                    new
                }) && previous.map_or(true, |(index, statement)| {
                    index < parameter && statement < *at
                }) && default.callee == signature.definition
                    && default.argument == *omitted
                    && Constant::from_const(value) == *constant
                    && *block == c.block
                    && module.sources.get(omitted.initializer.0) == Some(&snapshot.source)
                    && module.sources.get(omitted.parameter.0).is_some_and(|p| {
                        p.span.file() == snapshot.source.span.file()
                            && p.span.start() <= snapshot.source.span.start()
                            && snapshot.source.span.end() <= p.span.end()
                    })
                    && body.blocks.get(block.0).and_then(|b| b.statements.get(*at))
                        == Some(snapshot)
                    && writes.get(place.0 .0) == Some(&1)
                    && arguments.get(parameter) == Some(&Operand::Place(*place))
                    && body.locals.get(place.0 .0).is_some_and(|l| {
                        l.definition.is_none()
                            && l.source == snapshot.source
                            && signature.parameters.get(parameter) == Some(&l.ty)
                    });
                previous = Some((parameter, *at));
                if !valid {
                    self.report(Violation::InvalidArguments);
                }
            }
            if seen.iter().any(|filled| !filled) {
                self.report(Violation::InvalidArguments);
            }
        }
    }

    fn check_named_constructors(&mut self, body: &Body) {
        let module = self.module;
        let mut writes = vec![0usize; body.locals.len()];
        for block in &body.blocks {
            for statement in &block.statements {
                let StatementKind::Assign(place, ref value) = statement.kind;
                if dropped_owner(value).is_some() {
                    continue;
                }
                if let Some(n) = writes.get_mut(place.0 .0) {
                    *n += 1;
                }
            }
            if let Some(Terminator {
                kind: TerminatorKind::Call { destination, .. },
                ..
            }) = &block.terminator
            {
                if let Some(n) = writes.get_mut(destination.0 .0) {
                    *n += 1;
                }
            }
        }
        for (_, c) in module
            .named_constructors
            .range((body.callee.0, 0)..=(body.callee.0, usize::MAX))
        {
            self.source = Some(c.source);
            self.block = Some(c.block);
            let StatementKind::Assign(_, Rvalue::Aggregate(structure, fields)) = &c.aggregate.kind
            else {
                self.report(Violation::InvalidArguments);
                continue;
            };
            let Some(shape) = module.structs_original.get(structure) else {
                self.report(Violation::InvalidType);
                continue;
            };
            if c.mapping.structure != *structure
                || c.mapping.fields.len() != fields.len()
                || c.snapshots.len() != fields.len()
                || c.mapping.arguments.len() != fields.len()
                || shape.fields.len() != fields.len()
                || module.sources.get(c.source.hir.0) != Some(&c.source)
                || module.constructor_provenance.get(&c.source.hir.0) != Some(structure)
                || body
                    .blocks
                    .get(c.block.0)
                    .and_then(|b| b.statements.get(c.at))
                    != Some(&c.aggregate)
            {
                self.report(Violation::InvalidArguments);
                continue;
            }
            let mut seen = vec![false; fields.len()];
            for ((field, argument), (block, at, snapshot)) in c
                .mapping
                .fields
                .iter()
                .zip(&c.mapping.arguments)
                .zip(&c.snapshots)
            {
                let StatementKind::Assign(place, Rvalue::Use(_) | Rvalue::Take(_)) = &snapshot.kind
                else {
                    self.report(Violation::InvalidArguments);
                    continue;
                };
                let once = writes.get(place.0 .0) == Some(&1);
                let valid = field.structure == *structure
                    && seen.get_mut(field.index).is_some_and(|s| {
                        let valid = !*s;
                        *s = true;
                        valid
                    })
                    && fields.get(field.index) == Some(&Operand::Place(*place))
                    && once
                    && module.sources.get(argument.0) == Some(&snapshot.source)
                    && snapshot.source.span.file() == c.source.span.file()
                    && snapshot.source.span.start() >= c.source.span.start()
                    && snapshot.source.span.end() <= c.source.span.end()
                    && body.blocks.get(block.0).and_then(|b| b.statements.get(*at))
                        == Some(snapshot)
                    && body.locals.get(place.0 .0).is_some_and(|l| {
                        l.definition.is_none()
                            && l.source == snapshot.source
                            && shape.fields.get(field.index).map(|f| f.ty) == Some(l.ty)
                    });
                if !valid {
                    self.report(Violation::InvalidArguments);
                }
            }
            if seen.iter().any(|v| !v) {
                self.report(Violation::InvalidArguments);
            }
        }
    }

    fn check_tries(&mut self, body: &Body) {
        let module = self.module;
        if let Some(control) = module.try_controls.get(&body.callee.0) {
            if control.source != body.source
                || control.entry != body.entry
                || control.terminators.len() != body.blocks.len()
                || control
                    .terminators
                    .iter()
                    .zip(&body.blocks)
                    .any(|(t, b)| t != &b.terminator)
            {
                self.report(Violation::InvalidSource);
            }
        }
        // Count static definitions once: a loop may execute one definition repeatedly.
        let mut writes = vec![0usize; body.locals.len()];
        for block in &body.blocks {
            for statement in &block.statements {
                let StatementKind::Assign(p, value) = &statement.kind;
                if dropped_owner(value).is_some() {
                    continue;
                }
                if let Some(n) = writes.get_mut(p.0 .0) {
                    *n += 1;
                }
            }
            if let Some(Terminator {
                kind: TerminatorKind::Call { destination, .. },
                ..
            }) = &block.terminator
            {
                if let Some(n) = writes.get_mut(destination.0 .0) {
                    *n += 1;
                }
            }
        }
        for (_, c) in module
            .try_certificates
            .range((body.callee.0, 0)..=(body.callee.0, usize::MAX))
        {
            self.source = Some(c.source);
            self.block = Some(c.dispatch);
            let StatementKind::Assign(snapshot, Rvalue::Use(_) | Rvalue::Take(_)) =
                &c.snapshot.kind
            else {
                self.report(Violation::InvalidSource);
                continue;
            };
            let valid_family = module
                .sums
                .get(&c.source_result)
                .zip(module.sums.get(&c.destination_result))
                .is_some_and(|(from, to)| {
                    from.family == nova_types::SumFamily::Result
                        && to.family == from.family
                        && from.arguments.len() == 2
                        && to.arguments.len() == 2
                        && from.arguments[1] == to.arguments[1]
                });
            let dispatch = body.blocks.get(c.dispatch.0);
            let StatementKind::Assign(success_value, _) = &c.success_read.kind;
            let expected = Terminator {
                source: c.source,
                kind: TerminatorKind::Try {
                    snapshot: *snapshot,
                    success: c.success,
                    error: c.error,
                },
            };
            if !valid_family
                || !module.try_controls.contains_key(&body.callee.0)
                || module.sources.get(c.source.hir.0) != Some(&c.source)
                || c.keyword.file() != c.source.span.file()
                || c.keyword.start() != c.source.span.start()
                || c.keyword.end() != c.keyword.start() + 3
                || module.callees.get(body.callee.0).map(|f| f.return_type)
                    != Some(Type::Enum(c.destination_result))
                || body
                    .locals
                    .get(snapshot.0 .0)
                    .map(|l| (l.ty, l.definition, l.source))
                    != Some((Type::Enum(c.source_result), None, c.source))
                || writes.get(snapshot.0 .0) != Some(&1)
                || writes.get(success_value.0 .0) != Some(&1)
                || dispatch.and_then(|b| b.statements.last()) != Some(&c.snapshot)
                || dispatch.and_then(|b| b.terminator.as_ref()) != Some(&expected)
                || body
                    .blocks
                    .get(c.success.0)
                    .and_then(|b| b.statements.first())
                    != Some(&c.success_read)
                || body.blocks.get(c.error.0) != Some(&c.error_body)
                || c.success == c.error
            {
                self.report(Violation::InvalidSource);
            }
        }
    }
    fn check_enum_proofs(&mut self, body: &Body) {
        use std::collections::BTreeMap;
        type Facts = BTreeMap<usize, nova_types::VariantId>;
        if body.entry.0 >= body.blocks.len() {
            return;
        }
        let mut incoming: Vec<Option<Facts>> = vec![None; body.blocks.len()];
        incoming[body.entry.0] = Some(Facts::new());
        let mut queue = VecDeque::from([body.entry]);
        while let Some(block) = queue.pop_front() {
            let mut facts = incoming[block.0].clone().expect("queued block");
            for statement in &body.blocks[block.0].statements {
                let StatementKind::Assign(place, _) = &statement.kind;
                facts.remove(&place.0 .0);
            }
            let Some(term) = &body.blocks[block.0].terminator else {
                continue;
            };
            if let TerminatorKind::Call { destination, .. } = &term.kind {
                facts.remove(&destination.0 .0);
            }
            for target in term.kind.successors() {
                if target.0 >= incoming.len() {
                    continue;
                }
                let mut edge = facts.clone();
                if let TerminatorKind::Match {
                    scrutinee: Operand::Place(receiver),
                    arms,
                } = &term.kind
                {
                    // Merge facts independently for every dispatch edge, including
                    // multiple cases redirected to one block by a transformation.
                    let variants = arms
                        .iter()
                        .filter(|(_, b)| *b == target)
                        .map(|(p, _)| match p {
                            nova_typecheck::MatchPattern::Variant(v) => Some(*v),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    edge.remove(&receiver.0 .0);
                    if let Some(Some(v)) = variants.first() {
                        if variants.iter().all(|other| *other == Some(*v)) {
                            edge.insert(receiver.0 .0, *v);
                        }
                    }
                }
                if let TerminatorKind::Try {
                    snapshot,
                    success,
                    error,
                } = &term.kind
                {
                    edge.remove(&snapshot.0 .0);
                    if success != error {
                        if let Some(Local {
                            ty: Type::Enum(e), ..
                        }) = body.locals.get(snapshot.0 .0)
                        {
                            edge.insert(
                                snapshot.0 .0,
                                nova_types::VariantId {
                                    enumeration: *e,
                                    index: usize::from(target == *error),
                                },
                            );
                        }
                    }
                }
                let next = if target == body.entry {
                    Facts::new()
                } else if let Some(old) = &incoming[target.0] {
                    old.iter()
                        .filter(|(local, v)| edge.get(local) == Some(v))
                        .map(|(&l, &v)| (l, v))
                        .collect()
                } else {
                    edge
                };
                if incoming[target.0].as_ref() != Some(&next) {
                    incoming[target.0] = Some(next);
                    queue.push_back(target);
                }
            }
        }
        for (index, block) in body.blocks.iter().enumerate() {
            let Some(mut facts) = incoming[index].clone() else {
                continue;
            };
            self.block = Some(BlockId(index));
            for statement in &block.statements {
                self.source = Some(statement.source);
                let StatementKind::Assign(place, value) = &statement.kind;
                if let Rvalue::EnumPayload(receiver, variant, _) = value {
                    let proven = match receiver {
                        Operand::Place(p) => facts.get(&p.0 .0) == Some(variant),
                        Operand::Constant(Constant::Enum(v, _)) => v == variant,
                        _ => false,
                    };
                    if !proven {
                        self.report(Violation::InactivePayload);
                    }
                }
                if let Rvalue::TakePayload(root, path) = value {
                    if !path
                        .first()
                        .is_some_and(|(variant, _)| facts.get(&root.0 .0) == Some(variant))
                    {
                        self.report(Violation::InactivePayload);
                    }
                }
                facts.remove(&place.0 .0);
            }
        }
    }

    fn check_capture_loans(
        &mut self,
        accesses: &captures::Accesses,
        reachable: &[bool],
        predecessors: &[Vec<BlockId>],
    ) {
        for (block, source, origin) in accesses.conflicts(reachable, predecessors) {
            self.block = Some(block);
            self.source = Some(source);
            self.report(Violation::CaptureConflict);
            self.errors.last_mut().unwrap().move_origin = Some(origin);
        }
    }

    fn check_array_loans(
        &mut self,
        body: &Body,
        reachable: &[bool],
        predecessors: &[Vec<BlockId>],
    ) {
        use std::collections::BTreeMap;
        let is_span = |local: LocalId| {
            body.locals.get(local.0).is_some_and(|local| {
                local.ty.span_element().is_some()
                    || nova_types::span_pair_element(local.ty, &self.module.structs).is_some()
                    || nova_types::span_option_payload(local.ty, &self.module.sums).is_some()
            })
        };
        // A span local has one static definition, even inside a loop.
        // A Use may forward the compiler temporary into the source binding.
        let mut definitions = BTreeMap::new();
        let mut call_definitions = BTreeMap::new();
        for (at, block) in body.blocks.iter().enumerate() {
            if !reachable[at] {
                continue;
            }
            for statement in &block.statements {
                let StatementKind::Assign(place, value) = &statement.kind;
                if is_span(place.0)
                    && !matches!(
                        value,
                        Rvalue::WriteSpan(..)
                            | Rvalue::ArrayFill(..)
                            | Rvalue::ArraySort(..)
                            | Rvalue::ArrayReverse(..)
                    )
                    && definitions
                        .insert(place.0, (value, statement.source))
                        .is_some()
                {
                    self.source = Some(statement.source);
                    self.report(Violation::InvalidLocal);
                    return;
                }
            }
            if let Some(Terminator {
                kind:
                    TerminatorKind::Call {
                        callee,
                        arguments,
                        destination,
                        ..
                    },
                source,
            }) = &block.terminator
            {
                if is_span(destination.0) {
                    let argument = self
                        .module
                        .call_signature(callee)
                        .and_then(|signature| signature.span_return_origin())
                        .and_then(|index| arguments.get(index));
                    let Some(Operand::Place(parent)) = argument else {
                        self.source = Some(*source);
                        self.report(Violation::InvalidArguments);
                        return;
                    };
                    if call_definitions
                        .insert(destination.0, (parent.0, *source))
                        .is_some()
                    {
                        self.source = Some(*source);
                        self.report(Violation::InvalidLocal);
                        return;
                    }
                }
            }
        }
        if call_definitions
            .keys()
            .any(|local| definitions.contains_key(local))
        {
            self.report(Violation::InvalidLocal);
            return;
        }
        let mut origins = BTreeMap::new();
        let mut loans = BTreeMap::new();
        let mut parents = BTreeMap::new();
        let parameters: BTreeSet<_> = body
            .parameters
            .iter()
            .copied()
            .filter(|&local| is_span(local))
            .collect();
        for &local in &parameters {
            let info = &body.locals[local.0];
            loans.insert(local, local);
            origins.insert(local, (None, info.source, matches!(info.ty, Type::Span(_))));
        }
        let definitions_with_sources = definitions
            .iter()
            .map(|(&local, &(_, source))| (local, source))
            .chain(
                call_definitions
                    .iter()
                    .map(|(&local, &(_, source))| (local, source)),
            );
        for (local, source) in definitions_with_sources {
            let mut cursor = local;
            let mut first_slice = None;
            let mut remaining = definitions.len() + call_definitions.len();
            while remaining > 0 {
                remaining -= 1;
                if let Some(&(parent, origin)) = call_definitions.get(&cursor) {
                    first_slice.get_or_insert((cursor, origin));
                    parents.insert(cursor, parent);
                    cursor = parent;
                    continue;
                }
                let Some(&(value, origin)) = definitions.get(&cursor) else {
                    break;
                };
                match value {
                    Rvalue::BorrowArray(owner)
                    | Rvalue::BorrowArrayMut(owner)
                    | Rvalue::BorrowString(owner, _)
                    | Rvalue::BorrowGuard(owner, _, _) => {
                        let (loan, origin) = first_slice.unwrap_or((cursor, origin));
                        loans.insert(local, loan);
                        origins.insert(
                            local,
                            (
                                Some(owner.0),
                                origin,
                                matches!(
                                    value,
                                    Rvalue::BorrowArrayMut(_) | Rvalue::BorrowGuard(_, _, true)
                                ),
                            ),
                        );
                        break;
                    }
                    Rvalue::Use(Operand::Place(alias)) => cursor = alias.0,
                    Rvalue::SpanIter(Operand::Place(alias))
                    | Rvalue::SpanWindow(Operand::Place(alias), ..)
                    | Rvalue::SpanSlice(Operand::Place(alias), _, _)
                    | Rvalue::SpanSplit(Operand::Place(alias), _, _)
                    | Rvalue::SpanAt(Operand::Place(alias), _, _)
                    | Rvalue::SpanGet(Operand::Place(alias), _, _)
                    | Rvalue::EnumPayload(Operand::Place(alias), _, _)
                    | Rvalue::Project(Operand::Place(alias), _) => {
                        first_slice.get_or_insert((cursor, origin));
                        parents.insert(cursor, alias.0);
                        cursor = alias.0;
                    }
                    _ => break,
                }
            }
            if parameters.contains(&cursor) {
                let (_, origin, exclusive) = origins[&cursor];
                let (loan, origin) = first_slice.unwrap_or((cursor, origin));
                loans.insert(local, loan);
                origins.insert(local, (None, origin, exclusive));
            }
            if !origins.contains_key(&local) {
                self.source = Some(source);
                self.report(Violation::InvalidLocal);
                return;
            }
        }

        let suspends = |child: LocalId, parent: LocalId| {
            let Some(&parent) = loans.get(&parent) else {
                return false;
            };
            let mut cursor = child;
            while let Some(ancestor) = loans.get(&cursor).and_then(|loan| parents.get(loan)) {
                if loans.get(ancestor) == Some(&parent) {
                    return true;
                }
                cursor = *ancestor;
            }
            false
        };
        let return_origin = self
            .module
            .callees
            .get(body.callee.0)
            .and_then(Callee::span_return_origin)
            .and_then(|index| body.parameters.get(index).copied());
        let valid_return = |local| {
            return_origin.is_some_and(|parameter| {
                loans.get(&local) == Some(&parameter) || suspends(local, parameter)
            })
        };
        let second_view = |value: &Rvalue| match value {
            Rvalue::CollectionPairs(_, Some(Operand::Place(dest)), _)
            | Rvalue::ArrayCopyTo(_, dest)
                if is_span(dest.0) =>
            {
                Some(dest.0)
            }
            _ => None,
        };
        let reads_view = |value: &Rvalue| match value {
            Rvalue::Use(Operand::Place(place))
            | Rvalue::ArrayInsertRange(Operand::Place(place), ..)
            | Rvalue::ArrayCopyTo(Operand::Place(place), _)
            | Rvalue::CheckedIndex(Operand::Place(place), _)
            | Rvalue::SpanIter(Operand::Place(place))
            | Rvalue::SpanWindow(Operand::Place(place), ..)
            | Rvalue::SpanSlice(Operand::Place(place), _, _)
            | Rvalue::SpanSplit(Operand::Place(place), _, _)
            | Rvalue::SpanAt(Operand::Place(place), _, _)
            | Rvalue::SpanGet(Operand::Place(place), _, _)
            | Rvalue::EnumPayload(Operand::Place(place), _, _)
            | Rvalue::Project(Operand::Place(place), _)
            | Rvalue::CollectionFold {
                source: Operand::Place(place),
                ..
            }
            | Rvalue::CollectionPairs(Operand::Place(place), ..)
            | Rvalue::CollectionMap(Operand::Place(place), ..)
            | Rvalue::CollectionPredicate(Operand::Place(place), ..)
            | Rvalue::ForEach(Operand::Place(place), _, _)
            | Rvalue::MapLength(Operand::Place(place))
            | Rvalue::CollectionSearch(Operand::Place(place), ..)
            | Rvalue::CollectionIsEmpty(Operand::Place(place))
            | Rvalue::ArrayLength(Operand::Place(place))
            | Rvalue::RandomFillSecure(Operand::Place(place), _)
            | Rvalue::FileRead(_, Operand::Place(place), _)
            | Rvalue::FileWrite(_, Operand::Place(place), _)
            | Rvalue::Stream(_, Some(Operand::Place(place)), _)
            | Rvalue::ArrayFill(place, ..)
            | Rvalue::ArraySort(place)
            | Rvalue::ArrayReverse(place)
            | Rvalue::ArraySwap(place, ..)
            | Rvalue::ArraySet(place, ..)
            | Rvalue::WriteSpan(place, _, _)
                if is_span(place.0) =>
            {
                Some(place.0)
            }
            _ => None,
        };
        let span_arguments = |term: &Terminator| match &term.kind {
            TerminatorKind::Call { arguments, .. } => arguments
                .iter()
                .filter_map(|argument| {
                    if let Operand::Place(Place(local)) = argument {
                        return is_span(*local).then_some(*local);
                    }
                    None
                })
                .collect::<Vec<_>>(),
            TerminatorKind::Return(Operand::Place(Place(local)))
                if is_span(*local) && valid_return(*local) =>
            {
                vec![*local]
            }
            _ => vec![],
        };
        let count = body.blocks.len();
        let mut live_in = vec![BTreeSet::new(); count];
        // Derive exits from successor entries. Keeping a second set per block
        // would clone every live view on each fixed-point revisit.
        let successor_views = |block: &BasicBlockData, live_in: &[BTreeSet<LocalId>]| {
            let mut live = BTreeSet::new();
            if let Some(term) = &block.terminator {
                for next in term.kind.successors() {
                    if let Some(incoming) = live_in.get(next.0) {
                        live.extend(incoming);
                    }
                }
            }
            live
        };
        let mut queue = (0..count)
            .rev()
            .filter(|&at| reachable[at])
            .collect::<VecDeque<_>>();
        let mut queued = reachable.to_vec();
        while let Some(at) = queue.pop_front() {
            queued[at] = false;
            self.stats.block_visits += 1;
            let block = &body.blocks[at];
            let mut live = successor_views(block, &live_in);
            if let Some(term) = &block.terminator {
                if let TerminatorKind::Call { destination, .. } = &term.kind {
                    live.remove(&destination.0);
                }
                live.extend(span_arguments(term));
            }
            for statement in block.statements.iter().rev() {
                let StatementKind::Assign(place, value) = &statement.kind;
                live.remove(&place.0);
                live.extend(reads_view(value));
                live.extend(second_view(value));
            }
            if live_in[at] != live {
                live_in[at] = live;
                for pred in &predecessors[at] {
                    if !queued[pred.0] {
                        queue.push_back(pred.0);
                        queued[pred.0] = true;
                    }
                }
            }
        }
        for (at, block) in body.blocks.iter().enumerate() {
            if !reachable[at] {
                continue;
            }
            self.block = Some(BlockId(at));
            let mut live = successor_views(block, &live_in);
            self.stats.peak_live_views = self.stats.peak_live_views.max(live.len());
            if let Some(term) = &block.terminator {
                let operands = match &term.kind {
                    TerminatorKind::Call { arguments, .. } => arguments.as_slice(),
                    TerminatorKind::Return(value) => std::slice::from_ref(value),
                    _ => &[],
                };
                if let TerminatorKind::Return(Operand::Place(Place(local))) = term.kind {
                    if is_span(local) && !valid_return(local) {
                        self.source = Some(term.source);
                        self.report(Violation::EscapingSpan);
                        self.errors.last_mut().expect("reported escape").move_origin =
                            origins.get(&local).map(|&(_, source, _)| source);
                    }
                }
                if let TerminatorKind::Call { destination, .. } = &term.kind {
                    live.remove(&destination.0);
                }
                let spans = span_arguments(term);
                live.extend(&spans);
                self.stats.peak_live_views = self.stats.peak_live_views.max(live.len());
                if let Some(origin) = live.iter().find_map(|local| {
                    let &(owner, origin, exclusive) = origins.get(local)?;
                    let reads_owner =
                        owner.is_some_and(|owner| operands.contains(&Operand::Place(Place(owner))));
                    let reads_suspended_parent = spans.iter().any(|&span| suspends(*local, span));
                    (exclusive && (reads_owner || reads_suspended_parent)).then_some(origin)
                }) {
                    self.report_loan_conflict(term.source, origin);
                }
                let mut passed = BTreeMap::new();
                for local in spans {
                    let Some(&loan) = loans.get(&local) else {
                        continue;
                    };
                    let mutable = matches!(body.locals[local.0].ty, Type::Span(_));
                    if let Some(previous_mutable) = passed.insert(loan, mutable) {
                        if mutable || previous_mutable {
                            self.report_loan_conflict(term.source, origins[&local].1);
                            break;
                        }
                    }
                }
            }
            for (before, statement) in block.statements.iter().enumerate().rev() {
                let StatementKind::Assign(destination, value) = &statement.kind;
                let changed = match value {
                    Rvalue::Take(source)
                    | Rvalue::ArrayInsertRange(_, source, _)
                    | Rvalue::ArrayCopyTo(_, source)
                    | Rvalue::ArraySwap(source, ..)
                    | Rvalue::ArrayRetain(source, _)
                    | Rvalue::ArrayResize(source, ..)
                    | Rvalue::ArrayInsert(source, ..)
                    | Rvalue::CollectionSearch(
                        Operand::Place(source),
                        _,
                        crate::SearchMode::RemoveFirst,
                        _,
                    )
                    | Rvalue::ArrayRemoveRange(source, ..)
                    | Rvalue::ArraySet(source, ..)
                    | Rvalue::MapUpdate(source, ..)
                    | Rvalue::StringEdit(source, ..)
                    | Rvalue::BuilderInsert(source, ..)
                    | Rvalue::BuilderRemove(source, ..)
                    | Rvalue::ArrayRemove(source, ..)
                    | Rvalue::ArrayPop(source, _)
                    | Rvalue::BorrowChange(source, _)
                    | Rvalue::BorrowArrayMut(source)
                    | Rvalue::BorrowGuard(source, _, true) => Some(source.0),
                    _ => dropped_owner(value).map(|owner| owner.0),
                };
                let read = match value {
                    Rvalue::Use(Operand::Place(place))
                    | Rvalue::ArrayInsertRange(Operand::Place(place), ..)
                    | Rvalue::ArrayCopyTo(Operand::Place(place), _)
                    | Rvalue::CheckedIndex(Operand::Place(place), _)
                    | Rvalue::CollectionFold {
                        source: Operand::Place(place),
                        ..
                    }
                    | Rvalue::CollectionPairs(Operand::Place(place), ..)
                    | Rvalue::CollectionMap(Operand::Place(place), ..)
                    | Rvalue::CollectionPredicate(Operand::Place(place), ..)
                    | Rvalue::ForEach(Operand::Place(place), _, _)
                    | Rvalue::MapLength(Operand::Place(place))
                    | Rvalue::CollectionSearch(Operand::Place(place), ..)
                    | Rvalue::CollectionIsEmpty(Operand::Place(place))
                    | Rvalue::ArrayLength(Operand::Place(place))
                    | Rvalue::ArrayCapacity(Operand::Place(place))
                    | Rvalue::BorrowArray(place)
                    | Rvalue::BorrowGuard(place, _, false)
                    | Rvalue::BorrowString(place, _) => Some(place.0),
                    _ => None,
                };
                let second_read = match value {
                    Rvalue::CollectionPairs(_, Some(Operand::Place(p)), _) => Some(p.0),
                    _ => None,
                };
                // Both views must remain valid throughout a copy or zip, including
                // the last use of either operand.
                let other_view = second_view(value);
                if matches!(
                    value,
                    Rvalue::CollectionPairs(..)
                        | Rvalue::ArrayInsertRange(..)
                        | Rvalue::ArrayCopyTo(..)
                ) {
                    live.extend(reads_view(value));
                    live.extend(other_view);
                }
                // Destructuring reads each half from the internal pair while the
                // other half may already be live. Their ranges are disjoint.
                let accessed_span = if matches!(value, Rvalue::Project(..)) {
                    None
                } else {
                    reads_view(value)
                };
                if let Some(origin) = live.iter().find_map(|local| {
                    let &(owner, origin, exclusive) = origins.get(local)?;
                    (*local != destination.0
                        && (owner.is_some_and(|owner| {
                            destination.0 == owner
                                || changed == Some(owner)
                                || (exclusive
                                    && (read == Some(owner) || second_read == Some(owner)))
                        }) || (exclusive
                            && (accessed_span.is_some_and(|parent| suspends(*local, parent))
                                || other_view.is_some_and(|parent| suspends(*local, parent))))))
                    .then_some(origin)
                }) {
                    self.report_loan_conflict(statement.source, origin);
                }
                live.remove(&destination.0);
                live.extend(reads_view(value));
                self.stats.peak_live_views = self.stats.peak_live_views.max(live.len());
                if let Some(accesses) = self.module.capture_accesses.get(&body.callee.0) {
                    for (root, write, source) in accesses.starts_at(BlockId(at), before) {
                        if let Some(origin) = live.iter().find_map(|local| {
                            let &(owner, origin, exclusive) = origins.get(local)?;
                            (owner == Some(root) && (exclusive || write)).then_some(origin)
                        }) {
                            self.report_loan_conflict(source, origin);
                        }
                    }
                }
            }
        }
    }

    fn report_loan_conflict(&mut self, source: SourceInfo, origin: SourceInfo) {
        self.source = Some(source);
        self.report(Violation::BorrowConflict);
        self.errors
            .last_mut()
            .expect("reported loan conflict")
            .move_origin = Some(origin);
    }

    fn check_initialization(&mut self, body: &Body) {
        let count = body.blocks.len();
        let initializer = self.module.initializer_slots.get(&body.callee.0);
        if body.entry.0 >= count {
            return;
        }
        let mut reachable = vec![false; count];
        let mut pending = vec![body.entry];
        let mut predecessors = vec![vec![]; count];
        while let Some(block) = pending.pop() {
            if reachable[block.0] {
                continue;
            }
            reachable[block.0] = true;
            if let Some(term) = &body.blocks[block.0].terminator {
                for target in initialization_successors(term, initializer.is_some()) {
                    if target.0 < count {
                        predecessors[target.0].push(block);
                        pending.push(target);
                    }
                }
            }
        }
        // Avoid allocating the larger loan-analysis frames on small stacks
        // for functions with no views or closure environments.
        if body.locals.iter().any(|local| {
            local.ty.span_element().is_some()
                || nova_types::span_pair_element(local.ty, &self.module.structs).is_some()
                || nova_types::span_option_payload(local.ty, &self.module.sums).is_some()
        }) {
            self.check_array_loans(body, &reachable, &predecessors);
        }
        if let Some(accesses) = self.module.capture_accesses.get(&body.callee.0) {
            self.check_capture_loans(accesses, &reachable, &predecessors);
        }
        let field_locals =
            initializer.map(|(_, slots)| slots.iter().map(|slot| slot.0).collect::<BTreeSet<_>>());
        if let Some((owner, slots)) = initializer {
            self.check_let_field_writes(body, *owner, slots, &reachable);
        }
        // Must-initialized analysis: intersect incoming edge facts. Parameters
        // are the entry boundary; a Call destination is defined only on its edge.
        // Bitsets avoid a BTreeSet per (block, local) for large flat inputs.
        let words = body.locals.len().div_ceil(64);
        let top = vec![u64::MAX; words];
        let mut entry = vec![0; words];
        for local in &body.parameters {
            set(&mut entry, *local);
        }
        let mut incoming = vec![top.clone(); count];
        let mut outgoing = vec![top; count];
        let mut queue = (0..count)
            .filter(|&b| reachable[b])
            .collect::<VecDeque<_>>();
        let mut queued = reachable.clone();
        while let Some(index) = queue.pop_front() {
            queued[index] = false;
            let mut state = if index == body.entry.0 {
                entry.clone()
            } else {
                vec![u64::MAX; words]
            };
            for pred in &predecessors[index] {
                for (word, &other) in state.iter_mut().zip(&outgoing[pred.0]) {
                    *word &= other;
                }
            }
            incoming[index] = state.clone();
            for statement in &body.blocks[index].statements {
                let StatementKind::Assign(place, ref value) = statement.kind;
                if let Rvalue::Take(Place(local)) = value {
                    clear(&mut state, *local);
                }
                for operand in stored_owners(self.module, body, value) {
                    clear(&mut state, operand.0);
                }
                if dropped_owner(value).is_some() {
                    clear(&mut state, place.0);
                } else {
                    set(&mut state, place.0);
                }
            }
            if let Some(Terminator {
                kind:
                    TerminatorKind::Call {
                        callee,
                        arguments,
                        destination,
                        ..
                    },
                ..
            }) = &body.blocks[index].terminator
            {
                if let Some(signature) = self.module.call_signature(callee) {
                    for at in self.module.owned_argument_transfers(signature) {
                        if let Some(Operand::Place(place)) = arguments.get(at) {
                            clear(&mut state, place.0);
                        }
                    }
                }
                set(&mut state, destination.0);
            }
            if outgoing[index] != state {
                outgoing[index] = state;
                if let Some(term) = &body.blocks[index].terminator {
                    for target in initialization_successors(term, initializer.is_some()) {
                        if target.0 < count && !queued[target.0] {
                            queue.push_back(target.0);
                            queued[target.0] = true;
                        }
                    }
                }
            }
        }
        for index in 0..count {
            if !reachable[index] {
                continue;
            }
            self.block = Some(BlockId(index));
            let mut state = incoming[index].clone();
            let block = &body.blocks[index];
            let read = |validator: &mut Self, state: &[u64], operand: &Operand, before: usize| {
                let Operand::Place(Place(local)) = operand else {
                    return;
                };
                if state
                    .get(local.0 / 64)
                    .map_or(true, |word| word & (1 << (local.0 % 64)) == 0)
                {
                    if field_locals
                        .as_ref()
                        .is_some_and(|fields| fields.contains(local))
                    {
                        validator.report(Violation::UninitializedField);
                        validator.errors.last_mut().unwrap().move_origin =
                            body.locals.get(local.0).map(|field| field.source);
                        return;
                    }
                    match reaching_move(body, &predecessors, *local, index, before) {
                        Some(origin) => {
                            validator.report(Violation::MovedRead);
                            validator
                                .errors
                                .last_mut()
                                .expect("reported move")
                                .move_origin = origin;
                        }
                        None => validator.report(Violation::UninitializedRead),
                    }
                }
            };
            for (before, statement) in block.statements.iter().enumerate() {
                self.source = Some(statement.source);
                let StatementKind::Assign(place, value) = &statement.kind;
                match value {
                    Rvalue::BuilderNew | Rvalue::MapNew(..) => {}
                    Rvalue::EnumPayload(op, _, _)
                    | Rvalue::Use(op)
                    | Rvalue::SharedNew(_, op)
                    | Rvalue::HandleClone(op)
                    | Rvalue::Downgrade(op)
                    | Rvalue::Upgrade(op, _)
                    | Rvalue::SharedGet(op)
                    | Rvalue::PointerIsNull(op)
                    | Rvalue::IntegerAbs(op)
                    | Rvalue::Sign(op)
                    | Rvalue::FloatAbs(op)
                    | Rvalue::FloatIsNan(op)
                    | Rvalue::FloatIsInfinite(op)
                    | Rvalue::FloatIsFinite(op)
                    | Rvalue::BitCount(op, _)
                    | Rvalue::SwapBytes(op)
                    | Rvalue::FloatMath(op, None, _)
                    | Rvalue::FloatRound(op, _)
                    | Rvalue::CharIsAscii(op)
                    | Rvalue::SumIsVariant(op, _)
                    | Rvalue::StringTransform(op, _)
                    | Rvalue::StringSplit(op, None, _)
                    | Rvalue::StringIsValidUtf8(op)
                    | Rvalue::StringToUtf8(op, _)
                    | Rvalue::StringCapacity(op)
                    | Rvalue::ToBuilder(op)
                    | Rvalue::BuilderLength(op)
                    | Rvalue::BuilderCapacity(op)
                    | Rvalue::BuilderText(op)
                    | Rvalue::StringChars(op, _)
                    | Rvalue::StringScalarLength(op)
                    | Rvalue::StringGraphemeLength(op)
                    | Rvalue::StringByteLength(op)
                    | Rvalue::StringIsBlank(op)
                    | Rvalue::StringIsEmpty(op)
                    | Rvalue::StringFromUtf8(op, _)
                    | Rvalue::ExactConvert(op, _, _)
                    | Rvalue::FloatParse(op, _, _)
                    | Rvalue::IntegerParse(op, None, _, _)
                    | Rvalue::EnvironmentGet(op, _)
                    | Rvalue::DurationFrom(_, op)
                    | Rvalue::DurationAs(_, op)
                    | Rvalue::LocalOffset(op, _)
                    | Rvalue::Clock(_, Some(op))
                    | Rvalue::RandomFillSecure(op, _)
                    | Rvalue::RandomSeeded(op)
                    | Rvalue::RandomNext(op, _)
                    | Rvalue::AtomicNew(op, _)
                    | Rvalue::ThreadSpawn(_, op, _)
                    | Rvalue::ThreadJoin(op, _)
                    | Rvalue::MutexNew(op, _)
                    | Rvalue::MutexLock(op, _)
                    | Rvalue::FileClose(op, _)
                    | Rvalue::FileFlush(op, _)
                    | Rvalue::Stream(_, Some(op), _)
                    | Rvalue::MapLength(op)
                    | Rvalue::SpanIter(op)
                    | Rvalue::SpanGet(op, SpanIndex::Last, _)
                    | Rvalue::CollectionIsEmpty(op)
                    | Rvalue::ArrayLength(op)
                    | Rvalue::ArrayCapacity(op)
                    | Rvalue::Project(op, _)
                    | Rvalue::Unary(_, op)
                    | Rvalue::Widen(op, _)
                    | Rvalue::CheckedCast(op, _)
                    | Rvalue::NumericConvert(op, _) => read(self, &state, op, before),
                    Rvalue::TakePayload(root, _) => {
                        read(self, &state, &Operand::Place(*root), before)
                    }
                    Rvalue::ArrayRetain(root, callback) => {
                        read(self, &state, &Operand::Place(*root), before);
                        read(self, &state, callback, before);
                    }
                    Rvalue::CollectionFold {
                        source,
                        seed,
                        callback,
                        ..
                    } => {
                        read(self, &state, source, before);
                        if let Some(init) = seed {
                            read(self, &state, init, before);
                        }
                        read(self, &state, callback, before);
                    }
                    Rvalue::CollectionPairs(source, right, _) => {
                        read(self, &state, source, before);
                        if let Some(rhs) = right {
                            read(self, &state, rhs, before);
                        }
                    }
                    Rvalue::ForEach(left, right, fields) => {
                        read(self, &state, left, before);
                        read(self, &state, right, before);
                        for &field in fields {
                            read(self, &state, &Operand::Place(Place(field)), before);
                        }
                    }
                    Rvalue::Clamp(x, a, b) => {
                        for op in [x, a, b] {
                            read(self, &state, op, before);
                        }
                    }
                    Rvalue::Extremum { left, right, .. }
                    | Rvalue::IntegerChecked(_, left, right, _)
                    | Rvalue::Rotate {
                        value: left,
                        amount: right,
                        ..
                    }
                    | Rvalue::IntegerSaturating(_, left, right)
                    | Rvalue::IntegerWrapping(_, left, right)
                    | Rvalue::IntegerParse(left, Some(right), _, _)
                    | Rvalue::IntegerFormat(left, right, _)
                    | Rvalue::StringFormat(left, right, _)
                    | Rvalue::StringJoin(left, right)
                    | Rvalue::StringRepeat(left, right)
                    | Rvalue::StringSplit(left, Some(right), _)
                    | Rvalue::StringCount(left, right)
                    | Rvalue::StringSplitOnce(left, right, _)
                    | Rvalue::StringIndex(left, right, ..)
                    | Rvalue::FloatMath(left, Some(right), _)
                    | Rvalue::CollectionMap(left, right, _)
                    | Rvalue::CollectionPredicate(left, right, _)
                    | Rvalue::CollectionSearch(left, right, ..)
                    | Rvalue::StringSearch(left, right, _)
                    | Rvalue::StringScalarAt(left, right, _)
                    | Rvalue::Binary(_, left, right)
                    | Rvalue::DurationSince(left, right)
                    | Rvalue::FileOpen(left, right, _)
                    | Rvalue::FileRead(left, right, _)
                    | Rvalue::FileWrite(left, right, _)
                    | Rvalue::CheckedIndex(left, right) => {
                        read(self, &state, left, before);
                        read(self, &state, right, before);
                    }
                    Rvalue::Update(receiver, _, value) => {
                        read(self, &state, receiver, before);
                        read(self, &state, value, before);
                    }
                    Rvalue::FileCursor(_, path, data, _) | Rvalue::FilePath(_, path, data, _) => {
                        read(self, &state, path, before);
                        if let Some(v) = data {
                            read(self, &state, v, before);
                        }
                    }
                    Rvalue::ArrayUpdate(array, index, value) => {
                        read(self, &state, &Operand::Place(*array), before);
                        read(self, &state, index, before);
                        read(self, &state, value, before);
                    }
                    Rvalue::Atomic(_, receiver, arguments, _) => {
                        read(self, &state, receiver, before);
                        for argument in arguments {
                            read(self, &state, argument, before);
                        }
                    }
                    Rvalue::StringPad(string, start, end, _)
                    | Rvalue::StringReplace(string, start, end, _)
                    | Rvalue::StringSliceScalars(string, start, end, ..)
                    | Rvalue::StringSliceBytes(string, start, end, _) => {
                        read(self, &state, string, before);
                        read(self, &state, start, before);
                        read(self, &state, end, before);
                    }
                    Rvalue::ArrayUpdatePath(array, indices, value) => {
                        read(self, &state, &Operand::Place(*array), before);
                        for (index, _) in indices {
                            read(self, &state, index, before);
                        }
                        read(self, &state, value, before);
                    }
                    Rvalue::UpdatePlace(root, path, _) | Rvalue::BorrowChange(root, path) => {
                        read(self, &state, &Operand::Place(*root), before);
                        for step in path {
                            if let PlaceProjection::Index(index, _) = step {
                                read(self, &state, index, before);
                            }
                        }
                        if let Rvalue::UpdatePlace(_, _, replacement) = value {
                            read(self, &state, replacement, before);
                        }
                    }
                    Rvalue::BuilderWrite(array, _, value)
                    | Rvalue::ArrayFill(array, value)
                    | Rvalue::ArrayRemove(array, value, ..)
                    | Rvalue::ArrayPush(array, value)
                    | Rvalue::ArrayReserve(array, value) => {
                        read(self, &state, &Operand::Place(*array), before);
                        read(self, &state, value, before);
                    }
                    Rvalue::SpanSplit(span, index, _)
                    | Rvalue::SpanAt(span, index, _)
                    | Rvalue::SpanGet(
                        span,
                        SpanIndex::Find {
                            predicate: index, ..
                        },
                        _,
                    )
                    | Rvalue::SpanGet(span, SpanIndex::At(index), _) => {
                        read(self, &state, span, before);
                        read(self, &state, index, before);
                    }
                    Rvalue::SpanWindow(span, count, _) => {
                        read(self, &state, span, before);
                        read(self, &state, count, before);
                    }
                    Rvalue::SpanSlice(span, start, end) => {
                        read(self, &state, span, before);
                        read(self, &state, start, before);
                        read(self, &state, end, before);
                    }
                    Rvalue::ArrayInsertRange(src, dest, _) | Rvalue::ArrayCopyTo(src, dest) => {
                        if let Rvalue::ArrayInsertRange(_, _, Some(index)) = value {
                            read(self, &state, index, before);
                        }
                        read(self, &state, src, before);
                        read(self, &state, &Operand::Place(*dest), before);
                    }
                    Rvalue::ArraySwap(span, index, value)
                    | Rvalue::ArrayResize(span, index, value)
                    | Rvalue::ArrayInsert(span, index, value)
                    | Rvalue::ArrayRemoveRange(span, index, value)
                    | Rvalue::ArraySet(span, index, value)
                    | Rvalue::WriteSpan(span, index, value) => {
                        read(self, &state, &Operand::Place(*span), before);
                        read(self, &state, index, before);
                        read(self, &state, value, before);
                    }
                    Rvalue::StringEdit(root, _, args) => {
                        read(self, &state, &Operand::Place(*root), before);
                        for arg in args {
                            read(self, &state, arg, before);
                        }
                    }
                    Rvalue::BuilderInsert(root, index, arg)
                    | Rvalue::BuilderRemove(root, index, arg) => {
                        read(self, &state, &Operand::Place(*root), before);
                        read(self, &state, index, before);
                        read(self, &state, arg, before);
                    }
                    Rvalue::MapUpdate(root, key, item, _) => {
                        read(self, &state, &Operand::Place(*root), before);
                        read(self, &state, key, before);
                        if let Some(op) = item {
                            read(self, &state, op, before);
                        }
                    }
                    Rvalue::BuilderClear(array)
                    | Rvalue::ArraySort(array)
                    | Rvalue::ArrayClear(array)
                    | Rvalue::ArrayShrink(array)
                    | Rvalue::ArrayReverse(array)
                    | Rvalue::ArrayPop(array, _)
                    | Rvalue::BorrowArray(array)
                    | Rvalue::BorrowGuard(array, _, _)
                    | Rvalue::BorrowString(array, _)
                    | Rvalue::BorrowArrayMut(array) => {
                        read(self, &state, &Operand::Place(*array), before)
                    }
                    Rvalue::DropArray(_)
                    | Rvalue::DropOption(_)
                    | Rvalue::DropResult(_)
                    | Rvalue::DropProduct(_)
                    | Rvalue::DropEnum(_)
                    | Rvalue::DropHandle(_)
                    | Rvalue::DropString(_)
                    | Rvalue::FunctionPointer(..)
                    | Rvalue::Clock(_, None)
                    | Rvalue::Stream(_, None, _) => {}
                    Rvalue::Take(source) => {
                        read(self, &state, &Operand::Place(*source), before);
                        clear(&mut state, source.0);
                    }
                    Rvalue::Enum(_, parts)
                    | Rvalue::Aggregate(_, parts)
                    | Rvalue::Array(_, parts)
                    | Rvalue::ForeignCall(_, parts)
                    | Rvalue::Interpolate(parts)
                    | Rvalue::FormattedInterpolate(parts, _) => {
                        for part in parts {
                            read(self, &state, part, before);
                        }
                    }
                }
                for operand in stored_owners(self.module, body, value) {
                    clear(&mut state, operand.0);
                }
                if dropped_owner(value).is_some() {
                    clear(&mut state, place.0);
                } else {
                    set(&mut state, place.0);
                }
            }
            if let Some(term) = &body.blocks[index].terminator {
                self.source = Some(term.source);
                match &term.kind {
                    TerminatorKind::Try { snapshot, .. } => read(
                        self,
                        &state,
                        &Operand::Place(*snapshot),
                        block.statements.len(),
                    ),
                    TerminatorKind::Match { scrutinee: op, .. }
                    | TerminatorKind::SumPanic {
                        message: Some(op), ..
                    }
                    | TerminatorKind::Return(op)
                    | TerminatorKind::Branch { condition: op, .. } => {
                        read(self, &state, op, block.statements.len())
                    }
                    TerminatorKind::Call {
                        callee, arguments, ..
                    } => {
                        if let CallTarget::Indirect { pointer, .. } = callee {
                            read(
                                self,
                                &state,
                                &Operand::Place(*pointer),
                                block.statements.len(),
                            );
                        }
                        for op in arguments {
                            read(self, &state, op, block.statements.len());
                        }
                    }
                    TerminatorKind::Unreachable => {
                        if !self.module.nested_sinks.contains(&(body.callee.0, index))
                            || self.module.nested_bodies.get(&body.callee.0) != Some(body)
                        {
                            self.report(Violation::ReachableUnreachable);
                        }
                    }
                    TerminatorKind::SumPanic { message: None, .. } | TerminatorKind::Goto(_) => {}
                }
            }
        }
    }

    fn check_let_field_writes(
        &mut self,
        body: &Body,
        owner: StructId,
        slots: &[Place],
        reachable: &[bool],
    ) {
        let shape = &self.module.structs[&owner];
        let immutable = slots
            .iter()
            .zip(&shape.fields)
            .enumerate()
            .filter_map(|(index, (slot, field))| {
                (!field.mutable).then_some((slot.0, LocalId(index)))
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        if immutable.is_empty() {
            return;
        }
        let initialization = |statement: &Statement| {
            let StatementKind::Assign(place, value) = &statement.kind;
            immutable
                .get(&place.0)
                .copied()
                .filter(|_| dropped_owner(value).is_none())
        };
        let mut incoming = vec![vec![0; slots.len().div_ceil(64)]; body.blocks.len()];
        let mut pending = (0..body.blocks.len())
            .filter(|&index| reachable[index])
            .collect::<VecDeque<_>>();
        let mut queued = reachable.to_vec();
        while let Some(index) = pending.pop_front() {
            queued[index] = false;
            let block = &body.blocks[index];
            let mut outgoing = incoming[index].clone();
            for field in block.statements.iter().filter_map(&initialization) {
                set(&mut outgoing, field);
            }
            if let Some(term) = &block.terminator {
                for successor in initialization_successors(term, true) {
                    let Some(input) = incoming.get_mut(successor.0) else {
                        continue;
                    };
                    let mut changed = false;
                    for (word, &reaching) in input.iter_mut().zip(&outgoing) {
                        changed |= reaching & !*word != 0;
                        *word |= reaching;
                    }
                    if changed && !queued[successor.0] {
                        pending.push_back(successor.0);
                        queued[successor.0] = true;
                    }
                }
            }
        }
        for (index, block) in body
            .blocks
            .iter()
            .enumerate()
            .filter(|(index, _)| reachable[*index])
        {
            self.block = Some(BlockId(index));
            for statement in &block.statements {
                if let Some(field) = initialization(statement) {
                    if incoming[index][field.0 / 64] & (1 << (field.0 % 64)) != 0 {
                        self.source = Some(statement.source);
                        self.report(Violation::RepeatedFieldInitialization);
                        self.errors.last_mut().unwrap().move_origin = body
                            .locals
                            .get(slots[field.0].0 .0)
                            .map(|field| field.source);
                    }
                    set(&mut incoming[index], field);
                }
            }
        }
    }
}
fn initialization_successors(term: &Terminator, initializer: bool) -> Vec<BlockId> {
    if initializer {
        if let TerminatorKind::Branch {
            condition: Operand::Constant(Constant::Bool(value)),
            then_block,
            else_block,
        } = term.kind
        {
            return vec![if value { then_block } else { else_block }];
        }
    }
    term.kind.successors()
}
pub(super) fn dropped_owner(value: &Rvalue) -> Option<Place> {
    match value {
        Rvalue::DropArray(place)
        | Rvalue::DropOption(place)
        | Rvalue::DropResult(place)
        | Rvalue::DropProduct(place)
        | Rvalue::DropEnum(place)
        | Rvalue::DropHandle(place)
        | Rvalue::DropString(place) => Some(*place),
        _ => None,
    }
}

pub(super) fn stored_owners<'a>(
    module: &'a Module,
    body: &'a Body,
    value: &'a Rvalue,
) -> impl Iterator<Item = Place> + 'a {
    let operands = match value {
        Rvalue::Array(_, elements) | Rvalue::Enum(_, elements) | Rvalue::Aggregate(_, elements) => {
            elements.as_slice()
        }
        Rvalue::SharedNew(_, value)
        | Rvalue::ArrayInsert(_, _, value)
        | Rvalue::ArraySet(_, _, value)
        | Rvalue::ArrayPush(_, value)
        | Rvalue::ArrayUpdate(_, _, value)
        | Rvalue::ArrayUpdatePath(_, _, value)
        | Rvalue::StringFromUtf8(value, _)
        | Rvalue::FileClose(value, _)
        | Rvalue::ThreadSpawn(_, value, _)
        | Rvalue::ThreadJoin(value, _)
        | Rvalue::MutexNew(value, _)
        | Rvalue::UpdatePlace(_, _, value) => std::slice::from_ref(value),
        _ => &[],
    };
    operands.iter().filter_map(move |operand| {
        let Operand::Place(place) = operand else {
            return None;
        };
        body.locals
            .get(place.0 .0)
            .filter(|local| module.needs_drop(local.ty))
            .map(|_| *place)
    })
}

// Search backward only for failed reads. Each path stops at the first write
// or move of the local. A call result is a write on its outgoing edge.
fn reaching_move(
    body: &Body,
    predecessors: &[Vec<BlockId>],
    local: LocalId,
    block: usize,
    before: usize,
) -> Option<Option<SourceInfo>> {
    let mut pending = vec![(block, before)];
    let mut visited = BTreeSet::new();
    let mut origin = None;
    while let Some((index, end)) = pending.pop() {
        let last_access = body.blocks[index].statements[..end]
            .iter()
            .rev()
            .find(|statement| {
                let StatementKind::Assign(place, value) = &statement.kind;
                place.0 == local || matches!(value, Rvalue::Take(Place(source)) if *source == local)
            });
        if let Some(statement) = last_access {
            let StatementKind::Assign(place, value) = &statement.kind;
            if place.0 != local && matches!(value, Rvalue::Take(_)) {
                if origin.is_some_and(|previous| previous != statement.source) {
                    return Some(None);
                }
                origin = Some(statement.source);
            }
            continue;
        }
        for pred in &predecessors[index] {
            let predecessor = &body.blocks[pred.0];
            if matches!(
                &predecessor.terminator,
                Some(Terminator { kind: TerminatorKind::Call { destination, .. }, .. })
                    if destination.0 == local
            ) {
                continue;
            }
            if visited.insert(*pred) {
                pending.push((pred.0, predecessor.statements.len()));
            }
        }
    }
    origin.map(Some)
}
fn set(state: &mut [u64], local: LocalId) {
    if let Some(word) = state.get_mut(local.0 / 64) {
        *word |= 1 << (local.0 % 64);
    }
}
fn clear(state: &mut [u64], local: LocalId) {
    if let Some(word) = state.get_mut(local.0 / 64) {
        *word &= !(1 << (local.0 % 64));
    }
}
