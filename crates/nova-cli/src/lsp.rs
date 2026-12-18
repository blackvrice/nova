//! Language Server Protocol service over standard input and output.
mod analysis;
mod path;
mod rename;
mod transport;

use crate::Failure;
use nova_source::{SourceDatabase, Utf16Position};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

const MAX_DOCUMENT: usize = 8 * 1024 * 1024;
const MAX_OPEN_BYTES: usize = 64 * 1024 * 1024;
const MAX_OPEN: usize = 128;

struct Document {
    uri: String,
    version: i64,
    text: String,
}

#[derive(Default)]
struct Server {
    documents: BTreeMap<PathBuf, Document>,
    source_cache: RefCell<nova_driver::SourceCache>,
    source_root: Option<PathBuf>,
    workspace_roots: Vec<PathBuf>,
}

fn local_document(params: &Value) -> Option<PathBuf> {
    let uri = params.pointer("/textDocument/uri")?.as_str()?;
    let path = path::decode(uri)?;
    if path.extension()? != "nova" {
        return None;
    }
    nova_driver::document_path(&path).ok()
}

fn source(path: &Path, text: &str) -> Option<SourceDatabase> {
    let mut sources = SourceDatabase::default();
    sources.add(path, text.to_owned()).ok()?;
    Some(sources)
}

impl Server {
    fn load(&self, entry: &Path) -> Result<nova_driver::Loaded, nova_driver::InputError> {
        let overlays = self
            .documents
            .iter()
            .map(|(path, document)| (path.clone(), document.text.as_str()))
            .collect();
        let manifest = entry
            .ancestors()
            .skip(1)
            .map(|dir| dir.join("nova.toml"))
            .find(|path| std::fs::symlink_metadata(path).is_ok());
        if let Some(manifest) = manifest {
            self.source_cache
                .borrow_mut()
                .load_package_document(entry, &manifest, &overlays)
        } else {
            self.source_cache
                .borrow_mut()
                .load(entry, self.source_root.as_deref(), &overlays)
        }
    }

    fn accept(&self, path: &Path, text: &str) -> bool {
        text.len() <= MAX_DOCUMENT
            && self
                .documents
                .iter()
                .filter(|(other, _)| *other != path)
                .map(|(_, document)| document.text.len())
                .sum::<usize>()
                + text.len()
                <= MAX_OPEN_BYTES
    }

    fn open(&mut self, params: &Value) -> Option<()> {
        let path = local_document(params)?;
        let document = params.get("textDocument")?;
        let version = document.get("version")?.as_i64()?;
        let text = document.get("text")?.as_str()?;
        if self.documents.contains_key(&path)
            || self.documents.len() >= MAX_OPEN
            || !self.accept(&path, text)
        {
            return None;
        }
        self.documents.insert(
            path,
            Document {
                version,
                text: text.into(),
                uri: document.get("uri")?.as_str()?.into(),
            },
        );
        Some(())
    }

    fn change(&mut self, params: &Value) -> Option<()> {
        let path = local_document(params)?;
        let version = params.pointer("/textDocument/version")?.as_i64()?;
        let before = self.documents.get(&path)?;
        if version <= before.version {
            return None;
        }
        let mut text = before.text.clone();
        for edit in params.get("contentChanges")?.as_array()? {
            let replacement = edit.get("text")?.as_str()?;
            if let Some(range) = edit.get("range") {
                let sources = source(&path, &text)?;
                let file = sources.file(nova_source::FileId::from_raw(0)).ok()?;
                let start = file
                    .byte_from_utf16(analysis::position(range.get("start")?)?)
                    .ok()?;
                let end = file
                    .byte_from_utf16(analysis::position(range.get("end")?)?)
                    .ok()?;
                if start > end || text.len() - (end - start) + replacement.len() > MAX_DOCUMENT {
                    return None;
                }
                text.replace_range(start..end, replacement);
            } else {
                if replacement.len() > MAX_DOCUMENT {
                    return None;
                }
                text = replacement.to_owned();
            }
        }
        if !self.accept(&path, &text) {
            return None;
        }
        let document = self.documents.get_mut(&path)?;
        document.text = text;
        document.version = version;
        Some(())
    }

    fn publish(&self, output: &mut impl Write) -> io::Result<()> {
        for (path, document) in &self.documents {
            let diagnostics: Vec<Value> = match self.load(path) {
                Ok(loaded) => {
                    let (sources, diagnostics) = analysis::diagnostics(loaded);
                    diagnostics
                        .into_iter()
                        .filter(|d| d.primary.span.file() == nova_source::FileId::from_raw(0))
                        .filter_map(|d| analysis::render_diagnostic(&sources, d))
                        .collect()
                }
                Err(error) => vec![json!({
                    "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
                    "code":format!("N{:04}",error.code),
                    "source":"nova","severity":1,"message":error.message,
                })],
            };
            transport::send(
                output,
                &json!({
                    "jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
                    "params":{"uri":document.uri, "version":document.version, "diagnostics":diagnostics}
                }),
            )?;
        }
        Ok(())
    }

    fn formatting(&self, path: &Path) -> Option<Value> {
        let document = self.documents.get(path)?;
        let formatted = crate::format::format_source(path, &document.text).ok()?;
        if formatted == document.text {
            return Some(json!([]));
        }
        let sources = source(path, &document.text)?;
        let file = sources.file(nova_source::FileId::from_raw(0)).ok()?;
        let end = analysis::render_position(file.utf16_position(document.text.len()).ok()?);
        Some(json!([{
            "range": {"start": analysis::render_position(Utf16Position{line:0,character:0}), "end":end},
            "newText":formatted
        }]))
    }

    fn quick_fixes(&self, params: &Value) -> Option<Value> {
        if params
            .pointer("/context/only")
            .and_then(Value::as_array)
            .is_some_and(|only| !only.iter().any(|kind| kind == "quickfix"))
        {
            return Some(json!([]));
        }
        let path = local_document(params)?;
        let document = self.documents.get(&path)?;
        let Ok(loaded) = self.load(&path) else {
            return Some(json!([]));
        };
        let (sources, diagnostics) = analysis::diagnostics(loaded);
        let entry = nova_source::FileId::from_raw(0);
        let file = sources.file(entry).ok()?;
        let start = file
            .byte_from_utf16(analysis::position(params.pointer("/range/start")?)?)
            .ok()?;
        let end = file
            .byte_from_utf16(analysis::position(params.pointer("/range/end")?)?)
            .ok()?;
        if start > end {
            return None;
        }
        let mut actions = Vec::new();
        for diagnostic in diagnostics {
            let span = diagnostic.primary.span;
            if span.file() != entry
                || span.end() < start
                || span.start() > end
                || (start != end && (span.end() == start || span.start() == end))
            {
                continue;
            }
            for suggestion in &diagnostic.suggestions {
                use nova_diagnostics::Applicability;
                if suggestion.span.file() != entry
                    || !matches!(
                        suggestion.applicability,
                        Applicability::MaybeIncorrect | Applicability::MachineApplicable
                    )
                {
                    continue;
                }
                actions.push(json!({
                    "title":suggestion.message,"kind":"quickfix",
                    "isPreferred":suggestion.applicability==Applicability::MachineApplicable,
                    "diagnostics":[analysis::render_diagnostic(&sources,diagnostic.clone())?],
                    "edit":{"documentChanges":[{
                        "textDocument":{"uri":document.uri,"version":document.version},
                        "edits":[{"range":analysis::range(&sources,suggestion.span)?,"newText":suggestion.replacement}]
                    }]}
                }));
            }
        }
        Some(Value::Array(actions))
    }

    fn query(&self, method: &str, params: &Value) -> Option<Value> {
        let path = local_document(params)?;
        if method == "textDocument/formatting" {
            return self.formatting(&path);
        }
        let position = analysis::position(params.get("position")?)?;
        let loaded = self.load(&path).ok()?;
        if method == "textDocument/completion" && loaded.module.is_none() {
            let symbols = analysis::Symbols::recover_completion(loaded.sources)?;
            return Some(json!({
                "isIncomplete": true,
                "items": symbols.completion(symbols.byte(position)?)
            }));
        }
        let symbols = analysis::Symbols::new(loaded)?;
        let byte = symbols.byte(position)?;
        match method {
            "textDocument/hover" => symbols.hover(byte),
            "textDocument/definition" => symbols.definition(byte),
            "textDocument/prepareRename" => symbols.prepare_rename(byte),
            "textDocument/references" => symbols.references(
                byte,
                params
                    .pointer("/context/includeDeclaration")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
            "textDocument/completion" => Some(symbols.completion(byte)),
            _ => None,
        }
    }
}

impl Server {
    fn rename(&self, params: &Value) -> Result<Value, &'static str> {
        let path = local_document(params).ok_or("invalid Nova document")?;
        let document = self.documents.get(&path).ok_or("document is not open")?;
        let position = params
            .get("position")
            .and_then(analysis::position)
            .ok_or("invalid position")?;
        let new_name = params
            .get("newName")
            .and_then(Value::as_str)
            .ok_or("missing newName")?;
        let loaded = self.load(&path).map_err(|_| "could not analyze document")?;
        let symbols = analysis::Symbols::new(loaded).ok_or("could not resolve names")?;
        let byte = symbols.byte(position).ok_or("invalid UTF-16 position")?;
        if let Some(symbol) = symbols.renamed_symbol(byte, new_name)? {
            return self.rename_symbol(&path, &symbol, new_name);
        }
        let edits = symbols.rename(byte, new_name)?;
        Ok(json!({"documentChanges":[{
            "textDocument":{"uri":document.uri,"version":document.version},
            "edits":edits
        }]}))
    }
}

fn error(writer: &mut impl Write, id: &Value, code: i32, message: &str) -> io::Result<()> {
    transport::send(
        writer,
        &json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}),
    )
}

fn reply(writer: &mut impl Write, id: &Value, result: Value) -> io::Result<()> {
    transport::send(writer, &json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn answer(
    server: &Server,
    output: &mut impl Write,
    id: &Value,
    method: &str,
    params: &Value,
    cancellation: &transport::Cancellation,
) -> io::Result<()> {
    if cancellation.is_cancelled() {
        cancellation.finish();
        return error(output, id, -32800, "Request cancelled");
    }
    let result = match method {
        "textDocument/codeAction" => server
            .quick_fixes(params)
            .ok_or((-32602, "Invalid quick fix range or document")),
        "workspace/symbol" => server
            .search_symbols(params, cancellation)
            .map_err(|message| (-32602, message)),
        "textDocument/documentSymbol" => server
            .document_symbols(params)
            .ok_or((-32602, "Expected an open document")),
        "textDocument/formatting"
        | "textDocument/hover"
        | "textDocument/definition"
        | "textDocument/references"
        | "textDocument/completion"
        | "textDocument/prepareRename" => Ok(server.query(method, params).unwrap_or(Value::Null)),
        "textDocument/rename" => server.rename(params).map_err(|message| (-32602, message)),
        _ => Err((-32601, "Method not found")),
    };
    if cancellation.finish() {
        return error(output, id, -32800, "Request cancelled");
    }
    match result {
        Ok(value) => reply(output, id, value),
        Err((code, message)) => error(output, id, code, message),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Uninitialized,
    Serving,
    Shutdown,
}

fn serve(
    input: Receiver<io::Result<transport::Message>>,
    output: &mut impl Write,
) -> io::Result<u8> {
    let mut server = Server::default();
    let mut phase = Phase::Uninitialized;
    for message in input {
        let transport::Message::Parsed {
            value: message,
            cancellation,
        } = message?
        else {
            error(output, &Value::Null, -32700, "Parse error")?;
            continue;
        };
        let id = message.get("id");
        let method = message.get("method").and_then(Value::as_str);
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
            || method.is_none()
            || id.is_some_and(|id| !id.is_i64() && !id.is_string())
        {
            error(output, &Value::Null, -32600, "Invalid Request")?;
            continue;
        }
        let method = method.unwrap();
        let params = message.get("params").unwrap_or(&Value::Null);
        if id.is_none() && method == "exit" {
            return Ok(u8::from(phase != Phase::Shutdown));
        }
        if let Some(id) = id {
            if phase == Phase::Shutdown {
                error(output, id, -32600, "Server is shutting down")?;
            } else if phase == Phase::Uninitialized {
                if method == "initialize" {
                    server.workspace_roots = rename::workspace_roots(params);
                    server.source_root = params
                        .pointer("/initializationOptions/sourceRootUri")
                        .and_then(Value::as_str)
                        .and_then(path::decode)
                        .and_then(|root| root.canonicalize().ok());
                    if params
                        .pointer("/initializationOptions/disableSourceCache")
                        .and_then(Value::as_bool)
                        == Some(true)
                    {
                        server.source_cache = RefCell::new(nova_driver::SourceCache::uncached());
                    }
                    phase = Phase::Serving;
                    reply(
                        output,
                        id,
                        json!({
                            "capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":2},
                            "codeActionProvider":{"codeActionKinds":["quickfix"]},"documentSymbolProvider":true,"workspaceSymbolProvider":true,"documentFormattingProvider":true,"hoverProvider":true,"definitionProvider":true,
                        "referencesProvider":true,"completionProvider":{},"renameProvider":{"prepareProvider":true}},
                            "serverInfo":{"name":"nova","version":env!("CARGO_PKG_VERSION")}
                        }),
                    )?;
                } else {
                    error(output, id, -32002, "Server not initialized")?;
                }
            } else {
                match method {
                    "shutdown" => {
                        phase = Phase::Shutdown;
                        reply(output, id, Value::Null)?;
                    }
                    _ => answer(
                        &server,
                        output,
                        id,
                        method,
                        params,
                        cancellation.as_deref().expect("validated request"),
                    )?,
                }
            }
            continue;
        }
        if phase != Phase::Serving {
            continue;
        }
        let changed = match method {
            "textDocument/didOpen" => server.open(params).is_some(),
            "textDocument/didChange" => server.change(params).is_some(),
            "textDocument/didClose" => {
                if let Some(document) =
                    local_document(params).and_then(|path| server.documents.remove(&path))
                {
                    transport::send(
                        output,
                        &json!({
                            "jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
                            "params":{"uri":document.uri,"diagnostics":[]}
                        }),
                    )?;
                    true
                } else {
                    false
                }
            }
            "textDocument/didSave" | "workspace/didChangeWatchedFiles" => true,
            _ => false,
        };
        if changed {
            server.publish(output)?;
        }
    }
    Ok(u8::from(phase != Phase::Shutdown))
}

pub(super) fn run() -> Result<u8, Failure> {
    let (sender, input) = mpsc::sync_channel(transport::PENDING_MESSAGES);
    std::thread::Builder::new()
        .name("nova-lsp-input".to_owned())
        .spawn(move || {
            if let Err(error) = transport::receive(&mut io::stdin().lock(), &sender) {
                let _ = sender.send(Err(error));
            }
        })
        .map_err(|error| (3, format!("language server input: {error}")))?;
    serve(input, &mut io::stdout().lock())
        .map_err(|error| (3, format!("language server I/O: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn cancelled_queued_requests_return_one_error_and_preserve_other_ids() {
        let request = |id, method| json!({"jsonrpc":"2.0","id":id,"method":method});
        let notification =
            |method, params| json!({"jsonrpc":"2.0","method":method,"params":params});
        let frames = [
            request(json!(1), "initialize"),
            request(json!(7), "textDocument/hover"),
            request(json!("7"), "textDocument/hover"),
            notification("$/cancelRequest", json!({"id":7})),
            notification("$/cancelRequest", json!({"id":8})),
            request(json!(8), "textDocument/completion"),
            request(json!(9), "shutdown"),
            notification("exit", Value::Null),
        ];
        let mut wire = Vec::new();
        for frame in &frames {
            transport::send(&mut wire, frame).unwrap();
        }
        let (sender, input) = mpsc::sync_channel(frames.len());
        transport::receive(&mut Cursor::new(wire), &sender).unwrap();
        drop(sender);
        let mut output = Vec::new();
        assert_eq!(serve(input, &mut output).unwrap(), 0);
        let mut output = Cursor::new(output);
        let mut responses = Vec::new();
        while let Some(bytes) = transport::read(&mut output).unwrap() {
            responses.push(serde_json::from_slice::<Value>(&bytes).unwrap());
        }
        assert_eq!(responses.len(), 5);
        assert_eq!(responses[1]["id"], 7);
        assert_eq!(responses[1]["error"]["code"], -32800);
        assert!(responses[1].get("result").is_none());
        for (response, id) in [(2, json!("7")), (3, json!(8)), (4, json!(9))] {
            assert_eq!(responses[response]["id"], id);
            assert_eq!(responses[response].get("result"), Some(&Value::Null));
        }
    }
}
