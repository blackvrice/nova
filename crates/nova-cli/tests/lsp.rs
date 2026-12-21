use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "../src/lsp/path.rs"]
mod file_uri;

fn uri(path: &Path) -> String {
    let uri = file_uri::encode(path).unwrap();
    assert_eq!(
        nova_driver::document_path(&file_uri::decode(&uri).unwrap()).unwrap(),
        path
    );
    uri
}

fn workspace() -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::current_dir()
        .unwrap()
        .join("../../target/lsp-tests")
        .join(format!("{}-{time}-{id}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

fn request(id: u32, method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
}

fn notify(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}

fn open(uri: &str, version: i64, text: &str) -> Value {
    notify(
        "textDocument/didOpen",
        json!({"textDocument":{"uri":uri,"languageId":"nova","version":version,"text":text}}),
    )
}

fn messages(input: Vec<Value>) -> Vec<Value> {
    let mut process = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NOVA_CLANG", "missing")
        .spawn()
        .unwrap();
    let mut tx = process.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        for frame in input {
            let bytes = serde_json::to_vec(&frame).unwrap();
            write!(tx, "Content-Length: {}\r\n\r\n", bytes.len()).unwrap();
            tx.write_all(&bytes).unwrap();
        }
    });
    let output = process.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let mut bytes = output.stdout.as_slice();
    let mut frames = vec![];
    while !bytes.is_empty() {
        let mut header = String::new();
        bytes.read_line(&mut header).unwrap();
        let length = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap();
        header.clear();
        bytes.read_line(&mut header).unwrap();
        assert_eq!(header, "\r\n");
        let mut payload = vec![0; length];
        bytes.read_exact(&mut payload).unwrap();
        frames.push(serde_json::from_slice(&payload).unwrap());
    }
    frames
}

fn result(frames: &[Value], id: u32) -> &Value {
    &frames.iter().find(|m| m["id"] == id).expect("reply")["result"]
}

#[test]
fn lsp_tracks_unsaved_utf16_edits_and_discards_older_document_versions() {
    let root = workspace();
    let path = root.join("new.nova");
    let uri = uri(&path);
    let text = "func main(){print(\"🙂\");oops()}\r\n";
    let start = text[..text.find("oops").unwrap()].encode_utf16().count();
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&uri, 1, text),
        notify(
            "textDocument/didChange",
            json!({
                "textDocument":{"uri":uri,"version":2},
                "contentChanges":[{"range":{"start":{"line":0,"character":start},"end":{"line":0,"character":start+6}},"text":"print(\"ok\")"}]
            }),
        ),
        notify(
            "textDocument/didChange",
            json!({
                "textDocument":{"uri":uri,"version":1},
                "contentChanges":[{"text":"wrong"}]
            }),
        ),
        request(
            2,
            "textDocument/formatting",
            json!({"textDocument":{"uri":uri},"options":{"tabSize":4,"insertSpaces":true}}),
        ),
        notify("textDocument/didClose", json!({"textDocument":{"uri":uri}})),
        request(3, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(
        result(&frames, 1)["capabilities"]["positionEncoding"],
        "utf-16"
    );
    let published: Vec<_> = frames
        .iter()
        .filter(|frame| frame["method"] == "textDocument/publishDiagnostics")
        .collect();
    assert_eq!(published.len(), 3, "{frames:?}");
    assert_eq!(published[0]["params"]["version"], 1);
    assert_eq!(
        published[0]["params"]["diagnostics"][0]["range"]["start"],
        json!({"line":0,"character":start})
    );
    assert_eq!(published[1]["params"]["version"], 2);
    assert_eq!(published[1]["params"]["diagnostics"], json!([]));
    assert_eq!(published[2]["params"]["diagnostics"], json!([]));
    let edit = &result(&frames, 2)[0];
    assert_eq!(edit["range"]["end"], json!({"line":1,"character":0}));
    assert_eq!(
        edit["newText"],
        "func main() {\n    print(\"🙂\");\n    print(\"ok\")\n}\n"
    );
    assert!(!path.exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lsp_completes_visible_names_in_latest_incomplete_buffer() {
    let root = workspace();
    let path = root.join("completion.nova");
    std::fs::write(&path, "func main() { let diskOnly = 0 }").unwrap();
    let uri = uri(&path);
    let first = "func main() {\r\n    let 이전 = 1\r\n    print(\"🙂\"); print(이";
    let second = "func main() {\r\n    let 현재 = 1\r\n    print(\"🙂\"); print(현";
    let destructuring = "    let (left, right) = (현재, 2)";
    let valid = format!("{second}재)\r\n{destructuring}\r\n    let later = 2\r\n}}");
    let selection = json!({
        "textDocument":{"uri":uri},
        "position":{"line":2,"character":second.lines().last().unwrap().encode_utf16().count()}
    });
    let replace = |version, text: &str| {
        notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":uri,"version":version},"contentChanges":[{"text":text}]}),
        )
    };
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&uri, 1, first),
        request(2, "textDocument/completion", selection.clone()),
        replace(2, second),
        request(3, "textDocument/completion", selection.clone()),
        request(
            4,
            "textDocument/prepareRename",
            json!({"textDocument":{"uri":uri},"position":{"line":1,"character":8}}),
        ),
        replace(3, &valid),
        request(5, "textDocument/completion", selection),
        request(
            6,
            "textDocument/completion",
            json!({
                "textDocument":{"uri":uri},
                "position":{"line":3,"character":destructuring.find("현재").unwrap()}
            }),
        ),
        request(7, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    let labels = |items: &Value| {
        items
            .as_array()
            .expect("completion items")
            .iter()
            .map(|item| item["label"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for (id, expected) in [(2, "이전"), (3, "현재")] {
        let partial = result(&frames, id);
        assert_eq!(partial["isIncomplete"], true, "{frames:?}");
        let names = labels(&partial["items"]);
        assert!(names.iter().any(|name| name == expected), "{names:?}");
        assert!(!names.iter().any(|name| name == "diskOnly"), "{names:?}");
        assert!(
            names
                .iter()
                .all(|name| !["이전", "현재"].contains(&name.as_str()) || name == expected),
            "{names:?}"
        );
    }
    assert_eq!(result(&frames, 4), &Value::Null);
    let names = labels(result(&frames, 5));
    assert!(names.iter().any(|name| name == "현재"), "{names:?}");
    assert!(!names.iter().any(|name| name == "later"), "{names:?}");
    let in_initializer = labels(result(&frames, 6));
    assert!(in_initializer.iter().any(|name| name == "현재"));
    assert!(in_initializer
        .iter()
        .all(|name| !["left", "right"].contains(&name.as_str())));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lsp_rename_returns_versioned_edits_and_rejects_scope_collisions() {
    let root = workspace();
    let path = root.join("rename.nova");
    let uri = uri(&path);
    let code = "func f()->int{ let x=1; let occupied=2; return x+occupied }";
    let position = json!({"line":0,"character":code.find("x=").unwrap()});
    let selection = json!({"textDocument":{"uri":uri},"position":position});
    let rename =
        |name: &str| json!({"textDocument":{"uri":uri},"position":position,"newName":name});
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&uri, 7, code),
        request(2, "textDocument/prepareRename", selection),
        request(3, "textDocument/rename", rename("변수")),
        request(4, "textDocument/rename", rename("occupied")),
        request(5, "textDocument/rename", rename("return")),
        request(6, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "x");
    let changes = &result(&frames, 3)["documentChanges"][0];
    assert_eq!(changes["textDocument"], json!({"uri":uri,"version":7}));
    assert_eq!(changes["edits"].as_array().unwrap().len(), 2);
    let usages = changes["edits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["range"]["start"]["character"].as_u64().unwrap() as usize)
        .collect::<Vec<_>>();
    assert_eq!(usages, [code.find("x=").unwrap(), code.find("x+").unwrap()]);
    assert_eq!(changes["edits"][0]["newText"], "변수");
    for id in [4, 5] {
        let failure = frames.iter().find(|frame| frame["id"] == id).unwrap();
        assert_eq!(failure["error"]["code"], -32602);
    }
    assert!(!path.exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn rename_captured_local_edits_only_bound_identifiers() {
    let root = workspace();
    let uri = uri(&root.join("capture.nova"));
    for (mode, expression) in [
        ("change ", "x=x+1"),
        ("take ", "print(\"{x}\")"),
        ("", "print(\"{x}\")"),
    ] {
        let code = format!("func f(){{var x=1;let g=lambda [{mode}x]()=>{{{expression}}};g()}}");
        let start = code.find("x]").unwrap();
        let selection = json!({"textDocument":{"uri":uri},"position":{"line":0,"character":start}});
        let mut rename = selection.clone();
        rename["newName"] = json!("번호");
        let frames = messages(vec![
            request(1, "initialize", json!({})),
            open(&uri, 3, &code),
            request(2, "textDocument/prepareRename", selection),
            request(3, "textDocument/rename", rename),
            request(4, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ]);
        assert_eq!(result(&frames, 2)["range"]["start"]["character"], start);
        let edits = result(&frames, 3)["documentChanges"][0]["edits"]
            .as_array()
            .unwrap();
        let mut updated = code.clone();
        for edit in edits.iter().rev() {
            let range = &edit["range"];
            let from = range["start"]["character"].as_u64().unwrap() as usize;
            let to = range["end"]["character"].as_u64().unwrap() as usize;
            updated.replace_range(from..to, edit["newText"].as_str().unwrap());
        }
        assert_eq!(updated, code.replace('x', "번호"));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lambda_parameter_rename_follows_nested_captures_and_call_labels() {
    let root = workspace();
    let path = root.join("lambda.nova");
    let document = uri(&path);
    let code = "func f(){let base=1;let a=lambda [base](x:int)=>{let inner=lambda [x]()=>x;return inner()+base};let b=lambda(x:int)=>x;let n=a(x:1)+b(x:2)}";
    let select =
        |at: usize| json!({"textDocument":{"uri":document},"position":{"line":0,"character":at}});
    let rename = |at, name| {
        let mut params = select(at);
        params["newName"] = json!(name);
        params
    };
    let label = code.find("x:1").unwrap();
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&document, 5, code),
        request(2, "textDocument/prepareRename", select(label)),
        request(3, "textDocument/rename", rename(label, "delta")),
        request(
            4,
            "textDocument/rename",
            rename(code.find("x:int").unwrap(), "base"),
        ),
        request(
            5,
            "textDocument/rename",
            rename(code.find("[x]").unwrap() + 1, "delta"),
        ),
        request(6, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "x");
    assert_eq!(result(&frames, 3), result(&frames, 5));
    assert!(frames
        .iter()
        .any(|frame| frame["id"] == 4 && frame["error"]["code"] == -32602));
    let edits = result(&frames, 3)["documentChanges"][0]["edits"]
        .as_array()
        .unwrap();
    let mut updated = code.to_owned();
    for edit in edits.iter().rev() {
        let from = edit["range"]["start"]["character"].as_u64().unwrap() as usize;
        let to = edit["range"]["end"]["character"].as_u64().unwrap() as usize;
        updated.replace_range(from..to, edit["newText"].as_str().unwrap());
    }
    assert_eq!(
        updated,
        code.replacen('x', "delta", 3)
            .replace("a(x:1)", "a(delta:1)")
    );
    std::fs::write(&path, updated).unwrap();
    assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&path)
        .status()
        .unwrap()
        .success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn returned_closure_rename_uses_first_branch_labels_across_modules() {
    let root = workspace();
    let library = root.join("factory.nova");
    let main = root.join("main.nova");
    let definition = "public func make(flag:bool)->func(int)->int{if flag{return lambda(x)=>x+1}return lambda(x)=>x-1}";
    let caller = "use factory::make as choose\nfunc main(){let op=choose(false);let n=op(x:42)}";
    std::fs::write(&library, definition).unwrap();
    let params = |uri: String, line, character| {
        json!({
            "textDocument":{"uri":uri},"position":{"line":line,"character":character},"newName":"amount"
        })
    };
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&uri(&main), 2, caller),
        request(
            2,
            "textDocument/rename",
            params(
                uri(&main),
                1,
                caller.lines().nth(1).unwrap().find("x:42").unwrap(),
            ),
        ),
        open(&uri(&library), 3, definition),
        request(
            3,
            "textDocument/rename",
            params(uri(&library), 0, definition.find("x)").unwrap()),
        ),
        request(
            4,
            "textDocument/rename",
            params(uri(&library), 0, definition.rfind("x)").unwrap()),
        ),
        request(5, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    for id in [2, 3] {
        let changes = result(&frames, id)["documentChanges"].as_array().unwrap();
        assert_eq!(changes.len(), 2);
        for change in changes {
            let is_main = change["textDocument"]["uri"] == uri(&main);
            let source = if is_main { caller } else { definition };
            let mut updated = source.to_owned();
            for edit in change["edits"].as_array().unwrap().iter().rev() {
                let offset = if is_main {
                    source.find('\n').unwrap() + 1
                } else {
                    0
                };
                let byte = |side: &str| {
                    offset + edit["range"][side]["character"].as_u64().unwrap() as usize
                };
                updated.replace_range(
                    byte("start")..byte("end"),
                    edit["newText"].as_str().unwrap(),
                );
            }
            assert_eq!(updated, source.replacen('x', "amount", 2));
            std::fs::write(if is_main { &main } else { &library }, updated).unwrap();
        }
    }
    let other = result(&frames, 4)["documentChanges"].as_array().unwrap();
    assert_eq!(other.len(), 1);
    assert_eq!(
        other[0]["edits"][0]["range"]["start"]["character"],
        definition.rfind("x)").unwrap()
    );
    assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .status()
        .unwrap()
        .success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn parameter_rename_tracks_alias_labels_and_captures() {
    let root = workspace();
    let library = root.join("helper.nova");
    let main = root.join("main.nova");
    let definition =
        "public func add(x:int,y:int)->int{let g=lambda [x,y]()=>x+y;return g()}".to_owned();
    std::fs::write(&library, &definition).unwrap();
    let code = "use helper::add as sum\nfunc main(){let x=3;let n=sum(y:1,x:x)}";
    let main_uri = uri(&main);
    let selection = json!({"textDocument":{"uri":main_uri},"position":{"line":1,"character":code.lines().nth(1).unwrap().find("x:x").unwrap()}});
    let rename = |name| {
        let mut params = selection.clone();
        params["newName"] = json!(name);
        params
    };
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&main_uri, 9, code),
        request(2, "textDocument/prepareRename", selection.clone()),
        request(3, "textDocument/rename", rename("left")),
        request(4, "textDocument/rename", rename("y")),
        request(5, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "x", "{frames:?}");
    let changes = result(&frames, 3)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    for change in changes {
        let edits = change["edits"].as_array().unwrap();
        let caller = change["textDocument"]["uri"] == main_uri;
        let mut text = if caller {
            code.to_owned()
        } else {
            definition.clone()
        };
        let offset = if caller {
            code.find('\n').unwrap() + 1
        } else {
            0
        };
        for edit in edits.iter().rev() {
            let from = offset + edit["range"]["start"]["character"].as_u64().unwrap() as usize;
            let to = offset + edit["range"]["end"]["character"].as_u64().unwrap() as usize;
            text.replace_range(from..to, edit["newText"].as_str().unwrap());
        }
        assert_eq!(
            text,
            if caller {
                code.replace("x:x", "left:x")
            } else {
                definition.replace('x', "left")
            }
        );
        std::fs::write(if caller { &main } else { &library }, text).unwrap();
    }
    assert!(frames
        .iter()
        .any(|frame| frame["id"] == 4 && frame["error"]["code"] == -32602));
    assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .status()
        .unwrap()
        .success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn type_rename_covers_generic_constructors_aliases_and_interface_constraints() {
    let root = workspace();
    let path = root.join("types.nova");
    let code = "interface Tagged<T>{} struct Box<T> implements Tagged<T>{let n:T} type Wrapped<T>=Box<T>;func read<T>(item:T) where T implements Tagged<int>{} func main(){let v:Wrapped<int>=Box(4);read(v)}";
    for name in ["Tagged", "Box", "Wrapped"] {
        let selection = json!({"textDocument":{"uri":uri(&path)},"position":{"line":0,"character":code.find(name).unwrap()},"newName":"Changed"});
        let frames = messages(vec![
            request(1, "initialize", json!({"rootUri":uri(&root)})),
            open(&uri(&path), 1, code),
            request(2, "textDocument/rename", selection),
            request(3, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ]);
        let edits = result(&frames, 2)["documentChanges"][0]["edits"]
            .as_array()
            .unwrap();
        let mut updated = code.to_owned();
        for edit in edits.iter().rev() {
            let byte = |side: &str| edit["range"][side]["character"].as_u64().unwrap() as usize;
            updated.replace_range(
                byte("start")..byte("end"),
                edit["newText"].as_str().unwrap(),
            );
        }
        assert_eq!(updated, code.replace(name, "Changed"));
        std::fs::write(&path, updated).unwrap();
        assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .status()
            .unwrap()
            .success());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn interface_rename_updates_implementations_and_constrained_calls() {
    let root = workspace();
    let contract = root.join("contract.nova");
    let main = root.join("main.nova");
    let declaration = "public interface Readable{func read(self)->int}";
    let caller = "use contract::Readable as Source;struct A implements Source{let n:int;func read(self)->int{return self.n}} struct B implements Source{func read(self)->int{return 2}} func fetch<T>(v:T)->int where T implements Source{return v.read()} func main(){let n=A(1).read()+fetch(B())}";
    std::fs::write(&main, caller).unwrap();
    let selection = json!({"textDocument":{"uri":uri(&contract)},"position":{"line":0,"character":declaration.find("read").unwrap()}});
    let rename = |name| {
        let mut params = selection.clone();
        params["newName"] = json!(name);
        params
    };
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&uri(&contract), 2, declaration),
        request(2, "textDocument/prepareRename", selection.clone()),
        request(3, "textDocument/rename", rename("load")),
        request(4, "textDocument/rename", rename("n")),
        request(5, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "read", "{frames:?}");
    assert!(frames
        .iter()
        .any(|frame| frame["id"] == 4 && frame["error"]["code"] == -32602));
    let changes = result(&frames, 3)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    for (path, original) in [(&main, caller), (&contract, declaration)] {
        let change = changes
            .iter()
            .find(|change| change["textDocument"]["uri"] == uri(path))
            .unwrap();
        let mut updated = original.to_owned();
        for edit in change["edits"].as_array().unwrap().iter().rev() {
            let byte = |side: &str| edit["range"][side]["character"].as_u64().unwrap() as usize;
            updated.replace_range(
                byte("start")..byte("end"),
                edit["newText"].as_str().unwrap(),
            );
        }
        assert_eq!(updated, original.replace("read", "load"));
        std::fs::write(path, updated).unwrap();
    }
    assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .status()
        .unwrap()
        .success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn method_rename_uses_receiver_identity_and_preserves_interface_contracts() {
    let root = workspace();
    let main = root.join("main.nova");
    let library = root.join("library.nova");
    let source = "use library::Item as Value;interface Read{func read(self)->int} struct Other implements Read{func read(self)->int{return 0}} func main(){let a=Value(3);let b=Other();let n=a.read()+b.read()}";
    let definition = "public struct Item{public let n:int;public func read(self)->int{return self.n}public func twice(self)->int{return self.read()*2}}";
    std::fs::write(&library, definition).unwrap();
    let selection = json!({"textDocument":{"uri":uri(&main)},"position":{"line":0,"character":source.find("a.read").unwrap()+2}});
    let rename = |name| {
        let mut params = selection.clone();
        params["newName"] = json!(name);
        params
    };
    let mut contract = rename("load");
    contract["position"]["character"] = json!(source.find("b.read").unwrap() + 2);
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&uri(&main), 4, source),
        request(2, "textDocument/prepareRename", selection.clone()),
        request(3, "textDocument/rename", rename("load")),
        request(4, "textDocument/rename", rename("n")),
        request(5, "textDocument/rename", rename("twice")),
        request(6, "textDocument/rename", contract),
        request(7, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "read", "{frames:?}");
    for id in [4, 5, 6] {
        assert!(
            frames
                .iter()
                .any(|frame| frame["id"] == id && frame["error"]["code"] == -32602),
            "{id} {frames:?}"
        );
    }
    let changes = result(&frames, 3)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    for (path, original, expected) in [
        (&main, source, source.replace("a.read", "a.load")),
        (&library, definition, definition.replace("read", "load")),
    ] {
        let change = changes
            .iter()
            .find(|change| change["textDocument"]["uri"] == uri(path))
            .unwrap();
        let mut updated = original.to_owned();
        for edit in change["edits"].as_array().unwrap().iter().rev() {
            let byte = |side: &str| edit["range"][side]["character"].as_u64().unwrap() as usize;
            updated.replace_range(
                byte("start")..byte("end"),
                edit["newText"].as_str().unwrap(),
            );
        }
        assert_eq!(updated, expected);
        std::fs::write(path, updated).unwrap();
    }
    assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .status()
        .unwrap()
        .success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn workspace_type_rename_preserves_aliases_and_generic_shadowing() {
    let root = workspace();
    let main = root.join("main.nova");
    let library = root.join("palette.nova");
    let alias = root.join("other.nova");
    let source = "use palette::Color;func main(){let c:Color=Color::Blue(3);match c{Color::Red=>{},Color::Blue(n)=>{}}}";
    let declaration = "public enum Color{Red;Blue(int)} type Paint=Color;func id<Color>(x:Color)->Color{return x}";
    let aliased = "use palette::Color as Hue;func red()->Hue{return Hue::Red}";
    std::fs::write(&library, declaration).unwrap();
    std::fs::write(&alias, aliased).unwrap();
    let selection = json!({"textDocument":{"uri":uri(&main)},"position":{"line":0,"character":source.find("Color=Color").unwrap()}});
    let rename = |name| {
        let mut params = selection.clone();
        params["newName"] = json!(name);
        params
    };
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&uri(&main), 4, source),
        request(2, "textDocument/prepareRename", selection.clone()),
        request(3, "textDocument/rename", rename("Shade")),
        request(4, "textDocument/rename", rename("Paint")),
        request(5, "textDocument/rename", rename("int32")),
        request(6, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["placeholder"], "Color", "{frames:?}");
    for id in [4, 5] {
        assert!(frames
            .iter()
            .any(|frame| frame["id"] == id && frame["error"]["code"] == -32602));
    }
    let changes = result(&frames, 3)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 3);
    for (path, original, expected) in [
        (&main, source, source.replace("Color", "Shade")),
        (
            &library,
            declaration,
            declaration.replacen("Color", "Shade", 2),
        ),
        (&alias, aliased, aliased.replace("Color", "Shade")),
    ] {
        let change = changes
            .iter()
            .find(|change| change["textDocument"]["uri"] == uri(path))
            .unwrap();
        let mut updated = original.to_owned();
        for edit in change["edits"].as_array().unwrap().iter().rev() {
            let byte = |side: &str| edit["range"][side]["character"].as_u64().unwrap() as usize;
            updated.replace_range(
                byte("start")..byte("end"),
                edit["newText"].as_str().unwrap(),
            );
        }
        assert_eq!(updated, expected);
        std::fs::write(path, updated).unwrap();
    }
    for path in [&main, &alias] {
        assert!(Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(path)
            .status()
            .unwrap()
            .success());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn rename_overloads_preserves_import_groups_and_method_identity() {
    let root = workspace();
    let file = uri(&root.join("main.nova"));
    let helper = root.join("helper.nova");
    let alias = root.join("alias.nova");
    std::fs::write(
        &helper,
        "public func pick(x:int){}\npublic func pick(x:bool){}\nfunc useBoth(){pick(1);pick(true)}",
    )
    .unwrap();
    std::fs::write(
        &alias,
        "use helper::pick as choose\nfunc call(){choose(true)}",
    )
    .unwrap();
    let text = "use helper::pick\nstruct A{\nfunc pick(self,x:int){}\nfunc pick(self,x:bool){}\n}\nfunc main(){\npick(true)\npick(1)\nA().pick(true)\nA().pick(1)\nlet f:func(int)->void=pick\n}";
    let rename = |line, character| json!({"textDocument":{"uri":file},"position":{"line":line,"character":character},"newName":"select"});
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&file, 1, text),
        request(2, "textDocument/rename", rename(6, 0)),
        request(3, "textDocument/rename", rename(7, 0)),
        request(4, "textDocument/rename", rename(8, 4)),
        request(5, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    let changes = |id| result(&frames, id)["documentChanges"].as_array().unwrap();
    let lines = |id, path: &str| {
        let change = changes(id)
            .iter()
            .find(|c| c["textDocument"]["uri"] == path)
            .unwrap();
        change["edits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edit| {
                assert_eq!(edit["newText"], "select");
                edit["range"]["start"]["line"].as_u64().unwrap()
            })
            .collect::<Vec<_>>()
    };
    for id in [2, 3] {
        assert_eq!(changes(id).len(), 3);
        assert_eq!(lines(id, &file), [0, 6, 7, 10]);
        assert_eq!(lines(id, &uri(&helper)), [0, 1, 2, 2]);
        assert_eq!(lines(id, &uri(&alias)), [0]);
    }
    assert_eq!(changes(4).len(), 1);
    assert_eq!(lines(4, &file), [3, 8]);
}

#[test]
fn lsp_renames_functions_across_open_and_closed_modules() {
    let root = workspace();
    let main = root.join("main.nova");
    let shared = root.join("helper.nova");
    let alias = root.join("alias.nova");
    let other = root.join("other.nova");
    let cached = root.join("target");
    std::fs::create_dir(&cached).unwrap();
    std::fs::write(cached.join("broken.nova"), "answer(").unwrap();
    let definition = "public func answer()->int{return 42}\nfunc local()->int{return answer()}";
    let text = "use helper::answer\r\nfunc main(){print(\"🙂\");let output=answer();print(\"{output}\")}\r\n";
    let aliased = "use helper::answer as value\nuse helper as m\nfunc more()->int{return value()+m::answer()}";
    let unrelated = "func answer()->int{return 100}";
    std::fs::write(&shared, definition).unwrap();
    std::fs::write(&alias, aliased).unwrap();
    std::fs::write(&other, unrelated).unwrap();
    let main_uri = uri(&main);
    let shared_uri = uri(&shared);
    let alias_uri = uri(&alias);
    let selection = json!({"textDocument":{"uri":main_uri},"position":{"line":0,"character":13}});
    let rename = |name| {
        let mut params = selection.clone();
        params["newName"] = json!(name);
        params
    };
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&main_uri, 7, text),
        request(2, "textDocument/prepareRename", selection.clone()),
        request(3, "textDocument/rename", rename("결과")),
        request(4, "textDocument/rename", rename("local")),
        request(5, "textDocument/rename", rename(" answer")),
        open(
            &alias_uri,
            1,
            "use helper::answer\nfunc f()->int{let taken=9;return answer()+taken}",
        ),
        request(6, "textDocument/rename", rename("taken")),
        request(7, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);

    assert_eq!(result(&frames, 2)["placeholder"], "answer", "{frames:#?}");
    let changes = result(&frames, 3)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 3);
    for (expected_uri, version, original, expected) in [
        (
            &main_uri,
            json!(7),
            text,
            "use helper::결과\r\nfunc main(){print(\"🙂\");let output=결과();print(\"{output}\")}\r\n",
        ),
        (
            &shared_uri,
            Value::Null,
            definition,
            "public func 결과()->int{return 42}\nfunc local()->int{return 결과()}",
        ),
        (
            &alias_uri,
            Value::Null,
            aliased,
            "use helper::결과 as value\nuse helper as m\nfunc more()->int{return value()+m::결과()}",
        ),
    ] {
        let change = changes
            .iter()
            .find(|change| change["textDocument"]["uri"] == *expected_uri)
            .unwrap();
        assert_eq!(change["textDocument"]["version"], version);
        let mut sources = nova_source::SourceDatabase::default();
        let file = sources.add("test.nova", original.to_owned()).unwrap();
        let mut updated = original.to_owned();
        let byte = |position: &Value| {
            sources
                .file(file)
                .unwrap()
                .byte_from_utf16(nova_source::Utf16Position {
                    line: position["line"].as_u64().unwrap() as usize,
                    character: position["character"].as_u64().unwrap() as usize,
                })
                .unwrap()
        };
        for edit in change["edits"].as_array().unwrap().iter().rev() {
            updated.replace_range(
                byte(&edit["range"]["start"])..byte(&edit["range"]["end"]),
                edit["newText"].as_str().unwrap(),
            );
        }
        assert_eq!(updated, expected);
        std::fs::write(file_uri::decode(expected_uri).unwrap(), updated).unwrap();
    }
    for id in [4, 5, 6] {
        let frame = frames.iter().find(|frame| frame["id"] == id).unwrap();
        assert_eq!(frame["error"]["code"], -32602, "{frame}");
    }
    assert_eq!(std::fs::read_to_string(&other).unwrap(), unrelated);
    for entry in [&main, &alias] {
        let checked = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(entry)
            .output()
            .unwrap();
        assert!(checked.status.success(), "{checked:?}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lsp_resolves_package_aliases_offline_with_unsaved_dependency_changes() {
    let root = workspace();
    let app = root.join("app");
    let dependency = root.join("library");
    for package in [&app, &dependency] {
        std::fs::create_dir_all(package.join("src")).unwrap();
    }
    std::fs::write(app.join("nova.toml"), "schema-version = 1\n[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"0.1\"\n[[target]]\nname = \"app\"\nkind = \"bin\"\npath = \"src/main.nova\"\n[dependencies]\nmath = { path = \"../library\" }\n").unwrap();
    std::fs::write(dependency.join("nova.toml"), "schema-version = 1\n[package]\nname = \"library\"\nversion = \"0.1.0\"\nedition = \"0.1\"\n[[target]]\nname = \"library\"\nkind = \"lib\"\npath = \"src/lib.nova\"\n").unwrap();
    let main = app.join("src/main.nova");
    let library = dependency.join("src/lib.nova");
    let text = "use math::answer\nfunc f()->int{return answer()}\nfunc main(){}";
    let declaration = "public func answer()->int{return 42}";
    std::fs::write(&main, text).unwrap();
    std::fs::write(&library, declaration).unwrap();
    let main_uri = uri(&main);
    let library_uri = uri(&library);
    let character = text.lines().nth(1).unwrap().find("answer").unwrap();
    let mut requests = vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&main_uri, 1, text),
        request(
            2,
            "textDocument/definition",
            json!({"textDocument":{"uri":main_uri},"position":{"line":1,"character":character}}),
        ),
        request(
            4,
            "textDocument/rename",
            json!({"textDocument":{"uri":main_uri},"position":{"line":1,"character":character},"newName":"calculate"}),
        ),
        open(&library_uri, 1, "public func answer()->bool{return true}"),
        request(3, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ];
    let frames = messages(requests.clone());
    requests[0]["params"]["initializationOptions"] = json!({"disableSourceCache":true});
    assert_eq!(messages(requests), frames);
    assert_eq!(result(&frames, 2)["uri"], library_uri);
    let changes = result(&frames, 4)["documentChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    for (doc_uri, version, edit_count) in [(&main_uri, json!(1), 2), (&library_uri, Value::Null, 1)]
    {
        let change = changes
            .iter()
            .find(|edit| edit["textDocument"]["uri"] == *doc_uri)
            .unwrap();
        assert_eq!(change["textDocument"]["version"], version);
        let edits = change["edits"].as_array().unwrap();
        assert_eq!(edits.len(), edit_count);
        assert!(edits.iter().all(|edit| edit["newText"] == "calculate"));
    }
    let published = frames
        .iter()
        .filter(|m| {
            m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == main_uri
        })
        .collect::<Vec<_>>();
    assert_eq!(published[0]["params"]["diagnostics"], json!([]));
    assert_eq!(published[1]["params"]["diagnostics"][0]["code"], "N2101");
    assert_eq!(std::fs::read_to_string(library).unwrap(), declaration);
    assert!(!app.join("nova.lock").exists() && !app.join(".nova-cache").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn method_navigation_uses_receiver_and_selected_overload() {
    let root = workspace();
    let file = uri(&root.join("methods.nova"));
    let text = "struct A{\nfunc pick(self,x:int){}\nfunc pick(self,x:bool){}\n}\nstruct B{func pick(self,x:bool){}}\nfunc main(){\nlet a=A()\na.pick(true)\na.pick(1)\nB().pick(true)\n}";
    let select = |line: usize, character: usize| json!({"textDocument":{"uri":file},"position":{"line":line,"character":character},"context":{"includeDeclaration":true}});
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&file, 1, text),
        request(2, "textDocument/definition", select(7, 2)),
        request(3, "textDocument/definition", select(8, 2)),
        request(4, "textDocument/definition", select(9, 4)),
        request(5, "textDocument/definition", select(7, 0)),
        request(6, "textDocument/references", select(2, 5)),
        request(7, "textDocument/hover", select(7, 3)),
        request(8, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    for (id, line) in [(2, 2), (3, 1), (4, 4), (5, 6)] {
        assert_eq!(
            result(&frames, id)["range"]["start"]["line"],
            line,
            "request {id}: {frames:?}"
        );
    }
    let refs = result(&frames, 6);
    assert_eq!(refs.as_array().unwrap().len(), 2);
    assert_eq!(refs[1]["range"]["start"], json!({"line":7,"character":2}));
    assert_eq!(
        result(&frames, 7)["range"]["end"],
        json!({"line":7,"character":6})
    );
}

#[test]
fn ambiguous_overload_does_not_navigate_to_the_first_declaration() {
    let root = workspace();
    let file = uri(&root.join("ambiguous.nova"));
    let text = "func f(x:int,y:int64){}\nfunc f(x:int64,y:int){}\nfunc main(){f(1,2)}\nstruct S{func g(self,x:int,y:int64){};func g(self,x:int64,y:int){}}\nfunc test(){S().g(1,2)}";
    let method = json!({"textDocument":{"uri":file},"position":{"line":4,"character":16}});
    let selection = json!({"textDocument":{"uri":file},"position":{"line":2,"character":12}});
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&file, 1, text),
        request(2, "textDocument/definition", selection.clone()),
        request(3, "textDocument/hover", selection),
        request(5, "textDocument/definition", method.clone()),
        request(6, "textDocument/hover", method),
        request(4, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert!(result(&frames, 2).is_null());
    assert!(result(&frames, 3).is_null());
    assert!(result(&frames, 5).is_null());
    assert!(result(&frames, 6).is_null());
}

#[test]
fn overload_navigation_uses_the_selected_signature_and_original_template() {
    let root = workspace();
    let file = uri(&root.join("pick.nova"));
    let text = "func pick(x:int)->int{return x}\nfunc pick(x:bool)->int{return 2}\nfunc other(x:int64)->int{return 3}\nfunc other<T>(x:T)->int{return 4}\nfunc main(){\nlet a=pick(true)\nlet b:func(bool)->int=pick\nlet c=pick(1)\nlet d=other(true)\nlet e:func(bool)->int=other\n}";
    let select = |line: usize, name: &str| {
        let character = text.lines().nth(line).unwrap().find(name).unwrap();
        json!({"textDocument":{"uri":file},"position":{"line":line,"character":character},"context":{"includeDeclaration":true}})
    };
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&file, 1, text),
        request(2, "textDocument/definition", select(5, "pick")),
        request(3, "textDocument/definition", select(6, "pick")),
        request(4, "textDocument/definition", select(7, "pick")),
        request(5, "textDocument/definition", select(8, "other")),
        request(6, "textDocument/definition", select(9, "other")),
        request(7, "textDocument/references", select(1, "pick")),
        request(8, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    for (id, line) in [(2, 1), (3, 1), (4, 0), (5, 3), (6, 3)] {
        assert_eq!(
            result(&frames, id)["range"]["start"]["line"],
            line,
            "request {id}"
        );
    }
    let refs = result(&frames, 7);
    let lines = refs
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["range"]["start"]["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(lines, [1, 5, 6]);
}

#[test]
fn lsp_uses_unsaved_imports_for_diagnostics_and_navigation() {
    let root = workspace();
    let entry = root.join("entry.nova");
    let helper = root.join("helper.nova");
    let entry_uri = uri(&entry);
    let helper_uri = uri(&helper);
    std::fs::write(&helper, "public func answer() -> int { return 42 }").unwrap();
    let text = "use helper::answer\nfunc f()->int{let marker=answer();return marker}";
    let pos = text.lines().nth(1).unwrap().find("answer").unwrap();
    let selection = json!({"textDocument":{"uri":entry_uri},"position":{"line":1,"character":pos}});
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&entry_uri, 1, text),
        request(2, "textDocument/definition", selection.clone()),
        request(3, "textDocument/hover", selection.clone()),
        request(4, "textDocument/completion", selection.clone()),
        request(
            5,
            "textDocument/references",
            json!({"textDocument":{"uri":entry_uri},"position":{"line":1,"character":pos},"context":{"includeDeclaration":true}}),
        ),
        open(
            &helper_uri,
            1,
            "public func answer() -> bool { return false }",
        ),
        request(6, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    assert_eq!(result(&frames, 2)["uri"], helper_uri);
    assert_eq!(result(&frames, 3)["contents"]["value"], "func answer");
    assert!(result(&frames, 4)
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["label"] == "answer"));
    assert_eq!(result(&frames, 5).as_array().unwrap().len(), 2);
    let diagnostics = frames
        .iter()
        .rev()
        .find(|message| message["params"]["uri"] == entry_uri)
        .unwrap();
    assert_eq!(diagnostics["params"]["diagnostics"][0]["code"], "N2101");
    assert_eq!(
        std::fs::read_to_string(helper).unwrap(),
        "public func answer() -> int { return 42 }"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn symbols_search_open_buffers_and_closed_files_in_utf16() {
    let root = workspace();
    let file = root.join("current.nova");
    let current = uri(&file);
    std::fs::write(&file, "func findOld(){}").unwrap();
    std::fs::write(root.join("other.nova"), "func findClosed(){}").unwrap();
    let text = "/*🙂*/ func findNew(){let findLocal = 1}\r\nfunc other(){}";
    let frames = messages(vec![
        request(1, "initialize", json!({"rootUri":uri(&root)})),
        open(&current, 2, text),
        request(
            2,
            "textDocument/documentSymbol",
            json!({"textDocument":{"uri":current}}),
        ),
        request(3, "workspace/symbol", json!({"query":"FIND"})),
        request(4, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    let doc = result(&frames, 2);
    assert_eq!(doc.as_array().unwrap().len(), 2, "{doc}");
    assert_eq!(doc[0]["name"], "findNew");
    assert_eq!(doc[0]["kind"], 12);
    assert_eq!(
        doc[0]["location"]["range"]["start"]["character"],
        text[..text.find("findNew").unwrap()].encode_utf16().count()
    );
    let mut names: Vec<_> = result(&frames, 3)
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["findClosed", "findNew"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn quick_fix_is_versioned_range_scoped_and_requires_selection() {
    let root = workspace();
    let current = uri(&root.join("new.nova"));
    let text = "func main(){print(\"🙂\");let total=42;let n=toatl}";
    let at = text[..text.find("toatl").unwrap()].encode_utf16().count();
    let action = |id, offset, kind: &str| {
        request(
            id,
            "textDocument/codeAction",
            json!({
 "textDocument":{"uri":current},"context":{"only":[kind],"diagnostics":[]},
 "range":{"start":{"line":0,"character":offset},"end":{"line":0,"character":offset}}}),
        )
    };
    let frames = messages(vec![
        request(1, "initialize", json!({})),
        open(&current, 7, text),
        action(2, at + 1, "quickfix"),
        action(3, 0, "quickfix"),
        action(4, at, "refactor"),
        request(5, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]);
    let fix = &result(&frames, 2)[0];
    assert_eq!(fix["isPreferred"], false, "{frames:?}");
    assert_eq!(fix["diagnostics"][0]["code"], "N2001");
    let change = &fix["edit"]["documentChanges"][0];
    assert_eq!(change["textDocument"]["version"], 7);
    assert_eq!(change["edits"][0]["newText"], "total");
    assert_eq!(change["edits"][0]["range"]["start"]["character"], at);
    for id in [3, 4] {
        assert_eq!(result(&frames, id), &json!([]));
    }
    std::fs::remove_dir_all(root).unwrap();
}
