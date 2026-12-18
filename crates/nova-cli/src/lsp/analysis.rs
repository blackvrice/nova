use super::path;
use crate::{frontend_unit, FrontendFailure};
use nova_diagnostics::{Diagnostic, Severity};
use nova_hir::{HirId, Module};
use nova_resolve::{DefId, Resolution, Resolved, ScopeId};
use nova_source::{SourceDatabase, Span, Utf16Position};
use serde_json::{json, Value};
mod rename;
pub(super) use rename::WorkspaceSymbol;

pub(super) fn position(value: &Value) -> Option<Utf16Position> {
    Some(Utf16Position {
        line: value.get("line")?.as_u64()?.try_into().ok()?,
        character: value.get("character")?.as_u64()?.try_into().ok()?,
    })
}

pub(super) fn render_position(position: Utf16Position) -> Value {
    json!({"line":position.line, "character":position.character})
}

pub(super) fn range(sources: &SourceDatabase, span: Span) -> Option<Value> {
    let file = sources.file(span.file()).ok()?;
    Some(json!({
        "start":render_position(file.utf16_position(span.start()).ok()?),
        "end":render_position(file.utf16_position(span.end()).ok()?)
    }))
}

fn location(sources: &SourceDatabase, span: Span) -> Option<Value> {
    let file = sources.file(span.file()).ok()?;
    Some(json!({"uri":path::encode(file.path())?, "range":range(sources,span)?}))
}

pub(super) fn diagnostics(loaded: nova_driver::Loaded) -> (SourceDatabase, Vec<Diagnostic>) {
    let nova_driver::Loaded {
        sources,
        module,
        mut diagnostics,
    } = loaded;
    if let Some(module) = module {
        match frontend_unit(module) {
            Ok(_) => (),
            Err(FrontendFailure::Diagnostics(errors)) => diagnostics.extend(errors),
            Err(FrontendFailure::Other((_, message))) => {
                let span = Span::new(nova_source::FileId::from_raw(0), 0, 0).unwrap();
                diagnostics.push(Diagnostic {
                    code: nova_diagnostics::DiagnosticCode::new(9001).unwrap(),
                    severity: Severity::Error,
                    message,
                    primary: nova_diagnostics::Label {
                        span,
                        message: String::new(),
                    },
                    secondary: vec![],
                    notes: vec![],
                    suggestions: vec![],
                });
            }
        }
    }
    (sources, diagnostics)
}

pub(super) fn render_diagnostic(sources: &SourceDatabase, diagnostic: Diagnostic) -> Option<Value> {
    let related: Vec<_> = diagnostic
        .secondary
        .iter()
        .filter_map(|label| {
            Some(json!({"location":location(sources,label.span)?, "message":label.message}))
        })
        .collect();
    let severity = match diagnostic.severity {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Note => 3,
    };
    Some(json!({
        "range":range(sources,diagnostic.primary.span)?,
        "code":diagnostic.code.to_string(),
        "source":"nova",
        "severity":severity,
        "message":diagnostic.message,
        "relatedInformation":related
    }))
}

pub(super) struct Symbols {
    sources: SourceDatabase,
    module: Module,
    resolved: Resolved,
}
impl Symbols {
    pub(super) fn new(loaded: nova_driver::Loaded) -> Option<Self> {
        Some(Self::from_module(loaded.sources, loaded.module?))
    }

    pub(super) fn recover_completion(sources: SourceDatabase) -> Option<Self> {
        let file = nova_source::FileId::from_raw(0);
        let lexed = nova_lexer::lex_v02(&sources, file).ok()?;
        let parsed =
            nova_parser::parse_v02(&sources, file, &nova_lexer::normalize_ends(&lexed.tokens))
                .ok()?;
        let module = nova_hir::lower(&sources, &parsed.arena, parsed.root).ok()?;
        Some(Self::from_module(sources, module))
    }

    fn from_module(sources: SourceDatabase, module: Module) -> Self {
        let mut resolved = nova_resolve::resolve(&module);
        if !resolved.overloads.is_empty() || !resolved.methods.is_empty() {
            Self::resolve_call_sites(&module, &mut resolved);
        }
        Self {
            sources,
            module,
            resolved,
        }
    }

    fn resolve_call_sites(module: &Module, resolved: &mut Resolved) {
        use nova_resolve::DefinitionKind;
        // Lexical lookup identifies a group. Never navigate an unresolved
        // call to its first member just because it was declared first.
        let mut sites = std::collections::BTreeMap::new();
        for (index, reference) in resolved.references.iter_mut().enumerate() {
            if let Some(Resolution::Definition(first)) = *reference {
                if resolved.overloads.contains_key(&first.0) {
                    sites.insert(HirId(index), first);
                    *reference = None;
                }
            }
        }
        let has_method_calls = !resolved.methods.is_empty()
            && module.nodes().iter().any(|node| {
                node.kind == nova_hir::HirKind::Call
                    && node.children.first().is_some_and(|&head| {
                        matches!(
                            module.nodes()[module.ungroup(head).0].kind,
                            nova_hir::HirKind::Projection { .. }
                        )
                    })
            });
        if sites.is_empty() && !has_method_calls {
            return;
        }
        let Ok(unit) = nova_typecheck::specialize(module.clone()) else {
            return;
        };
        let calls = unit
            .checked
            .calls
            .iter()
            .enumerate()
            .filter_map(|(i, target)| {
                let target = (*target)?;
                let head = *module.nodes().get(i)?.children.first()?;
                Some((module.ungroup(head), target))
            });
        for (site, target) in
            calls.chain(unit.checked.function_values.iter().map(|(&s, &d)| (s, d)))
        {
            let DefinitionKind::Function(item) = unit.resolved.definitions[target.0].kind else {
                continue;
            };
            // Specialization can renumber definitions. Map the original HIR
            // declaration back into the editor's unspecialized symbol table.
            let source = unit.module.specialization_template(item).unwrap_or(item);
            let Some(&Some(id)) = resolved.declaration_ids.get(source.0) else {
                continue;
            };
            // A projection may have a provisional method group even when
            // overload selection failed. Require a completed call as well.
            let method = module
                .node(site)
                .is_some_and(|node| matches!(node.kind, nova_hir::HirKind::Projection { .. }))
                && unit.checked.method_callees[site.0] == Some(target);
            if method
                || sites
                    .get(&site)
                    .is_some_and(|first| resolved.overloads[&first.0].contains(&id))
            {
                resolved.references[site.0] = Some(Resolution::Definition(id));
            }
        }
    }

    pub(super) fn byte(&self, position: Utf16Position) -> Option<usize> {
        self.sources
            .file(self.module.units()[0].file)
            .ok()?
            .byte_from_utf16(position)
            .ok()
    }

    fn selected(&self, byte: usize) -> Option<(DefId, Span)> {
        let file = self.module.units()[0].file;
        let contains =
            |span: Span| span.file() == file && span.start() <= byte && byte < span.end();
        let direct = self
            .resolved
            .definitions
            .iter()
            .enumerate()
            .filter_map(|(index, def)| {
                let span = def.span?;
                contains(span).then_some((DefId(index), span))
            });
        let references =
            self.resolved
                .references
                .iter()
                .enumerate()
                .filter_map(|(index, resolution)| {
                    let Some(Resolution::Definition(def)) = resolution else {
                        return None;
                    };
                    let span = self.value_reference_span(HirId(index))?;
                    contains(span).then_some((*def, span))
                });
        direct
            .chain(references)
            .min_by_key(|(_, span)| span.end() - span.start())
    }

    pub(super) fn definition(&self, byte: usize) -> Option<Value> {
        let (id, _) = self.selected(byte)?;
        location(&self.sources, self.resolved.definitions[id.0].span?)
    }

    pub(super) fn hover(&self, byte: usize) -> Option<Value> {
        use nova_resolve::DefinitionKind as D;
        let (id, span) = self.selected(byte)?;
        let definition = &self.resolved.definitions[id.0];
        let kind = match definition.kind {
            D::Function(_) | D::BuiltinPrint | D::BuiltinOutput | D::BuiltinArgs => "func",
            D::Struct(_) => "struct",
            D::Enum(_) => "enum",
            D::Interface(_) => "interface",
            D::TypeAlias(_) => "type",
            D::Parameter(_) => "parameter",
            D::GlobalConst(_) => "const",
            D::Local(_) if definition.mutable => "var",
            D::Local(_) if definition.constant => "const",
            D::Local(_) => "let",
        };
        Some(json!({
            "contents":{"kind":"plaintext","value":format!("{kind} {}",definition.name)},
            "range":range(&self.sources,span)?
        }))
    }

    pub(super) fn references(&self, byte: usize, include_declaration: bool) -> Option<Value> {
        let (id, _) = self.selected(byte)?;
        let declaration = self.resolved.definitions[id.0].span;
        let spans = include_declaration
            .then_some(declaration)
            .flatten()
            .into_iter()
            .chain(self.resolved.references.iter().enumerate().filter_map(
                |(index, resolution)| {
                    if *resolution != Some(Resolution::Definition(id)) {
                        return None;
                    }
                    self.value_reference_span(HirId(index))
                },
            ));
        Some(Value::Array(
            spans
                .filter_map(|span| location(&self.sources, span))
                .collect(),
        ))
    }

    fn local_binding(&self, byte: usize) -> Option<(DefId, Span)> {
        let (id, span) = self.selected(byte)?;
        let nova_resolve::DefinitionKind::Local(declaration) = self.resolved.definitions[id.0].kind
        else {
            return None;
        };
        if !matches!(
            self.module.node(declaration)?.kind,
            nova_hir::HirKind::Binding { .. }
        ) {
            return None;
        }
        Some((id, span))
    }

    fn value_reference_span(&self, id: HirId) -> Option<Span> {
        let node = self.module.node(id)?;
        Some(match node.kind {
            nova_hir::HirKind::Capture { name_span, .. }
            | nova_hir::HirKind::SafeField { name_span, .. }
            | nova_hir::HirKind::Projection { name_span, .. } => name_span,
            _ => node.span,
        })
    }

    pub(super) fn prepare_rename(&self, byte: usize) -> Option<Value> {
        if let Some((name, span)) = self.requirement_at(byte) {
            return Some(json!({"range":range(&self.sources, span)?, "placeholder":name}));
        }
        let (id, span) = self
            .local_binding(byte)
            .or_else(|| {
                self.lambda_parameter_at(byte)
                    .map(|(id, span, _)| (id, span))
            })
            .or_else(|| self.parameter_at(byte))
            .or_else(|| self.workspace_symbol_at(byte))?;
        Some(
            json!({"range": range(&self.sources, span)?, "placeholder": self.resolved.definitions[id.0].name}),
        )
    }

    fn inside(&self, scope: ScopeId, binding: ScopeId) -> bool {
        let mut current = Some(scope);
        while let Some(scope) = current {
            if scope == binding {
                return true;
            }
            current = self.resolved.scopes[scope.0].parent;
        }
        false
    }

    pub(super) fn rename(&self, byte: usize, new_name: &str) -> Result<Vec<Value>, &'static str> {
        if let Some((id, _, literal)) = self.lambda_parameter_at(byte) {
            return self.lambda_edits(id, literal, new_name);
        }
        let (id, _) = self
            .local_binding(byte)
            .ok_or("rename requires a local binding")?;
        self.binding_edits(id, new_name)
    }

    fn binding_edits(&self, id: DefId, new_name: &str) -> Result<Vec<Value>, &'static str> {
        let definition = &self.resolved.definitions[id.0];
        let declaration = definition.span.ok_or("binding has no source range")?;
        if new_name == definition.name {
            return Ok(vec![]);
        }
        rename::validate_name(new_name)?;
        let binding = definition.scope;
        if self
            .resolved
            .scopes
            .iter()
            .enumerate()
            .any(|(index, scope)| {
                self.inside(ScopeId(index), binding)
                    && (scope.definitions.contains_key(new_name)
                        || scope.types.contains_key(new_name))
            })
        {
            return Err("new name collides with a declaration in the binding scope");
        }
        let mut spans = vec![declaration];
        for (index, reference) in self.resolved.references.iter().enumerate() {
            let node = &self.module.nodes()[index];
            let inside_binding =
                self.resolved.node_scopes[index].is_some_and(|scope| self.inside(scope, binding));
            if *reference == Some(Resolution::Error)
                && inside_binding
                && !definition
                    .visible_after
                    .is_some_and(|after| node.span.start() < after.end())
                && matches!(node.kind, nova_hir::HirKind::Name(name) | nova_hir::HirKind::Capture { name, .. }
                    if self.module.symbol(name) == Some(new_name))
            {
                return Err("new name would bind an unresolved reference");
            }
            let Some(Resolution::Definition(target)) = *reference else {
                continue;
            };
            if target == id {
                let span = self
                    .value_reference_span(HirId(index))
                    .ok_or("missing reference source")?;
                if !matches!(
                    node.kind,
                    nova_hir::HirKind::Name(_) | nova_hir::HirKind::Capture { .. }
                ) || span.file() != declaration.file()
                    || self.sources.slice(span).ok() != Some(definition.name.as_str())
                {
                    return Err("reference has no replaceable source name");
                }
                spans.push(span);
            } else if inside_binding
                && self
                    .sources
                    .slice(
                        self.value_reference_span(HirId(index))
                            .ok_or("missing reference source")?,
                    )
                    .ok()
                    == Some(new_name)
            {
                return Err("new name would shadow a reference in the binding scope");
            }
        }
        spans.sort_unstable_by_key(|span| (span.start(), span.end()));
        spans.dedup();
        spans.into_iter().map(|span| {
            Ok(json!({"range":range(&self.sources, span).ok_or("invalid source range")?, "newText":new_name}))
        }).collect()
    }

    pub(super) fn completion(&self, byte: usize) -> Value {
        let unit = &self.module.units()[0];
        let innermost = self
            .module
            .nodes()
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                let span = node.span;
                if span.file() != unit.file || !((span.start()..=span.end()).contains(&byte)) {
                    return None;
                }
                Some((span.end() - span.start(), self.resolved.node_scopes[index]?))
            })
            .min_by_key(|(length, _)| *length)
            .map(|(_, scope)| scope);
        let mut scope = innermost.or(self.resolved.node_scopes[unit.root.0]);
        let mut names = std::collections::BTreeSet::new();
        while let Some(ScopeId(index)) = scope {
            let current = &self.resolved.scopes[index];
            names.extend(current.definitions.iter().filter_map(|(name, id)| {
                let visible = !self.resolved.definitions[id.0]
                    .visible_after
                    .is_some_and(|span| span.file() == unit.file && byte < span.end());
                visible.then_some(name)
            }));
            names.extend(current.types.keys());
            scope = current.parent;
        }
        Value::Array(
            names
                .into_iter()
                .map(|label| json!({"label":label}))
                .collect(),
        )
    }
}

pub(super) fn declarations(sources: SourceDatabase, query: &str) -> Vec<Value> {
    use nova_resolve::DefinitionKind::*;
    let Some(symbols) = Symbols::recover_completion(sources) else {
        return vec![];
    };
    let methods: std::collections::BTreeSet<_> =
        symbols.resolved.methods.values().map(|id| id.0).collect();
    let mut entries = Vec::new();
    for (index, def) in symbols.resolved.definitions.iter().enumerate() {
        let kind = match def.kind {
            Function(_) if methods.contains(&index) => 6,
            Function(_) => 12,
            Struct(_) => 23,
            Interface(_) => 11,
            Enum(_) => 10,
            TypeAlias(_) => 5,
            GlobalConst(_) => 14,
            _ => continue,
        };
        let Some(span) = def.span else { continue };
        if !def.name.to_lowercase().contains(query) {
            continue;
        }
        if let Some(loc) = location(&symbols.sources, span) {
            entries.push((
                span.start(),
                json!({"name":def.name,"kind":kind,"location":loc}),
            ));
        }
    }
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_, value)| value).collect()
}
