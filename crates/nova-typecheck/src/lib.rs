//! P02 single-file semantic checking. Successful checking is not native execution.
mod aggregates;
mod aliases;
mod arguments;
mod const_patterns;
mod defaults;
mod overloads;
mod ranges;
mod struct_patterns;
pub use defaults::{DefaultArgument, ParameterDefault};
pub use ranges::RangeInfo;
mod enums;
mod nested_patterns;
pub use nested_patterns::{RecursivePattern, RecursivePatternKind};
mod arrays;
pub use arrays::ArrayMethod;
mod foreign;
pub use foreign::{ForeignCallback, ForeignFunction};
mod locks;
mod shared;
pub use shared::SharedMethod;
mod primitives;
pub use primitives::PrimitiveMethod;
mod sums;
pub use arguments::{NamedCall, NamedConstructor};
pub use enums::MatchPattern;
mod closures;
pub use closures::returned_lambda_labels;
mod function_values;
pub use function_values::FunctionPointerSignature;
mod const_eval;
mod generic_structs;
mod generics;
mod global_consts;
pub use generics::{analyze, specialize, Analysis, Specialized};
mod initializers;
mod interfaces;
pub use const_eval::{ConstEvaluation, CONST_NODE_LIMIT};
use nova_diagnostics::{Diagnostic, DiagnosticCode, Label, Severity};
use nova_hir::{HirId, HirKind, Module, PassingMode};
use nova_resolve::{DefId, DefinitionKind, Resolution, Resolved};
use nova_source::Span;
use nova_syntax::Symbol;
use nova_types::{
    float_host_supported, FloatKind, FloatValue, IntKind, IntegerValue, Type, TypeId, TypeInterner,
};
use std::fmt::{self, Write};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Signature {
    pub parameters: Vec<TypeId>,
    pub return_type: TypeId,
    pub parameter_spans: Vec<Option<Span>>,
    pub return_span: Option<Span>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MatchGuard {
    pub pattern: HirId,
    pub node: HirId,
    pub condition: HirId,
    pub body: HirId,
    pub keyword: Span,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestructuringBinding {
    pub constant: bool,
    pub mutable: bool,
    pub pattern: HirId,
    pub annotation: Option<HirId>,
    pub initializer: HirId,
    pub keyword: Span,
    pub colon: Option<Span>,
    pub equals: Span,
}
#[derive(Debug, Eq, PartialEq)]
pub struct Checked {
    pub array_methods: Vec<Option<ArrayMethod>>,
    pub shared_methods: Vec<Option<SharedMethod>>,
    pub primitive_methods: std::collections::BTreeMap<HirId, PrimitiveMethod>,
    pub foreign_calls: std::collections::BTreeMap<HirId, ForeignFunction>,
    pub foreign_exports: std::collections::BTreeMap<HirId, String>,
    /// Local bindings for which a write or exclusive view requires var.
    pub mutable_uses: std::collections::BTreeSet<HirId>,
    pub pointer_null_tests: std::collections::BTreeSet<HirId>,
    /// P22 direct method projection identity; no bound function values.
    pub method_callees: Vec<Option<DefId>>,
    /// Interface method declaration and its implementation or constrained use.
    pub interface_method_sites: Vec<(HirId, HirId)>,
    /// P21 original alias DefId to canonical TypeId; source target remains in HIR.
    pub aliases: std::collections::BTreeMap<usize, TypeId>,
    pub ranges: Vec<Option<RangeInfo>>,
    pub types: TypeInterner,
    pub structs: nova_types::StructRegistry,
    pub enums: nova_types::EnumRegistry,
    pub sums: nova_types::SumRegistry,
    pub sum_origins: std::collections::BTreeMap<nova_types::EnumId, HirId>,
    pub lock_payloads: std::collections::BTreeMap<nova_types::EnumId, TypeId>,
    pub variants: Vec<Option<nova_types::VariantId>>,
    pub patterns: Vec<Option<MatchPattern>>,
    pub recursive_patterns: Vec<Option<RecursivePattern>>,
    /// P25 exact arm/condition/body source mapping.
    pub guards: Vec<Option<MatchGuard>>,
    pub destructuring_bindings: Vec<Option<DestructuringBinding>>,
    pub nested_matches: std::collections::BTreeSet<usize>,
    pub exhaustive_matches: std::collections::BTreeSet<usize>,
    pub fixed_arrays: std::collections::BTreeMap<nova_types::StructId, TypeId>,
    pub tuple_ids: std::collections::BTreeSet<nova_types::StructId>,
    pub tuple_origins: std::collections::BTreeMap<nova_types::StructId, HirId>,
    pub field_sources: std::collections::BTreeMap<nova_types::StructId, Vec<HirId>>,
    pub projections: Vec<Option<nova_types::FieldId>>,
    pub initializer_fields: std::collections::BTreeMap<usize, nova_types::FieldId>,
    interface_implementations: interfaces::Implementations,
    pub map_key_methods: std::collections::BTreeMap<nova_types::StructId, (DefId, DefId)>,
    pub type_table: Vec<TypeId>,
    pub definition_types: Vec<TypeId>,
    pub signatures: Vec<Option<Signature>>,
    pub function_pointer_signatures: Vec<FunctionPointerSignature>,
    pub function_values: std::collections::BTreeMap<HirId, DefId>,
    pub function_pointer_calls: std::collections::BTreeMap<HirId, nova_types::FunctionTypeId>,
    lambda_pointer_contexts: std::collections::BTreeMap<HirId, nova_hir::SpecializationType>,
    pub calls: Vec<Option<DefId>>,
    /// P17 source argument order and its bijection to declaration parameter order.
    pub named_calls: Vec<Option<NamedCall>>,
    /// P23 source arguments mapped to storage fields; never function/default slots.
    pub named_constructors: Vec<Option<NamedConstructor>>,
    /// P18 declaration defaults indexed by parameter HIR ID.
    pub defaults: Vec<Option<ParameterDefault>>,
    pub integer_values: Vec<Option<i32>>,
    /// P07 literal payloads; legacy Int32 payloads above remain available.
    pub integer_literals: Vec<Option<IntegerValue>>,
    pub float_literals: Vec<Option<FloatValue>>,
    /// Destination at each expression use; type_table retains its source type.
    pub coercions: Vec<Option<TypeId>>,
    /// First unreachable statement after an unconditional exit in each block.
    pub unreachable_starts: Vec<HirId>,
    pub always_returns: Vec<bool>,
    /// P05/P06 evaluation state, indexed by resolved DefId.
    pub const_values: Vec<ConstEvaluation>,
    /// P28 one whole initializer evaluation per compound const, including discards.
    pub const_destructuring_values: Vec<ConstEvaluation>,
    pub diagnostics: Vec<Diagnostic>,
    specialization_requests: Vec<generics::Request>,
    lambda_captures: std::collections::BTreeMap<HirId, Vec<nova_hir::LambdaCapture>>,
    conditional_methods: std::collections::BTreeSet<HirId>,
    implementation_activations: Vec<HirId>,
    upstream_errors: bool,
}
impl Checked {
    pub fn requires_move(&self, ty: Type) -> bool {
        nova_types::requires_move(ty, &self.structs, |id| self.types.get(id))
    }
    pub fn has_user_drop(&self, ty: Type) -> bool {
        nova_types::has_user_drop(ty, &self.structs, |id| self.types.get(id))
    }
    pub fn thread_safety(&self, ty: TypeId) -> Option<nova_types::ThreadSafety> {
        self.types.thread_safety(ty, &self.structs)
    }
    pub fn has_errors(&self) -> bool {
        self.upstream_errors
            || !self.diagnostics.is_empty()
            || self
                .const_values
                .iter()
                .chain(&self.const_destructuring_values)
                .any(|v| {
                    matches!(
                        v,
                        ConstEvaluation::Pending
                            | ConstEvaluation::Invalid
                            | ConstEvaluation::Failed { .. }
                    )
                })
            || self
                .type_table
                .iter()
                .chain(&self.definition_types)
                .any(|id| matches!(self.types.get(*id), None | Some(Type::Error)))
    }
    pub fn dump(&self) -> String {
        let mut output = String::new();
        for (def, ty) in &self.aliases {
            let _ = writeln!(output, "alias def {def} {:?}", self.types.get(*ty));
        }
        for (index, range) in self.ranges.iter().enumerate() {
            if let Some(range) = range {
                let _ = writeln!(
                    output,
                    "range {index} binder {} {:?}",
                    range.binder.0,
                    self.types.get(range.ty)
                );
            }
        }
        for (id, plan) in self.destructuring_bindings.iter().enumerate() {
            if let Some(plan) = plan {
                let _ = writeln!(output, "destructuring {id} {plan:?}");
            }
        }
        for (arm, guard) in self.guards.iter().enumerate() {
            if let Some(guard) = guard {
                let _ = writeln!(output, "guard arm {arm} {guard:?}");
            }
        }
        for (index, pattern) in self.recursive_patterns.iter().enumerate() {
            if let Some(pattern) = pattern {
                let _ = writeln!(output, "pattern {index} {pattern:?}");
            }
        }
        for (index, &ty) in self.type_table.iter().enumerate() {
            let _ = writeln!(
                output,
                "{index} {:?} value {:?} call {:?} returns {}",
                self.types.get(ty),
                self.integer_values[index],
                self.calls[index],
                self.always_returns[index]
            );
        }
        for (index, value) in self.const_destructuring_values.iter().enumerate() {
            if *value != ConstEvaluation::NotConstant {
                let _ = writeln!(output, "const destructuring {index} {value:?}");
            }
        }
        for (index, value) in self.const_values.iter().enumerate() {
            if *value != ConstEvaluation::NotConstant {
                let _ = writeln!(output, "const def {index} {value:?}");
            }
        }
        for (index, value) in self.integer_literals.iter().enumerate() {
            if let Some(value) = value.filter(|v| v.kind() != IntKind::I32) {
                let _ = writeln!(output, "integer {index} {value:?}");
            }
        }
        for (index, dest) in self.coercions.iter().enumerate() {
            if let Some(value) = self.float_literals[index] {
                let _ = writeln!(output, "float {index} {value:?}");
            }
            if let Some(dest) = dest {
                let _ = writeln!(
                    output,
                    "widen {index} {:?} -> {:?}",
                    self.types.get(self.type_table[index]),
                    self.types.get(*dest)
                );
            }
        }
        for (index, default) in self.defaults.iter().enumerate() {
            if let Some(default) = default {
                let _ = writeln!(output, "default {index} {default:?}");
            }
        }
        for (index, call) in self.named_calls.iter().enumerate() {
            if let Some(call) = call.as_ref().filter(|c| !c.defaults.is_empty()) {
                let _ = writeln!(output, "default call {index} {call:?}");
            }
        }
        output
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckError {
    InvalidResolution,
    UnsupportedFloatHost,
}
impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidResolution => "resolution tables do not match the HIR module",
            Self::UnsupportedFloatHost => {
                "float evaluation requires an x86_64 host with controlled IEEE environment"
            }
        })
    }
}
impl std::error::Error for CheckError {}

struct Checker<'a> {
    visitors: closures::VisitorLoans,
    foreign_modules: std::collections::BTreeSet<(usize, nova_hir::SymbolId)>,
    foreign_functions: std::collections::BTreeMap<
        (usize, nova_hir::SymbolId, nova_hir::SymbolId),
        ForeignFunction,
    >,
    guard_read_only: std::collections::BTreeSet<usize>,
    deferred_reads: Vec<(usize, Span)>,
    invalid_nested_matches: std::collections::BTreeSet<usize>,
    method_heads: std::collections::BTreeSet<usize>,
    parameter_indices:
        std::collections::HashMap<usize, std::collections::HashMap<nova_hir::SymbolId, usize>>,
    overload_targets: std::collections::BTreeMap<usize, DefId>,
    argument_mappings: Vec<Option<arguments::ArgumentMapping>>,
    change_arguments: std::collections::BTreeSet<usize>,
    default_functions: std::collections::HashSet<usize>,
    generic_signatures: std::collections::BTreeMap<HirId, std::rc::Rc<generics::GenericSignature>>,
    generic_aliases: std::collections::BTreeMap<usize, std::rc::Rc<generics::Pattern>>,
    generic_receivers: std::collections::BTreeMap<HirId, interfaces::GenericReceiver>,
    interfaces: std::collections::BTreeMap<usize, std::rc::Rc<interfaces::Interface>>,
    current_specialization: Option<(HirId, HirId)>,
    sum_shapes: std::collections::HashMap<nova_types::SumKey, nova_types::EnumId>,
    lock_instances: std::collections::HashMap<TypeId, (usize, HirId)>,
    function_pointer_shapes:
        std::collections::HashMap<FunctionPointerSignature, nova_types::FunctionTypeId>,
    sum_sources: std::collections::HashMap<nova_types::SumKey, HirId>,
    attempted_variants: std::collections::BTreeSet<usize>,
    type_syntax_seen: std::collections::BTreeSet<usize>,
    tuple_shapes: std::collections::HashMap<(Vec<Type>, Option<TypeId>), nova_types::StructId>,
    tuple_shape_sources: std::collections::HashMap<(Vec<Type>, Option<TypeId>), HirId>,
    module: &'a Module,
    resolved: &'a Resolved,
    result: Checked,
    in_initializer: bool,
    lambda_returns: Option<Vec<HirId>>,
    flow: Vec<Flow>,
    nested_read_indices: std::collections::BTreeSet<usize>,
    array_priorities: Vec<u8>,
    literal_only: Vec<bool>,
    float_literal_only: Vec<bool>,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Flow {
    Fallthrough,
    Return,
    Jump,
}
#[derive(Clone, Copy)]
struct Context {
    expected: Option<TypeId>,
    expected_span: Option<Span>,
    return_type: TypeId,
    return_span: Option<Span>,
    direct_callee: bool,
    loop_depth: usize,
    const_declaration: Option<HirId>,
    in_unsafe: bool,
}
enum Work {
    ArrayPeer(HirId, HirId, Context),
    GenericArgument(Box<generics::Call>),
    GenericArgumentResult(Box<generics::Call>, HirId, usize),
    RangeBody(HirId, Context),
    Enter(HirId, Context),
    Exit(HirId, Context),
    Fallback(HirId, Context),
    AssignmentValue(HirId, Context),
    MatchArms(HirId, Context),
    GuardCoverage(HirId, usize),
    Guard(HirId, HirId, Context),
    EndGuard,
    MethodArguments(HirId, Context),
    FoldCallback(HirId, Context),
    OverloadCallbacks(HirId, Context, Vec<bool>),
    FunctionPointerArguments(HirId, Context),
    Peer {
        literal: HirId,
        typed: HirId,
        context: Context,
        floating: bool,
    },
}

fn check_host(module: &Module) -> Result<(), CheckError> {
    if !float_host_supported() && module.nodes().iter().any(|node| matches!(node.kind, HirKind::Float(_) | HirKind::PatternFloat { .. }) || matches!(node.kind, HirKind::TypeName(name) if matches!(module.symbol(name), Some("float32" | "float64")))) {
        return Err(CheckError::UnsupportedFloatHost);
    }
    Ok(())
}

pub fn check(module: &Module, resolved: &Resolved) -> Result<Checked, CheckError> {
    check_host(module)?;
    // Names, scopes and declaration kinds are public tables; verify their exact provenance.
    if nova_resolve::resolve(module) != *resolved {
        return Err(CheckError::InvalidResolution);
    }
    check_resolved(module, resolved)
}

// Only called with freshly resolved or provenance-checked tables.
fn check_resolved(module: &Module, resolved: &Resolved) -> Result<Checked, CheckError> {
    let size = module.nodes().len();
    if resolved.references.len() != size
        || resolved.declaration_ids.len() != size
        || resolved.node_scopes.len() != size
        || resolved.references.iter().any(
            |r| matches!(r, Some(Resolution::Definition(id)) if id.0 >= resolved.definitions.len()),
        )
        || resolved
            .declaration_ids
            .iter()
            .flatten()
            .any(|id| id.0 >= resolved.definitions.len())
    {
        return Err(CheckError::InvalidResolution);
    }
    // P27 Binder nodes obtain mutability from their compound declaration owner.
    let mut mutable_pattern_binders = vec![false; size];
    let mut constant_pattern_binders = vec![false; size];
    for node in module.nodes() {
        if let HirKind::DestructuringBinding {
            mutable, constant, ..
        } = node.kind
        {
            if !mutable && !constant {
                continue;
            }
            let mut pending = vec![node.children[0]];
            while let Some(id) = pending.pop() {
                let pattern = &module.nodes()[id.0];
                if matches!(pattern.kind, HirKind::Binder { .. }) {
                    mutable_pattern_binders[id.0] = mutable;
                    constant_pattern_binders[id.0] = constant;
                }
                pending.extend(pattern.children.iter().rev().copied());
            }
        }
    }
    for (index, definition) in resolved.definitions.iter().enumerate() {
        let id = match definition.kind {
            DefinitionKind::BuiltinPrint
            | DefinitionKind::BuiltinOutput
            | DefinitionKind::BuiltinArgs => {
                if definition.mutable || definition.constant {
                    return Err(CheckError::InvalidResolution);
                }
                continue;
            }
            DefinitionKind::Function(id)
            | DefinitionKind::TypeAlias(id)
            | DefinitionKind::Enum(id)
            | DefinitionKind::Struct(id)
            | DefinitionKind::Interface(id)
            | DefinitionKind::GlobalConst(id)
            | DefinitionKind::Parameter(id)
            | DefinitionKind::Local(id) => id,
        };
        let Some(node) = module.node(id) else {
            return Err(CheckError::InvalidResolution);
        };
        let name = match (definition.kind, &node.kind) {
            (DefinitionKind::Enum(_), HirKind::Enum { name, .. })
            | (DefinitionKind::TypeAlias(_), HirKind::TypeAlias { name, .. })
            | (DefinitionKind::Local(_), HirKind::Binder { name, .. })
            | (DefinitionKind::GlobalConst(_), HirKind::Binder { name, .. })
            | (DefinitionKind::Struct(_), HirKind::Struct { name, .. })
            | (DefinitionKind::Interface(_), HirKind::Interface { name, .. })
            | (DefinitionKind::Function(_), HirKind::Function { name, .. })
            | (DefinitionKind::Parameter(_), HirKind::Parameter { name, .. })
            | (DefinitionKind::Parameter(_), HirKind::LambdaParameter { name, .. })
            | (DefinitionKind::Parameter(_), HirKind::Receiver { name, .. })
            | (DefinitionKind::Local(_), HirKind::Binding { name, .. }) => name,
            (
                DefinitionKind::GlobalConst(_),
                HirKind::Binding {
                    name,
                    constant: true,
                    mutable: false,
                    ..
                },
            ) => name,
            _ => return Err(CheckError::InvalidResolution),
        };
        if module.symbol(*name) != Some(definition.name.as_str())
            || resolved.declaration_ids[id.0] != Some(DefId(index))
            || definition.mutable
                != (matches!(node.kind, HirKind::Binding { mutable: true, .. })
                    || node.kind.passing_mode() == PassingMode::Change
                    || mutable_pattern_binders[id.0])
            || definition.constant
                != (matches!(node.kind, HirKind::Binding { constant: true, .. })
                    || constant_pattern_binders[id.0])
        {
            return Err(CheckError::InvalidResolution);
        }
    }
    for (index, reference) in resolved.references.iter().enumerate() {
        // An alias spelling differs from its original definition. Exact
        // resolver recomputation above already verifies the target identity.
        if reference.is_some()
            && !matches!(
                module.nodes()[index].kind,
                HirKind::Name(_) | HirKind::Capture { .. }
            )
        {
            return Err(CheckError::InvalidResolution);
        }
    }
    let mut types = TypeInterner::default();
    let error = types.intern(Type::Error);
    for ty in [
        Type::Unit,
        Type::Int32,
        Type::Bool,
        Type::String,
        Type::Function,
    ] {
        types.intern(ty);
    }
    let result = Checked {
        array_methods: vec![None; size],
        shared_methods: vec![None; size],
        primitive_methods: Default::default(),
        foreign_calls: Default::default(),
        foreign_exports: Default::default(),
        mutable_uses: Default::default(),
        pointer_null_tests: Default::default(),
        method_callees: vec![None; size],
        interface_method_sites: Vec::new(),
        aliases: Default::default(),
        function_pointer_signatures: vec![],
        function_values: Default::default(),
        function_pointer_calls: Default::default(),
        lambda_pointer_contexts: Default::default(),
        types,
        structs: Default::default(),
        enums: Default::default(),
        sums: Default::default(),
        sum_origins: Default::default(),
        lock_payloads: Default::default(),
        variants: vec![None; size],
        patterns: vec![None; size],
        recursive_patterns: vec![None; size],
        guards: vec![None; size],
        destructuring_bindings: vec![None; size],
        nested_matches: Default::default(),
        exhaustive_matches: Default::default(),
        fixed_arrays: Default::default(),
        tuple_ids: Default::default(),
        tuple_origins: Default::default(),
        field_sources: Default::default(),
        projections: vec![None; size],
        initializer_fields: Default::default(),
        interface_implementations: Default::default(),
        map_key_methods: Default::default(),
        type_table: vec![error; size],
        definition_types: vec![error; resolved.definitions.len()],
        signatures: vec![None; resolved.definitions.len()],
        calls: vec![None; size],
        named_calls: vec![None; size],
        named_constructors: vec![None; size],
        defaults: vec![None; size],
        ranges: vec![None; size],
        integer_values: vec![None; size],
        integer_literals: vec![None; size],
        float_literals: vec![None; size],
        coercions: vec![None; size],
        unreachable_starts: vec![],
        always_returns: vec![false; size],
        const_destructuring_values: module
            .nodes()
            .iter()
            .map(|n| {
                if matches!(n.kind, HirKind::DestructuringBinding { constant: true, .. }) {
                    ConstEvaluation::Pending
                } else {
                    ConstEvaluation::NotConstant
                }
            })
            .collect(),
        const_values: resolved
            .definitions
            .iter()
            .map(|d| {
                if d.constant {
                    ConstEvaluation::Pending
                } else {
                    ConstEvaluation::NotConstant
                }
            })
            .collect(),
        diagnostics: resolved.diagnostics.clone(),
        specialization_requests: vec![],
        lambda_captures: Default::default(),
        conditional_methods: Default::default(),
        implementation_activations: vec![],
        upstream_errors: module.has_errors(),
    };
    let mut checker = Checker {
        visitors: Default::default(),
        foreign_modules: Default::default(),
        foreign_functions: Default::default(),
        guard_read_only: Default::default(),
        deferred_reads: vec![],
        invalid_nested_matches: Default::default(),
        method_heads: module
            .nodes()
            .iter()
            .filter(|n| n.kind == HirKind::Call)
            .filter_map(|n| n.children.first().map(|c| c.0))
            .collect(),
        parameter_indices: Default::default(),
        overload_targets: Default::default(),
        argument_mappings: (0..size).map(|_| None).collect(),
        change_arguments: Default::default(),
        default_functions: Default::default(),
        generic_signatures: Default::default(),
        generic_aliases: Default::default(),
        generic_receivers: Default::default(),
        interfaces: Default::default(),
        current_specialization: None,
        sum_shapes: Default::default(),
        lock_instances: Default::default(),
        function_pointer_shapes: Default::default(),
        sum_sources: Default::default(),
        attempted_variants: Default::default(),
        type_syntax_seen: Default::default(),
        tuple_shapes: Default::default(),
        tuple_shape_sources: Default::default(),
        module,
        resolved,
        result,
        in_initializer: false,
        lambda_returns: None,
        flow: vec![Flow::Fallthrough; size],
        nested_read_indices: Default::default(),
        float_literal_only: Vec::with_capacity(size),
        literal_only: Vec::with_capacity(size),
        array_priorities: Vec::with_capacity(size),
    };
    checker.classify_literals();
    if !resolved.captures.is_empty() {
        if !checker.result.upstream_errors && checker.result.diagnostics.is_empty() {
            checker.check_closure_escapes();
        }
        if !checker.result.upstream_errors && checker.result.diagnostics.is_empty() {
            let annotations = closures::lambda_annotations(module);
            for &lambda in resolved.captures.keys() {
                if module.is_template_node(lambda) {
                    continue;
                }
                let node = &module.nodes()[lambda.0];
                let HirKind::Lambda {
                    keyword, captures, ..
                } = node.kind
                else {
                    unreachable!()
                };
                if let Some(Err(message)) = annotations.get(&lambda) {
                    checker.report(2101, keyword, message, None);
                    continue;
                }
                let mut missing = false;
                for &parameter in &node.children[captures..node.children.len() - 1] {
                    let param = &module.nodes()[parameter.0];
                    if param.children.is_empty() && !annotations.contains_key(&lambda) {
                        checker.report(2103, param.span, "lambda parameter requires a type annotation or an expected function signature", Some(keyword));
                        missing = true;
                    }
                }
                if !missing {
                    checker
                        .visitors
                        .pending
                        .insert(lambda, checker.result.diagnostics.len());
                    checker.report(
                        1102,
                        keyword,
                        "lambda requires a direct call or immutable local binding with supported captures",
                        None,
                    );
                }
            }
        }
    }
    if module.has_abstract_nodes() {
        let unit = checker.result.types.intern(Type::Unit);
        for index in 0..size {
            if module.is_abstract_node(HirId(index)) {
                checker.result.type_table[index] = unit;
                checker.result.const_destructuring_values[index] = ConstEvaluation::NotConstant;
            }
        }
        checker.check_generic_declarations();
    }
    checker.collect_aliases();
    checker.collect_structs();
    checker.collect_signatures();
    checker.collect_foreign();
    checker.collect_interfaces();
    checker.collect_generic_signatures();
    checker.check_generic_member_uses();
    checker.verify_specialized_bounds();
    checker.collect_parameter_indices();
    checker.index_visitor_loans();
    checker.check_overload_declarations();
    checker.check_globals();
    checker.check_defaults();
    let mut items = module.semantic_items();
    // Literal IDs are in postorder. Nested lambdas and earlier local callees
    // precede their callers even when a later pass lifted them.
    if items
        .iter()
        .any(|&item| module.lifted_literal(item).is_some())
    {
        items.sort_by_key(|&item| module.lifted_literal(item).unwrap_or(HirId(usize::MAX)));
    }
    for item in items {
        if module.is_template_node(item) {
            continue;
        }
        let node = &module.nodes()[item.0];
        let HirKind::Function { parameters, .. } = node.kind else {
            continue;
        };
        let return_id = node.children[parameters];
        let mut return_type = checker.result.type_table[return_id.0];
        let body = *node.children.last().expect("lowered function body");
        let context = Context {
            expected: None,
            expected_span: None,
            return_type,
            return_span: Some(module.nodes()[return_id.0].span),
            direct_callee: false,
            loop_depth: 0,
            const_declaration: None,
            in_unsafe: false,
        };
        checker.in_initializer = module.is_initializer(item);
        let instance = module.method_owner(item).unwrap_or(item);
        checker.current_specialization = module
            .specialization_template(instance)
            .map(|template| (instance, template));
        checker.lambda_returns = module
            .lifted_literal(item)
            .filter(|_| module.nodes()[return_id.0].children.is_empty())
            .map(|_| Vec::new());
        checker.walk(body, context);
        if let Some(returns) = checker.lambda_returns.take() {
            return_type = checker.infer_lambda_result(item, return_id, returns);
        }
        if checker.in_initializer {
            checker.check_initializer_self(body);
        }
        if !checker.result.upstream_errors
            && !checker.in_initializer
            && checker.ty(return_type) != Type::Unit
            && checker.ty(return_type) != Type::Error
            && !checker.result.always_returns[body.0]
        {
            checker.report(
                3003,
                module.nodes()[body.0].span,
                "non-Unit function can fall through without returning",
                context.return_span,
            );
        }
        checker.set(item, Type::Function);
    }
    for (index, node) in module.nodes().iter().enumerate() {
        if matches!(
            node.kind,
            HirKind::Module
                | HirKind::Visible { .. }
                | HirKind::Import { .. }
                | HirKind::ImportSegment(_)
        ) {
            checker.set(HirId(index), Type::Unit);
        }
    }
    checker.check_map_keys();
    checker.collect_lambda_captures();
    checker.check_lock_payloads();
    checker.check_span_uses();
    checker.check_tuple_limit();
    checker.check_sum_limit();
    Ok(checker.result)
}

impl Checker<'_> {
    // HIR children precede parents. Classify numeric expressions and array
    // context in the same pass, without revisiting subtrees at each call.
    fn classify_literals(&mut self) {
        for node in self.module.nodes() {
            let (integer, floating) = match node.kind {
                HirKind::Integer(_) => (true, false),
                HirKind::Float(_) => (false, true),
                HirKind::Group
                | HirKind::Prefix(Symbol::Plus | Symbol::Minus)
                | HirKind::Binary(
                    Symbol::Plus | Symbol::Minus | Symbol::Power | Symbol::Star | Symbol::Slash,
                ) => (
                    node.children.iter().all(|child| self.literal_only[child.0]),
                    node.children
                        .iter()
                        .all(|child| self.float_literal_only[child.0]),
                ),
                HirKind::Prefix(Symbol::BitNot)
                | HirKind::Binary(
                    Symbol::ShiftLeft
                    | Symbol::ShiftRight
                    | Symbol::BitAnd
                    | Symbol::BitXor
                    | Symbol::BitOr
                    | Symbol::Percent,
                ) => (
                    node.children.iter().all(|child| self.literal_only[child.0]),
                    false,
                ),
                _ => (false, false),
            };
            // An array with only empty rows or none must wait for a peer.
            // Numeric literals can default but prefer a typed peer.
            let priority = match node.kind {
                HirKind::Array | HirKind::Group => node
                    .children
                    .iter()
                    .map(|child| self.array_priorities[child.0])
                    .min()
                    .unwrap_or(2),
                HirKind::None => 2,
                HirKind::Call
                    if node.children.len() == 1
                        && self.static_primitive_method(node.children[0])
                            == Some(PrimitiveMethod::ArrayNew) =>
                {
                    2
                }
                _ if integer || floating => 1,
                _ => 0,
            };
            self.literal_only.push(integer);
            self.float_literal_only.push(floating);
            self.array_priorities.push(priority);
        }
    }

    fn ty(&self, id: TypeId) -> Type {
        self.result
            .types
            .get(id)
            .expect("type table contains interned IDs")
    }
    fn set(&mut self, id: HirId, ty: Type) {
        self.result.type_table[id.0] = self.result.types.intern(ty);
    }
    fn report(&mut self, code: u16, span: Span, message: &str, secondary: Option<Span>) {
        self.result.diagnostics.push(Diagnostic {
            code: DiagnosticCode::new(code).expect("approved semantic code"),
            severity: Severity::Error,
            message: message.into(),
            primary: Label {
                span,
                message: message.into(),
            },
            secondary: secondary
                .into_iter()
                .map(|span| Label {
                    span,
                    message: match code {
                        4103 => "owner of the selected part",
                        4201 | 4202 => "borrow starts here",
                        _ => "expected type or declaration here",
                    }
                    .into(),
                })
                .collect(),
            notes: vec![],
            suggestions: vec![],
        });
    }
    fn type_syntax(&mut self, id: HirId) -> TypeId {
        let mut work = vec![(id, false)];
        while let Some((at, exit)) = work.pop() {
            if self.type_syntax_seen.contains(&at.0) {
                continue;
            }
            let node = &self.module.nodes()[at.0];
            if matches!(
                node.kind,
                HirKind::FixedArrayType { .. }
                    | HirKind::TupleType
                    | HirKind::FunctionType
                    | HirKind::FunctionParameterType { .. }
                    | HirKind::LambdaReturn(_)
                    | HirKind::NullableType
                    | HirKind::GenericType { .. }
                    | HirKind::BuiltinType(_)
            ) && !exit
            {
                work.push((at, true));
                work.extend(node.children.iter().rev().map(|&c| (c, false)));
                continue;
            }
            if matches!(
                node.kind,
                HirKind::FunctionParameterType { .. } | HirKind::LambdaReturn(_)
            ) && !node.children.is_empty()
            {
                let expected = self.result.type_table[node.children[0].0];
                if let Some(&explicit) = node.children.get(1) {
                    let actual = self.result.type_table[explicit.0];
                    if expected != actual
                        && self.ty(actual) != Type::Error
                        && self.ty(expected) != Type::Error
                    {
                        self.report(
                            2101,
                            self.module.nodes()[explicit.0].span,
                            "lambda parameter type does not match its function type",
                            Some(node.span),
                        );
                    }
                }
                self.result.type_table[at.0] = expected;
            } else if node.kind == HirKind::FunctionType {
                let ty = self.function_pointer_type(at);
                self.set(at, ty);
            } else if let HirKind::FixedArrayType {
                length,
                length_span,
            } = node.kind
            {
                let ty = self.intern_fixed_array(
                    at,
                    self.result.type_table[node.children[0].0],
                    length,
                    length_span,
                );
                self.set(at, ty);
            } else if node.kind == HirKind::TupleType {
                let fields = node
                    .children
                    .iter()
                    .map(|c| self.ty(self.result.type_table[c.0]))
                    .collect();
                let ty = self.intern_tuple(at, fields, false);
                self.set(at, ty);
            } else if let HirKind::BuiltinType(constructor) = node.kind {
                let args = node
                    .children
                    .iter()
                    .map(|child| self.result.type_table[child.0])
                    .collect::<Vec<_>>();
                let ty = self.instantiate_builtin(constructor, &args, at, false);
                self.result.type_table[at.0] = ty;
            } else if matches!(
                node.kind,
                HirKind::NullableType | HirKind::GenericType { .. }
            ) {
                let ty = self
                    .generic_nominal_type(at)
                    .or_else(|| self.generic_alias_type(at))
                    .or_else(|| self.array_type_syntax(at))
                    .or_else(|| self.atomic_type_syntax(at))
                    .or_else(|| self.lock_type_syntax(at))
                    .or_else(|| self.span_type_syntax(at))
                    .unwrap_or_else(|| self.sum_type_syntax(at));
                self.set(at, ty);
            } else {
                self.type_syntax_atom(at);
            }
            self.type_syntax_seen.insert(at.0);
        }
        self.result.type_table[id.0]
    }
    fn type_syntax_atom(&mut self, id: HirId) -> TypeId {
        let node = &self.module.nodes()[id.0];
        let ty = match node.kind {
            HirKind::UnitType | HirKind::LambdaReturn(_) => Type::Unit,
            HirKind::BoundType(declaration) => self.nominal_type(declaration),
            HirKind::TypeName(name) => {
                match self.module.symbol(name).expect("type symbol exists") {
                    "int32" => Type::Int32,
                    "bool" => Type::Bool,
                    "char" => Type::Char,
                    "string" => Type::String,
                    "int8" => Type::Int8,
                    "int16" => Type::Int16,
                    "int64" => Type::Int64,
                    "uint8" => Type::UInt8,
                    "uint16" => Type::UInt16,
                    "uint32" => Type::UInt32,
                    "uint64" => Type::UInt64,
                    "float32" => Type::Float32,
                    "float64" => Type::Float64,
                    "never" => {
                        self.report(
                            1102,
                            node.span,
                            "this Primitive type is outside the approved subset",
                            None,
                        );
                        Type::Error
                    }
                    "Option" | "Result" if self.builtin_family(id, name).is_some() => {
                        self.report(
                            2101,
                            node.span,
                            "builtin family requires type arguments",
                            None,
                        );
                        Type::Error
                    }
                    _ => self.struct_type_name(id, name),
                }
            }
            HirKind::Error => Type::Error,
            _ => Type::Error,
        };
        self.set(id, ty);
        self.result.type_table[id.0]
    }
    fn collect_signatures(&mut self) {
        for (index, definition) in self.resolved.definitions.iter().enumerate() {
            let inactive = match definition.kind {
                DefinitionKind::Function(id)
                | DefinitionKind::Struct(id)
                | DefinitionKind::Parameter(id)
                | DefinitionKind::Local(id) => self.module.is_template_node(id),
                _ => false,
            };
            if inactive {
                self.result.const_values[index] = ConstEvaluation::NotConstant;
                self.result.definition_types[index] = self.result.types.intern(
                    if matches!(
                        definition.kind,
                        DefinitionKind::Function(_) | DefinitionKind::Struct(_)
                    ) {
                        Type::Function
                    } else {
                        Type::Unit
                    },
                );
                continue;
            }
            match definition.kind {
                DefinitionKind::BuiltinArgs => {
                    let element = self.result.types.intern(Type::String);
                    self.result.definition_types[index] = self.result.types.intern(Type::Function);
                    self.result.signatures[index] = Some(Signature {
                        parameters: vec![],
                        return_type: self.result.types.intern(Type::Array(element)),
                        parameter_spans: vec![],
                        return_span: None,
                    });
                }
                DefinitionKind::BuiltinPrint | DefinitionKind::BuiltinOutput => {
                    self.result.definition_types[index] = self.result.types.intern(Type::Function);
                    self.result.signatures[index] = Some(Signature {
                        parameters: if definition.name == "flush" {
                            vec![]
                        } else if definition.name == "assert" {
                            vec![self.result.types.intern(Type::Bool)]
                        } else {
                            vec![self.result.types.intern(Type::String)]
                        },
                        return_type: self.result.types.intern(Type::Unit),
                        parameter_spans: if definition.name == "flush" {
                            vec![]
                        } else {
                            vec![None]
                        },
                        return_span: None,
                    });
                }
                DefinitionKind::Function(id) => {
                    let node = &self.module.nodes()[id.0];
                    let HirKind::Function {
                        parameters,
                        no_panic,
                        ..
                    } = node.kind
                    else {
                        unreachable!("resolution validated above")
                    };
                    if let Some(span) = no_panic {
                        if !self
                            .module
                            .owner(id)
                            .is_some_and(|i| self.module.units()[i].edition_02)
                        {
                            self.report(
                                2101,
                                span,
                                "noPanic requires Nova 0.2 extended syntax",
                                None,
                            );
                        }
                    }
                    let mut parameter_types = vec![];
                    let mut spans = vec![];
                    for &parameter in &node.children[..parameters] {
                        if self.module.nodes()[parameter.0].kind == HirKind::Error {
                            parameter_types.push(self.result.types.intern(Type::Error));
                            spans.push(None);
                            continue;
                        }
                        if matches!(
                            self.module.nodes()[parameter.0].kind,
                            HirKind::Receiver { .. }
                        ) {
                            let owner = self.resolved.method_owners[&index];
                            let ty = self
                                .result
                                .types
                                .intern(Type::Struct(nova_types::StructId(owner.0)));
                            self.result.type_table[parameter.0] = ty;
                            if self.module.is_initializer(id) {
                                continue;
                            }
                            parameter_types.push(ty);
                            spans.push(Some(self.module.nodes()[parameter.0].span));
                            continue;
                        }
                        let ty_id = self.module.nodes()[parameter.0].children[0];
                        parameter_types.push(self.type_syntax(ty_id));
                        spans.push(Some(self.module.nodes()[ty_id.0].span));
                    }
                    let return_id = node.children[parameters];
                    let return_type = if self.module.is_initializer(id) {
                        self.initializer_return_type(DefId(index), return_id)
                    } else {
                        self.type_syntax(return_id)
                    };
                    let return_ty = self.ty(return_type);
                    if return_ty.span_element().is_some()
                        && return_ty
                            .span_return_origin(parameter_types.iter().map(|&ty| self.ty(ty)))
                            .is_none()
                    {
                        self.report(
                            4202,
                            self.module.nodes()[return_id.0].span,
                            "returning a span requires exactly one compatible span parameter",
                            None,
                        );
                    }
                    self.result.definition_types[index] = self.result.types.intern(Type::Function);
                    self.result.signatures[index] = Some(Signature {
                        parameters: parameter_types,
                        return_type,
                        parameter_spans: spans,
                        return_span: Some(self.module.nodes()[return_id.0].span),
                    });
                }
                DefinitionKind::Struct(id) => {
                    let sid = nova_types::StructId(index);
                    let shape = &self.result.structs[&sid];
                    let fields = shape.fields.clone();
                    self.result.definition_types[index] = self.result.types.intern(Type::Function);
                    self.result.signatures[index] = Some(Signature {
                        parameters: fields
                            .iter()
                            .map(|f| self.result.types.intern(f.ty))
                            .collect(),
                        return_type: self.result.types.intern(Type::Struct(sid)),
                        parameter_spans: self.result.field_sources[&sid]
                            .iter()
                            .map(|f| Some(self.module.nodes()[f.0].span))
                            .collect(),
                        return_span: Some(self.module.nodes()[id.0].span),
                    });
                }
                DefinitionKind::Enum(_) | DefinitionKind::Interface(_) => {
                    self.result.definition_types[index] = self.result.types.intern(Type::Unit);
                }
                DefinitionKind::TypeAlias(_) => {}
                DefinitionKind::Parameter(id) => {
                    if matches!(
                        self.module.nodes()[id.0].kind,
                        HirKind::LambdaParameter { .. }
                    ) {
                        continue;
                    }
                    if matches!(self.module.nodes()[id.0].kind, HirKind::Receiver { .. }) {
                        self.result.definition_types[index] = self.result.type_table[id.0];
                        continue;
                    }
                    let ty_id = self.module.nodes()[id.0].children[0];
                    // Function signatures have already visited parameter syntax.
                    let ty = self.result.type_table[ty_id.0];
                    self.result.definition_types[index] = ty;
                    self.result.type_table[id.0] = ty;
                    if let HirKind::Parameter {
                        change: Some(keyword),
                        ..
                    } = self.module.nodes()[id.0].kind
                    {
                        if self.ty(ty).span_element().is_some() {
                            self.report(
                                2101,
                                keyword,
                                "a change parameter cannot replace a span loan",
                                None,
                            );
                        }
                        if let Some(default) = self.module.nodes()[id.0].children.get(1) {
                            self.report(
                                2201,
                                self.module.nodes()[default.0].span,
                                "change parameter cannot have a default argument",
                                Some(keyword),
                            );
                        }
                    }
                    if let HirKind::Parameter {
                        take: Some(keyword),
                        ..
                    } = self.module.nodes()[id.0].kind
                    {
                        if self.ty(ty) != Type::Error && !self.needs_drop(self.ty(ty)) {
                            self.report(
                                2101,
                                keyword,
                                "take parameter requires a type that owns strings or arrays",
                                None,
                            );
                        }
                        if let Some(default) = self.module.nodes()[id.0].children.get(1) {
                            self.report(
                                2201,
                                self.module.nodes()[default.0].span,
                                "take parameter cannot have a default argument",
                                Some(keyword),
                            );
                        }
                    }
                }
                DefinitionKind::Local(_) | DefinitionKind::GlobalConst(_) => {}
            }
        }
    }
    fn diagnostic_type(&self, id: TypeId) -> String {
        if let Type::Tuple(sid) = self.ty(id) {
            if let Some(element) = self.result.fixed_arrays.get(&sid) {
                return format!(
                    "FixedArray<{}, {}>",
                    self.inferred_name(*element),
                    self.result.structs[&sid].fields.len()
                );
            }
        }
        match self.ty(id) {
            Type::Array(_) | Type::Map(..) | Type::Struct(_) | Type::Enum(_) | Type::Tuple(_) => {
                self.inferred_name(id)
            }
            Type::RawPointer { pointee, mutable } => {
                let mode = if mutable { "change " } else { "" };
                let name = match self.ty(pointee) {
                    Type::Unit => "void".to_owned(),
                    ty => format!("{ty:?}").to_ascii_lowercase(),
                };
                format!("*{mode}{name}")
            }
            ty => format!("{ty:?}"),
        }
    }

    fn mismatch(&mut self, id: HirId, expected: TypeId, secondary: Option<Span>) -> bool {
        let actual = self.result.type_table[id.0];
        if self.result.types.compatible(actual, expected) {
            return false;
        }
        if self.ty(actual).widens_to(self.ty(expected)) {
            self.result.coercions[id.0] = Some(expected);
            return false;
        }
        {
            self.report(
                2101,
                self.module.nodes()[id.0].span,
                &format!(
                    "expected {}, found {}",
                    self.diagnostic_type(expected),
                    self.diagnostic_type(actual)
                ),
                secondary,
            );
            true
        }
    }
    fn literal(&mut self, id: HirId, spelling: &str, negative: bool, context: Context) {
        if context
            .expected
            .is_some_and(|ty| self.ty(ty) == Type::Error)
        {
            self.set(id, Type::Error);
            return;
        }
        let kind = context
            .expected
            .and_then(|ty| self.ty(ty).integer())
            .unwrap_or(IntKind::I32);
        if let Some(value) = integer(spelling, negative, kind) {
            self.set(id, kind.ty());
            self.result.integer_literals[id.0] = Some(value);
            if kind == IntKind::I32 {
                self.result.integer_values[id.0] = Some(value.value() as i32);
            }
        } else {
            self.report(
                2102,
                self.module.nodes()[id.0].span,
                "integer literal is outside its expected/default range",
                context.expected_span,
            );
            self.set(id, Type::Error);
        }
    }
    // Normal call checking rejects overlapping read/take arguments. Only read
    // loans survive registration; take arguments move into MIR temporaries.
    fn deferred_captures(&self, call: HirId) -> Option<Vec<DefId>> {
        let expr = &self.module.nodes()[call.0];
        if !matches!(expr.kind, HirKind::Call)
            || self.result.named_calls[call.0].is_some()
            || self.ty(self.result.type_table[call.0]) != Type::Unit
        {
            return None;
        }
        let (&head, args) = expr.children.split_first()?;
        if !matches!(self.module.nodes()[head.0].kind, HirKind::Name(_)) {
            return None;
        }
        let Resolution::Definition(def) = self.resolved.references[head.0]? else {
            return None;
        };
        let DefinitionKind::Function(function) = self.resolved.definitions[def.0].kind else {
            return None;
        };
        let params = self.module.function_parameters(function);
        if args.len() != params.len() {
            return None;
        }
        let mut reads = Vec::new();
        for (&arg, param) in args.iter().zip(params) {
            let ty = self.ty(self.result.type_table[arg.0]);
            if !self.needs_drop(ty) {
                return None;
            }
            match (
                self.module.nodes()[param.0].kind.passing_mode(),
                &self.module.nodes()[arg.0].kind,
            ) {
                (PassingMode::Take, HirKind::Take { .. }) => (),
                (PassingMode::Read, HirKind::Name(_)) if matches!(ty, Type::Struct(_)) => {
                    let owner = self.loan_place(arg)?.root;
                    if !matches!(
                        self.resolved.definitions[owner.0].kind,
                        DefinitionKind::Local(_)
                    ) {
                        return None;
                    }
                    reads.push(owner);
                }
                _ => return None,
            }
        }
        Some(reads)
    }

    fn check_deferred_read(&mut self, place: HirId) -> bool {
        if self.deferred_reads.is_empty() {
            return false;
        }
        let Some(owner) = self.loan_place(place) else {
            return false;
        };
        if let Some(&(_, span)) = self
            .deferred_reads
            .iter()
            .rev()
            .find(|(def, _)| *def == owner.root.0)
        {
            self.report(
                4201,
                self.module.nodes()[place.0].span,
                "cannot move or modify a resource borrowed by defer",
                Some(span),
            );
            return true;
        }
        false
    }
    fn walk(&mut self, root: HirId, context: Context) {
        let mut pending = vec![Work::Enter(root, context)];
        let mut loan_bases = Vec::new();
        while let Some(work) = pending.pop() {
            let (id, context, exit) = match work {
                Work::ArrayPeer(child, peer, context) => {
                    pending.push(Work::Enter(
                        child,
                        Context {
                            expected: Some(self.result.type_table[peer.0]),
                            expected_span: Some(self.module.nodes()[peer.0].span),
                            direct_callee: false,
                            ..context
                        },
                    ));
                    continue;
                }
                Work::GenericArgument(call) => {
                    self.schedule_generic_argument(call, &mut pending);
                    continue;
                }
                Work::GenericArgumentResult(mut call, argument, parameter) => {
                    self.infer_generic_argument(&mut call, argument, parameter);
                    pending.push(Work::GenericArgument(call));
                    continue;
                }
                Work::OverloadCallbacks(id, cx, deferred) => {
                    self.schedule_overload_callbacks(id, cx, &deferred, &mut pending);
                    continue;
                }
                Work::RangeBody(id, cx) => {
                    self.prepare_range(id);
                    pending.push(Work::Enter(
                        *self.module.nodes()[id.0]
                            .children
                            .last()
                            .expect("loop body"),
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            loop_depth: cx.loop_depth + 1,
                            ..cx
                        },
                    ));
                    continue;
                }
                Work::Peer {
                    literal,
                    typed,
                    context,
                    floating,
                } => {
                    let peer = self.result.type_table[typed.0];
                    let expected = if (if floating {
                        self.ty(peer).float().is_some()
                    } else {
                        self.ty(peer).integer().is_some()
                    }) || self.ty(peer) == Type::Error
                    {
                        Some(peer)
                    } else {
                        None
                    };
                    pending.push(Work::Enter(
                        literal,
                        Context {
                            expected,
                            expected_span: Some(self.module.nodes()[typed.0].span),
                            ..context
                        },
                    ));
                    continue;
                }
                Work::GuardCoverage(id, before) => {
                    if self.result.diagnostics.len() == before
                        && self.module.nodes()[id.0].children[1..].iter().all(|arm| {
                            self.result.guards[arm.0].map_or(true, |guard| {
                                self.ty(self.result.type_table[guard.node.0]) == Type::Bool
                            })
                        })
                    {
                        self.finish_nested_coverage(id);
                    }
                    continue;
                }
                Work::Guard(guard, pattern, context) => {
                    let mut patterns = vec![pattern];
                    while let Some(component) = patterns.pop() {
                        if let Some(def) = self.resolved.declaration_ids[component.0] {
                            let ty = self.ty(self.result.definition_types[def.0]);
                            if self.result.requires_move(ty) {
                                self.guard_read_only.insert(def.0);
                            }
                        }
                        patterns.extend(self.module.nodes()[component.0].children.iter().copied());
                    }
                    pending.push(Work::EndGuard);
                    pending.push(Work::Enter(guard, context));
                    continue;
                }
                Work::EndGuard => {
                    self.guard_read_only.clear();
                    continue;
                }
                Work::MatchArms(id, cx) => {
                    self.prepare_match(id);
                    let clean = Context {
                        expected: None,
                        expected_span: None,
                        direct_callee: false,
                        ..cx
                    };
                    let arms = &self.module.nodes()[id.0].children[1..];
                    for &arm in arms.iter().rev() {
                        let node = &self.module.nodes()[arm.0];
                        if node.kind == HirKind::Arm {
                            pending
                                .push(Work::Enter(*node.children.last().expect("arm body"), clean));
                        }
                    }
                    if arms.iter().any(|arm| {
                        self.module.nodes()[arm.0].kind == HirKind::Arm
                            && self.module.nodes()[arm.0].children.len() == 3
                    }) {
                        pending.push(Work::GuardCoverage(id, self.result.diagnostics.len()));
                        for &arm in arms.iter().rev() {
                            let node = &self.module.nodes()[arm.0];
                            if node.kind == HirKind::Arm && node.children.len() == 3 {
                                let guard = node.children[1];
                                let HirKind::MatchGuard { keyword } =
                                    self.module.nodes()[guard.0].kind
                                else {
                                    unreachable!("valid HIR guard")
                                };
                                self.result.guards[arm.0] = Some(MatchGuard {
                                    pattern: node.children[0],
                                    node: guard,
                                    condition: self.module.nodes()[guard.0].children[0],
                                    body: node.children[2],
                                    keyword,
                                });
                                pending.push(Work::Guard(guard, node.children[0], clean));
                            }
                        }
                    }
                    continue;
                }
                Work::Fallback(id, cx) => {
                    let node = &self.module.nodes()[id.0];
                    let target = node.children[0];
                    let ty = self.ty(self.result.type_table[target.0]);
                    let payload = match ty {
                        Type::Enum(e) => self
                            .result
                            .sums
                            .get(&e)
                            .filter(|k| k.family == nova_types::SumFamily::Option)
                            .map(|k| k.arguments[0]),
                        _ => None,
                    };
                    if payload.is_none() && ty != Type::Error {
                        self.report(
                            2101,
                            self.module.nodes()[target.0].span,
                            "defaulting requires Option<T>",
                            None,
                        );
                    }
                    if matches!(node.kind, HirKind::FillNone) && !self.assignment_target(target) {
                        self.report(2101, node.span, "??= requires a mutable Option place", None);
                    }
                    let ty = payload.unwrap_or(Type::Error);
                    if ty.span_element().is_some() {
                        self.report(2101, node.span, "cannot default a borrowed span", None);
                    }
                    let expected = self.result.types.intern(ty);
                    pending.push(Work::Enter(
                        node.children[1],
                        Context {
                            expected: Some(expected),
                            expected_span: Some(self.module.nodes()[target.0].span),
                            direct_callee: false,
                            ..cx
                        },
                    ));
                    continue;
                }
                Work::AssignmentValue(id, cx) => {
                    let n = &self.module.nodes()[id.0];
                    let expected = if self
                        .result
                        .initializer_fields
                        .contains_key(&n.children[0].0)
                        || self.assignment_target(n.children[0])
                    {
                        self.result.type_table[n.children[0].0]
                    } else {
                        self.result.types.intern(Type::Error)
                    };
                    pending.push(Work::Enter(
                        n.children[1],
                        Context {
                            expected: if matches!(n.kind, HirKind::CompoundAssignment(Symbol::Plus))
                                && self.ty(expected) == Type::String
                                && self
                                    .module
                                    .owner(id)
                                    .is_some_and(|i| self.module.units()[i].edition_02)
                            {
                                None
                            } else {
                                Some(expected)
                            },
                            expected_span: Some(self.module.nodes()[n.children[0].0].span),
                            direct_callee: false,
                            ..cx
                        },
                    ));
                    continue;
                }
                Work::FoldCallback(id, cx) => {
                    let node = &self.module.nodes()[id.0];
                    let receiver = self.module.nodes()[node.children[0].0].children[0];
                    let callback = self.visitor_type(id, receiver);
                    let expected = Some(self.result.types.intern(callback));
                    pending.push(Work::Enter(
                        node.children[2],
                        Context {
                            expected,
                            expected_span: Some(self.module.nodes()[receiver.0].span),
                            direct_callee: false,
                            ..cx
                        },
                    ));
                    continue;
                }
                Work::MethodArguments(id, cx) => {
                    let node = &self.module.nodes()[id.0];
                    let head = node.children[0];
                    let array = self.result.array_methods[head.0];
                    let primitive = self.result.primitive_methods.get(&head).copied();
                    if array.is_some() || primitive.is_some() {
                        let receiver = self.module.nodes()[head.0].children[0];
                        let primitive_arguments = primitive.map(|method| {
                            method.arguments(self.ty(self.result.type_table[receiver.0]))
                        });
                        if array == Some(ArrayMethod::CopyTo) {
                            if let Some(&arg) = node.children.get(1) {
                                self.change_arguments.insert(self.module.ungroup(arg).0);
                            }
                        }
                        // The initial expression determines the accumulator type before checking the lambda.
                        if array == Some(ArrayMethod::Fold) && node.children.len() == 3 {
                            pending.push(Work::FoldCallback(id, cx));
                            pending.push(Work::Enter(
                                node.children[1],
                                Context {
                                    expected: None,
                                    expected_span: None,
                                    direct_callee: false,
                                    ..cx
                                },
                            ));
                            continue;
                        }
                        let array_argument = match array {
                            Some(ArrayMethod::Push) => {
                                self.array_element(Some(self.result.type_table[receiver.0]))
                            }
                            Some(ArrayMethod::Reserve) => {
                                Some(self.result.types.intern(Type::UInt64))
                            }
                            _ => None,
                        };
                        for (index, &child) in node.children[1..].iter().enumerate().rev() {
                            let expected = if array == Some(ArrayMethod::Map) && index == 0 {
                                self.array_element(cx.expected).and_then(|result| {
                                    let (Type::Array(item)
                                    | Type::Span(item)
                                    | Type::ReadOnlySpan(item)) =
                                        self.ty(self.result.type_table[receiver.0])
                                    else {
                                        return None;
                                    };
                                    let callback = self.intern_function_pointer(
                                        id,
                                        FunctionPointerSignature {
                                            parameters: vec![(nova_hir::PassingMode::Read, item)],
                                            result,
                                        },
                                    );
                                    Some(self.result.types.intern(callback))
                                })
                            } else if let Some(PrimitiveMethod::SumMap {
                                index: variant,
                                flatten,
                            }) = primitive
                            {
                                self.sum_map_callback_type(
                                    id,
                                    receiver,
                                    variant,
                                    flatten,
                                    cx.expected,
                                )
                            } else if primitive == Some(PrimitiveMethod::SumOkOr) {
                                cx.expected
                                    .and_then(|t| match self.ty(t) {
                                        Type::Enum(dst) => {
                                            self.result.sums.get(&dst)?.arguments.get(1).copied()
                                        }
                                        _ => None,
                                    })
                                    .map(|ty| self.result.types.intern(ty))
                            } else if let Some(arguments) = primitive_arguments {
                                arguments
                                    .get(index)
                                    .copied()
                                    .flatten()
                                    .map(|ty| self.result.types.intern(ty))
                            } else if matches!(
                                (array, index),
                                (Some(ArrayMethod::Extend), 0)
                                    | (Some(ArrayMethod::InsertRange), 1)
                            ) && matches!(
                                self.module.nodes()[self.module.ungroup(child).0].kind,
                                HirKind::Array
                            ) {
                                Some(self.result.type_table[receiver.0])
                            } else if (matches!(
                                array,
                                Some(ArrayMethod::Set | ArrayMethod::Insert | ArrayMethod::Resize)
                            ) && index == 1)
                                || (matches!(
                                    array,
                                    Some(
                                        ArrayMethod::Fill
                                            | ArrayMethod::Remove
                                            | ArrayMethod::Contains
                                            | ArrayMethod::IndexOf
                                            | ArrayMethod::BinarySearch
                                            | ArrayMethod::LastIndexOf
                                    )
                                ) && index == 0)
                            {
                                match self.ty(self.result.type_table[receiver.0]) {
                                    Type::Array(e) | Type::Span(e) | Type::ReadOnlySpan(e) => {
                                        Some(e)
                                    }
                                    Type::Tuple(sid) => self.result.fixed_arrays.get(&sid).copied(),
                                    _ => None,
                                }
                            } else if matches!(
                                array,
                                Some(
                                    ArrayMethod::ForEach
                                        | ArrayMethod::Retain
                                        | ArrayMethod::Any
                                        | ArrayMethod::All
                                        | ArrayMethod::Find
                                        | ArrayMethod::FindLast
                                        | ArrayMethod::Reduce
                                        | ArrayMethod::Filter
                                        | ArrayMethod::Count
                                )
                            ) && index == 0
                            {
                                let callback = self.visitor_type(id, receiver);
                                Some(self.result.types.intern(callback))
                            } else if let Type::Map(k, v) =
                                self.ty(self.result.type_table[receiver.0])
                            {
                                [k, v].get(index).copied()
                            } else if index == 0 {
                                array_argument
                            } else {
                                None
                            };
                            pending.push(Work::Enter(
                                child,
                                Context {
                                    expected,
                                    expected_span: Some(self.module.nodes()[receiver.0].span),
                                    direct_callee: false,
                                    ..cx
                                },
                            ));
                        }
                        continue;
                    }
                    if self.overload_group(id).is_some() {
                        self.schedule_overload_arguments(id, cx, &mut pending);
                        continue;
                    }
                    self.prepare_named_call(id);
                    let def = self.callee_definition(node.children[0]);
                    if def.is_none() && self.function_pointer_head(node.children[0]).is_some() {
                        self.schedule_function_pointer_arguments(id, cx, &mut pending);
                        continue;
                    }
                    for (ordinal, &child) in node.children[1..].iter().enumerate().rev() {
                        let at = self.argument_mappings[id.0]
                            .as_ref()
                            .map_or(Some(ordinal), |m| m.parameters[ordinal]);
                        self.allow_change_argument(child, def, at);
                        let signature = def.and_then(|d| self.result.signatures[d.0].as_ref());
                        let expected = signature
                            .and_then(|s| at.and_then(|a| s.parameters.get(a)))
                            .copied();
                        let expected_span = signature
                            .and_then(|s| at.and_then(|a| s.parameter_spans.get(a)))
                            .copied()
                            .flatten();
                        pending.push(Work::Enter(
                            child,
                            Context {
                                expected,
                                expected_span,
                                direct_callee: false,
                                ..cx
                            },
                        ));
                    }
                    continue;
                }
                Work::FunctionPointerArguments(id, cx) => {
                    self.schedule_function_pointer_arguments(id, cx, &mut pending);
                    continue;
                }
                Work::Enter(id, cx) => (id, cx, false),
                Work::Exit(id, cx) => (id, cx, true),
            };
            if exit {
                if self.overload_group(id).is_some() {
                    if !self.select_overload(id) {
                        self.set(id, Type::Error);
                        continue;
                    }
                    self.prepare_named_call(id);
                }
                self.finish(id, context);
                let node = &self.module.nodes()[id.0];
                if matches!(node.kind, HirKind::Block) {
                    self.deferred_reads
                        .truncate(loan_bases.pop().expect("entered block"));
                } else if !self.deferred_reads.is_empty() {
                    let target = match node.kind {
                        HirKind::Assignment
                        | HirKind::CompoundAssignment(_)
                        | HirKind::FillNone => Some(node.children[0]),
                        HirKind::Change { .. } | HirKind::Step { .. } | HirKind::Call => {
                            self.ownership_write_place(id)
                        }
                        _ => None,
                    };
                    if let Some(place) = target {
                        self.check_deferred_read(place);
                    }
                }
                self.result.always_returns[id.0] = self.flow[id.0] == Flow::Return;
                self.apply_expected(id, context);
                continue;
            }
            let node = &self.module.nodes()[id.0];
            if matches!(node.kind, HirKind::Block) {
                loan_bases.push(self.deferred_reads.len());
            }
            if matches!(node.kind, HirKind::Lambda { .. }) {
                // The next specialization round checks the lifted body's own return context.
                if let Some(expected) = context
                    .expected
                    .filter(|&ty| matches!(self.ty(ty), Type::FunctionPointer(_)))
                {
                    let mut budget = generics::MAX_TYPE_ARGUMENT_NODES;
                    if let Some(signature) =
                        self.specialization_type(self.ty(expected), 0, &mut budget)
                    {
                        self.result.lambda_pointer_contexts.insert(id, signature);
                    }
                    self.result.type_table[id.0] = expected;
                } else {
                    self.set(id, Type::Error);
                }
                continue;
            }
            if node.kind == HirKind::Call
                && !self.foreign_modules.is_empty()
                && self.prepare_foreign_call(id, context, &mut pending)
            {
                continue;
            }
            if self.overload_group(id).is_some() {
                pending.push(Work::Exit(id, context));
                self.schedule_overload_arguments(id, context, &mut pending);
                pending.push(Work::Enter(
                    node.children[0],
                    Context {
                        expected: None,
                        expected_span: None,
                        direct_callee: true,
                        ..context
                    },
                ));
                continue;
            }
            if node.kind == HirKind::Call && self.module.has_generic_templates() {
                if let Some(call) = self.prepare_generic_call(id, context) {
                    pending.push(Work::GenericArgument(call));
                    if matches!(
                        self.module.nodes()[node.children[0].0].kind,
                        HirKind::VariantPath { .. }
                    ) {
                        self.set(node.children[0], Type::Unit);
                        continue;
                    }
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: true,
                            ..context
                        },
                    ));
                    continue;
                }
            }
            pending.push(Work::Exit(id, context));
            if node.kind == HirKind::Call
                && matches!(
                    self.module.nodes()[node.children[0].0].kind,
                    HirKind::Projection { .. }
                )
            {
                let projection = &self.module.nodes()[node.children[0].0];
                self.mark_nested_read(projection.children[0]);
                pending.push(Work::MethodArguments(id, context));
                pending.push(Work::Enter(
                    node.children[0],
                    Context {
                        expected: None,
                        expected_span: None,
                        direct_callee: true,
                        ..context
                    },
                ));
                continue;
            }
            if node.kind == HirKind::Call {
                self.prepare_named_call(id);
            }
            if matches!(
                node.kind,
                HirKind::Index
                    | HirKind::SafeField { .. }
                    | HirKind::Projection { .. }
                    | HirKind::TupleProjection { .. }
                    | HirKind::Exists { .. }
                    | HirKind::Interpolation
                    | HirKind::FormattedInterpolation(_)
            ) {
                self.mark_nested_read(node.children[0]);
            }
            match node.kind {
                HirKind::Unsafe => {
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            in_unsafe: true,
                            ..context
                        },
                    ));
                }
                HirKind::ForIter { .. } => {
                    pending.push(Work::RangeBody(id, context));
                    pending.push(Work::Enter(
                        node.children[1],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::For { .. } => {
                    pending.push(Work::RangeBody(id, context));
                    let left = node.children[1];
                    let right = node.children[2];
                    let clean = Context {
                        expected: None,
                        expected_span: None,
                        direct_callee: false,
                        ..context
                    };
                    if self.literal_only[left.0] != self.literal_only[right.0] {
                        let (literal, typed) = if self.literal_only[left.0] {
                            (left, right)
                        } else {
                            (right, left)
                        };
                        pending.push(Work::Peer {
                            literal,
                            typed,
                            context: clean,
                            floating: false,
                        });
                        pending.push(Work::Enter(typed, clean));
                    } else {
                        pending.push(Work::Enter(right, clean));
                        pending.push(Work::Enter(left, clean));
                    }
                }
                HirKind::Loop { .. } => {
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            loop_depth: context.loop_depth + 1,
                            ..context
                        },
                    ));
                }
                HirKind::MatchGuard { keyword } => {
                    let expected = self.result.types.intern(Type::Bool);
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: Some(expected),
                            expected_span: Some(keyword),
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Match { .. } => {
                    pending.push(Work::MatchArms(id, context));
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Assignment | HirKind::CompoundAssignment(_) => {
                    let target = node.children[0];
                    self.mark_nested_read(target);
                    pending.push(Work::AssignmentValue(id, context));
                    pending.push(Work::Enter(
                        target,
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: true,
                            ..context
                        },
                    ));
                }
                HirKind::While => {
                    pending.push(Work::Enter(
                        node.children[1],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            loop_depth: context.loop_depth + 1,
                            ..context
                        },
                    ));
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::DestructuringBinding {
                    colon, constant, ..
                } => {
                    let expected = colon.map(|_| self.type_syntax(node.children[1]));
                    pending.push(Work::Enter(
                        *node.children.last().expect("initializer"),
                        Context {
                            expected,
                            expected_span: colon
                                .map(|_| self.module.nodes()[node.children[1].0].span),
                            direct_callee: false,
                            const_declaration: if constant {
                                Some(id)
                            } else {
                                context.const_declaration
                            },
                            ..context
                        },
                    ));
                }
                HirKind::Binding {
                    has_type, constant, ..
                } => {
                    let expected = if has_type {
                        Some(self.type_syntax(node.children[0]))
                    } else {
                        None
                    };
                    pending.push(Work::Enter(
                        *node.children.last().expect("binding initializer"),
                        Context {
                            expected,
                            const_declaration: if constant {
                                Some(id)
                            } else {
                                context.const_declaration
                            },
                            expected_span: if has_type {
                                Some(self.module.nodes()[node.children[0].0].span)
                            } else {
                                None
                            },
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Return => {
                    if let Some(&value) = node.children.first() {
                        pending.push(Work::Enter(
                            value,
                            Context {
                                expected: self
                                    .lambda_returns
                                    .is_none()
                                    .then_some(context.return_type),
                                expected_span: context.return_span,
                                direct_callee: false,
                                ..context
                            },
                        ));
                    }
                }
                HirKind::Call
                    if matches!(
                        self.module.nodes()[node.children[0].0].kind,
                        HirKind::VariantPath { .. }
                    ) =>
                {
                    let head = node.children[0];
                    if let Some(method) = self.static_primitive_method(head) {
                        self.set(head, Type::Function);
                        self.result.primitive_methods.insert(head, method);
                        let argument = match method {
                            PrimitiveMethod::AtomicNew => self.atomic_initializer_expected(context),
                            PrimitiveMethod::MutexNew => self
                                .mutex_initializer_expected(context)
                                .map_or(Type::Error, |payload| self.ty(payload)),
                            _ => self.static_argument_type(method),
                        };
                        let arguments = method.arguments(argument);
                        for (index, &child) in node.children[1..].iter().enumerate().rev() {
                            let expected = arguments
                                .get(index)
                                .copied()
                                .flatten()
                                .filter(|ty| *ty != Type::Error)
                                .map(|ty| self.result.types.intern(ty));
                            pending.push(Work::Enter(
                                child,
                                Context {
                                    expected,
                                    expected_span: None,
                                    direct_callee: false,
                                    ..context
                                },
                            ));
                        }
                        continue;
                    }
                    if self.is_shared_new(head) {
                        self.set(head, Type::Function);
                        self.result.shared_methods[head.0] = Some(SharedMethod::New);
                        let expected = context.expected.and_then(|ty| match self.ty(ty) {
                            Type::Shared(payload) => Some(payload),
                            _ => None,
                        });
                        for &child in node.children[1..].iter().rev() {
                            pending.push(Work::Enter(
                                child,
                                Context {
                                    expected,
                                    direct_callee: false,
                                    ..context
                                },
                            ));
                        }
                        continue;
                    }
                    let builtin = self.sum_head(head).is_some();
                    let variant = if builtin {
                        self.prepare_sum(head, context.expected)
                    } else {
                        self.resolve_variant(head, context.expected.map(|ty| self.ty(ty)))
                    };
                    self.result.variants[id.0] = variant;
                    if self.has_named(id) && (builtin || variant.is_some()) {
                        self.reject_named_constructor(id);
                    }
                    for (at, &child) in node.children.iter().enumerate().rev() {
                        let expected = variant
                            .and_then(|v| self.result.enums.get(&v.enumeration))
                            .and_then(|s| {
                                s.variants[variant.expect("variant").index]
                                    .fields
                                    .get(at.saturating_sub(1))
                            })
                            .map(|f| self.result.types.intern(f.ty));
                        if at == 0 && builtin {
                            self.set(child, Type::Unit);
                            continue;
                        }
                        pending.push(Work::Enter(
                            child,
                            Context {
                                expected: if at == 0 || self.argument_mappings[id.0].is_some() {
                                    None
                                } else {
                                    expected
                                },
                                expected_span: None,
                                direct_callee: at == 0,
                                ..context
                            },
                        ));
                    }
                }
                HirKind::Call => {
                    let def = self.callee_definition(node.children[0]);
                    if def.is_none() {
                        pending.push(Work::FunctionPointerArguments(id, context));
                        pending.push(Work::Enter(
                            node.children[0],
                            Context {
                                expected: None,
                                expected_span: None,
                                direct_callee: true,
                                ..context
                            },
                        ));
                        continue;
                    }
                    let constructor = self.has_named(id)
                        && def.is_some_and(|d| {
                            matches!(
                                self.resolved.definitions[d.0].kind,
                                DefinitionKind::Struct(_)
                            )
                        });
                    for (index, &child) in node.children.iter().enumerate().rev() {
                        let parameter = if index == 0 {
                            None
                        } else {
                            self.argument_mappings[id.0]
                                .as_ref()
                                .map_or(Some(index - 1), |m| m.parameters[index - 1])
                        };
                        self.allow_change_argument(child, def, parameter);
                        let expected = if index == 0
                            || def.is_some_and(|d| {
                                matches!(
                                    self.resolved.definitions[d.0].kind,
                                    DefinitionKind::BuiltinOutput
                                )
                            }) {
                            None
                        } else {
                            def.and_then(|d| self.result.signatures[d.0].as_ref())
                                .and_then(|s| parameter.and_then(|p| s.parameters.get(p)))
                                .copied()
                        };
                        pending.push(Work::Enter(
                            child,
                            Context {
                                expected,
                                expected_span: def.and_then(|d| {
                                    parameter.and_then(|p| {
                                        self.argument_expected_span(d, p, constructor)
                                    })
                                }),
                                direct_callee: index == 0,
                                ..context
                            },
                        ));
                    }
                }
                HirKind::Prefix(Symbol::Minus)
                    if matches!(
                        self.module.nodes()[node.children[0].0].kind,
                        HirKind::Integer(_)
                    ) =>
                {
                    let child = node.children[0];
                    let HirKind::Integer(ref spelling) = self.module.nodes()[child.0].kind else {
                        unreachable!()
                    };
                    self.literal(id, spelling, true, context);
                    let ty = self.result.type_table[id.0];
                    self.result.type_table[child.0] = ty;
                    pending.pop();
                    self.apply_expected(id, context);
                }
                HirKind::Coalesce | HirKind::FillNone => {
                    let target = node.children[0];
                    if matches!(node.kind, HirKind::FillNone) {
                        self.mark_nested_read(target);
                    }
                    pending.push(Work::Fallback(id, context));
                    pending.push(Work::Enter(
                        target,
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Conditional => {
                    for &child in node.children[1..].iter().rev() {
                        pending.push(Work::Enter(
                            child,
                            Context {
                                direct_callee: false,
                                ..context
                            },
                        ));
                    }
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Binary(op) if !matches!(op, Symbol::AndAnd | Symbol::OrOr) => {
                    let left = node.children[0];
                    let right = node.children[1];
                    let clean = Context {
                        expected: None,
                        expected_span: None,
                        direct_callee: false,
                        ..context
                    };
                    let arithmetic = matches!(
                        op,
                        Symbol::Plus
                            | Symbol::Minus
                            | Symbol::Power
                            | Symbol::Star
                            | Symbol::Slash
                            | Symbol::ShiftLeft
                            | Symbol::ShiftRight
                            | Symbol::BitAnd
                            | Symbol::BitXor
                            | Symbol::BitOr
                            | Symbol::Percent
                    );
                    let expected = context.expected.filter(|ty| {
                        arithmetic
                            && (self.ty(*ty).integer().is_some()
                                || self.ty(*ty) == Type::Error
                                || (!matches!(
                                    op,
                                    Symbol::ShiftLeft
                                        | Symbol::ShiftRight
                                        | Symbol::BitAnd
                                        | Symbol::BitXor
                                        | Symbol::BitOr
                                        | Symbol::Percent
                                ) && self.ty(*ty).float().is_some()
                                    && (self.float_literal_only[left.0]
                                        || self.float_literal_only[right.0])))
                    });
                    if let Some(expected) = expected {
                        for child in [right, left] {
                            let cx = if if self.ty(expected).float().is_some() {
                                self.float_literal_only[child.0]
                            } else {
                                self.literal_only[child.0]
                            } {
                                Context {
                                    expected: Some(expected),
                                    ..context
                                }
                            } else {
                                clean
                            };
                            pending.push(Work::Enter(child, cx));
                        }
                    } else if self.literal_only[left.0] != self.literal_only[right.0]
                        || self.float_literal_only[left.0] != self.float_literal_only[right.0]
                    {
                        let floating = self.literal_only[left.0] == self.literal_only[right.0];
                        let flags = if floating {
                            &self.float_literal_only
                        } else {
                            &self.literal_only
                        };
                        let (literal, typed) = if flags[left.0] {
                            (left, right)
                        } else {
                            (right, left)
                        };
                        pending.push(Work::Peer {
                            literal,
                            typed,
                            context: clean,
                            floating,
                        });
                        pending.push(Work::Enter(typed, clean));
                    } else {
                        pending.push(Work::Enter(right, clean));
                        pending.push(Work::Enter(left, clean));
                    }
                }
                HirKind::Prefix(Symbol::BitNot | Symbol::Plus | Symbol::Minus) => {
                    let child = node.children[0];
                    let cx = if self.literal_only[child.0] || self.float_literal_only[child.0] {
                        context
                    } else {
                        Context {
                            expected: None,
                            expected_span: None,
                            ..context
                        }
                    };
                    pending.push(Work::Enter(child, cx));
                }
                HirKind::Try { .. }
                | HirKind::Exists { .. }
                | HirKind::Take { .. }
                | HirKind::Step { .. }
                | HirKind::Change { .. } => {
                    if matches!(node.kind, HirKind::Step { .. } | HirKind::Change { .. }) {
                        self.mark_nested_read(node.children[0]);
                    }
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                }
                HirKind::Cast { .. } => {
                    pending.push(Work::Enter(
                        node.children[1],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: false,
                            ..context
                        },
                    ));
                    // Allow inspection of a bare function's type, solely so the
                    // cast itself reports N2101 rather than first-class N1102.
                    pending.push(Work::Enter(
                        node.children[0],
                        Context {
                            expected: None,
                            expected_span: None,
                            direct_callee: true,
                            ..context
                        },
                    ));
                }
                HirKind::Tuple => {
                    let expected = context.expected.map(|t| self.ty(t));
                    let fields = expected.and_then(|ty| {
                        if let Type::Tuple(sid) = ty {
                            Some(self.result.structs[&sid].fields.clone())
                        } else {
                            None
                        }
                    });
                    for (index, &child) in node.children.iter().enumerate().rev() {
                        let expected = fields
                            .as_ref()
                            .filter(|f| f.len() == node.children.len())
                            .map(|f| self.result.types.intern(f[index].ty));
                        pending.push(Work::Enter(
                            child,
                            Context {
                                expected,
                                direct_callee: false,
                                ..context
                            },
                        ));
                    }
                }
                HirKind::Array => {
                    let expected = self
                        .fixed_element(context.expected)
                        .or_else(|| self.array_element(context.expected));
                    // Defer only expressions that cannot supply their own type.
                    // The HIR children and MIR evaluation order stay unchanged.
                    let peer = if expected.is_none() && node.children.len() > 1 {
                        node.children
                            .iter()
                            .copied()
                            .find(|&child| self.array_priorities[child.0] < 2)
                    } else {
                        None
                    };
                    if let Some(peer) = peer {
                        for &child in node.children.iter().rev() {
                            if self.array_priorities[child.0] == 2 {
                                pending.push(Work::ArrayPeer(child, peer, context));
                            }
                        }
                    }
                    pending.extend(
                        node.children
                            .iter()
                            .rev()
                            .filter(|&&child| peer.is_none() || self.array_priorities[child.0] < 2)
                            .map(|&child| {
                                Work::Enter(
                                    child,
                                    Context {
                                        expected,
                                        direct_callee: false,
                                        ..context
                                    },
                                )
                            }),
                    );
                }
                HirKind::Group | HirKind::NamedArgument { .. } => {
                    pending.push(Work::Enter(node.children[0], context));
                }
                _ => {
                    for &child in node.children.iter().rev() {
                        pending.push(Work::Enter(
                            child,
                            Context {
                                expected: None,
                                expected_span: None,
                                direct_callee: false,
                                ..context
                            },
                        ));
                    }
                }
            }
        }
    }
    fn callee_definition(&self, mut id: HirId) -> Option<DefId> {
        if let Some(def) = self.overload_targets.get(&id.0) {
            return Some(*def);
        }
        if let Some(instance) = self.module.specialization_target(id) {
            let head = self.module.ungroup(id);
            let Some(Resolution::Definition(source)) = self.resolved.references[head.0] else {
                return None;
            };
            let (DefinitionKind::Function(template) | DefinitionKind::Struct(template)) =
                self.resolved.definitions[source.0].kind
            else {
                return None;
            };
            if self.module.specialization_template(instance) != Some(template) {
                return None;
            }
            let def = self.resolved.declaration_ids[instance.0]?;
            return Some(
                self.resolved
                    .initializers
                    .get(&def.0)
                    .copied()
                    .unwrap_or(def),
            );
        }
        if let Some(def) = self.result.method_callees[id.0] {
            return Some(def);
        }
        while self.module.nodes()[id.0].kind == HirKind::Group {
            id = self.module.nodes()[id.0].children[0];
        }
        if let Some(Resolution::Definition(def)) = self.resolved.references[id.0] {
            if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::Struct(template) if self.module.generic_parameters(template).is_some())
            {
                return Some(def);
            }
            if matches!(
                self.resolved.definitions[def.0].kind,
                DefinitionKind::Function(_)
                    | DefinitionKind::BuiltinPrint
                    | DefinitionKind::BuiltinOutput
                    | DefinitionKind::BuiltinArgs
                    | DefinitionKind::Struct(_)
            ) {
                return Some(
                    self.resolved
                        .initializers
                        .get(&def.0)
                        .copied()
                        .unwrap_or(def),
                );
            }
        }
        None
    }
    fn apply_expected(&mut self, id: HirId, context: Context) {
        if let Some(expected) = context.expected {
            if self.mismatch(id, expected, context.expected_span) {
                self.set(id, Type::Error);
            }
        }
    }
    fn finish(&mut self, id: HirId, context: Context) {
        let node = &self.module.nodes()[id.0];
        match &node.kind {
            HirKind::DestructuringBinding { constant, .. } => {
                let valid = self.prepare_destructuring(id);
                if *constant {
                    self.evaluate_const_destructuring(id, valid);
                }
                self.set(id, Type::Unit);
            }
            HirKind::MatchGuard { .. } => {
                self.set(id, self.ty(self.result.type_table[node.children[0].0]));
            }
            HirKind::Match { .. } => {
                let flows = node.children[1..]
                    .iter()
                    .filter(|a| self.module.nodes()[a.0].kind == HirKind::Arm)
                    .map(|a| {
                        self.flow[self.module.nodes()[a.0]
                            .children
                            .last()
                            .expect("arm body")
                            .0]
                    })
                    .collect::<Vec<_>>();
                if self.result.exhaustive_matches.contains(&id.0) && !flows.is_empty() {
                    self.flow[id.0] = if flows.iter().all(|f| *f == Flow::Return) {
                        Flow::Return
                    } else if flows.iter().all(|f| *f != Flow::Fallthrough) {
                        Flow::Jump
                    } else {
                        Flow::Fallthrough
                    };
                }
                self.set(id, Type::Unit);
            }
            HirKind::Exists { .. } => {
                let operand = node.children[0];
                let source = self.ty(self.result.type_table[operand.0]);
                let valid = matches!(source, Type::Enum(e)
                    if self.result.sums.get(&e).is_some_and(|k| k.family == nova_types::SumFamily::Option));
                if !valid && source != Type::Error {
                    self.report(
                        2101,
                        self.module.nodes()[operand.0].span,
                        "exists operand must be an intrinsic Option",
                        None,
                    );
                }
                self.set(id, if valid { Type::Bool } else { Type::Error });
            }
            HirKind::Try { keyword } => {
                let operand = node.children[0];
                let source = self.ty(self.result.type_table[operand.0]);
                if let Some(declaration) = context.const_declaration {
                    self.report(
                        3201,
                        *keyword,
                        "try is not permitted in a const initializer",
                        Some(self.module.nodes()[declaration.0].span),
                    );
                    self.set(id, Type::Error);
                    return;
                }
                if source == Type::Error {
                    self.set(id, Type::Error);
                    return;
                }
                let source_key = match source {
                    Type::Enum(e) => self
                        .result
                        .sums
                        .get(&e)
                        .filter(|k| k.family == nova_types::SumFamily::Result)
                        .cloned(),
                    _ => None,
                };
                if source_key.is_some() {
                    if let Some(place) = self.owned_projection(operand) {
                        self.report_partial_move(place);
                        self.set(id, Type::Error);
                        return;
                    }
                    if self.result.requires_move(source)
                        && self.check_read_owned_move(operand, false)
                    {
                        self.set(id, Type::Error);
                        return;
                    }
                }
                let destination = self.ty(context.return_type);
                let destination_key = match destination {
                    Type::Enum(e) => self
                        .result
                        .sums
                        .get(&e)
                        .filter(|k| k.family == nova_types::SumFamily::Result)
                        .cloned(),
                    _ => None,
                };
                let mut invalid = false;
                if source_key.is_none() {
                    self.report(
                        2101,
                        self.module.nodes()[operand.0].span,
                        "try operand must be an intrinsic Result",
                        None,
                    );
                    invalid = true;
                }
                if destination_key.is_none() && destination != Type::Error {
                    self.report(
                        3002,
                        *keyword,
                        "try requires an intrinsic Result function return type",
                        context.return_span,
                    );
                    invalid = true;
                }
                if let (Some(from), Some(to)) = (&source_key, &destination_key) {
                    if from.arguments[1] != to.arguments[1] {
                        self.report(
                            2101,
                            *keyword,
                            "try Error types must be exactly identical",
                            context.return_span,
                        );
                        invalid = true;
                    }
                }
                self.set(
                    id,
                    if invalid || destination == Type::Error {
                        Type::Error
                    } else {
                        source_key.map_or(Type::Error, |k| k.arguments[0])
                    },
                );
            }
            HirKind::Change { keyword } => {
                let target = self.module.ungroup(node.children[0]);
                let ty = self.ty(self.result.type_table[target.0]);
                let valid = if !self.change_arguments.contains(&id.0) {
                    self.report(
                        2201,
                        *keyword,
                        "change is only valid as an argument to a change parameter",
                        None,
                    );
                    false
                } else if ty == Type::Error {
                    false
                } else if context.expected.is_some_and(|expected| {
                    self.ty(expected) != ty && self.ty(expected) != Type::Error
                }) {
                    self.report(
                        3002,
                        self.module.nodes()[target.0].span,
                        "change argument type must exactly match its parameter",
                        context.expected_span,
                    );
                    false
                } else {
                    self.check_change_place(target)
                };
                self.set(id, if valid { ty } else { Type::Error });
            }
            HirKind::Take { .. } => {
                let target = node.children[0];
                let ty = self.ty(self.result.type_table[target.0]);
                let local = matches!(self.resolved.references[self.module.ungroup(target).0], Some(Resolution::Definition(def))
                    if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::Local(_) | DefinitionKind::Parameter(_))
                        && !self.resolved.definitions[def.0].constant);
                let worker = self.module.nodes()[self.module.ungroup(target).0].kind
                    == HirKind::WorkerEnvironment;
                if ty == Type::Error || self.check_read_owned_move(target, false) {
                    self.set(id, Type::Error);
                } else if (local || worker) && self.needs_drop(ty) {
                    self.set(id, ty);
                } else {
                    let mut owner = target;
                    let mut projected = false;
                    loop {
                        let place = &self.module.nodes()[owner.0];
                        match place.kind {
                            HirKind::Group => {}
                            HirKind::Projection { .. }
                            | HirKind::TupleProjection { .. }
                            | HirKind::Index => {
                                projected = true;
                            }
                            _ => break,
                        }
                        owner = place.children[0];
                    }
                    if projected {
                        self.report(
                            4103,
                            self.module.nodes()[target.0].span,
                            "cannot take part of a value; move the whole owner instead",
                            Some(self.module.nodes()[owner.0].span),
                        );
                    } else {
                        self.report(
                            1102,
                            node.span,
                            "take requires an owned local or parameter of a supported type",
                            None,
                        );
                    }
                    self.set(id, Type::Error);
                }
            }
            HirKind::None => self.finish_sum_value(id, context.expected),
            HirKind::VariantPath { .. } if self.static_primitive_method(id).is_some() => {
                self.report(
                    1102,
                    node.span,
                    "static primitive methods require a direct call",
                    None,
                );
                self.set(id, Type::Error);
            }
            HirKind::VariantPath { .. }
                if self.sum_head(id).is_some() && !context.direct_callee =>
            {
                self.finish_sum_value(id, context.expected)
            }
            HirKind::VariantPath { .. } => self.finish_variant(
                id,
                context.direct_callee,
                context.expected.map(|ty| self.ty(ty)),
            ),
            HirKind::Call if self.result.pointer_null_tests.contains(&node.children[0]) => {
                if node.children.len() != 1 {
                    self.report(2201, node.span, "isNull() takes no arguments", None);
                    self.set(id, Type::Error);
                } else {
                    self.set(id, Type::Bool);
                }
            }
            HirKind::Call if self.result.foreign_calls.contains_key(&id) => {
                self.set(id, self.result.foreign_calls[&id].result);
            }
            HirKind::Call
                if self
                    .result
                    .primitive_methods
                    .contains_key(&node.children[0]) =>
            {
                self.finish_primitive_call(id, context);
            }
            HirKind::Call if self.result.shared_methods[node.children[0].0].is_some() => {
                self.finish_shared_call(id);
            }
            HirKind::Call if self.result.array_methods[node.children[0].0].is_some() => {
                self.finish_array_method(id);
            }
            HirKind::Call if self.argument_mappings[id.0].is_some() => self.finish_named_call(id),
            HirKind::Call if self.sum_head(node.children[0]).is_some() => {
                self.finish_sum_call(id, context.expected)
            }
            HirKind::Call if self.result.variants[id.0].is_some() => self.finish_variant_call(id),
            HirKind::Error => self.set(id, Type::Error),
            HirKind::Integer(spelling) => self.literal(id, spelling, false, context),
            HirKind::Float(spelling) => {
                if context
                    .expected
                    .is_some_and(|ty| self.ty(ty) == Type::Error)
                {
                    self.set(id, Type::Error);
                    return;
                }
                let kind = context
                    .expected
                    .and_then(|ty| self.ty(ty).float())
                    .unwrap_or(FloatKind::F32);
                match FloatValue::parse_decimal(kind, spelling) {
                    Ok(value) => {
                        self.set(id, kind.ty());
                        self.result.float_literals[id.0] = Some(value);
                    }
                    Err(_) => {
                        self.report(
                            2102,
                            node.span,
                            "float literal is outside its expected/default finite range",
                            context.expected_span,
                        );
                        self.set(id, Type::Error);
                    }
                }
            }
            HirKind::Character(_) => self.set(id, Type::Char),
            HirKind::String(_) => self.set(id, Type::String),
            HirKind::Boolean(_) => self.set(id, Type::Bool),
            HirKind::Unit | HirKind::ClosureEnvironment => self.set(id, Type::Unit),
            HirKind::WorkerEnvironment => {
                let payload = self.result.type_table[node.children[0].0];
                let ty = self.handle_type(id, payload, false);
                self.set(id, ty);
            }
            HirKind::Name(_) => {
                if let Some(Resolution::Definition(def)) = self.resolved.references[id.0] {
                    let ty = self.result.definition_types[def.0];
                    if self.ty(ty) == Type::Function && !context.direct_callee {
                        let ty = if context.const_declaration.is_some() {
                            self.report(
                                1102,
                                node.span,
                                "function values require runtime evaluation",
                                None,
                            );
                            Type::Error
                        } else {
                            self.function_value(id, def, context.expected)
                        };
                        self.set(id, ty);
                    } else {
                        self.result.type_table[id.0] = ty;
                    }
                }
            }
            HirKind::Group | HirKind::NamedArgument { .. } => {
                self.result.type_table[id.0] = self.result.coercions[node.children[0].0]
                    .unwrap_or(self.result.type_table[node.children[0].0])
            }
            HirKind::Binding {
                has_type, constant, ..
            } => {
                let value = *node.children.last().expect("initializer");
                let inferred = self.result.type_table[value.0];
                let declared = if *has_type {
                    self.result.type_table[node.children[0].0]
                } else {
                    inferred
                };
                let mismatch = self.mismatch(
                    value,
                    declared,
                    if *has_type {
                        Some(self.module.nodes()[node.children[0].0].span)
                    } else {
                        None
                    },
                );
                let ty = if mismatch
                    || self.ty(inferred) == Type::Error
                    || (!*constant && self.check_read_owned_move(value, false))
                {
                    self.result.types.intern(Type::Error)
                } else {
                    declared
                };
                if let Some(def) = self.resolved.declaration_ids[id.0] {
                    self.result.definition_types[def.0] = ty;
                    if *constant {
                        if self.ty(ty) == Type::Error {
                            self.result.const_values[def.0] = ConstEvaluation::Invalid;
                        } else {
                            match const_eval::evaluate(
                                self.module,
                                self.resolved,
                                &self.result,
                                value,
                            ) {
                                Ok((value, nodes)) => {
                                    self.result.const_values[def.0] =
                                        ConstEvaluation::Value { value, nodes };
                                }
                                Err(error) => {
                                    self.report(
                                        error.code,
                                        self.module.nodes()[error.node.0].span,
                                        error.message,
                                        self.resolved.definitions[def.0].span,
                                    );
                                    if error.code == 3202 {
                                        self.result
                                            .diagnostics
                                            .last_mut()
                                            .expect("reported const budget")
                                            .notes
                                            .push(format!(
                                                "const initializer node limit: {CONST_NODE_LIMIT}"
                                            ));
                                    }
                                    self.result.const_values[def.0] = ConstEvaluation::Failed {
                                        code: error.code,
                                        nodes: error.nodes,
                                    };
                                    self.result.definition_types[def.0] =
                                        self.result.types.intern(Type::Error);
                                }
                            }
                        }
                    }
                }
                self.set(id, Type::Unit);
            }
            HirKind::Return => {
                self.flow[id.0] = Flow::Return;
                if let Some(returns) = &mut self.lambda_returns {
                    returns.push(id);
                    if let Some(&value) = node.children.first() {
                        self.check_read_owned_move(value, true);
                    }
                } else if self.in_initializer {
                    if node.children.first().is_some_and(|&value| {
                        !self.is_initializer_error_return(value, self.ty(context.return_type))
                    }) {
                        self.report(
                            3002,
                            node.span,
                            "init returns the initialized fields; use bare return or Result::Error",
                            None,
                        );
                    }
                } else if let Some(&value) = node.children.first() {
                    if !self.mismatch(value, context.return_type, context.return_span) {
                        self.check_read_owned_move(value, true);
                    }
                } else if !matches!(self.ty(context.return_type), Type::Unit | Type::Error) {
                    self.report(
                        3002,
                        node.span,
                        "bare return requires a Unit return type",
                        context.return_span,
                    );
                }
                self.set(id, Type::Unit);
            }
            HirKind::Assignment | HirKind::CompoundAssignment(_) => {
                if let HirKind::CompoundAssignment(op) = node.kind {
                    let target = node.children[0];
                    let ty = self.ty(self.result.type_table[target.0]);
                    if self.result.initializer_fields.contains_key(&target.0) {
                        self.report(
                            2101,
                            node.span,
                            "compound assignment requires an initialized field",
                            None,
                        );
                    } else if ty == Type::String
                        && op == Symbol::Plus
                        && self
                            .module
                            .owner(id)
                            .is_some_and(|i| self.module.units()[i].edition_02)
                    {
                        let rhs = node.children[1];
                        if !matches!(
                            self.ty(self.result.type_table[rhs.0]),
                            Type::Char | Type::String | Type::Error
                        ) {
                            self.report(
                                2101,
                                self.module.nodes()[rhs.0].span,
                                "string += requires string or char",
                                None,
                            );
                        }
                        self.check_update_loan(target, rhs, true);
                        self.set(id, Type::Unit);
                        return;
                    } else if ty != Type::Error
                        && !(ty.integer().is_some()
                            || ty.float().is_some()
                                && matches!(
                                    op,
                                    Symbol::Plus
                                        | Symbol::Minus
                                        | Symbol::Power
                                        | Symbol::Star
                                        | Symbol::Slash
                                ))
                    {
                        self.report(
                            2101,
                            node.span,
                            "invalid compound assignment operand type",
                            None,
                        );
                    }
                }
                self.check_update_loan(
                    node.children[0],
                    node.children[1],
                    matches!(node.kind, HirKind::CompoundAssignment(_)),
                );
                self.check_read_owned_move(node.children[1], false);
                self.set(id, Type::Unit);
            }
            HirKind::Array => self.finish_array(id, context.expected, context.expected_span),
            HirKind::Index => self.finish_index(id),
            HirKind::Tuple => {
                let mut invalid = false;
                for &child in &node.children {
                    invalid |= self.check_read_owned_move(child, false);
                }
                if invalid {
                    self.set(id, Type::Error);
                    return;
                }
                if let Some(expected) = context.expected {
                    if let Type::Tuple(sid) = self.ty(expected) {
                        let fields = self.result.structs[&sid].fields.clone();
                        if fields.len() == node.children.len() {
                            let mut invalid = false;
                            for (&child, field) in node.children.iter().zip(fields) {
                                let expected = self.result.types.intern(field.ty);
                                invalid |= self.mismatch(child, expected, None);
                            }
                            if invalid {
                                self.set(id, Type::Error);
                                return;
                            }
                        }
                    }
                }
                let fields = node
                    .children
                    .iter()
                    .map(|c| {
                        self.ty(self.result.coercions[c.0].unwrap_or(self.result.type_table[c.0]))
                    })
                    .collect();
                let ty = self.intern_tuple(id, fields, true);
                self.set(id, ty);
            }
            HirKind::TupleProjection { index, index_span } => {
                self.tuple_projection(id, *index, *index_span)
            }
            HirKind::SafeField { name, name_span } => self.safe_field(id, *name, *name_span),
            HirKind::Projection { name, name_span } => {
                self.projection(id, *name, *name_span, context.direct_callee)
            }
            HirKind::Break | HirKind::Continue => {
                if context.loop_depth == 0 {
                    self.report(3002, node.span, "jump requires an enclosing loop", None);
                }
                self.flow[id.0] = Flow::Jump;
                self.set(id, Type::Unit);
            }
            HirKind::ForIter { .. } | HirKind::For { .. } | HirKind::Loop { .. } => {
                self.set(id, Type::Unit)
            }
            HirKind::If | HirKind::While => {
                let condition = node.children[0];
                if !matches!(
                    self.ty(self.result.type_table[condition.0]),
                    Type::Bool | Type::Error
                ) {
                    self.report(
                        3001,
                        self.module.nodes()[condition.0].span,
                        "condition must be Bool",
                        None,
                    );
                }
                if node.kind == HirKind::If && node.children.len() == 3 {
                    let then_flow = self.flow[node.children[1].0];
                    let else_flow = self.flow[node.children[2].0];
                    self.flow[id.0] = if then_flow == Flow::Return && else_flow == Flow::Return {
                        Flow::Return
                    } else if then_flow != Flow::Fallthrough && else_flow != Flow::Fallthrough {
                        Flow::Jump
                    } else {
                        Flow::Fallthrough
                    };
                }
                self.set(id, Type::Unit);
            }
            HirKind::Defer => {
                let call = node.children[0];
                if let Some(owners) = self.deferred_captures(call) {
                    self.deferred_reads
                        .extend(owners.into_iter().map(|owner| (owner.0, node.span)));
                } else {
                    self.report(
                        2101,
                        node.span,
                        "defer requires a direct unit function with borrowed local resources or explicit owned take arguments",
                        None,
                    );
                }
                self.set(id, Type::Unit);
            }
            HirKind::Block | HirKind::Using | HirKind::Unsafe => {
                if matches!(node.kind, HirKind::Using) {
                    let block = &self.module.nodes()[node.children[0].0];
                    if let Some(init) = block
                        .children
                        .first()
                        .and_then(|b| self.module.nodes()[b.0].children.last())
                    {
                        let ty = self.ty(self.result.type_table[init.0]);
                        if ty != Type::Error && !self.needs_drop(ty) {
                            self.report(2101, node.span, "using requires an owned resource", None);
                        }
                    }
                }
                for (i, child) in node.children.iter().enumerate() {
                    let exit = self.flow[child.0];
                    if exit != Flow::Fallthrough {
                        self.flow[id.0] = exit;
                        if let Some(&next) = node.children.get(i + 1) {
                            self.result.unreachable_starts.push(next);
                        }
                        break;
                    }
                }
                self.set(id, Type::Unit);
            }
            HirKind::Coalesce | HirKind::FillNone => {
                let target = node.children[0];
                let fallback = node.children[1];
                self.check_read_owned_move(fallback, false);
                if matches!(node.kind, HirKind::FillNone) {
                    self.check_update_loan(target, fallback, true);
                    self.set(id, Type::Unit);
                } else {
                    self.check_read_owned_move(target, false);
                    let ty = self.ty(self.result.coercions[fallback.0]
                        .unwrap_or(self.result.type_table[fallback.0]));
                    self.set(id, ty);
                }
            }
            HirKind::Conditional => {
                let condition = node.children[0];
                if !matches!(
                    self.ty(self.result.type_table[condition.0]),
                    Type::Bool | Type::Error
                ) {
                    self.report(
                        3001,
                        self.module.nodes()[condition.0].span,
                        "condition must be Bool",
                        None,
                    );
                }
                let yes = node.children[1];
                let no = node.children[2];
                let branch_type = |child: HirId| {
                    self.ty(
                        self.result.coercions[child.0].unwrap_or(self.result.type_table[child.0])
                    )
                };
                let (a, b) = (branch_type(yes), branch_type(no));
                let ty = if a == Type::Error || b == Type::Error {
                    Type::Error
                } else if a == b {
                    a
                } else if let Some(common) = a.common_numeric(b) {
                    let expected = self.result.types.intern(common);
                    self.mismatch(yes, expected, None);
                    self.mismatch(no, expected, None);
                    common
                } else {
                    self.report(
                        2101,
                        self.module.nodes()[no.0].span,
                        "conditional branches must have compatible types",
                        Some(self.module.nodes()[yes.0].span),
                    );
                    Type::Error
                };
                if ty.span_element().is_some() || matches!(ty, Type::Function | Type::Unit) {
                    self.report(
                        2101,
                        node.span,
                        "conditional expression requires a storable value with no borrowed span",
                        None,
                    );
                    self.set(id, Type::Error);
                } else {
                    self.check_read_owned_move(yes, false);
                    self.check_read_owned_move(no, false);
                    self.set(id, ty);
                }
            }
            HirKind::ExpressionStatement => self.set(id, Type::Unit),
            HirKind::Step { .. } => {
                let target = node.children[0];
                let ty = self.ty(self.result.type_table[target.0]);
                if ty == Type::Error
                    || ty.integer().is_none()
                    || !self.assignment_target(target)
                    || self.result.initializer_fields.contains_key(&target.0)
                {
                    if ty != Type::Error {
                        self.report(
                            2101,
                            node.span,
                            "increment and decrement require a mutable integer place",
                            None,
                        );
                    }
                    self.set(id, Type::Error);
                } else {
                    self.check_update_loan(target, target, true);
                    self.set(id, ty);
                }
            }
            HirKind::Prefix(op) => {
                let operand = node.children[0];
                let ty = self
                    .ty(self.result.coercions[operand.0]
                        .unwrap_or(self.result.type_table[operand.0]));
                let valid = if *op == Symbol::BitNot {
                    ty.integer().is_some()
                } else if *op == Symbol::Bang {
                    ty == Type::Bool
                } else {
                    ty.float().is_some()
                        || ty
                            .integer()
                            .is_some_and(|kind| *op == Symbol::Plus || kind.signed())
                };
                if !valid && ty != Type::Error {
                    self.report(2101, node.span, "invalid unary operand type", None);
                }
                self.set(id, if valid { ty } else { Type::Error });
            }
            HirKind::Binary(op) => {
                let left = self.ty(self.result.type_table[node.children[0].0]);
                let right = self.ty(self.result.type_table[node.children[1].0]);
                if left == Type::Error || right == Type::Error {
                    self.set(id, Type::Error);
                    return;
                }
                let comparison = matches!(
                    op,
                    Symbol::EqualEqual
                        | Symbol::BangEqual
                        | Symbol::Less
                        | Symbol::LessEqual
                        | Symbol::Greater
                        | Symbol::GreaterEqual
                );
                let logical = matches!(op, Symbol::AndAnd | Symbol::OrOr);
                let char_valid = left == Type::Char && right == Type::Char && comparison;
                let bool_valid = left == Type::Bool
                    && right == Type::Bool
                    && (logical || matches!(op, Symbol::EqualEqual | Symbol::BangEqual));
                let common = if logical {
                    None
                } else {
                    left.common_numeric(right).filter(|ty| {
                        ty.float().is_none()
                            || !matches!(
                                op,
                                Symbol::ShiftLeft
                                    | Symbol::ShiftRight
                                    | Symbol::BitAnd
                                    | Symbol::BitXor
                                    | Symbol::BitOr
                                    | Symbol::Percent
                            )
                    })
                };
                if let Some(common) = common {
                    let expected = self.result.types.intern(common);
                    self.mismatch(node.children[0], expected, None);
                    self.mismatch(node.children[1], expected, None);
                    self.set(id, if comparison { Type::Bool } else { common });
                } else if *op == Symbol::Plus
                    && left == Type::String
                    && self
                        .module
                        .owner(id)
                        .is_some_and(|i| self.module.units()[i].edition_02)
                    && matches!(right, Type::Char | Type::String)
                {
                    self.set(id, Type::String);
                } else if bool_valid || char_valid {
                    self.set(id, Type::Bool);
                } else {
                    self.report(
                        2101,
                        node.span,
                        "operator operand types have no supported common type",
                        None,
                    );
                    self.set(id, Type::Error);
                }
            }
            HirKind::Call => {
                let callee = node.children[0];
                if let Some(signature) = self.function_pointer_head(callee) {
                    self.finish_function_pointer_call(id, signature);
                } else if let Some(def) = self.callee_definition(callee) {
                    let signature = self.result.signatures[def.0]
                        .clone()
                        .expect("function signature collected");
                    self.result.calls[id.0] = Some(def);
                    let mut wrong = !self.constructor_visible(def, node.span);
                    let output = matches!(
                        self.resolved.definitions[def.0].kind,
                        DefinitionKind::BuiltinOutput
                    );
                    let output = output
                        && !matches!(
                            self.resolved.definitions[def.0].name.as_str(),
                            "assert" | "panic"
                        );
                    let blank = output
                        && node.children.len() == 1
                        && matches!(
                            self.resolved.definitions[def.0].name.as_str(),
                            "println" | "eprintln"
                        );
                    if !blank && node.children.len() - 1 != signature.parameters.len() {
                        self.report(
                            2201,
                            node.span,
                            "function argument count does not match",
                            self.resolved.definitions[def.0].span,
                        );
                        wrong = true;
                    }
                    for (index, (&argument, &expected)) in node.children[1..]
                        .iter()
                        .zip(&signature.parameters)
                        .enumerate()
                    {
                        let ty = self.ty(self.result.type_table[argument.0]);
                        let mismatch = !(output
                            && (ty.numeric()
                                || ty.display_time()
                                || matches!(ty, Type::Bool | Type::Char)))
                            && self.mismatch(argument, expected, signature.parameter_spans[index]);
                        wrong |=
                            mismatch || self.ty(self.result.type_table[argument.0]) == Type::Error;
                        if !mismatch {
                            wrong |= self.check_argument_mode(def, index, argument);
                            if matches!(
                                self.resolved.definitions[def.0].kind,
                                DefinitionKind::Struct(_)
                            ) {
                                wrong |= self.check_read_owned_move(argument, false);
                            }
                        }
                    }
                    if !wrong {
                        wrong =
                            self.check_call_loans(def, node.children[1..].iter().copied().zip(0..));
                    }
                    if wrong {
                        self.set(id, Type::Error);
                    } else {
                        self.result.type_table[id.0] = signature.return_type;
                    }
                } else {
                    if self.ty(self.result.type_table[callee.0]) != Type::Error {
                        self.report(
                            if matches!(self.resolved.references[callee.0], Some(Resolution::Definition(def)) if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::TypeAlias(_))) { 1102 } else { 2101 },
                            if matches!(self.module.nodes()[callee.0].kind,HirKind::Name(name) if self.type_definition(callee,name).is_some())
                                && (!self.has_named(id) || matches!(self.resolved.references[callee.0], Some(Resolution::Definition(def)) if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::TypeAlias(_))))
                                { node.span } else { self.module.nodes()[callee.0].span },
                            "expression is not callable",
                            None,
                        );
                    }
                    self.set(id, Type::Error);
                }
            }
            HirKind::FormattedInterpolation(_) => {
                let value = node.children[0];
                let actual = self.ty(self.result.type_table[value.0]);
                if !self
                    .module
                    .owner(id)
                    .is_some_and(|i| self.module.units()[i].edition_02)
                {
                    self.report(
                        2101,
                        node.span,
                        "integer formatting requires Nova 0.2",
                        None,
                    );
                    self.set(id, Type::Error);
                } else if actual.integer().is_some() {
                    self.set(id, Type::String);
                } else {
                    if actual != Type::Error {
                        self.report(
                            2101,
                            self.module.nodes()[value.0].span,
                            "zero padding requires an integer",
                            None,
                        );
                    }
                    self.set(id, Type::Error);
                }
            }
            HirKind::Interpolation => {
                let value = node.children[0];
                let actual = self.ty(self.result.type_table[value.0]);
                if !actual.numeric()
                    && !actual.display_time()
                    && !matches!(actual, Type::Bool | Type::Char | Type::String | Type::Error)
                {
                    self.report(
                        2101,
                        self.module.nodes()[value.0].span,
                        "interpolation requires numeric, Bool, Char, String, Duration or Timestamp",
                        None,
                    );
                    self.set(id, Type::Error);
                } else {
                    self.set(
                        id,
                        if actual == Type::Error {
                            Type::Error
                        } else {
                            Type::String
                        },
                    );
                }
            }
            HirKind::InterpolatedString => {
                let error = node
                    .children
                    .iter()
                    .any(|c| self.ty(self.result.type_table[c.0]) == Type::Error);
                self.set(id, if error { Type::Error } else { Type::String });
            }
            HirKind::Cast { .. } => {
                let source = self.ty(self.result.type_table[node.children[0].0]);
                let dest = self.ty(self.result.type_table[node.children[1].0]);
                if source == Type::Error || dest == Type::Error {
                    self.set(id, Type::Error);
                } else if source.numeric() && dest.numeric() {
                    self.set(id, dest);
                } else {
                    self.report(
                        2101,
                        node.span,
                        "as requires numeric source and target types",
                        Some(self.module.nodes()[node.children[1].0].span),
                    );
                    self.set(id, Type::Error);
                }
            }
            HirKind::TypeName(_)
            | HirKind::UnitType
            | HirKind::FixedArrayType { .. }
            | HirKind::TupleType
            | HirKind::GenericType { .. }
            | HirKind::BuiltinType(_)
            | HirKind::NullableType => {
                self.type_syntax(id);
            }
            _ => self.set(id, Type::Unit),
        }
    }
}

/// No fixed-width accumulation until each digit is checked against the allowed
/// signed magnitude, so arbitrarily long source literals cannot overflow Rust.
fn integer(spelling: &str, negative: bool, kind: IntKind) -> Option<IntegerValue> {
    if negative && !kind.signed() {
        return None;
    }
    let (radix, digits) = if let Some(s) = spelling.strip_prefix("0x") {
        (16, s)
    } else if let Some(s) = spelling.strip_prefix("0b") {
        (2, s)
    } else if let Some(s) = spelling.strip_prefix("0o") {
        (8, s)
    } else {
        (10, spelling)
    };
    let limit = if negative { -kind.min() } else { kind.max() } as u64;
    let mut value = 0u64;
    let mut previous_digit = false;
    let mut seen = false;
    for character in digits.chars() {
        if character == '_' {
            if !previous_digit {
                return None;
            }
            previous_digit = false;
            continue;
        }
        let digit = character.to_digit(radix)? as u64;
        value = value.checked_mul(radix as u64)?.checked_add(digit)?;
        if value > limit {
            return None;
        }
        previous_digit = true;
        seen = true;
    }
    if !seen || !previous_digit {
        return None;
    }
    let signed = if negative {
        -(value as i128)
    } else {
        value as i128
    };
    IntegerValue::new(kind, signed)
}
