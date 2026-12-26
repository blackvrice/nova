//! P02 lexical name resolution. HIR identities and scopes remain immutable afterwards.
use nova_diagnostics::{Diagnostic, DiagnosticCode, Label, Severity};
use nova_hir::{HirId, HirKind, Module, PassingMode, Visibility};
use nova_source::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
mod captures;
pub use captures::Capture;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScopeId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefinitionKind {
    BuiltinPrint,
    BuiltinOutput,
    BuiltinArgs,
    Function(HirId),
    Struct(HirId),
    Interface(HirId),
    Enum(HirId),
    TypeAlias(HirId),
    GlobalConst(HirId),
    Parameter(HirId),
    Local(HirId),
}
#[derive(Debug, Eq, PartialEq)]
pub struct Definition {
    pub name: String,
    pub kind: DefinitionKind,
    pub span: Option<Span>,
    pub scope: ScopeId,
    /// Sequential bindings enter the scope after their entire declaration.
    pub visible_after: Option<Span>,
    /// True only for P04 local var declarations; parameters and let are Read.
    pub mutable: bool,
    pub constant: bool,
}
#[derive(Debug, Eq, PartialEq)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub types: BTreeMap<String, DefId>,
    pub failed_types: BTreeSet<String>,
    pub type_import_spans: BTreeMap<String, Span>,
    pub definitions: BTreeMap<String, DefId>,
    pub failed_imports: BTreeSet<String>,
    pub import_spans: BTreeMap<String, Span>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resolution {
    Definition(DefId),
    Error,
}
#[derive(Debug, Eq, PartialEq)]
pub struct Resolved {
    pub overloads: BTreeMap<usize, Vec<DefId>>,
    pub captures: BTreeMap<HirId, Vec<Capture>>,
    /// P29 component definition to its whole global initializer declaration.
    pub global_const_owners: BTreeMap<usize, HirId>,
    /// P22 canonical nominal owner and member namespace; methods never enter root value scopes.
    pub method_owners: BTreeMap<usize, DefId>,
    pub methods: BTreeMap<(usize, String), DefId>,
    pub initializers: BTreeMap<usize, DefId>,
    pub definitions: Vec<Definition>,
    pub scopes: Vec<Scope>,
    pub node_scopes: Vec<Option<ScopeId>>,
    pub declaration_ids: Vec<Option<DefId>>,
    pub references: Vec<Option<Resolution>>,
    pub diagnostics: Vec<Diagnostic>,
}
impl Resolved {
    // Imports bind the group, not just its first declaration. Individual
    // candidates are visibility-checked again at each call.
    fn import_visible(&self, module: &Module, id: HirId, site: Span) -> bool {
        if module.visible_from(id, site.file()) {
            return true;
        }
        self.declaration_ids[id.0]
            .and_then(|def| self.overloads.get(&def.0))
            .is_some_and(|group| {
                group.iter().any(|def| {
                    matches!(self.definitions[def.0].kind,DefinitionKind::Function(item)
                    if module.visible_from(item,site.file()))
                })
            })
    }

    /// Dump scope relationships, imported names, definitions, and references.
    pub fn dump_with_scopes(&self) -> String {
        let mut output = String::from("nova-resolve v1\n");
        for (index, scope) in self.scopes.iter().enumerate() {
            let _ = writeln!(output, "scope {index} parent {:?}", scope.parent);
            for (namespace, imports, bindings) in [
                ("value", &scope.import_spans, &scope.definitions),
                ("type", &scope.type_import_spans, &scope.types),
            ] {
                for name in imports.keys() {
                    if let Some(definition) = bindings.get(name) {
                        let _ = writeln!(
                            output,
                            "import {namespace} {name:?} scope {index} -> def {}",
                            definition.0
                        );
                    }
                }
            }
        }
        output.push_str(&self.dump());
        output
    }

    pub fn dump(&self) -> String {
        let mut output = String::new();
        for (index, definition) in self.definitions.iter().enumerate() {
            let _ = writeln!(
                output,
                "def {index} {:?} {:?} scope {}",
                definition.name, definition.kind, definition.scope.0
            );
            if definition.mutable {
                let _ = writeln!(output, "mutable def {index}");
            }
            if definition.constant {
                let _ = writeln!(output, "const def {index}");
            }
        }
        for (lambda, captures) in &self.captures {
            for capture in captures {
                let _ = writeln!(
                    output,
                    "lambda {} capture {:?} {:?} -> def {}",
                    lambda.0,
                    capture.mode,
                    self.definitions[capture.definition.0].name,
                    capture.definition.0
                );
            }
        }
        for (index, resolution) in self.references.iter().enumerate() {
            if let Some(resolution) = resolution {
                let _ = writeln!(output, "ref {index} {resolution:?}");
            }
        }
        output
    }
}

enum Work {
    Visit(HirId, ScopeId),
    Body(HirId, ScopeId),
    Declare(HirId, ScopeId),
    FinishLambda(HirId, ScopeId),
}

pub fn resolve(module: &Module) -> Resolved {
    let size = module.nodes().len();
    let mut result = Resolved {
        overloads: BTreeMap::new(),
        captures: BTreeMap::new(),
        global_const_owners: BTreeMap::new(),
        method_owners: BTreeMap::new(),
        methods: BTreeMap::new(),
        initializers: BTreeMap::new(),
        definitions: vec![],
        scopes: vec![Scope {
            parent: None,
            types: BTreeMap::new(),
            failed_types: BTreeSet::new(),
            type_import_spans: BTreeMap::new(),
            definitions: BTreeMap::new(),
            failed_imports: BTreeSet::new(),
            import_spans: BTreeMap::new(),
        }],
        node_scopes: vec![None; size],
        declaration_ids: vec![None; size],
        references: vec![None; size],
        diagnostics: vec![],
    };
    // Keep the historical first DefId even in modules that never print.
    let print = CorePrelude::define(&mut result, "print", DefinitionKind::BuiltinPrint);
    result.scopes[0].definitions.insert("print".into(), print);
    let scopes = module
        .units()
        .iter()
        .map(|unit| {
            let scope = new_scope(&mut result, ScopeId(0));
            result.node_scopes[unit.root.0] = Some(scope);
            scope
        })
        .collect::<Vec<_>>();
    let items = module.items().collect::<Vec<_>>();
    for &item in &items {
        let root_scope = scopes[module.owner(item).expect("file ownership")];
        if let HirKind::Function {
            name, name_span, ..
        } = module.nodes()[item.0].kind
        {
            declare(
                &mut result,
                root_scope,
                module.symbol(name).expect("lowered symbol exists"),
                DefinitionKind::Function(item),
                name_span,
                item,
            );
        } else if let HirKind::Struct {
            name, name_span, ..
        }
        | HirKind::Interface {
            name, name_span, ..
        }
        | HirKind::Enum { name, name_span }
        | HirKind::TypeAlias {
            name, name_span, ..
        } = module.nodes()[item.0].kind
        {
            let spelling = module.symbol(name).expect("struct name");
            if primitive_name(spelling) {
                result.diagnostics.push(diagnostic(
                    2002,
                    name_span,
                    "struct name conflicts with primitive type",
                    None,
                ));
            }
            declare(
                &mut result,
                root_scope,
                spelling,
                if matches!(module.nodes()[item.0].kind, HirKind::TypeAlias { .. }) {
                    DefinitionKind::TypeAlias(item)
                } else if matches!(module.nodes()[item.0].kind, HirKind::Enum { .. }) {
                    DefinitionKind::Enum(item)
                } else if matches!(module.nodes()[item.0].kind, HirKind::Interface { .. }) {
                    DefinitionKind::Interface(item)
                } else {
                    DefinitionKind::Struct(item)
                },
                name_span,
                item,
            );
        } else if let HirKind::Binding {
            name,
            name_span,
            constant: true,
            ..
        } = module.nodes()[item.0].kind
        {
            // P06 reserves print only for new global consts. P02 user functions
            // still shadow the prelude in the closer source root scope.
            if module.symbol(name) == Some("print")
                && !result.scopes[root_scope.0]
                    .definitions
                    .contains_key("print")
            {
                result.diagnostics.push(diagnostic(
                    2002,
                    name_span,
                    "global const print conflicts with builtin print",
                    None,
                ));
            }
            declare(
                &mut result,
                root_scope,
                module.symbol(name).expect("global symbol exists"),
                DefinitionKind::GlobalConst(item),
                name_span,
                item,
            );
            if let Some(def) = result.declaration_ids[item.0] {
                result.definitions[def.0].constant = true;
                result.global_const_owners.insert(def.0, item);
            }
        } else if matches!(
            module.nodes()[item.0].kind,
            HirKind::DestructuringBinding { constant: true, .. }
        ) {
            let mut work = vec![module.nodes()[item.0].children[0]];
            while let Some(pattern) = work.pop() {
                let node = &module.nodes()[pattern.0];
                result.node_scopes[pattern.0] = Some(root_scope);
                if let HirKind::Binder { name, name_span } = node.kind {
                    let spelling = module.symbol(name).expect("global binder");
                    if spelling == "print"
                        && !result.scopes[root_scope.0]
                            .definitions
                            .contains_key("print")
                    {
                        result.diagnostics.push(diagnostic(
                            2002,
                            name_span,
                            "global const print conflicts with builtin print",
                            None,
                        ));
                    }
                    declare(
                        &mut result,
                        root_scope,
                        spelling,
                        DefinitionKind::GlobalConst(pattern),
                        name_span,
                        pattern,
                    );
                    if let Some(def) = result.declaration_ids[pattern.0] {
                        result.definitions[def.0].constant = true;
                        result.global_const_owners.insert(def.0, item);
                    }
                }
                work.extend(node.children.iter().rev().copied());
            }
        }
    }
    let mut method_count = 0;
    for &owner in &items {
        if !matches!(module.nodes()[owner.0].kind, HirKind::Struct { .. }) {
            continue;
        }
        let Some(owner_def) = result.declaration_ids[owner.0] else {
            continue;
        };
        let scope = scopes[module.owner(owner).expect("struct owner")];
        let mut members = BTreeMap::new();
        for &member in &module.nodes()[owner.0].children {
            let (name, span, method) = match module.nodes()[member.0].kind {
                HirKind::Field {
                    name, name_span, ..
                } => (name, name_span, false),
                HirKind::Function {
                    name, name_span, ..
                } => (name, name_span, true),
                _ => continue,
            };
            let name = module.symbol(name).expect("member symbol");
            if let Some(&(previous, was_method)) = members.get(name) {
                let overload = method
                    && was_method
                    && !module.is_initializer(member)
                    && !module.is_destructor(member);
                if (method || was_method) && !overload {
                    result.diagnostics.push(diagnostic(
                        2002,
                        span,
                        "duplicate struct member",
                        Some(previous),
                    ));
                }
            } else {
                members.insert(name.to_owned(), (span, method));
            }
            if !method {
                continue;
            }
            method_count += 1;
            if method_count == 1025 {
                let mut error = diagnostic(8901, span, "P22 method limit exceeded", None);
                error
                    .notes
                    .push("maximum 1024 instance methods per bundle".into());
                result.diagnostics.push(error);
            }
            let def = DefId(result.definitions.len());
            result.definitions.push(Definition {
                name: name.into(),
                kind: DefinitionKind::Function(member),
                span: Some(span),
                scope,
                visible_after: None,
                mutable: false,
                constant: false,
            });
            result.declaration_ids[member.0] = Some(def);
            result.method_owners.insert(def.0, owner_def);
            if module.is_initializer(member) {
                result.initializers.entry(owner_def.0).or_insert(def);
            } else if !module.is_destructor(member) {
                let first = *result
                    .methods
                    .entry((owner_def.0, name.into()))
                    .or_insert(def);
                if first != def {
                    result
                        .overloads
                        .entry(first.0)
                        .or_insert_with(|| vec![first])
                        .push(def);
                }
            }
        }
    }
    // Capture direct declarations before any alias is inserted. Reexports do
    // not accidentally become eligible according to import processing order.
    let direct = scopes
        .iter()
        .map(|scope| result.scopes[scope.0].definitions.clone())
        .collect::<Vec<_>>();
    let direct_types = scopes
        .iter()
        .map(|s| result.scopes[s.0].types.clone())
        .collect::<Vec<_>>();
    for &item in &items {
        let node = &module.nodes()[item.0];
        let HirKind::Import {
            alias, alias_span, ..
        } = node.kind
        else {
            continue;
        };
        let owner = module.owner(item).expect("import owner");
        let scope = scopes[owner];
        result.node_scopes[item.0] = Some(scope);
        let path = module.import_path(item).expect("validated import path");
        let name = alias
            .and_then(|symbol| module.symbol(symbol))
            .unwrap_or(path[path.len() - 1]);
        let binding_span =
            alias_span.unwrap_or(module.nodes()[node.children.last().expect("path").0].span);
        if path.len() == 1 {
            continue;
        }
        let target_path = path[..path.len() - 1].join("::");
        let target = module.import_target(owner, &target_path);
        let definition =
            target.and_then(|target| direct[target].get(path[path.len() - 1]).copied());
        let type_definition =
            target.and_then(|t| direct_types[t].get(path[path.len() - 1]).copied());
        if let Some(type_def) = type_definition {
            let mut failures = vec![];
            for (def, type_namespace) in [(Some(type_def), true), (definition, false)] {
                let Some(def) = def else { continue };
                let d = &result.definitions[def.0];
                let id = match d.kind {
                    DefinitionKind::Struct(id)
                    | DefinitionKind::Interface(id)
                    | DefinitionKind::Enum(id)
                    | DefinitionKind::TypeAlias(id)
                    | DefinitionKind::Function(id) => id,
                    DefinitionKind::GlobalConst(_) => result.global_const_owners[&def.0],
                    _ => unreachable!(),
                };
                let s = &result.scopes[scope.0];
                let (bindings, failed, spans) = if type_namespace {
                    (&s.types, &s.failed_types, &s.type_import_spans)
                } else {
                    (&s.definitions, &s.failed_imports, &s.import_spans)
                };
                if let Some(previous) = bindings.get(name) {
                    failures.push(diagnostic(
                        2002,
                        binding_span,
                        "duplicate import binding",
                        spans
                            .get(name)
                            .copied()
                            .or(result.definitions[previous.0].span),
                    ));
                } else if failed.contains(name) {
                    failures.push(diagnostic(
                        2002,
                        binding_span,
                        "duplicate import binding",
                        spans.get(name).copied(),
                    ));
                } else if type_namespace && primitive_name(name)
                    || !type_namespace && name == "print" && d.constant
                {
                    failures.push(diagnostic(
                        2002,
                        binding_span,
                        "import conflicts with reserved binding",
                        d.span,
                    ));
                }
                if !result.import_visible(module, id, node.span) {
                    failures.push(diagnostic(
                        2004,
                        node.span,
                        if module.visibility(id) == Visibility::Private {
                            "import target is private"
                        } else {
                            "import target is internal to another package"
                        },
                        d.span,
                    ));
                }
            }
            let s = &mut result.scopes[scope.0];
            s.type_import_spans.insert(name.into(), binding_span);
            if definition.is_some() {
                s.import_spans.insert(name.into(), binding_span);
            }
            if failures.is_empty() {
                s.types.insert(name.into(), type_def);
                if let Some(def) = definition {
                    s.definitions.insert(name.into(), def);
                }
            } else {
                s.failed_types.insert(name.into());
                if definition.is_some() {
                    s.failed_imports.insert(name.into());
                }
                result.diagnostics.extend(failures);
            }
            continue;
        }
        if let Some(previous) = result.scopes[scope.0].definitions.get(name).copied() {
            let previous_span = result.scopes[scope.0]
                .import_spans
                .get(name)
                .copied()
                .or(result.definitions[previous.0].span);
            let (primary, secondary) = match previous_span {
                Some(previous)
                    if previous.file() == binding_span.file()
                        && previous.start() > binding_span.start() =>
                {
                    (previous, Some(binding_span))
                }
                _ => (binding_span, previous_span),
            };
            result.diagnostics.push(diagnostic(
                2002,
                primary,
                &format!("duplicate import binding {name}"),
                secondary,
            ));
            continue;
        }
        if result.scopes[scope.0].failed_imports.contains(name) {
            result.diagnostics.push(diagnostic(
                2002,
                binding_span,
                &format!("duplicate import binding {name}"),
                result.scopes[scope.0].import_spans.get(name).copied(),
            ));
            continue;
        }
        let reexport = target.is_some_and(|target| {
            module.nodes()[module.units()[target].root.0]
                .children
                .iter()
                .any(|&id| {
                    let HirKind::Import { alias, .. } = module.nodes()[id.0].kind else {
                        return false;
                    };
                    let imported = module.import_path(id).expect("import path");
                    alias
                        .and_then(|symbol| module.symbol(symbol))
                        .unwrap_or(imported[imported.len() - 1])
                        == path[path.len() - 1]
                })
        });
        let failure = if let Some(def) = definition {
            let declaration = &result.definitions[def.0];
            let id = match declaration.kind {
                DefinitionKind::Function(id) => id,
                DefinitionKind::GlobalConst(_) => result.global_const_owners[&def.0],
                _ => unreachable!("direct declaration"),
            };
            if !result.import_visible(module, id, node.span) {
                Some(diagnostic(
                    2004,
                    node.span,
                    if module.visibility(id) == Visibility::Private {
                        "import target is private"
                    } else {
                        "import target is internal to another package"
                    },
                    declaration.span,
                ))
            } else if name == "print" && declaration.constant {
                Some(diagnostic(
                    2002,
                    binding_span,
                    "const import print conflicts with builtin print",
                    declaration.span,
                ))
            } else {
                None
            }
        } else {
            Some(diagnostic(
                if reexport { 1102 } else { 2001 },
                node.span,
                if reexport {
                    "importing another import alias is not supported"
                } else {
                    "undefined module or direct import target"
                },
                None,
            ))
        };
        result.scopes[scope.0]
            .import_spans
            .insert(name.into(), binding_span);
        if let Some(failure) = failure {
            result.diagnostics.push(failure);
            let bindings = &mut result.scopes[scope.0];
            bindings.failed_imports.insert(name.into());
            // An unresolved target has no known namespace. Do not silently
            // substitute a builtin type for a missing explicit alias.
            if definition.is_none() && !bindings.types.contains_key(name) {
                bindings.failed_types.insert(name.into());
            }
        } else {
            result.scopes[scope.0]
                .definitions
                .insert(name.into(), definition.expect("valid import"));
        }
    }
    // Bind modules after item imports so conflicts are independent of source order.
    let mut namespaces = vec![BTreeMap::new(); scopes.len()];
    for &item in &items {
        let node = &module.nodes()[item.0];
        let HirKind::Import {
            alias, alias_span, ..
        } = node.kind
        else {
            continue;
        };
        let [segment] = node.children.as_slice() else {
            continue;
        };
        let owner = module.owner(item).expect("import owner");
        let path = module.import_path(item).unwrap()[0];
        let name = alias.and_then(|s| module.symbol(s)).unwrap_or(path);
        let span = alias_span.unwrap_or(module.nodes()[segment.0].span);
        let root = &result.scopes[scopes[owner].0];
        let previous = namespaces[owner]
            .insert(name, (module.import_target(owner, path), span))
            .map(|(_, s)| s)
            .or_else(|| {
                root.import_spans
                    .get(name)
                    .or(root.type_import_spans.get(name))
                    .copied()
            })
            .or_else(|| {
                root.definitions
                    .get(name)
                    .or(root.types.get(name))
                    .and_then(|d| result.definitions[d.0].span)
            });
        if previous.is_some() {
            result
                .diagnostics
                .push(diagnostic(2002, span, "duplicate module binding", previous));
        } else if module.import_target(owner, path).is_none() {
            result
                .diagnostics
                .push(diagnostic(2001, span, "unknown module", None));
        }
    }
    let mut prelude = CorePrelude::default();
    let constructor_heads = module
        .nodes()
        .iter()
        .filter(|n| n.kind == HirKind::Call)
        .filter_map(|n| n.children.first())
        .map(|id| id.0)
        .collect::<BTreeSet<_>>();
    for item in module.semantic_items() {
        let root_scope = scopes[module.owner(item).expect("file ownership")];
        let node = &module.nodes()[item.0];
        let mut pending;
        result.node_scopes[item.0] = Some(root_scope);
        if let HirKind::Function { parameters, .. } = node.kind {
            let function_scope = new_scope(&mut result, root_scope);
            for &parameter in &node.children[..parameters] {
                if let HirKind::Parameter {
                    name, name_span, ..
                }
                | HirKind::Receiver {
                    name, name_span, ..
                } = module.nodes()[parameter.0].kind
                {
                    declare(
                        &mut result,
                        function_scope,
                        module.symbol(name).expect("parameter symbol exists"),
                        DefinitionKind::Parameter(parameter),
                        name_span,
                        parameter,
                    );
                    if module.nodes()[parameter.0].kind.passing_mode() == PassingMode::Change {
                        let id = result.declaration_ids[parameter.0].expect("declared parameter");
                        result.definitions[id.0].mutable = true;
                    }
                    result.node_scopes[parameter.0] = Some(function_scope);
                }
            }
            pending = vec![Work::Body(
                *node.children.last().expect("function body exists"),
                function_scope,
            )];
            // P18 defaults use the declaration module, never parameter/caller scopes.
            pending.extend(node.children[..parameters].iter().rev().filter_map(|p| {
                module.nodes()[p.0]
                    .children
                    .get(1)
                    .map(|&value| Work::Visit(value, root_scope))
            }));
        } else if matches!(
            node.kind,
            HirKind::Binding { constant: true, .. }
                | HirKind::DestructuringBinding { constant: true, .. }
        ) {
            pending = node
                .children
                .iter()
                .rev()
                .map(|&id| Work::Visit(id, root_scope))
                .collect();
        } else {
            continue;
        }
        while let Some(work) = pending.pop() {
            let (id, scope, body) = match work {
                Work::FinishLambda(id, scope) => {
                    captures::discover(module, &mut result, id, scope);
                    continue;
                }
                Work::Declare(id, scope) => {
                    let declaration = &module.nodes()[id.0];
                    if let HirKind::DestructuringBinding {
                        mutable, constant, ..
                    } = declaration.kind
                    {
                        let mut work = vec![declaration.children[0]];
                        while let Some(pattern) = work.pop() {
                            let node = &module.nodes()[pattern.0];
                            result.node_scopes[pattern.0] = Some(scope);
                            if let HirKind::Binder { name, name_span } = node.kind {
                                declare(
                                    &mut result,
                                    scope,
                                    module.symbol(name).expect("binder symbol"),
                                    DefinitionKind::Local(pattern),
                                    name_span,
                                    pattern,
                                );
                                if let Some(def) = result.declaration_ids[pattern.0] {
                                    let definition = &mut result.definitions[def.0];
                                    definition.mutable = mutable;
                                    definition.constant = constant;
                                    definition.visible_after = Some(declaration.span);
                                }
                            }
                            work.extend(node.children.iter().rev().copied());
                        }
                        continue;
                    }
                    if let HirKind::Binding {
                        name,
                        name_span,
                        mutable,
                        constant,
                        ..
                    } = declaration.kind
                    {
                        declare(
                            &mut result,
                            scope,
                            module.symbol(name).expect("binding symbol exists"),
                            DefinitionKind::Local(id),
                            name_span,
                            id,
                        );
                        if let Some(def) = result.declaration_ids[id.0] {
                            let definition = &mut result.definitions[def.0];
                            definition.mutable = mutable;
                            definition.constant = constant;
                            definition.visible_after = Some(declaration.span);
                        }
                    }
                    continue;
                }
                Work::Visit(id, scope) => (id, scope, false),
                Work::Body(id, scope) => (id, scope, true),
            };
            let node = &module.nodes()[id.0];
            let scope = if node.kind == HirKind::Block && !body {
                new_scope(&mut result, scope)
            } else {
                scope
            };
            result.node_scopes[id.0] = Some(scope);
            match node.kind {
                HirKind::Lambda { captures, .. } => {
                    let inner = new_scope(&mut result, scope);
                    let (&body, header) = node.children.split_last().expect("lambda body");
                    for &parameter in &header[captures..] {
                        let param = &module.nodes()[parameter.0];
                        let HirKind::LambdaParameter {
                            name, name_span, ..
                        } = param.kind
                        else {
                            unreachable!()
                        };
                        declare(
                            &mut result,
                            inner,
                            module.symbol(name).unwrap(),
                            DefinitionKind::Parameter(parameter),
                            name_span,
                            parameter,
                        );
                        let def = result.declaration_ids[parameter.0].expect("lambda parameter");
                        result.definitions[def.0].mutable =
                            param.kind.passing_mode() == PassingMode::Change;
                        result.node_scopes[parameter.0] = Some(inner);
                    }
                    pending.push(Work::FinishLambda(id, inner));
                    pending.push(Work::Body(body, inner));
                    for &capture in header[..captures].iter().rev() {
                        pending.push(Work::Visit(capture, scope));
                    }
                }
                HirKind::ForIter { .. } | HirKind::For { .. } => {
                    let body_scope = new_scope(&mut result, scope);
                    let binder = node.children[0];
                    result.node_scopes[binder.0] = Some(body_scope);
                    if let HirKind::Binder { name, name_span } = module.nodes()[binder.0].kind {
                        declare(
                            &mut result,
                            body_scope,
                            module.symbol(name).expect("range binder"),
                            DefinitionKind::Local(binder),
                            name_span,
                            binder,
                        );
                    }
                    pending.push(Work::Body(
                        *node.children.last().expect("loop body"),
                        body_scope,
                    ));
                    if matches!(node.kind, HirKind::For { .. }) {
                        pending.push(Work::Visit(node.children[2], scope));
                    }
                    pending.push(Work::Visit(node.children[1], scope));
                }
                HirKind::Arm => {
                    let arm_scope = new_scope(&mut result, scope);
                    result.node_scopes[id.0] = Some(arm_scope);
                    let mut patterns = vec![node.children[0]];
                    while let Some(pattern) = patterns.pop() {
                        result.node_scopes[pattern.0] = Some(arm_scope);
                        if let HirKind::Binder { name, name_span } = module.nodes()[pattern.0].kind
                        {
                            declare(
                                &mut result,
                                arm_scope,
                                module.symbol(name).expect("binder symbol"),
                                DefinitionKind::Local(pattern),
                                name_span,
                                pattern,
                            );
                        }
                        patterns.extend(module.nodes()[pattern.0].children.iter().rev().copied());
                    }
                    pending.push(Work::Body(
                        *node.children.last().expect("arm body"),
                        arm_scope,
                    ));
                    if node.children.len() == 3 {
                        pending.push(Work::Visit(node.children[1], arm_scope));
                    }
                }
                HirKind::Name(name) | HirKind::Capture { name, .. } => {
                    if let Some(binding) = module.captured_local(id) {
                        result.references[id.0] = Some(match result.declaration_ids[binding.0] {
                            Some(def) => Resolution::Definition(def),
                            None => {
                                result.diagnostics.push(diagnostic(
                                    4202,
                                    node.span,
                                    "captured binding is outside its scope",
                                    Some(module.nodes()[binding.0].span),
                                ));
                                Resolution::Error
                            }
                        });
                        continue;
                    }
                    let spelling = module.symbol(name).expect("reference symbol exists");
                    if let Some((prefix, member)) = spelling.split_once("::") {
                        let owner = module.owner(item).expect("file ownership");
                        let target = namespaces[owner]
                            .get(prefix)
                            .and_then(|&(target, _)| target);
                        let def = target.and_then(|t| direct[t].get(member)).copied();
                        result.references[id.0] = Some(if let Some(def) = def {
                            let decl = &result.definitions[def.0];
                            let source = match decl.kind {
                                DefinitionKind::Function(f) => f,
                                DefinitionKind::GlobalConst(_) => {
                                    result.global_const_owners[&def.0]
                                }
                                _ => unreachable!("direct value"),
                            };
                            if result.import_visible(module, source, node.span) {
                                Resolution::Definition(def)
                            } else {
                                result.diagnostics.push(diagnostic(
                                    2004,
                                    node.span,
                                    "module member is not accessible",
                                    decl.span,
                                ));
                                Resolution::Error
                            }
                        } else {
                            result.diagnostics.push(diagnostic(
                                2001,
                                node.span,
                                "unknown module member",
                                None,
                            ));
                            Resolution::Error
                        });
                        continue;
                    }
                    let mut current = Some(scope);
                    let mut found = None;
                    // Scope zero is the shared prelude, never a lexical or explicit binding.
                    while let Some(at) = current {
                        if at == ScopeId(0) {
                            current = None;
                            break;
                        }
                        let bindings = &result.scopes[at.0];
                        if let Some(&def) = bindings.definitions.get(spelling) {
                            found = Some(def);
                            break;
                        }
                        if bindings.failed_imports.contains(spelling) {
                            break;
                        }
                        current = bindings.parent;
                    }
                    if current.is_none() {
                        let root = &result.scopes[root_scope.0];
                        if root.failed_types.contains(spelling) {
                            current = Some(root_scope);
                        } else if constructor_heads.contains(&id.0) && spelling != "print" {
                            // Preserve P02 print's established value binding.
                            found = root.types.get(spelling).copied();
                        }
                        if current.is_none() && found.is_none() {
                            let edition_02 = module.units()
                                [module.owner(item).expect("file ownership")]
                            .edition_02;
                            found = prelude.lookup(&mut result, spelling, edition_02);
                        }
                    }
                    result.references[id.0] = Some(if let Some(def) = found {
                        Resolution::Definition(def)
                    } else {
                        if !current.is_some_and(|scope| {
                            result.scopes[scope.0].failed_imports.contains(spelling)
                                || result.scopes[scope.0].failed_types.contains(spelling)
                        }) {
                            let mut error = diagnostic(
                                if matches!(spelling, "Option" | "Result")
                                    && !result.scopes[root_scope.0].types.contains_key(spelling)
                                {
                                    2101
                                } else {
                                    2001
                                },
                                node.span,
                                &format!("undefined name {spelling}"),
                                None,
                            );
                            if result.diagnostics.len() < 64
                                && error.code == DiagnosticCode::new(2001).unwrap()
                            {
                                if let Some((word, def)) = nearby_name(&result, scope, spelling) {
                                    if let Some(span) = result.definitions[def.0].span {
                                        error.secondary.push(Label {
                                            span,
                                            message: format!("{word} declared here"),
                                        });
                                    }
                                    error.suggestions.push(nova_diagnostics::Suggestion {
                                        span: node.span,
                                        message: format!("did you mean {word}?"),
                                        replacement: word,
                                        applicability:
                                            nova_diagnostics::Applicability::MaybeIncorrect,
                                    });
                                }
                            }
                            result.diagnostics.push(error);
                        }
                        Resolution::Error
                    });
                }
                HirKind::Binding { .. } | HirKind::DestructuringBinding { .. } => {
                    pending.push(Work::Declare(id, scope));
                    // Initializer is resolved before declaration, including shadowing initializers.
                    if let Some(&value) = node.children.last() {
                        pending.push(Work::Visit(value, scope));
                    }
                }
                _ => {
                    for &child in node.children.iter().rev() {
                        pending.push(Work::Visit(child, scope));
                    }
                }
            }
        }
    }
    result
}

// A single Unicode scalar insertion, deletion, substitution or adjacent swap.
// Avoid allocating a distance matrix for malformed or adversarial source.
fn one_edit(a: &[char], b: &[char]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[i..], &b[i..]);
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Greater => &a[1..] == b,
        std::cmp::Ordering::Less => a == &b[1..],
        std::cmp::Ordering::Equal => {
            !a.is_empty()
                && (a[1..] == b[1..]
                    || (a.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]))
        }
    }
}

/// Lazily intern core values per compilation. Output names are selected
/// per source unit and must not enter the shared scope of older editions.
#[derive(Default)]
struct CorePrelude {
    outputs: BTreeMap<String, DefId>,
}
impl CorePrelude {
    fn define(result: &mut Resolved, name: &str, kind: DefinitionKind) -> DefId {
        let id = DefId(result.definitions.len());
        result.definitions.push(Definition {
            name: name.into(),
            kind,
            span: None,
            scope: ScopeId(0),
            visible_after: None,
            mutable: false,
            constant: false,
        });
        id
    }
    fn lookup(&mut self, result: &mut Resolved, name: &str, edition_02: bool) -> Option<DefId> {
        match name {
            "print" | "println" | "eprint" | "eprintln" | "flush" | "panicMessage" | "assert"
            | "panic"
                if edition_02 =>
            {
                if let Some(&def) = self.outputs.get(name) {
                    return Some(def);
                }
                let def = Self::define(result, name, DefinitionKind::BuiltinOutput);
                self.outputs.insert(name.into(), def);
                Some(def)
            }
            "print" => result.scopes[0].definitions.get(name).copied(),
            "args" => {
                if let Some(&def) = result.scopes[0].definitions.get(name) {
                    return Some(def);
                }
                let def = Self::define(result, name, DefinitionKind::BuiltinArgs);
                result.scopes[0].definitions.insert(name.into(), def);
                Some(def)
            }
            _ => None,
        }
    }
}

fn nearby_name(resolved: &Resolved, scope: ScopeId, spelling: &str) -> Option<(String, DefId)> {
    if !(3..=256).contains(&spelling.len()) {
        return None;
    }
    let target = spelling.chars().collect::<Vec<_>>();
    if !(3..=64).contains(&target.len()) {
        return None;
    }
    let mut remaining = 512usize;
    let mut current = Some(scope);
    let mut best = None;
    let mut seen = BTreeSet::new();
    while let Some(id) = current {
        let level = &resolved.scopes[id.0];
        for (name, def) in &level.definitions {
            remaining = remaining.checked_sub(1)?;
            if name.len() > 260 || !seen.insert(name.as_str()) {
                continue;
            }
            let candidate = name.chars().collect::<Vec<_>>();
            if one_edit(&target, &candidate) {
                if best.is_some() {
                    return None;
                }
                best = Some((name.to_owned(), *def));
            }
        }
        current = level.parent;
    }
    best
}

fn new_scope(result: &mut Resolved, parent: ScopeId) -> ScopeId {
    let id = ScopeId(result.scopes.len());
    result.scopes.push(Scope {
        parent: Some(parent),
        types: BTreeMap::new(),
        failed_types: BTreeSet::new(),
        type_import_spans: BTreeMap::new(),
        definitions: BTreeMap::new(),
        failed_imports: BTreeSet::new(),
        import_spans: BTreeMap::new(),
    });
    id
}
fn declare(
    result: &mut Resolved,
    scope: ScopeId,
    name: &str,
    kind: DefinitionKind,
    span: Span,
    node: HirId,
) {
    let id = DefId(result.definitions.len());
    let bindings = if matches!(
        kind,
        DefinitionKind::Struct(_)
            | DefinitionKind::Interface(_)
            | DefinitionKind::Enum(_)
            | DefinitionKind::TypeAlias(_)
    ) {
        &mut result.scopes[scope.0].types
    } else {
        &mut result.scopes[scope.0].definitions
    };
    if let Some(&previous) = bindings.get(name).filter(|p| {
        name != "main"
            && matches!(kind, DefinitionKind::Function(_))
            && matches!(result.definitions[p.0].kind, DefinitionKind::Function(_))
    }) {
        result
            .overloads
            .entry(previous.0)
            .or_insert_with(|| vec![previous])
            .push(id);
    } else if let Some(previous) = bindings.get(name) {
        let previous = &result.definitions[previous.0];
        result.diagnostics.push(diagnostic(
            2002,
            span,
            &format!("duplicate definition {name}"),
            previous.span,
        ));
    } else {
        bindings.insert(name.into(), id);
    }
    result.definitions.push(Definition {
        name: name.into(),
        kind,
        span: Some(span),
        scope,
        visible_after: None,
        mutable: false,
        constant: false,
    });
    result.declaration_ids[node.0] = Some(id);
}
fn diagnostic(code: u16, span: Span, message: &str, secondary: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: DiagnosticCode::new(code).expect("approved name codes"),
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
                message: "previous definition".into(),
            })
            .collect(),
        notes: vec![],
        suggestions: vec![],
    }
}

pub fn primitive_name(name: &str) -> bool {
    matches!(
        name,
        "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "float32"
            | "float64"
            | "bool"
            | "char"
            | "string"
            | "void"
            | "int"
            | "uint"
            | "byte"
            | "float"
            | "double"
            | "never"
    )
}
