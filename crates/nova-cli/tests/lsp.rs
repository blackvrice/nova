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
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::current_dir()
        .unwrap()
        .join("../../target/lsp-tests")
        .join(format!("{}-{time}", std::process::id()));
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
        request(1, "initialize", json!({})),
        open(&main_uri, 1, text),
        request(
            2,
            "textDocument/definition",
            json!({"textDocument":{"uri":main_uri},"position":{"line":1,"character":character}}),
        ),
        open(&library_uri, 1, "public func answer()->bool{return true}"),
        request(3, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ];
    let frames = messages(requests.clone());
    requests[0]["params"] = json!({"initializationOptions":{"disableSourceCache":true}});
    assert_eq!(messages(requests), frames);
    assert_eq!(result(&frames, 2)["uri"], library_uri);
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
