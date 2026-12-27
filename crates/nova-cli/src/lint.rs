//! Lints run after compiler validation. Only edits with independent name
//! resolution and frontend checks are eligible for writing.
use crate::{frontend_unit_with_dump, render, Failure, FrontendFailure};
use nova_diagnostics::{
    Applicability, Diagnostic, DiagnosticCode, Label, RenderFormat, Severity, Suggestion,
};
use nova_hir::{HirKind, Module};
use nova_resolve::{DefinitionKind, Resolution};
use nova_source::{SourceDatabase, Span};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Rule {
    UnreachableCode,
    RedundantClone,
    UnnecessaryVar,
    UnusedResult,
    UnusedReturn,
    UnusedLocal,
    UnusedImport,
    Shadow,
}

impl Rule {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "unreachable-code" => Some(Self::UnreachableCode),
            "redundant-clone" => Some(Self::RedundantClone),
            "unnecessary-var" => Some(Self::UnnecessaryVar),
            "unused-result" => Some(Self::UnusedResult),
            "unused-return" => Some(Self::UnusedReturn),
            "unused-local" => Some(Self::UnusedLocal),
            "unused-import" => Some(Self::UnusedImport),
            "shadow" => Some(Self::Shadow),
            _ => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::UnreachableCode => "unreachable-code",
            Self::RedundantClone => "redundant-clone",
            Self::UnnecessaryVar => "unnecessary-var",
            Self::UnusedResult => "unused-result",
            Self::UnusedReturn => "unused-return",
            Self::UnusedLocal => "unused-local",
            Self::UnusedImport => "unused-import",
            Self::Shadow => "shadow",
        }
    }
}

#[derive(Clone, Copy)]
enum Level {
    Allow,
    Warn,
    Deny,
}

struct Override {
    scope: Option<String>,
    rule: Option<Rule>,
    level: Level,
}

#[derive(Default)]
pub(super) struct Policy(Vec<Override>);

impl Policy {
    pub(super) fn add(&mut self, flag: &str, selector: &str) -> Result<(), String> {
        let level = match flag {
            "--allow" => Level::Allow,
            "--warn" => Level::Warn,
            "--deny" => Level::Deny,
            _ => unreachable!("lint policy flag"),
        };
        let (scope, rule) = selector
            .rsplit_once("::")
            .map_or((None, selector), |(scope, rule)| {
                (Some(scope.to_owned()), rule)
            });
        if scope.as_deref() == Some("") {
            return Err("lint selector has an empty module".into());
        }
        let rule = if rule == "all" {
            None
        } else {
            Some(Rule::parse(rule).ok_or_else(|| format!("unknown lint rule: {rule}"))?)
        };
        self.0.push(Override { scope, rule, level });
        Ok(())
    }

    fn severity(&self, scope: &str, rule: Rule) -> Option<Severity> {
        let level = self
            .0
            .iter()
            .filter(|entry| {
                entry
                    .scope
                    .as_deref()
                    .map_or(true, |module| module == scope)
                    && entry.rule.map_or(true, |candidate| candidate == rule)
            })
            .max_by_key(|entry| (entry.scope.is_some(), entry.rule.is_some()))
            .map_or(
                if rule == Rule::Shadow {
                    Level::Allow
                } else {
                    Level::Warn
                },
                |entry| entry.level,
            );
        match level {
            Level::Allow => None,
            Level::Warn => Some(Severity::Warning),
            Level::Deny => Some(Severity::Error),
        }
    }
}

fn diagnostic(rule: Rule, span: Span, severity: Severity, message: String) -> Diagnostic {
    Diagnostic {
        code: DiagnosticCode::new(8302).expect("lint diagnostic"),
        severity,
        primary: Label {
            span,
            message: rule.id().into(),
        },
        message: format!("[{}] {message}", rule.id()),
        secondary: vec![],
        notes: vec![],
        suggestions: vec![],
    }
}

// Match compiler-recognized value clones only. A user method named clone
// may have observable effects, and a named receiver may need its own owner.
fn clone_receiver(
    hir: &Module,
    checked: &nova_typecheck::Checked,
    id: nova_hir::HirId,
) -> Option<nova_hir::HirId> {
    use nova_typecheck::{ArrayMethod, PrimitiveMethod};
    let call = &hir.nodes()[id.0];
    if call.kind != HirKind::Call {
        return None;
    }
    let head = call.children[0];
    if checked.array_methods[head.0] != Some(ArrayMethod::Clone)
        && !matches!(
            checked.primitive_methods.get(&head),
            Some(PrimitiveMethod::StringClone | PrimitiveMethod::BuilderClone)
        )
    {
        return None;
    }
    hir.nodes()[head.0]
        .children
        .first()
        .map(|&receiver| hir.ungroup(receiver))
}

// Only built-ins known to yield owned temporaries. A similarly named user
// method can return a different type or have a different ownership contract.
fn is_owned_temporary(
    hir: &Module,
    checked: &nova_typecheck::Checked,
    id: nova_hir::HirId,
) -> bool {
    use nova_typecheck::{ArrayMethod, PrimitiveMethod};
    let node = &hir.nodes()[id.0];
    match node.kind {
        HirKind::String(_) | HirKind::InterpolatedString | HirKind::Array => true,
        HirKind::Call => {
            let head = node.children[0];
            matches!(
                checked.array_methods[head.0],
                Some(
                    ArrayMethod::Clone
                        | ArrayMethod::Filter
                        | ArrayMethod::Map
                        | ArrayMethod::Zip
                        | ArrayMethod::Enumerate
                )
            ) || matches!(
                checked.primitive_methods.get(&head),
                Some(
                    PrimitiveMethod::StringClone
                        | PrimitiveMethod::BuilderClone
                        | PrimitiveMethod::BuilderNew
                        | PrimitiveMethod::BuilderText
                        | PrimitiveMethod::ToBuilder
                        | PrimitiveMethod::ToUtf8
                        | PrimitiveMethod::Split
                        | PrimitiveMethod::Lines
                        | PrimitiveMethod::Chars
                )
            )
        }
        _ => false,
    }
}

fn typed_diagnostics(
    hir: &Module,
    checked: &nova_typecheck::Checked,
    policy: &Policy,
) -> Vec<Diagnostic> {
    use nova_types::{SumFamily, Type};
    let root = &hir.units()[0].package;
    let modules: BTreeMap<_, _> = hir
        .units()
        .iter()
        .filter(|u| &u.package == root)
        .map(|u| (u.file, &u.path))
        .collect();
    // Generic instantiations may share the same source call. Prefer the Result warning.
    let mut calls = BTreeMap::new();
    for statement in hir.nodes() {
        if statement.kind != HirKind::ExpressionStatement {
            continue;
        }
        let mut id = statement.children[0];
        while hir.nodes()[id.0].kind == HirKind::Group {
            id = hir.nodes()[id.0].children[0];
        }
        let call = &hir.nodes()[id.0];
        if call.kind != HirKind::Call {
            continue;
        }
        let span = call.span;
        if !modules.contains_key(&span.file()) {
            continue;
        }
        let result = match checked.types.get(checked.type_table[id.0]) {
            None | Some(Type::Error | Type::Unit) => continue,
            Some(Type::Enum(e)) => checked
                .sums
                .get(&e)
                .is_some_and(|s| s.family == SumFamily::Result),
            _ => false,
        };
        calls
            .entry((span.file(), span.start(), span.end()))
            .or_insert((span, false))
            .1 |= result;
    }
    let mut diagnostics = Vec::new();
    let mut clones = BTreeSet::new();
    for (index, node) in hir.nodes().iter().enumerate() {
        let Some(receiver) = clone_receiver(hir, checked, nova_hir::HirId(index)) else {
            continue;
        };
        if !is_owned_temporary(hir, checked, receiver) {
            continue;
        }
        let span = node.span;
        let Some(module) = modules.get(&span.file()) else {
            continue;
        };
        if clones.insert((span.file(), span.start(), span.end())) {
            if let Some(severity) = policy.severity(module, Rule::RedundantClone) {
                diagnostics.push(diagnostic(
                    Rule::RedundantClone,
                    span,
                    severity,
                    "this temporary already provides an independent value".into(),
                ));
            }
        }
    }
    let mut exits = BTreeSet::new();
    for id in &checked.unreachable_starts {
        let span = hir.nodes()[id.0].span;
        let Some(module) = modules.get(&span.file()) else {
            continue;
        };
        if exits.insert((span.file(), span.start())) {
            if let Some(severity) = policy.severity(module, Rule::UnreachableCode) {
                diagnostics.push(diagnostic(
                    Rule::UnreachableCode,
                    span,
                    severity,
                    "statement cannot be reached after the preceding control flow exits".into(),
                ));
            }
        }
    }
    diagnostics.extend(calls.into_values().filter_map(|(span, result)| {
        let (rule, message) = if result {
            (
                Rule::UnusedResult,
                "Result is ignored; handle the error or bind the value explicitly",
            )
        } else {
            (
                Rule::UnusedReturn,
                "return value is ignored; use an explicit binding to discard it",
            )
        };
        let severity = policy.severity(modules[&span.file()], rule)?;
        Some(diagnostic(rule, span, severity, message.into()))
    }));
    diagnostics
}

fn collect(
    sources: &SourceDatabase,
    hir: &Module,
    policy: &Policy,
    format: RenderFormat,
) -> Result<Vec<Diagnostic>, Failure> {
    let mut diagnostics = vec![];
    let mut mutability = BTreeMap::new();
    match frontend_unit_with_dump(hir.clone(), None, |module, checked| {
        for (index, node) in module.nodes().iter().enumerate() {
            if let HirKind::Binding {
                mutable: true,
                name_span,
                ..
            } = node.kind
            {
                *mutability
                    .entry((name_span.file(), name_span.start()))
                    .or_insert(false) |= checked.mutable_uses.contains(&nova_hir::HirId(index));
            }
        }
        diagnostics = typed_diagnostics(module, checked, policy)
    }) {
        Ok(_) => {}
        Err(FrontendFailure::Diagnostics(errors)) => {
            return Err((1, render(sources, &errors, format)?))
        }
        Err(FrontendFailure::Other(error)) => return Err(error),
    }
    let resolved = nova_resolve::resolve(hir);
    let root_package = &hir.units()[0].package;
    let modules: BTreeMap<_, _> = hir
        .units()
        .iter()
        .filter(|u| &u.package == root_package)
        .map(|u| (u.file, u))
        .collect();
    for entry in &policy.0 {
        if let Some(scope) = &entry.scope {
            if !modules.values().any(|unit| &unit.path == scope) {
                return Err((2, format!("unknown lint module: {scope}")));
            }
        }
    }
    let mut names: BTreeMap<_, BTreeSet<&str>> = BTreeMap::new();
    let mut value_uses = BTreeSet::new();
    for (index, node) in hir.nodes().iter().enumerate() {
        let symbol = match node.kind {
            HirKind::Name(name)
            | HirKind::TypeName(name)
            | HirKind::InterfaceName(name)
            | HirKind::GenericType { name, .. }
            | HirKind::Capture { name, .. }
            | HirKind::PatternStruct { name, .. }
            | HirKind::VariantPath { owner: name, .. }
            | HirKind::PatternVariant { owner: name, .. } => name,
            _ => continue,
        };
        if let Some(name) = hir.symbol(symbol) {
            names.entry(node.span.file()).or_default().insert(name);
            if let Some(Resolution::Definition(def)) = resolved.references[index] {
                value_uses.insert((node.span.file(), name, def.0));
            }
        }
    }
    let mut occupied: BTreeMap<_, BTreeSet<String>> = names
        .iter()
        .map(|(&file, names)| (file, names.iter().map(|name| (*name).to_owned()).collect()))
        .collect();
    for def in &resolved.definitions {
        if let Some(span) = def.span {
            occupied
                .entry(span.file())
                .or_default()
                .insert(def.name.clone());
        }
    }
    let used: BTreeSet<_> = resolved
        .references
        .iter()
        .filter_map(|usage| match usage {
            Some(Resolution::Definition(id)) => Some(id.0),
            _ => None,
        })
        .collect();
    for (index, def) in resolved.definitions.iter().enumerate() {
        let (DefinitionKind::Local(id), Some(span)) = (def.kind, def.span) else {
            continue;
        };
        let Some(unit) = modules.get(&span.file()) else {
            continue;
        };
        if !matches!(hir.nodes()[id.0].kind, HirKind::Binding { .. }) || def.name.starts_with('_') {
            continue;
        }
        if def.mutable
            && used.contains(&index)
            && mutability.get(&(span.file(), span.start())) == Some(&false)
        {
            if let Some(severity) = policy.severity(&unit.path, Rule::UnnecessaryVar) {
                diagnostics.push(diagnostic(
                    Rule::UnnecessaryVar,
                    span,
                    severity,
                    format!("{} does not require mutation, use let", def.name),
                ));
            }
        }
        if let Some(severity) = policy
            .severity(&unit.path, Rule::UnusedLocal)
            .filter(|_| !used.contains(&index))
        {
            let mut warning = diagnostic(
                Rule::UnusedLocal,
                span,
                severity,
                format!("local binding {} is unused", def.name),
            );
            let replacement = format!("_{}", def.name);
            if occupied
                .entry(span.file())
                .or_default()
                .insert(replacement.clone())
            {
                warning.suggestions.push(Suggestion {
                    span,
                    message: "prefix the unused name with an underscore".into(),
                    replacement,
                    applicability: Applicability::MachineApplicable,
                });
            }
            diagnostics.push(warning);
        }
        if let Some(severity) = policy.severity(&unit.path, Rule::Shadow) {
            let mut enclosing = resolved.scopes[def.scope.0].parent;
            while let Some(scope) = enclosing {
                let scope = &resolved.scopes[scope.0];
                if let Some(previous) = scope.definitions.get(&def.name) {
                    let mut warning = diagnostic(
                        Rule::Shadow,
                        span,
                        severity,
                        format!("{} shadows an enclosing binding", def.name),
                    );
                    if let Some(span) = resolved.definitions[previous.0].span {
                        warning.secondary.push(Label {
                            span,
                            message: "enclosing binding".into(),
                        });
                    }
                    diagnostics.push(warning);
                    break;
                }
                enclosing = scope.parent;
            }
        }
    }
    for unit in modules.values() {
        let Some(severity) = policy.severity(&unit.path, Rule::UnusedImport) else {
            continue;
        };
        let scope = resolved.node_scopes[unit.root.0].expect("module scope");
        let scope = &resolved.scopes[scope.0];
        let imports = scope
            .import_spans
            .iter()
            .chain(&scope.type_import_spans)
            .collect::<BTreeMap<_, _>>();
        for (name, &span) in imports {
            let referenced = if scope.type_import_spans.contains_key(name) {
                names
                    .get(&unit.file)
                    .is_some_and(|names| names.contains(name.as_str()))
            } else {
                scope
                    .definitions
                    .get(name)
                    .is_some_and(|id| value_uses.contains(&(unit.file, name.as_str(), id.0)))
            };
            if !name.starts_with('_') && !referenced {
                diagnostics.push(diagnostic(
                    Rule::UnusedImport,
                    span,
                    severity,
                    format!("import {name} is unused"),
                ));
            }
        }
    }
    diagnostics.sort_by_key(|d| {
        (
            d.primary.span.file(),
            d.primary.span.start(),
            d.primary.message.clone(),
        )
    });
    Ok(diagnostics)
}

pub(super) struct Fix<'a> {
    pub dry_run: bool,
    pub migrate: bool,
    pub include_modules: bool,
    pub fixing: bool,
    pub source: &'a Path,
    pub source_root: Option<&'a Path>,
    pub graph: Option<&'a nova_driver::package::Graph>,
}

struct EditPlan {
    replacement: String,
    migrated_calls: BTreeSet<usize>,
}

impl Fix<'_> {
    fn plan(
        &self,
        sources: &SourceDatabase,
        hir: &Module,
        diagnostics: &[Diagnostic],
        unit: &nova_hir::ModuleUnit,
        print_sites: &[Span],
    ) -> Result<Option<EditPlan>, Failure> {
        let entry = unit.file;
        let original = sources
            .file(entry)
            .map_err(|e| (101, e.to_string()))?
            .text();
        let mut changes: Vec<_> = diagnostics
            .iter()
            .flat_map(|d| &d.suggestions)
            .filter(|s| {
                s.applicability == Applicability::MachineApplicable && s.span.file() == entry
            })
            .map(|s| (s.span.start(), s.span.end(), s.replacement.clone()))
            .collect();
        if self.migrate {
            if !unit.edition_02 {
                let tokens = nova_lexer::lex_v02(sources, entry)
                    .map_err(|e| (1, e.to_string()))?
                    .tokens;
                for pair in tokens.windows(2) {
                    if pair[0].kind == pair[1].kind
                        && matches!(
                            pair[0].kind,
                            nova_syntax::TokenKind::Symbol(
                                nova_syntax::Symbol::Plus | nova_syntax::Symbol::Minus
                            )
                        )
                    {
                        let at = pair[0].span.end();
                        changes.push((at, at, " ".into()));
                    }
                }
                changes.extend(
                    print_sites
                        .iter()
                        .map(|span| (span.start(), span.end(), "println".into())),
                );
                let at = original.len() - original.trim_start_matches('\u{feff}').len();
                let newline = if original.contains("\r\n") {
                    "\r\n"
                } else {
                    "\n"
                };
                changes.push((at, at, format!("// nova: 0.2{newline}")));
            }
        } else if self.fixing {
            for d in diagnostics
                .iter()
                .filter(|d| d.primary.span.file() == entry)
            {
                let at = d.primary.span.start();
                for node in hir
                    .nodes()
                    .iter()
                    .filter(|n| n.span.file() == entry && n.span.start() <= at && at < n.span.end())
                {
                    let start = node.span.start();
                    match node.kind {
                        HirKind::Import { keyword, .. }
                            if d.primary.message == "unused-import" && start == keyword.start() =>
                        {
                            let line_start = original[..start].rfind('\n').map_or(0, |n| n + 1);
                            let end = original[start..]
                                .find('\n')
                                .map_or(original.len(), |n| start + n + 1);
                            let text = &original[start..end];
                            if original[line_start..start].trim().is_empty()
                                && !text.contains('/')
                                && !text.contains(';')
                                && !text.contains(',')
                                && node.span.end() <= end
                                && original[node.span.end()..end].trim().is_empty()
                            {
                                changes.push((line_start, end, String::new()));
                            }
                        }
                        HirKind::Binding {
                            mutable: true,
                            name_span,
                            ..
                        } if d.primary.message == "unused-local"
                            && name_span == d.primary.span
                            && original[start..].starts_with("var ") =>
                        {
                            changes.push((start, start + 3, "let".into()));
                        }
                        _ => {}
                    }
                }
            }
        }
        if changes.is_empty() {
            return Ok(None);
        }
        changes.sort();
        changes.dedup();
        let mut replacement = String::with_capacity(original.len());
        let mut migrated_calls = BTreeSet::new();
        let mut cursor = 0;
        for (start, end, text) in changes {
            if start < cursor {
                return Err((1, "overlapping edits; source preserved".into()));
            }
            replacement.push_str(&original[cursor..start]);
            if self.migrate && text == "println" {
                migrated_calls.insert(replacement.len());
            }
            replacement.push_str(&text);
            cursor = end;
        }
        replacement.push_str(&original[cursor..]);
        Ok(Some(EditPlan {
            replacement,
            migrated_calls,
        }))
    }

    fn apply(
        &self,
        sources: &SourceDatabase,
        hir: &Module,
        diagnostics: &[Diagnostic],
        format: RenderFormat,
        policy: &Policy,
    ) -> Result<Option<(SourceDatabase, Vec<Diagnostic>)>, Failure> {
        let absolute = self.source.canonicalize().map_err(|e| (3, e.to_string()))?;
        // Resolve the graph once, even when migrating many source files.
        let mut sites = BTreeMap::new();
        if self.migrate {
            let resolved = nova_resolve::resolve(hir);
            for (i, node) in hir.nodes().iter().enumerate() {
                if !matches!(node.kind, HirKind::Name(_)) {
                    continue;
                }
                if let Some(Resolution::Definition(def)) = resolved.references[i] {
                    if resolved.definitions[def.0].kind == DefinitionKind::BuiltinPrint {
                        sites
                            .entry(node.span.file())
                            .or_insert_with(Vec::new)
                            .push(node.span);
                    }
                }
            }
        }
        let mut edits = BTreeMap::new();
        for (index, unit) in hir.units().iter().enumerate() {
            if index != 0 && (!self.include_modules || unit.package != hir.units()[0].package) {
                continue;
            }
            let file = sources.file(unit.file).map_err(|e| (101, e.to_string()))?;
            let path = if index == 0 {
                absolute.as_path()
            } else {
                file.path()
            };
            if let Some(graph) = self.graph {
                if !path.starts_with(&graph.packages[&graph.root].root) {
                    return Err((1, "refusing to edit outside the root package".into()));
                }
            }
            let calls = sites.get(&unit.file).map_or(&[][..], Vec::as_slice);
            let suggestions = if self.migrate { &[][..] } else { diagnostics };
            if let Some(plan) = self.plan(sources, hir, suggestions, unit, calls)? {
                edits.insert(path.to_owned(), (file.text(), plan));
            }
        }
        if edits.is_empty() {
            return Ok(None);
        }
        let overlays = edits
            .iter()
            .map(|(path, (_, plan))| (path.clone(), plan.replacement.as_str()))
            .collect();
        let loaded = match self.graph {
            Some(graph) => nova_driver::load_package_document(
                &absolute,
                &graph.packages[&graph.root].path,
                &overlays,
            ),
            None => nova_driver::load_with_overlays(&absolute, self.source_root, &overlays),
        }
        .map_err(|e| (1, e.to_string()))?;
        let Some(module) = loaded.module else {
            return Err((1, render(&loaded.sources, &loaded.diagnostics, format)?));
        };
        // Match by source path: file IDs can change during graph discovery.
        if edits
            .values()
            .any(|(_, plan)| !plan.migrated_calls.is_empty())
        {
            let resolved = nova_resolve::resolve(&module);
            for (i, node) in module.nodes().iter().enumerate() {
                if !matches!(node.kind, HirKind::Name(_)) {
                    continue;
                }
                if let Some(Resolution::Definition(def)) = resolved.references[i] {
                    let target = &resolved.definitions[def.0];
                    if target.kind == DefinitionKind::BuiltinOutput && target.name == "println" {
                        let file = loaded
                            .sources
                            .file(node.span.file())
                            .map_err(|e| (101, e.to_string()))?;
                        if let Some((_, plan)) = edits.get_mut(file.path()) {
                            plan.migrated_calls.remove(&node.span.start());
                        }
                    }
                }
            }
            if edits
                .values()
                .any(|(_, plan)| !plan.migrated_calls.is_empty())
            {
                return Err((
                    1,
                    "cannot migrate print safely because println is already bound".into(),
                ));
            }
        }
        let updated = collect(&loaded.sources, &module, policy, format)?;
        if self.dry_run {
            for (path, (_, plan)) in &edits {
                if self.include_modules {
                    crate::write_stdout(&format!("--- {}\n", path.display()), "module path")?;
                }
                crate::write_stdout(&plan.replacement, "fix preview")?;
                if self.include_modules && !plan.replacement.ends_with('\n') {
                    crate::write_stdout("\n", "preview separator")?;
                }
            }
            return Ok(None);
        }
        if self.include_modules {
            let files = edits
                .iter()
                .map(|(path, (input, plan))| (path.as_path(), *input, plan.replacement.as_str()))
                .collect::<Vec<_>>();
            crate::format::replace_batch(&files)?;
        } else {
            let (original, plan) = &edits[&absolute];
            crate::format::replace(self.source, original, &plan.replacement)
                .map_err(|e| (3, e.to_string()))?;
        }
        Ok(Some((loaded.sources, updated)))
    }
}

pub(super) fn run(
    mut sources: SourceDatabase,
    hir: Module,
    policy: &Policy,
    fix: Option<Fix<'_>>,
    format: RenderFormat,
) -> Result<u8, Failure> {
    let mut diagnostics = collect(&sources, &hir, policy, format)?;
    if let Some(fix) = fix {
        if let Some((updated_sources, updated)) =
            fix.apply(&sources, &hir, &diagnostics, format, policy)?
        {
            sources = updated_sources;
            diagnostics = updated;
        }
    }
    if !diagnostics.is_empty() {
        eprintln!("{}", render(&sources, &diagnostics, format)?);
    }
    Ok(u8::from(
        diagnostics.iter().any(|d| d.severity == Severity::Error),
    ))
}
