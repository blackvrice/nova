//! Syntax lowering and source origins, independent of resolution and type checking.
pub use nova_ast::Visibility;
use nova_ast::{Arena, AstNode, AstNodeId, NodeKind};
use nova_source::{FileId, SourceDatabase, SourceError, Span};
use nova_syntax::Symbol;
use std::collections::HashMap;
use std::fmt::{self, Write};
mod closures;
mod generics;
mod interface_syntax;
pub use closures::{
    CallbackRoute, CallbackSite, LambdaCapture, LambdaChoices, LambdaSite, LiftedLambda,
};
pub use generics::{BuiltinType, SpecializationType};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HirId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SymbolId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiverRole {
    Method,
    Destructor,
    Initializer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceOrigin {
    Source(AstNodeId),
    ImplicitReturn(AstNodeId),
    FileSource(FileId, AstNodeId),
    FileImplicitReturn(FileId, AstNodeId),
}

impl SourceOrigin {
    fn in_file(self, file: FileId) -> Result<Self, LoweringError> {
        match self {
            Self::Source(id) => Ok(Self::FileSource(file, id)),
            Self::ImplicitReturn(id) => Ok(Self::FileImplicitReturn(file, id)),
            _ => Err(LoweringError::MalformedAst),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HirKind {
    Module,
    Visible {
        visibility: Visibility,
        keyword: Span,
        c_symbol: Option<String>,
    },
    Import {
        alias: Option<SymbolId>,
        alias_span: Option<Span>,
        keyword: Span,
    },
    ImportSegment(SymbolId),
    Error,
    /// Children: parameters, canonical return type, body.
    Function {
        pure: Option<Span>,
        no_panic: Option<Span>,
        name: SymbolId,
        name_span: Span,
        parameters: usize,
    },
    Foreign {
        name: SymbolId,
        name_span: Span,
        library: String,
    },
    ForeignFunction {
        name: SymbolId,
        name_span: Span,
        symbol: String,
        parameters: usize,
    },
    Unsafe,
    Interface {
        name: SymbolId,
        name_span: Span,
        type_parameters: usize,
    },
    TypeParameter {
        name: SymbolId,
        name_span: Span,
    },
    InterfaceMethod {
        pure: Option<Span>,
        name: SymbolId,
        name_span: Span,
        parameters: usize,
    },
    Implements {
        keyword: Span,
    },
    InterfaceName(SymbolId),
    Where {
        keyword: Span,
    },
    Constraint {
        parameter: SymbolId,
        parameter_span: Span,
    },
    Receiver {
        name: SymbolId,
        name_span: Span,
        visibility: Visibility,
        take: Option<Span>,
        change: Option<Span>,
        role: ReceiverRole,
    },
    Parameter {
        name: SymbolId,
        name_span: Span,
        take: Option<Span>,
        change: Option<Span>,
    },
    DefaultValue {
        equals: Span,
    },
    Struct {
        name: SymbolId,
        name_span: Span,
        class: bool,
    },
    TypeAlias {
        keyword: Span,
        name: SymbolId,
        name_span: Span,
        equals: Span,
        type_parameters: usize,
    },
    Field {
        name: SymbolId,
        name_span: Span,
        mutable: bool,
        visibility: Visibility,
    },
    SafeField {
        name: SymbolId,
        name_span: Span,
    },
    Projection {
        name: SymbolId,
        name_span: Span,
    },
    TupleProjection {
        index: SymbolId,
        index_span: Span,
    },
    Enum {
        name: SymbolId,
        name_span: Span,
    },
    Variant {
        name: SymbolId,
        name_span: Span,
    },
    VariantPath {
        owner: SymbolId,
        owner_span: Span,
        name: SymbolId,
        name_span: Span,
    },
    Match {
        keyword: Span,
    },
    /// Pattern, optional MatchGuard, then body.
    Arm,
    /// P25 if keyword and exactly one Bool condition child.
    MatchGuard {
        keyword: Span,
    },
    PatternVariant {
        owner: SymbolId,
        owner_span: Span,
        name: SymbolId,
        name_span: Span,
        arguments: bool,
    },
    PatternStruct {
        name: SymbolId,
        name_span: Span,
    },
    PatternField {
        name: SymbolId,
        name_span: Span,
        colon: Span,
    },
    PatternRest,
    PatternBoolean(bool),
    PatternCharacter(char),
    PatternInteger {
        spelling: String,
        digits: Span,
        minus: Option<Span>,
    },
    PatternFloat {
        spelling: String,
        digits: Span,
        minus: Option<Span>,
    },
    PatternIntegerRange {
        through: Span,
    },
    PatternTuple,
    PatternGroup,
    PatternUnit,
    Wildcard,
    Binder {
        name: SymbolId,
        name_span: Span,
    },
    Tuple,
    Array,
    Index,
    TupleType,
    FunctionType,
    FunctionParameterType {
        take: Option<Span>,
        change: Option<Span>,
    },
    FixedArrayType {
        length: usize,
        length_span: Span,
    },
    GenericType {
        name: SymbolId,
        name_span: Span,
    },
    NullableType,
    None,
    PatternNone,
    TypeName(SymbolId),
    BoundType(HirId),
    BuiltinType(BuiltinType),
    UnitType,
    LambdaReturn(HirId),
    /// Validate borrowed bindings at closure construction, even for unused closures.
    ClosureEnvironment,
    WorkerEnvironment,
    Block,
    Binding {
        name: SymbolId,
        name_span: Span,
        has_type: bool,
        mutable: bool,
        constant: bool,
    },
    /// P26-P28 pattern, optional type, then initializer; local Copy let/var/const.
    DestructuringBinding {
        constant: bool,
        mutable: bool,
        keyword: Span,
        colon: Option<Span>,
        equals: Span,
    },
    Assignment,
    CompoundAssignment(Symbol),
    Return,
    If,
    While,
    ForIter {
        keyword: Span,
        in_keyword: Span,
    },
    For {
        keyword: Span,
        in_keyword: Span,
        operator: Span,
        inclusive: bool,
        range: Span,
    },
    Loop {
        keyword: Span,
    },
    Break,
    Continue,
    Using,
    Defer,
    ExpressionStatement,
    Lambda {
        keyword: Span,
        explicit: bool,
        captures: usize,
        arrow: Span,
    },
    Capture {
        name: SymbolId,
        name_span: Span,
        take: Option<Span>,
        change: Option<Span>,
    },
    LambdaParameter {
        name: SymbolId,
        name_span: Span,
        take: Option<Span>,
        change: Option<Span>,
    },
    Name(SymbolId),
    Integer(String),
    Float(String),
    Character(char),
    String(String),
    Boolean(bool),
    Unit,
    Group,
    Step {
        increment: bool,
        postfix: bool,
    },
    Prefix(Symbol),
    Try {
        keyword: Span,
    },
    Take {
        keyword: Span,
    },
    Change {
        keyword: Span,
    },
    Exists {
        keyword: Span,
    },
    Coalesce,
    FillNone,
    Conditional,
    Binary(Symbol),
    Call,
    NamedArgument {
        name: SymbolId,
        name_span: Span,
        colon: Span,
    },
    Cast {
        keyword: Span,
    },
    InterpolatedString,
    Interpolation,
    FormattedInterpolation(u8),
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum PassingMode {
    Read,
    Change,
    Take,
}

impl HirKind {
    pub fn passing_mode(&self) -> PassingMode {
        match self {
            Self::FunctionParameterType {
                change: Some(_), ..
            }
            | Self::Capture {
                change: Some(_), ..
            }
            | Self::LambdaParameter {
                change: Some(_), ..
            }
            | Self::Parameter {
                change: Some(_), ..
            }
            | Self::Receiver {
                change: Some(_), ..
            }
            | Self::Receiver {
                role: ReceiverRole::Destructor,
                ..
            } => PassingMode::Change,
            Self::FunctionParameterType { take: Some(_), .. }
            | Self::Capture { take: Some(_), .. }
            | Self::LambdaParameter { take: Some(_), .. }
            | Self::Parameter { take: Some(_), .. }
            | Self::Receiver { take: Some(_), .. } => PassingMode::Take,
            _ => PassingMode::Read,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HirNode {
    pub kind: HirKind,
    pub span: Span,
    pub origin: SourceOrigin,
    pub children: Vec<HirId>,
}

/// P22 original method punctuation and nominal owner, retained across bundle rebasing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MethodSource {
    pub owner: HirId,
    pub keyword: Span,
    pub name: Span,
    pub visibility_keyword: Option<Span>,
    pub left_paren: Span,
    pub right_paren: Span,
    pub receiver_comma: Option<Span>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Module {
    method_sources: HashMap<usize, MethodSource>,
    captured_locals: HashMap<HirId, HirId>,
    capture_loans: HashMap<HirId, Vec<(HirId, bool)>>,
    closure_reads: std::collections::BTreeSet<HirId>,
    visitor_fields: HashMap<HirId, Vec<HirId>>,
    worker_entries: HashMap<HirId, HirId>,
    generics: generics::Generics,
    interface_nodes: std::collections::BTreeSet<HirId>,
    nodes: Vec<HirNode>,
    symbols: Vec<String>,
    root: HirId,
    units: Vec<ModuleUnit>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleUnit {
    debug_source: bool,
    testing_source: bool,
    call_locations: std::collections::BTreeMap<usize, String>,
    pub edition_02: bool,
    pub path: String,
    pub package: Option<String>,
    import_targets: std::collections::BTreeMap<String, String>,
    pub root: HirId,
    pub file: FileId,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImportEdge {
    pub from: usize,
    pub to: usize,
    pub source: HirId,
}
impl Module {
    /// The driver applies package defaults before combining modules.
    pub fn record_debug_locations(
        &mut self,
        sources: &SourceDatabase,
        debug: Option<FileId>,
        testing: Option<FileId>,
    ) -> Result<(), LoweringError> {
        let mut units: std::collections::BTreeMap<_, _> = self
            .units
            .iter_mut()
            .map(|u| {
                u.debug_source = Some(u.file) == debug;
                u.testing_source = Some(u.file) == testing;
                (u.file, u)
            })
            .collect();
        for node in &self.nodes {
            if node.kind != HirKind::Call {
                continue;
            }
            let span = node.span;
            let file = sources.file(span.file())?;
            let location = file.location(span.start())?;
            let name = file
                .path()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            if let Some(unit) = units.get_mut(&span.file()) {
                unit.call_locations.insert(
                    span.start(),
                    format!("{name}:{}:{}", location.line, location.column),
                );
            }
        }
        Ok(())
    }
    pub fn is_debug_source(&self, definition: Span) -> bool {
        self.units
            .iter()
            .any(|u| u.file == definition.file() && u.debug_source)
    }
    pub fn is_assertion(&self, definition: Span, name: &str) -> bool {
        self.units.iter().any(|u| {
            u.file == definition.file()
                && (u.testing_source || (u.debug_source && name == "debugAssert"))
        })
    }
    pub fn debug_location(&self, definition: Span, call: Span) -> Option<&str> {
        if !self.is_debug_source(definition) {
            return None;
        }
        self.call_location(call)
    }
    pub fn call_location(&self, call: Span) -> Option<&str> {
        self.units
            .iter()
            .find(|u| u.file == call.file())?
            .call_locations
            .get(&call.start())
            .map(String::as_str)
    }
    pub fn enable_edition_02(&mut self) {
        for unit in &mut self.units {
            unit.edition_02 = true;
        }
    }
    pub fn units(&self) -> &[ModuleUnit] {
        &self.units
    }
    pub fn items(&self) -> impl Iterator<Item = HirId> + '_ {
        self.units
            .iter()
            .flat_map(|unit| self.nodes[unit.root.0].children.iter().copied())
            .map(|id| {
                if matches!(self.nodes[id.0].kind, HirKind::Visible { .. }) {
                    self.nodes[id.0].children[0]
                } else {
                    id
                }
            })
    }
    /// Top-level items and nested methods in declaration order.
    pub fn semantic_items(&self) -> Vec<HirId> {
        let mut out = vec![];
        for item in self.items() {
            out.push(item);
            if matches!(self.nodes[item.0].kind, HirKind::Struct { .. }) {
                out.extend(
                    self.nodes[item.0]
                        .children
                        .iter()
                        .copied()
                        .filter(|id| matches!(self.nodes[id.0].kind, HirKind::Function { .. })),
                );
            }
        }
        out
    }
    pub fn method_source(&self, id: HirId) -> Option<&MethodSource> {
        self.method_sources.get(&id.0)
    }
    pub fn method_owner(&self, id: HirId) -> Option<HirId> {
        self.method_source(id).map(|m| m.owner)
    }
    pub fn is_destructor(&self, id: HirId) -> bool {
        let node = &self.nodes[id.0];
        matches!(node.kind, HirKind::Function { parameters: 1, .. })
            && matches!(
                self.nodes[node.children[0].0].kind,
                HirKind::Receiver {
                    role: ReceiverRole::Destructor,
                    ..
                }
            )
    }
    pub fn is_initializer(&self, id: HirId) -> bool {
        let node = &self.nodes[id.0];
        matches!(node.kind, HirKind::Function { parameters, .. } if parameters > 0)
            && matches!(
                self.nodes[node.children[0].0].kind,
                HirKind::Receiver {
                    role: ReceiverRole::Initializer,
                    ..
                }
            )
    }
    pub fn function_parameters(&self, id: HirId) -> &[HirId] {
        let node = &self.nodes[id.0];
        let HirKind::Function { parameters, .. } = node.kind else {
            return &[];
        };
        &node.children[usize::from(self.is_initializer(id))..parameters]
    }
    pub fn owner(&self, id: HirId) -> Option<usize> {
        let node = self.node(id)?;
        self.units
            .iter()
            .position(|unit| unit.file == node.span.file())
    }
    pub fn visible_from(&self, id: HirId, file: FileId) -> bool {
        let Some(declaration) = self.owner(id) else {
            return false;
        };
        let unit = &self.units[declaration];
        if unit.file == file {
            return true;
        }
        match self.visibility(id) {
            Visibility::Public => true,
            Visibility::Private => false,
            Visibility::Internal => self
                .units
                .iter()
                .any(|u| u.file == file && u.package == unit.package),
        }
    }

    pub fn visibility(&self, id: HirId) -> Visibility {
        let Some(node) = self.node(id) else {
            return Visibility::Private;
        };
        if let HirKind::Field { visibility, .. } = node.kind {
            return visibility;
        }
        if self.method_owner(id).is_some() || self.is_initializer(id) {
            if let Some(receiver) = self.nodes[id.0].children.first() {
                if let HirKind::Receiver { visibility, .. } = self.nodes[receiver.0].kind {
                    return visibility;
                }
            }
        }
        let Some(unit) = self.owner(id) else {
            return Visibility::Private;
        };
        self.nodes[self.units[unit].root.0]
            .children
            .iter()
            .find_map(|&wrapper| match self.nodes[wrapper.0].kind {
                HirKind::Visible { visibility, .. } if self.nodes[wrapper.0].children[0] == id => {
                    Some(visibility)
                }
                _ => None,
            })
            .unwrap_or(Visibility::Internal)
    }
    pub fn import_path(&self, id: HirId) -> Option<Vec<&str>> {
        let node = self.node(id)?;
        if !matches!(node.kind, HirKind::Import { .. }) {
            return None;
        }
        node.children
            .iter()
            .map(|&child| match self.node(child)?.kind {
                HirKind::ImportSegment(symbol) => self.symbol(symbol),
                _ => None,
            })
            .collect()
    }
    /// Bind source spellings to canonical graph identities without changing tokens or spans.
    pub fn with_package(
        mut self,
        package: String,
        targets: std::collections::BTreeMap<String, String>,
    ) -> Result<Self, LoweringError> {
        let [unit] = self.units.as_mut_slice() else {
            return Err(LoweringError::MalformedAst);
        };
        unit.package = Some(package);
        unit.import_targets = targets;
        Ok(self)
    }

    pub fn import_target(&self, owner: usize, spelling: &str) -> Option<usize> {
        let importing = self.units.get(owner)?;
        let target = if importing.package.is_some() {
            importing.import_targets.get(spelling)?.as_str()
        } else {
            spelling
        };
        self.units.iter().position(|unit| unit.path == target)
    }

    pub fn edges(&self) -> Vec<ImportEdge> {
        self.items()
            .filter_map(|id| {
                let path = self.import_path(id)?;
                let to_path = path[..path.len().checked_sub(1)?.max(1)].join("::");
                Some(ImportEdge {
                    from: self.owner(id)?,
                    to: self.import_target(self.owner(id)?, &to_path)?,
                    source: id,
                })
            })
            .collect()
    }
    /// Combine file-local HIR arenas without fabricating cross-file source parents.
    /// Input order is entry first, then root-relative byte-sorted module paths.
    pub fn bundle(inputs: Vec<(String, Module)>) -> Result<Self, LoweringError> {
        if inputs.is_empty() || inputs.len() > 1024 {
            return Err(LoweringError::MalformedAst);
        }
        let out = Self {
            method_sources: HashMap::new(),
            captured_locals: HashMap::new(),
            capture_loans: HashMap::new(),
            closure_reads: Default::default(),
            visitor_fields: Default::default(),
            worker_entries: Default::default(),
            generics: Default::default(),
            interface_nodes: Default::default(),
            nodes: vec![],
            symbols: vec![],
            root: HirId(0),
            units: vec![],
        };
        out.extend_bundle(inputs)
    }

    /// Check a virtual consumer against the public surface of this source bundle.
    /// Keep the original entry and package import maps intact. The synthetic
    /// package cannot be named by source code or collide with a manifest name.
    pub fn with_external_client(&self, client: Module) -> Result<Self, LoweringError> {
        if self.units.is_empty() || self.units.len() >= 1024 || !self.generics.instances.is_empty()
        {
            return Err(LoweringError::MalformedAst);
        }
        let mut out = self.clone();
        if let [unit] = out.units.as_slice() {
            for node in &mut out.nodes {
                node.origin = node.origin.in_file(unit.file)?;
            }
        }
        let targets = self
            .units
            .iter()
            .filter(|u| u.package == self.units[0].package)
            .map(|u| (u.path.clone(), u.path.clone()))
            .collect();
        let client = client.with_package("<client>".into(), targets)?;
        out.extend_bundle(vec![("@<client>".into(), client)])
    }

    fn extend_bundle(self, inputs: Vec<(String, Module)>) -> Result<Self, LoweringError> {
        let appended = self.units.len();
        let multi = appended + inputs.len() > 1;
        let mut symbols: HashMap<_, _> = self
            .symbols
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, name)| (name, SymbolId(i)))
            .collect();
        let mut out = self;
        for (path, module) in inputs {
            if module.units.len() != 1
                || !module.generics.instances.is_empty()
                || (!out.units.is_empty()
                    && !path.split("::").enumerate().all(|(index, part)| {
                        identifier(part)
                            || (index == 0
                                && part.starts_with('@')
                                && module.units[0].package.as_deref() == part.strip_prefix('@'))
                    }))
                || (out.units.len() > appended.max(1)
                    && relative_path(&out.units.last().expect("unit").path) > relative_path(&path))
                || out
                    .units
                    .iter()
                    .any(|u| u.path.eq_ignore_ascii_case(&path) || u.file == module.units[0].file)
            {
                return Err(LoweringError::MalformedAst);
            }
            let offset = out.nodes.len();
            for (&id, original) in &module.method_sources {
                let mut source = original.clone();
                source.owner.0 += offset;
                out.method_sources.insert(id + offset, source);
            }
            let mapping = module
                .symbols
                .iter()
                .map(|s| intern_symbol(s, &mut out, &mut symbols))
                .collect::<Vec<_>>();
            out.generics
                .templates
                .extend(
                    module
                        .generics
                        .templates
                        .into_iter()
                        .map(|(id, parameters)| {
                            (
                                HirId(id.0 + offset),
                                parameters
                                    .into_iter()
                                    .map(|(symbol, span)| (mapping[symbol.0], span))
                                    .collect(),
                            )
                        }),
                );
            out.generics.template_nodes.extend(
                module
                    .generics
                    .template_nodes
                    .into_iter()
                    .map(|id| HirId(id.0 + offset)),
            );
            out.generics.constraints.extend(
                module
                    .generics
                    .constraints
                    .into_iter()
                    .map(|(id, clause)| (HirId(id.0 + offset), HirId(clause.0 + offset))),
            );
            out.interface_nodes.extend(
                module
                    .interface_nodes
                    .into_iter()
                    .map(|id| HirId(id.0 + offset)),
            );
            for mut node in module.nodes {
                for child in &mut node.children {
                    child.0 += offset;
                }
                match &mut node.kind {
                    HirKind::Function { name, .. }
                    | HirKind::Foreign { name, .. }
                    | HirKind::ForeignFunction { name, .. }
                    | HirKind::Interface { name, .. }
                    | HirKind::TypeParameter { name, .. }
                    | HirKind::InterfaceMethod { name, .. }
                    | HirKind::InterfaceName(name)
                    | HirKind::Constraint {
                        parameter: name, ..
                    }
                    | HirKind::Struct { name, .. }
                    | HirKind::PatternStruct { name, .. }
                    | HirKind::PatternField { name, .. }
                    | HirKind::TypeAlias { name, .. }
                    | HirKind::Enum { name, .. }
                    | HirKind::Variant { name, .. }
                    | HirKind::Binder { name, .. }
                    | HirKind::Field { name, .. }
                    | HirKind::SafeField { name, .. }
                    | HirKind::Projection { name, .. }
                    | HirKind::Receiver { name, .. }
                    | HirKind::Parameter { name, .. }
                    | HirKind::Capture { name, .. }
                    | HirKind::LambdaParameter { name, .. }
                    | HirKind::NamedArgument { name, .. }
                    | HirKind::Binding { name, .. }
                    | HirKind::Name(name)
                    | HirKind::TupleProjection { index: name, .. }
                    | HirKind::TypeName(name)
                    | HirKind::GenericType { name, .. }
                    | HirKind::ImportSegment(name) => *name = mapping[name.0],
                    HirKind::VariantPath { owner, name, .. }
                    | HirKind::PatternVariant { owner, name, .. } => {
                        *owner = mapping[owner.0];
                        *name = mapping[name.0];
                    }
                    HirKind::Import {
                        alias: Some(alias), ..
                    } => *alias = mapping[alias.0],
                    _ => {}
                }
                if multi {
                    node.origin = node.origin.in_file(node.span.file())?;
                }
                out.nodes.push(node);
            }
            let root = HirId(module.root.0 + offset);
            if out.units.is_empty() {
                out.root = root;
            }
            out.units.push(ModuleUnit {
                debug_source: module.units[0].debug_source,
                testing_source: module.units[0].testing_source,
                call_locations: module.units[0].call_locations.clone(),
                edition_02: module.units[0].edition_02,
                package: module.units[0].package.clone(),
                import_targets: module.units[0].import_targets.clone(),
                path,
                root,
                file: module.units[0].file,
            });
        }
        Ok(out)
    }

    pub fn root(&self) -> HirId {
        self.root
    }
    pub fn ungroup(&self, mut expression: HirId) -> HirId {
        while matches!(self.nodes()[expression.0].kind, HirKind::Group) {
            expression = self.nodes()[expression.0].children[0];
        }
        expression
    }

    pub fn nodes(&self) -> &[HirNode] {
        &self.nodes
    }
    pub fn node(&self, id: HirId) -> Option<&HirNode> {
        self.nodes.get(id.0)
    }
    pub fn symbol(&self, id: SymbolId) -> Option<&str> {
        self.symbols.get(id.0).map(String::as_str)
    }
    pub fn has_errors(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == HirKind::Error)
    }
    pub fn dump(&self) -> String {
        let mut output = String::new();
        if self.units.len() > 1 {
            for (index, unit) in self.units.iter().enumerate() {
                let _ = writeln!(
                    output,
                    "module {index} {:?} root {} file {}",
                    unit.path,
                    unit.root.0,
                    unit.file.as_u32()
                );
            }
            for edge in self.edges() {
                let _ = writeln!(
                    output,
                    "import {} -> {} @ {}",
                    edge.from, edge.to, edge.source.0
                );
            }
        }
        for (index, spelling) in self.symbols.iter().enumerate() {
            let _ = writeln!(output, "symbol {index} {spelling:?}");
        }
        for (index, node) in self.nodes.iter().enumerate() {
            let _ = writeln!(
                output,
                "{index} {:?} {}..{} {:?} {:?}",
                node.kind,
                node.span.start(),
                node.span.end(),
                node.children,
                node.origin
            );
        }
        output
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoweringError {
    Source(SourceError),
    MalformedAst,
}
impl fmt::Display for LoweringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => error.fmt(f),
            Self::MalformedAst => f.write_str("invalid AST shape or literal spelling"),
        }
    }
}
impl std::error::Error for LoweringError {}
impl From<SourceError> for LoweringError {
    fn from(error: SourceError) -> Self {
        Self::Source(error)
    }
}

/// Caller retains Lexer/Parser diagnostics and gates later successful compilation.
pub fn lower(
    sources: &SourceDatabase,
    arena: &Arena,
    root: AstNodeId,
) -> Result<Module, LoweringError> {
    let root_node = arena.get(root).ok_or(LoweringError::MalformedAst)?;
    if root_node.kind != NodeKind::Root {
        return Err(LoweringError::MalformedAst);
    }
    // Validate all nodes before indexing the postorder map. Source tree edges
    // always point backward; malformed API input is not a user semantic error.
    for (id, node) in arena.iter() {
        sources.slice(node.span)?;
        if let NodeKind::Function {
            no_panic: Some(span),
            pure,
            name,
            ..
        } = node.kind
        {
            if !inside(node.span, span)
                || sources.slice(span)? != "noPanic"
                || !token_boundary(sources.file(node.span.file())?.text(), span)
                || pure.map_or(node.span.start() != span.start(), |p| {
                    p.end() > span.start()
                })
                || span.end() > name.start()
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Function {
            pure: Some(pure), ..
        }
        | NodeKind::GenericFunction {
            pure: Some(pure), ..
        }
        | NodeKind::Method {
            pure: Some(pure), ..
        }
        | NodeKind::InterfaceMethod {
            pure: Some(pure), ..
        } = node.kind
        {
            let text = sources.file(node.span.file())?.text();
            if !inside(node.span, pure)
                || sources.slice(pure)? != "pure"
                || !token_boundary(text, pure)
            {
                return Err(LoweringError::MalformedAst);
            }
            if let NodeKind::Function { name, .. } | NodeKind::GenericFunction { name, .. } =
                node.kind
            {
                if node.span.start() != pure.start()
                    || !inside(node.span, name)
                    || pure.end() > name.start()
                {
                    return Err(LoweringError::MalformedAst);
                }
            }
        }
        if let NodeKind::Function { name, .. }
        | NodeKind::Method { name, .. }
        | NodeKind::Receiver { name, .. }
        | NodeKind::Parameter { name, .. }
        | NodeKind::Binding { name, .. } = node.kind
        {
            sources.slice(name)?;
            if name.file() != node.span.file()
                || name.start() < node.span.start()
                || name.end() > node.span.end()
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Struct { class, name, .. } = node.kind {
            if !inside(node.span, name)
                || !sources
                    .slice(Span::new(
                        node.span.file(),
                        node.span.start(),
                        name.start(),
                    )?)?
                    .strip_prefix(if class { "class" } else { "struct" })
                    .is_some_and(|rest| !rest.is_empty() && type_punctuation(rest, &[""]))
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Struct {
            name,
            type_parameters,
            angles: Some(angles),
            ..
        }
        | NodeKind::Enum {
            name,
            type_parameters,
            angles: Some(angles),
        } = node.kind
        {
            if !valid_shape(arena, node) {
                return Err(LoweringError::MalformedAst);
            }
            generics::validate_angle_list(
                sources,
                arena,
                node.span,
                name,
                angles,
                &node.children[..type_parameters],
            )?;
        }
        if matches!(node.kind, NodeKind::Struct { .. })
            && node
                .children
                .iter()
                .any(|c| matches!(arena.get(*c).unwrap().kind, NodeKind::Method { .. }))
            && node.children.windows(2).any(|pair| {
                arena.get(pair[0]).unwrap().span.end() > arena.get(pair[1]).unwrap().span.start()
            })
        {
            return Err(LoweringError::MalformedAst);
        }
        if let NodeKind::Receiver { name, .. } = node.kind {
            let text = sources.file(name.file())?.text();
            if name.end() != node.span.end()
                || sources.slice(name)? != "self"
                || !token_boundary(text, name)
                || arena
                    .iter()
                    .filter(|(_, p)| {
                        matches!(
                            p.kind,
                            NodeKind::Method { .. } | NodeKind::InterfaceMethod { .. }
                        ) && p.children.first() == Some(&id)
                    })
                    .count()
                    != 1
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Destructor { keyword } = node.kind {
            if !valid_shape(arena, node)
                || !inside(node.span, keyword)
                || keyword.start() != node.span.start()
                || sources.slice(keyword)? != "drop"
                || !token_boundary(sources.file(keyword.file())?.text(), keyword)
                || arena
                    .iter()
                    .filter(|(_, parent)| {
                        matches!(parent.kind, NodeKind::Struct { .. })
                            && parent.children.contains(&id)
                    })
                    .count()
                    != 1
            {
                return Err(LoweringError::MalformedAst);
            }
            let body = arena
                .get(node.children[0])
                .ok_or(LoweringError::MalformedAst)?;
            if body.span.start() < keyword.end()
                || body.span.end() != node.span.end()
                || !type_punctuation(
                    sources.slice(Span::new(keyword.file(), keyword.end(), body.span.start())?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Method {
            pure,
            keyword,
            name,
            visibility,
            visibility_keyword,
            left_paren,
            right_paren,
            receiver_comma,
            parameters,
            has_return_type,
        } = node.kind
        {
            if !valid_shape(arena, node)
                || arena
                    .iter()
                    .filter(|(_, p)| {
                        matches!(p.kind, NodeKind::Struct { .. }) && p.children.contains(&id)
                    })
                    .count()
                    != 1
            {
                return Err(LoweringError::MalformedAst);
            }
            let text = sources.file(node.span.file())?.text();
            let receiver = arena
                .get(node.children[0])
                .ok_or(LoweringError::MalformedAst)?
                .span;
            let body = arena
                .get(*node.children.last().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?
                .span;
            let gap = |a: Span, b: Span, punctuation: &[&str]| -> Result<bool, LoweringError> {
                Ok(a.file() == b.file()
                    && a.end() <= b.start()
                    && type_punctuation(
                        sources.slice(Span::new(a.file(), a.end(), b.start())?)?,
                        punctuation,
                    ))
            };
            for (span, spelling) in [(keyword, "func"), (left_paren, "("), (right_paren, ")")] {
                if !inside(node.span, span) || sources.slice(span)? != spelling {
                    return Err(LoweringError::MalformedAst);
                }
            }
            if !inside(node.span, name)
                || !identifier(sources.slice(name)?)
                || !token_boundary(text, name)
                || !token_boundary(text, keyword)
                || (pure.is_some() && !gap(pure.unwrap(), keyword, &[""])?)
                || !gap(keyword, name, &[""])?
                || !gap(name, left_paren, &[""])?
                || !gap(left_paren, receiver, &[""])?
                || body.end() != node.span.end()
                || node.children.windows(2).any(|pair| {
                    arena.get(pair[0]).unwrap().span.end()
                        > arena.get(pair[1]).unwrap().span.start()
                })
            {
                return Err(LoweringError::MalformedAst);
            }
            if let Some(v) = visibility_keyword {
                let spelling = match visibility {
                    Visibility::Public => "public",
                    Visibility::Private => "private",
                    Visibility::Internal => "internal",
                };
                if !inside(node.span, v)
                    || sources.slice(v)? != spelling
                    || !token_boundary(text, v)
                    || v.start() != node.span.start()
                    || !gap(v, pure.unwrap_or(keyword), &[""])?
                {
                    return Err(LoweringError::MalformedAst);
                }
            } else if visibility != Visibility::Internal
                || pure.unwrap_or(keyword).start() != node.span.start()
            {
                return Err(LoweringError::MalformedAst);
            }
            let after_receiver = if parameters > 1 {
                arena.get(node.children[1]).unwrap().span
            } else {
                right_paren
            };
            if let Some(comma) = receiver_comma {
                if !inside(node.span, comma)
                    || sources.slice(comma)? != ","
                    || !gap(receiver, comma, &[""])?
                    || !gap(comma, after_receiver, &[""])?
                {
                    return Err(LoweringError::MalformedAst);
                }
            } else if parameters != 1 || !gap(receiver, right_paren, &[""])? {
                return Err(LoweringError::MalformedAst);
            }
            for pair in node.children[1..parameters].windows(2) {
                if !gap(
                    arena.get(pair[0]).unwrap().span,
                    arena.get(pair[1]).unwrap().span,
                    &[","],
                )? {
                    return Err(LoweringError::MalformedAst);
                }
            }
            if parameters > 1
                && !gap(
                    arena.get(node.children[parameters - 1]).unwrap().span,
                    right_paren,
                    &["", ","],
                )?
            {
                return Err(LoweringError::MalformedAst);
            }
            if has_return_type {
                let ty = arena.get(node.children[parameters]).unwrap().span;
                if !gap(right_paren, ty, &["->"])? || !gap(ty, body, &[""])? {
                    return Err(LoweringError::MalformedAst);
                }
            } else if !gap(right_paren, body, &[""])? {
                return Err(LoweringError::MalformedAst);
            }
        }
        if matches!(node.kind, NodeKind::Initializer { .. }) {
            validate_initializer(sources, arena, id, node)?;
        }
        if matches!(node.kind, NodeKind::GenericFunction { .. }) {
            generics::validate_header(sources, arena, node)?;
        }
        if matches!(
            node.kind,
            NodeKind::Interface {
                angles: Some(_),
                ..
            } | NodeKind::InterfaceName { .. }
                | NodeKind::InterfaceMethod { .. }
                | NodeKind::Implements { .. }
                | NodeKind::Where { .. }
                | NodeKind::Constraint { .. }
        ) {
            interface_syntax::validate(sources, arena, id, node)?;
        }
        if let NodeKind::ForIter {
            keyword,
            in_keyword,
        } = node.kind
        {
            let [binder, source, body] = node.children.as_slice() else {
                return Err(LoweringError::MalformedAst);
            };
            let binder = arena.get(*binder).ok_or(LoweringError::MalformedAst)?;
            let source = arena.get(*source).ok_or(LoweringError::MalformedAst)?;
            let body = arena.get(*body).ok_or(LoweringError::MalformedAst)?;
            let NodeKind::Binder { name } = binder.kind else {
                return Err(LoweringError::MalformedAst);
            };
            if !inside(node.span, keyword)
                || !inside(node.span, in_keyword)
                || sources.slice(keyword)? != "for"
                || sources.slice(in_keyword)? != "in"
                || keyword.start() != node.span.start()
                || body.span.end() != node.span.end()
            {
                return Err(LoweringError::MalformedAst);
            }
            for (before, after) in [
                (keyword, name),
                (name, in_keyword),
                (in_keyword, source.span),
                (source.span, body.span),
            ] {
                if before.end() > after.start()
                    || !type_punctuation(
                        sources.slice(Span::new(node.span.file(), before.end(), after.start())?)?,
                        &[""],
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
            }
        }
        if let NodeKind::For {
            keyword,
            in_keyword,
            operator,
            inclusive,
            range,
        } = node.kind
        {
            if node.children.len() != 4 {
                return Err(LoweringError::MalformedAst);
            }
            let children = node
                .children
                .iter()
                .map(|&c| arena.get(c).ok_or(LoweringError::MalformedAst))
                .collect::<Result<Vec<_>, _>>()?;
            let NodeKind::Binder { name } = children[0].kind else {
                return Err(LoweringError::MalformedAst);
            };
            let left = children[1].span;
            let right = children[2].span;
            let body = children[3].span;
            for (span, spelling) in [
                (keyword, "for"),
                (in_keyword, "in"),
                (operator, if inclusive { "through" } else { "until" }),
            ] {
                if !inside(node.span, span) || sources.slice(span)? != spelling {
                    return Err(LoweringError::MalformedAst);
                }
            }
            if keyword.start() != node.span.start()
                || body.end() != node.span.end()
                || range != Span::new(node.span.file(), left.start(), right.end())?
            {
                return Err(LoweringError::MalformedAst);
            }
            for (before, after) in [
                (keyword, name),
                (name, in_keyword),
                (in_keyword, left),
                (left, operator),
                (operator, right),
                (right, body),
            ] {
                if before.end() > after.start()
                    || !type_punctuation(
                        sources.slice(Span::new(node.span.file(), before.end(), after.start())?)?,
                        &[""],
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
            }
        }
        if let NodeKind::Loop { keyword } = node.kind {
            if node.children.len() != 1 {
                return Err(LoweringError::MalformedAst);
            }
            let body = arena
                .get(node.children[0])
                .ok_or(LoweringError::MalformedAst)?
                .span;
            if !inside(node.span, keyword)
                || sources.slice(keyword)? != "loop"
                || keyword.start() != node.span.start()
                || body.end() != node.span.end()
                || keyword.end() > body.start()
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), keyword.end(), body.start())?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::DefaultValue { equals } = node.kind {
            let value = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if !inside(node.span, equals)
                || sources.slice(equals)? != "="
                || equals.start() != node.span.start()
                || equals.end() > value.span.start()
                || value.span.end() != node.span.end()
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        equals.end(),
                        value.span.start(),
                    )?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if matches!(node.kind, NodeKind::Parameter { .. }) && node.children.len() == 2 {
            let ty = arena
                .get(node.children[0])
                .ok_or(LoweringError::MalformedAst)?;
            let default = arena
                .get(node.children[1])
                .ok_or(LoweringError::MalformedAst)?;
            if ty.span.end() > default.span.start()
                || default.span.end() != node.span.end()
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        ty.span.end(),
                        default.span.start(),
                    )?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::NamedArgument { name, colon } | NodeKind::PatternField { name, colon } =
            node.kind
        {
            let value = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            let shorthand = matches!(node.kind, NodeKind::PatternField { .. })
                && value.kind == (NodeKind::Binder { name })
                && value.span == name
                && colon.end() == node.span.end()
                && sources.slice(name)? != "_";
            if !inside(node.span, name)
                || !inside(node.span, colon)
                || !identifier(sources.slice(name)?)
                || sources.slice(colon)? != ":"
                || name.start() != node.span.start()
                || name.end() > colon.start()
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), name.end(), colon.start())?)?,
                    &[""],
                )
                || (!shorthand
                    && (colon.end() > value.span.start()
                        || value.span.end() != node.span.end()
                        || !type_punctuation(
                            sources.slice(Span::new(
                                node.span.file(),
                                colon.end(),
                                value.span.start(),
                            )?)?,
                            &[""],
                        )))
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if node.kind == NodeKind::Call
            && node.children.windows(2).any(|pair| {
                arena
                    .get(pair[0])
                    .zip(arena.get(pair[1]))
                    .is_some_and(|(a, b)| a.span.end() > b.span.start())
            })
        {
            return Err(LoweringError::MalformedAst);
        }
        if let NodeKind::TupleProjection { index } = node.kind {
            let digits = sources.slice(index)?;
            if !inside(node.span, index)
                || !(digits == "0"
                    || digits
                        .as_bytes()
                        .first()
                        .is_some_and(|b| matches!(b, b'1'..=b'9'))
                        && digits.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::TypeAlias {
            keyword,
            name,
            equals,
            angles,
        } = node.kind
        {
            if !valid_shape(arena, node) {
                return Err(LoweringError::MalformedAst);
            }
            let target = arena
                .get(*node.children.last().unwrap())
                .ok_or(LoweringError::MalformedAst)?;
            let header_end = if let Some(angles) = angles {
                generics::validate_angle_list(
                    sources,
                    arena,
                    node.span,
                    name,
                    angles,
                    &node.children[..node.children.len() - 1],
                )?;
                angles.1.end()
            } else {
                name.end()
            };
            let text = sources.file(node.span.file())?.text();
            let boundary = |span: Span| {
                !text
                    .get(..span.start())
                    .and_then(|s| s.chars().next_back())
                    .is_some_and(unicode_ident::is_xid_continue)
                    && !text
                        .get(span.end()..)
                        .and_then(|s| s.chars().next())
                        .is_some_and(unicode_ident::is_xid_continue)
            };
            if !inside(node.span, keyword)
                || !inside(node.span, name)
                || !inside(node.span, equals)
                || sources.slice(keyword)? != "type"
                || !identifier(sources.slice(name)?)
                || sources.slice(equals)? != "="
                || !boundary(keyword)
                || !boundary(name)
                || keyword.start() != node.span.start()
                || keyword.end() > name.start()
                || header_end > equals.start()
                || equals.end() > target.span.start()
                || target.span.end() != node.span.end()
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), keyword.end(), name.start())?)?,
                    &[""],
                )
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), header_end, equals.start())?)?,
                    &[""],
                )
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        equals.end(),
                        target.span.start(),
                    )?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Unsafe { keyword } = node.kind {
            if !inside(node.span, keyword)
                || keyword.start() != node.span.start()
                || sources.slice(keyword)? != "unsafe"
                || !token_boundary(sources.file(keyword.file())?.text(), keyword)
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Foreign { library, .. }
        | NodeKind::ForeignFunction {
            symbol: Some(library),
            ..
        } = node.kind
        {
            if !inside(node.span, library) {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Struct { name, .. }
        | NodeKind::Foreign { name, .. }
        | NodeKind::ForeignFunction { name, .. }
        | NodeKind::Interface { name, .. }
        | NodeKind::InterfaceName { name, .. }
        | NodeKind::InterfaceMethod { name, .. }
        | NodeKind::Field { name, .. }
        | NodeKind::Enum { name, .. }
        | NodeKind::Variant { name }
        | NodeKind::Binder { name }
        | NodeKind::PatternStruct { name }
        | NodeKind::SafeField { name }
        | NodeKind::GenericType { name } = node.kind
        {
            if !inside(node.span, name) || !identifier(sources.slice(name)?) {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Projection { name } = node.kind {
            if !inside(node.span, name) {
                return Err(LoweringError::MalformedAst);
            }
            let text = sources.slice(name)?;
            if text != "take" && !identifier(text) {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::VariantPath { owner, name }
        | NodeKind::PatternVariant { owner, name, .. } = node.kind
        {
            if !inside(node.span, owner)
                || !inside(node.span, name)
                || owner.end() > name.start()
                || !identifier(sources.slice(owner)?)
                || !(identifier(sources.slice(name)?)
                    || (matches!(node.kind, NodeKind::VariantPath { .. })
                        && sources.slice(name)? == "exists"))
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if matches!(
            node.kind,
            NodeKind::PatternTuple
                | NodeKind::PatternIntegerRange { .. }
                | NodeKind::PatternGroup
                | NodeKind::PatternStruct { .. }
                | NodeKind::PatternVariant { .. }
                | NodeKind::PatternUnit
                | NodeKind::Binder { .. }
                | NodeKind::Arm
                | NodeKind::MatchGuard { .. }
                | NodeKind::DestructuringBinding { .. }
                | NodeKind::Match { .. }
        ) && !valid_pattern_source(sources, arena, node)?
        {
            return Err(LoweringError::MalformedAst);
        }
        if let NodeKind::Match { keyword } = node.kind {
            if !inside(node.span, keyword) || sources.slice(keyword)? != "match" {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::FunctionParameterType { take, change } = node.kind {
            let parameter = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if take.is_some() && change.is_some() {
                return Err(LoweringError::MalformedAst);
            }
            if !matches!(parameter.kind, NodeKind::Error) {
                let expected = if take.is_some() { "take" } else { "change" };
                let prefix = take.or(change).map_or(node.span.start(), |mode| mode.end());
                if !inside(node.span, parameter.span)
                    || parameter.span.end() != node.span.end()
                    || !type_punctuation(
                        sources.slice(Span::new(
                            node.span.file(),
                            prefix,
                            parameter.span.start(),
                        )?)?,
                        &[""],
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
                if let Some(mode) = take.or(change) {
                    if mode.start() != node.span.start()
                        || !inside(node.span, mode)
                        || sources.slice(mode)? != expected
                        || !token_boundary(sources.file(mode.file())?.text(), mode)
                    {
                        return Err(LoweringError::MalformedAst);
                    }
                }
            }
        }
        if node.kind == NodeKind::FunctionType {
            let mut previous = node
                .span
                .start()
                .checked_add(4)
                .ok_or(LoweringError::MalformedAst)?;
            if !sources.slice(node.span)?.starts_with("func") {
                return Err(LoweringError::MalformedAst);
            }
            for (i, &child) in node.children.iter().enumerate() {
                let span = arena.get(child).ok_or(LoweringError::MalformedAst)?.span;
                let expected: &[&str] = match (i == 0, i + 1 == node.children.len()) {
                    (true, true) => &["()->"],
                    (true, false) => &["("],
                    (false, true) => &[")->", ",)->"],
                    (false, false) => &[","],
                };
                if !inside(node.span, span)
                    || span.start() < previous
                    || !type_punctuation(
                        sources.slice(Span::new(node.span.file(), previous, span.start())?)?,
                        expected,
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
                previous = span.end();
            }
            if previous != node.span.end() {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::PointerType { star, change } = node.kind {
            let child = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if !inside(node.span, star)
                || !inside(node.span, child.span)
                || node.span.start() != star.start()
                || node.span.end() != child.span.end()
                || sources.slice(star)? != "*"
            {
                return Err(LoweringError::MalformedAst);
            }
            let mut end = star.end();
            if let Some(keyword) = change {
                if !inside(node.span, keyword)
                    || end > keyword.start()
                    || sources.slice(keyword)? != "change"
                    || !type_punctuation(
                        sources.slice(Span::new(node.span.file(), end, keyword.start())?)?,
                        &[""],
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
                end = keyword.end();
            }
            if end > child.span.start()
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), end, child.span.start())?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::SharedType { keyword, weak } = node.kind {
            let child = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if !inside(node.span, keyword)
                || !inside(node.span, child.span)
                || node.span.start() != keyword.start()
                || node.span.end() != child.span.end()
                || keyword.end() > child.span.start()
                || sources.slice(keyword)? != if weak { "weak" } else { "shared" }
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        keyword.end(),
                        child.span.start(),
                    )?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if node.kind == NodeKind::NullableType {
            let child = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if !inside(node.span, child.span)
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        child.span.end(),
                        node.span.end(),
                    )?)?,
                    &["?"],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::FixedArrayType { name, length } = node.kind {
            let element = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?
                .span;
            if !inside(node.span, name)
                || !inside(node.span, element)
                || !inside(node.span, length)
                || name.start() != node.span.start()
                || name.end() > element.start()
                || element.end() > length.start()
                || sources.slice(name)? != "FixedArray"
                || length.start() == length.end()
                || !sources.slice(length)?.bytes().all(|b| b.is_ascii_digit())
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), name.end(), element.start())?)?,
                    &["<"],
                )
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), element.end(), length.start())?)?,
                    &[","],
                )
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), length.end(), node.span.end())?)?,
                    &[">", ",>"],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::GenericType { name } = node.kind {
            let first = arena
                .get(*node.children.first().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            let last = arena
                .get(*node.children.last().ok_or(LoweringError::MalformedAst)?)
                .ok_or(LoweringError::MalformedAst)?;
            if !inside(node.span, first.span)
                || !inside(node.span, last.span)
                || name.end() > first.span.start()
                || !type_punctuation(
                    sources.slice(Span::new(node.span.file(), name.end(), first.span.start())?)?,
                    &["<"],
                )
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        last.span.end(),
                        node.span.end(),
                    )?)?,
                    &[">", ",>"],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if matches!(node.kind, NodeKind::None | NodeKind::PatternNone)
            && sources.slice(node.span)? != "none"
        {
            return Err(LoweringError::MalformedAst);
        }
        if node.kind == NodeKind::PatternRest && sources.slice(node.span)? != ".." {
            return Err(LoweringError::MalformedAst);
        }
        if node.kind == NodeKind::Wildcard && sources.slice(node.span)? != "_" {
            return Err(LoweringError::MalformedAst);
        }
        if let NodeKind::PatternInteger { digits, minus }
        | NodeKind::PatternFloat { digits, minus } = node.kind
        {
            let text = sources.file(node.span.file())?.text();
            let signed = if let Some(sign) = minus {
                inside(node.span, sign)
                    && sign.start() == node.span.start()
                    && sign.end() <= digits.start()
                    && sources.slice(sign)? == "-"
                    && source_punctuation(sources.slice(Span::new(
                        sign.file(),
                        sign.end(),
                        digits.start(),
                    )?)?)
                    .is_some_and(|p| p.is_empty())
            } else {
                digits.start() == node.span.start()
            };
            if !signed
                || !inside(node.span, digits)
                || digits.end() != node.span.end()
                || !token_boundary(text, digits)
                || !if matches!(node.kind, NodeKind::PatternFloat { .. }) {
                    float_spelling(sources.slice(digits)?)
                } else {
                    integer_pattern_spelling(sources.slice(digits)?)
                }
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::PatternBoolean(value) = node.kind {
            if sources.slice(node.span)? != if value { "true" } else { "false" } {
                return Err(LoweringError::MalformedAst);
            }
        }
        if node.kind == NodeKind::ImportSegment && !identifier(sources.slice(node.span)?) {
            return Err(LoweringError::MalformedAst);
        }
        if let NodeKind::Import { alias, keyword } = node.kind {
            if sources.slice(keyword)? != "use"
                || !inside(node.span, keyword)
                || alias.is_some_and(|span| !inside(node.span, span))
            {
                return Err(LoweringError::MalformedAst);
            }
            if let Some(alias) = alias {
                if !identifier(sources.slice(alias)?)
                    || node
                        .children
                        .last()
                        .and_then(|&id| arena.get(id))
                        .is_some_and(|last| alias.start() < last.span.end())
                {
                    return Err(LoweringError::MalformedAst);
                }
            }
            if node
                .children
                .first()
                .and_then(|&id| arena.get(id))
                .is_some_and(|first| first.span.start() < keyword.end())
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Visible {
            visibility,
            keyword,
            c_symbol,
        } = node.kind
        {
            if let Some(symbol) = c_symbol {
                if !inside(node.span, symbol)
                    || symbol.end() > keyword.start()
                    || visibility != Visibility::Public
                    || !matches!(
                        node.children
                            .first()
                            .and_then(|child| arena.get(*child))
                            .map(|n| n.kind),
                        Some(NodeKind::Function { .. } | NodeKind::GenericFunction { .. })
                    )
                {
                    return Err(LoweringError::MalformedAst);
                }
            }
            let spelling = match visibility {
                Visibility::Public => "public",
                Visibility::Internal => "internal",
                Visibility::Private => "private",
            };
            if sources.slice(keyword)? != spelling || !inside(node.span, keyword) {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Try { keyword } = node.kind {
            if sources.slice(keyword)? != "try"
                || sources
                    .slice(node.span)?
                    .get(3..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(unicode_ident::is_xid_continue)
                || !inside(node.span, keyword)
                || keyword.start() != node.span.start()
                || node.children.len() != 1
                || arena
                    .get(node.children[0])
                    .map_or(true, |n| n.span.start() < keyword.end())
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Lambda { keyword, arrow, .. } = node.kind {
            if !valid_shape(arena, node)
                || !inside(node.span, keyword)
                || !inside(node.span, arrow)
                || sources.slice(keyword)? != "lambda"
                || sources.slice(arrow)? != "=>"
                || keyword.start() != node.span.start()
                || keyword.end() > arrow.start()
                || node.children[..node.children.len() - 1].iter().any(|&id| {
                    let child = arena.get(id).unwrap();
                    child.span.start() < keyword.end() || child.span.end() > arrow.start()
                })
                || arena
                    .get(*node.children.last().unwrap())
                    .unwrap()
                    .span
                    .start()
                    < arrow.end()
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Capture { name, .. } | NodeKind::LambdaParameter { name, .. } = node.kind {
            if !inside(node.span, name)
                || !identifier(sources.slice(name)?)
                || !token_boundary(sources.file(name.file())?.text(), name)
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Parameter { name, take, change }
        | NodeKind::LambdaParameter { name, take, change }
        | NodeKind::Capture { name, take, change }
        | NodeKind::Receiver { name, take, change } = node.kind
        {
            if take.is_some() && change.is_some() {
                return Err(LoweringError::MalformedAst);
            }
            for (mode, spelling) in [(take, "take"), (change, "change")] {
                if let Some(keyword) = mode {
                    if !inside(node.span, keyword)
                        || keyword.start() != node.span.start()
                        || keyword.end() > name.start()
                        || sources.slice(keyword)? != spelling
                        || !token_boundary(sources.file(keyword.file())?.text(), keyword)
                        || !type_punctuation(
                            sources.slice(Span::new(name.file(), keyword.end(), name.start())?)?,
                            &[""],
                        )
                    {
                        return Err(LoweringError::MalformedAst);
                    }
                }
            }
            if matches!(
                node.kind,
                NodeKind::Receiver {
                    take: None,
                    change: None,
                    ..
                }
            ) && name != node.span
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Take { keyword } | NodeKind::Change { keyword } = node.kind {
            let spelling = if matches!(node.kind, NodeKind::Change { .. }) {
                "change"
            } else {
                "take"
            };
            if !inside(node.span, keyword)
                || keyword.start() != node.span.start()
                || sources.slice(keyword)? != spelling
                || !token_boundary(sources.file(keyword.file())?.text(), keyword)
                || node.children.len() != 1
                || arena.get(node.children[0]).map_or(true, |n| {
                    n.span.start() < keyword.end() || n.span.end() != node.span.end()
                })
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Exists { keyword } = node.kind {
            if node.children.len() != 1 {
                return Err(LoweringError::MalformedAst);
            }
            let operand = arena
                .get(node.children[0])
                .ok_or(LoweringError::MalformedAst)?;
            let text = sources.file(node.span.file())?.text();
            if sources.slice(keyword)? != "exists"
                || !inside(node.span, keyword)
                || text
                    .get(..keyword.start())
                    .and_then(|s| s.chars().next_back())
                    .is_some_and(unicode_ident::is_xid_continue)
                || text
                    .get(keyword.end()..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(unicode_ident::is_xid_continue)
                || operand.span.start() != node.span.start()
                || operand.span.end() > keyword.start()
                || keyword.end() != node.span.end()
                || !type_punctuation(
                    sources.slice(Span::new(
                        node.span.file(),
                        operand.span.end(),
                        keyword.start(),
                    )?)?,
                    &[""],
                )
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if let NodeKind::Cast { keyword } = node.kind {
            if sources.slice(keyword)? != "as"
                || keyword.file() != node.span.file()
                || keyword.start() < node.span.start()
                || keyword.end() > node.span.end()
                || node.children.len() != 2
                || arena
                    .get(node.children[0])
                    .map_or(true, |value| value.span.end() > keyword.start())
                || arena
                    .get(node.children[1])
                    .map_or(true, |target| target.span.start() < keyword.end())
            {
                return Err(LoweringError::MalformedAst);
            }
        }
        if node.span.file() != root_node.span.file()
            || !valid_shape(arena, node)
            || node.children.iter().any(|c| c.index() >= id.index())
        {
            return Err(LoweringError::MalformedAst);
        }
        if matches!(node.kind, NodeKind::Array | NodeKind::Index)
            && !valid_bracket_expression(sources, arena, node)?
        {
            return Err(LoweringError::MalformedAst);
        }
    }
    let mut module = Module {
        method_sources: HashMap::new(),
        captured_locals: HashMap::new(),
        capture_loans: HashMap::new(),
        closure_reads: Default::default(),
        visitor_fields: Default::default(),
        worker_entries: Default::default(),
        generics: Default::default(),
        interface_nodes: Default::default(),
        nodes: Vec::with_capacity(arena.iter().len()),
        symbols: vec![],
        root: HirId(0),
        units: vec![],
    };
    let mut interned = HashMap::<String, SymbolId>::new();
    let mut mapping = Vec::with_capacity(arena.iter().len());
    let mut namespaces = std::collections::HashSet::new();
    let mut interfaces = Vec::new();
    let mut generic_aliases = Vec::new();
    for (id, node) in arena.iter() {
        let mut children = node
            .children
            .iter()
            .map(|c| mapping[c.index()])
            .collect::<Vec<HirId>>();
        let intern = |span: Span,
                      module: &mut Module,
                      interned: &mut HashMap<String, SymbolId>|
         -> Result<SymbolId, LoweringError> {
            let spelling = sources.slice(span)?;
            if spelling.is_empty() {
                return Err(LoweringError::MalformedAst);
            }
            let canonical = match spelling {
                "int" => "int32",
                "uint" => "uint32",
                "byte" => "uint8",
                "float" => "float32",
                "double" => "float64",
                _ => spelling,
            };
            // Alias normalization belongs to type syntax only, not value names.
            let spelling = if node.kind == NodeKind::NamedType {
                canonical
            } else {
                spelling
            };
            Ok(intern_symbol(spelling, module, interned))
        };
        let kind = match node.kind {
            NodeKind::Root => HirKind::Module,
            NodeKind::Visible {
                visibility,
                keyword,
                c_symbol,
            } => HirKind::Visible {
                visibility,
                keyword,
                c_symbol: c_symbol
                    .map(|s| decode_string(sources.slice(s)?))
                    .transpose()?,
            },
            NodeKind::Import { alias, keyword } => HirKind::Import {
                alias: alias
                    .map(|span| intern(span, &mut module, &mut interned))
                    .transpose()?,
                alias_span: alias,
                keyword,
            },
            NodeKind::ImportSegment => {
                HirKind::ImportSegment(intern(node.span, &mut module, &mut interned)?)
            }
            NodeKind::Error => HirKind::Error,
            NodeKind::Function { name, .. }
            | NodeKind::GenericFunction { name, .. }
            | NodeKind::Method { name, .. }
            | NodeKind::Receiver { name, .. }
            | NodeKind::Parameter { name, .. }
            | NodeKind::Binding { name, .. }
                if name.start() == name.end() =>
            {
                HirKind::Error
            }
            NodeKind::Function {
                pure,
                name,
                parameters,
                has_return_type,
                ..
            }
            | NodeKind::Method {
                pure,
                name,
                parameters,
                has_return_type,
                ..
            }
            | NodeKind::GenericFunction {
                pure,
                name,
                parameters,
                has_return_type,
                ..
            } => {
                if let NodeKind::GenericFunction {
                    type_parameters, ..
                } = node.kind
                {
                    // The implicit return node may be inserted before the function itself.
                    let function = HirId(module.nodes.len() + usize::from(!has_return_type));
                    module.register_template(function, children.drain(..type_parameters))?;
                    let clause_index = parameters + usize::from(has_return_type);
                    if children.len() == clause_index + 2 {
                        module
                            .generics
                            .constraints
                            .insert(function, children.remove(clause_index));
                    }
                }
                if !has_return_type {
                    let unit = HirId(module.nodes.len());
                    let point = Span::new(node.span.file(), name.end(), name.end())
                        .map_err(LoweringError::Source)?;
                    module.nodes.push(HirNode {
                        kind: HirKind::UnitType,
                        span: point,
                        origin: SourceOrigin::ImplicitReturn(id),
                        children: vec![],
                    });
                    children.insert(parameters, unit);
                }
                HirKind::Function {
                    pure,
                    no_panic: match node.kind {
                        NodeKind::Function { no_panic, .. } => no_panic,
                        _ => None,
                    },
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                    parameters,
                }
            }
            NodeKind::Enum {
                name,
                type_parameters,
                ..
            } => {
                if type_parameters > 0 {
                    let declaration = HirId(module.nodes.len());
                    module.register_template(declaration, children.drain(..type_parameters))?;
                }
                HirKind::Enum {
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                }
            }
            NodeKind::Variant { name } => HirKind::Variant {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::Binder { name } => HirKind::Binder {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::VariantPath { owner, name } => HirKind::VariantPath {
                owner: intern(owner, &mut module, &mut interned)?,
                owner_span: owner,
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::PatternVariant {
                owner,
                name,
                arguments,
            } => HirKind::PatternVariant {
                owner: intern(owner, &mut module, &mut interned)?,
                owner_span: owner,
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                arguments,
            },
            NodeKind::Match { keyword } => HirKind::Match { keyword },
            NodeKind::Arm => HirKind::Arm,
            NodeKind::MatchGuard { keyword } => HirKind::MatchGuard { keyword },
            NodeKind::PatternStruct { name } => HirKind::PatternStruct {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::PatternField { name, colon } => HirKind::PatternField {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                colon,
            },
            NodeKind::PatternRest => HirKind::PatternRest,
            NodeKind::PatternBoolean(b) => HirKind::PatternBoolean(b),
            NodeKind::PatternInteger { digits, minus } => HirKind::PatternInteger {
                spelling: sources.slice(digits)?.into(),
                digits,
                minus,
            },
            NodeKind::PatternFloat { digits, minus } => HirKind::PatternFloat {
                spelling: sources.slice(digits)?.into(),
                digits,
                minus,
            },
            NodeKind::PatternCharacter => {
                HirKind::PatternCharacter(decode_character(sources.slice(node.span)?)?)
            }
            NodeKind::PatternTuple => HirKind::PatternTuple,
            NodeKind::PatternIntegerRange { through } => HirKind::PatternIntegerRange { through },
            NodeKind::PatternGroup => HirKind::PatternGroup,
            NodeKind::PatternUnit => HirKind::PatternUnit,
            NodeKind::Wildcard => HirKind::Wildcard,
            NodeKind::Struct {
                name,
                class,
                type_parameters,
                ..
            } => {
                if type_parameters > 0 {
                    let declaration = HirId(module.nodes.len());
                    module.register_template(declaration, children.drain(..type_parameters))?;
                    if children
                        .get(1)
                        .is_some_and(|id| matches!(module.nodes[id.0].kind, HirKind::Where { .. }))
                    {
                        module
                            .generics
                            .constraints
                            .insert(declaration, children.remove(1));
                    }
                }
                HirKind::Struct {
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                    class,
                }
            }
            NodeKind::Foreign { name, library } => HirKind::Foreign {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                library: decode_string(sources.slice(library)?)?,
            },
            NodeKind::ForeignFunction {
                name,
                symbol,
                parameters,
                has_return_type,
            } => {
                if !has_return_type {
                    children.push(HirId(module.nodes.len()));
                    module.nodes.push(HirNode {
                        kind: HirKind::UnitType,
                        span: Span::new(name.file(), name.end(), name.end())?,
                        origin: SourceOrigin::ImplicitReturn(id),
                        children: vec![],
                    });
                }
                HirKind::ForeignFunction {
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                    symbol: match symbol {
                        Some(s) => decode_string(sources.slice(s)?)?,
                        None => sources.slice(name)?.into(),
                    },
                    parameters,
                }
            }
            NodeKind::Unsafe { .. } => HirKind::Unsafe,
            NodeKind::Interface {
                name,
                type_parameters,
                ..
            } => HirKind::Interface {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                type_parameters,
            },
            NodeKind::Implements { keyword } => HirKind::Implements { keyword },
            NodeKind::Where { keyword } => HirKind::Where { keyword },
            NodeKind::InterfaceName { name, .. } => {
                HirKind::InterfaceName(intern(name, &mut module, &mut interned)?)
            }
            NodeKind::Constraint { parameter, .. } => HirKind::Constraint {
                parameter: intern(parameter, &mut module, &mut interned)?,
                parameter_span: parameter,
            },
            NodeKind::InterfaceMethod {
                pure,
                name,
                parameters,
                has_return_type,
                ..
            } => {
                if !has_return_type {
                    children.push(HirId(module.nodes.len()));
                    module.nodes.push(HirNode {
                        kind: HirKind::UnitType,
                        span: Span::new(name.file(), name.end(), name.end())?,
                        origin: SourceOrigin::ImplicitReturn(id),
                        children: vec![],
                    });
                }
                HirKind::InterfaceMethod {
                    pure,
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                    parameters,
                }
            }
            NodeKind::TypeAlias {
                keyword,
                name,
                equals,
                ..
            } => HirKind::TypeAlias {
                keyword,
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                equals,
                type_parameters: children.len() - 1,
            },
            NodeKind::Field {
                name,
                mutable,
                visibility,
            } => HirKind::Field {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                mutable,
                visibility,
            },
            NodeKind::SafeField { name } => HirKind::SafeField {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::Projection { name } => HirKind::Projection {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::DefaultValue { equals } => HirKind::DefaultValue { equals },
            NodeKind::Destructor { keyword } | NodeKind::Initializer { keyword, .. } => {
                let (role, visibility, parameters, has_return_type) = match node.kind {
                    NodeKind::Initializer {
                        visibility,
                        parameters,
                        has_return_type,
                        ..
                    } => (
                        ReceiverRole::Initializer,
                        visibility,
                        parameters,
                        has_return_type,
                    ),
                    _ => (ReceiverRole::Destructor, Visibility::Private, 0, false),
                };
                let receiver = HirId(module.nodes.len());
                let self_name = intern_symbol("self", &mut module, &mut interned);
                module.nodes.push(HirNode {
                    kind: HirKind::Receiver {
                        name: self_name,
                        name_span: keyword,
                        visibility,
                        take: None,
                        change: None,
                        role,
                    },
                    span: keyword,
                    origin: SourceOrigin::Source(id),
                    children: vec![],
                });
                if !has_return_type {
                    let unit = HirId(module.nodes.len());
                    module.nodes.push(HirNode {
                        kind: HirKind::UnitType,
                        span: Span::new(keyword.file(), keyword.end(), keyword.end())?,
                        origin: SourceOrigin::ImplicitReturn(id),
                        children: vec![],
                    });
                    children.insert(parameters, unit);
                }
                children.insert(0, receiver);
                HirKind::Function {
                    pure: None,
                    no_panic: None,
                    name: intern(keyword, &mut module, &mut interned)?,
                    name_span: keyword,
                    parameters: parameters + 1,
                }
            }
            NodeKind::Receiver { name, take, change } => {
                let visibility = arena
                    .iter()
                    .find_map(|(_, parent)| {
                        if parent.children.first() != Some(&id) {
                            return None;
                        }
                        match parent.kind {
                            NodeKind::Method { visibility, .. } => Some(visibility),
                            NodeKind::InterfaceMethod { .. } => Some(Visibility::Internal),
                            _ => None,
                        }
                    })
                    .ok_or(LoweringError::MalformedAst)?;
                HirKind::Receiver {
                    name: intern(name, &mut module, &mut interned)?,
                    name_span: name,
                    visibility,
                    take,
                    change,
                    role: ReceiverRole::Method,
                }
            }
            NodeKind::Lambda {
                keyword,
                explicit,
                captures,
                arrow,
            } => HirKind::Lambda {
                keyword,
                explicit,
                captures,
                arrow,
            },
            NodeKind::Capture { name, take, change } => HirKind::Capture {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                take,
                change,
            },
            NodeKind::LambdaParameter { name, take, change } => HirKind::LambdaParameter {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                take,
                change,
            },
            NodeKind::Parameter { name, take, change } => HirKind::Parameter {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                take,
                change,
            },
            NodeKind::NamedType if sources.slice(node.span)? == "void" => HirKind::UnitType,
            NodeKind::TypeParameter { name } => HirKind::TypeParameter {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::NamedType => {
                HirKind::TypeName(intern(node.span, &mut module, &mut interned)?)
            }
            NodeKind::TupleProjection { index } => HirKind::TupleProjection {
                index: intern(index, &mut module, &mut interned)?,
                index_span: index,
            },
            NodeKind::Tuple => HirKind::Tuple,
            NodeKind::Array => HirKind::Array,
            NodeKind::Index => HirKind::Index,
            NodeKind::TupleType => HirKind::TupleType,
            NodeKind::FunctionType => HirKind::FunctionType,
            NodeKind::FunctionParameterType { take, change } => {
                HirKind::FunctionParameterType { take, change }
            }
            NodeKind::FixedArrayType { length, .. } => HirKind::FixedArrayType {
                length: sources.slice(length)?.parse().unwrap_or(usize::MAX),
                length_span: length,
            },
            NodeKind::GenericType { name } => HirKind::GenericType {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
            },
            NodeKind::PointerType { change, .. } => HirKind::BuiltinType(BuiltinType::Pointer {
                mutable: change.is_some(),
            }),
            NodeKind::SharedType { weak, .. } => HirKind::BuiltinType(if weak {
                BuiltinType::Weak
            } else {
                BuiltinType::Shared
            }),
            NodeKind::NullableType => HirKind::NullableType,
            NodeKind::None => HirKind::None,
            NodeKind::PatternNone => HirKind::PatternNone,
            NodeKind::UnitType => HirKind::UnitType,
            NodeKind::Block => HirKind::Block,
            NodeKind::Binding {
                name,
                has_type,
                mutable,
                constant,
            } => HirKind::Binding {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                has_type,
                mutable,
                constant,
            },
            NodeKind::DestructuringBinding {
                constant,
                mutable,
                keyword,
                colon,
                equals,
            } => HirKind::DestructuringBinding {
                constant,
                mutable,
                keyword,
                colon,
                equals,
            },
            NodeKind::CompoundAssignment(op) => HirKind::CompoundAssignment(op),
            NodeKind::Assignment => HirKind::Assignment,
            NodeKind::Return => HirKind::Return,
            NodeKind::If => HirKind::If,
            NodeKind::While => HirKind::While,
            NodeKind::For {
                keyword,
                in_keyword,
                operator,
                inclusive,
                range,
            } => HirKind::For {
                keyword,
                in_keyword,
                operator,
                inclusive,
                range,
            },
            NodeKind::ForIter {
                keyword,
                in_keyword,
            } => HirKind::ForIter {
                keyword,
                in_keyword,
            },
            NodeKind::Loop { keyword } => HirKind::Loop { keyword },
            NodeKind::Break => HirKind::Break,
            NodeKind::Continue => HirKind::Continue,
            NodeKind::Using => HirKind::Using,
            NodeKind::Defer => HirKind::Defer,
            NodeKind::ExpressionStatement => HirKind::ExpressionStatement,
            NodeKind::Name => HirKind::Name(intern(node.span, &mut module, &mut interned)?),
            NodeKind::Integer => HirKind::Integer(sources.slice(node.span)?.into()),
            NodeKind::Float => {
                let spelling = sources.slice(node.span)?;
                if !float_spelling(spelling) {
                    return Err(LoweringError::MalformedAst);
                }
                HirKind::Float(spelling.into())
            }
            NodeKind::Character => HirKind::Character(decode_character(sources.slice(node.span)?)?),
            NodeKind::String => HirKind::String(decode_string(sources.slice(node.span)?)?),
            NodeKind::StringText => HirKind::String(decode_text(sources.slice(node.span)?)?),
            NodeKind::Boolean(value) => HirKind::Boolean(value),
            NodeKind::Unit => HirKind::Unit,
            NodeKind::Group => HirKind::Group,
            NodeKind::Step { increment, postfix } => HirKind::Step { increment, postfix },
            NodeKind::Prefix(op) => HirKind::Prefix(op),
            NodeKind::Try { keyword } => HirKind::Try { keyword },
            NodeKind::Take { keyword } => HirKind::Take { keyword },
            NodeKind::Change { keyword } => HirKind::Change { keyword },
            NodeKind::Exists { keyword } => HirKind::Exists { keyword },
            NodeKind::Coalesce => HirKind::Coalesce,
            NodeKind::FillNone => HirKind::FillNone,
            NodeKind::Conditional => HirKind::Conditional,
            NodeKind::Binary(op) => HirKind::Binary(op),
            NodeKind::Call => HirKind::Call,
            NodeKind::NamedArgument { name, colon } => HirKind::NamedArgument {
                name: intern(name, &mut module, &mut interned)?,
                name_span: name,
                colon,
            },
            NodeKind::Cast { keyword } => HirKind::Cast { keyword },
            NodeKind::InterpolatedString => HirKind::InterpolatedString,
            NodeKind::Interpolation => HirKind::Interpolation,
            NodeKind::FormattedInterpolation(width) => {
                if !(1..=64).contains(&width) {
                    return Err(LoweringError::MalformedAst);
                }
                HirKind::FormattedInterpolation(width)
            }
        };
        let hir = HirId(module.nodes.len());
        if let NodeKind::Method {
            keyword,
            name,
            visibility_keyword,
            left_paren,
            right_paren,
            receiver_comma,
            ..
        } = node.kind
        {
            module.method_sources.insert(
                hir.0,
                MethodSource {
                    owner: HirId(0),
                    keyword,
                    name,
                    visibility_keyword,
                    left_paren,
                    right_paren,
                    receiver_comma,
                },
            );
        }
        // Postorder makes the child nodes and method sources available here.
        // Collect roots as we lower instead of scanning every HIR node again.
        match &kind {
            HirKind::Struct { .. } => {
                for member in &children {
                    if let Some(source) = module.method_sources.get_mut(&member.0) {
                        source.owner = hir;
                    }
                }
            }
            HirKind::Import { alias, .. } => {
                if let [segment] = children.as_slice() {
                    if let HirKind::ImportSegment(name) = module.nodes[segment.0].kind {
                        namespaces.insert(alias.unwrap_or(name));
                    }
                }
            }
            HirKind::Interface { .. } | HirKind::Implements { .. } => interfaces.push(hir),
            HirKind::TypeAlias {
                type_parameters: 1..,
                ..
            } => generic_aliases.push(hir),
            _ => {}
        }
        module.nodes.push(HirNode {
            kind,
            span: node.span,
            origin: SourceOrigin::Source(id),
            children,
        });
        mapping.push(hir);
    }
    module.root = mapping[root.index()];
    // Imports may appear after a qualified path.
    if !namespaces.is_empty() {
        for i in 0..module.nodes.len() {
            if let HirKind::VariantPath { owner, name, .. } = module.nodes[i].kind {
                if namespaces.contains(&owner) {
                    let path = format!(
                        "{}::{}",
                        module.symbol(owner).unwrap(),
                        module.symbol(name).unwrap()
                    );
                    module.nodes[i].kind =
                        HirKind::Name(intern_symbol(&path, &mut module, &mut interned));
                }
            }
        }
    }
    module.mark_template_nodes(generic_aliases);
    module.mark_interface_nodes(interfaces);
    module.units.push(ModuleUnit {
        debug_source: false,
        testing_source: false,
        call_locations: Default::default(),
        edition_02: nova_syntax::edition_02(sources.file(root_node.span.file())?.text()),
        package: None,
        import_targets: Default::default(),
        path: String::new(),
        root: module.root,
        file: root_node.span.file(),
    });
    Ok(module)
}

fn validate_initializer(
    sources: &SourceDatabase,
    arena: &Arena,
    id: AstNodeId,
    node: &AstNode,
) -> Result<(), LoweringError> {
    let NodeKind::Initializer {
        keyword,
        visibility,
        visibility_keyword,
        left_paren,
        right_paren,
        parameters,
        has_return_type,
    } = node.kind
    else {
        return Err(LoweringError::MalformedAst);
    };
    if !valid_shape(arena, node)
        || arena
            .iter()
            .filter(|(_, p)| matches!(p.kind, NodeKind::Struct { .. }) && p.children.contains(&id))
            .count()
            != 1
    {
        return Err(LoweringError::MalformedAst);
    }
    let text = sources.file(node.span.file())?.text();
    let gap = |a: Span, b: Span, punctuation: &[&str]| -> Result<bool, LoweringError> {
        Ok(a.file() == b.file()
            && a.end() <= b.start()
            && type_punctuation(
                sources.slice(Span::new(a.file(), a.end(), b.start())?)?,
                punctuation,
            ))
    };
    for (span, spelling) in [(keyword, "init"), (left_paren, "("), (right_paren, ")")] {
        if !inside(node.span, span) || sources.slice(span)? != spelling {
            return Err(LoweringError::MalformedAst);
        }
    }
    if !token_boundary(text, keyword) || !gap(keyword, left_paren, &[""])? {
        return Err(LoweringError::MalformedAst);
    }
    if let Some(modifier) = visibility_keyword {
        let spelling = match visibility {
            Visibility::Public => "public",
            Visibility::Internal => "internal",
            Visibility::Private => "private",
        };
        if !inside(node.span, modifier)
            || modifier.start() != node.span.start()
            || sources.slice(modifier)? != spelling
            || !token_boundary(text, modifier)
            || !gap(modifier, keyword, &[""])?
        {
            return Err(LoweringError::MalformedAst);
        }
    } else if visibility != Visibility::Internal || keyword.start() != node.span.start() {
        return Err(LoweringError::MalformedAst);
    }
    let mut previous = left_paren;
    for (index, parameter) in node.children[..parameters].iter().enumerate() {
        let span = arena.get(*parameter).unwrap().span;
        if !gap(previous, span, if index == 0 { &[""] } else { &[","] })? {
            return Err(LoweringError::MalformedAst);
        }
        previous = span;
    }
    let body = arena.get(*node.children.last().unwrap()).unwrap().span;
    if body.end() != node.span.end()
        || !gap(
            previous,
            right_paren,
            if parameters == 0 { &[""] } else { &["", ","] },
        )?
    {
        return Err(LoweringError::MalformedAst);
    }
    if has_return_type {
        let ty = arena.get(node.children[parameters]).unwrap().span;
        if !gap(right_paren, ty, &["->"])? || !gap(ty, body, &[""])? {
            return Err(LoweringError::MalformedAst);
        }
    } else if !gap(right_paren, body, &[""])? {
        return Err(LoweringError::MalformedAst);
    }
    Ok(())
}

fn relative_path(path: &str) -> String {
    format!("{}.nova", path.replace("::", "/"))
}

fn identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || unicode_ident::is_xid_start(c))
        && chars.all(unicode_ident::is_xid_continue)
        && matches!(
            nova_syntax::Keyword::from_spelling(text),
            None | Some(nova_syntax::Keyword::Panic)
        )
}

fn token_boundary(text: &str, span: Span) -> bool {
    !text
        .get(..span.start())
        .and_then(|s| s.chars().next_back())
        .is_some_and(unicode_ident::is_xid_continue)
        && !text
            .get(span.end()..)
            .and_then(|s| s.chars().next())
            .is_some_and(unicode_ident::is_xid_continue)
}
fn inside(parent: Span, child: Span) -> bool {
    parent.file() == child.file() && parent.start() <= child.start() && child.end() <= parent.end()
}
fn float_spelling(text: &str) -> bool {
    fn digits(bytes: &[u8], at: &mut usize) -> bool {
        let start = *at;
        while *at < bytes.len() && (bytes[*at].is_ascii_digit() || bytes[*at] == b'_') {
            if bytes[*at] == b'_'
                && (*at == start
                    || !bytes[*at - 1].is_ascii_digit()
                    || !bytes.get(*at + 1).is_some_and(u8::is_ascii_digit))
            {
                return false;
            }
            *at += 1;
        }
        *at > start
    }
    let bytes = text.as_bytes();
    let mut at = 0;
    if !digits(bytes, &mut at) {
        return false;
    }
    let mut real = false;
    if bytes.get(at) == Some(&b'.') {
        real = true;
        at += 1;
        if !digits(bytes, &mut at) {
            return false;
        }
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        real = true;
        at += 1;
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        if !digits(bytes, &mut at) {
            return false;
        }
    }
    real && at == bytes.len()
}

fn intern_symbol(
    spelling: &str,
    module: &mut Module,
    interned: &mut HashMap<String, SymbolId>,
) -> SymbolId {
    if let Some(id) = interned.get(spelling) {
        return *id;
    }
    let id = SymbolId(module.symbols.len());
    module.symbols.push(spelling.into());
    interned.insert(spelling.into(), id);
    id
}

fn valid_pattern_source(
    sources: &SourceDatabase,
    arena: &Arena,
    node: &AstNode,
) -> Result<bool, LoweringError> {
    let gap = |start, end, allowed: &[&str]| -> Result<bool, LoweringError> {
        if start > end {
            return Ok(false);
        }
        Ok(type_punctuation(
            sources.slice(Span::new(node.span.file(), start, end)?)?,
            allowed,
        ))
    };
    if let NodeKind::DestructuringBinding {
        constant,
        mutable,
        keyword,
        colon,
        equals,
    } = node.kind
    {
        if (constant && mutable) || !valid_shape(arena, node) {
            return Ok(false);
        }
        let children = node
            .children
            .iter()
            .map(|id| arena.get(*id).expect("shape"))
            .collect::<Vec<_>>();
        if children.iter().any(|n| !inside(node.span, n.span))
            || children
                .windows(2)
                .any(|p| p[0].span.end() > p[1].span.start())
            || !inside(node.span, keyword)
            || !inside(node.span, equals)
            || colon.is_some_and(|c| !inside(node.span, c))
        {
            return Ok(false);
        }
        let init = children.last().expect("binding initializer");
        if node.span.start() != keyword.start()
            || node.span.end() != init.span.end()
            || sources.slice(keyword)?
                != if constant {
                    "const"
                } else if mutable {
                    "var"
                } else {
                    "let"
                }
            || sources.slice(equals)? != "="
            || !token_boundary(sources.file(keyword.file())?.text(), keyword)
            || !gap(keyword.end(), children[0].span.start(), &[""])?
            || !gap(equals.end(), init.span.start(), &[""])?
        {
            return Ok(false);
        }
        if let Some(colon) = colon {
            if sources.slice(colon)? != ":"
                || !gap(children[0].span.end(), colon.start(), &[""])?
                || !gap(colon.end(), children[1].span.start(), &[""])?
            {
                return Ok(false);
            }
        }
        return gap(
            children[children.len() - 2].span.end(),
            equals.start(),
            &[""],
        );
    }
    if let NodeKind::Binder { name } = node.kind {
        return Ok(name == node.span
            && token_boundary(sources.file(name.file())?.text(), name)
            && sources.slice(name)? != "_");
    }
    if node.kind == NodeKind::PatternUnit {
        return gap(node.span.start(), node.span.end(), &["()"]);
    }
    if !valid_shape(arena, node) {
        return Ok(false);
    }
    let children = node
        .children
        .iter()
        .map(|id| arena.get(*id).expect("valid shape"))
        .collect::<Vec<_>>();
    if children.iter().any(|n| !inside(node.span, n.span))
        || children
            .windows(2)
            .any(|p| p[0].span.end() > p[1].span.start())
    {
        return Ok(false);
    }
    if node.kind == NodeKind::PatternGroup {
        return Ok(gap(node.span.start(), children[0].span.start(), &["("])?
            && gap(children[0].span.end(), node.span.end(), &[")"])?);
    }
    if let NodeKind::PatternIntegerRange { through } = node.kind {
        return Ok(inside(node.span, through)
            && children[0].span.start() == node.span.start()
            && children[1].span.end() == node.span.end()
            && sources.slice(through)? == "through"
            && token_boundary(sources.file(through.file())?.text(), through)
            && gap(children[0].span.end(), through.start(), &[""])?
            && gap(through.end(), children[1].span.start(), &[""])?);
    }
    if let NodeKind::Match { keyword } = node.kind {
        let punctuation = |start, end| -> Result<Option<String>, LoweringError> {
            Ok(source_punctuation(sources.slice(Span::new(
                node.span.file(),
                start,
                end,
            )?)?))
        };
        if keyword.start() != node.span.start()
            || !gap(keyword.end(), children[0].span.start(), &[""])?
        {
            return Ok(false);
        }
        let separator = |s: &str| s.strip_prefix(',').unwrap_or(s).chars().all(|c| c == ';');
        if children.len() == 1 {
            return Ok(
                punctuation(children[0].span.end(), node.span.end())?.is_some_and(|s| {
                    s.starts_with('{')
                        && s.ends_with('}')
                        && s[1..s.len() - 1].chars().all(|c| c == ';')
                }),
            );
        }
        if !punctuation(children[0].span.end(), children[1].span.start())?
            .is_some_and(|s| s.starts_with('{') && s[1..].chars().all(|c| c == ';'))
        {
            return Ok(false);
        }
        for pair in children[1..].windows(2) {
            let raw = sources.slice(Span::new(
                node.span.file(),
                pair[0].span.end(),
                pair[1].span.start(),
            )?)?;
            if !source_punctuation(raw)
                .is_some_and(|s| separator(&s) && (!s.is_empty() || raw.contains(['\n', '\r'])))
            {
                return Ok(false);
            }
        }
        return Ok(punctuation(
            children.last().expect("match arm").span.end(),
            node.span.end(),
        )?
        .is_some_and(|s| s.ends_with('}') && separator(&s[..s.len() - 1])));
    }
    if let NodeKind::MatchGuard { keyword } = node.kind {
        return Ok(keyword.start() == node.span.start()
            && keyword.end() <= children[0].span.start()
            && inside(node.span, keyword)
            && sources.slice(keyword)? == "if"
            && token_boundary(sources.file(keyword.file())?.text(), keyword)
            && children[0].span.end() == node.span.end()
            && gap(keyword.end(), children[0].span.start(), &[""])?);
    }
    if node.kind == NodeKind::Arm {
        let body = children.last().expect("valid arm");
        if children.len() == 3 {
            let raw = sources.slice(Span::new(
                node.span.file(),
                children[0].span.end(),
                children[1].span.start(),
            )?)?;
            if raw.contains(['\n', '\r'])
                || !gap(children[0].span.end(), children[1].span.start(), &[""])?
            {
                return Ok(false);
            }
        }
        return Ok(children[0].span.start() == node.span.start()
            && body.span.end() == node.span.end()
            && gap(
                children[children.len() - 2].span.end(),
                body.span.start(),
                &["=>"],
            )?);
    }
    let start = if let NodeKind::PatternStruct { name } = node.kind {
        if name.start() != node.span.start()
            || !token_boundary(sources.file(name.file())?.text(), name)
        {
            return Ok(false);
        }
        if children.is_empty() {
            return gap(name.end(), node.span.end(), &["()"]);
        }
        name.end()
    } else if let NodeKind::PatternVariant {
        owner,
        name,
        arguments,
    } = node.kind
    {
        let text = sources.file(node.span.file())?.text();
        if owner.start() != node.span.start()
            || !token_boundary(text, owner)
            || !token_boundary(text, name)
            || !gap(owner.end(), name.start(), &["::"])?
        {
            return Ok(false);
        }
        if !arguments {
            return Ok(children.is_empty() && name.end() == node.span.end());
        }
        if children.is_empty() {
            return gap(name.end(), node.span.end(), &["()"]);
        }
        name.end()
    } else {
        node.span.start()
    };
    if !gap(start, children[0].span.start(), &["("])? {
        return Ok(false);
    }
    for pair in children.windows(2) {
        if !gap(pair[0].span.end(), pair[1].span.start(), &[","])? {
            return Ok(false);
        }
    }
    gap(
        children.last().expect("pattern child").span.end(),
        node.span.end(),
        if node.kind == NodeKind::PatternTuple
            && children.len() == 1
            && children[0].kind != NodeKind::PatternRest
        {
            &[",)"]
        } else {
            &[",)", ")"]
        },
    )
}

fn valid_bracket_expression(
    sources: &SourceDatabase,
    arena: &Arena,
    node: &AstNode,
) -> Result<bool, LoweringError> {
    let gap = |start, end, expected: &[&str]| -> Result<bool, LoweringError> {
        if start > end {
            return Ok(false);
        }
        Ok(type_punctuation(
            sources.slice(Span::new(node.span.file(), start, end)?)?,
            expected,
        ))
    };
    let children: Vec<_> = node
        .children
        .iter()
        .map(|id| arena.get(*id).expect("validated expression child").span)
        .collect();
    if children.iter().any(|&span| !inside(node.span, span)) {
        return Ok(false);
    }
    if let NodeKind::Index = node.kind {
        return Ok(children[0].start() == node.span.start()
            && gap(children[0].end(), children[1].start(), &["["])?
            && gap(children[1].end(), node.span.end(), &["]"])?);
    }
    let Some(first) = children.first() else {
        return gap(node.span.start(), node.span.end(), &["[]"]);
    };
    if !gap(node.span.start(), first.start(), &["["])? {
        return Ok(false);
    }
    for pair in children.windows(2) {
        if !gap(pair[0].end(), pair[1].start(), &[","])? {
            return Ok(false);
        }
    }
    gap(
        children.last().unwrap().end(),
        node.span.end(),
        &["]", ",]"],
    )
}

fn valid_shape(arena: &Arena, node: &AstNode) -> bool {
    fn pattern(kind: NodeKind) -> bool {
        matches!(
            kind,
            NodeKind::PatternVariant { .. }
                | NodeKind::PatternStruct { .. }
                | NodeKind::PatternTuple
                | NodeKind::PatternGroup
                | NodeKind::PatternUnit
                | NodeKind::Binder { .. }
                | NodeKind::Wildcard
                | NodeKind::PatternNone
                | NodeKind::None
                | NodeKind::PatternBoolean(_)
                | NodeKind::PatternCharacter
                | NodeKind::PatternInteger { .. }
                | NodeKind::PatternIntegerRange { .. }
                | NodeKind::PatternFloat { .. }
                | NodeKind::Error
        )
    }
    if matches!(
        node.kind,
        NodeKind::Binding {
            mutable: true,
            constant: true,
            ..
        }
    ) {
        return false;
    }
    let kinds = node
        .children
        .iter()
        .map(|c| arena.get(*c).map(|n| n.kind))
        .collect::<Option<Vec<_>>>();
    let Some(kinds) = kinds else {
        return false;
    };
    let ty = |kind: NodeKind| {
        matches!(
            kind,
            NodeKind::NamedType
                | NodeKind::UnitType
                | NodeKind::TupleType
                | NodeKind::FunctionType
                | NodeKind::FixedArrayType { .. }
                | NodeKind::GenericType { .. }
                | NodeKind::PointerType { .. }
                | NodeKind::SharedType { .. }
                | NodeKind::NullableType
                | NodeKind::Error
        )
    };
    let expr = |kind: NodeKind| {
        matches!(
            kind,
            NodeKind::VariantPath { .. }
                | NodeKind::Lambda { .. }
                | NodeKind::None
                | NodeKind::Name
                | NodeKind::Integer
                | NodeKind::Float
                | NodeKind::Character
                | NodeKind::String
                | NodeKind::Boolean(_)
                | NodeKind::Unit
                | NodeKind::Group
                | NodeKind::Try { .. }
                | NodeKind::Take { .. }
                | NodeKind::Change { .. }
                | NodeKind::Exists { .. }
                | NodeKind::Step { .. }
                | NodeKind::Prefix(_)
                | NodeKind::Coalesce
                | NodeKind::Conditional
                | NodeKind::Binary(_)
                | NodeKind::Cast { .. }
                | NodeKind::Call
                | NodeKind::Tuple
                | NodeKind::Array
                | NodeKind::Index
                | NodeKind::TupleProjection { .. }
                | NodeKind::SafeField { .. }
                | NodeKind::Projection { .. }
                | NodeKind::InterpolatedString
                | NodeKind::Error
        )
    };
    match node.kind {
        NodeKind::Root => kinds.iter().all(|k| {
            matches!(
                k,
                NodeKind::Function { .. }
                    | NodeKind::Struct { .. }
                    | NodeKind::Interface { .. }
                    | NodeKind::Foreign { .. }
                    | NodeKind::GenericFunction { .. }
                    | NodeKind::TypeAlias { .. }
                    | NodeKind::Enum { .. }
                    | NodeKind::Visible { .. }
                    | NodeKind::Import { .. }
                    | NodeKind::Binding {
                        constant: true,
                        mutable: false,
                        ..
                    }
                    | NodeKind::DestructuringBinding {
                        constant: true,
                        mutable: false,
                        ..
                    }
                    | NodeKind::Error
            )
        }),
        NodeKind::Function {
            parameters,
            has_return_type,
            ..
        }
        | NodeKind::Initializer {
            parameters,
            has_return_type,
            ..
        } => {
            let Some(expected) = parameters.checked_add(usize::from(has_return_type) + 1) else {
                return false;
            };
            kinds.len() == expected
                && kinds[..parameters]
                    .iter()
                    .all(|k| matches!(k, NodeKind::Parameter { .. } | NodeKind::Error))
                && (!has_return_type || ty(kinds[parameters]))
                && matches!(kinds.last(), Some(NodeKind::Block | NodeKind::Error))
        }
        NodeKind::Method {
            parameters,
            has_return_type,
            ..
        } => {
            parameters > 0
                && kinds.len() == parameters + usize::from(has_return_type) + 1
                && matches!(kinds.first(), Some(NodeKind::Receiver { .. }))
                && kinds[1..parameters]
                    .iter()
                    .all(|k| matches!(k, NodeKind::Parameter { .. } | NodeKind::Error))
                && (!has_return_type || ty(kinds[parameters]))
                && matches!(kinds.last(), Some(NodeKind::Block | NodeKind::Error))
        }
        NodeKind::GenericFunction {
            type_parameters,
            parameters,
            has_return_type,
            ..
        } => {
            let has_where = matches!(kinds.iter().rev().nth(1), Some(NodeKind::Where { .. }));
            type_parameters > 0
                && type_parameters.checked_add(parameters).and_then(|count| {
                    count.checked_add(usize::from(has_return_type) + usize::from(has_where) + 1)
                }) == Some(kinds.len())
                && kinds[..type_parameters]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::TypeParameter { .. }))
                && kinds[type_parameters..type_parameters + parameters]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::Parameter { .. }))
                && (!has_return_type || ty(kinds[type_parameters + parameters]))
                && matches!(kinds.last(), Some(NodeKind::Block | NodeKind::Error))
        }
        NodeKind::TypeParameter { .. } => kinds.is_empty(),
        NodeKind::Interface {
            type_parameters,
            angles,
            ..
        } => {
            (type_parameters > 0) == angles.is_some()
                && type_parameters <= kinds.len()
                && kinds[..type_parameters]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::TypeParameter { .. }))
                && kinds[type_parameters..]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::InterfaceMethod { .. }))
        }
        NodeKind::Foreign { .. } => {
            !kinds.is_empty()
                && kinds
                    .iter()
                    .all(|k| matches!(k, NodeKind::ForeignFunction { .. }))
        }
        NodeKind::ForeignFunction {
            parameters,
            has_return_type,
            ..
        } => {
            parameters.checked_add(usize::from(has_return_type)) == Some(kinds.len())
                && kinds[..parameters]
                    .iter()
                    .all(|k| matches!(k, NodeKind::Parameter { .. }))
                && (!has_return_type || ty(kinds[parameters]))
        }
        NodeKind::InterfaceMethod {
            parameters,
            has_return_type,
            ..
        } => {
            parameters > 0
                && parameters.checked_add(usize::from(has_return_type)) == Some(kinds.len())
                && matches!(kinds.first(), Some(NodeKind::Receiver { .. }))
                && kinds[1..parameters]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::Parameter { .. }))
                && (!has_return_type || ty(kinds[parameters]))
        }
        NodeKind::Where { .. } => {
            !kinds.is_empty()
                && kinds
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::Constraint { .. }))
        }
        NodeKind::Implements { .. } | NodeKind::Constraint { .. } => {
            !kinds.is_empty()
                && kinds
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::InterfaceName { .. }))
        }
        NodeKind::InterfaceName { angles, .. } => {
            angles.is_some() != kinds.is_empty() && kinds.into_iter().all(ty)
        }
        NodeKind::Receiver { .. } => kinds.is_empty(),
        NodeKind::Visible { .. } => {
            kinds.len() == 1
                && matches!(
                    kinds[0],
                    NodeKind::Function { .. }
                        | NodeKind::GenericFunction { .. }
                        | NodeKind::Struct { .. }
                        | NodeKind::Interface { .. }
                        | NodeKind::TypeAlias { .. }
                        | NodeKind::Enum { .. }
                        | NodeKind::Binding {
                            constant: true,
                            mutable: false,
                            ..
                        }
                        | NodeKind::DestructuringBinding {
                            constant: true,
                            mutable: false,
                            ..
                        }
                        | NodeKind::Error
                )
        }
        NodeKind::Import { .. } => {
            !kinds.is_empty() && kinds.iter().all(|k| *k == NodeKind::ImportSegment)
        }
        NodeKind::Enum {
            type_parameters,
            angles,
            ..
        } => {
            (type_parameters > 0) == angles.is_some()
                && type_parameters <= kinds.len()
                && kinds[..type_parameters]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::TypeParameter { .. }))
                && kinds[type_parameters..]
                    .iter()
                    .enumerate()
                    .all(|(index, kind)| {
                        matches!(kind, NodeKind::Variant { .. } | NodeKind::Error)
                            || index == 0 && matches!(kind, NodeKind::Implements { .. })
                    })
        }
        NodeKind::Variant { .. } => kinds.iter().all(|k| ty(*k)),
        NodeKind::VariantPath { .. }
        | NodeKind::Binder { .. }
        | NodeKind::None
        | NodeKind::PatternNone
        | NodeKind::PatternBoolean(_)
        | NodeKind::PatternCharacter
        | NodeKind::PatternInteger { .. }
        | NodeKind::PatternFloat { .. }
        | NodeKind::PatternUnit
        | NodeKind::PatternRest
        | NodeKind::Wildcard => kinds.is_empty(),
        NodeKind::PatternStruct { .. } => {
            kinds
                .iter()
                .filter(|k| **k == NodeKind::PatternRest)
                .count()
                <= 1
                && kinds.iter().all(|k| {
                    pattern(*k)
                        || matches!(k, NodeKind::PatternField { .. } | NodeKind::PatternRest)
                })
        }
        NodeKind::PatternField { .. } => kinds.len() == 1 && pattern(kinds[0]),
        NodeKind::PatternIntegerRange { .. } => matches!(
            kinds.as_slice(),
            [
                NodeKind::PatternInteger { .. },
                NodeKind::PatternInteger { .. }
            ]
        ),
        NodeKind::PatternGroup => kinds.len() == 1 && pattern(kinds[0]),
        NodeKind::PatternVariant { arguments, .. } => {
            (arguments || kinds.is_empty())
                && kinds
                    .iter()
                    .filter(|k| **k == NodeKind::PatternRest)
                    .count()
                    <= 1
                && kinds
                    .iter()
                    .all(|k| pattern(*k) || *k == NodeKind::PatternRest)
        }
        NodeKind::Match { .. } => {
            !kinds.is_empty()
                && expr(kinds[0])
                && kinds[1..]
                    .iter()
                    .all(|k| matches!(k, NodeKind::Arm | NodeKind::Error))
        }
        NodeKind::Arm => {
            (kinds.len() == 2
                || kinds.len() == 3 && matches!(kinds[1], NodeKind::MatchGuard { .. }))
                && pattern(kinds[0])
                && matches!(kinds.last(), Some(NodeKind::Block | NodeKind::Error))
        }
        NodeKind::MatchGuard { .. } => kinds.len() == 1 && expr(kinds[0]),
        NodeKind::DestructuringBinding { colon, .. } => {
            kinds.len() == 2 + usize::from(colon.is_some())
                && matches!(
                    kinds[0],
                    NodeKind::PatternTuple
                        | NodeKind::PatternGroup
                        | NodeKind::PatternStruct { .. }
                        | NodeKind::PatternUnit
                        | NodeKind::PatternVariant { .. }
                )
                && (colon.is_none() || ty(kinds[1]))
                && expr(*kinds.last().expect("binding initializer"))
        }
        NodeKind::Struct {
            type_parameters,
            angles,
            ..
        } => {
            (type_parameters > 0) == angles.is_some()
                && type_parameters <= kinds.len()
                && kinds[..type_parameters]
                    .iter()
                    .all(|k| matches!(k, NodeKind::TypeParameter { .. }))
                && kinds[type_parameters..]
                    .iter()
                    .enumerate()
                    .all(|(index, k)| {
                        if matches!(k, NodeKind::Implements { .. }) {
                            return index == 0;
                        }
                        if matches!(k, NodeKind::Where { .. }) {
                            return type_parameters > 0
                                && index == 1
                                && matches!(kinds[type_parameters], NodeKind::Implements { .. });
                        }
                        matches!(
                            k,
                            NodeKind::Field { .. }
                                | NodeKind::Method { .. }
                                | NodeKind::Destructor { .. }
                                | NodeKind::Initializer { .. }
                                | NodeKind::Error
                        )
                    })
        }
        NodeKind::Destructor { .. } => kinds == [NodeKind::Block],
        NodeKind::Field { .. } => kinds.len() == 1 && ty(kinds[0]),
        NodeKind::TypeAlias { angles, .. } => {
            kinds.split_last().is_some_and(|(&target, parameters)| {
                ty(target)
                    && angles.is_some() != parameters.is_empty()
                    && parameters
                        .iter()
                        .all(|kind| matches!(kind, NodeKind::TypeParameter { .. }))
            })
        }
        NodeKind::SafeField { .. }
        | NodeKind::Projection { .. }
        | NodeKind::TupleProjection { .. } => kinds.len() == 1 && expr(kinds[0]),
        NodeKind::PatternTuple => {
            !kinds.is_empty()
                && kinds
                    .iter()
                    .filter(|k| **k == NodeKind::PatternRest)
                    .count()
                    <= 1
                && kinds
                    .iter()
                    .all(|k| pattern(*k) || *k == NodeKind::PatternRest)
        }
        NodeKind::Lambda {
            explicit, captures, ..
        } => {
            explicit == (captures > 0)
                && captures < kinds.len()
                && kinds[..captures]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::Capture { .. }))
                && kinds[captures..kinds.len() - 1]
                    .iter()
                    .all(|kind| matches!(kind, NodeKind::LambdaParameter { .. }))
                && (expr(kinds[kinds.len() - 1]) || kinds.last() == Some(&NodeKind::Block))
        }
        NodeKind::Capture { .. } => kinds.is_empty(),
        NodeKind::LambdaParameter { .. } => kinds.is_empty() || (kinds.len() == 1 && ty(kinds[0])),
        NodeKind::Tuple => !kinds.is_empty() && kinds.iter().all(|k| expr(*k)),
        NodeKind::Array => kinds.iter().all(|k| expr(*k)),
        NodeKind::Index => kinds.len() == 2 && kinds.iter().all(|k| expr(*k)),
        NodeKind::FixedArrayType { .. } => kinds.len() == 1 && ty(kinds[0]),
        NodeKind::GenericType { .. } => !kinds.is_empty() && kinds.iter().all(|k| ty(*k)),
        NodeKind::PointerType { .. } | NodeKind::SharedType { .. } | NodeKind::NullableType => {
            kinds.len() == 1 && ty(kinds[0])
        }
        NodeKind::TupleType => !kinds.is_empty() && kinds.iter().all(|k| ty(*k)),
        NodeKind::FunctionParameterType { .. } => kinds.len() == 1 && ty(kinds[0]),
        NodeKind::FunctionType => kinds.split_last().is_some_and(|(result, parameters)| {
            ty(*result)
                && parameters
                    .iter()
                    .all(|k| matches!(k, NodeKind::FunctionParameterType { .. }))
        }),
        NodeKind::Parameter { .. } => {
            (kinds.len() == 1 || kinds.len() == 2)
                && ty(kinds[0])
                && (kinds.len() == 1 || matches!(kinds[1], NodeKind::DefaultValue { .. }))
        }
        NodeKind::DefaultValue { .. } => kinds.len() == 1 && expr(kinds[0]),
        NodeKind::Binding { has_type, .. } => {
            kinds.len() == 1 + usize::from(has_type)
                && (!has_type || ty(kinds[0]))
                && expr(*kinds.last().expect("length checked"))
        }
        NodeKind::Return => kinds.len() <= 1 && kinds.iter().all(|k| expr(*k)),
        NodeKind::FillNone | NodeKind::Assignment | NodeKind::CompoundAssignment(_) => {
            if kinds.len() != 2 || !expr(kinds[1]) {
                return false;
            }
            let mut target = node.children[0];
            while let Some(n) = arena.get(target) {
                match n.kind {
                    NodeKind::Name => return true,
                    NodeKind::Index if n.children.len() == 2 => {}
                    NodeKind::Projection { .. } | NodeKind::TupleProjection { .. }
                        if n.children.len() == 1 => {}
                    _ => return false,
                }
                target = n.children[0];
            }
            false
        }
        NodeKind::While => {
            kinds.len() == 2
                && expr(kinds[0])
                && matches!(kinds[1], NodeKind::Block | NodeKind::Error)
        }
        NodeKind::ForIter { .. } => {
            kinds.len() == 3
                && matches!(kinds[0], NodeKind::Binder { .. })
                && matches!(kinds[1], NodeKind::Call)
                && matches!(kinds[2], NodeKind::Block | NodeKind::Error)
        }
        NodeKind::For { .. } => {
            kinds.len() == 4
                && matches!(kinds[0], NodeKind::Binder { .. })
                && expr(kinds[1])
                && expr(kinds[2])
                && matches!(kinds[3], NodeKind::Block | NodeKind::Error)
        }
        NodeKind::Loop { .. } => {
            kinds.len() == 1 && matches!(kinds[0], NodeKind::Block | NodeKind::Error)
        }
        NodeKind::If => {
            (kinds.len() == 2 || kinds.len() == 3)
                && expr(kinds[0])
                && matches!(kinds[1], NodeKind::Block | NodeKind::Error)
                && (kinds.len() == 2
                    || matches!(kinds[2], NodeKind::Block | NodeKind::If | NodeKind::Error))
        }
        NodeKind::Using | NodeKind::Unsafe { .. } => {
            kinds == [NodeKind::Block] || kinds == [NodeKind::Error]
        }
        NodeKind::Block => kinds.iter().all(|k| {
            matches!(
                k,
                NodeKind::Binding { .. }
                    | NodeKind::Unsafe { .. }
                    | NodeKind::DestructuringBinding { .. }
                    | NodeKind::FillNone
                    | NodeKind::Assignment
                    | NodeKind::CompoundAssignment(_)
                    | NodeKind::While
                    | NodeKind::ForIter { .. }
                    | NodeKind::For { .. }
                    | NodeKind::Loop { .. }
                    | NodeKind::Match { .. }
                    | NodeKind::Break
                    | NodeKind::Continue
                    | NodeKind::Return
                    | NodeKind::If
                    | NodeKind::Using
                    | NodeKind::Defer
                    | NodeKind::ExpressionStatement
                    | NodeKind::Error
            )
        }),
        NodeKind::Defer
        | NodeKind::ExpressionStatement
        | NodeKind::Group
        | NodeKind::Step { .. }
        | NodeKind::Prefix(_)
        | NodeKind::Try { .. }
        | NodeKind::Take { .. }
        | NodeKind::Change { .. }
        | NodeKind::Exists { .. }
        | NodeKind::NamedArgument { .. }
        | NodeKind::Interpolation
        | NodeKind::FormattedInterpolation(_) => kinds.len() == 1 && expr(kinds[0]),
        NodeKind::Conditional => kinds.len() == 3 && kinds.iter().all(|k| expr(*k)),
        NodeKind::Coalesce | NodeKind::Binary(_) => {
            kinds.len() == 2 && kinds.iter().all(|k| expr(*k))
        }
        NodeKind::Cast { .. } => kinds.len() == 2 && expr(kinds[0]) && ty(kinds[1]),
        NodeKind::Call => {
            !kinds.is_empty()
                && expr(kinds[0])
                && kinds[1..]
                    .iter()
                    .all(|k| expr(*k) || matches!(k, NodeKind::NamedArgument { .. }))
        }
        NodeKind::InterpolatedString => kinds.iter().all(|k| {
            matches!(
                k,
                NodeKind::StringText
                    | NodeKind::Interpolation
                    | NodeKind::FormattedInterpolation(_)
                    | NodeKind::Error
            )
        }),
        NodeKind::Error => true,
        _ => kinds.is_empty(),
    }
}

fn decode_string(spelling: &str) -> Result<String, LoweringError> {
    if let Some(raw) = spelling.strip_prefix('r') {
        let (hashes, body) = raw.split_once('"').ok_or(LoweringError::MalformedAst)?;
        return body
            .strip_suffix(hashes)
            .and_then(|s| s.strip_suffix('"'))
            .map(str::to_owned)
            .ok_or(LoweringError::MalformedAst);
    }
    let body = spelling
        .strip_prefix('$')
        .unwrap_or(spelling)
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or(LoweringError::MalformedAst)?;
    decode_text(body)
}

fn decode_text(text: &str) -> Result<String, LoweringError> {
    decode_literal_body(text, false)
}

fn integer_pattern_spelling(spelling: &str) -> bool {
    let (radix, digits) = if let Some(s) = spelling.strip_prefix("0x") {
        (16, s)
    } else if let Some(s) = spelling.strip_prefix("0b") {
        (2, s)
    } else if let Some(s) = spelling.strip_prefix("0o") {
        (8, s)
    } else {
        (10, spelling)
    };
    let mut previous = false;
    for byte in digits.bytes() {
        if byte == b'_' {
            if !previous {
                return false;
            }
            previous = false;
        } else {
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a' + 10),
                b'A'..=b'F' => u32::from(byte - b'A' + 10),
                _ => return false,
            };
            if digit >= radix {
                return false;
            }
            previous = true;
        }
    }
    previous
}

fn decode_character(spelling: &str) -> Result<char, LoweringError> {
    let body = spelling
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .ok_or(LoweringError::MalformedAst)?;
    let decoded = decode_literal_body(body, true)?;
    let mut scalars = decoded.chars();
    let scalar = scalars.next().ok_or(LoweringError::MalformedAst)?;
    if scalars.next().is_some() {
        return Err(LoweringError::MalformedAst);
    }
    Ok(scalar)
}

fn decode_literal_body(text: &str, character_literal: bool) -> Result<String, LoweringError> {
    let mut chars = text.chars().peekable();
    let mut output = String::new();
    while let Some(character) = chars.next() {
        let decoded = match character {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some('0') => '\0',
                Some(c @ ('\\' | '"' | '\'')) => c,
                Some('u') => {
                    if chars.next() != Some('{') {
                        return Err(LoweringError::MalformedAst);
                    }
                    let mut value = 0u32;
                    let mut digits = 0;
                    while chars.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                        digits += 1;
                        if digits > 6 {
                            return Err(LoweringError::MalformedAst);
                        }
                        value = value * 16
                            + chars
                                .next()
                                .and_then(|c| c.to_digit(16))
                                .ok_or(LoweringError::MalformedAst)?;
                    }
                    if digits == 0 || chars.next() != Some('}') {
                        return Err(LoweringError::MalformedAst);
                    }
                    char::from_u32(value).ok_or(LoweringError::MalformedAst)?
                }
                _ => return Err(LoweringError::MalformedAst),
            },
            c @ ('{' | '}') if !character_literal => {
                if chars.next() != Some(c) {
                    return Err(LoweringError::MalformedAst);
                }
                c
            }
            '\r' | '\n' => return Err(LoweringError::MalformedAst),
            '\'' if character_literal => return Err(LoweringError::MalformedAst),
            c => c,
        };
        output.push(decoded);
    }
    Ok(output)
}

// Validate punctuation certificates while admitting the scanner's whitespace
// and nested-comment trivia, without importing the lexer into semantic IR.
fn type_punctuation(text: &str, expected: &[&str]) -> bool {
    source_punctuation(text).is_some_and(|p| expected.contains(&p.as_str()))
}

fn source_punctuation(mut text: &str) -> Option<String> {
    let mut punctuation = String::new();
    while !text.is_empty() {
        text = text.trim_start();
        if text.is_empty() {
            break;
        }
        if text.starts_with("//") {
            text = text.find(['\n', '\r']).map_or("", |at| &text[at..]);
        } else if text.starts_with("/*") {
            let mut depth = 1usize;
            text = &text[2..];
            while depth > 0 {
                if text.starts_with("/*") {
                    depth += 1;
                    text = &text[2..];
                } else if text.starts_with("*/") {
                    depth -= 1;
                    text = &text[2..];
                } else {
                    let c = text.chars().next()?;
                    text = &text[c.len_utf8()..];
                }
            }
        } else {
            let c = text.chars().next().expect("nonempty text");
            if !matches!(
                c,
                '<' | '>'
                    | ','
                    | '?'
                    | '-'
                    | '+'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | ':'
                    | '='
                    | '{'
                    | '}'
                    | ';'
            ) {
                return None;
            }
            punctuation.push(c);
            text = &text[c.len_utf8()..];
        }
    }
    Some(punctuation)
}
