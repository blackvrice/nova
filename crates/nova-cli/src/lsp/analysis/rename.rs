use super::{range, DefId, HirId, Resolution, SourceDatabase, Span, Symbols, Value};
use nova_hir::HirKind;
use nova_resolve::DefinitionKind;
use nova_source::FileId;
use std::path::PathBuf;

pub(in crate::lsp) struct Function {
    pub path: PathBuf,
    pub name: String,
    start: usize,
    parameter: bool,
}

pub(super) fn validate_name(new_name: &str) -> Result<(), &'static str> {
    let mut probe = SourceDatabase::default();
    let file = probe
        .add("rename.nova", new_name.to_owned())
        .map_err(|_| "invalid identifier")?;
    let lexed = nova_lexer::lex(&probe, file).map_err(|_| "invalid identifier")?;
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

    fn function_definition(&self, id: DefId) -> Option<Span> {
        let def = &self.resolved.definitions[id.0];
        let DefinitionKind::Function(function) = def.kind else {
            return None;
        };
        (self.module.method_owner(function).is_none()
            && !matches!(def.name.as_str(), "main" | "args" | "print"))
        .then_some(def.span?)
    }

    pub(super) fn function_at(&self, byte: usize) -> Option<(DefId, Span)> {
        if let Some((id, span)) = self.selected(byte) {
            self.function_definition(id)?;
            return Some((id, span));
        }
        let unit = &self.module.units()[0];
        for &item in &self.module.node(unit.root)?.children {
            if let Some((id, span, _)) = self.imported_function(item) {
                if span.start() <= byte
                    && byte < span.end()
                    && self.function_definition(id).is_some()
                {
                    return Some((id, span));
                }
            }
        }
        None
    }

    pub(in crate::lsp) fn renamed_function(
        &self,
        byte: usize,
        new_name: &str,
    ) -> Result<Option<Function>, &'static str> {
        let parameter = self.parameter_at(byte).or_else(|| {
            let (id, span, literal) = self.lambda_parameter_at(byte)?;
            nova_typecheck::returned_lambda_labels(&self.module)
                .values()
                .any(|&first| first == literal)
                .then_some((id, span))
        });
        let Some((id, _)) = parameter.or_else(|| self.function_at(byte)) else {
            return Ok(None);
        };
        validate_name(new_name)?;
        if parameter.is_none() && matches!(new_name, "main" | "args" | "print") {
            return Err("new name has a special entry point or prelude meaning");
        }
        let declaration = self.resolved.definitions[id.0]
            .span
            .ok_or("invalid function selection")?;
        let file = self
            .sources
            .file(declaration.file())
            .map_err(|_| "invalid function source")?;
        Ok(Some(Function {
            path: file.path().to_owned(),
            name: self.resolved.definitions[id.0].name.clone(),
            start: declaration.start(),
            parameter: parameter.is_some(),
        }))
    }

    fn imported_function(&self, item: HirId) -> Option<(DefId, Span, bool)> {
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
        let id = *scope.definitions.get(spelling)?;
        let declaration = self.function_definition(id)?;
        (declaration.file() == source
            && self.resolved.definitions[id.0].name == name
            && scope.import_spans.get(spelling) == Some(&alias_span.unwrap_or(segment)))
        .then_some((id, segment, alias.is_some()))
    }

    fn imported_name(&self, item: HirId) -> Option<(FileId, &str, Span)> {
        let import = self.module.import_path(item)?;
        let (name, module_path) = import.split_last()?;
        let target = self
            .module
            .import_target(self.module.owner(item)?, &module_path.join("::"))?;
        let segment = self
            .module
            .node(*self.module.node(item)?.children.last()?)?;
        Some((self.module.units()[target].file, name, segment.span))
    }

    pub(in crate::lsp) fn function_edits(
        &self,
        function: &Function,
        new_name: &str,
    ) -> Result<Vec<Value>, &'static str> {
        let unit = &self.module.units()[0];
        let target = self
            .resolved
            .definitions
            .iter()
            .enumerate()
            .find_map(|(index, def)| {
                let span = def.span?;
                let file = self.sources.file(span.file()).ok()?;
                (def.name == function.name
                    && span.start() == function.start
                    && file.path() == function.path)
                    .then_some((DefId(index), span))
            });
        let Some((target, declaration)) = target else {
            return Ok(vec![]);
        };
        if function.parameter {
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
                self.label_edits(arguments, &function.name, new_name, &mut edits)?;
            }
            return Ok(edits);
        }
        let mut spans = Vec::new();
        let owns_declaration = declaration.file() == unit.file;
        if owns_declaration {
            spans.push(declaration);
        }
        let mut renames_binding = owns_declaration;
        let root = self.module.node(unit.root).ok_or("missing module root")?;
        for &item in &root.children {
            let Some((file, name, _)) = self.imported_name(item) else {
                continue;
            };
            if file == declaration.file() && name == function.name {
                let (_, span, explicit_alias) = self
                    .imported_function(item)
                    .filter(|(id, _, _)| *id == target)
                    .ok_or("a workspace import of this function does not resolve")?;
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
            for (index, reference) in self.resolved.references.iter().enumerate() {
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
                if *reference != Some(Resolution::Definition(target))
                    || spelling != Some(&function.name)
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
            if self.sources.slice(span).ok() != Some(&function.name) {
                return Err("reference has no replaceable source name");
            }
            Ok(serde_json::json!({"range":range(&self.sources, span).ok_or("invalid source range")?, "newText":new_name}))
        }).collect()
    }
}
