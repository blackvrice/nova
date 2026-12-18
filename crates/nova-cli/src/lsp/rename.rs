use super::{analysis, path, Server};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_WORKSPACE_ENTRIES: usize = 16_384;
const MAX_WORKSPACE_BYTES: usize = 64 * 1024 * 1024;

pub(super) fn workspace_roots(params: &Value) -> Vec<PathBuf> {
    let folders = params
        .get("workspaceFolders")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|folder| folder.get("uri"));
    folders
        .chain(params.get("rootUri"))
        .filter_map(|uri| path::decode(uri.as_str()?))
        .filter_map(|path| path.canonicalize().ok())
        .filter(|path| path.is_dir())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn excluded(path: &Path) -> bool {
    path.iter().any(|part| {
        part.to_str().is_some_and(|name| {
            [".git", ".nova-cache", "target"]
                .iter()
                .any(|excluded| name.eq_ignore_ascii_case(excluded))
        })
    })
}

fn workspace_files(roots: &[PathBuf]) -> Result<BTreeSet<PathBuf>, &'static str> {
    let mut todo = roots.to_vec();
    let mut visited = BTreeSet::new();
    let mut files = BTreeSet::new();
    let mut remaining = MAX_WORKSPACE_ENTRIES;
    while let Some(dir) = todo.pop() {
        if !visited.insert(dir.clone()) {
            continue;
        }
        for entry in std::fs::read_dir(dir).map_err(|_| "could not read the rename workspace")? {
            remaining = remaining
                .checked_sub(1)
                .ok_or("rename workspace is too large")?;
            let entry = entry.map_err(|_| "could not read a workspace entry")?;
            let kind = entry
                .file_type()
                .map_err(|_| "could not inspect a workspace entry")?;
            let file = entry.path();
            if kind.is_dir() && !excluded(Path::new(&entry.file_name())) {
                let canonical = file
                    .canonicalize()
                    .map_err(|_| "could not resolve workspace directory")?;
                if roots.iter().any(|root| canonical.starts_with(root)) {
                    todo.push(canonical);
                }
            } else if kind.is_file() && file.extension().is_some_and(|ext| ext == "nova") {
                files.insert(
                    file.canonicalize()
                        .map_err(|_| "could not resolve workspace document")?,
                );
            }
        }
    }
    Ok(files)
}

impl Server {
    pub(super) fn rename_symbol(
        &self,
        entry: &Path,
        symbol: &analysis::WorkspaceSymbol,
        new_name: &str,
    ) -> Result<Value, &'static str> {
        if symbol.name == new_name {
            return Ok(json!({"documentChanges": []}));
        }
        let fallback = self
            .source_root
            .as_deref()
            .or_else(|| {
                entry
                    .ancestors()
                    .skip(1)
                    .find(|dir| dir.join("nova.toml").is_file())
            })
            .or_else(|| entry.parent())
            .ok_or("document has no workspace directory")?
            .to_owned();
        let roots = if self.workspace_roots.is_empty() {
            std::slice::from_ref(&fallback)
        } else {
            &self.workspace_roots
        };
        let in_workspace = |path: &Path| {
            roots.iter().any(|root| {
                path.strip_prefix(root)
                    .is_ok_and(|relative| !excluded(relative))
            })
        };
        if !in_workspace(entry) || !in_workspace(&symbol.path) {
            return Err("symbol definition is outside the rename workspace");
        }
        let mut files = workspace_files(roots)?;
        files.retain(|path| in_workspace(path));
        files.extend(
            self.documents
                .keys()
                .filter(|path| in_workspace(path))
                .cloned(),
        );

        let mut remaining = MAX_WORKSPACE_BYTES;
        let mut changes = Vec::new();
        let mut found_definition = false;
        for file in files {
            let document = self.documents.get(&file);
            let disk;
            let text = match document {
                Some(document) => document.text.as_str(),
                None => {
                    let mut text = String::new();
                    std::fs::File::open(&file)
                        .and_then(|file| file.take(remaining as u64 + 1).read_to_string(&mut text))
                        .map_err(|_| "could not read a workspace document for rename")?;
                    disk = text;
                    &disk
                }
            };
            remaining = remaining
                .checked_sub(text.len())
                .ok_or("rename workspace is too large")?;
            if !text.contains(&symbol.name) {
                continue;
            }
            let loaded = self
                .load(&file)
                .map_err(|_| "could not analyze a workspace rename candidate")?;
            let symbols = analysis::Symbols::new(loaded)
                .ok_or("workspace rename candidate has invalid syntax or imports")?;
            let edits = symbols.workspace_edits(symbol, new_name)?;
            if edits.is_empty() {
                continue;
            }
            found_definition |= file == symbol.path;
            let uri = document
                .map(|document| document.uri.clone())
                .or_else(|| path::encode(&file))
                .ok_or("workspace document has no file URI")?;
            changes.push(json!({
                "textDocument": {"uri": uri, "version": document.map(|document| document.version)},
                "edits": edits
            }));
        }
        if !found_definition {
            return Err("workspace rename could not find the symbol declaration");
        }
        Ok(json!({"documentChanges": changes}))
    }
}

impl Server {
    pub(super) fn document_symbols(&self, params: &Value) -> Option<Value> {
        let file = super::local_document(params)?;
        let sources = super::source(&file, &self.documents.get(&file)?.text)?;
        Some(Value::Array(analysis::declarations(sources, "")))
    }

    pub(super) fn search_symbols(
        &self,
        params: &Value,
        cancellation: &super::transport::Cancellation,
    ) -> Result<Value, &'static str> {
        let query = params
            .get("query")
            .and_then(Value::as_str)
            .ok_or("Expected a symbol query")?
            .to_lowercase();
        let roots = &self.workspace_roots;
        let mut files = workspace_files(roots)?;
        files.extend(
            self.documents
                .keys()
                .filter(|file| {
                    roots.is_empty()
                        || roots.iter().any(|root| {
                            file.strip_prefix(root)
                                .is_ok_and(|relative| !excluded(relative))
                        })
                })
                .cloned(),
        );
        let mut remaining = MAX_WORKSPACE_BYTES;
        let mut results = Vec::new();
        for file in files {
            if cancellation.is_cancelled() {
                break;
            }
            let mut disk = String::new();
            let text = if let Some(document) = self.documents.get(&file) {
                &document.text
            } else {
                std::fs::File::open(&file)
                    .and_then(|input| {
                        input
                            .take(remaining.min(super::MAX_DOCUMENT) as u64 + 1)
                            .read_to_string(&mut disk)
                    })
                    .map_err(|_| "Could not read workspace source")?;
                &disk
            };
            remaining = remaining
                .checked_sub(text.len())
                .ok_or("Symbol search exceeds workspace size limit")?;
            if text.len() > super::MAX_DOCUMENT {
                return Err("Source exceeds document size limit");
            }
            if let Some(sources) = super::source(&file, text) {
                results.extend(analysis::declarations(sources, &query));
            }
        }
        Ok(Value::Array(results))
    }
}
