use super::{range, DefId, HirId, Resolution, SourceDatabase, Span, Symbols, Value};
use nova_hir::HirKind;
use nova_resolve::DefinitionKind;
use nova_source::FileId;
use std::path::PathBuf;

pub(in crate::lsp) struct WorkspaceSymbol {
    pub path: PathBuf,
    pub name: String,
    start: usize,
    parameter: bool,
    requirement: bool,
}

pub(super) fn validate_name(new_name: &str) -> Result<(), &'static str> {
    let mut probe = SourceDatabase::default();
    let file = probe
        .add("rename.nova", new_name.to_owned())
        .map_err(|_| "invalid identifier")?;
    let lexed = nova_lexer::lex_v02(&probe, file).map_err(|_| "invalid identifier")?;
    if lexed.has_errors()
        || lexed.tokens.len() != 2
        || lexed.tokens[0].kind != nova_syntax::TokenKind::Identifier
        || probe.slice(lexed.tokens[0].span).ok() != Some(new_name)
        || new_name == "_"
    {
        return Err("new name must be a Nova identifier");
    }
    Ok(())
}

impl Symbols {
    pub(super) fn requirement_at(&self, byte: usize) -> Option<(&str, Span)> {
        let file = self.module.units()[0].file;
        self.module.nodes().iter().find_map(|node| {
            let HirKind::InterfaceMethod {
                name, name_span, ..
            } = node.kind
            else {
                return None;
            };
            (name_span.file() == file && (name_span.start()..name_span.end()).contains(&byte))
                .then_some((self.module.symbol(name)?, name_span))
        })
    }

    fn lambda_calls(&self) -> impl Iterator<Item = (HirId, &[HirId])> {
        let file = self.module.units()[0].file;
        let factories = nova_typecheck::returned_lambda_labels(&self.module);
        self.module.nodes().iter().filter_map(move |node| {
            if node.span.file() != file || node.kind != HirKind::Call {
                return None;
            }
            let (head, arguments) = node.children.split_first()?;
            let head = self.module.ungroup(*head);
            let literal = match self.module.nodes()[head.0].kind {
                HirKind::Lambda { .. } => head,
                HirKind::Name(_) => {
                    let Resolution::Definition(id) = self.resolved.references[head.0]? else {
                        return None;
                    };
                    let DefinitionKind::Local(binding) = self.resolved.definitions[id.0].kind
                    else {
                        return None;
                    };
                    let binding = &self.module.nodes()[binding.0];
                    if !matches!(binding.kind, HirKind::Binding { mutable: false, .. }) {
                        return None;
                    }
                    let initializer = self.module.ungroup(*binding.children.last()?);
                    let value = &self.module.nodes()[initializer.0];
                    if value.kind == HirKind::Call {
                        let factory = self.module.ungroup(*value.children.first()?);
                        let Resolution::Definition(id) = self.resolved.references[factory.0]?
                        else {
                            return None;
                        };
                        let DefinitionKind::Function(item) = self.resolved.definitions[id.0].kind
                        else {
                            return None;
                        };
                        *factories.get(&item)?
                    } else {
                        initializer
                    }
                }
                _ => return None,
            };
            matches!(self.module.nodes()[literal.0].kind, HirKind::Lambda { .. })
                .then_some((literal, arguments))
        })
    }

    pub(super) fn lambda_parameter_at(&self, byte: usize) -> Option<(DefId, Span, HirId)> {
        if let Some((id, span)) = self.selected(byte) {
            let DefinitionKind::Parameter(parameter) = self.resolved.definitions[id.0].kind else {
                return None;
            };
            if !matches!(
                self.module.nodes()[parameter.0].kind,
                HirKind::LambdaParameter { .. }
            ) {
                return None;
            }
            return self
                .resolved
                .captures
                .keys()
                .find(|literal| self.module.nodes()[literal.0].children.contains(&parameter))
                .map(|&literal| (id, span, literal));
        }
        for (literal, arguments) in self.lambda_calls() {
            for &argument in arguments {
                let HirKind::NamedArgument {
                    name, name_span, ..
                } = self.module.nodes()[argument.0].kind
                else {
                    continue;
                };
                if (name_span.start()..name_span.end()).contains(&byte) {
                    let parameter = self.module.nodes()[literal.0].children.iter().find(|p| {
                        matches!(self.module.nodes()[p.0].kind, HirKind::LambdaParameter { name: label, .. } if label == name)
                    })?;
                    return Some((
                        self.resolved.declaration_ids[parameter.0]?,
                        name_span,
                        literal,
                    ));
                }
            }
        }
        None
    }

    pub(super) fn lambda_edits(
        &self,
        id: DefId,
        literal: HirId,
        new_name: &str,
    ) -> Result<Vec<Value>, &'static str> {
        let old_name = &self.resolved.definitions[id.0].name;
        if old_name == new_name {
            return Ok(vec![]);
        }
        if self.resolved.captures[&literal]
            .iter()
            .any(|capture| self.resolved.definitions[capture.definition.0].name == new_name)
        {
            return Err("new name collides with a lambda capture");
        }
        let mut edits = if self.resolved.definitions[id.0].span.map(|span| span.file())
            == Some(self.module.units()[0].file)
        {
            self.binding_edits(id, new_name)?
        } else {
            vec![]
        };
        for (callee, arguments) in self.lambda_calls() {
            if callee == literal {
                self.label_edits(arguments, old_name, new_name, &mut edits)?;
            }
        }
        Ok(edits)
    }

    fn label_edits(
        &self,
        arguments: &[HirId],
        old_name: &str,
        new_name: &str,
        edits: &mut Vec<Value>,
    ) -> Result<(), &'static str> {
        for &argument in arguments {
            let HirKind::NamedArgument {
                name, name_span, ..
            } = self.module.nodes()[argument.0].kind
            else {
                continue;
            };
            let label = self.module.symbol(name);
            if label == Some(new_name) {
                return Err("new name collides with an argument label");
            }
            if label == Some(old_name) {
                edits.push(serde_json::json!({
                    "range": range(&self.sources, name_span).ok_or("invalid label range")?,
                    "newText": new_name
                }));
            }
        }
        Ok(())
    }

    fn parameter_owner(&self, id: DefId) -> Option<DefId> {
        let DefinitionKind::Parameter(parameter) = self.resolved.definitions[id.0].kind else {
            return None;
        };
        self.resolved
            .definitions
            .iter()
            .enumerate()
            .find_map(|(index, def)| {
                let DefinitionKind::Function(item) = def.kind else {
                    return None;
                };
                (self.module.method_owner(item).is_none()
                    && self.module.function_parameters(item).contains(&parameter))
                .then_some(DefId(index))
            })
    }

    fn direct_calls(&self) -> impl Iterator<Item = (DefId, &[HirId])> {
        let file = self.module.units()[0].file;
        self.module.nodes().iter().filter_map(move |node| {
            if node.span.file() != file || node.kind != HirKind::Call {
                return None;
            }
            let (head, arguments) = node.children.split_first()?;
            let Resolution::Definition(id) =
                self.resolved.references[self.module.ungroup(*head).0]?
            else {
                return None;
            };
            Some((id, arguments))
        })
    }

    pub(super) fn parameter_at(&self, byte: usize) -> Option<(DefId, Span)> {
        if let Some((id, span)) = self.selected(byte) {
            self.parameter_owner(id)?;
            return Some((id, span));
        }
        for (callee, arguments) in self.direct_calls() {
            let DefinitionKind::Function(item) = self.resolved.definitions[callee.0].kind else {
                continue;
            };
            for &argument in arguments {
                let HirKind::NamedArgument {
                    name, name_span, ..
                } = self.module.nodes()[argument.0].kind
                else {
                    continue;
                };
                if (name_span.start()..name_span.end()).contains(&byte) {
                    let parameter = self.module.function_parameters(item).iter().find(|p| {
                        matches!(self.module.nodes()[p.0].kind, HirKind::Parameter { name: label, .. } if label == name)
                    })?;
                    let id = self.resolved.declaration_ids[parameter.0]?;
                    self.parameter_owner(id)?;
                    return Some((id, name_span));
                }
            }
        }
        None
    }

    fn workspace_definition(&self, id: DefId) -> Option<Span> {
        let def = &self.resolved.definitions[id.0];
        if self.is_type(id) {
            return def.span;
        }
        let DefinitionKind::Function(symbol) = def.kind else {
            return None;
        };
        if self.module.method_owner(symbol).is_some() {
            return (!self.module.is_initializer(symbol) && !self.module.is_destructor(symbol))
                .then_some(def.span?);
        }
        (!matches!(def.name.as_str(), "main" | "args" | "print")).then_some(def.span?)
    }

    fn method_sites(&self) -> Result<Vec<(Span, Span)>, &'static str> {
        let unit = nova_typecheck::specialize(self.module.clone())
            .map_err(|_| "method resolution failed")?;
        if unit.checked.has_errors() || !unit.resolved.diagnostics.is_empty() {
            return Err("method rename requires valid receiver types");
        }
        let mut sites = Vec::new();
        for (index, callee) in unit.checked.method_callees.iter().enumerate() {
            let Some(callee) = callee else { continue };
            let HirKind::Projection { name_span, .. } = unit.module.nodes()[index].kind else {
                continue;
            };
            if name_span.file() == self.module.units()[0].file {
                let declaration = unit.resolved.definitions[callee.0]
                    .span
                    .ok_or("method has no source location")?;
                sites.push((name_span, declaration));
            }
        }
        Ok(sites)
    }

    fn method_edits(
        &self,
        target: DefId,
        owner: DefId,
        declaration: Span,
        new_name: &str,
    ) -> Result<Vec<Value>, &'static str> {
        let DefinitionKind::Struct(item) = self.resolved.definitions[owner.0].kind else {
            return Err("missing method owner");
        };
        let old_name = &self.resolved.definitions[target.0].name;
        let mut spans = Vec::new();
        if declaration.file() == self.module.units()[0].file {
            for &child in &self.module.nodes()[item.0].children {
                match self.module.nodes()[child.0].kind {
                    HirKind::Function { name, .. } | HirKind::Field { name, .. }
                        if self.module.symbol(name) == Some(new_name) =>
                    {
                        return Err("new name collides with another member");
                    }
                    HirKind::Implements { .. } => {
                        for &interface in &self.module.nodes()[child.0].children {
                            let HirKind::InterfaceName(name) =
                                self.module.nodes()[interface.0].kind
                            else {
                                continue;
                            };
                            let root = self.module.units()[0].root;
                            let scope = self.resolved.node_scopes[root.0].ok_or("missing scope")?;
                            let spelling =
                                self.module.symbol(name).ok_or("missing interface name")?;
                            let id = self.resolved.scopes[scope.0]
                                .types
                                .get(spelling)
                                .ok_or("unresolved interface")?;
                            let DefinitionKind::Interface(contract) =
                                self.resolved.definitions[id.0].kind
                            else {
                                return Err("invalid interface");
                            };
                            if self.module.nodes()[contract.0].children.iter().any(|member| {
                                matches!(self.module.nodes()[member.0].kind, HirKind::InterfaceMethod { name, .. }
                                    if self.module.symbol(name) == Some(old_name.as_str()))
                            }) {
                                return Err("method name is required by an interface");
                            }
                        }
                    }
                    _ => {}
                }
            }
            spans.push(declaration);
        }
        let sites = self.method_sites()?;
        let other_calls = sites
            .iter()
            .filter_map(|(site, method)| (*method != declaration).then_some(site.start()))
            .collect::<std::collections::BTreeSet<_>>();
        for (site, method) in sites {
            if method == declaration {
                if other_calls.contains(&site.start()) {
                    return Err("method call resolves to multiple implementations");
                }
                spans.push(site);
            }
        }
        spans.sort_unstable_by_key(|span| span.start());
        spans.dedup();
        spans.into_iter().map(|span| {
            if self.sources.slice(span).ok() != Some(old_name.as_str()) {
                return Err("method source changed");
            }
            Ok(serde_json::json!({"range":range(&self.sources, span).ok_or("invalid source range")?, "newText":new_name}))
        }).collect()
    }

    fn is_type(&self, id: DefId) -> bool {
        matches!(
            self.resolved.definitions[id.0].kind,
            DefinitionKind::Struct(_)
                | DefinitionKind::Enum(_)
                | DefinitionKind::TypeAlias(_)
                | DefinitionKind::Interface(_)
        )
    }

    fn type_sites(&self) -> impl Iterator<Item = (&str, Span)> {
        let file = self.module.units()[0].file;
        self.module.nodes().iter().filter_map(move |node| {
            if node.span.file() != file {
                return None;
            }
            let (name, span) = match node.kind {
                HirKind::TypeName(name) | HirKind::InterfaceName(name) => {
                    let end = node.span.start() + self.module.symbol(name)?.len();
                    (name, Span::new(file, node.span.start(), end).ok()?)
                }
                HirKind::GenericType { name, name_span }
                | HirKind::PatternStruct { name, name_span } => (name, name_span),
                HirKind::VariantPath {
                    owner, owner_span, ..
                }
                | HirKind::PatternVariant {
                    owner, owner_span, ..
                } => (owner, owner_span),
                _ => return None,
            };
            Some((self.module.symbol(name)?, span))
        })
    }

    fn generic_scopes(&self, name: &str) -> impl Fn(Span) -> bool {
        let mut scopes = Vec::new();
        for item in self.module.semantic_items() {
            let owner = &self.module.nodes()[item.0];
            if owner.span.file() != self.module.units()[0].file {
                continue;
            }
            let parameters = self.module.generic_parameters(item).unwrap_or_default();
            if parameters.iter().any(|&(symbol, _)| self.module.symbol(symbol) == Some(name))
                || owner.children.iter().any(|child| {
                    matches!(self.module.nodes()[child.0].kind, HirKind::TypeParameter { name: symbol, .. }
                        if self.module.symbol(symbol) == Some(name))
                })
            {
                scopes.push((owner.span.start(), owner.span.end()));
            }
        }
        scopes.sort_unstable();
        // Nested methods may share a type parameter name with their owner.
        let mut furthest = 0;
        for (_, end) in &mut scopes {
            furthest = furthest.max(*end);
            *end = furthest;
        }
        move |span| {
            let count = scopes.partition_point(|&(start, _)| start <= span.start());
            count > 0 && scopes[count - 1].1 >= span.end()
        }
    }

    pub(super) fn workspace_symbol_at(&self, byte: usize) -> Option<(DefId, Span)> {
        if let Some((id, span)) = self.selected(byte) {
            self.workspace_definition(id)?;
            return Some((id, span));
        }
        let unit = &self.module.units()[0];
        let scope = &self.resolved.scopes[self.resolved.node_scopes[unit.root.0]?.0];
        if self.module.nodes().iter().any(|node| matches!(node.kind,
            HirKind::Projection { name_span, .. } if name_span.file() == unit.file && (name_span.start()..name_span.end()).contains(&byte))) {
            let sites = self.method_sites().ok()?;
            let &(site, declaration) = sites.iter().find(|(span, _)| (span.start()..span.end()).contains(&byte))?;
            let id = self.resolved.method_owners.keys().find(|&&id| self.resolved.definitions[id].span == Some(declaration))?;
            return Some((DefId(*id), site));
        }
        for (name, span) in self.type_sites() {
            if (span.start()..span.end()).contains(&byte) && !(self.generic_scopes(name))(span) {
                let id = *scope.types.get(name)?;
                if self.resolved.definitions[id.0].name == name {
                    return Some((id, span));
                }
            }
        }
        for &item in &self.module.node(unit.root)?.children {
            if let Some((id, span, _)) = self.imported_symbol(item) {
                if span.start() <= byte
                    && byte < span.end()
                    && self.workspace_definition(id).is_some()
                {
                    return Some((id, span));
                }
            }
        }
        None
    }

    pub(in crate::lsp) fn renamed_symbol(
        &self,
        byte: usize,
        new_name: &str,
    ) -> Result<Option<WorkspaceSymbol>, &'static str> {
        if let Some((name, span)) = self.requirement_at(byte) {
            validate_name(new_name)?;
            return Ok(Some(WorkspaceSymbol {
                path: self
                    .sources
                    .file(span.file())
                    .map_err(|_| "missing interface source")?
                    .path()
                    .to_owned(),
                name: name.to_owned(),
                start: span.start(),
                parameter: false,
                requirement: true,
            }));
        }
        let parameter = self.parameter_at(byte).or_else(|| {
            let (id, span, literal) = self.lambda_parameter_at(byte)?;
            nova_typecheck::returned_lambda_labels(&self.module)
                .values()
                .any(|&first| first == literal)
                .then_some((id, span))
        });
        let Some((id, _)) = parameter.or_else(|| self.workspace_symbol_at(byte)) else {
            return Ok(None);
        };
        validate_name(new_name)?;
        if self.is_type(id) && nova_resolve::primitive_name(new_name) {
            return Err("new name is a primitive type");
        }
        if parameter.is_none() && matches!(new_name, "main" | "args" | "print") {
            return Err("new name has a special entry point or prelude meaning");
        }
        let declaration = self.resolved.definitions[id.0]
            .span
            .ok_or("invalid symbol selection")?;
        let file = self
            .sources
            .file(declaration.file())
            .map_err(|_| "invalid symbol source")?;
        Ok(Some(WorkspaceSymbol {
            path: file.path().to_owned(),
            name: self.resolved.definitions[id.0].name.clone(),
            start: declaration.start(),
            parameter: parameter.is_some(),
            requirement: false,
        }))
    }

    fn imported_symbol(&self, item: HirId) -> Option<(DefId, Span, bool)> {
        let node = self.module.node(item)?;
        let HirKind::Import {
            alias, alias_span, ..
        } = node.kind
        else {
            return None;
        };
        let (source, name, segment) = self.imported_name(item)?;
        let spelling = alias
            .and_then(|name| self.module.symbol(name))
            .unwrap_or(name);
        let scope = &self.resolved.scopes[self.resolved.node_scopes[item.0]?.0];
        for (bindings, imports) in [
            (&scope.types, &scope.type_import_spans),
            (&scope.definitions, &scope.import_spans),
        ] {
            let Some(&id) = bindings.get(spelling) else {
                continue;
            };
            if self
                .workspace_definition(id)
                .is_some_and(|span| span.file() == source)
                && self.resolved.definitions[id.0].name == name
                && imports.get(spelling) == Some(&alias_span.unwrap_or(segment))
            {
                return Some((id, segment, alias.is_some()));
            }
        }
        None
    }

    fn imported_name(&self, item: HirId) -> Option<(FileId, &str, Span)> {
        let import = self.module.import_path(item)?;
        let (name, module_path) = import.split_last()?;
        if module_path.is_empty() {
            return None;
        }
        let target = self
            .module
            .import_target(self.module.owner(item)?, &module_path.join("::"))?;
        let segment = self
            .module
            .node(*self.module.node(item)?.children.last()?)?;
        Some((self.module.units()[target].file, name, segment.span))
    }

    fn requirement_edits(
        &self,
        symbol: &WorkspaceSymbol,
        new_name: &str,
    ) -> Result<Vec<Value>, &'static str> {
        use std::collections::{BTreeMap, BTreeSet};
        let Some((requirement, declaration)) =
            self.module
                .nodes()
                .iter()
                .enumerate()
                .find_map(|(index, node)| {
                    let HirKind::InterfaceMethod { name_span, .. } = node.kind else {
                        return None;
                    };
                    (name_span.start() == symbol.start
                        && self.sources.file(name_span.file()).ok()?.path() == symbol.path
                        && self.sources.slice(name_span).ok()? == symbol.name)
                        .then_some((HirId(index), name_span))
                })
        else {
            return Ok(vec![]);
        };
        let unit = nova_typecheck::specialize(self.module.clone())
            .map_err(|_| "interface resolution failed")?;
        if unit.checked.has_errors() || !unit.resolved.diagnostics.is_empty() {
            return Err("interface rename requires valid implementations");
        }
        let file = self.module.units()[0].file;
        let mut edits = BTreeMap::new();
        if declaration.file() == file {
            edits.insert(declaration.start(), declaration);
        }
        let key = |span: Span| (span.file().as_u32(), span.start());
        let mut members = BTreeSet::new();
        let mut unrelated = BTreeSet::new();
        for &(contract, site) in &unit.checked.interface_method_sites {
            let span = match unit.module.nodes()[site.0].kind {
                HirKind::Function { name_span, .. } | HirKind::Projection { name_span, .. } => {
                    name_span
                }
                _ => return Err("unknown interface reference"),
            };
            if contract != requirement {
                unrelated.insert(key(span));
                continue;
            }
            members.insert(key(span));
            if span.file() == file {
                edits.insert(span.start(), span);
            }
        }
        if !members.is_disjoint(&unrelated) {
            return Err("a method also satisfies another interface requirement");
        }
        for node in self
            .module
            .nodes()
            .iter()
            .filter(|node| node.span.file() == file)
        {
            if !matches!(
                node.kind,
                HirKind::Struct { .. } | HirKind::Interface { .. }
            ) {
                continue;
            }
            let mut affected = false;
            let mut collision = false;
            for &child in &node.children {
                let (name, span) = match self.module.nodes()[child.0].kind {
                    HirKind::InterfaceMethod {
                        name, name_span, ..
                    }
                    | HirKind::Function {
                        name, name_span, ..
                    }
                    | HirKind::Field {
                        name, name_span, ..
                    } => (name, name_span),
                    _ => continue,
                };
                affected |= child == requirement || members.contains(&key(span));
                collision |= self.module.symbol(name) == Some(new_name);
            }
            if affected && collision {
                return Err("new name collides with an existing member");
            }
        }
        for (index, callee) in unit.checked.method_callees.iter().enumerate() {
            let Some(callee) = callee else { continue };
            let HirKind::Projection { name_span, .. } = unit.module.nodes()[index].kind else {
                continue;
            };
            if name_span.file() != file {
                continue;
            }
            let callee_span = unit.resolved.definitions[callee.0]
                .span
                .ok_or("missing implementation span")?;
            if members.contains(&key(callee_span)) {
                edits.insert(name_span.start(), name_span);
            } else {
                unrelated.insert(key(name_span));
            }
        }
        edits.into_values().map(|span| {
            if unrelated.contains(&key(span)) || self.sources.slice(span).ok() != Some(symbol.name.as_str()) {
                return Err("ambiguous interface method reference");
            }
            Ok(serde_json::json!({"range":range(&self.sources,span).ok_or("invalid method range")?,"newText":new_name}))
        }).collect()
    }

    pub(in crate::lsp) fn workspace_edits(
        &self,
        symbol: &WorkspaceSymbol,
        new_name: &str,
    ) -> Result<Vec<Value>, &'static str> {
        if symbol.requirement {
            return self.requirement_edits(symbol, new_name);
        }
        let unit = &self.module.units()[0];
        let target = self
            .resolved
            .definitions
            .iter()
            .enumerate()
            .find_map(|(index, def)| {
                let span = def.span?;
                let file = self.sources.file(span.file()).ok()?;
                (def.name == symbol.name
                    && span.start() == symbol.start
                    && file.path() == symbol.path)
                    .then_some((DefId(index), span))
            });
        let Some((target, declaration)) = target else {
            return Ok(vec![]);
        };
        if let Some(&owner) = self.resolved.method_owners.get(&target.0) {
            return self.method_edits(target, owner, declaration, new_name);
        }
        if symbol.parameter {
            if let DefinitionKind::Parameter(parameter) = self.resolved.definitions[target.0].kind {
                if matches!(
                    self.module.nodes()[parameter.0].kind,
                    HirKind::LambdaParameter { .. }
                ) {
                    let literal = nova_typecheck::returned_lambda_labels(&self.module)
                        .into_values()
                        .find(|literal| {
                            self.module.nodes()[literal.0].children.contains(&parameter)
                        })
                        .ok_or("returned lambda label owner changed")?;
                    return self.lambda_edits(target, literal, new_name);
                }
            }
            let owner = self
                .parameter_owner(target)
                .ok_or("parameter owner changed")?;
            let mut edits = if declaration.file() == unit.file {
                self.binding_edits(target, new_name)?
            } else {
                vec![]
            };
            for (callee, arguments) in self.direct_calls() {
                if callee != owner {
                    continue;
                }
                self.label_edits(arguments, &symbol.name, new_name, &mut edits)?;
            }
            return Ok(edits);
        }
        // A free-function overload group has a single lexical binding and a
        // single import path. Renaming only the selected signature would
        // strand callers of its siblings, including callers using aliases.
        let group = self
            .resolved
            .overloads
            .values()
            .find(|ids| ids.contains(&target));
        let members = group.map_or(std::slice::from_ref(&target), Vec::as_slice);
        let mut spans = Vec::new();
        let owns_declaration = declaration.file() == unit.file;
        if owns_declaration {
            for member in members {
                spans.push(
                    self.resolved.definitions[member.0]
                        .span
                        .ok_or("missing declaration")?,
                );
            }
        }
        // Qualified references need edits even without an unaliased item import.
        for (index, reference) in self.resolved.references.iter().enumerate() {
            if !matches!(reference, Some(Resolution::Definition(id)) if members.contains(id)) {
                continue;
            }
            let node = &self.module.nodes()[index];
            if node.span.file() != unit.file {
                continue;
            }
            let HirKind::Name(name) = node.kind else {
                continue;
            };
            if let Some((_, member)) = self.module.symbol(name).and_then(|s| s.split_once("::")) {
                let end = node.span.end();
                let start = end
                    .checked_sub(member.len())
                    .ok_or("invalid qualified name")?;
                spans.push(Span::new(unit.file, start, end).map_err(|_| "invalid member span")?);
            }
        }
        let mut renames_binding = owns_declaration;
        let root = self.module.node(unit.root).ok_or("missing module root")?;
        for &item in &root.children {
            let Some((file, name, _)) = self.imported_name(item) else {
                continue;
            };
            if file == declaration.file() && name == symbol.name {
                let (_, span, explicit_alias) = self
                    .imported_symbol(item)
                    .filter(|(id, _, _)| members.contains(id))
                    .ok_or("a workspace import of this symbol does not resolve")?;
                spans.push(span);
                renames_binding |= !explicit_alias;
            }
        }
        if renames_binding {
            let root_scope =
                self.resolved.node_scopes[unit.root.0].ok_or("missing module scope")?;
            let scope = &self.resolved.scopes[root_scope.0];
            if scope.definitions.contains_key(new_name)
                || scope.types.contains_key(new_name)
                || scope.failed_imports.contains(new_name)
                || scope.failed_types.contains(new_name)
            {
                return Err("new name collides with a module declaration or import");
            }
            if self.is_type(target) {
                let old_parameter = self.generic_scopes(&symbol.name);
                let new_parameter = self.generic_scopes(new_name);
                for (name, span) in self.type_sites() {
                    if name == new_name && !new_parameter(span) {
                        return Err("new name would bind an existing type reference");
                    }
                    if name == symbol.name && !old_parameter(span) {
                        if new_parameter(span) {
                            return Err("new name would be shadowed by a type parameter");
                        }
                        spans.push(span);
                    }
                }
            }
            // Navigation narrows references to one signature or suppresses
            // ambiguous calls. Rename needs the original lexical binding.
            let lexical = group.map(|_| nova_resolve::resolve(&self.module));
            let bindings = lexical.as_ref().unwrap_or(&self.resolved);
            for (index, reference) in bindings.references.iter().enumerate() {
                let node = &self.module.nodes()[index];
                if node.span.file() != unit.file {
                    continue;
                }
                let HirKind::Name(name) = node.kind else {
                    continue;
                };
                let spelling = self.module.symbol(name);
                if *reference == Some(Resolution::Error) && spelling == Some(new_name) {
                    return Err("new name would bind an unresolved reference");
                }
                if !matches!(reference, Some(Resolution::Definition(id)) if members.contains(id))
                    || spelling != Some(&symbol.name)
                {
                    continue;
                }
                let mut current = self.resolved.node_scopes[index];
                while let Some(scope) = current.filter(|scope| *scope != root_scope) {
                    let scope = &self.resolved.scopes[scope.0];
                    let shadowed = scope.definitions.get(new_name).is_some_and(|id| {
                        !self.resolved.definitions[id.0]
                            .visible_after
                            .is_some_and(|span| node.span.start() < span.end())
                    });
                    if shadowed {
                        return Err("new name would be shadowed at a call site");
                    }
                    current = scope.parent;
                }
                spans.push(node.span);
            }
        }
        spans.sort_unstable_by_key(|span| (span.start(), span.end()));
        spans.dedup();
        spans.into_iter().map(|span| {
            if self.sources.slice(span).ok() != Some(&symbol.name) {
                return Err("reference has no replaceable source name");
            }
            Ok(serde_json::json!({"range":range(&self.sources, span).ok_or("invalid source range")?, "newText":new_name}))
        }).collect()
    }
}
