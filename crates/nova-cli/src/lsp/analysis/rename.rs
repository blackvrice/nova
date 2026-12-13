use super::{range, DefId, HirId, Resolution, SourceDatabase, Span, Symbols, Value};
use nova_hir::HirKind;
use nova_resolve::DefinitionKind;
use nova_source::FileId;
use std::path::PathBuf;

pub(in crate::lsp) struct Function {
    pub path: PathBuf,
    pub name: String,
    start: usize,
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
        let Some((id, _)) = self.function_at(byte) else {
            return Ok(None);
        };
        validate_name(new_name)?;
        if matches!(new_name, "main" | "args" | "print") {
            return Err("new name has a special entry point or prelude meaning");
        }
        let declaration = self
            .function_definition(id)
            .ok_or("invalid function selection")?;
        let file = self
            .sources
            .file(declaration.file())
            .map_err(|_| "invalid function source")?;
        Ok(Some(Function {
            path: file.path().to_owned(),
            name: self.resolved.definitions[id.0].name.clone(),
            start: declaration.start(),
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
                let span = self.function_definition(DefId(index))?;
                let file = self.sources.file(span.file()).ok()?;
                (def.name == function.name
                    && span.start() == function.start
                    && file.path() == function.path)
                    .then_some((DefId(index), span))
            });
        let Some((target, declaration)) = target else {
            return Ok(vec![]);
        };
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
