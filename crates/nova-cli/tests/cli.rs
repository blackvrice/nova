use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn struct_pattern_shorthand_uses_named_field_binding() {
    let root = directory();
    let source = root.join("main.nova");
    let cases = [
        (
            include_str!("../../../examples/struct_pattern_shorthand.nova"),
            None,
        ),
        (
            "struct Data{let n:int;let flag:bool};func main(){let Data(missing:, ..)=Data(1,true)}",
            Some("unknown struct pattern field label"),
        ),
        (
            "struct Data{let n:int;let flag:bool};func main(){let Data(n:, n:other, ..)=Data(1,true)}",
            Some("struct pattern field is supplied more than once"),
        ),
        (
            "struct Data{let n:int;let flag:bool};func main(){let Data(n:, flag)=Data(1,true)}",
            Some("positional pattern follows a named field"),
        ),
    ];
    for (program, error) in cases {
        std::fs::write(&source, program).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .current_dir(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8(result.stderr).unwrap();
        if let Some(message) = error {
            assert_eq!(result.status.code(), Some(1), "{stderr}");
            assert!(
                stderr.contains("N2201") && stderr.contains(message),
                "{stderr}"
            );
        } else {
            assert!(result.status.success(), "{stderr}");
        }
    }
}

#[test]
fn p11_module_failures_gate_tools_and_preserve_outputs_for_all_commands() {
    for (main, lib, code) in [
        ("use missing::C;func main(){}", "const C=1", "N2001"),
        (
            "use lib::C;func main(){let x=C}",
            "private const C=1",
            "N2004",
        ),
        (
            "use lib::C;const A=false&&C;func main(){}",
            "use main::A;const C=A",
            "N3202",
        ),
        ("use lib::C;func main(){}", "const C=300 as uint8", "N3201"),
        ("use lib::C;use lib::C;func main(){}", "const C=1", "N2002"),
        (
            "use lib::C;func main(){}",
            "const C=1;func unused(){let x=missing}",
            "N2001",
        ),
        ("use lib::C;func main(){}", "const C=1", "N8001"),
    ] {
        let root = directory();
        let source = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&source, main).unwrap();
        std::fs::write(
            root.join("lib.nova"),
            if code == "N8001" {
                &[0xff][..]
            } else {
                lib.as_bytes()
            },
        )
        .unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut process = Command::new(env!("CARGO_BIN_EXE_nova"));
            process
                .arg(command)
                .arg(&source)
                .args(["--source-root"])
                .arg(&root)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                process.arg("-o").arg(&output);
            }
            let result = process.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(stderr.contains(code), "{stderr}");
            assert!(!root.join("target").exists());
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p11_source_root_usage_and_nested_entry_check_without_native_tools() {
    let root = directory();
    std::fs::create_dir(root.join("bin")).unwrap();
    std::fs::create_dir(root.join("helpers")).unwrap();
    let source = root.join("bin/main.nova");
    std::fs::write(&source, "use helpers::math::C;func main(){let c=C}").unwrap();
    std::fs::write(root.join("helpers/math.nova"), "public const C=1").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&source)
        .arg("--source-root")
        .arg(&root)
        .env("NOVA_CLANG", "missing")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!root.join("target").exists());
    for command in ["check", "build", "run"] {
        for flags in [
            vec!["--source-root"],
            vec!["--source-root", ".", "--source-root", "."],
        ] {
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .args(flags)
                .current_dir(&root)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(2));
            assert!(!root.join("target").exists());
        }
    }
    let source = root.join("fragment.nova");
    std::fs::write(&source, "use helpers::math::C;func f(){}").unwrap();
    for command in ["build", "run"] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .env("NOVA_CLANG", "missing")
            .current_dir(&root)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8(result.stderr).unwrap().contains("N2001"));
        assert!(!root.join("target").exists());
    }
}

#[test]
fn p09_float_failures_precede_tools_and_preserve_existing_output() {
    for (program, code) in [
        ("func main(){let x:float=1}", "N2101"),
        ("func main(){let x:float=1e100}", "N2102"),
        ("func main(){let x=1.0%2.0}", "N2101"),
        ("func main(){if 1.0{}}", "N3001"),
        ("const C:float=1.0f32;func main(){}", "N1002"),
        ("const A:float=B;const B:float=A;func main(){}", "N3202"),
    ] {
        let directory = directory();
        let source = directory.join("bad.nova");
        let output = directory.join("keep.exe");
        std::fs::write(&source, program).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut process = Command::new(env!("CARGO_BIN_EXE_nova"));
            process
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory);
            if command == "build" {
                process.arg("-o").arg(&output);
            }
            let result = process.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(!directory.join("target").exists());
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
    let directory = directory();
    let source = directory.join("float.nova");
    std::fs::write(&source, include_str!("../../../examples/floats.nova")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!directory.join("target").exists());
}

#[test]
fn p08_char_source_failures_precede_tools_and_outputs() {
    for (program, code) in [
        ("func main(){print('a')}", "N2101"),
        ("func main(){let x='a'+1}", "N2101"),
        ("const C='\\u{D800}';func main(){}", "N1002"),
        ("const C='ab';func main(){}", "N1002"),
        ("func main(){if 'a' {}}", "N3001"),
    ] {
        let directory = directory();
        let source = directory.join("bad.nova");
        std::fs::write(&source, program).unwrap();
        for command in ["check", "build", "run"] {
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(!directory.join("target").exists());
        }
    }
    let directory = directory();
    let source = directory.join("characters.nova");
    std::fs::write(&source, include_str!("../../../examples/characters.nova")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!directory.join("target").exists());
}

#[test]
fn p07_integer_diagnostics_gate_tools_and_outputs() {
    for (program, code) in [
        ("func main(){let x:uint64=18446744073709551616}", "N2102"),
        ("func main(){let x:int64=1;let y:uint64=x}", "N2101"),
        ("const X:uint8=255+1;func main(){}", "N3201"),
        (
            "func main(){let a:int64=0;let b:uint64=0;let x=a+b}",
            "N2101",
        ),
    ] {
        let directory = directory();
        let source = directory.join("bad.nova");
        std::fs::write(&source, program).unwrap();
        for command in ["check", "build", "run"] {
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(!directory.join("target").exists());
        }
    }
    let directory = directory();
    let source = directory.join("integers.nova");
    std::fs::write(&source, include_str!("../../../examples/integers.nova")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!directory.join("target").exists());
}
fn directory() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/cli-tests");
    std::fs::create_dir_all(&root).unwrap();
    // A later test process can reuse a PID while its old outputs still exist.
    // Claim a fresh directory atomically and leave earlier runs untouched.
    loop {
        let path = root.join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        match std::fs::create_dir(&path) {
            Ok(()) => return path.canonicalize().unwrap(),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("cannot create {}: {error}", path.display()),
        }
    }
}
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn doc_escapes_public_signatures_and_checks_examples_as_external_clients() {
    let root = directory();
    let path = root.join("api.nova");
    let source = format!(
        "{}\n{}",
        include_str!("../../../examples/api.nova"),
        r#"
/// <script>alert("주석")</script> & 'text'
public interface Reader {
    /// Read the value.
    pure func read(self) -> int
}
/// private-doc
private struct Hidden { public let leaked: int }
internal const helper: int = 7
/// detached-doc

public func make(/* private-comment */ value: int = helper) -> Hidden {
    return Hidden(value)
}
public const NONE:Option<int>=none
public func consume(take value: Array<int>) {}
public enum Color { Red; Blue(int) }
public type Count = int
public struct Pair {
    private let secret: int
    internal let detail: int
    public let shown: int
    private func readSecret(self) -> int { return self.secret }
}
"#
    );
    std::fs::write(&path, source.replace('\n', "\r\n")).unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(["doc", "api.nova"])
            .args(args)
            .env("NOVA_CLANG", "missing")
            .output()
            .unwrap()
    };
    let output = invoke(&[]);
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let html = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "public pure func identity&lt;T&gt;",
        "change self",
        "take value",
        "api::Reader::read",
        "pure func read(self)",
        "api::Color::Blue",
        "api::Pair::shown",
        "public type Count = int",
        "public const NONE:Option&lt;int&gt;</code>",
        "value: int = …",
        "&lt;script&gt;alert(&quot;주석&quot;)&lt;/script&gt; &amp; &#39;text&#39;",
        "<code>Counter::add</code></a>",
        "use api::identity",
        "Read the value.",
    ] {
        assert!(html.contains(expected), "missing {expected} in {html}");
    }
    for secret in [
        "<script",
        "private-doc",
        "private-comment",
        "detached-doc",
        "Hidden",
        "leaked",
        "secret",
        "detail",
        "readSecret",
        "helper",
        "return value",
        "=none",
    ] {
        assert!(!html.contains(secret), "leaked {secret} in {html}");
    }
    assert_eq!(invoke(&[]).stdout, html.as_bytes());
    assert_eq!(invoke(&["--format", "html"]).stdout, html.as_bytes());
    let json = invoke(&["--format", "json"]);
    assert!(json.status.success());
    let index = String::from_utf8(json.stdout).unwrap();
    assert!(index.contains(r#""anchor":"item-0","path":"api::identity""#));
    assert!(index.contains(r#"alert(\"주석\")"#) && !index.contains("Hidden"));
    assert_eq!(invoke(&["--format", "text"]).status.code(), Some(2));
    assert_eq!(
        invoke(&["--format", "html", "--format", "json"])
            .status
            .code(),
        Some(2)
    );
    let file = invoke(&["-o", "api.html"]);
    assert!(file.status.success() && file.stdout.is_empty());
    assert_eq!(invoke(&["-o", "api.html"]).status.code(), Some(3));
    assert_eq!(
        std::fs::read(root.join("api.html")).unwrap(),
        html.as_bytes()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn doc_rejects_broken_links_invalid_examples_and_source_before_publishing() {
    let root = directory();
    for (doc, expected) in [
        ("/// [`hidden`]", "N8301"),
        ("/// ```nova\n/// func broken(", "N8301"),
        ("/// ```nova\n/// ```", "N8301"),
        ("/// ```nova\n/// func broken(\n/// ```", "#example-L1"),
        (
            "/// ```nova\n/// func wrong() -> int { return false }\n/// ```",
            "#example-L1",
        ),
        (
            "/// ```nova\n/// use api::hidden\n/// func bad() { hidden() }\n/// ```",
            "#example-L1",
        ),
        ("func broken() { unknown() }", "unknown"),
    ] {
        std::fs::write(
            root.join("api.nova"),
            format!("{doc}\npublic func good() {{}}\ninternal func hidden() {{}}"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([
                "doc",
                "api.nova",
                "-o",
                "bad.html",
                "--diagnostic-format",
                "json",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{doc}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.starts_with('{') && stderr.contains(expected),
            "{doc}: {stderr}"
        );
        assert!(output.stdout.is_empty() && !root.join("bad.html").exists());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn doc_includes_local_modules_but_excludes_dependency_exports() {
    let manifest = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/packages/arithmetic/nova.toml"
    );
    let output = run(&["doc", "--manifest-path", manifest, "--offline"]);
    assert!(output.status.success(), "{output:?}");
    let html = String::from_utf8(output.stdout).unwrap();
    assert!(html.contains("lib::answer") && !html.contains("twenty") && !html.contains("twice"));

    let root = directory();
    std::fs::write(
        root.join("api.nova"),
        "use local::answer\npublic func read() -> int { return answer() }",
    )
    .unwrap();
    std::fs::write(root.join("local.nova"), "/// ```nova\n/// use local::answer\n/// func demo() -> int { return answer() }\n/// ```\npublic func answer() -> int { return 42 }").unwrap();
    let output = run(&["doc", root.join("api.nova").to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let html = String::from_utf8(output.stdout).unwrap();
    assert!(html.contains("api::read") && html.contains("local::answer"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn string_byte_views_reject_mutation_and_escape_while_the_borrow_is_live() {
    let root = directory();
    let file = root.join("view.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/string_bytes.nova")).unwrap();
    let output = run(&["emit-ir", path, "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    assert!(ir.contains("%Span = type { ptr, i64 }") && ir.contains("extractvalue %String"));
    for (source, code) in [
        (
            r#"func f(){var s="old";let b=s.bytes();s="new";print("{b[0]}")}"#,
            "N4201",
        ),
        (
            r#"func replace(change s:string){s="new"}func f(){var s="old";let b=s.bytes();replace(change s);print("{b[0]}")}"#,
            "N4201",
        ),
        (
            r#"func f()->ReadOnlySpan<uint8>{let s="local";return s.bytes()}"#,
            "N4202",
        ),
        (
            r#"func f(){let b="literal".bytes();print("{b[0]}")}"#,
            "N4202",
        ),
        (
            r#"func f(){let s="read-only";let b=s.bytes();b[0]=1}"#,
            "N3004",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let result = run(&["check", path]);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{source}: {result:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lexer_and_parser_bound_diagnostics_without_losing_source_recovery() {
    let root = directory();
    let file = root.join("bomb.nova");
    let path = file.to_str().unwrap();
    let diagnostics = |output: &std::process::Output| {
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .collect::<Vec<_>>()
    };
    for count in [100, 101, 400] {
        std::fs::write(&file, "§".repeat(count)).unwrap();
        let output = run(&["tokens", path, "--diagnostic-format", "json"]);
        let errors = diagnostics(&output);
        assert_eq!(errors.len(), count.min(101));
        if count > 100 {
            let summary = errors.last().unwrap();
            assert_eq!(summary["code"], "N8901");
            assert_eq!(summary["primary"]["span"]["start"], 200);
            assert!(summary["message"]
                .as_str()
                .unwrap()
                .contains(&format!("Suppressed {} additional errors", count - 100)));
        }
        let dump = String::from_utf8(output.stdout).unwrap();
        assert_eq!(
            dump.lines().filter(|line| line.contains("Error")).count(),
            count
        );
    }
    let mut source = String::new();
    for index in 0..250 {
        source.push_str(&format!("func f{index}(){{let x=;}}\n"));
    }
    source.push_str(&format!(
        "func pattern(x:int){{match x{{{}0{}=>{{}}}}}}\n",
        "(".repeat(140),
        ")".repeat(140)
    ));
    let recovered = source.len();
    source.push_str("func recovered() {}");
    std::fs::write(&file, &source).unwrap();
    let output = run(&["ast", path, "--diagnostic-format", "json"]);
    let errors = diagnostics(&output);
    assert_eq!(errors.len(), 101);
    assert_eq!(errors[100]["code"], "N8901");
    assert!(errors[100]["message"]
        .as_str()
        .unwrap()
        .contains("parser diagnostic limit"));
    let dump = String::from_utf8(output.stdout).unwrap();
    assert!(
        dump.lines().any(|line| line.contains("Function")
            && line.contains(&format!("{recovered}..{}", source.len()))),
        "{:?}",
        dump.lines().rev().take(5).collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lint_levels_keep_source_errors_and_only_fix_collision_free_local_names() {
    let root = directory();
    let file = root.join("main.nova");
    let path = file.to_str().unwrap();
    std::fs::write(
        root.join("math.nova"),
        "public func answer()->int{return 42}",
    )
    .unwrap();
    let source = r#"use math::answer
func sideEffect()->int{print("kept");return 1}
func main(){let unused=sideEffect();let _blocked=1;let blocked=sideEffect();let answer=0;print("{_blocked}{answer}")}
"#;
    std::fs::write(&file, source).unwrap();
    let warnings = run(&["lint", path, "--diagnostic-format", "json"]);
    assert!(warnings.status.success(), "{warnings:?}");
    let messages = String::from_utf8(warnings.stderr).unwrap();
    let diagnostics = messages
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 3);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|d| d["message"].as_str().unwrap().contains("[unused-local]"))
            .count(),
        2
    );
    assert!(messages.contains("[unused-import]") && messages.contains("N8302"));
    let scoped = run(&[
        "lint",
        path,
        "--deny",
        "all",
        "--allow",
        "main::unused-local",
    ]);
    assert_eq!(scoped.status.code(), Some(1), "{scoped:?}");
    assert!(String::from_utf8_lossy(&scoped.stderr).contains("[unused-import]"));
    assert!(!String::from_utf8_lossy(&scoped.stderr).contains("[unused-local]"));
    assert_eq!(
        run(&[
            "lint",
            path,
            "--deny",
            "unused-local",
            "--allow",
            "unused-local",
            "--allow",
            "unused-import"
        ])
        .status
        .code(),
        Some(0)
    );
    assert_eq!(
        run(&["lint", path, "--warn", "typo"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["lint", path, "--warn", "missing::unused-local"])
            .status
            .code(),
        Some(2)
    );
    let shadowed = run(&["lint", path, "--allow", "all", "--deny", "shadow"]);
    assert_eq!(shadowed.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&shadowed.stderr).contains("answer shadows an enclosing binding")
    );
    let fixed = run(&[
        "lint",
        path,
        "--fix",
        "--allow",
        "unused-import",
        "--deny",
        "unused-local",
    ]);
    assert_eq!(fixed.status.code(), Some(1), "{fixed:?}");
    let after = std::fs::read_to_string(&file).unwrap();
    assert_eq!(after, source.replace("let unused=", "let _unused="));
    assert!(String::from_utf8_lossy(&fixed.stderr).contains("local binding blocked is unused"));
    assert!(!String::from_utf8_lossy(&fixed.stderr).contains("local binding unused is unused"));
    assert!(run(&["fmt", path]).status.success());
    assert!(run(&["check", path]).status.success());
    let broken = "func main(){ let unfinished=unknown() }";
    std::fs::write(&file, broken).unwrap();
    let result = run(&["lint", path, "--allow", "all", "--fix"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("N2001"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sum_queries_require_a_supported_family_and_zero_arguments() {
    let root = directory();
    let path = root.join("sums.nova");
    let path_arg = path.to_str().unwrap();
    std::fs::write(&path, include_str!("../../../examples/sums.nova")).unwrap();
    let checked = run(&["check", path_arg]);
    assert!(checked.status.success(), "{checked:?}");
    for (source, code) in [
        ("func f(x:Option<int>)->bool{return x.isSome(1)}", "N2201"),
        ("func f(x:Option<int>)->bool{return x.isError()}", "N2101"),
        ("func f(x:Option<int>)->bool{return x.isOk()}", "N2101"),
        ("func f(x:Option<int>)->bool{return x.isErr()}", "N2101"),
        (
            "func f(x:Result<int,int>)->bool{return x.isErr(0)}",
            "N2201",
        ),
        ("func f(x:Result<int,int>)->bool{return x.isOk(1)}", "N2201"),
        (
            "func f(x:Result<int,int>)->bool{return x.isNone()}",
            "N2101",
        ),
        ("func f(x:Result<int,int>){let method=x.isSuccess}", "N1102"),
        (
            "enum E{Some(int);None}\nfunc f(x:E)->bool{return x.isSome()}",
            "N2101",
        ),
    ] {
        std::fs::write(&path, source).unwrap();
        let result = run(&["check", path_arg]);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{source}: {result:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn primitive_methods_validate_argument_types_and_preserve_checked_operators() {
    let root = directory();
    let file = root.join("primitive.nova");
    let path = file.to_str().unwrap();
    for (expression, code) in [
        ("n.checkedAdd()", "N2201"),
        ("n.wrappingAdd(1,2)", "N2201"),
        ("n.checkedSub(amount: 1)", "N1102"),
        ("n.checkedMul(false)", "N2101"),
        ("n.wrappingSub(wide)", "N2101"),
        ("n.checkedAdd", "N1102"),
        ("n.isNaN()", "N2101"),
        ("n.toString(1)", "N2201"),
        ("true.isAscii()", "N2101"),
        ("f.checkedMul(f)", "N2101"),
    ] {
        std::fs::write(
            &file,
            format!("func run(n:int8,wide:int64,f:float32){{let x={expression}}}"),
        )
        .unwrap();
        let result = run(&["check", path]);
        assert_eq!(result.status.code(), Some(1), "{expression}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{expression}: {result:?}"
        );
    }
    std::fs::write(
        &file,
        "const TOP:uint64=18446744073709551615\nfunc f()->bool{return TOP.checkedAdd(1) exists}",
    )
    .unwrap();
    let result = run(&["emit-ir", path]);
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8(result.stdout).unwrap();
    assert!(ir.contains("declare { i64, i1 } @llvm.uadd.with.overflow.i64"));
    assert!(ir.contains("call { i64, i1 } @llvm.uadd.with.overflow.i64"));
    std::fs::write(&file, "func op(x:int8)->int8{return x+1}").unwrap();
    let result = run(&["emit-ir", path]);
    let ir = String::from_utf8(result.stdout).unwrap();
    assert!(ir.contains("call void @nova_panic") && ir.contains("llvm.sadd.with.overflow.i8"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn integer_parse_checks_string_arguments_and_nominal_errors() {
    let root = directory();
    let file = root.join("parse.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/integer_parse.nova")).unwrap();
    let emitted = run(&["emit-ir", path, "--executable"]);
    assert!(emitted.status.success(), "{emitted:?}");
    assert!(String::from_utf8_lossy(&emitted.stdout).contains("call i32 @nova_integer_parse"));

    for (source, code) in [
        ("func f(){let r=int8::parse()}", "N2201"),
        ("func f(){let r=int8::parse(8)}", "N2101"),
        ("func f(){let r=int8::parse(text: \"8\")}", "N1102"),
        ("func f(){let r=int8::parse(\"8\", \"9\")}", "N2201"),
        ("func f(){let r=int8::parse}", "N1102"),
        (
            "func f() -> Result<uint8, ParseError> { return int8::parse(\"1\") }",
            "N2101",
        ),
        (
            "enum ParseError { Local }\nfunc f() -> Result<int8, ParseError> { return int8::parse(\"1\") }",
            "N2101",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn utf8_string_methods_use_unsigned_indices_and_direct_read_calls() {
    let root = directory();
    let file = root.join("string.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/utf8.nova")).unwrap();
    let ir = run(&["emit-ir", path, "--executable"]);
    assert!(ir.status.success(), "{ir:?}");
    let text = String::from_utf8(ir.stdout).unwrap();
    assert!(text.contains("call i32 @nova_string_scalar_at"));
    let ok = "pure func f(s:string,n:uint8)->Option<char>{return s.scalarAt(n)}
pure func size(s:string)->uint64{return s.length()}
pure func pair(s:string,p:string)->Option<(string,string)>{return s.splitOnce(p)}
pure func combine(s:string,a:Array<string>)->string{return s.join(a)}
pure func cut(s:string,i:uint64,j:uint64)->Result<string,BoundaryError>{return s.slice(i,j)}
pure func part(s:string,i:uint64,n:uint64)->Result<string,BoundaryError>{return s.substring(i,n)}
pure func padded(s:string,n:uint64,c:char)->string{return s.padLeft(n).padRight(n,c).toString()}
pure func encode(s:string)->Array<uint8>{return s.toUtf8()}
pure func valid(a:Array<uint8>)->bool{return string::isValidUtf8(a)}
pure func render(s:string,a:Array<string>)->Result<string,uint64>{return s.format(a)}
pure func fields(s:string,p:string)->Array<string>{return s.split(p)}
pure func rows(s:string)->Array<string>{return s.lines()}
pure func edit(s:string,n:uint64)->string{return s.replace(s,s).replaceFirst(s,s).repeat(n)}
pure func transform(s:string)->string{return s.trimStart().trimEnd().trim().toUpper().toLower().reverse()}
pure func first(s:string,p:string)->Option<uint64>{return s.indexOf(p)}
pure func last(s:string,p:string)->Option<uint64>{return s.lastIndexOf(p)}
pure func hits(s:string,p:string)->uint64{return s.count(p)}
pure func search(s:string,p:string)->bool{return s.contains(p) && s.startsWith(p) && s.endsWith(p)}
pure func blank(s:string)->bool{return s.isBlank()}
func values(s:string)->Array<char>{return s.chars()}";
    std::fs::write(&file, ok).unwrap();
    let checked = run(&["check", path]);
    assert!(checked.status.success(), "{checked:?}");
    for (body, code) in [
        ("s.byteLength(1)", "N2201"),
        ("s.graphemeLength(1)", "N2201"),
        ("s.scalarLength(1)", "N2201"),
        ("s.isEmpty(1)", "N2201"),
        ("s.scalarAt()", "N2201"),
        ("s.scalarAt(1, 2)", "N2201"),
        ("s.scalarAt(false)", "N2101"),
        ("s.scalarAt(index: 1)", "N1102"),
        ("s.slice(0)", "N2201"),
        ("s.slice(0,1,2)", "N2201"),
        ("s.slice(false,1)", "N2101"),
        ("s.slice(0,false)", "N2101"),
        ("s.substring()", "N2201"),
        ("s.substring(0,1,2)", "N2201"),
        ("s.substring(false,1)", "N2101"),
        ("s.substring(0,false)", "N2101"),
        ("s.sliceBytes(0)", "N2201"),
        ("s.sliceBytes(0, 1, 2)", "N2201"),
        ("s.sliceBytes(false, 2)", "N2101"),
        ("s.sliceBytes(0, false)", "N2101"),
        ("s.sliceBytes(0, last: 2)", "N1102"),
        ("s.indexOf()", "N2201"),
        ("s.indexOf(1)", "N2101"),
        ("s.lastIndexOf(s,s)", "N2201"),
        ("s.lastIndexOf(false)", "N2101"),
        ("s.count()", "N2201"),
        ("s.count(1)", "N2101"),
        ("s.contains()", "N2201"),
        ("s.contains(1)", "N2101"),
        ("s.startsWith(false)", "N2101"),
        ("s.startsWith(s,s)", "N2201"),
        ("s.endsWith()", "N2201"),
        ("s.endsWith(1)", "N2101"),
        ("s.concat(1)", "N2101"),
        ("s.concat()", "N2201"),
        ("s.scalarAt", "N1102"),
        ("s.length(1)", "N2201"),
        ("s.chars(1)", "N2201"),
        ("s.splitOnce()", "N2201"),
        ("s.splitOnce(1)", "N2101"),
        ("s.splitOnce(s,s)", "N2201"),
        ("s.format()", "N2201"),
        ("s.format(s)", "N2101"),
        ("s.format([1])", "N2101"),
        ("s.format([],[])", "N2201"),
        ("s.join()", "N2201"),
        ("s.join(s)", "N2101"),
        ("s.join([1])", "N2101"),
        ("s.join(s,s)", "N2201"),
        ("s.split()", "N2201"),
        ("s.split(1)", "N2101"),
        ("s.split(s,s)", "N2201"),
        ("s.lines(s)", "N2201"),
        ("s.padLeft()", "N2201"),
        ("s.padRight(1,2,3)", "N2201"),
        ("s.padLeft(false)", "N2101"),
        ("s.padRight(3,s)", "N2101"),
        ("s.padLeft(3,0)", "N2101"),
        ("s.toString(1)", "N2201"),
        ("s.toUtf8(0)", "N2201"),
        ("string::isValidUtf8()", "N2201"),
        ("string::isValidUtf8(s)", "N2101"),
        ("string::isValidUtf8(s.chars())", "N2101"),
        ("string::isValidUtf8(s.bytes())", "N2101"),
        ("string::isValidUtf8([],[])", "N2201"),
        ("s.repeat()", "N2201"),
        ("s.repeat(false)", "N2101"),
        ("s.replace(s)", "N2201"),
        ("s.replace(1,s)", "N2101"),
        ("s.replaceFirst(s,s,s)", "N2201"),
        ("s.replaceFirst(s,false)", "N2101"),
        ("s.trim(1)", "N2201"),
        ("s.trimStart(1)", "N2201"),
        ("s.trimEnd(1)", "N2201"),
        ("s.toUpper(1)", "N2201"),
        ("s.toLower(1)", "N2201"),
        ("s.reverse(1)", "N2201"),
        ("s.isBlank(1)", "N2201"),
    ] {
        std::fs::write(&file, format!("func f(s:string) {{ let result = {body} }}")).unwrap();
        let output = run(&["check", path]);
        assert_eq!(output.status.code(), Some(1), "{body}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
    std::fs::write(
        &file,
        "enum BoundaryError { Local }\nfunc local() -> BoundaryError { return BoundaryError::Local }\nfunc f(s: string) -> Result<string, BoundaryError> { return s.sliceBytes(0, 0) }",
    )
    .unwrap();
    let output = run(&["check", path]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("N2101"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn utf8_decoding_requires_owned_bytes() {
    let root = directory();
    let file = root.join("decode.nova");
    let path = file.to_str().unwrap();
    let source = include_str!("../../../examples/string_from_utf8.nova");
    std::fs::write(&file, source).unwrap();
    let emitted = run(&["emit-ir", path, "--executable"]);
    assert!(emitted.status.success(), "{emitted:?}");
    assert!(String::from_utf8_lossy(&emitted.stdout).contains("call i64 @nova_string_from_utf8"));

    for (source, code) in [
        (
            "func f(){let a: Array<uint8> = [1];let r=string::fromUtf8(a)}",
            "N2201",
        ),
        (
            "func f(){let a: Array<int> = [1];let r=string::fromUtf8(take a)}",
            "N2101",
        ),
        (
            "func f(a:Array<uint8>){let r=string::fromUtf8(take a)}",
            "N4201",
        ),
        (
            "func f(){let a: Array<uint8> = [1];let r=string::fromUtf8(take a);let n=a.length()}",
            "N4101",
        ),
        (
            "func f(){let a: Array<uint8> = [1];let data=a.asReadOnlySpan();let r=string::fromUtf8(take a);let n=data[0]}",
            "N4201",
        ),
        ("func f(){let r=string::fromUtf8()}", "N2201"),
        ("func f(){let r=string::fromUtf8}", "N1102"),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn environment_lookup_has_a_nominal_result_and_an_observable_effect() {
    let root = directory();
    let file = root.join("environment.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/environment.nova")).unwrap();
    let emitted = run(&["emit-ir", path, "--executable"]);
    assert!(emitted.status.success(), "{emitted:?}");
    assert!(String::from_utf8_lossy(&emitted.stdout).contains("call i32 @nova_environment_get"));

    for (source, code) in [
        ("func f(){let v=Env::get()}", "N2201"),
        ("func f(){let v=Env::get(1)}", "N2101"),
        ("func f(){let v=Env::get(name: \"key\")}", "N1102"),
        ("pure func f(){let v=Env::get(\"key\")}", "N3301"),
        (
            "func read(){let v=Env::get(\"key\")}\npure func f(){read()}",
            "N3301",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn clock_types_separate_wall_time_from_elapsed_time() {
    let root = directory();
    let file = root.join("clock.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/clock.nova")).unwrap();
    let emitted = run(&["emit-ir", path, "--executable"]);
    assert!(emitted.status.success(), "{emitted:?}");
    let ir = String::from_utf8(emitted.stdout).unwrap();
    for symbol in ["monotonic_now", "wall_now", "elapsed"] {
        assert!(ir.contains(&format!("call i64 @nova_clock_{symbol}(")));
    }
    for (source, code) in [
        ("func f(){let v=Clock::wallNow(0)}", "N2201"),
        ("func f(){let v=Clock::elapsed()}", "N2201"),
        ("func f(){let v=Clock::elapsed(Clock::wallNow())}", "N2101"),
        ("func f(){let v=Instant::MonotonicTicks(0)}", "N2101"),
        ("pure func f(){let v=Clock::monotonicNow()}", "N3301"),
        ("pure func f(x:Instant){let v=Clock::elapsed(x)}", "N3301"),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn secure_random_requires_an_active_mutable_byte_span_and_io() {
    let root = directory();
    let file = root.join("random.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/random_secure.nova")).unwrap();
    let emitted = run(&["emit-ir", path, "--executable"]);
    assert!(emitted.status.success(), "{emitted:?}");
    assert!(String::from_utf8_lossy(&emitted.stdout).contains("call i32 @nova_random_fill_secure"));
    for (source, code) in [
        ("func f(a:ReadOnlySpan<uint8>){let v=Random::fillSecure(a)}", "N2101"),
        ("func f(a:Span<int>){let v=Random::fillSecure(a)}", "N2101"),
        ("pure func f(a:Span<uint8>){let v=Random::fillSecure(a)}", "N3301"),
        (
            "func f(a:Span<uint8>){let (left,right)=a.splitAt(1);let v=Random::fillSecure(a);let n=left[0]}",
            "N4201",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn seeded_random_preserves_nominal_state_and_is_pure() {
    let root = directory();
    let file = root.join("seeded.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/random_seeded.nova")).unwrap();
    let output = run(&["emit-ir", path, "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    assert!(ir.contains("lshr i64") && ir.contains("11400714819323198485"));

    for source in [
        "func f(){let rng=Random::seeded(-1)}",
        "func f(){let rng=Random::next(1)}",
        "func f(){let rng=RandomState::State(1)}",
        "func f(){let rng=Random::next(Clock::monotonicNow())}",
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn file_handles_transfer_ownership_and_report_io_effects() {
    let root = directory();
    let file = root.join("file.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/file_lifecycle.nova")).unwrap();
    let output = run(&["emit-ir", path, "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    assert!(ir.contains("call i64 @nova_file_open") && ir.contains("call i64 @nova_file_close"));
    assert!(ir.contains("call void @nova_file_element_release"));

    for (source, code) in [
        ("func f(){let r=File::open(\"name\")}", "N2201"),
        ("func f(){let r=File::open(\"name\", 99)}", "N2101"),
        ("func f(take file:File){let r=File::close(file)}", "N2201"),
        ("func f(file:File){let r=File::close(take file)}", "N4201"),
        (
            "func f(take file:File){let a=File::close(take file);let b=File::close(take file)}",
            "N4101",
        ),
        ("pure func f(take file: File) {}", "N3301"),
        (
            "pure func f(){let r=File::open(\"name\", FileMode::Read)}",
            "N3301",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn atomics_validate_integer_widths_order_types_and_ownership() {
    let root = directory();
    let path = root.join("atomic.nova");
    let invoke = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let valid = invoke(include_str!("../../../examples/atomics.nova"));
    assert!(valid.status.success(), "{valid:?}");
    let mir = String::from_utf8(valid.stdout).unwrap();
    for operation in [
        "AtomicNew(",
        "Atomic(Load,",
        "Atomic(Store,",
        "Atomic(CompareExchange,",
    ] {
        assert!(mir.contains(operation), "{operation}");
    }
    let promoted = invoke(
        "func f(n:int8){let a:Atomic<int64>=Atomic::new(n);let r=a.load(MemoryOrder::Relaxed)}",
    );
    assert!(promoted.status.success(), "{promoted:?}");
    for (source, expected) in [
        ("func f(){let a=Atomic::new(true)}", "N2101"),
        ("func f(a:Atomic<float64>){}", "N2101"),
        ("func f(a:Atomic<int, int>){}", "N2101"),
        ("func f(){let a=Atomic::new()}", "N2201"),
        (
            "func f(a:Atomic<int8>){let r=a.store(128,MemoryOrder::Release)}",
            "N2102",
        ),
        ("func f(a:Atomic<int>){let r=a.load(1)}", "N2101"),
        (
            "enum MemoryOrder{Acquire}func f(a:Atomic<int>){let r=a.load(MemoryOrder::Acquire)}",
            "N2101",
        ),
        (
            "pure func f(a:Atomic<int>){let r=a.load(MemoryOrder::Relaxed)}",
            "N3301",
        ),
        ("func f(a:Atomic<int>){let clone=a.clone(1)}", "N2201"),
        (
            "func f(){let a=Atomic::new(1);let b=take a;let cloned=a.clone()}",
            "N4101",
        ),
        (
            "func f(){let a=Atomic::new(1);let b=take a;let r=a.load(MemoryOrder::Acquire)}",
            "N4101",
        ),
    ] {
        let result = invoke(source);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{source}: {stderr}");
        assert!(stderr.contains(expected), "{source}: {stderr}");
    }
}

#[test]
fn file_transfers_check_byte_borrows_and_effects() {
    let root = directory();
    let file = root.join("file_transfer.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/file_transfer.nova")).unwrap();
    let output = run(&["emit-ir", path, "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    for name in ["read", "write", "flush"] {
        assert!(ir.contains(&format!("call i64 @nova_file_{name}(")));
    }
    for (source, code) in [
        ("func f(file:File, s:ReadOnlySpan<uint8>){let n=file.read(s)}", "N2101"),
        ("func f(file:File, s:ReadOnlySpan<int>){let n=file.write(s)}", "N2101"),
        ("func f(file:File){let n=file.flush(1)}", "N2201"),
        ("pure func f(file:File){let n=file.flush()}", "N3301"),
        (
            "func f(file:File,s:Span<uint8>){let (left,right)=s.splitAt(1);let n=file.read(s);let byte=left[0]}",
            "N4201",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn process_streams_require_byte_views_and_are_observable_effects() {
    let root = directory();
    let file = root.join("stream.nova");
    let path = file.to_str().unwrap();
    std::fs::write(&file, include_str!("../../../examples/streams.nova")).unwrap();
    let output = run(&["emit-ir", path, "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    for name in ["read", "write", "flush"] {
        assert!(ir.contains(&format!("call i64 @nova_stream_{name}(")));
    }
    for (source, code) in [
        ("func f(s:ReadOnlySpan<uint8>){let n=Stdin::read(s)}", "N2101"),
        ("func f(s:Span<uint8>){let n=Stdout::write(s)}", "N2101"),
        ("func f(){let n=Stdout::flush(0)}", "N2201"),
        ("pure func f(){let n=Stderr::flush()}", "N3301"),
("pure func f(){let n=Stdin::readLine()}", "N3301"),
("pure func f(){let n=Stdin::readChar()}", "N3301"),
("pure func f(){let n=Stdin::readToEnd()}", "N3301"),
("func f(){let n=Stdin::readLine(0)}", "N2201"),
        ("func f(s:Span<uint8>){let (left,right)=s.splitAt(1);let n=Stdin::read(s);let x=left[0]}", "N4201"),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", path, "--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn test_preflights_all_fixtures_and_never_executes_bins_as_tests() {
    let root = directory();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("test")
            .args(args)
            .current_dir(&root)
            .env("NOVA_CLANG", "missing")
            .env("NOVA_RUSTC", "missing")
            .output()
            .unwrap()
    };
    for name in ["bin", "first", "second"] {
        std::fs::write(root.join(format!("{name}.nova")), "func main() {}").unwrap();
    }
    for flags in [
        &["first.nova", "--timeout-ms", "0"][..],
        &["first.nova", "--timeout-ms", "abc"],
        &["first.nova", "--jobs", "0"],
        &["first.nova", "--jobs", "65"],
        &["first.nova", "--jobs", "2", "--jobs", "3"],
        &["first.nova", "--check", "--check"],
        &["first.nova", "file.txt"],
        &["first.nova", "--", "other.nova"],
    ] {
        assert_eq!(invoke(flags).status.code(), Some(2), "{flags:?}");
    }
    let checked = invoke(&["first.nova", "second.nova", "--check"]);
    assert!(checked.status.success(), "{checked:?}");
    assert!(String::from_utf8_lossy(&checked.stdout).contains("checked 2 tests"));
    std::fs::write(root.join("second.exit.txt"), "256").unwrap();
    assert_eq!(
        invoke(&["first.nova", "second.nova"]).status.code(),
        Some(2)
    );
    std::fs::write(root.join("second.exit.txt"), "99").unwrap();
    std::fs::write(root.join("second.nova"), "func main(){ unknown() }").unwrap();
    let invalid = invoke(&["first.nova", "second.nova", "--diagnostic-format", "json"]);
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    assert!(invalid.stdout.is_empty() && invalid.stderr.starts_with(b"{"));
    assert!(!root.join("target").exists());

    let manifest = "schema-version = 1\n[package]\nname = \"suite\"\nversion = \"0.1.0\"\nedition = \"0.1\"\n[[target]]\nname = \"app\"\nkind = \"bin\"\npath = \"bin.nova\"\n";
    std::fs::write(root.join("nova.toml"), manifest).unwrap();
    assert_eq!(
        invoke(&["--manifest-path", "nova.toml", "--check"])
            .status
            .code(),
        Some(2)
    );
    let mut contents = manifest.to_owned();
    for name in ["first", "second"] {
        contents.push_str(&format!(
            "[[target]]\nname = \"{name}\"\nkind = \"test\"\npath = \"{name}.nova\"\n"
        ));
    }
    std::fs::write(root.join("nova.toml"), contents).unwrap();
    let select = |name| {
        invoke(&[
            "--manifest-path",
            "nova.toml",
            "--package-target",
            name,
            "--check",
            "--offline",
        ])
    };
    assert_eq!(select("app").status.code(), Some(2));
    assert_eq!(select("first").status.code(), Some(0));
    assert_eq!(select("second").status.code(), Some(1));
    assert_eq!(
        invoke(&["--manifest-path", "nova.toml", "--check"])
            .status
            .code(),
        Some(1)
    );
    assert!(!root.join("target").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn run_arguments_have_a_delimiter_and_an_impure_shadowable_builtin() {
    let root = directory();
    let source = root.join("args.nova");
    let invoke = |command: &str, flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .args(flags)
            .current_dir(&root)
            .env("NOVA_CLANG", root.join("missing"))
            .output()
            .unwrap()
    };
    for program in [
        include_str!("../../../examples/arguments.nova"),
        "func args()->int{return 9}func main(){let a:int=args()}",
        "func main(){let args=42;let n:int=args}",
        "func call<T>(x:T)->Array<string>{return args()}func main(){}",
        "func call<T>(x:T)->Array<string>{return args()}func main(){let a=call(1);print(a[0])}",
    ] {
        std::fs::write(&source, program).unwrap();
        let result = invoke("check", &[]);
        assert!(result.status.success(), "{program} {result:?}");
    }
    for (program, code) in [
        ("func main(){let a=args(1)}", "N2201"),
        ("func main(){let x:int=args()}", "N2101"),
        (
            "pure func f()->Array<string>{return args()}func main(){}",
            "N3301",
        ),
        (
            "func f(){let a=args()}pure func g(){f()}func main(){}",
            "N3301",
        ),
    ] {
        std::fs::write(&source, program).unwrap();
        let result = invoke(
            "run",
            &[
                "--diagnostic-format",
                "json",
                "--",
                "--help",
                "secret-argument",
            ],
        );
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(code) && !stderr.contains("secret-argument"),
            "{stderr}"
        );
        assert!(result.stdout.is_empty());
    }
    assert!(!root.join("target").exists());
    for command in ["check", "build", "emit-ir", "mir", "tokens", "ast"] {
        assert_eq!(
            invoke(command, &["--", "a"]).status.code(),
            Some(2),
            "{command}"
        );
    }
    assert_eq!(invoke("run", &["--unknown"]).status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run(&["run", "--help"]).stdout).contains("[-- <args>...]"));
}

#[test]
fn clean_does_not_resolve_dependencies_invoke_tools_or_create_outputs() {
    let root = directory();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.nova"), "not valid Nova").unwrap();
    std::fs::write(
        root.join("nova.toml"),
        include_str!("../../../examples/packages/app/nova.toml"),
    )
    .unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .env("NOVA_CLANG", "missing")
            .env("NOVA_RUSTC", "missing")
            .arg("clean")
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        &["--manifest-path", "nova.toml"][..],
        &["--manifest-path", "nova.toml", "--dry-run"],
    ] {
        let result = invoke(args);
        assert!(result.status.success(), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stdout).contains("remove"));
    }
    assert!(!root.join("target").exists());
    assert!(!root.join("nova.lock").exists());
    assert!(!root.join(".nova-cache").exists());
    for args in [
        &["src/main.nova"][..],
        &["--manifest-path"],
        &["--manifest-path", "nova.toml", "-o", ".."],
        &["--manifest-path", "nova.toml", "--dry-run", "--dry-run"],
    ] {
        assert_eq!(invoke(args).status.code(), Some(2));
    }
    std::fs::write(root.join("target"), "unrelated").unwrap();
    assert_eq!(
        invoke(&["--manifest-path", "nova.toml"]).status.code(),
        Some(3)
    );
    assert_eq!(
        std::fs::read_to_string(root.join("target")).unwrap(),
        "unrelated"
    );
}

#[test]
fn oversized_source_reports_a_user_limit_without_writing_output() {
    let root = directory();
    let path = root.join("large.nova");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(nova_driver::MAX_SOURCE_BYTES as u64 + 1)
        .unwrap();
    let stdin = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["fmt", "-"])
        .stdin(std::fs::File::open(&path).unwrap())
        .output()
        .unwrap();
    assert_eq!(stdin.status.code(), Some(1));
    assert!(stdin.stdout.is_empty());
    assert!(String::from_utf8_lossy(&stdin.stderr).contains("N8901"));
    for command in ["check", "tokens", "fmt"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("N8901"),
            "{command}: {output:?}"
        );
        assert_eq!(
            file.metadata().unwrap().len(),
            nova_driver::MAX_SOURCE_BYTES as u64 + 1
        );
    }
    file.set_len(0).unwrap();
}

#[test]
fn usage_options_and_version_are_deterministic() {
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&["unknown", "a.nova"]).status.code(), Some(2));
    assert_eq!(run(&["check", "a.txt"]).status.code(), Some(2));
    assert_eq!(run(&["version"]).status.code(), Some(0));
    assert_eq!(run(&["--version"]).stdout, run(&["version"]).stdout);
    let version = run(&["version", "--format", "json"]);
    assert!(version.status.success() && version.stderr.is_empty());
    let version: serde_json::Value = serde_json::from_slice(&version.stdout).unwrap();
    assert_eq!(version["compiler_version"], env!("CARGO_PKG_VERSION"));
    let build = version["compiler_build"].as_str().unwrap();
    assert_eq!(version["source_digest"], env!("NOVA_SOURCE_DIGEST"));
    assert_ne!(version["source_digest"], build);
    assert_eq!(build.len(), 64);
    assert!(build
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    assert_eq!(version["language_version"], "0.2");
    assert_eq!(version["default_edition"], "0.1");
    assert_eq!(
        version["supported_editions"],
        serde_json::json!(["0.1", "0.2"])
    );
    assert_eq!(version["llvm_version"], "21.1.8");
    assert_eq!(version["runtime_abi"], 2);
    assert_eq!(version["minimum_rust_version"], "1.80");
    if let Some(host) = version["native_host"].as_str() {
        assert!(version["native_targets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|target| target == host));
    }
    assert_eq!(run(&["version", "--format", "yaml"]).status.code(), Some(2));
    assert!(String::from_utf8(run(&["--help"]).stdout)
        .unwrap()
        .contains("nova check"));
}

#[test]
fn roadmap_emit_modes_validate_before_writing_without_native_tools() {
    let root = directory();
    let source = root.join("syntax.nova");
    std::fs::write(&source, include_str!("../../../examples/syntax.nova")).unwrap();
    let invoke = |command: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .env("NOVA_CLANG", root.join("missing-clang"))
            .args([command, "syntax.nova"])
            .args(args)
            .output()
            .unwrap()
    };
    for kind in ["tokens", "ast", "hir", "mir"] {
        let output = invoke("check", &[&format!("--emit={kind}")]);
        assert!(
            output.status.success() && !output.stdout.is_empty(),
            "{output:?}"
        );
        assert_eq!(output.stdout, invoke(kind, &[]).stdout);
    }
    let typed = invoke("check", &["--emit=typed-hir"]);
    assert!(typed.status.success(), "{typed:?}");
    let text = String::from_utf8(typed.stdout).unwrap();
    assert!(text.contains("Some(Int32) value") && text.contains("call Some(DefId("));
    for args in [
        &["--emit=ast", "--emit=mir"][..],
        &["--emit=llvm"],
        &["--emit=bad"],
    ] {
        assert_eq!(invoke("check", args).status.code(), Some(2));
    }
    assert!(!root.join("target").exists());
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "windows", target_os = "linux")
    ))]
    {
        let ir = invoke("build", &["--emit=llvm"]);
        assert!(ir.status.success(), "{ir:?}");
        let target = if cfg!(windows) {
            "x86_64-pc-windows-msvc"
        } else {
            "x86_64-unknown-linux-gnu"
        };
        let reference = invoke("emit-ir", &["--executable", "--target", target]);
        assert_eq!(ir.stdout, reference.stdout);
        let file = invoke("build", &["--emit=llvm", "-o", "program.ll"]);
        assert!(file.status.success() && file.stdout.is_empty());
        assert_eq!(std::fs::read(root.join("program.ll")).unwrap(), ir.stdout);
        assert!(!root.join("target").exists());
    }
    std::fs::write(source, "func main(){let n:bool=42}").unwrap();
    for kind in ["tokens", "ast", "hir", "typed-hir", "mir"] {
        let result = invoke(
            "check",
            &[&format!("--emit={kind}"), "--diagnostic-format", "json"],
        );
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert_eq!(
            result.stderr,
            invoke("check", &["--diagnostic-format", "json"]).stderr
        );
    }
}

#[test]
fn command_help_and_usage_errors_identify_supported_options() {
    let help = run(&["check", "--help"]);
    assert!(help.status.success());
    let usage = String::from_utf8(help.stdout).unwrap();
    assert_eq!(
        usage.trim(),
        "nova check <file.nova> [--emit=tokens|ast|hir|typed-hir|mir] [--source-root <directory>] [--diagnostic-format plain|json]\n       nova check --manifest-path <nova.toml> [--package-target <name>] [--locked] [--offline] [--emit=tokens|ast|hir|typed-hir|mir] [--diagnostic-format plain|json]"
    );

    for (args, message) in [
        (&["check"][..], "missing input file"),
        (&["check", "a.nova", "-o"][..], "unsupported option: -o"),
        (
            &["check", "a.nova", "--source-root"][..],
            "option requires a value: --source-root",
        ),
        (
            &["check", "a.nova", "--source-root", ".", "--source-root"][..],
            "repeated option: --source-root",
        ),
    ] {
        let result = run(args);
        assert_eq!(result.status.code(), Some(2));
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(stderr.trim(), format!("{message}\nusage: {}", usage.trim()));
    }

    let result = run(&["run", "a.nova", "--profile", "fast"]);
    assert_eq!(result.status.code(), Some(2));
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("invalid profile: fast"));
    assert!(stderr.contains("usage: nova run"));
}
#[test]
fn manifest_path_dependencies_enforce_library_boundaries() {
    let root = directory();
    for name in ["app", "arithmetic", "values"] {
        std::fs::create_dir_all(root.join(name).join("src")).unwrap();
    }
    for (name, text) in [
        (
            "app/nova.toml",
            include_str!("../../../examples/packages/app/nova.toml"),
        ),
        (
            "arithmetic/nova.toml",
            include_str!("../../../examples/packages/arithmetic/nova.toml"),
        ),
        (
            "values/nova.toml",
            include_str!("../../../examples/packages/values/nova.toml"),
        ),
        (
            "values/src/lib.nova",
            include_str!("../../../examples/packages/values/src/lib.nova"),
        ),
        ("app/src/target/ignored.nova", "public func hidden(){}"),
    ] {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let check = |lib: &str, main: &str| {
        std::fs::write(root.join("arithmetic/src/lib.nova"), lib).unwrap();
        std::fs::write(root.join("app/src/main.nova"), main).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([
                "check",
                "--manifest-path",
                "app/nova.toml",
                "--offline",
                "--diagnostic-format",
                "json",
            ])
            .output()
            .unwrap()
    };
    let result = check(
        "public struct P{public let x:int;public init(n:int){self.x=n}public func read(self)->int{return self.x}}public func identity<T>(x:T)->T{return x}",
        "use math::P\nuse math::identity\nfunc main(){let p=P(identity(1));let n=p.x+p.read()}",
    );
    assert!(result.status.success(), "{result:?}");
    for (lib, main, code) in [
        (
            "internal func hidden(){}",
            "use math::hidden\nfunc main(){}",
            "N2004",
        ),
        (
            "private func hidden(){}",
            "use math::hidden\nfunc main(){}",
            "N2004",
        ),
        ("struct P{let x:int}", "use math::P\nfunc main(){}", "N2004"),
        (
            "public struct P{internal let x:int}",
            "use math::P\nfunc main(){let p=P(1)}",
            "N2004",
        ),
        (
            "public struct P{internal let x:int}public func make()->P{return P(1)}",
            "use math::make\nfunc main(){let p=make();let x=p.x}",
            "N2004",
        ),
        (
            "public struct P{public let x:int;internal init(n:int){self.x=n}}",
            "use math::P\nfunc main(){let p=P(1)}",
            "N2004",
        ),
        (
            "public struct P{public let x:int;internal func read(self)->int{return self.x}}",
            "use math::P\nfunc main(){let p=P(1);let x=p.read()}",
            "N2004",
        ),
        (
            "use base::twenty\npublic func get()->int{return twenty()}",
            "use math::get\nuse base::twenty\nfunc main(){}",
            "N2001",
        ),
        ("", "use target::ignored::hidden\nfunc main(){}", "N2001"),
    ] {
        let result = check(lib, main);
        assert_eq!(result.status.code(), Some(1), "{lib} {main} {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{lib} {main} {result:?}"
        );
    }
}

#[test]
fn lock_offline_never_rewrites_a_missing_or_stale_lock_during_check() {
    let root = directory();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("nova.toml"),
        include_str!("../../../examples/hello-package/nova.toml"),
    )
    .unwrap();
    std::fs::write(root.join("src/greeting.nova"), "").unwrap();
    std::fs::write(root.join("src/main.nova"), "func main(){}").unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let lock = root.join("nova.lock");
    let check = [
        "check",
        "--manifest-path",
        "nova.toml",
        "--package-target",
        "hello",
        "--offline",
        "--locked",
    ];
    assert_eq!(invoke(&check).status.code(), Some(2));
    assert!(!lock.exists());
    let generate = ["lock", "--manifest-path", "nova.toml", "--offline"];
    assert!(invoke(&generate).status.success());
    assert!(invoke(&check).status.success());
    let bytes = std::fs::read(&lock).unwrap();
    std::fs::write(root.join("src/greeting.nova"), "// changed").unwrap();
    assert_eq!(invoke(&check).status.code(), Some(2));
    assert_eq!(
        invoke(&["lock", "--manifest-path", "nova.toml", "--locked"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(std::fs::read(&lock).unwrap(), bytes);
    assert!(invoke(&generate).status.success());
    assert!(invoke(&check).status.success());
    for args in [
        &["lock", "src/main.nova"][..],
        &[
            "lock",
            "--manifest-path",
            "nova.toml",
            "--offline",
            "--offline",
        ],
        &["check", "src/main.nova", "--locked"],
    ] {
        assert_eq!(invoke(args).status.code(), Some(2));
    }
}

#[test]
fn package_interface_witnesses_follow_nominal_identity_and_import_aliases() {
    let root = directory();
    let package = |name: &str, target: &str, dependencies: &str, code: &str| {
        let root = root.join(name);
        let relative = if target == "bin" {
            "src/main.nova"
        } else {
            "src/lib.nova"
        };
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("nova.toml"),
            format!(
                "schema-version = 1\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"0.1\"\n\
                 [[target]]\nname = \"{name}\"\nkind = \"{target}\"\npath = \"{relative}\"\n\
                 [dependencies]\n{dependencies}\n"
            ),
        )
        .unwrap();
        std::fs::write(root.join(relative), code).unwrap();
        root.join(relative)
    };
    package(
        "contracts",
        "lib",
        "",
        "public interface Readable { func read(self)->int }\n\
         public func invoke<T>(value:T)->int where T implements Readable { return value.read() }",
    );
    let witness_code = "use contract::Readable as Imported\n\
         public struct Counter implements Imported { func read(self)->int { return 42 } }\n\
         public func counter()->Counter { return Counter() }";
    let witness = package(
        "witness",
        "lib",
        "contract = { path = \"../contracts\" }",
        witness_code,
    );
    package(
        "other",
        "lib",
        "",
        "public interface Readable { func read(self)->int }\n\
         public struct Counter implements Readable { func read(self)->int { return 99 } }\n\
         public func counter()->Counter { return Counter() }",
    );
    let application = "use api::invoke\nuse values::counter\nuse decoy::counter as unrelated\n";
    let main = package(
        "app",
        "bin",
        "api = { path = \"../contracts\" }\nvalues = { path = \"../witness\" }\n\
         decoy = { path = \"../other\" }",
        &format!("{application}func main() {{ let answer = invoke(counter()) }}"),
    );
    let manifest = root.join("app/nova.toml");
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .args(["check", "--manifest-path"])
            .arg(&manifest)
            .args(["--offline", "--diagnostic-format", "json"])
            .env("NOVA_CLANG", "absent-clang")
            .output()
            .unwrap()
    };
    let success = check();
    assert!(success.status.success(), "{success:?}");
    std::fs::write(
        &main,
        format!("{application}func main() {{ let answer = counter().read() }}"),
    )
    .unwrap();
    let direct = check();
    let stderr = String::from_utf8_lossy(&direct.stderr);
    assert_eq!(direct.status.code(), Some(1), "{direct:?}");
    assert!(
        stderr.contains("N2004") && stderr.contains("internal to another package"),
        "{stderr}"
    );
    std::fs::write(
        &main,
        format!("{application}func main() {{ let answer = invoke(unrelated()) }}"),
    )
    .unwrap();
    let mismatched = check();
    let stderr = String::from_utf8_lossy(&mismatched.stderr);
    assert_eq!(mismatched.status.code(), Some(1), "{mismatched:?}");
    assert!(stderr.contains("does not implement Readable"), "{stderr}");
    assert!(
        stderr.contains("contracts") && stderr.contains("main.nova"),
        "{stderr}"
    );

    std::fs::write(
        &main,
        format!("{application}func main() {{ let answer = invoke(counter()) }}"),
    )
    .unwrap();
    std::fs::write(
        &witness,
        witness_code.replace("func read", "private func read"),
    )
    .unwrap();
    let private = check();
    let stderr = String::from_utf8_lossy(&private.stderr);
    assert_eq!(private.status.code(), Some(1), "{private:?}");
    assert!(
        stderr.contains("N2004") && stderr.contains("a private method cannot satisfy an interface"),
        "{stderr}"
    );
    std::fs::write(
        &witness,
        witness_code
            .replace(
                "use contract::Readable as Imported\n",
                "use contract::Readable as Imported\nuse contract::Readable as Repeated\n",
            )
            .replace("implements Imported", "implements Imported, Repeated"),
    )
    .unwrap();
    let duplicate = check();
    let stderr = String::from_utf8_lossy(&duplicate.stderr);
    assert_eq!(duplicate.status.code(), Some(1), "{duplicate:?}");
    assert!(
        stderr.contains("N2002") && stderr.contains("duplicate interface implementation"),
        "{stderr}"
    );
    assert!(
        stderr.contains("secondary") && stderr.contains("witness"),
        "{stderr}"
    );
}

#[test]
fn manifest_check_selects_an_entry_without_building_or_invoking_native_tools() {
    let root = directory();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let manifest = include_str!("../../../examples/hello-package/nova.toml");
    std::fs::write(root.join("nova.toml"), manifest).unwrap();
    std::fs::write(
        root.join("src/main.nova"),
        "use greeting::sayHello;func main(){sayHello()}",
    )
    .unwrap();
    std::fs::write(root.join("src/greeting.nova"), "public func sayHello(){}").unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(args)
            .env("NOVA_CLANG", "absent-clang")
            .env("NOVA_RUSTC", "absent-rustc")
            .output()
            .unwrap()
    };
    for name in ["hello", "greeting"] {
        let result = invoke(&[
            "check",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            name,
        ]);
        assert!(result.status.success(), "{result:?}");
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
    }
    for options in [
        &["check", "--manifest-path"][..],
        &["check", "--manifest-path", "nova.toml"],
        &[
            "check",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            "missing",
        ],
        &[
            "check",
            "--manifest-path",
            "nova.toml",
            "--source-root",
            "..",
        ],
        &[
            "check",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            "hello",
            "--package-target",
            "hello",
        ],
        &[
            "build",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            "greeting",
        ],
        &[
            "run",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            "greeting",
        ],
        &[
            "emit-ir",
            "--manifest-path",
            "nova.toml",
            "--package-target",
            "greeting",
            "--executable",
        ],
    ] {
        let result = invoke(options);
        assert_eq!(result.status.code(), Some(2), "{options:?}: {result:?}");
    }
    let ir = invoke(&["emit-ir", "--manifest-path", "nova.toml", "--executable"]);
    assert!(ir.status.success(), "{ir:?}");
    assert!(String::from_utf8_lossy(&ir.stdout).contains("@nova_stage_a_entry"));
    std::fs::write(root.join("src/main.nova"), "func main(){missing()}").unwrap();
    let result = invoke(&[
        "check",
        "--manifest-path",
        "nova.toml",
        "--package-target",
        "hello",
        "--diagnostic-format",
        "json",
    ]);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("N2001"));
    assert!(!root.join("target").exists());
    assert!(!root.join("nova.lock").exists());
}

#[test]
fn check_fragments_needs_no_tool_and_creates_no_artifacts() {
    let directory = directory();
    let source = directory.join("한글 파일.nova");
    std::fs::write(&source, "func f(x:int)->int{return x+1}").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["check"])
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
    assert!(result.stdout.is_empty() && result.stderr.is_empty());
    assert!(!directory.join("target").exists());
}

#[test]
fn check_json_diagnostics_preserve_order_locations_and_exit_codes() {
    let root = directory();
    let source = root.join("검사.nova");
    let check = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    std::fs::write(
        &source,
        "func 가()->int{return true}\nfunc 나()->bool{return 1}",
    )
    .unwrap();
    let result = check(&["--diagnostic-format", "json"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let stderr = String::from_utf8(result.stderr).unwrap();
    let lines: Vec<_> = stderr.lines().collect();
    assert_eq!(lines.len(), 2, "{stderr}");
    for (line, number) in lines.into_iter().zip(1..=2) {
        assert!(line.starts_with(r#"{"code":"N2101","severity":"error","#));
        assert!(line.ends_with(r#""suggestions":[]}"#));
        assert!(line.contains("검사.nova"));
        assert!(line.contains(&format!(r#""line":{number}"#)), "{line}");
    }
    let plain = check(&["--diagnostic-format", "plain"]);
    assert_eq!(plain.stderr, check(&[]).stderr);
    assert!(String::from_utf8(plain.stderr)
        .unwrap()
        .starts_with("error[N2101]"));

    std::fs::write(&source, "func f(){let x=}").unwrap();
    let syntax = check(&["--diagnostic-format", "json"]);
    assert_eq!(syntax.status.code(), Some(1));
    assert!(String::from_utf8(syntax.stderr)
        .unwrap()
        .starts_with(r#"{"code":"N1101","#));

    std::fs::write(&source, "func f(){}").unwrap();
    let valid = check(&["--diagnostic-format", "json"]);
    assert!(valid.status.success());
    assert!(valid.stdout.is_empty() && valid.stderr.is_empty());
    assert_eq!(
        check(&["--diagnostic-format", "xml"]).status.code(),
        Some(2)
    );
    assert!(!root.join("target").exists());
}

#[test]
fn json_diagnostics_for_output_commands_precede_artifacts_and_tools() {
    let root = directory();
    let source = root.join("main.nova");
    let output = root.join("existing.out");
    std::fs::write(&output, b"keep").unwrap();
    for (program, code) in [
        ("func main(){let x:int=true}", "N2101"),
        ("func main(n:int){}", "N2201"),
    ] {
        std::fs::write(&source, program).unwrap();
        for (command, options) in [
            ("build", &["-o", "existing.out"][..]),
            ("run", &[][..]),
            ("emit-ir", &["--executable", "-o", "existing.out"][..]),
        ] {
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .args(["--diagnostic-format", "json"])
                .args(options)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{command}: {result:?}");
            assert!(result.stdout.is_empty());
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert_eq!(stderr.lines().count(), 1, "{stderr}");
            assert!(
                stderr.starts_with(&format!(r#"{{"code":"{code}","severity":"error","#)),
                "{stderr}"
            );
            assert!(stderr.contains("main.nova"));
        }
    }
    assert_eq!(std::fs::read(output).unwrap(), b"keep");
    assert!(!root.join("target").exists());
    for command in ["build", "run", "emit-ir"] {
        let help = run(&[command, "--help"]);
        assert!(help.status.success());
        assert!(String::from_utf8(help.stdout)
            .unwrap()
            .contains("[--diagnostic-format plain|json]"));
    }
}

#[test]
fn tokens_shows_raw_bytes_normalized_ends_and_lexical_errors() {
    let root = directory();
    let source = root.join("tokens.nova");
    let tokens = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("tokens")
            .arg(&source)
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    std::fs::write(
        &source,
        "let 가=1; // comment\r\nlet 나=2\r\nuse missing::value",
    )
    .unwrap();
    let raw = tokens(&[]);
    assert!(raw.status.success() && raw.stderr.is_empty());
    let raw = String::from_utf8(raw.stdout).unwrap();
    assert!(raw.contains(r#"Identifier 4..7 "가""#));
    assert!(raw.contains("Comment ") && raw.contains("NewLine "));
    assert!(!raw.contains("End(NewLine)"));

    let normalized = tokens(&["--normalized"]);
    assert!(normalized.status.success() && normalized.stderr.is_empty());
    let normalized = String::from_utf8(normalized.stdout).unwrap();
    assert!(normalized.contains(r#"Identifier 4..7 "가""#));
    assert!(normalized.contains("End(Semicolon)") && normalized.contains("End(NewLine)"));
    assert!(!normalized.contains("Comment "));
    assert_eq!(
        tokens(&["--normalized", "--normalized"]).status.code(),
        Some(2)
    );
    assert_eq!(tokens(&["--source-root", "."]).status.code(), Some(2));

    std::fs::write(&source, "let x=`").unwrap();
    let invalid = tokens(&["--diagnostic-format", "json"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(String::from_utf8(invalid.stdout)
        .unwrap()
        .contains("Error "));
    assert!(String::from_utf8(invalid.stderr)
        .unwrap()
        .starts_with(r#"{"code":"N10"#));

    std::fs::write(&source, [b'x', 0xff]).unwrap();
    let invalid_utf8 = tokens(&[]);
    assert_eq!(invalid_utf8.status.code(), Some(1));
    assert!(invalid_utf8.stdout.is_empty());
    assert!(String::from_utf8(invalid_utf8.stderr)
        .unwrap()
        .contains("invalid UTF-8 at byte 1"));
    assert!(!root.join("target").exists());
}

#[test]
fn ast_shows_root_and_recovered_nodes_without_module_resolution() {
    let root = directory();
    let source = root.join("트리.nova");
    let ast = || {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("ast")
            .arg(&source)
            .args(["--diagnostic-format", "json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    std::fs::write(&source, "use missing::value\nfunc 가(){let (x)=value}").unwrap();
    let valid = ast();
    assert!(
        valid.status.success() && valid.stderr.is_empty(),
        "{valid:?}"
    );
    let dump = String::from_utf8(valid.stdout).unwrap();
    let root_id: usize = dump
        .lines()
        .next()
        .unwrap()
        .strip_prefix("root ")
        .unwrap()
        .parse()
        .unwrap();
    assert!(dump
        .lines()
        .any(|line| line.starts_with(&format!("{root_id} Root "))));
    assert!(dump.contains("PatternGroup") && dump.contains("Function"));
    assert_eq!(ast().stdout, dump.as_bytes());

    std::fs::write(&source, "func f(){let x=}\nfunc later(){}\n`").unwrap();
    let invalid = ast();
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    let dump = String::from_utf8(invalid.stdout).unwrap();
    assert!(dump.starts_with("root ") && dump.contains(" Error "));
    assert_eq!(dump.matches(" Function ").count(), 2);
    let stderr = String::from_utf8(invalid.stderr).unwrap();
    assert!(stderr
        .lines()
        .next()
        .unwrap()
        .starts_with(r#"{"code":"N1101","#));
    assert!(stderr
        .lines()
        .any(|line| line.starts_with(r#"{"code":"N10"#)));
    assert!(stderr.contains("트리.nova"));
    assert!(!root.join("target").exists());
}

#[test]
fn hir_shows_import_graph_and_stops_before_type_checking() {
    let root = directory();
    let nested = root.join("app");
    std::fs::create_dir(&nested).unwrap();
    let source = nested.join("main.nova");
    let helper = root.join("helper.nova");
    std::fs::write(&source, "use helper::value;func f()->int{return value()}").unwrap();
    std::fs::write(&helper, "public func value()->int{return unknown}").unwrap();
    let inspect = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let hir = inspect("hir");
    assert!(hir.status.success() && hir.stderr.is_empty(), "{hir:?}");
    let dump = String::from_utf8(hir.stdout).unwrap();
    assert!(dump.starts_with("root "));
    assert_eq!(
        dump.lines()
            .filter(|line| line.starts_with("module "))
            .count(),
        2
    );
    assert!(
        dump.contains(r#""app::main""#) && dump.contains(r#""helper""#),
        "{dump}"
    );
    assert!(dump.lines().any(|line| line.starts_with("import ")));
    assert!(dump.contains(r#""unknown""#) && dump.contains("Source("));
    assert_eq!(inspect("hir").stdout, dump.as_bytes());
    assert_eq!(inspect("check").status.code(), Some(1));

    std::fs::write(&helper, "public func value()->int{return )}").unwrap();
    let invalid = inspect("hir");
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    assert!(invalid.stdout.is_empty());
    let diagnostic = String::from_utf8(invalid.stderr).unwrap();
    assert!(
        diagnostic.starts_with(r#"{"code":"N1101","#),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("helper.nova"));
    assert!(!root.join("target").exists());
}

#[test]
fn owned_moves_reject_reads_after_moves_and_allow_reinitialization() {
    let root = directory();
    let path = root.join("take.nova");
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let moved=check("struct Ticket{let id:int;func useTicket(take self,last:bool)->int{return self.id}func useTicket(self,offset:int)->int{return self.id+offset}drop{}}func test(){let ticket=Ticket(9);let first=ticket.useTicket(1);let last=ticket.useTicket(true);let bad=ticket.id}");
    assert_eq!(moved.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&moved.stderr).contains("N4101"),
        "{moved:?}"
    );
    let good = check(include_str!("../../../examples/array_take.nova"));
    assert!(good.status.success(), "{good:?}");
    let good = check("func f(){var a=[1];var b=[2];b=(a);a=[3];a=a;let c=a[0]+b[0]}");
    assert!(good.status.success(), "{good:?}");
    let good = check(
        r#"func f(flag:bool)->string{var a="a";var b="b";if flag{b=a;a="new"};a=a;return (a)}"#,
    );
    assert!(good.status.success(), "{good:?}");
    for source in [
        "func f(flag:bool){var a=[1];let old=take a;if flag{a=[2]}else{a=[3]};let n=a[0]}",
        "func f(flag:bool){var a=[1];let old=take a;if flag{return}else{a=[3]};let n=a[0]}",
        "func f(flag:bool){var a=[1];while flag{let old=take a;a=[old[0]]};let n=a[0]}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for range in ["0 until 1", "1 through 1"] {
        let source =
            format!(r#"func f(){{var a="a";let saved=a;for i in {range}{{a="new"}};print(a)}}"#);
        let result = check(&source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for source in [
        include_str!("../../../docs/development-v0.1/fixtures/use-after-move.nova"),
        r#"func f(){let a="a";var b="b";b=(a);print(a)}"#,
        r#"func read(s:string){print(s)} func f(){let s="x";read(take s);read(s)}"#,
        "func f(){let a=[1];let b=take a;let c=a[0]}",
        "func f(){let a=[1];let b=(a);let c=a[0]}",
        "func f(){let a=[1];let b=[(a),a]}",
        "func f(){let a=[1];let b=[a];let c=a[0]}",
        "func f(){let a=[1];var b=[[2]];b[0]=(a);let c=a[0]}",
        "func f(){let a=[1];var b=[[2]];b.push(take a);let c=a[0]}",
        "func f(){let a=[1];var b=[2];b=a;let c=a.length()}",
        "func f(flag:bool){let a=[1];var b=[2];if flag{b=a};let c=a[0]}",
        "func f(){let a=[1];let b=take ((a));let c=a[0]}",
        "func f(flag:bool){var a=[1];if flag{let b=take a};let c=a.length()}",
        "func f(flag:bool){var a=[1];while flag{let b=take a}}",
        "func f(flag:bool){var a=[1];let old=take a;if flag{a=[2]};let n=a[0]}",
        "func f(flag:bool){var a=[1];while flag{let old=take a;if flag{continue};a=[2]}}",
        "func f(){var a=[1];let b=take a;a.push(2)}",
        r#"func f(end:int){var a="a";let saved=a;for i in 0 until end{a="new"};print(a)}"#,
        r#"func f(){var a="a";let saved=a;for i in 0 until 0{a="new"};print(a)}"#,
        r#"func f(flag:bool){var a="a";let saved=a;for i in 0 through 1{if flag{break};a="new"};print(a)}"#,
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(r#""code":"N4101""#), "{stderr}");
        assert!(stderr.contains("value moved here"), "{stderr}");
    }
    for (source, last_move) in [
        (r#"func f()->string{let a="a";let b=a;return a}"#, "b=a"),
        (
            r#"func f(flag:bool)->string{let a="a";var b="b";if flag{b=a};return a}"#,
            "b=a",
        ),
        (
            r#"func f(){var a="a";let b=a;a="new";let c=a;print(a)}"#,
            "c=a",
        ),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(r#""code":"N4101""#), "{stderr}");
        let start = source.find(last_move).unwrap() + 2;
        let secondary = stderr.split_once(r#""secondary":"#).unwrap().1;
        assert!(
            secondary.contains(&format!(r#""start":{start},"end":{}"#, start + 1)),
            "{stderr}"
        );
        assert!(secondary.contains("value moved here"), "{stderr}");
    }
    let result = check(r#"func f(flag:bool){let a="a";if flag{let b=a}else{let c=a};print(a)}"#);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(
        stderr.contains(r#""code":"N4101""#) && stderr.contains(r#""secondary":[]"#),
        "{stderr}"
    );
}

#[test]
fn partial_take_reports_the_owner_without_masking_invalid_accesses() {
    let root = directory();
    let path = root.join("partial-take.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func f(){let a=[1];let n=take (a[0])}",
        "func f(){let point=(1,2);let n=take point.0}",
        "struct Point { let x:int } func f(){let point=Point(1);let n=take point.x}",
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(r#""code":"N4103""#) && stderr.contains(r#""secondary":[{"#),
            "{stderr}"
        );
    }
    let result = check("func f(){let a=[1];let n=take a.unknown}");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(!String::from_utf8(result.stderr).unwrap().contains("N4103"));
    let result = check("func f(){let a=[1];let n=a[0];let owned=take a}");
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn take_parameters_require_explicit_moves_for_positional_and_named_arguments() {
    let root = directory();
    let path = root.join("take-parameter.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let good = check(
        r#"func receive(take value:string,n:int=1){print(value)} func f(){let first="a";receive(take first,2);let second="b";receive(value:(take ((second))))}"#,
    );
    assert!(good.status.success(), "{good:?}");
    for (source, message) in [
        (
            r#"func receive(take value:string){} func f(){let s="a";receive(s)}"#,
            "requires explicit take",
        ),
        (
            r#"func receive(take value:string,n:int=1){} func f(){let s="a";receive(n:2,value:s)}"#,
            "requires explicit take",
        ),
        (
            r#"func receive(take value:string="a"){}"#,
            "cannot have a default argument",
        ),
        (
            "func receive(take value:int){}",
            "type that owns strings or arrays",
        ),
        (
            r#"func receive(take value:string){} func f(){let s="a";receive(take s);print(s)}"#,
            "N4101",
        ),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn take_call_rejects_a_move_through_an_active_argument_loan() {
    let root = directory();
    let path = root.join("loan.nova");
    let check = |body| {
        std::fs::write(
            &path,
            format!("func receive(read:Array<int>,take owned:Array<int>){{}} func count(take owned:Array<int>)->int{{return owned[0]}} func report(read:Array<int>,size:int){{}} func inspect(read:Array<int>,size:uint64){{}} func update(read:Array<int>,effect:void){{}} func remove(read:Array<int>,value:int?){{}} func f(){{{body}}}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for body in [
        "let a=[1];receive((a),take a)",
        "let a=[1];receive(read:a,owned:(take a))",
        "let a=[1];report(a,count(take ((a))))",
        "let a=[1];report(read:a,size:1+count(owned:(take a)))",
        "var a=[1];update(a,a.push(2))",
        "var a=[1];update(read:a,effect:a.reserve(1))",
        "var a=[1];remove(a,a.pop())",
    ] {
        let result = check(body);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(r#""code":"N4201""#) && stderr.contains(r#""secondary":[{"#),
            "{stderr}"
        );
    }
    for body in [
        "let a=[1];let b=[2];receive(a,take b)",
        "let a=[1];let b=[2];receive(read:a,owned:take b)",
        "let a=[1];report(a,0);let n=count(take a)",
        "let a=[1];let b=[2];report(a,count(take b))",
        "var a=[1];inspect(a,a.length());a.push(2)",
        "var a=[1];var b=[2];update(a,b.push(3))",
    ] {
        let result = check(body);
        assert!(result.status.success(), "{result:?}");
    }
}

#[test]
fn read_array_parameters_cannot_be_consumed_as_owned_values() {
    let root = directory();
    let path = root.join("read-array.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for (source, code) in [
        ("func f(a:Array<int>){let moved=take (a)}", "N4201"),
        ("func f(a:Array<int>){let moved=(a)}", "N4201"),
        ("func f(a:Array<int>){let nested=[a]}", "N4201"),
        ("func f(a:Array<int>){var b=[1];b=(a)}", "N4201"),
        ("func f(a:Array<int>)->Array<int>{return (a)}", "N4202"),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(code) && stderr.contains("borrow starts here"),
            "{stderr}"
        );
    }
    for source in [
        "func f(a:Array<int>)->Array<int>{let n=a[0];return a.clone()}",
        "func f(a:Array<int>){let nested=[a.clone()];let n=a[0]}",
        "func f(){let a=[1];let nested=[a.clone(),a]}",
        "func f(take a:Array<int>)->Array<int>{let b=(a);return b}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
}

#[test]
fn array_option_construction_moves_the_payload_and_lowers_cleanup() {
    let root = directory();
    let path = root.join("owned-option.nova");
    let invoke = |source, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = "func f(a:Array<int>){let x:Option<Array<int>>=Option::Some(a.clone());let empty:Array<int>?=none}";
    let checked = invoke(source, "check");
    assert!(checked.status.success(), "{checked:?}");
    let mir = invoke(source, "mir");
    assert!(mir.status.success(), "{mir:?}");
    let dump = String::from_utf8(mir.stdout).unwrap();
    assert!(
        dump.contains("Enum(VariantId") && dump.contains("DropOption("),
        "{dump}"
    );
    let native = invoke(source, "emit-ir");
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8(native.stdout)
        .unwrap()
        .contains("call void @nova_array_release"));
    for (source, code) in [
        (
            "func f(){let a=[1];let x=Option::Some((a));let value=a[0]}",
            "N4101",
        ),
        ("func f(a:Array<int>){let x=Option::Some(a)}", "N4201"),
        (
            "func f(a:Option<Array<int>>)->Array<int>?{return a}",
            "N4202",
        ),
        (
            "func f(){let x:Option<Array<int>>=none;let y=x;let z=x}",
            "N4101",
        ),
        ("func f(x:Option<Span<int>>){}", "N1102"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8(result.stderr).unwrap().contains(code),
            "{source}"
        );
    }
}

#[test]
fn array_result_moves_variant_payloads_and_drops_them_on_try_return() {
    let root = directory();
    let path = root.join("owned-result.nova");
    let invoke = |source, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = r#"func step(take input:Result<Array<int>,Array<int>>)->Result<int,Array<int>>{
    let scratch=[1]
    let values=try take input
    return Result::Success(scratch[0]+values[0])
}"#;
    let mir = invoke(source, "mir");
    assert!(mir.status.success(), "{mir:?}");
    let dump = String::from_utf8(mir.stdout).unwrap();
    assert!(
        dump.contains("DropResult(") && dump.contains("DropArray("),
        "{dump}"
    );
    let native = invoke(source, "emit-ir");
    assert!(native.status.success(), "{native:?}");
    assert!(String::from_utf8(native.stdout)
        .unwrap()
        .contains("call void @nova_array_release"));
    for (source, code) in [
        ("func f(){let a=[1];let r:Result<int,Array<int>>=Result::Error(a);let n=a[0]}", "N4101"),
        ("func f(input:Result<Array<int>,int>)->Result<int,int>{let r=take input;return Result::Success(0)}", "N4201"),
        ("func f()->Result<Array<int>,Span<int>>{return Result::Success([1])}", "N1102"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn array_fields_move_with_their_owner_and_reject_partial_moves() {
    let root = directory();
    let path = root.join("array-product.nova");
    let invoke = |source: &str, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = r#"
struct Fields{let id:int;var values:Array<int>;let optional:Option<Array<int>>}
func transfer(take input:Fields)->(Fields,Array<int>){return (input,[2])}
func run(){let a=[1];var b=Fields(values:a,optional:none,id:3);b.values=[4];b.values[0]=5;let result=transfer(take b);let n=result.0.values[0]+result.1[0]}
"#;
    let result = invoke(source, "mir");
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert!(
        dump.contains("DropProduct(") && dump.contains("Take(") && dump.contains("UpdatePlace("),
        "{dump}"
    );
    let result = invoke(source, "emit-ir");
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("call void @nova_array_release"));
    for (body, code) in [
        (
            "func f(){let a=[1];let b=Fields(1,a,none);let n=a[0]}",
            "N4101",
        ),
        (
            "func f(){let a=[1];let b=Fields(values:a,optional:none,id:1);let n=a[0]}",
            "N4101",
        ),
        ("func f(){let a=[1];let b=(a,2);let n=a[0]}", "N4101"),
        (
            "func f(){let a=Fields(1,[2],none);let b=take a;let n=a.id}",
            "N4101",
        ),
        (
            "func f(){let a=Fields(1,[2],none);let b=take a.values}",
            "N4103",
        ),
        ("func f(){let a=Fields(1,[2],none);let b=a.values}", "N4103"),
        ("func f(flag:bool){var a=Fields(1,[2],none);if flag{let b=take a;a.values=[3]};let n=a.id}", "N4101"),
        ("func f(){var a=Fields(1,[2],none);let g=lambda()=>a.values[0];let b=take a.values;let n=g()}", "N4103"),
        ("func f(){let a=(1,[2]);let (_,b)=a}", "N4103"),
        ("func f(a:Fields){match a.optional{Option::Some(xs)=>{let n=xs[0]},Option::None=>{}}}", "N4103"),
        ("struct Fallible{let value:Result<Array<int>,int>}func f(a:Fallible)->Result<int,int>{let items=try a.value;return Result::Success(items[0])}", "N4103"),
        ("func f(a:Fields)->Fields{return a}", "N4202"),
        ("func f(a:Fields){let b=(a,2)}", "N4201"),
        (
            "func f(){var a=Fields(1,[2],none);let x=[4];a.values=x;let n=x[0]}",
            "N4101",
        ),
        ("func f(){let a=Fields(1,[2],none);a.values[0]=3}", "N3004"),
        ("enum E{Value(Span<int>)}", "N1102"),
    ] {
        let source = format!("struct Fields{{let id:int;var values:Array<int>;let optional:Option<Array<int>>}} {body}");
        let result = invoke(&source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn indexed_field_assignments_check_mutability_and_loans() {
    let root = directory();
    let path = root.join("indexed-field.nova");
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = r#"
struct Row{var values:Array<int>;var stamp:int}
struct Table{var rows:Array<Row>}
func f(){
    var table=Table([Row([1],2)])
    table.rows[0].values[0]=9
    table.rows[0].stamp=7
    var pair=([1],2)
    pair.0[0]=3
    var entries=[(1,2)]
    entries[0].1=4
}
"#;
    let result = check(source);
    assert!(result.status.success(), "{result:?}");
    for (source, code) in [
        ("struct Row{let values:Array<int>}func f(){var rows=[Row([1])];rows[0].values[0]=2}", "N3004"),
        ("struct Row{let n:int}func f(){var rows=[Row(1)];rows[0].n=2}", "N3004"),
        ("struct Row{var n:int}func f(){var rows=[Row(1)];let span=rows.asReadOnlySpan();rows[0].n=2;let n=span[0].n}", "N4201"),
        ("struct Row{var n:int}func f(){var rows=[Row(1)];var span=rows.asSpan();span[0].n=2}", "N1102"),
        ("struct Row{var n:int}struct Table{var rows:Array<Row>}func consume(take table:Table)->int{return 0}func f(){var table=Table([Row(1)]);table.rows[consume(take table)].n=2}", "N4201"),
        ("struct Row{var n:int}func consume(take rows:Array<Row>)->int{return 0}func f(){var rows=[Row(1)];rows[0].n=consume(take rows)}", "N4201"),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn change_arguments_require_exclusive_mutable_places() {
    let root = directory();
    let path = root.join("change-arguments.nova");
    let invoke = |source: &str, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = r#"
struct Pair { var left:int; var right:int }
func bump(change n:int, by:int=1) { n=n+by }
func both(change a:int, change b:int) { bump(change a); bump(change b,2) }
func main() {
    var pair=Pair(0,0)
    both(b:change pair.right,a:change pair.left)
    var rows=[Pair(0,0)]
    bump(change rows[0].left)
    bump(change (rows[0]).right)
}
"#;
    let result = invoke(source, "mir");
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("BorrowChange("));
    for (source, code) in [
        ("func f(change n:int){}func g(){var x=1;f(x)}", "N2201"),
        ("func f(change n:int){}func g(){let x=1;f(change x)}", "N3004"),
        ("func f(change n:int){}func g(){f(change 1)}", "N3004"),
        ("func f(change n:int64){}func g(){var x:int8=1;f(change x)}", "N3002"),
        ("func f(n:int){}func g(){var x=1;f(change x)}", "N2201"),
        ("func g(){var x=1;let v=change x}", "N2201"),
        ("func f(change n:int=1){}", "N2201"),
        ("struct Row{let n:int}func f(change n:int){}func g(){var row=Row(1);f(change row.n)}", "N3004"),
        ("func f(change a:int,change b:int){}func g(){var x=1;f(b:change x,a:change x)}", "N4201"),
        ("func f(change a:int,b:int){}func g(){var x=1;f(change x,x+1)}", "N4201"),
        ("func f(a:int,change b:int){}func g(){var x=1;f(x,change x)}", "N4201"),
        ("func f(change a:int,change b:int){}func g(){var x=[1,2];f(change x[0],change x[1])}", "N4201"),
        ("func f(change n:int)->int{n=2;return n}func g(){var x=[1];x[0]=f(change x[0])}", "N4201"),
        ("struct Row{var n:int}func f(a:Row,change b:int){}func g(){var x=Row(1);f(x,change x.n)}", "N4201"),
        ("func f(change a:Array<int>){}func g(){var a=[1];let s=a.asReadOnlySpan();f(change a);let n=s[0]}", "N4201"),
        ("func f(change a:string)->string{return a}", "N4202"),
        ("func f(change a:Array<int>){let b=take a}", "N4201"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn user_drop_checks_ownership_and_drop_body_restrictions() {
    let root = directory();
    let path = root.join("user-drop.nova");
    let invoke = |source: &str, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(
        "struct D{var n:int;drop{self.n=self.n+1}}func main(){let d=D(1);let owner=d}",
        "emit-ir",
    );
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8(result.stdout).unwrap();
    assert!(
        ir.contains("drop.user:") && ir.contains("call void @nova_drop_enter("),
        "{ir}"
    );
    for (source, code) in [
        ("struct D{drop{};drop{}}", "N2002"),
        ("struct D{var n:int;drop{let owner=take self}}", "N4201"),
        ("struct D{drop{self=D()}}", "N4201"),
        ("struct D{drop{reinit(change self)}}func reinit(change value:D){value=D()}", "N4201"),
        ("struct D{var n:int;drop{}}func f(){let original=D(1);let owner=original;let n=original.n}", "N4101"),
        ("struct D{drop{}}func f(value:D)->D{return value}", "N4202"),
        ("struct D{drop{}}func f(){let values=[D()];let duplicate=values.clone()}", "N1102"),
        ("struct D{drop{}}const value=D()", "N3201"),
        ("struct D{drop{}}enum E{Full(D)}func f(){let value=E::Full(D());match value{E::Full(x)=>{}}}", "N4103"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn arrays_store_user_drop_values_without_implicit_cloning() {
    let root = directory();
    let path = root.join("array-user-drop.nova");
    let prefix = "struct D{var n:int;drop{}}struct Nest{let values:Array<D>}";
    let invoke = |body: &str, command| {
        std::fs::write(&path, format!("{prefix} {body}")).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let valid = "func inspect(values:Array<D>)->int{return values[0].n}func main(){var xs=[D(1)];let n=inspect(values:xs);xs.reserve(2);xs[0].n=2;xs[0]=D(3);let d=D(4);xs.push(take d);match xs.pop(){Option::Some(item)=>{let n=item.n},Option::None=>{}};let nested=[xs]}";
    let result = invoke(valid, "emit-ir");
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8_lossy(&result.stdout);
    assert!(
        ir.contains("call ptr @nova_array_prepare_write_move(")
            && ir.contains("call void @nova_array_finalize(")
    );
    for (body, code) in [
        ("func f(){let xs=[D(1)];let duplicate=xs.clone()}", "N1102"),
        (
            "func f(){let xs=[Nest([D(1)])];let duplicate=xs.clone()}",
            "N1102",
        ),
        (
            "func f(){let inner=[D(1)];let xs=[inner];let duplicate=xs.clone()}",
            "N1102",
        ),
        ("func f(){let xs=[D(1)];let item=xs[0]}", "N1102"),
        ("func f(){var xs=[D(1)];let span=xs.asSpan()}", "N4202"),
        ("func f(xs:Array<D>){let ys=xs}", "N4201"),
    ] {
        let result = invoke(body, "check");
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains(code), "{body}: {stderr}");
    }
}

#[test]
fn drop_payload_extraction_requires_an_owner_and_preserves_guard_borrows() {
    let root = directory();
    let path = root.join("drop-payload.nova");
    let prefix = "struct D{var n:int;drop{}} enum E{Full(D);Empty} struct P{let inner:D}";
    let invoke = |body: &str, command| {
        std::fs::write(&path, format!("{prefix} {body}")).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let valid = "func f(take outcome:Result<D,int>)->Result<int,int>{let x=try outcome;match E::Full(x){E::Full(value) if false=>{},E::Full(value)=>{let n=value.n},E::Empty=>{}};return Result::Success(0)}";
    let result = invoke(valid, "mir");
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("TakePayload("));
    for (body, code) in [
        ("func f(outcome:Result<D,int>)->Result<int,int>{let x=try outcome;return Result::Success(0)}", "N4201"),
        ("func f(take outcome:Result<D,int>)->Result<int,int>{let x=try outcome;let again=try outcome;return Result::Success(0)}", "N4101"),
        ("func f(){let item=E::Full(D(1));match item{E::Full(value)=>{},E::Empty=>{}}}", "N4103"),
        ("func predicate(take item:D)->bool{return true}func f(){match E::Full(D(1)){E::Full(value) if predicate(take value)=>{},_=>{}}}", "N4201"),
        ("func predicate(item:P)->bool{return true}func f(){match E::Full(D(1)){E::Full(value) if predicate(P(value))=>{},_=>{}}}", "N4201"),
        ("func f(){let item=P(D(1));let P(inner)=take item}", "N4103"),
    ] {
        let result = invoke(body, "check");
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{body}: {stderr}");
    }
}

#[test]
fn user_enum_owned_payloads_require_consuming_the_enum() {
    let root = directory();
    let path = root.join("enum-owned-payloads.nova");
    let invoke = |body: &str, command| {
        std::fs::write(
            &path,
            format!("struct Row{{let values:Array<int>}} enum Packet{{Data(int,Array<int>,Row);Number(int);Empty}} {body}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let body = r#"
func build()->Packet{let values=[2];let row=Row([3]);return Packet::Data(1,values,row)}
func inspect(value:Packet)->int{match value{Packet::Data(id,..)=>{return id},Packet::Number(id)=>{return id},Packet::Empty=>{return 0}}}
func main(){let value=build();let tag=inspect(value);match take value{Packet::Data(_,values,row)=>{print("{tag}/{values[0]}/{row.values[0]}")},_=>{}}}
"#;
    let result = invoke(body, "mir");
    assert!(result.status.success(), "{result:?}");
    let mir = String::from_utf8(result.stdout).unwrap();
    assert!(
        mir.contains("DropEnum(") && mir.contains("EnumPayload("),
        "{mir}"
    );
    let result = invoke(body, "emit-ir");
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8(result.stdout).unwrap();
    let (_, release) = ir
        .split_once("define internal void @nova_release_enum_")
        .unwrap();
    let (release, _) = release.split_once("\n}\n").unwrap();
    assert!(
        release.contains("getelementptr %nova_variant_"),
        "{release}"
    );
    let row = release.find("call void @nova_release_product_").unwrap();
    let array = release
        .find("call void @nova_array_element_release")
        .unwrap();
    assert!(
        row < array,
        "the active variant must release fields in reverse order: {release}"
    );
    for (body, code) in [
        ("func f(){let a=[1];let p=Packet::Data(0,a,Row([2]));let n=a[0]}", "N4101"),
        ("func f(){let row=Row([1]);let p=Packet::Data(0,[2],row);let n=row.values[0]}", "N4101"),
        ("func f(a:Array<int>){let p=Packet::Data(0,a,Row([2]))}", "N4201"),
        ("func f(p:Packet){match p{Packet::Data(_,rows,_)=>{let n=rows[0]},_=>{}}}", "N4103"),
        ("func f(p:Option<Packet>){match p{Option::Some(Packet::Data(_,rows,_))=>{let n=rows[0]},_=>{}}}", "N4103"),
        ("func f(p:Option<Packet>){match p{Option::Some(packet)=>{let q=packet},_=>{}}}", "N4103"),
        ("func f(take p:Packet){match take p{Packet::Data(_,_,Row(rows))=>{let n=rows[0]},_=>{}}}", "N4103"),
        ("func f(){let p=Packet::Data(0,[1],Row([2]));match take p{_=>{}};let q=take p}", "N4101"),
    ] {
        let result = invoke(body, "check");
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let diagnostics = String::from_utf8(result.stderr).unwrap();
        assert!(diagnostics.contains(code), "{body}: {diagnostics}");
    }
}

#[test]
fn string_owners_are_dropped_and_move_into_containers() {
    let root = directory();
    let path = root.join("owned-string.nova");
    let invoke = |body: &str, command| {
        std::fs::write(
            &path,
            format!("struct Message{{let text:string}} enum Record{{Saved(string);Empty}} {body}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let body = r#"
type Words=Option<string>;
func forward(s:string)->string{return s}
func main(){var original=forward("text");for i in 0 through 2{original="{original}/{i}"};let a=Message(original);print(a.text);let saved:Words=Option::Some("kept");let code:Result<int,string>=Result::Error("error")}
"#;
    let mir = invoke(body, "mir");
    assert!(mir.status.success(), "{mir:?}");
    assert!(String::from_utf8(mir.stdout)
        .unwrap()
        .contains("DropString("));
    let ir = invoke(body, "emit-ir");
    assert!(ir.status.success(), "{ir:?}");
    let ir = String::from_utf8(ir.stdout).unwrap();
    assert!(
        ir.contains("call void @nova_string_retain(")
            && ir.contains("call void @nova_string_element_release(")
    );
    for (body, code) in [
        (
            r#"func f(){let text="x";let message=Message(text);print(text)}"#,
            "N4101",
        ),
        (
            r#"func f(){let text="x";let record=Record::Saved(text);print(text)}"#,
            "N4101",
        ),
        (
            r#"func f(){let text="x";let words=[text];print(text)}"#,
            "N4101",
        ),
        (
            r#"func f(){let message=Message("x");let copy=message.text}"#,
            "N4103",
        ),
        (
            r#"func f(value:Record){match value{Record::Saved(t)=>{print(t)},_=>{}}}"#,
            "N4103",
        ),
    ] {
        let result = invoke(body, "check");
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let diagnostics = String::from_utf8(result.stderr).unwrap();
        assert!(diagnostics.contains(code), "{body}: {diagnostics}");
    }
}

#[test]
fn array_owned_elements_move_into_slots_and_out_of_pop() {
    let root = directory();
    let path = root.join("array-owned-elements.nova");
    let invoke = |body: &str, command| {
        std::fs::write(
            &path,
            format!("struct Row{{let id:int;let values:Array<int>}} {body}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let body = r#"func test()->Option<Row>{var rows:Array<Row>=[];rows.reserve(3);let first=Row(1,[2]);rows.push(take first);let value=Row(3,[4]);rows[0]=value;let n=rows[0].values[0];return rows.pop()}"#;
    let result = invoke(body, "mir");
    assert!(result.status.success(), "{result:?}");
    let mir = String::from_utf8(result.stdout).unwrap();
    assert!(
        mir.contains("ArrayPop(") && mir.contains("DropOption("),
        "{mir}"
    );
    let result = invoke(body, "emit-ir");
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8(result.stdout).unwrap();
    assert!(
        ir.contains("ptr @nova_retain_product_") && ir.contains("ptr @nova_release_product_"),
        "{ir}"
    );
    for (body, code) in [
        (
            "func f(){let a=Row(1,[2]);let rows=[a];let id=a.id}",
            "N4101",
        ),
        (
            "func f(){var rows=[Row(1,[2])];let a=Row(3,[4]);rows[0]=a;let id=a.id}",
            "N4101",
        ),
        (
            "func f(){var rows=[Row(1,[2])];let a=Row(3,[4]);rows.push(a)}",
            "N2201",
        ),
        ("func f(){let rows=[Row(1,[2])];let a=rows[0]}", "N1102"),
        (
            "func f(){let rows=[Row(1,[2])];let a=rows[0].values}",
            "N4103",
        ),
        (
            "func f(){var rows=[Row(1,[2])];let span=rows.asSpan()}",
            "N4202",
        ),
    ] {
        let result = invoke(body, "check");
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let diagnostics = String::from_utf8(result.stderr).unwrap();
        assert!(diagnostics.contains(code), "{body}: {diagnostics}");
    }
}

#[test]
fn mir_drops_owned_match_binders_on_guard_failure_and_scope_exit() {
    let root = directory();
    let path = root.join("match-drop.nova");
    std::fs::write(&path,
        "func f(){var a=[[1]];match a.pop(){Option::Some(row) if row[0]<0=>{};Option::Some(row)=>{};none=>{}} a.reserve(1)}",
    ).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("mir")
        .arg(path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let mir = String::from_utf8(result.stdout).unwrap();
    let blocks: Vec<_> = mir.split("\n  bb").collect();
    let condition = blocks
        .iter()
        .find(|block| block.contains("Binary(Less"))
        .unwrap();
    let failed = condition
        .split_once("else_block: BlockId(")
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0;
    let cleanup = blocks
        .iter()
        .find(|block| block.starts_with(&format!("{failed}:")))
        .unwrap();
    assert!(
        cleanup.contains("DropArray(") && cleanup.contains("kind: Goto"),
        "{mir}"
    );
    let join = blocks
        .iter()
        .find(|block| block.contains("ArrayReserve("))
        .unwrap();
    assert!(
        join.find("DropOption(").unwrap() < join.find("ArrayReserve(").unwrap(),
        "{mir}"
    );
}

#[test]
fn read_only_spans_track_last_use_across_control_flow() {
    let root = directory();
    let path = root.join("span.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func f(){var a=[1];let s=a.asReadOnlySpan();let n=s[0];a.push(2)}",
        // A loop exit ends the last use of a view derived through two slices.
        "func f(flag:bool){var a=[1,2,3];let s=a.asReadOnlySpan().slice(0,3).slice(1,2);while flag{let n=s[0];if n>0{a.clear();break}};a.push(4)}",
        "func f(flag:bool){var a=[1,2,3];let s=a.asReadOnlySpan().slice(0,3).slice(1,2);if flag{a.clear();return};let n=s[0];a.push(n)}",
        "func f(flag:bool){var a=[1];let s=a.asReadOnlySpan();while flag{let n=s[0];a=[2];break}}",
        "func f(){var a=[1,2];let full=a.asReadOnlySpan();let end=full.length();let s=full.slice(1,end);let n=s[0];a[1]=3}",
        "func f(flag:bool){var a=[1];let s=a.asReadOnlySpan();if flag{let n=s.length()}else{a[0]=2}}",
        "func f(){var a=[1];let s1=a.asReadOnlySpan();let s2=a.asReadOnlySpan();let n=s1[0]+s2[0];a=[2]}",
        "func f(){let a=[1];let b=a.clone();let s=a.asReadOnlySpan();let moved=take b;let n=s[0]}",
    ] {
        let checked = check(source);
        assert!(checked.status.success(), "{source}: {checked:?}");
    }
    for (source, code) in [
        ("func f(){var a=[1];let s=a.asReadOnlySpan();a.push(2);let n=s[0]}", "N4201"),
        ("func f(flag:bool){var a=[1,2,3];let s=a.asReadOnlySpan().slice(0,3).slice(1,2);while flag{let n=s[0];if n>0{a.clear();continue}}}", "N4201"),
        ("func f(flag:bool){var a=[1,2,3];let s=a.asReadOnlySpan().slice(0,3).slice(1,2);if flag{a.clear()};let n=s[0]}", "N4201"),
        ("func f(){let a=[1];let s=a.asReadOnlySpan();let moved=take a;let n=s.length()}", "N4201"),
        ("func f(flag:bool){var a=[1];let s=a.asReadOnlySpan();if flag{a=[2]};let n=s[0]}", "N4201"),
        ("func f(flag:bool){var a=[1];let s=a.asReadOnlySpan();while flag{let n=s[0];a.reserve(2)}}", "N4201"),
        ("func f(flag:bool){var a=[1];let s=a.asReadOnlySpan();while flag{let n=s[0];a=[2];continue}}", "N4201"),
        ("func f(){var a=[1];let s=a.asReadOnlySpan();let popped=a.pop();let n=s[0]}", "N4201"),
        ("func f(){let a=[1];let s=a.asReadOnlySpan();let escaped=[s]}", "N4202"),
        ("func f(){let s=[1].asReadOnlySpan()}", "N4202"),
        ("func f(){var a=[1,2];let full=a.asReadOnlySpan();let s=full.slice(0,2).slice(1,2);a.push(3);let n=s[0]}", "N4201"),
        ("func f(){let a=[1];let s=a.asReadOnlySpan().slice(true,1)}", "N2101"),
    ] {
        let checked = check(source);
        assert_eq!(checked.status.code(), Some(1), "{source}: {checked:?}");
        let stderr = String::from_utf8(checked.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn read_only_spans_borrow_owned_elements_without_moving_them() {
    let root = directory();
    let path = root.join("owned-views.nova");
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = include_str!("../../../tools/tests/fixtures/stage-c/owned-views.nova");
    let result = check(source);
    assert!(result.status.success(), "{result:?}");

    for (body, code) in [
        ("func f(){var rows=[Row(1)];let part=rows.asReadOnlySpan();let end=rows.pop();let n=part[0].n}", "N4201"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();let moved=take rows;let n=part[0].n}", "N4201"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();let moved=take part[0]}", "N1102"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();let escaped=part[0]}", "N1102"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();part[0].n=2}", "N1102"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();part[0].edit()}", "N4202"),
        ("func f(){let rows=[Row(1)];let part=rows.asReadOnlySpan();part[0].consume()}", "N4103"),
        ("func f()->ReadOnlySpan<Row>{let rows=[Row(1)];return rows.asReadOnlySpan()}", "N4202"),
        ("func f(rows:Span<Row>){}", "N1102"),
    ] {
        let result = check(&format!(
            "struct Row{{var n:int;func edit(change self){{self.n=2}};func consume(take self){{}};drop{{}}}} {body}"
        ));
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains(code), "{body}: {stderr}");
    }
}

#[test]
fn explicit_initializers_check_field_initialization_and_self_escapes() {
    let root = directory();
    let path = root.join("initializers.nova");
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = include_str!("../../../tools/tests/fixtures/stage-c/initializers.nova");
    let result = check(source);
    assert!(result.status.success(), "{result:?}");
    for source in [
        "struct P{let x:int;init(flag:bool){if flag{self.x=1;return};self.x=2}}func f(){let p=P(true)}",
        "struct P{var x:int;init(flag:bool){if flag{self.x=1};self.x=2}}func f(){let p=P(false)}",
        "struct P{let x:int;init(){if true{self.x=1}}}func f(){let p=P()}",
        "struct P{let x:int;init(){while true{self.x=1;break}}}func f(){let p=P()}",
        "struct D{drop{}}struct P{let v:D;init(take v:D){self.v=v}}func f(){let d=D();let p=P(take d)}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code, message) in [
        (
            "struct P{let x:int;init(){}}",
            "N4101",
            "field declared here",
        ),
        (
            "struct P{let x:int;init(ok:bool){if ok{self.x=1}}}",
            "N4101",
            "field declared here",
        ),
        (
            "struct P{let x:int;init(){let n=self.x;self.x=1}}",
            "N4101",
            "field declared here",
        ),
        (
            "struct P{let x:int;init(){return}}",
            "N4101",
            "field declared here",
        ),
        (
            "struct P{let x:int;init(){self.x=1;self.x=2}}",
            "N3004",
            "let field declared here",
        ),
        (
            "struct P{let x:int;init(ok:bool){if ok{self.x=1};self.x=2}}",
            "N3004",
            "let field declared here",
        ),
        (
            "struct P{let x:int;init(ok:bool){while ok{self.x=1};self.x=2}}",
            "N3004",
            "let field declared here",
        ),
        (
            "struct P{let x:int;init(){see(self);self.x=1}}func see(p:P){}",
            "N4202",
            "self cannot escape",
        ),
        (
            "struct P{let x:int;init(){self.see();self.x=1};func see(self){}}",
            "N4202",
            "self cannot escape",
        ),
        (
            "struct P{init()->Result<int,int>{}}",
            "N2101",
            "enclosing struct",
        ),
        (
            "struct P{init(){return ()}}",
            "N3002",
            "use bare return or Result::Error",
        ),
        (
            "struct P{init(){};init(x:int){}}",
            "N2002",
            "duplicate struct member",
        ),
        (
            "struct P{let x:int;init(){self.x=1}}func f(){let p=P(9)}",
            "N2201",
            "argument count",
        ),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(code) && stderr.contains(message),
            "{source}: {stderr}"
        );
    }
}

#[test]
fn explicit_initializers_preserve_import_aliases_and_visibility() {
    let root = directory();
    let main = root.join("main.nova");
    let library = root.join("library.nova");
    std::fs::write(
        &main,
        "use library::P as Imported;func main(){let value=Imported()}",
    )
    .unwrap();
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .output()
            .unwrap()
    };
    std::fs::write(
        &library,
        "public struct P{private let x:int;public init(n:int=1){self.x=n}}",
    )
    .unwrap();
    let result = check();
    assert!(result.status.success(), "{result:?}");
    std::fs::write(
        &library,
        "public struct P{private let x:int;private init(n:int=1){self.x=n}}",
    )
    .unwrap();
    let result = check();
    assert_eq!(result.status.code(), Some(1));
    let diagnostic = String::from_utf8_lossy(&result.stderr);
    assert!(
        diagnostic.contains("N2004") && diagnostic.contains("initializer is private"),
        "{diagnostic}"
    );
}

#[test]
fn nested_array_inference_uses_typed_peers_without_guessing_or_narrowing() {
    let root = directory();
    let path = root.join("nested.nova");
    let check = |body: &str| {
        std::fs::write(&path, format!(
            "func pair<T>(a:Array<T>,b:Array<T>)->int{{return 1}}func missing<T>(x:T)->Option<T>{{return none}}func identity<T>(x:T)->T{{return x}}func main(){{{body}}}"
        )).unwrap();
        run(&["check", path.to_str().unwrap()])
    };
    for body in [
        "let n=pair([[]],[[1]])",
        "let n=pair([[1]],[[]])",
        "let n=pair(b:[(Array::new())],a:[[1]])",
        "let n=pair([none],[Option::Some(1)])",
        "let rows=[[[]],[[1]]];let options=[none,Option::Some(2)]",
        "let rows=[Array::new(),[2],[]]",
        "let xs:Array<int8>=[1];let n=pair([127],xs)",
        "let a:Option<Array<Array<int>>>=missing([[],[]])",
    ] {
        let out = check(body);
        assert!(out.status.success(), "{body}: {out:?}");
    }
    for (body, code, text) in [
        ("let n=pair([[]],[[]])", "N2103", "empty Array"),
        ("let rows=[[],[]]", "N2103", "empty Array"),
        (
            "let a:Array<Array<int>>=identity([[],[]])",
            "N4202",
            "borrowed value",
        ),
        (
            "let xs:Array<int8>=[1];let n=pair([128],xs)",
            "N2102",
            "outside",
        ),
        (
            "let a=[[true]];let b:Option<Array<Array<int>>>=missing(a)",
            "N2101",
            "expected Array<Array<int32>>, found Array<Array<bool>>",
        ),
        (
            "let a=[1];let b=[true];let n=pair(a,b)",
            "N2101",
            "expected int32, found bool",
        ),
        (
            "let a:Array<int64>=[1];let b:Array<int8>=[1];let n=pair(a,b)",
            "N2101",
            "expected int64, found int8",
        ),
    ] {
        let out = check(body);
        let error = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{body}: {error}");
        assert!(
            error.contains(code) && error.contains(text) && !error.contains("TypeId("),
            "{body}: {error}"
        );
    }
}

#[test]
fn generic_functions_infer_concrete_types_and_reuse_specializations() {
    let root = directory();
    let path = root.join("generics.nova");
    let invoke = |source: &str, command: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let fixture = include_str!("../../../tools/tests/fixtures/stage-d/generics.nova");
    let result = invoke(fixture, "mir");
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(dump.matches("name: \"identity$mono").count(), 4);
    assert_eq!(dump.matches("name: \"descend$mono").count(), 1);
    assert!(!dump.contains("name: \"unused"));

    for source in [
        "func make<T>()->Array<T>{return []}func pick<T>(x:T,take y:T)->T{return y}func f(){let a:Array<int>=[];let b=pick(make(),take a)}",
        "func pick<T>(x:Option<T>,y:Option<T>)->Option<T>{return y}func f(){let y=pick(none,Option::Some(1))}",
        "func identity<T>(x:T)->T{return x}func f(){let a:int8=identity(1);let b:float=identity(2.0)}",
        "func select<A,B>(x:(A,B))->B{return x.1}func f(){let value=select((1,true))}",
    ] {
        let result = invoke(source, "check");
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code, message) in [
        ("func choose<T>(a:T,b:T)->T{return a}func f(){let x:int8=1;let y:int16=2;let v=choose(x,y)}", "N2101", "incompatible type argument"),
        ("func empty<T>()->Array<T>{return []}func f(){let xs=empty()}", "N2101", "cannot infer type argument T"),
        ("func bad<T,T>(p:T)->T{return p}func f(){}", "N2002", "duplicate generic type parameter"),
        ("func unused<T>(value: Missing) -> T { return value }", "N2001", "undefined type name"),
        ("func unused<T>(value: Array<T,T>) {}", "N2101", "type constructor arguments do not match its arity"),
        ("func grow<T>(value:T){let children:Array<T>=[];grow(children)}func main(){grow(0)}", "N8901", "specialization chain starts here"),
        ("func copy<T>(x:T)->T{return x}func f(){let ignored=copy<int>(1)}", "N1103", "comparison operators cannot be chained"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let diagnostic = String::from_utf8_lossy(&result.stderr);
        assert!(diagnostic.contains(code) && diagnostic.contains(message), "{source}: {diagnostic}");
    }
}

#[test]
fn imported_generic_signature_contextualizes_empty_rows_after_named_binding() {
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(root.join("library.nova"),
        "public func count<T>(left:Array<T>,right:Array<T>)->uint64{return left.length()+right.length()}").unwrap();
    let check = |args: &str| {
        std::fs::write(
            &main,
            format!("use library::count as rows;func main(){{let n=rows({args})}}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .output()
            .unwrap()
    };
    for args in ["right:[[]],left:[[1]]", "left:[[1]],right:[[]]"] {
        let result = check(args);
        assert!(result.status.success(), "{result:?}");
    }
    let result = check("right:[[]],left:[[]]");
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("N2103"));
}

#[test]
fn imported_generics_use_nominal_types_from_the_calling_module() {
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(&main, "use library::identity as echo;struct Hidden{let n:int}func main(){let value=echo(Hidden(2));let n=value.n}").unwrap();
    std::fs::write(
        root.join("library.nova"),
        "public func identity<T>(value:T)->T{return value}",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .arg("--source-root")
        .arg(&root)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn interfaces_prove_explicit_implementations_and_constrained_calls() {
    let root = directory();
    let path = root.join("interfaces.nova");
    let invoke = |source: &str, command: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(
        include_str!("../../../tools/tests/fixtures/stage-d/interfaces.nova"),
        "mir",
    );
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(dump.matches("name: \"read$mono").count(), 2);
    assert!(dump.contains("name: \"consume$mono"), "{dump}");
    assert_eq!(dump.matches("name: \"decode$mono").count(), 2);
    assert_eq!(dump.matches("name: \"tagged$mono").count(), 2);
    assert_eq!(dump.matches("name: \"preserve$mono").count(), 1);
    let mutual = "interface I<T>{}struct S implements I<B>{}struct B implements I<S>{}func f<A,B>(x:A,y:B) where A implements I<B>,B implements I<A> {}func main(){f(S(),B())}";
    let proven = invoke(mutual, "check");
    assert!(proven.status.success(), "{proven:?}");
    let unrelated = invoke(
        "interface I<T>{}interface J<T>{}struct S implements I<S>{}func f<A,B>(x:A,y:B) where A implements I<A> + J<B> {}func main(){f(S(),true)}",
        "check",
    );
    let diagnostic = String::from_utf8_lossy(&unrelated.stderr);
    assert_eq!(unrelated.status.code(), Some(1));
    assert!(
        diagnostic.contains("does not implement J<bool>"),
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("Constraint cycle"), "{diagnostic}");
    let nested = invoke(
        "interface I{}interface J<T>{}struct Box<T>{let v:T}struct S implements I,J<Array<Box<bool>>>{}func f<A,B>(x:A,y:B) where A implements I + J<Array<Box<B>>> {}func main(){let n:int32=1;f(S(),n)}",
        "check",
    );
    let error = String::from_utf8_lossy(&nested.stderr);
    assert_eq!(nested.status.code(), Some(1), "{error}");
    assert!(
        error.contains("S does not implement J<Array<Box<int32>>>"),
        "{error}"
    );
    assert!(
        error.contains("Implementations include J<Array<Box<bool>>>"),
        "{error}"
    );
    assert!(!error.contains("does not implement I"), "{error}");
    assert!(error.contains("Check the type arguments"), "{error}");
    let reader = "interface Marker{}interface Read<T>{}struct Reader implements Marker,Read<Array<bool>>,Read<Array<int>>{}func read<A,T>(a:A)->Array<T> where A implements Marker + Read<Array<T>> {return []}func main(){read(Reader())}";
    for ty in ["int", "bool"] {
        let fixed = invoke(
            &reader.replace(
                "read(Reader())",
                &format!("let xs:Array<{ty}>=read(Reader())"),
            ),
            "check",
        );
        assert!(fixed.status.success(), "{fixed:?}");
    }
    let ambiguous = invoke(reader, "check");
    let error = String::from_utf8_lossy(&ambiguous.stderr);
    assert_eq!(ambiguous.status.code(), Some(1), "{error}");
    assert!(
        error.contains("Required: Reader implements Read<Array<T>>"),
        "{error}"
    );
    assert!(
        !error.contains("Required: Reader implements Marker"),
        "{error}"
    );
    let missing = invoke(&mutual.replace("B implements I<S>", "B"), "check");
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("Constraint cycle: B -> A -> B"),
        "{missing:?}"
    );
    for (source, code, message) in [
        ("interface I{func value(self)->int}struct S implements I{}", "N2101", "implementation is missing method value"),
        ("interface I{func value(change self)->int}struct S implements I{func value(self)->int{return 1}}", "N2101", "interface receiver mode does not match"),
        ("interface I{func value(self)->int64}struct S implements I{func value(self)->int{return 1}}", "N2101", "method signature does not match its interface"),
        ("interface I{func copy(self)->Self}struct S implements I{func copy(self)->int{return 1}}", "N2101", "method signature does not match its interface"),
        ("interface I{func update(self,x:int)}struct S implements I{func update(self,other:int){}}", "N2101", "method signature does not match its interface"),
        ("interface I{func update(self,x:int)}struct S implements I{func update(self,x:int=1){}}", "N2101", "method signature does not match its interface"),
        ("interface I{}struct S implements I,I{}", "N2002", "duplicate interface implementation"),
        ("interface I{func value(self);func value(self)}", "N2002", "duplicate interface method"),
        ("interface I{func value(self)->int}struct S{func value(self)->int{return 1}}func f<T>(x:T) where T implements I {}func main(){f(S())}", "N2101", "S does not implement I"),
        ("interface I{func value(self)->int}func f<T>(pair:(T,int))->int{let local=pair.0;return local.value()}", "N2101", "the type parameter needs an interface constraint"),
        ("interface I{}func f<T>(x:T) where T implements I+I {}", "N2002", "duplicate interface constraint"),
        ("interface I{}func f<T>(x:T) where X implements I {}", "N2101", "where must constrain a declared type parameter"),
        ("interface I{}func f(value:I){}", "N2101", "cannot be used as a value type"),
        ("interface I{func value(self)}struct S implements I{private func value(self){}}", "N2004", "a private method cannot satisfy an interface"),
        ("struct I{}struct S implements I{}", "N2101", "expected an interface name"),
        ("interface I<T>{}struct S implements I{}", "N2101", "interface I expects 1 type arguments, got 0"),
        ("interface I<T>{}func f<S>(v:S) where S implements I<int,bool> {}", "N2101", "interface I expects 1 type arguments, got 2"),
        ("interface I<T,T>{}", "N2002", "duplicate generic type parameter"),
        ("interface I<Self>{}", "N2002", "an interface type parameter cannot hide Self"),
        ("interface I<T>{func value(self)->(Self,T)}struct S implements I<bool>{func value(self)->(S,int){return (self,1)}}", "N2101", "method signature does not match its interface"),
        ("interface I<T>{func value(self,arg:T)}struct S implements I<bool>{func value(self,arg:int){}}", "N2101", "method signature does not match its interface"),
        ("interface I<T>{}type Tag=Option<int>;struct S implements I<Tag>, I<int?>{}", "N2002", "duplicate interface implementation"),
        ("interface I<T>{}type Tag=(int,bool);func f<S>(x:S) where S implements I<Tag> + I<(int,bool)> {}", "N2002", "duplicate interface constraint"),
        ("interface I<T>{}struct S implements I<int>{}func f<S,T>(x:S,v:T) where S implements I<T> {}func main(){f(S(),true)}", "N2101", "S does not implement I"),
        ("interface I<T>{func value(self)->T}struct S implements I<int>{func value(self)->int{return 1}}func f<S,T>(x:S)->T where S implements I<T>{return x.value()}func main(){let n=f(S())}", "N2101", "cannot infer type argument T; annotate an argument or the result. Required: S implements I<T>"),
        ("interface I<T>{}struct S implements I<int>{}func f<S,T>(x:S,v:T) where S implements I<T> {}func main(){f(S(),true)}", "N2101", "I<bool>. Implementations include I<int32>"),
        ("interface I<T>{}struct S implements I<bool>,I<int>{}func f<A>(x:A) where A implements I<string> {}func main(){f(S())}", "N2101", "I<string>. Implementations include I<bool>, I<int32>"),
        ("interface I<T>{}struct S{}func f<A>(x:A) where A implements I<A> {}func main(){f(S())}", "N2101", "Constraint cycle: A -> A"),
        ("interface I<T>{}struct S{}func f<A,B>(x:A,y:B) where A implements I<Option<B>>,B implements I<A> {}func main(){f(S(),S())}", "N2101", "Constraint cycle: A -> B -> A"),
        ("interface I<T>{}enum E implements I<int>,I<int>{A}", "N2002", "duplicate interface implementation"),
        ("interface I<T>{}enum E implements I<int>{A}func f<S>(x:S) where S implements I<bool> {}func main(){f(E::A())}", "N2101", "E does not implement I"),
        ("interface I{func value(self)->int}enum E implements I{A}", "N2101", "implementation is missing method value"),
        ("interface I{}enum E implements I{}", "N1102", "empty enums are outside P14"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains(code) && error.contains(message), "{source}: {error}");
    }
}

#[test]
fn interface_bounds_resolve_through_import_aliases() {
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(&main, "use contract::Readable as Reader;use contract::Count;use library::read;struct Box implements Reader<Count>{let n:int;func value(self)->int{return self.n}}func main(){let n=read(Box(2))}").unwrap();
    std::fs::write(
        root.join("contract.nova"),
        "public type Count=int;public interface Readable<T>{func value(self)->T}",
    )
    .unwrap();
    std::fs::write(root.join("library.nova"), "use contract::Readable;public func read<T>(value:T)->int where T implements Readable<int>{return value.value()}").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&main)
        .arg("--source-root")
        .arg(&root)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn nominal_diagnostic_limits_expansion_of_repeated_type_arguments() {
    let mut source = String::from("struct Pair<A,B>{}func f(x:int){}func main(){let x0:int32=0;");
    for i in 1..=6 {
        let prev = i - 1;
        source.push_str(&format!("let x{i}=pair(x{prev},x{prev});"));
    }
    source.push_str("f(x6)}func pair<A,B>(a:A,b:B)->Pair<A,B>{return Pair()}");
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(&main, source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(main)
        .arg("--source-root")
        .arg(root)
        .args(["--diagnostic-format", "json"])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(1), "{errors}");
    assert!(errors.contains("found ..."), "{errors}");
    assert!(!errors.contains("StructId"), "{errors}");
}

#[test]
fn generic_structs_infer_nominal_arguments_and_check_unused_declarations() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str, command: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(
        include_str!("../../../tools/tests/fixtures/stage-d/generic-structs.nova"),
        "mir",
    );
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(dump.matches("name: \"get\"").count(), 2);
    assert_eq!(dump.matches("name: \"read$mono").count(), 1);
    std::fs::write(root.join("library.nova"),
        "public struct Box<T>{let item:T;func get(self)->T{return self.item}}public func wrap<T>(x:T)->Box<T>{return Box(x)}").unwrap();
    for source in [
        "use library::Box as Container;use library::wrap;struct Item{let n:int}func main(){let a:Container<Item>=wrap(Item(3));let b:Item=a.get()}",
        "struct Box<T>{let item:T}type Pair<T>=(Box<T>,T);func pair<T>(n:T)->Pair<T>{return (Box(n),n)}func main(){let p:Pair<bool>=pair(true)}",
        "struct Box<T>{let x:T}interface Tag<T>{}struct S implements Tag<Box<int>>{}func bound<S,T>(s:S,x:T) where S implements Tag<Box<T>> {}func main(){bound(S(),3)}",
        "struct Box<T>{let value:T;init(x:T,ok:bool=true){self.value=x}}func main(){let b:Box<int64>=Box(x:1)}",
        "struct Box<T>{let value:T;init(change x:T){self.value=x}}func main(){var x=2;let b=Box(change x)}",
        "struct Box<T>{let n:T;init(x:T)->Result<Box<T>,int>{self.n=x}}func main(){let r:Result<Box<int64>,int>=Box(5)}",
        "interface Copyable{func copy(self)->Self}struct Box<T> implements Copyable{let value:T;func copy(self)->Box<T>{return self}}func main(){let n=Box(4).copy()}",
    ] {
        let result = invoke(source, "mir");
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, diagnostic) in [
        ("struct Box<T>{let value:T}func f(b:Box){}", "generic struct requires type arguments"),
        ("struct Box<T>{let value:T}func f(b:Box<int,bool>){}", "generic struct expects 1 type arguments, got 2"),
        ("struct Box<T,T>{let value:T}", "duplicate generic type parameter"),
        ("struct Box<T>{let a:T;let a:int}", "duplicate field"),
        ("struct Box<T>{let item:Unknown}", "undefined type name"),
        ("struct Box<T>{let item:T;func f(self)->int{return self.item.m()}}", "the type parameter needs an interface constraint"),
        ("struct Pair<T>{let values:Array<T>}func value<T>(p:Pair<T>)->int{return p.values[0].m()}", "the type parameter needs an interface constraint"),
        ("interface Marker{}interface Ready{}struct S{}struct Guard<T> implements Ready where T implements Marker{let v:T}func useGuard<A>(g:A) where A implements Ready {}func main(){useGuard(Guard(S()))}", "Guard<S> does not implement Ready. Check the type arguments against the where clause"),
        ("struct Phantom<T>{}func main(){let p=Phantom()}", "cannot infer type argument T"),
        ("struct Box<T>{let value:T}func same<T>(x:T,y:T){}func main(){let a:int32=1;same(Box(Box(a)),Box(Box(true)))}", "expected Box<Box<int32>>, found Box<Box<bool>>"),
        ("struct Box<T>{let value:T}func main(){let n:Box<bool>=Box(1)}", "N2101"),
        ("struct A<T>{let value:T}struct B<T>{let value:T}func f<T>(x:A<T>){}func main(){f(B(1))}", "incompatible type argument"),
        ("interface I<T>{func get(self)->T}struct Bad<T> implements I<T>{let item:T}", "implementation is missing method get"),
        ("interface I<T>{func get(self)->T}struct Bad<T> implements I<T>{func get(self)->int{return 1}}", "method signature does not match its interface"),
        ("interface I<T>{}struct Bad<T> implements I<Array<T>>,I<Array<int>>{}", "overlapping generic interface implementations"),
        ("struct Loop<T>{let value:Loop<T>}func f(x:Loop<int>){}", "N2101"),
        ("struct Loop<T>{let value:Loop<Array<T>>}func f(x:Loop<int>){}", "N8901"),
    ] {
        let result = invoke(source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(diagnostic), "{source}: {result:?}");
    }
}

#[test]
fn lambda_scopes_capture_identity_modes_and_escape_diagnostics() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |command: &str, source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&main)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let source = "func f(x:int){var y=3;let z=[2];let g=lambda [x,change y,take z](a:int)=>{y=x+a;return take z}}";
    let output = invoke("resolve", source);
    assert!(output.status.success(), "{output:?}");
    let dump = String::from_utf8(output.stdout).unwrap();
    let captures = dump
        .lines()
        .filter(|l| l.contains(" capture "))
        .collect::<Vec<_>>();
    assert_eq!(captures.len(), 3);
    assert!(captures[0].contains("Read \"x\""));
    assert!(captures[1].contains("Change \"y\""));
    assert!(captures[2].contains("Take \"z\""));
    let nested = invoke(
        "resolve",
        "func f(x:int){let g=lambda (y:int)=>lambda(z:int)=>x+x+y+z}",
    );
    assert!(nested.status.success(), "{nested:?}");
    let dump = String::from_utf8(nested.stdout).unwrap();
    assert_eq!(dump.matches("capture Read \"x\"").count(), 2);
    assert_eq!(dump.matches("capture Read \"y\"").count(), 1);
    assert!(!dump.contains("capture Read \"z\""));
    let shadow = invoke(
        "resolve",
        "const k=1;func f(x:int){let g=lambda(x:int)=>{let y=x;return y+k}}",
    );
    assert!(shadow.status.success(), "{shadow:?}");
    assert!(!String::from_utf8_lossy(&shadow.stdout).contains(" capture "));
    for (source, expected) in [
        (
            "func f(){let g=lambda [missing]()=>1}",
            "undefined name missing",
        ),
        (
            "func f(x:int){let g=lambda [x,x]()=>x}",
            "duplicate lambda capture",
        ),
        (
            "func f(x:int){let g=lambda [x](x:int)=>x}",
            "shadows an explicit capture",
        ),
        (
            "func f(){let g=lambda (x:int,x:int)=>x}",
            "duplicate definition",
        ),
        (
            "func f(x:int,y:int){let g=lambda [y]()=>x+y}",
            "missing from the capture list",
        ),
        (
            "func f(x:int){let g=lambda [change x]()=>x}",
            "requires a mutable binding",
        ),
        (
            "func f(){var x=1;let g=lambda ()=>{x=2}}",
            "must be explicit",
        ),
        (
            "func f(){var x=[1];let g=lambda [x]()=>{x[0]=4}}",
            "different capture mode",
        ),
        (
            "func f(){let x=[1];let g=lambda ()=>take x}",
            "must be explicit",
        ),
        ("func f(){let g=lambda [print]()=>1}", "only local bindings"),
        ("func f(x:int){return lambda()=>x}", "N4202"),
        (
            "func f(x:int){let g=lambda()=>x;let h=g;return (1,h)}",
            "N4202",
        ),
        (
            "func f(){var x=0;let g=lambda [change x]()=>{x=1};return g}",
            "N4202",
        ),
        ("func f(){let g=lambda (x)=>x}", "N2103"),
        (
            "func f(){let x=1;let g=lambda (y:int)=>x+y;let h=g}",
            "N1102",
        ),
        (
            "func f(){let x=[1];return lambda [take x]()=>take x}",
            "N1102",
        ),
    ] {
        let output = invoke("check", source);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(stderr.contains(expected), "{source}: {stderr}");
        if expected == "N1102" {
            assert!(!stderr.contains("N4202"), "{source}: {stderr}");
        }
    }
}

#[test]
fn foreign_callbacks_require_exact_exported_functions_and_unsafe_calls() {
    let root = directory();
    let main = root.join("main.nova");
    let source = r#"
        foreign c Host {
            library "bridge"
            func apply(cb:func(*change void, int32)->int32, ctx:*change void)->int32
        }
        @symbol("c_visit") public func visit(ctx:*change void, n:int32)->int32{return n}
        func run(ctx:*change void)->int32{unsafe{return Host::apply(visit, ctx)}}
    "#;
    for (input, code) in [
        (source.replace("@symbol(\"c_visit\")", ""), "N5101"),
        (source.replace("func(*change void", "func(*void"), "N5101"),
        (source.replace(", int32)->int32", ", uint32)->int32"), "N5101"),
        (source.replace(", int32)->int32", ", int32)->uint32"), "N5101"),
        (source.replace(", int32)->int32", ", change int32)->int32"), "N5101"),
        (source.replace(", int32)->int32", ", int32)->string"), "N5101"),
        (source.replace("apply(visit,", "apply(ctx,"), "N5101"),
        (source.replace("apply(visit,", "apply(0,"), "N5101"),
        (source.replace("unsafe{", "if true{"), "N5102"),
        (r#"foreign c M{library "m";func a(cb:func()->int);@symbol("a") func b(cb:func()->float64)}"#.to_owned(), "N5101"),
        (r#"foreign c M{library "m";func invoke(f:func()->int)}func f(n:int){let cb=lambda () => n; unsafe{M::invoke(cb)}}"#.to_owned(), "N1102"),
    ] {
        std::fs::write(&main, &input).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova")).arg("mir").arg(&main)
            .arg("--source-root").arg(&root).args(["--diagnostic-format", "json"]).output().unwrap();
        assert_eq!(result.status.code(),Some(1),"{input}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(code),"{input}: {result:?}");
    }
}

#[test]
fn foreign_pointer_types_preserve_qualifiers_and_reject_forged_addresses() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func same<T>(p:*T)->*T{return p} func f(p:*int32)->*int32{return same(p)}",
        "func relay<T>(p:T)->T{return p} func f(p:*int32)->*int32{return relay(p)}",
        "type Address = * /*mode*/ change void; func f(p:Address)->bool{return p.isNull()}",
        "func f(p:*void)->bool{let xs=[p];return xs[0].isNull()}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code) in [
        (r#"func test(p:*void)->*change void{return p}"#, "N2101"),
        (r#"func test(p:*int8)->*int32{return p}"#, "N2101"),
        (r#"func test(p:*string){}"#, "N5101"),
        (r#"func test(p:*bool){}"#, "N5101"),
        (r#"func test(p:*int32)->int32{return p as int32}"#, "N2101"),
        (r#"func test(n:int32)->*void{return n as *void}"#, "N2101"),
        (
            r#"func test(p:*int32)->*int64{unsafe{return p as *int64}}"#,
            "N2101",
        ),
        (
            r#"func test(n:uint64)->*void{unsafe{return n as *void}}"#,
            "N2101",
        ),
        (r#"func test(p:*void)->bool{return p.isNull(1)}"#, "N2201"),
        (r#"func test(p:*void){let x=p.isNull}"#, "N5101"),
        (r#"func test(p:*void){let x=p.get()}"#, "N5101"),
        (r#"func test(p:*int32){let x=p + 1}"#, "N2101"),
        (r#"func test(p:*int32){let x=p == p}"#, "N2101"),
        (
            r#"foreign c M{library "m";func write(p:*change int32)}func f(p:*int32){unsafe{M::write(p)}}"#,
            "N2101",
        ),
        (r#"func test(p:*int32){let x=*p}"#, "N1101"),
        (r#"func test(p:*int32){let x=p[0]}"#, "N2101"),
        (
            r#"struct Owner{let raw:*void;drop{}}func useIt(take x:Owner){}func f(p:*void){let x=Owner(p);useIt(take x);useIt(take x)}"#,
            "N4101",
        ),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let err = String::from_utf8_lossy(&result.stderr);
        assert!(err.contains(code), "{source}: {err}");
        assert!(!err.contains("RawPointer {"), "{source}: {err}");
    }
}

#[test]
fn foreign_exports_reject_incompatible_signatures_and_symbol_collisions() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(include_str!(
        "../../../tools/tests/fixtures/stage-e/bridge.nova"
    ));
    assert!(result.status.success(), "{result:?}");
    for source in [
        r#"@symbol("main") public func f(){}"#,
        r#"@symbol("") public func f(){}"#,
        r#"@symbol("f") public func f(take a:int32){}"#,
        r#"@symbol("nova_fn_0") public func f(){}"#,
        r#"@symbol("bad/name") public func f(){}"#,
        r#"@symbol("f") public func f(a:bool){}"#,
        r#"@symbol("f") public func f(change a:int){}"#,
        r#"@symbol("f") public func f()->string{return "x"}"#,
        r#"@symbol("f") public func f<T>(x:T)->T{return x}"#,
        r#"@symbol("f") public func f(){} @symbol("f") public func g(){}"#,
        r#"foreign c M{library "m";func f()} @symbol("f") public func g(){}"#,
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("N5101"),
            "{source}: {result:?}"
        );
    }
    for (source, code) in [
        (r#"@symbol("f") func f(){}"#, "N1101"),
        (r#"@symbol("f") public struct Foo {}"#, "N1102"),
        (r#"@other("f") public func f(){}"#, "N1102"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{source}: {result:?}"
        );
    }
}

#[test]
fn foreign_calls_check_abi_capabilities_and_effects_before_codegen() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let declaration = r#"foreign c Math{library "ucrt";func abs(n:int)->int}"#;
    std::fs::write(
        root.join("math.nova"),
        format!("{declaration} public func safe(n:int16)->int{{unsafe{{return Math::abs(n)}}}}"),
    )
    .unwrap();
    for source in [
        include_str!("../../../tools/tests/fixtures/stage-e/foreign-math.nova"),
        "use math::safe;func main(){let a=safe(-3)}",
        r#"foreign c M{library "lib";func f()->void}func g(){unsafe{M::f()}}"#,
        r#"foreign c M{library "lib";func f(x:int)->int}func g(x:int)->int{unsafe{if x>0{return M::f(x)}else{return 0}}}"#,
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, expected) in [
        (r#"foreign rust M{library "lib";func f()}"#, "N1102"),
        (r#"foreign c M{library "lib";func f(){}}"#, "N1102"),
        (r#"foreign c M{library "lib";func f(x:int=1)}"#, "N1102"),
        (r#"foreign c M{library "lib";func f(x:bool)}"#, "N5101"),
        (r#"foreign c M{library "lib";func f(x:char)}"#, "N5101"),
        (r#"foreign c M{library "lib";func f(x:string)}"#, "N5101"),
        (
            r#"foreign c M{library "lib";func f(x:Array<int>)}"#,
            "N5101",
        ),
        (r#"foreign c M{library "lib";func f()->int?}"#, "N5101"),
        (
            r#"foreign c M{library "lib";func f(change x:int)}"#,
            "N5101",
        ),
        (r#"foreign c M{library "lib";func f(x:int,x:int)}"#, "N2002"),
        (r#"foreign c M{library "../lib";func f()}"#, "N5101"),
        (
            r#"foreign c M{library "lib";@symbol("nova_panic")func f()}"#,
            "N5101",
        ),
        (
            r#"foreign c M{library "lib";@symbol("a")func f(x:int);@symbol("a")func g(x:float)}"#,
            "N5101",
        ),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{source}: {result:?}"
        );
    }
    for (body, expected) in [
        ("func f(){let x=Math::abs(1)}", "N5102"),
        (
            "func f(){unsafe{let x=Math::abs(1)};let y=Math::abs(2)}",
            "N5102",
        ),
        (
            "func f(){let a=lambda()=>Math::abs(1);unsafe{let v=a()}}",
            "N5102",
        ),
        ("func f(){unsafe{let x=Math::abs(true)}}", "N2101"),
        ("func f(){unsafe{let x=Math::abs(n:1)}}", "N2201"),
        ("func f(){unsafe{let x=Math::abs()}}", "N2201"),
        ("func f(){unsafe{let x=Math::missing(1)}}", "N2001"),
        ("func f(){unsafe{let x=Math::abs(1)};let y=x}", "N2001"),
        (
            "func g()->int{unsafe{return Math::abs(2)}}pure func f()->int{return g()}",
            "N3301",
        ),
    ] {
        let result = invoke(&format!("{declaration} {body}"));
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{body}: {result:?}"
        );
    }
}

#[test]
fn class_handles_preserve_ownership_and_exclusive_receivers() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    std::fs::write(
        root.join("lib.nova"),
        "public class A { public let n:int; public func read(self)->int{return self.n} }",
    )
    .unwrap();
    for source in [
        include_str!("../../../tools/tests/fixtures/stage-d/classes.nova"),
        "use lib::A;func f(){let a=A(5);let b=a;let n=b.read()}",
        "class A{let x:int}func f(){let b=A(1);let g=lambda[take b]()=>b.x;let n=g()}",
        "class Node{let children:Array<Node>}func f(){let a=Node([])}",
        "class A{let next:B?} class B{let next:A?} func f(){let b=B(none);let a=A(Option::Some(take b))}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(),"{source}: {result:?}");
    }
    for (source, expected) in [
        (
            "class A{let x:int}func f(){let a=A(1);let b=a;let y=a.x}",
            "N4101",
        ),
        (
            "class A{let x:int}func f(){let a=A(1);let b=(a,a)}",
            "N4101",
        ),
        (
            "class A{let x:int}func f(){let b=A(1);let d=Shared::new(take b);let y=b.x}",
            "N4101",
        ),
        ("class A{let x:int}func f(a:A){let b=a}", "N4201"),
        ("class A{let x:int;drop{let b=take self}}", "N4201"),
        ("class A{let x:int;drop{self=A(1)}}", "N4201"),
        (
            "class A{let x:int}func g(a:A,change b:A){}func f(){var a=A(1);g(a,change a)}",
            "N4201",
        ),
        ("class A{let x:int}func f(a:A)->A{return a}", "N4202"),
        ("class A{var x:int;func f(self){self.x=3}}", "N3004"),
        (
            "class A{var x:int;func f(change self){self.x=3}}func f(){let a=A(1);a.f()}",
            "N3004",
        ),
        ("class A{let x:int}func f(){const a=A(1)}", "N3201"),
        ("class A{let x:int}func f(){let a=A(1);let x=a==a}", "N2101"),
        (
            "class A{let x:int}func f(){let a=A(1);let b=[a];let c=b.clone()}",
            "N1102",
        ),
        (
            "class A{let x:int;drop{print(\"d\")}}pure func f(){let b=A(1)}",
            "N3301",
        ),
        ("struct A{let a:A}", "N2101"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{source}: {result:?}"
        );
    }
}

#[test]
fn shared_handles_require_explicit_clones_and_reject_borrowed_payloads() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(include_str!(
        "../../../tools/tests/fixtures/stage-d/shared.nova"
    ));
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    for operation in [
        "SharedNew(",
        "Downgrade(",
        "HandleClone(",
        "Upgrade(",
        "SharedGet(",
        "DropHandle(",
    ] {
        assert!(dump.contains(operation), "{operation}");
    }
    for source in [
        "func f(i:int){let s:shared /* trivia */ int64=Shared::new(i)}",
        "func f(a:shared int)->shared int{return a.clone()}",
        "func f(){let x=Shared::new(1);let y=Shared::new(take x);let z=y.clone()}",
        "func f(){let x=Shared::new(());let n=x.get()}",
        "enum Shared{new(int)} func f(){let a:Shared=Shared::new(42)}",
        "func f(){let a=Shared::new(1);let b:shared int?=a.downgrade().upgrade()}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source,expected) in [
        ("func f(a:shared Span<int>){}", "N2101"),
        ("func f(a:weak Array<ReadOnlySpan<int>>){}", "N2101"),
        ("func f(){let s=Shared::new(1);let b=s;let x=s.get()}", "N4101"),
        ("func f(){let a=Shared::new(1);let w=a.downgrade();let b=w;let z=w.upgrade()}", "N4101"),
        ("func f(){let a=[1];let s=Shared::new(take a);let x=a[0]}", "N4101"),
        ("func f(){let a=[1];let s=Shared::new(a)}", "N2201"),
        ("func f(){let a=[1];let s=Shared::new(take a);let x=s.get()}", "N2101"),
        ("func f(){let s=Shared::new(1);let w=s.downgrade();let x=w.get()}", "N2001"),
        ("func f(){let s=Shared::new(1);let x=s.upgrade()}", "N2001"),
        ("func f(){let s=Shared::new(1);let x=s.asSpan()}", "N2001"),
        ("func f(){let s=Shared::new(1);let x=s.clone(1)}", "N2201"),
        ("func f(){let s=Shared::new(1);let x=s.clone}", "N1102"),
        ("func f(){let s=Shared::new(x:1)}", "N2201"),
        ("func f(){let s=Shared::new()}", "N2201"),
        ("func f(a:shared int)->shared int{return a}", "N4202"),
        ("struct R{let x:int;drop{print(\"d\")}} pure func test(){let x=R(1);let s=Shared::new(take x)}", "N3301"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(),Some(1),"{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(expected),"{source}: {result:?}");
    }
}

#[test]
fn lambda_calls_infer_returns_and_preserve_call_rules() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(include_str!(
        "../../../tools/tests/fixtures/stage-d/lambdas.nova"
    ));
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(dump.matches("name: \"$lambda").count(), 22);
    std::fs::write(root.join("lib.nova"), "func twice(x:int)->int{return x*2}public func make(x:int)->int{let g=lambda(n:int)=>twice(n);return g(x)}public func invoke(g:func(int)->int)->int{return g(twice(2))}").unwrap();
    for source in [
        "use lib::make;func main(){let n=make(2)}",
        "func f(){let inc=lambda(x:int)=>x+1;let twice=lambda(x:int)=>inc(inc(x));let n=twice(2)}",
        "func f(){let a=lambda(x:bool)=>x;let y=a(true);if y{let a=lambda(x:int)=>x;let z=a(4)}}",
        "func id<T>(x:T)->T{return x}func f(){let a=lambda()=>id(5);let n:int=id(a())}",
        "func f(){let a=lambda()=>{return};a()}",
        "func f(){let id:func(int)->int=lambda(x)=>x;let y=id(5)}",
        "func f(g:func(int)->int) { g(1) }",
        "func f(){let a=lambda()=>1;let pair=(a,1);let n=pair.0()}",
        "func f(){var a=lambda()=>1;a=lambda()=>2;let n=a()}",
        "func apply(g:func(int)->int)->int{return g(4)} func f(){let n=apply(lambda(x)=>x+1)}",
        "func apply(g:func(int)->int){} func f(v:int){apply(lambda(x:int)=>x+v)}",
        "use lib::invoke;func f(v:int){let n=invoke(lambda(x)=>x+v)}",
        "use lib::invoke as run;func pass(op:func(int)->int)->int{return run(op)}func f(v:int){let n=pass(lambda(x)=>x+v)}",
        "use lib::invoke;func f(v:int){let c=lambda(x:int)=>x+v;if true{let v=false;let n=invoke(c)}let m=c(2)}",
        "func f(){let g:func(int, int)->int=lambda(x:int,y)=>x+y;let n=g(y:2,x:1)}",
        "func f(){let g:func(take Array<int>)->Array<int>=lambda(take x)=>take x;let a=[1];let b=g(take a)}",
        "func f(){let g:func()->int64=lambda()=>2147483648;let y:int64=g()}",
        "func id<T>(x:T)->T{let f:func(T)->T=lambda(v)=>v;return f(x)}func main(){let n=id(3)}",
        "func f(x:int){let g=lambda()=>{let x=x+1;return x};let n=g()}",
        "func f(x:int){let g=lambda()=>x;let h=lambda(x:bool)=>{if x{return g()}return 3};let n=h(true)}",
        "func f(x:int){let g=lambda(y:int)=>{let h=lambda[x,y]()=>x+y;return h()};let n=g(4)}",
        "func f(x:int){let n=(lambda [x](y:int)=>x+y)(2)}",
        "func f(){let x=[1];let g=lambda()=>x[0];let n=g();let v=take x}",
        "func f(){let x=[1];let g=lambda[take x]()=>x[0];let n=g();let m=g()}",
        "func f(){let x=[1];let g=lambda[take x]()=>take x;if true{let a=g()}else{let b=g()}}",
        "func f(){let x=[1];let y=(lambda [take x]()=>take x)()}",
        "func f(){let x=[1];let g=lambda[take x]()=>{let h=lambda[take x]()=>take x;return h()};let a=g()}",
        "func f(){let x=[1];let g=lambda[take x]()=>x[0];let h=lambda()=>g();let n=h()}",
        "func f(){let a=lambda(x:bool)=>{if x{return 1}else{return 2}};let n:int=a(true)}",
        "func f(){let a=lambda(x:Span<int>)=>x.changeAt(0);var v=[1];let p=a(v.asSpan());p[0]=3}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, expected) in [
        ("func f(){let g:func(int)->int=lambda()=>1}", "lambda parameter count"),
        ("func f(){let g:func(change int)->int=lambda(x)=>x}", "lambda parameter mode"),
        ("func f(){let g:func(int)->int=lambda(x:bool)=>1}", "lambda parameter type"),
        ("func f(){let g:func(int)->bool=lambda(x)=>x}", "N2101"),
        ("func f(){let g:func(int)->int=lambda(x)=>{if x>0{return x}}}", "N3003"),
        ("func f(){let g:func(int)->int=lambda(x)=>x;let n=g(false)}", "N2101"),
        ("func f(){let a=lambda(x:bool)=>{if x{return 1}return false}}", "lambda return types do not agree"),
        ("func f(){let a=lambda(x:bool)=>{if x{return 1}}}", "N3003"),
        ("func f(){let a=lambda(x:bool)=>x;let y=a(1)}", "N2101"),
        ("func f(){let a=lambda(x:int)=>x;let y=a()}", "N2201"),
        ("func f(){let a=lambda(change x:int)=>{x=2};let n=1;a(change n)}", "N3004"),
        ("func f(){let a=lambda(take x:Array<int>)=>take x;let v=[1];let y=a(take v);let z=v[0]}", "N4101"),
        ("func f(){let a=lambda()=>{var v=[1];return v.asSpan()}}", "N4202"),
        (r#"pure func f(){let a=lambda()=>print("x");a()}"#, "N3301"),
        ("func f(v:int){let a=lambda()=>v;let bad=(a,1)}", "N1102"),
        ("func f(v:int){var a=lambda()=>v;a()}", "N1102"),
        ("func twice(g:func()->int)->int{return g()+g()}func f(){var v=0;let c=lambda()=>v;v=42;let n=twice(c)}", "N4201"),
        ("func extract(g:func()->Array<int>)->Array<int>{return g()}func f(){let v=[1];let c=lambda[take v]()=>take v;let a=extract(c);let b=extract(c)}", "N4101"),
        ("func apply(g:func()->int)->int{return g()}func f(){let v=[1];let c=lambda[take v]()=>v[0];let n=v[0];let a=apply(c)}", "N4101"),
        ("func save(g:func()->int)->func()->int{return g}func f(v:int){let c=lambda()=>v;let a=c();let b=save(c)}", "N1102"),
        ("func save(g:func()->int)->func()->int{return g}func pass(op:func()->int){let a=save(op)}func f(v:int){pass(lambda()=>v)}", "N1102"),
        ("func cycle(op:func()->int){cycle(op)}func f(v:int){cycle(lambda()=>v)}", "N1102"),
        ("func extract(g:func()->Array<int>)->Array<int>{return g()}func pass(op:func()->Array<int>){let a=extract(op);let b=extract(op)}func f(){let v=[1];pass(lambda[take v]()=>take v)}", "N4101"),
        ("func save(g:func(int)->int)->func(int)->int{return g} func f(v:int){let h=save(lambda(x:int)=>x+v)}", "N1102"),
        ("func apply(g:func(int)->int){} func f(v:int){apply(lambda(x:bool)=>v)}", "N2101"),
        ("func twice(g:func()->Array<int>){let a=g();let b=g()} func f(){let v=[1];twice(lambda[take v]()=>take v)}", "N4101"),
        ("func useOnce(g:func()->int){}func f(){let v=[1];useOnce(lambda[take v]()=>v[0]);let n=v[0]}", "N4101"),
        ("func apply(g:func()->int,change v:int)->int{return g()}func f(){var v=42;let n=apply(lambda()=>v,change v)}", "N4201"),
        ("func apply(g:func(change int)->int){} func f(){apply(lambda(x)=>x)}", "N2101"),
        ("func f(x:int){let g=lambda(y:int)=>x+y;let n=g(x:2)}", "known parameter labels: y"),
        ("func f(){let x=[1];let g=lambda()=>x[0];let v=take x;let n=g()}", "N4101"),
        ("func f(){let x=[1];let v=take x;let g=lambda()=>x[0]}", "N4101"),
        ("func f(){let x=[1];let g=lambda[take x]()=>x[0];let n=x[0]}", "N4101"),
        ("func f(){let x=[1];let g=lambda[take x]()=>take x;let a=g();let b=g()}", "N4101"),
        ("func f(){let x=[1];let g=lambda[take x]()=>take x;while true{let a=g()}}", "N4101"),
        ("func f(x:Array<int>){let g=lambda[take x]()=>x[0]}", "N4201"),
        ("func f(){let x=[1];let g=lambda[take x]()=>take x;if true{let a=g()};let b=g()}", "N4101"),
        ("func f(){let x=[1];let g=lambda[take x]()=>take x[0]}", "N4103"),
        ("func f(){var x=[1];let s=x.asSpan();let g=lambda()=>s[0];let n=g()}", "N1102"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(expected), "{source}: {result:?}");
    }
}

#[test]
fn lambda_returned_environments_preserve_ownership_and_module_identity() {
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(root.join("library.nova"), "func adjust(x:int)->int{return x+1}public func make(take items:Array<int>)->func(int)->int{return lambda[take items](i)=>adjust(items[i])}").unwrap();
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        include_str!("../../../tools/tests/fixtures/stage-d/closure-choices.nova"),
        "use library::make;func main(){let items=[9];let g=make(take items);let n=g(0)}",
        "func make()->func(int)->int{return lambda(x)=>x+1}func f(){let g=make();let n=g(4)}",
        "func make()->func()->int{let a=[2];let b=[3];return lambda[take a,take b]()=>a[0]+b[0]}func f(){let g=make();let z=g()+g()}",
        "func make()->func()->Array<int>{let a=[2];let b=[3];return lambda[take a,take b]()=>take b}func f(){let g=make();let z=g()}",
        "func make()->func(bool)->Array<int>{let a=[2];let b=[3];return lambda[take a,take b](first)=>{if first{return take a}return take b}}func f(){let g=make();let z=g(false)}",
        "func make(take xs:Array<int>)->func()->int{return lambda[take xs]()=>xs[0]}func f(){let x=[1];let g=make(take x);let n=g()+g()}",
        "func make()->func()->int{let x=[1];return lambda[take x]()=>x[0]}func main(){let g=make();let n=g()}",
        "func make(take xs:Array<int>)->func()->Array<int>{return lambda[take xs]()=>take xs}func f(){let x=[1];let g=make(take x);let n=g()}",
        "func make()->func(int)->int{return lambda(x)=>x}func main(){let g=make();if true{let x=false;let z=g(3)}}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code) in [
        ("func make(flag:bool)->func()->Array<int>{if flag{let a=[1];return lambda[take a]()=>take a}return lambda()=>[2]}func f(){let g=make(false);let a=g();let b=g()}", "N4101"),
        ("func make(flag:bool)->func()->int{let a=[1];if flag{return lambda()=>a[0]}return lambda()=>2}", "N4202"),
        ("func make(flag:bool)->func(int)->int{if flag{return lambda()=>1}return lambda(x)=>x}", "lambda parameter count"),
        ("func make(flag:bool)->func(int)->int{if flag{return lambda(x)=>false}return lambda(x)=>x}", "N2101"),
        ("func make(take xs:Array<int>)->func()->Array<int>{return lambda[take xs]()=>take xs}func f(){let x=[1];let g=make(take x);let n=g();let z=g()}", "N4101"),
        ("func make()->func()->Array<int>{let a=[2];let b=[3];return lambda[take a,take b]()=>take b}func f(){let g=make();let z=g();let y=g()}", "N4101"),
        ("func make()->func()->int{let a=[2];let b=[3];return lambda[take a,b]()=>a[0]+b[0]}func f(){let g=make();let z=g()+g()}", "N4202"),
        ("func make()->func()->int{let x=[1];return lambda()=>x[0]}", "N4202"),
        ("func make(x:Array<int>)->func()->int{return lambda[take x]()=>x[0]}", "N4201"),
        ("func make()->func(int)->int{return lambda()=>3}", "N2101"),
        ("func make()->func(int)->int{return lambda(x)=>false}", "N2101"),
        ("func make()->func(int)->int{return lambda(x)=>x}func main(){let g=make();let n=g(false)}", "N2101"),
        ("func make()->func()->int{let x=[1];return lambda[take x]()=>x[0]}func main(){let g=make();let bad=g[0]}", "N1102"),
        ("func make()->func()->int{if true{return [1]}let x=[2];return lambda[take x]()=>x[0]}", "N1102"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(code), "{source}: {result:?}");
    }
    std::fs::write(
        root.join("library.nova"),
        "func adjust(x:int)->int{return x+1}public func make(flag:bool)->func(int)->int{if flag{return lambda(x)=>adjust(x)}return lambda(value)=>value*2}",
    )
    .unwrap();
    let result = invoke("use library::make;func main(){let g=make(false);let x=g(x:4);let y=g(5)}");
    assert!(result.status.success(), "{result:?}");
}

#[test]
fn lambda_capture_loans_follow_branches_loops_and_reborrows() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func f(){var x=0;let g=lambda[change x]()=>{x=x+1};g();g();let n=x}",
        "func f(){var x=0;let g=lambda()=>x;let y=x;let n=g();x=3}",
        "func f(cond:bool){var x=0;let g=lambda[change x]()=>{x=2};if cond{g()}else{x=10}}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=x+1};g();let h=lambda[change x]()=>{x=3};h()}",
        "func f(){var x=[1];let g=lambda[change x]()=>{x.push(2)};g();g()}",
        "func f(change x:int){let g=lambda[change x]()=>{x=x+1};g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};if true{let x=false;g()}}",
        "func f(){var x=0;let a=lambda()=>x;let b=lambda()=>x;let n=a()+b();x=2}",
        "func f(cond:bool){var x=0;while cond{let g=lambda[change x]()=>{x=2};g();x=0}}",
        "func f(){var x=0;(lambda[change x]()=>{x=2})();let n=x}",
        "func f(flag:bool){var x=0;let g=lambda[change x]()=>{x=2};if flag{x=3;return};g()}",
        "struct S{var a:Array<int>}func f(flag:bool){var x=S([1]);let g=lambda()=>x.a[0];if flag{let y=take x;return};let z=g()}",
        "func f(flag:bool){var x=0;let g=lambda[change x]()=>{x=2};while flag{g();x=3;break}}",
        "func f(flag:bool){var x=0;while flag{x=1;let g=lambda[change x]()=>{x=2};if flag{g();continue};g()}}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for source in [
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};let n=x;g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};let h=lambda[change x]()=>{x=3};g();h()}",
        "func f(){var x=0;let g=lambda()=>x;x=3;let n=g()}",
        "func f(flag:bool){var x=0;let g=lambda[change x]()=>{x=2};while flag{g();x=3;continue}}",
        "func f(flag:bool){var x=0;let g=lambda[change x]()=>{x=2};if flag{x=3;g();return};g()}",
        "func f(flag:bool){var x=[1];let s=x.asReadOnlySpan();let g=lambda[change x]()=>{x.push(2)};if flag{g()};let n=s[0]}",
        "func f(cond:bool){var x=0;let g=lambda[change x]()=>{x=2};while cond{g();x=0}}",
        "func f(){var x=[1];let s=x.asSpan();let g=lambda[change x]()=>{x[0]=2};s[0]=3;g()}",
        "func f(){var x=[1];let g=lambda[change x]()=>{x[0]=2};let s=x.asSpan();s[0]=3;g()}",
        "func f(){var x=0;let g=lambda[change x](y:int)=>{x=y};g(x)}",
        "func f(){var x=0;let g=lambda()=>x;x=4;let h=lambda()=>g();let n=h()}",
        "func f(){var x=0;let g=lambda()=>x;let h=lambda()=>g();x=4;let n=h()}",
        "func f(){var x=[1];let g=lambda()=>x[0];x.push(2);let z=g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};let h=lambda()=>x;g();let z=h()}",
        "func f(){var x=[1];let g=lambda[change x]()=>{x[0]=2};let y=take x;x=[2];g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};let y=1+x;g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};g();x=3;g()}",
        "func f(){var x=0;let g=lambda[change x]()=>{x=2};let n=g();let h=lambda()=>x;x=4;let z=h()}",
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("N4201"), "{source}: {result:?}");
    }
}

#[test]
fn no_panic_requires_proven_calls_and_preserves_identifier_compatibility() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func noPanic()->int{return 5}func main(){let n=noPanic()}",
        "// nova: 0.2\nfunc noPanic()->int{return 5}func main(){let n=noPanic()}",
        "// nova: 0.2\npublic pure noPanic func f(x:int)->int{return g(x)}func g(x:int)->int{return x.wrappingAdd(1)}",
        "// nova: 0.2\nnoPanic func f(x:Option<int>)->int{return x.unwrapOr(0)}",
        "// nova: 0.2\nnoPanic func f(x:Result<int,int>)->Result<int,int>{let n=try x;return Result::Success(n)}",
    ] {
        let out=invoke(source);
        assert!(out.status.success(),"{source}: {out:?}");
    }
    let explanation = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["explain", "N3302"])
        .output()
        .unwrap();
    assert!(explanation.status.success());
    assert!(String::from_utf8_lossy(&explanation.stdout).contains("unwrapOr"));
    for source in [
        "noPanic func legacy(){}",
        "// nova: 0.2\nnoPanic func generic<T>(x:T)->T{return x}",
    ] {
        let out = invoke(source);
        assert_eq!(out.status.code(), Some(1), "{source}: {out:?}");
    }
    std::fs::write(
        root.join("lib.nova"),
        "public func risk(x:int)->int{return x+1}",
    )
    .unwrap();
    let out = invoke("// nova: 0.2\nuse lib::risk\nnoPanic func f(x:int)->int{return risk(x)}");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("N3302"),
        "{out:?}"
    );
    for (source, site) in [
        ("noPanic func f(x:int)->int{return x+1}", "x+1"),
        (
            "noPanic func f(x:Option<int>)->int{return x.unwrap()}",
            "x.unwrap()",
        ),
        (
            "noPanic func f(x:int)->int{return g(x)}func g(x:int)->int{return x+1}",
            "g(x)",
        ),
        (
            "noPanic func f(x:int)->int{return g(x)}func g(x:int)->int{return f(x)}",
            "g(x)",
        ),
        ("noPanic func f(x:int)->int{return f(x)}", "f(x)"),
    ] {
        let source = format!("// nova: 0.2\n{source}");
        let out = invoke(&source);
        let text = String::from_utf8_lossy(&out.stderr);
        let start = source.find(site).unwrap();
        assert_eq!(out.status.code(), Some(1), "{source}: {out:?}");
        assert!(
            text.contains("N3302")
                && text.contains("declared noPanic here")
                && text.contains(&format!(r#""start":{start},"end":{}"#, start + site.len())),
            "{source}: {text}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn pure_functions_trace_calls_aliases_and_destructors() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    std::fs::write(
        root.join("lib.nova"),
        r#"public pure func read(x:int)->int{return x}public func log(){print("io")}"#,
    )
    .unwrap();
    for source in [
        include_str!("../../../tools/tests/fixtures/stage-d/pure.nova"),
        "use lib::read;public pure func f()->int{return read(3)}",
        "func edit(change x:int){x=4}pure func f()->int{var local=1;edit(change local);return local}",
        "pure func f(change x:int)->int{return x+1}",
        "struct S{var x:int; public pure func read(self)->int{return self.x}}",
        "struct S{var x:int;drop{self.x=2}}pure func f(){let x=S(1)}",
        "pure func f(s:Span<int>)->int{return s[0]}",
        r#"struct S{let n:int;drop{print("drop")}}pure func f(a:S)->int{return a.n}"#,
        r#"struct S{let n:int;drop{print("drop")}}pure func make()->S{return S(1)}"#,
        r#"struct S{drop{print("drop")}}pure func forward(take s:S)->S{return take s}"#,
        r#"struct S{drop{print("drop")}}pure func make()->Array<S>{let a=[S()];return take a}"#,
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for source in [
        r#"pure func f(){print("x")}"#,
        "use lib::log;pure func f(){log()}",
        r#"func a(){b()}func b(){a();print("x")}pure func f(){a()}"#,
        r#"struct S{drop{print("cleanup")}}pure func f(){let x=[S()]}"#,
        r#"struct S{init(){print("init")}}pure func f(){let x=S()}"#,
        r#"pure func f<T>(a:T) where T implements I {a.read()}interface I{func read(self)}struct B implements I{func read(self){print("x")}}func main(){f(B())}"#,
        r#"struct S{drop{print("drop")}}pure func f(take s:S){}"#,
        r#"struct S{drop{print("drop")}}pure func f(take s:S,flag:bool)->S{if flag{return take s}return S()}"#,
        r#"struct S{drop{print("drop")}}pure func f()->S{var a=S();a=S();return take a}"#,
        "pure func f(change x:int){x=4}",
        "pure func f(change a:Array<int>){a.push(2)}",
        "pure func f(change a:Array<int>){let v=a.asSpan();v[0]=1}",
        "func edit(change x:int){x=4}pure func f(change y:int){edit(change y)}",
        "struct S{var n:int;func set(change self){self.n=4}}pure func f(change s:S){s.set()}",
        "struct S{var n:int;pure func set(change self){self.n=4}}",
        "func edit(change x:int){x=4}struct S{var n:int}pure func f(change s:S){edit(change s.n)}",
        "pure func f(s:Span<int>){let a=s.changeAt(0);a[0]=1}",
        "pure func f(s:Span<int>){match s.getChange(0){Option::Some(v)=>{v[0]=1},none=>{}}}",
        "func first(s:Span<int>)->Span<int>{return s.changeAt(0)}pure func f(s:Span<int>){let a=first(s);a[0]=1}",
        "func edit(s:Span<int>){s[0]=1}pure func f(s:Span<int>){let (a,b)=s.splitAt(1);edit(b)}",
    ] {
        let result = invoke(source);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(stderr.contains("N3301") && stderr.contains("declared pure here"), "{source}: {stderr}");
    }
    let result = invoke("interface I{pure func f(self)}struct S implements I{func f(self){}}");
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("requires a pure implementation"),
        "{result:?}"
    );
}

#[test]
fn generic_pattern_binders_require_their_own_interface_witness() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |body: &str| {
        std::fs::write(
            &main,
            format!(
                "interface Read{{func get(self)->int}}
            struct S implements Read{{func get(self)->int{{return 4}}}}
            enum E<T>{{V(T)}}struct Box<T>{{let n:int;let value:T}}
            {body}"
            ),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func f<T>(a:E<T>)->int where T implements Read {match a{E::V(v)=>{return v.get()}}}func main(){let n=f(E::V(S()))}",
        "func f<T>(a:Box<T>)->int where T implements Read {let Box(..,v)=a;return v.get()}func main(){let n=f(Box(0,S()))}",
        "func f<T>(a:Box<T>)->int where T implements Read {let Box(value:v,..)=a;return v.get()}func main(){let n=f(Box(0,S()))}",
        "func f<T>(a:(S,T))->int{let (v,_)=a;return v.get()}func main(){let n=f((S(),true))}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for source in [
        "func f<T>(a:E<T>)->int{match a{E::V(v)=>{return v.get()}}}func main(){let n=f(E::V(S()))}",
        "func f<T>(a:E<T>)->int{match a{E::V(v) if v.get()>0=>{return 1},_=>{return 0}}}",
        "func f<T>(a:(int,bool,T))->int{let (_,..,v)=a;return v.get()}",
        "func f<T>(a:Box<T>)->int{let Box(value:v,..)=a;return v.get()}",
        "func f<T>(a:Box<T>)->int{let Box(..,v)=a;return v.get()}",
        "func f<T>(a:(int,T))->int{let (_,v):(int,T)=a;return v.get()}",
        "func f<T>(a:Option<T>)->int{match a{Option::Some(v)=>{return v.get()},_=>{return 0}}}",
        "func f<T,U>(a:Result<T,U>)->int where T implements Read {match a{Result::Error(v)=>{return v.get()},_=>{return 0}}}",
        "func f<T>(a:E<Box<(bool,T)>>)->int{match a{E::V(Box(..,(_,v)))=>{let local=v;return local.get()}}}",
        "func f<T>(take a:E<T>)->int{match take a{E::V(v)=>{return v.get()}}}",
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(stderr.lines().filter(|line| line.contains("the type parameter needs an interface constraint")).count(), 1, "{source}: {stderr}");
    }
}

#[test]
fn generic_enums_infer_variants_and_check_nominal_identity() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = invoke(include_str!(
        "../../../tools/tests/fixtures/stage-d/generic-enums.nova"
    ));
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        String::from_utf8(result.stdout)
            .unwrap()
            .matches("name: \"read$mono")
            .count(),
        1
    );
    std::fs::write(root.join("library.nova"), "public enum Event<T>{Idle;Data(T)} public func wrap<T>(x:T)->Event<T>{return Event::Data(x)}").unwrap();
    for source in [
        "use library::Event as E;use library::wrap;struct S{}func main(){let a:E<S>=wrap(S());let b=E::Data(S());match a{E::Idle=>{},E::Data(v)=>{}}}",
        "enum E<T>{Idle;Value(T)}func f<T>(x:E<T>,y:T){}func main(){f(E::Idle,3);f(E::Idle(),true)}",
        "enum E<T>{Data(Array<T>)}func main(){let a:E<int64>=E::Data([]);let b=E::Data([true])}",
        "enum E<A,B>{Left(A);Right(B)}func main(){let a:E<int64,bool>=E::Left(4);let b:E<int64,bool>=E::Right(true)}",
        "enum E<T>{V(T)}interface Tag<T>{}struct S implements Tag<E<int>>{}func f<A,T>(a:A,b:T) where A implements Tag<E<T>> {}func main(){f(S(),1)}",
        "enum E<T>{Empty}func main(){let a:E<bool>=E::Empty;let b:E<int>=E::Empty()}",
    ] {
        let result = invoke(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, diagnostic) in [
        (
            "enum E<T>{V(T)}func f(x:E){}",
            "generic enum requires type arguments",
        ),
        (
            "enum E<T>{V(T)}func f(x:E<int,bool>){}",
            "generic enum expects 1 type arguments, got 2",
        ),
        ("enum E<T,T>{V(T)}", "duplicate generic type parameter"),
        ("enum E<T>{V(T);V(int)}", "duplicate variant"),
        ("enum E<T>{V(Unknown)}", "undefined type name"),
        (
            "enum E<T>{Idle}func main(){let a=E::Idle}",
            "cannot infer type argument T",
        ),
        (
            "enum E<T>{Idle}func main(){let a=E::Idle()}",
            "cannot infer type argument T",
        ),
        (
            "enum E<A,B>{L(A);R(B)}func main(){let a=E::L(3)}",
            "cannot infer type argument B",
        ),
        (
            "enum E<T>{V(T)}func main(){let a=E::Bad(1)}",
            "undefined variant",
        ),
        (
            "enum E<T>{V(T)}func main(){let a=E::V(1,2)}",
            "variant argument arity does not match",
        ),
        (
            "enum E<T>{V(T)}func main(){let a=E::V(x:1)}",
            "positional arguments only",
        ),
        ("enum E<T>{V(T,T)}func main(){let a=E::V(1,true)}", "N2101"),
        ("enum E<T>{V(T)}func main(){let a:E<bool>=E::V(3)}", "N2101"),
        (
            "enum E<T>{V(T)}enum F<T>{V(T)}func f<T>(x:E<T>){}func main(){f(F::V(3))}",
            "incompatible type argument",
        ),
        (
            "interface I{func f(self)}enum E<T> implements I{V(T)}",
            "implementation is missing method f",
        ),
        (
            "interface I<T>{}enum E<T> implements I<T>,I<int>{V(T)}",
            "overlapping generic interface implementations",
        ),
        ("interface Tag<T>{}enum E<T> implements Tag<T>{V(T)} func f<A>(a:A) where A implements Tag<bool> {}func main(){f(E::V(3))}", "E<int32> does not implement Tag<bool>"),
        ("enum E<T>{V(E<T>)}func f(x:E<int>){}", "N2101"),
        ("enum E<T>{V(E<Array<T>>)}func f(x:E<int>){}", "N8901"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(diagnostic),
            "{source}: {result:?}"
        );
    }
}

#[test]
fn conditional_implementations_require_a_proven_inner_witness() {
    let root = directory();
    let main = root.join("main.nova");
    let invoke = |source: &str| {
        std::fs::write(&main, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let library = "public interface Read{func read(self)->int}
        public struct Leaf implements Read{func read(self)->int{return 9}}
        public struct Wrap<T> implements Read where T implements Read {
            let item:T
            func read(self)->int{return self.item.read()}
            func ready(self)->bool{return true}
        }";
    std::fs::write(root.join("library.nova"), library).unwrap();
    let result = invoke("use library::Wrap as W;use library::Leaf;func main(){let a=W(Leaf());let b=W(3);let x=a.read();let y=b.ready()}");
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(dump.matches("name: \"read\"").count(), 2);
    assert_eq!(dump.matches("name: \"ready\"").count(), 2);
    let result = invoke("interface M<T>{}interface N{}struct S implements M<int>{}struct X<T> implements N where T implements M<int>{let v:T}func f<A>(a:A) where A implements N {}func main(){f(X(S()))}");
    assert!(result.status.success(), "{result:?}");
    for (source, diagnostic) in [
        ("use library::Wrap;func main(){let n=Wrap(9).read()}", "method requires the conditional interface bounds"),
        ("use library::Wrap;use library::Read;func f<T>(x:T) where T implements Read {}func main(){f(Wrap(Wrap(9)))}", "does not implement Read"),
        ("interface M<T>{}interface N{}struct S implements M<bool>{}struct X<T> implements N where T implements M<int>{let v:T}func f<A>(a:A) where A implements N {}func main(){f(X(S()))}", "does not implement N"),
        ("interface A{}interface B{}interface C{}struct S implements A{}struct W<T> implements C where T implements A+B{let v:T}func f<X>(x:X) where X implements C {}func main(){f(W(S()))}", "W<S> does not implement C"),
        ("interface I{}struct W<T> implements I where T implements I{let item:T}type Loop=W<Loop>", "cyclic type alias"),
        ("interface I{}struct Bad<T> implements I where U implements I {}", "where must constrain a declared type parameter"),
        ("interface I{}struct Bad<T> where T implements I {}", "a struct where clause requires generic parameters and implements"),
        ("interface I{}struct Bad implements I where T implements I {}", "a struct where clause requires generic parameters and implements"),
        ("interface I{func f(self)}struct Bad<T> implements I where T implements I{let t:T;func f(self){}func other(self){self.t.f()}}", "the type parameter needs an interface constraint"),
    ] {
        let result = invoke(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(diagnostic), "{source}: {result:?}");
    }
}

#[test]
fn generic_aliases_expand_in_declaration_scope_and_preserve_constraints() {
    let root = directory();
    let main = root.join("main.nova");
    std::fs::write(
        root.join("library.nova"),
        "public type Pair<A,B>= (A,B);struct Item{};public type Bundle<T>=Pair<Item,T>;public func item(t:int)->Bundle<int>{return (Item(),t)}",
    ).unwrap();
    std::fs::write(
        &main,
        "use library::Bundle as Imported;use library::item;struct Item{};func value<T>(p:Imported<T>)->T{return p.1};func main(){let a:int=value(item(6))}",
    ).unwrap();
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&main)
            .arg("--source-root")
            .arg(&root)
            .output()
            .unwrap()
    };
    let result = check();
    assert!(result.status.success(), "{result:?}");
    for (source, diagnostic) in [
        ("type X<T>=T;func f(a:X){}", "type alias X expects 1 type arguments, got 0"),
        ("type X<T>=T;func f(a:X<int,bool>){}", "type alias X expects 1 type arguments, got 2"),
        ("type X<T,T>=T", "duplicate generic type parameter"),
        ("type X<T>=T<int>", "a type parameter cannot take type arguments"),
        ("type X<T>=Y<T>;type Y<T>=Option<X<T>>", "cyclic type alias"),
        ("type X<T>=Y;type Y=X<int>", "cyclic type alias"),
        ("type T=int;type Identity<T>=T;func f(x:Identity<bool>)->bool{return x}", ""),
        ("type Id<T>=T;func f<T>(value:Id<T>)->int{return value.read()}", "the type parameter needs an interface constraint"),
        ("type Pair<T>=(T,int);interface Read{func value(self)->int};struct S implements Read{func value(self)->int{return 7}};func f<T>(p:Pair<T>)->int where T implements Read{return p.0.value()};func main(){let n=f((S(),0))}", ""),
    ] {
        std::fs::write(&main, source).unwrap();
        let result = check();
        if diagnostic.is_empty() {
            assert!(result.status.success(), "{source}: {result:?}");
        } else {
            assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
            assert!(String::from_utf8_lossy(&result.stderr).contains(diagnostic), "{source}: {result:?}");
        }
    }
    std::fs::write(
        &main,
        "type A<T>=(T,T);type B<T>=A<A<T>>;type C<T>=B<B<T>>;type D<T>=C<C<T>>;type E<T>=D<D<T>>",
    )
    .unwrap();
    let expanded = check();
    assert_eq!(expanded.status.code(), Some(1), "{expanded:?}");
    assert!(
        String::from_utf8_lossy(&expanded.stderr)
            .contains("expanded type alias is too deeply nested or too large"),
        "{expanded:?}"
    );
}

#[test]
fn mutable_spans_exclude_owner_access_until_their_last_use() {
    let root = directory();
    let path = root.join("mutable-span.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func f(){var a=[1];let s=a.asSpan();s[0]=s[0]+1;let n=a[0]}",
        "func f(){var a=[1];let s=a.asSpan();s[0]=2;a.reserve(3);let t=a.asReadOnlySpan();let n=t[0]}",
        "func f(){var a=[1];var b=[2];let s=a.asSpan();let t=b.asSpan();s[0]=3;t[0]=4}",
        "func f(){var a=[1];let s=a.asReadOnlySpan();let n=s[0];let w=a.asSpan();w[0]=n}",
        "func f(){var a=[1,2,3];let s=a.asSpan();let t=s.slice(1,3);let u=t.slice(0,1);u[0]=5;t[1]=6;s[0]=7;a[0]=8}",
        "func f(flag:bool){var a=[1,2];let s=a.asSpan();let t=s.slice(0,1);if flag{t[0]=3}else{s[1]=4};a[0]=5}",
    ] {
        let checked = check(source);
        assert!(checked.status.success(), "{source}: {checked:?}");
    }
    for (source, code) in [
        (
            "func f(){var a=[1];let s=a.asSpan();let n=a[0];s[0]=2}",
            "N4201",
        ),
        (
            "func f(){var a=[1];let s=a.asSpan();let t=a.asSpan();s[0]=2;t[0]=3}",
            "N4201",
        ),
        (
            "func f(){var a=[1];let s=a.asReadOnlySpan();let t=a.asSpan();t[0]=2;let n=s[0]}",
            "N4201",
        ),
        (
            "func f(){var a=[1];let s=a.asSpan();let t=a.asReadOnlySpan();s[0]=2;let n=t[0]}",
            "N4201",
        ),
        (
            "func read(a:Array<int>){}func f(){var a=[1];let s=a.asSpan();read(a);s[0]=2}",
            "N4201",
        ),
        ("func f(){let a=[1];let s=a.asSpan()}", "N4202"),
        ("func f(){var a=[1,2];let s=a.asSpan();let t=s.slice(0,1);s[1]=5;t[0]=6}", "N4201"),
        ("func f(){var a=[1,2];let s=a.asSpan();let t=s.slice(0,2).slice(0,1);let n=s.length();t[0]=6}", "N4201"),
        ("func f(){var a=[1,2];let s=a.asSpan();let t=s.slice(0,1);let u=s.slice(1,2);t[0]=4;u[0]=5}", "N4201"),
        (
            "func f(){var a=[1];let s=a.asReadOnlySpan();s[0]=2}",
            "N3004",
        ),
    ] {
        let checked = check(source);
        assert_eq!(checked.status.code(), Some(1), "{source}: {checked:?}");
        let stderr = String::from_utf8(checked.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn span_split_keeps_the_parent_suspended_until_both_halves_end() {
    let root = directory();
    let path = root.join("split-span.nova");
    let check = |body| {
        std::fs::write(
            &path,
            format!("func f(){{var a=[1,2,3];let s=a.asSpan();{body}}}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for body in [
        "let (left,right)=s.splitAt(1);left[0]=4;right[0]=5;s[0]=6;a[0]=7",
        "let (left,right)=s.splitAt(2);let (first,second)=left.splitAt(1);right[0]=4;first[0]=5;second[0]=6;left[0]=7",
        "let (left,right)=s.splitAt(0);let n=left.length();right[0]=4;let total=s.length()",
    ] {
        let checked = check(body);
        assert!(checked.status.success(), "{body}: {checked:?}");
    }
    for (body, code) in [
        (
            "let (left,right)=s.splitAt(1);left[0]=4;s[0]=5;right[0]=6",
            "N4201",
        ),
        (
            "let (left,right)=s.splitAt(1);a[0]=4;left[0]=5;right[0]=6",
            "N4201",
        ),
        ("let pair=s.splitAt(1);let n=pair.0.length()", "N4202"),
        ("let (left,right)=s.splitAt(true)", "N2101"),
    ] {
        let checked = check(body);
        assert_eq!(checked.status.code(), Some(1), "{body}: {checked:?}");
        let stderr = String::from_utf8(checked.stderr).unwrap();
        assert!(stderr.contains(code), "{body}: {stderr}");
    }
}

#[test]
fn element_views_preserve_read_and_change_loan_rules() {
    let root = directory();
    let path = root.join("element-view.nova");
    let check = |body| {
        std::fs::write(&path, format!("func f(){{var a=[1,2];{body}}}")).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for body in [
        "match a.get(1){Option::Some(v)=>{let n=v[0];a[0]=n},none=>{a.push(1)}}",
        "let s=a.asSpan();match s.getChange(0){Option::Some(v)=>{v[0]=42},none=>{}}",
        "let p=a.readAt(1);let n=p[0];a[0]=n",
        "let p=a.changeAt(1);p[0]=9;let r=a.readAt(1);let n=r[0]",
        "let s=a.asSpan();let c=s.readAt(1);let n=c[0];s[0]=n",
        "let s=a.asSpan();let (left,right)=s.splitAt(1);let p=left.changeAt(0);right[0]=3;p[0]=4",
    ] {
        let checked = check(body);
        assert!(checked.status.success(), "{body}: {checked:?}");
    }
    for (body, code) in [
        ("let p=a.readAt(0);a.reserve(8);let n=p[0]", "N4201"),
        ("let p=a.changeAt(1);let n=a[0];p[0]=n", "N4201"),
        (
            "let s=a.asSpan();let p=s.readAt(0);s[1]=3;let n=p[0]",
            "N4201",
        ),
        ("let p=a.readAt(true)", "N2101"),
        ("let p=a.get(true)", "N2101"),
        ("let p=a.getChange()", "N2201"),
        ("let r=a.get(0);let pair=(r,1)", "N4202"),
        (
            "let r=a.get(0);a.push(2);match r{Option::Some(v)=>{let n=v[0]},none=>{}}",
            "N4201",
        ),
        (
            "match a.getChange(0){Option::Some(v)=>{let n=a[0];v[0]=n},none=>{}}",
            "N4201",
        ),
        (
            "match a.get(0){Option::Some(v)=>{v[0]=1},none=>{}}",
            "N3004",
        ),
        ("let s=a.asReadOnlySpan();let n=s.getChange(1)", "N2001"),
    ] {
        let checked = check(body);
        assert_eq!(checked.status.code(), Some(1), "{body}: {checked:?}");
        let stderr = String::from_utf8(checked.stderr).unwrap();
        assert!(stderr.contains(code), "{body}: {stderr}");
    }
}

#[test]
fn span_parameters_reborrow_only_for_the_call_and_reject_overlaps() {
    let root = directory();
    let path = root.join("span-call.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func update(s:Span<int>){let part=s.changeAt(0);part[0]=3}func f(){var a=[1];let s:Span<int>=a.asSpan();update(s);a[0]=4}",
        "func useTwo(a:Span<int>,b:Span<int>){a[0]=2;b[0]=3}func f(){var a=[1,2];let s=a.asSpan();let (l,r)=s.splitAt(1);useTwo(b:r,a:l);s[0]=4}",
        "func read(a:ReadOnlySpan<int>,b:ReadOnlySpan<int>)->int{return a[0]+b[0]}func f(){let a=[1];let s=a.asReadOnlySpan();let n=read(s,s)}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code) in [
        ("func useTwo(a:Span<int>,b:Span<int>){}func f(){var a=[1];let s=a.asSpan();useTwo(a:s,b:s)}", "N4201"),
        ("func useTwo(a:Span<int>,b:ReadOnlySpan<int>){}func f(){var a=[1];let s=a.asSpan();useTwo(s,s.readAt(0))}", "N4201"),
        ("func useBoth(a:Array<int>,b:Span<int>){}func f(){var a=[1];useBoth(a,a.asSpan())}", "N4201"),
        ("func useSpan(a:ReadOnlySpan<int>){}func f(){var a=[1];let s=a.asReadOnlySpan();a[0]=2;useSpan(s)}", "N4201"),
        ("func escape(a:ReadOnlySpan<int>)->ReadOnlySpan<int>{let b=[1];return b.asReadOnlySpan()}", "N4202"),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn span_returns_extend_the_source_loan_and_reject_local_escapes() {
    let root = directory();
    let path = root.join("span-return.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        "func first(s:Span<int>)->Span<int>{return s.changeAt(0)}func f(){var a=[1];let p=a.asSpan();let v=first(s:p);v[0]=2;p[0]=3;a[0]=4}",
        "func first(s:ReadOnlySpan<int>)->ReadOnlySpan<int>{return s.readAt(0)}func pass(r:ReadOnlySpan<int>)->ReadOnlySpan<int>{return first(r)}",
        "func first(s:Span<int>)->ReadOnlySpan<int>{return s.readAt(0)}func f(){var a=[1];let p=a.asSpan();let n=first(p)[0];p[0]=n}",
        "func tail(s:Span<int>,n:int)->Span<int>{return s.slice(n,s.length())}func f(){var a=[1,2];let s=a.asSpan();let y=tail(n:1,s:s);y[0]=3}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code) in [
        ("func escape()->ReadOnlySpan<int>{let a=[1];return a.asReadOnlySpan()}", "N4202"),
        ("func choose(a:ReadOnlySpan<int>,b:ReadOnlySpan<int>)->ReadOnlySpan<int>{return a}", "N4202"),
        ("func wrong(s:ReadOnlySpan<int>)->ReadOnlySpan<int>{let a=[1];return a.asReadOnlySpan()}", "N4202"),
        ("func tail(s:Span<int>)->Span<int>{return s}func f(){var a=[1];let p=a.asSpan();let v=tail(p);p[0]=2;v[0]=3}", "N4201"),
        ("func tail(s:ReadOnlySpan<int>)->ReadOnlySpan<int>{return s}func f(){var a=[1];let v=tail(a.asReadOnlySpan());a[0]=2;let n=v[0]}", "N4201"),
        ("func tail(s:Span<int>)->Span<int>{return s}func f(){var a=[1];let v=tail(a.asSpan());let moved=take a;v[0]=3}", "N4201"),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn mutex_checks_payloads_exclusive_views_and_guard_lifetimes() {
    let root = directory();
    let path = root.join("mutex.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        include_str!("../../../examples/mutex.nova"),
        "enum Mutex{new}func f()->Mutex{return Mutex::new()}",
        "struct Mutex<T>{let value:T}func f<T>(x:Mutex<T>)->T{return x.value}func g()->int{return f(Mutex(1))}",
        "type Lock<T> = Mutex<T>;func f(x:int8)->Lock<int64>{return Mutex::new(x)}",
        "func f(m:Mutex<()>)->Result<Guard<()>,MutexError>{return m.lock()}",
        "func f(change g:Guard<int>){let v=g.asSpan();v[0]=42}",
    ] {
        let output = check(source);
        assert!(output.status.success(), "{source}: {output:?}");
    }
    for (source, code) in [
        ("func f(lock:Mutex<Array<int>>){}", "N4202"),
        ("func f(h:shared int){let m=Mutex::new(h)}", "N2201"),
        ("func f(g:Guard<int>){let region=g.asSpan()}", "N3004"),
        ("func f(change g:Guard<shared int>){let region=g.asSpan()}", "N1102"),
        ("func f(take g:Guard<int>){let region=g.asReadOnlySpan();let moved=take g;print(\"{region[0]}\")}", "N4201"),
        ("func f(take g:Guard<int>){var guard=take g;let read=guard.asReadOnlySpan();let write=guard.asSpan();write[0]=42;print(\"{read[0]}\")}", "N4201"),
        ("func f(src:ReadOnlySpan<int>,g:Guard<int>)->ReadOnlySpan<int>{return g.asReadOnlySpan()}", "N4202"),
        ("func f(m:Mutex<int>)->Result<(),MutexError>{let region=(try m.lock()).asReadOnlySpan();return Result::Success(())}", "N4202"),
        ("func f(take g:Guard<int>){let job=lambda[take g]()=>{let v=g.asReadOnlySpan();print(\"{v[0]}\")};let work=Thread::spawn(take job)}", "N4202"),
        ("func f(g:Guard<int>){let alias=g.clone()}", "N2101"),
        ("func f(take g:Guard<int>){let list=[take g];let alias=list.clone()}", "N1102"),
        ("struct Box<T>{let x:T}func f<T>(x:Box<T>){}func g(m:Mutex<int>){f(m)}", "N2101"),
        ("pure func f(m:Mutex<int>){let result=m.lock()}", "N3301"),
        ("pure func f(take g:Guard<int>){}", "N3301"),
    ] {
        let output = check(source);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn thread_calls_require_sendable_captures_and_consume_both_owners() {
    let root = directory();
    let path = root.join("threads.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        include_str!("../../../examples/threads.nova"),
        "enum Thread { spawn } func f()->Thread{return Thread::spawn()}",
        "func f(flag:bool)->Result<ThreadHandle,ThreadError>{let job=lambda()=>{};if flag{return Thread::spawn(take job)}return Thread::spawn(take job)}",
        "func moveIt<T>(take v:T)->T{return take v} func wait(take h:ThreadHandle)->Result<(),ThreadError>{let moved=moveIt(take h);return Thread::join(take moved)}",
    ] {
        let output = check(source);
        assert!(output.status.success(), "{source}: {output:?}");
    }
    for (source, code) in [
        ("func f(){let job=lambda()=>{};let first=Thread::spawn(take job);let second=Thread::spawn(take job)}", "N4101"),
        ("func f(take h:ThreadHandle){let first=Thread::join(take h);let second=Thread::join(take h)}", "N4101"),
        ("func f(){let n=7;let job=lambda()=>{print(\"{n}\")};let h=Thread::spawn(take job)}", "N4202"),
        ("func f(){let a=[7];let job=lambda[take a]()=>{print(\"{a[0]}\")};let h=Thread::spawn(take job)}", "N4202"),
        ("func f(s:ReadOnlySpan<int>){let job=lambda()=>{print(\"{s.length()}\")};let h=Thread::spawn(take job)}", "N4202"),
        ("func f(){let job=lambda()=>42;let h=Thread::spawn(take job)}", "N2101"),
        ("func f(){let job=lambda()=>{};let h=Thread::spawn(job)}", "N2201"),
        ("func f(h:ThreadHandle){let result=Thread::join(h)}", "N2201"),
        ("func f(){let a=[7];let result=Thread::join(take a)}", "N2101"),
        ("pure func f(){let job=lambda()=>{};let h=Thread::spawn(take job)}", "N3301"),
        ("pure func f(take h:ThreadHandle){let result=Thread::join(take h)}", "N3301"),
        ("func f()->ThreadHandle{return ThreadHandle::Storage()}", "N2101"),
    ] {
        let output = check(source);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn iterable_bound_contextualizes_overloaded_visitors() {
    let path = directory().join("walk.nova");
    let check = |body: &str| {
        let contract = "interface Iterable<K,V>{func forEach(self,visit:func(K,V)->void)}
            func walk<C,K,V>(visit:func(K,V)->void, source:C) where C implements Iterable<K,V> {source.forEach(visit)}
            func show(k:uint64,v:int){} func show(k:string,v:bool){}";
        std::fs::write(&path, format!("{contract} {body}")).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap()
    };
    let good = check(
        "func test(a:Array<int>,m:Map<string,bool>){walk(show,a);walk(visit:(show),source:m)}",
    );
    assert!(good.status.success(), "{good:?}");
    let bad = check("func test(m:Map<string,int>){walk(show,m)}");
    assert_eq!(bad.status.code(), Some(1), "{bad:?}");
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("show"),
        "{bad:?}"
    );
}

#[test]
fn iterable_requires_the_full_read_only_contract() {
    let path = directory().join("iterable.nova");
    for (requirement, callback) in [
        (
            "func forEach(self,callback:func(K,V)->void)",
            "func(uint64,int)->void",
        ),
        (
            "func forEach(self,visit:func(K,V)->void); func extra(self)",
            "func(uint64,int)->void",
        ),
        (
            "pure func forEach(self,visit:func(K,V)->void)",
            "func(uint64,int)->void",
        ),
        (
            "func forEach(self,visit:func(V,K)->void)",
            "func(uint64,int)->void",
        ),
        (
            "func forEach(self,visit:func(K,change V)->void)",
            "func(uint64,int)->void",
        ),
        (
            "func forEach(self,visit:func(K,V)->void)",
            "func(int,int)->void",
        ),
        (
            "func forEach(self,visit:func(K,V)->void)",
            "func(uint64,bool)->void",
        ),
    ] {
        let source=format!("interface Iterable<K,V>{{{requirement}}} func require<C,K,V>(x:C,visit:func(K,V)->void) where C implements Iterable<K,V> {{}} func test(cb:{callback}){{require([1],cb)}}");
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("does not implement Iterable"),
            "{source}: {result:?}"
        );
    }
}

#[test]
fn map_keys_require_explicit_pure_read_witnesses() {
    let root = directory();
    let path = root.join("map-keys.nova");
    let source = include_str!("../../../examples/map_keys.nova");
    for (bad,code) in [
        (source.replace("implements Hash, Equality","implements Hash"),"N2101"),
        (source.replace("implements Hash, Equality","implements Equality"),"N2101"),
        (source.replace("pure func hash","func hash"),"N2101"),
        (source.replace("hash(self) -> uint64","hash(self) -> int"),"N2101"),
        (source.replace("other:","change other:"),"N2101"),
        (source.replace("return 0","print(\"effect\"); return 0"),"N3301"),
        (format!("{source}\npure func clear(take original: Map<Key,int>, key:Key) -> Map<Key,int> {{ var m=take original; let old=m.remove(key); return take m }}"),"N3301"),
    ] {
        assert_ne!(source,bad);
        std::fs::write(&path,&bad).unwrap();
        let result=Command::new(env!("CARGO_BIN_EXE_nova")).arg("check").arg(&path).output().unwrap();
        assert_eq!(result.status.code(),Some(1),"{bad}: {result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(code),"{bad}: {result:?}");
    }
}

#[test]
fn collection_new_uses_context_and_preserves_nominal_lookup() {
    let root = directory();
    let path = root.join("new-array.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for source in [
        include_str!("../../../examples/array_new.nova"),
        include_str!("../../../examples/map.nova"),
        "func show(k:int,v:int){} func show(k:uint64,v:int){} func f(m:Map<int,int>,a:Array<int>){m.forEach(visit:show);a.forEach(visit:show)}",
        "enum Map { new } func f()->Map{return Map::new()}",
        "enum Array { new } func f()->Array{return Array::new()}",
        "enum List { new } func f()->List{return List::new()}",
        "struct List<T>{let value:T} func unwrap<T>(x:List<T>)->T{return x.value} func f()->int{return unwrap(List(1))}",
        "func id<List>(x:List)->List{return x} func f()->int{return id(1)}",
    ] {
        let result = check(source);
        assert!(result.status.success(), "{source}: {result:?}");
    }
    for (source, code) in [
        ("func f(){let a=Map::new()}", "N2103"),
        ("func f(x:Map<int>){}", "N2101"),
        (
            "func visit(k:int,change v:int){} func f(m:Map<int,int>){m.forEach(visit)}",
            "N2101",
        ),
        (
            "func visit(k:int,take v:string){} func f(m:Map<int,string>){m.forEach(visit)}",
            "N2101",
        ),
        (
            "func visit(k:int,v:int)->int{return k} func f(m:Map<int,int>){m.forEach(visit)}",
            "N2101",
        ),
        ("func f(m:Map<int,int>){m.forEach()}", "N2201"),
        (
            "func show(k:int,v:int){} func f(m:Map<int,int>){m.forEach(callback:show)}",
            "N1102",
        ),
        (
            "func show(k:uint64,change v:int){} func f(a:Array<int>){a.forEach(visit:show)}",
            "N2101",
        ),
        ("func f(x:Map<float64,int>){}", "N2101"),
        (
            "func f(){let m:Map<int,int>=Map::new();let x=m.remove(1)}",
            "N3004",
        ),
        (
            "func f(){var m:Map<int,int>=Map::new();let x=m.insert(1)}",
            "N2201",
        ),
        (
            "func f(){var m:Map<int,string>=Map::new();let s=\"s\";let x=m.insert(1,s)}",
            "N2201",
        ),
        (
            "func f(){var m:Map<int,uint64>=Map::new();let x=m.insert(1,m.length())}",
            "N4201",
        ),
        ("func f(){let a=Array::new()}", "N2103"),
        ("func f(){let a:Array<int>=Array::new(1)}", "N2201"),
        ("func f()->int{return Array::new()}", "N2103"),
        ("func f(){let a=List::new()}", "N2103"),
        ("func f()->List<int>{return List::new(1)}", "N2201"),
        ("func f(x:List<int,bool>){}", "N2101"),
        ("func f<T>(x:List<T,bool>){}", "N2101"),
    ] {
        let result = check(source);
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(code),
            "{source}: {result:?}"
        );
    }
}

#[test]
fn array_clone_keeps_the_source_initialized_and_checks_arity() {
    let root = directory();
    let path = root.join("clone.nova");
    let check = |source| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let result = check("func f(){let source=[[1]];let owned=source.clone();let moved=take owned;let size=source.length()+moved.length()}");
    assert!(result.status.success(), "{result:?}");
    let result =
        check("func f(){let source=[[1]];let owned=(source[0]).clone();let value=owned[0]}");
    assert!(result.status.success(), "{result:?}");
    let result = check("func f(){let source=[[1]];let value=(source[0])[0];let size=source[0].length()+source[0].capacity()}");
    assert!(result.status.success(), "{result:?}");
    let result = check("func f(){let source=[[1]];let value=source[0]}");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8(result.stderr)
        .unwrap()
        .contains("requires a view"));
    let result = check("func f(){let row=[1];var rows=[[2]];rows.push(row)}");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8(result.stderr)
        .unwrap()
        .contains("requires explicit take"));
    let result = check("func f(){let source=[1];let value=source.clone(2)}");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8(result.stderr).unwrap().contains("N2201"));
    let result = check("func f(){let source=[1];let moved=take source;let value=source.clone()}");
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(String::from_utf8(result.stderr).unwrap().contains("N4101"));
}

#[test]
fn array_mutations_check_receiver_and_indexed_assignment_loans() {
    let root = directory();
    let path = root.join("receiver-loan.nova");
    let check = |body| {
        std::fs::write(
            &path,
            format!("func count(effect:void)->int{{return 2}} func consume(take a:Array<int>)->int{{return a[0]}} func f(){{{body}}}"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    for body in [
        "var a=[1];a.push(a[0])",
        "var a=[1];a.reserve(a.capacity())",
        "var a=[1];a.push(count(a.push(3)))",
        "var a=[1];a[count(a.push(2))]=3",
        "var a=[1];a[0]=consume(take (a))",
        "var a=[1];a[0]=count(a.reserve(1))",
    ] {
        let result = check(body);
        assert_eq!(result.status.code(), Some(1), "{body}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains(r#""code":"N4201""#) && stderr.contains(r#""secondary":[{"#),
            "{stderr}"
        );
    }
    for body in [
        "var a=[1];let n=a[0];a.push(n);let next=a[1]",
        "var a=[1];var b=[2];a.push(b[0]);a.push(count(b.push(3)))",
        "var a=[1,2];a[0]=a[1];let b=[4];a[1]=consume(take b)",
    ] {
        let result = check(body);
        assert!(result.status.success(), "{body}: {result:?}");
    }
}

#[test]
fn mir_drops_loop_arrays_in_reverse_order_on_each_scope_exit() {
    let root = directory();
    let path = root.join("drop.nova");
    std::fs::write(
        &path,
        "func f(){var i=0;while i<3{let data=[i];i=i+1;if i==1{continue};if i==2{break};let n=data[0]}}",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("mir")
        .arg(path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    let order: Vec<_> = dump
        .lines()
        .filter_map(|line| line.split_once("DropArray(Place(LocalId("))
        .map(|(_, tail)| tail.split_once(')').unwrap().0)
        .collect();
    assert_eq!(order, ["3", "2", "3", "2", "3", "2"], "{dump}");
}

#[test]
fn mir_cleans_arrays_on_try_error_and_transfers_array_returns() {
    let root = directory();
    let path = root.join("return-drop.nova");
    std::fs::write(
        &path,
        r#"func failure()->Result<int,int>{return Result::Error(8)}
func early(a:Array<int>)->Result<int,int>{let b=[3];let n=try failure();return Result::Success(a[0]+b[0]+n)}
func transfer(take a:Array<int>)->Array<int>{return a}"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("mir")
        .arg(path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    let error_block = dump
        .split("\n  bb")
        .find(|block| {
            block
                .lines()
                .any(|line| line.contains("EnumPayload") && line.contains("index: 1"))
                && block.contains("kind: Return")
        })
        .expect("try error block");
    assert_eq!(error_block.matches("DropArray(").count(), 3, "{dump}");
    let transfer = dump.rsplit_once("\nbody ").unwrap().1;
    let take = transfer.find("Take(").unwrap();
    let drop = transfer.find("DropArray(").unwrap();
    let returned = transfer.find("kind: Return").unwrap();
    assert!(take < drop && drop < returned, "{transfer}");
}

#[test]
fn array_syntax_can_be_inspected_before_the_execution_gate() {
    let root = directory();
    let source = root.join("array.nova");
    std::fs::write(&source, "func main(){let values=[1,2];let first=values[0]}").unwrap();
    let inspect = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for command in ["ast", "hir"] {
        let result = inspect(command);
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "{result:?}"
        );
        let dump = String::from_utf8(result.stdout).unwrap();
        assert!(dump.contains(" Array ") && dump.contains(" Index "));
    }
    assert!(inspect("check").status.success());
    let mir = inspect("mir");
    assert!(mir.status.success() && mir.stderr.is_empty(), "{mir:?}");
    let dump = String::from_utf8(mir.stdout).unwrap();
    assert!(dump.contains("Array(TypeId(") && dump.contains("CheckedIndex("));
    let result = inspect("emit-ir");
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("call void @nova_panic(i32 5"));
    std::fs::write(&source, "func main(){let values=[\"hello\"]}").unwrap();
    let result = inspect("emit-ir");
    assert!(result.status.success(), "{result:?}");
    let ir = String::from_utf8(result.stdout).unwrap();
    assert!(ir.contains("call ptr @nova_array_new_owned("));
    assert!(ir.contains("ptr @nova_string_element_retain, ptr @nova_string_element_release"));
    assert!(!root.join("target").exists());
}

#[test]
fn resolve_shows_scope_imports_and_references_before_type_checking() {
    let root = directory();
    let source = root.join("main.nova");
    std::fs::write(
        root.join("helper.nova"),
        "public struct Item{};public func value()->int{return 7}",
    )
    .unwrap();
    std::fs::write(
        &source,
        r#"
        use helper::value as alias
        use helper::Item as Imported
        func inspect(item:Imported)->bool{
            let n=alias()
            if true{let n=1;print("{n}")}
            return n
        }
        "#,
    )
    .unwrap();
    let inspect = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .args(["--diagnostic-format", "json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let resolved = inspect("resolve");
    assert!(
        resolved.status.success() && resolved.stderr.is_empty(),
        "{resolved:?}"
    );
    let dump = String::from_utf8(resolved.stdout).unwrap();
    assert!(dump.starts_with("nova-resolve v1\nscope 0 parent None"));
    assert!(dump.contains("parent Some(ScopeId("));
    assert!(dump.contains("import value \"alias\"") && dump.contains("import type \"Imported\""));
    let locals: Vec<_> = dump
        .lines()
        .filter(|line| line.starts_with("def ") && line.contains("\"n\" Local("))
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(locals.len(), 2);
    for id in locals {
        assert!(dump.contains(&format!("Definition(DefId({id}))")), "{dump}");
    }
    assert_eq!(inspect("resolve").stdout, dump.as_bytes());
    assert_eq!(inspect("check").status.code(), Some(1));

    std::fs::write(&source, "func f()->int{return unknown}").unwrap();
    let invalid = inspect("resolve");
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    assert!(String::from_utf8(invalid.stdout)
        .unwrap()
        .lines()
        .any(|line| line.starts_with("ref ") && line.ends_with(" Error")));
    assert!(String::from_utf8(invalid.stderr)
        .unwrap()
        .starts_with(r#"{"code":"N2001","#));
    assert!(!root.join("target").exists());
}

#[test]
fn mir_shows_checked_control_flow_without_native_tools_or_main() {
    let root = directory();
    let source = root.join("choose.nova");
    std::fs::write(
        root.join("helper.nova"),
        "public func value()->int{return 7}",
    )
    .unwrap();
    std::fs::write(
        &source,
        "use helper::value;func choose(flag:bool)->int{if flag{return value()}return 0}",
    )
    .unwrap();
    let dump_mir = || {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .arg("--source-root")
            .arg(&root)
            .args(["--diagnostic-format", "json"])
            .env("NOVA_CLANG", "missing-clang")
            .env("NOVA_RUSTC", "missing-rustc")
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let result = dump_mir();
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
    let dump = String::from_utf8(result.stdout).unwrap();
    assert!(dump.starts_with("nova-mir v1"));
    assert_eq!(
        dump.lines()
            .filter(|line| line.starts_with("body "))
            .count(),
        2
    );
    for text in [
        "\"choose\"",
        "\"value\"",
        "bb0:",
        "Branch",
        "Call",
        "Return",
    ] {
        assert!(dump.contains(text), "{text}: {dump}");
    }
    assert_eq!(dump_mir().stdout, dump.as_bytes());

    std::fs::write(&source, "func choose()->int{return false}").unwrap();
    let invalid = dump_mir();
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8(invalid.stderr)
        .unwrap()
        .starts_with(r#"{"code":"N2101","#));
    assert!(!root.join("target").exists());
}

#[test]
fn mir_function_filters_bodies_and_rejects_missing_or_ambiguous_names() {
    let root = directory();
    let source = root.join("main.nova");
    std::fs::create_dir(root.join("lib")).unwrap();
    std::fs::write(
        root.join("lib/helper.nova"),
        "public func value()->int{return 7};public func common(){}",
    )
    .unwrap();
    std::fs::write(
        &source,
        "use lib::helper::value;func 가()->int{return value()};func common(){}",
    )
    .unwrap();
    let mir = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let result = mir(&["--function", "가"]);
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
    let dump = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        dump.lines()
            .filter(|line| line.starts_with("body "))
            .count(),
        1
    );
    assert_eq!(
        dump.lines()
            .filter(|line| line.starts_with("callee "))
            .count(),
        2
    );
    assert!(dump.contains("\"가\"") && dump.contains("\"value\""));
    assert!(!dump.contains("\"common\""));

    let result = mir(&["--format", "dot", "--function", "value"]);
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
    let graph = String::from_utf8(result.stdout).unwrap();
    assert_eq!(graph.matches("subgraph cluster_").count(), 1);
    assert!(graph.contains("label = \"value\""));
    assert!(!graph.contains("label = \"가\""));

    let local = mir(&["--format", "dot", "--function", "main::common"]);
    let imported = mir(&["--format", "dot", "--function", "lib::helper::common"]);
    for result in [&local, &imported] {
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "{result:?}"
        );
        let graph = String::from_utf8_lossy(&result.stdout);
        assert_eq!(graph.matches("subgraph cluster_").count(), 1);
        assert!(graph.contains("label = \"common\""));
    }
    assert_ne!(local.stdout, imported.stdout);
    assert_eq!(mir(&["--function", "main::가"]).stdout, dump.as_bytes());

    for (function, message) in [
        ("print", "no MIR function body named print"),
        ("common", "ambiguous MIR function name: common"),
        ("main::value", "no MIR function body named main::value"),
        ("wrong::common", "no MIR module named wrong"),
    ] {
        let result = mir(&["--function", function]);
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8(result.stderr).unwrap().contains(message));
    }
}

#[test]
fn panic_gate_distinguishes_sum_recovery_from_forced_extraction() {
    let root = directory();
    let source = root.join("main.nova");
    std::fs::write(
        &source,
        r#"func fallback(x:Option<int>)->int{return x.unwrapOr(2)}
func resultValue(x:Result<int,int>)->int{return x.unwrapOr(2)}
func convert(x:Option<int>)->Result<int,int>{return x.okOr(2)}
func extract(x:Option<int>)->int{return x.unwrap()}
func outer(x:Option<int>)->int{return extract(x)}
func recovered(x:Result<int,int>)->Option<int>{return x.ok()}
func propagate(x:Result<int,int>)->Result<int,int>{let n=try x;return Result::Success(n)}
func checked(x:Result<int,int>)->int{return x.expect("failed")}
func eager(x:Option<int>,y:Option<int>)->int{return x.unwrapOr(y.unwrap())}"#,
    )
    .unwrap();
    let deny = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .args(["--deny-panic-risks", "--function", name])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for name in [
        "fallback",
        "resultValue",
        "convert",
        "recovered",
        "propagate",
    ] {
        let out = deny(name);
        assert!(out.status.success(), "{name}: {out:?}");
    }
    for (name, line) in [("extract", 4), ("outer", 5), ("checked", 8), ("eager", 9)] {
        let out = deny(name);
        assert_eq!(out.status.code(), Some(1), "{name}: {out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(
            text.contains(&format!("main.nova:{line}:"))
                && text.contains(&format!("possible panic in {name} ")),
            "{text}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn mir_panic_risks_trace_across_modules_before_filtering() {
    let root = directory();
    let source = root.join("main.nova");
    std::fs::write(
        root.join("lib.nova"),
        "public func add(x:int)->int {\n    return x+1\n}",
    )
    .unwrap();
    std::fs::write(
        &source,
        "use lib::add\nfunc 호출(값:int)->int { return add(값) }\nfunc safe()->int { return 1 }",
    )
    .unwrap();
    let report = |options: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .args(["--format", "panic-risks"])
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let all = report(&[]);
    assert_eq!(all.lines().count(), 2, "{all}");
    assert!(
        all.contains("lib.nova:2:") && all.contains("possible panic in add "),
        "{all}"
    );
    let caller = report(&["--function", "호출"]);
    assert_eq!(caller.lines().count(), 1);
    assert!(
        caller.contains("main.nova:2:30: possible panic in 호출 "),
        "{caller}"
    );
    assert!(all.contains(&caller));
    assert!(report(&["--function", "safe"]).starts_with("No panic risks identified"));
    let deny = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .arg("--deny-panic-risks")
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let rejected = deny(&[]);
    assert_eq!(rejected.status.code(), Some(1));
    assert_eq!(rejected.stdout, all.as_bytes());
    assert!(rejected.stderr.is_empty());
    let selected = deny(&["--function", "호출", "--format", "panic-risks"]);
    assert_eq!(selected.status.code(), Some(1));
    assert_eq!(selected.stdout, caller.as_bytes());
    assert!(deny(&["--function", "safe"]).status.success());
    for invalid in [
        &["--format", "dot"][..],
        &["--format", "text"],
        &["--deny-panic-risks"],
        &["--function", "missing"],
    ] {
        let output = deny(invalid);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(output.stdout.is_empty());
    }
    assert!(!root.join("target").exists());
}

#[test]
fn mir_dot_outputs_labeled_edges_and_preserves_the_default_text_dump() {
    let root = directory();
    let source = root.join("flow.nova");
    std::fs::write(
        &source,
        r#"
        enum Choice{Empty;Number(int)}
        func pick(v:Choice)->int{match v{Choice::Empty=>{return 0},Choice::Number(n)=>{return n}}}
        func relay(r:Result<int,bool>)->Result<int,bool>{let n=try r;return Result::Success(n)}
        func select(flag:bool)->int{if flag{return pick(Choice::Empty)}return 0}
        "#,
    )
    .unwrap();
    let mir = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&source)
            .args(options)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let output = mir(&["--format", "dot"]);
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let dot = String::from_utf8(output.stdout).unwrap();
    assert!(dot.starts_with("digraph nova_mir {\n") && dot.ends_with("}\n"));
    assert_eq!(dot.matches("subgraph cluster_").count(), 3);
    assert_eq!(dot.matches("shape=doubleoctagon").count(), 3);
    for label in ["true", "false", "success", "error", "continue"] {
        assert!(dot.contains(&format!("[label=\"{label}\"]")), "{dot}");
    }
    assert_eq!(dot.matches("[label=\"Variant(").count(), 2, "{dot}");
    for line in dot.lines().filter(|line| line.contains(" -> ")) {
        let mut words = line.split_whitespace();
        let from = words.next().unwrap();
        let to = words.nth(1).unwrap();
        for block in [from, to] {
            assert!(dot.contains(&format!("    {block} [label=\"bb")), "{line}");
        }
    }
    let default = mir(&[]);
    assert!(default.status.success());
    assert_eq!(default.stdout, mir(&["--format", "text"]).stdout);
    assert_eq!(mir(&["--format", "svg"]).status.code(), Some(2));
    assert!(!root.join("target").exists());
}

#[test]
fn emit_ir_writes_module_ir_without_native_tools_or_artifacts() {
    let root = directory();
    let source = root.join("entry.nova");
    std::fs::write(
        root.join("helper.nova"),
        "public func value()->int{return 2}",
    )
    .unwrap();
    std::fs::write(&source, "use helper::value;func f()->int{return value()}").unwrap();
    let emit = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("emit-ir")
            .arg(&source)
            .arg("--source-root")
            .arg(&root)
            .args(options)
            .env("NOVA_CLANG", "missing-clang")
            .env("NOVA_RUSTC", "missing-rustc")
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for (options, triple) in [
        (&[][..], "x86_64-pc-windows-msvc"),
        (
            &["--target", "x86_64-unknown-linux-gnu"][..],
            "x86_64-unknown-linux-gnu",
        ),
    ] {
        let result = emit(options);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stderr.is_empty());
        let ir = String::from_utf8(result.stdout).unwrap();
        assert!(ir.contains(&format!("target triple = \"{triple}\"")));
        assert_eq!(ir.matches("define internal fastcc i32").count(), 2);
        assert!(!ir.contains("@nova_stage_a_entry"));
    }
    let unsupported = emit(&["--target", "aarch64-unknown-linux-gnu"]);
    assert_eq!(unsupported.status.code(), Some(2));
    assert!(unsupported.stdout.is_empty());
    assert!(String::from_utf8(unsupported.stderr)
        .unwrap()
        .contains("unsupported IR target"));

    std::fs::write(&source, "func f()->int{return true}").unwrap();
    let invalid = emit(&[]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8(invalid.stderr).unwrap().contains("N2101"));
    assert!(!root.join("target").exists());
}

#[test]
fn emit_ir_executable_writes_only_to_new_files_after_entry_validation() {
    let root = directory();
    let source = root.join("main.nova");
    let output = root.join("module.ll");
    let emit = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("emit-ir")
            .arg(&source)
            .args(options)
            .current_dir(&root)
            .env("NOVA_CLANG", "missing-clang")
            .env("NOVA_RUSTC", "missing-rustc")
            .output()
            .unwrap()
    };
    std::fs::write(&source, "func main(n:int){}").unwrap();
    let result = emit(&["--executable", "-o", "module.ll"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8(result.stderr).unwrap().contains("N2201"));
    assert!(!output.exists());

    std::fs::write(&source, "func main(){print(\"hi\")}").unwrap();
    let stdout = emit(&["--executable"]);
    assert!(stdout.status.success(), "{:?}", stdout);
    let result = emit(&["--executable", "-o", "module.ll"]);
    assert!(result.status.success(), "{:?}", result);
    assert!(result.stdout.is_empty() && result.stderr.is_empty());
    assert_eq!(std::fs::read(&output).unwrap(), stdout.stdout);
    assert!(String::from_utf8(stdout.stdout)
        .unwrap()
        .contains("define void @nova_stage_a_entry()"));

    std::fs::write(&output, b"preserve existing file").unwrap();
    let duplicate = emit(&["-o", "module.ll"]);
    assert_eq!(duplicate.status.code(), Some(3));
    assert!(duplicate.stdout.is_empty());
    assert_eq!(std::fs::read(&output).unwrap(), b"preserve existing file");
    assert_eq!(
        emit(&["--executable", "--executable"]).status.code(),
        Some(2)
    );
    assert!(!root.join("target").exists());
}
#[test]
fn invalid_source_reports_stable_diagnostics_before_output_or_tools() {
    let directory = directory();
    let source = directory.join("bad.nova");
    std::fs::write(&source, "func main(){print(1)}").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("build")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8(result.stderr).unwrap().contains("N2101"));
    assert!(!directory.join("target").exists());
}
#[test]
fn invalid_entry_is_rejected_before_tool_invocation_or_output() {
    let directory = directory();
    let source = directory.join("entry.nova");
    std::fs::write(&source, "func main(x:int){}").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("run")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8(result.stderr)
        .unwrap()
        .contains("main must"));
    assert!(!directory.join("target").exists());
}

#[test]
fn mutable_control_diagnostics_precede_tool_invocation_and_outputs() {
    for (program, code) in [
        ("func main(){let x=1;x=2}", "N3004"),
        ("func main(){break}", "N3002"),
        ("func main(){while 1 {continue}}", "N3001"),
        ("func main(){var x=1;x=true}", "N2101"),
    ] {
        for command in ["check", "build", "run"] {
            let directory = directory();
            let source = directory.join("bad-control.nova");
            std::fs::write(&source, program).unwrap();
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{command}: {program}");
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(result.stdout.is_empty());
            assert!(!directory.join("target").exists());
        }
    }
}

#[test]
fn loop_check_needs_no_native_tools_or_outputs() {
    let directory = directory();
    let source = directory.join("loops.nova");
    std::fs::write(&source, include_str!("../../../examples/loops.nova")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
    assert!(result.stdout.is_empty() && result.stderr.is_empty());
    assert!(!directory.join("target").exists());
}

#[test]
fn const_failures_precede_tools_and_artifacts_in_all_commands() {
    let chain = std::iter::repeat("1")
        .take(5001)
        .collect::<Vec<_>>()
        .join("+");
    for (source_text, code) in [
        ("func main(){const x=1/0}".to_owned(), "N3201"),
        (format!("func main(){{const x={chain}}}"), "N3202"),
        ("func main(){const x=1;x=2}".to_owned(), "N3004"),
        ("var x=1\nfunc main(){}".to_owned(), "N1102"),
    ] {
        for command in ["check", "build", "run"] {
            let directory = directory();
            let source = directory.join("bad-const.nova");
            std::fs::write(&source, &source_text).unwrap();
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{command}: {:?}", result);
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(result.stdout.is_empty());
            assert!(!directory.join("target").exists());
        }
    }
}

#[test]
fn const_check_uses_no_llvm_or_runtime_execution() {
    let directory = directory();
    let source = directory.join("constants.nova");
    std::fs::write(&source, include_str!("../../../examples/constants.nova")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(&source)
        .env("NOVA_CLANG", "missing-clang")
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
    assert!(result.stdout.is_empty() && result.stderr.is_empty());
    assert!(!directory.join("target").exists());
}

#[test]
fn global_const_failures_precede_llvm_and_leave_no_artifacts() {
    let chain = std::iter::repeat("1")
        .take(5001)
        .collect::<Vec<_>>()
        .join("+");
    for (source_text, code) in [
        ("const A=B;const B=A;func main(){}".to_owned(), "N3202"),
        (format!("const A={chain};func main(){{}}"), "N3202"),
        ("const UNUSED=1/0;func main(){}".to_owned(), "N3201"),
        ("const A=1;func main(){A=2}".to_owned(), "N3004"),
    ] {
        for command in ["check", "build", "run"] {
            let directory = directory();
            let source = directory.join("globals.nova");
            std::fs::write(&source, &source_text).unwrap();
            let result = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(String::from_utf8(result.stderr).unwrap().contains(code));
            assert!(result.stdout.is_empty());
            assert!(!directory.join("target").exists());
        }
    }
}

#[test]
fn global_const_check_fragments_need_no_tools_but_native_entry_still_requires_main() {
    for source_text in [
        "const A=B+1;const B=2",
        include_str!("../../../examples/global_constants.nova"),
    ] {
        let directory = directory();
        let source = directory.join("globals.nova");
        std::fs::write(&source, source_text).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result);
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
        assert!(!directory.join("target").exists());
    }
    for command in ["build", "run"] {
        let directory = directory();
        let source = directory.join("globals.nova");
        std::fs::write(&source, "const A=1").unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&source)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&directory)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8(result.stderr).unwrap().contains("main"));
        assert!(!directory.join("target").exists());
    }
}

#[test]
fn p10_cast_source_failures_precede_tools_but_runtime_failures_pass_check() {
    for (program, code) in [
        ("func main(){let x=true as int}", "N2101"),
        ("func main(){let x=1 as Missing}", "N2001"),
        ("func main(){let x=2147483648 as int64}", "N2102"),
        ("const X=128 as int8;func main(){}", "N3201"),
    ] {
        let directory = directory();
        let source = directory.join("bad.nova");
        let output = directory.join("keep.exe");
        std::fs::write(&source, program).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut process = Command::new(env!("CARGO_BIN_EXE_nova"));
            process
                .arg(command)
                .arg(&source)
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&directory);
            if command == "build" {
                process.arg("-o").arg(&output);
            }
            let result = process.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&result.stderr).contains(code));
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
            assert!(!directory.join("target").exists());
        }
    }
    for program in [
        include_str!("../../../examples/casts.nova"),
        "func main(){let x=128 as int8;let y=(-1) as uint8}",
    ] {
        let directory = directory();
        let source = directory.join("cast.nova");
        std::fs::write(&source, program).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(!directory.join("target").exists());
    }
}

#[test]
fn p12_struct_failures_preserve_outputs_and_gate_native_tools() {
    for (source, code) in [
        ("struct P{let view:Span<int>} func main(){}", "N1102"),
        ("struct P{let p:P} func main(){}", "N2101"),
        ("struct P{var x:int} func main(){let p=P(1);p.x=2}", "N3004"),
        ("struct P{let x:int} const P0=P(1/0);func main(){}", "N3201"),
        ("struct P{let x:int} func main(){let p=P()}", "N2201"),
    ] {
        let root = directory();
        let path = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&path, source).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(&path)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let result = cmd.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&result.stderr).contains(code),
                "{:?}",
                result
            );
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p13_tuple_failures_preserve_outputs_and_gate_native_tools() {
    for (source, code) in [
        ("func main(){let t=(1,);let x=t.9}", "N2001"),
        ("func main(){let t=(1,);t.0=2}", "N3004"),
        ("const C=(1/0,);func main(){}", "N3201"),
        ("func main(){let t=(1,);let x=t.0.1e2}", "N1102"),
        ("func main(){let t:(int,bool)=(1,2)}", "N2101"),
    ] {
        let root = directory();
        let path = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&path, source).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(&path)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let result = cmd.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&result.stderr).contains(code),
                "{:?}",
                result
            );
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p14_enum_failures_preserve_outputs_and_gate_native_tools() {
    for (source, code) in [
        ("enum E{A;B;}func main(){match E::A{E::A=>{}}}", "N3101"),
        ("enum E{A;}func main(){match E::A{_=>{},E::A=>{}}}", "N3102"),
        (
            "enum E{A(int);}func main(){match E::A(1){E::A(x)=>{x=2}}}",
            "N3004",
        ),
        ("enum E{A(int);}const C=E::A(1/0);func main(){}", "N3201"),
        ("enum E{A(Span<int>);}func main(){}", "N1102"),
    ] {
        let root = directory();
        let path = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&path, source).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(&path)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let result = cmd.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&result.stderr).contains(code),
                "{:?}",
                result
            );
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p15_sum_failures_preserve_outputs_and_gate_native_tools() {
    for (source, code) in [
        ("func main(){let x=none}", "N2103"),
        ("func main(){let x=Result::Success(1)}", "N2103"),
        ("func main(){let x:int?=1}", "N2101"),
        ("func main(x:int?){match x{none=>{}}}", "N3101"),
        ("const C:int8?=Option::Some(127+1);func main(){}", "N3201"),
    ] {
        let root = directory();
        let path = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&path, source).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(&path)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let r = cmd.output().unwrap();
            assert_eq!(r.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&r.stderr).contains(code), "{r:?}");
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p16_try_errors_gate_native_tools_and_preserve_existing_outputs() {
    for (source, code) in [
        ("func main(){let x=try 1}", "N2101"),
        ("func f(r:Result<int,bool>){let x=try r}", "N3002"),
        (
            "const R:Result<int,bool>=Result::Success(1);const X=try R;func main(){}",
            "N3201",
        ),
        (
            "func f(r:Result<int,int8>)->Result<int,int16>{let x=try r;return Result::Success(x)}",
            "N2101",
        ),
    ] {
        let root = directory();
        let path = root.join("main.nova");
        let output = root.join("keep.exe");
        std::fs::write(&path, source).unwrap();
        std::fs::write(&output, b"keep").unwrap();
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(&path)
                .env("NOVA_CLANG", "missing-clang")
                .env("NOVA_RUSTC", "missing-rustc")
                .current_dir(&root);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let r = cmd.output().unwrap();
            assert_eq!(r.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&r.stderr).contains(code), "{r:?}");
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
}

#[test]
fn p17_fixture_checks_and_invalid_labels_gate_all_build_commands() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/named-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "function_print_shadow.nova",
        "forward_recursive_grouped.nova",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
    }
    let result = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(fixtures.join("private_import.nova"))
        .arg("--source-root")
        .arg(&fixtures)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let error = String::from_utf8(result.stderr).unwrap();
    assert!(
        error.contains("N2004") && error.contains("bytes 0..20"),
        "{error}"
    );
    assert!(!error.contains("N2201"));
    let bad = dir.join("bad.nova");
    std::fs::write(&bad, "func f(a:int8){}func main(){f(other:1)}").unwrap();
    for command in ["check", "build", "run"] {
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&bad)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        let error = String::from_utf8(result.stderr).unwrap();
        assert!(error.contains("N2201"), "{error}");
        assert!(!error.contains("N8201"));
    }
    assert!(!dir.join("target").exists());
}

#[test]
fn p18_fixture_checks_private_span_and_invalid_defaults_gate_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/default-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "unicode_print_shadow.nova",
        "forward_recursive_grouped.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    let r = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("check")
        .arg(fixtures.join("private_import.nova"))
        .arg("--source-root")
        .arg(&fixtures)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(1));
    let e = String::from_utf8(r.stderr).unwrap();
    assert!(e.contains("N2004") && e.contains("bytes 0..20"), "{e}");
    assert!(!e.contains("N2201"));
    let output = dir.join("keep.exe");
    std::fs::write(&output, b"keep").unwrap();
    for name in [
        "unused_overflow.nova",
        "missing_required.nova",
        "default_try.nova",
    ] {
        for command in ["check", "build", "run"] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.arg(command)
                .arg(fixtures.join(name))
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&dir);
            if command == "build" {
                cmd.arg("-o").arg(&output);
            }
            let r = cmd.output().unwrap();
            assert_eq!(r.status.code(), Some(1));
            assert!(!String::from_utf8_lossy(&r.stderr).contains("N8201"));
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
    assert!(!dir.join("target").exists());
}

#[test]
fn p19_fixture_check_and_invalid_range_gate_preserve_outputs() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/range-loop-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let dir = directory();
    for name in [
        "main.nova",
        "unicode_scope_and_snapshots.nova",
        "integer_edges_and_mixed_jumps.nova",
        "bound_overflow.nova",
        "body_overflow.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .current_dir(&dir)
            .env("NOVA_CLANG", "missing-clang")
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    let output = dir.join("keep.exe");
    std::fs::write(&output, b"keep").unwrap();
    for name in [
        "float_bound.nova",
        "immutable_binder.nova",
        "chained_range.nova",
    ] {
        for command in ["check", "build", "run"] {
            let mut c = Command::new(env!("CARGO_BIN_EXE_nova"));
            c.arg(command)
                .arg(fixtures.join(name))
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&dir);
            if command == "build" {
                c.arg("-o").arg(&output);
            }
            let result = c.output().unwrap();
            assert_eq!(result.status.code(), Some(1));
            assert!(!String::from_utf8_lossy(&result.stderr).contains("N8201"));
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
    assert!(!dir.join("target").exists());
}

#[test]
fn p20_fixture_check_and_invalid_exists_gate_preserve_outputs() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/exists-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let dir = directory();
    for name in [
        "main.nova",
        "newline_and_shadow.nova",
        "skipped_abort.nova",
        "operand_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    let output = dir.join("keep.exe");
    std::fs::write(&output, b"keep").unwrap();
    for name in [
        "shadowed_option.nova",
        "none_without_context.nova",
        "undefined_operand.nova",
    ] {
        for command in ["check", "build", "run"] {
            let mut c = Command::new(env!("CARGO_BIN_EXE_nova"));
            c.arg(command)
                .arg(fixtures.join(name))
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&dir);
            if command == "build" {
                c.arg("-o").arg(&output);
            }
            let r = c.output().unwrap();
            assert_eq!(r.status.code(), Some(1));
            assert!(!String::from_utf8_lossy(&r.stderr).contains("N8201"));
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
    assert!(!dir.join("target").exists());
}

#[test]
fn p21_alias_fixture_check_and_invalid_gate_preserve_outputs() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/alias-proposal-fixtures")
        .canonicalize()
        .unwrap();
    let dir = directory();
    for name in ["main.nova", "multiline.nova", "generic_alias.nova"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .current_dir(&dir)
            .env("NOVA_CLANG", "missing-clang")
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    let output = dir.join("keep.exe");
    std::fs::write(&output, b"keep").unwrap();
    for name in [
        "unknown_target",
        "self_cycle",
        "nested_cycle",
        "duplicate_alias",
        "duplicate_struct",
        "primitive_name",
        "local_alias",
        "generic_application",
        "bare_family",
        "constructor_head",
        "variant_head",
        "alias_value",
        "layout_cycle",
        "const_type_mismatch",
    ] {
        for command in ["check", "build", "run"] {
            let mut c = Command::new(env!("CARGO_BIN_EXE_nova"));
            c.arg(command)
                .arg(fixtures.join(format!("{name}.nova")))
                .env("NOVA_CLANG", "missing-clang")
                .current_dir(&dir);
            if command == "build" {
                c.arg("-o").arg(&output);
            }
            let r = c.output().unwrap();
            assert_eq!(
                r.status.code(),
                Some(1),
                "{name}: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert!(!String::from_utf8_lossy(&r.stderr).contains("N8201"));
            assert_eq!(std::fs::read(&output).unwrap(), b"keep");
        }
    }
    assert!(!dir.join("target").exists());
}

#[test]
fn p22_method_failures_gate_tools_and_member_main_is_not_executable_entry() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/method-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for (name, code) in [
        ("mutate_self.nova", "N3004"),
        ("private_method.nova", "N2004"),
        ("bound_method.nova", "N1102"),
        ("const_method_call.nova", "N3201"),
    ] {
        for command in ["check", "build", "run"] {
            let root = directory();
            let out = root.join("keep.exe");
            std::fs::write(&out, b"keep").unwrap();
            let mut c = Command::new(env!("CARGO_BIN_EXE_nova"));
            c.arg(command)
                .arg(fixtures.join(name))
                .arg("--source-root")
                .arg(&fixtures)
                .env("NOVA_CLANG", root.join("no-clang.exe"));
            if command == "build" {
                c.arg("-o").arg(&out);
            }
            let r = c.output().unwrap();
            assert!(!r.status.success());
            assert!(String::from_utf8_lossy(&r.stderr).contains(code));
            assert_eq!(std::fs::read(out).unwrap(), b"keep");
        }
    }
    let root = directory();
    let source = root.join("main.nova");
    std::fs::write(&source, "struct P{func main(self){}}").unwrap();
    let r = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["build"])
        .arg(source)
        .env("NOVA_CLANG", root.join("no-clang.exe"))
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("N2001"));
}

#[test]
fn method_receiver_modes_validate_borrows_and_consumption() {
    let root = directory();
    let path = root.join("method-receiver-modes.nova");
    let invoke = |source: &str, command| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(&path)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap()
    };
    let prefix = r#"
struct Item {
    var values:Array<int>
    var n:int
    func add(change self,by:int=1){self.n=self.n+by}
    func pair(change self,change n:int){self.add();n=n+2}
    func read(self)->int{return self.n}
    func consume(take self)->int{return self.n+self.values[0]}
    func same(take self)->Item{return self}
}
struct Bundle{var item:Item;var n:int}
"#;
    let source = format!("{prefix} func main(){{var bundle=Bundle(Item([3],4),5);bundle.item.pair(n:change bundle.n);var items=[Item([1],2)];items[0].add(by:3);let n=items[0].read();var value=Item([9],10);let moved=value.same();value=Item([0],0);let other=Item([1],2).consume()}}");
    let result = invoke(&source, "mir");
    assert!(result.status.success(), "{result:?}");
    let dump = String::from_utf8(result.stdout).unwrap();
    assert!(dump.contains("BorrowChange(") && dump.contains("Take("));

    for (body, code) in [
        ("func f(){let value=Item([1],2);value.add()}", "N3004"),
        ("func f(){Item([1],2).add()}", "N3004"),
        ("struct Fixed{let item:Item}func f(){var value=Fixed(Item([1],2));value.item.add()}", "N3004"),
        ("func f(){var value=Item([1],2);value.pair(n:change value.n)}", "N4201"),
        ("func f(){var value=Item([1],2);value.add(by:value.read())}", "N4201"),
        ("func read(a:Item,n:int){}func f(){var value=Item([1],2);read(value,value.consume())}", "N4201"),
        ("func f(){let value=Item([1],2);let n=value.consume();let again=value.read()}", "N4101"),
        ("func f(){let value=Item([1],2);let n=value.consume();let x=value.n}", "N4101"),
        ("func f(){let value=[Item([1],2)];let n=value[0].consume()}", "N4103"),
        ("func f(){let value=Bundle(Item([1],2),3);let n=value.item.consume()}", "N4103"),
        ("func f(value:Item){let n=value.consume()}", "N4201"),
        ("struct Owned{let a:Array<int>;func invalid(self)->Owned{return self}}", "N4202"),
        ("struct Owned{let a:Array<int>;func invalid(change self)->Owned{return self}}", "N4202"),
        ("struct Owned{var n:int;func add(change self){self.n=1}}func f(){var a=[Owned(0)];let span=a.asReadOnlySpan();a[0].add();let n=span[0].n}", "N4201"),
    ] {
        let source = format!("{prefix} {body}");
        let result = invoke(&source, "check");
        assert_eq!(result.status.code(), Some(1), "{source}: {result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(code), "{source}: {stderr}");
    }
}

#[test]
fn p23_constructor_checks_gate_invalid_fields_without_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/struct-named-arguments-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "multiline.nova",
        "value_namespace.nova",
        "constructor_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("unknown_label.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N2201") && !error.contains("missing-clang"));
    }
}

#[test]
fn p24_nested_checks_and_invalid_patterns_gate_before_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/nested-pattern-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "partial_overlap.nova",
        "union_coverage.nova",
        "bare_binder.nova",
        "nested_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("union_unreachable.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N3102") && !error.contains("missing-clang"));
    }
}

#[test]
fn p25_guard_checks_and_invalid_guards_gate_before_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/guard-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "literal_guards.nova",
        "multiline.nova",
        "binder_scope.nova",
        "guard_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("union_covered_guard.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N3102") && !error.contains("missing-clang"));
    }
}

#[test]
fn p26_destructuring_checks_and_invalid_guards_gate_before_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "discard_effect.nova",
        "opaque_copy.nova",
        "annotation_context.nova",
        "initializer_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("refutable_bool.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N3103") && !error.contains("missing-clang"));
    }
}

#[test]
fn p27_var_destructuring_checks_and_invalid_guards_gate_before_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/var-destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "scalars.nova",
        "mixed_paths.nova",
        "binder_abort.nova",
        "initializer_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("refutable_bool.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N3103") && !error.contains("missing-clang"));
    }
}

#[test]
fn p28_const_destructuring_checks_and_invalid_guards_gate_before_native_tools() {
    let dir = directory();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/development-v0.1/const-destructuring-proposal-fixtures")
        .canonicalize()
        .unwrap();
    for name in [
        "main.nova",
        "short_circuit.nova",
        "opaque_const.nova",
        "runtime_abort.nova",
    ] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(fixtures.join(name))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert!(r.stdout.is_empty() && r.stderr.is_empty());
    }
    for command in ["check", "build", "run"] {
        let r = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg(command)
            .arg(fixtures.join("refutable_bool.nova"))
            .arg("--source-root")
            .arg(&fixtures)
            .env("NOVA_CLANG", "missing-clang")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(1));
        let error = String::from_utf8(r.stderr).unwrap();
        assert!(error.contains("N3103") && !error.contains("missing-clang"));
    }
}
#[test]
fn integer_masks_are_checked_in_constants_and_runtime_expressions() {
    let path = directory().join("masks.nova");
    for (expr, valid) in [
        ("~a & 15 ^ 1 | 32", true),
        ("a &\n 1 + 2", true),
        ("true | false", false),
        ("1.5 ^ 2.0", false),
        ("~false", false),
        ("a << 1 >> 2", true),
        ("false >> 1", false),
        ("1 < < 2", false),
    ] {
        std::fs::write(
            &path,
            format!("const bits = ~1 & 7; func main(){{let a = bits; let result = {expr}}}"),
        )
        .unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(
            run.status.success(),
            valid,
            "{expr}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        if !valid {
            assert!(
                String::from_utf8_lossy(&run.stderr).contains(if expr == "1 < < 2" {
                    "N11"
                } else {
                    "N21"
                })
            );
        }
    }
}

#[test]
fn compound_assignments_enforce_type_and_exclusive_access() {
    let path = directory().join("compound.nova");
    for (body, code) in [
        ("let a=1; a+=1", "N3004"),
        ("var a=true; a|=false", "N2101"),
        ("var a=1; a+=true", "N2101"),
        ("var a=1; a + = 1", "N1102"),
        ("var a=1; a+=mutate(change a)", "N4201"),
        ("var a=[1,2]; a[0]+=mutate(change a[0])", "N4201"),
    ] {
        std::fs::write(
            &path,
            format!("func mutate(change a:int)->int{{a=3;return a}};func main(){{{body}}}"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && error.contains(code),
            "{body}: {error}"
        );
    }
}

#[test]
fn const_exponents_and_shift_bounds_are_checked() {
    let path = directory().join("limits.nova");
    for (expr, ok) in [
        ("2 ** -1", false),
        ("2 ** 31", false),
        ("2.0 ** 0.5", false),
        ("(-2) ** 31", true),
        ("1 ** 2147483647", true),
        ("1 << -1", false),
        ("1 >> 32", false),
        ("1 << 31", true),
    ] {
        std::fs::write(&path, format!("const p={expr};func main(){{let x=p}}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), ok, "{expr}: {error}");
        if !ok {
            assert!(error.contains("N3201"), "{expr}: {error}");
        }
    }
}

#[test]
fn update_edition_preserves_legacy_unary_and_rejects_invalid_places() {
    let path = directory().join("step.nova");
    for (edition, statement, ok) in [
        (false, "let a=1;let b=++a", true),
        (true, "let a=1;let b=++a", false),
        (true, "var a=true;a++", false),
        (true, "var a=1; a+=a++", false),
        (true, "1++", false),
        (true, "var a=[1,2];a[0]++;--a[1]", true),
        (true, "var a=1;let b=a++ + ++a", true),
    ] {
        let header = if edition { "// nova: 0.2\n" } else { "" };
        std::fs::write(&path, format!("{header}func main(){{{statement}}}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(if ok { 0 } else { 1 }),
            "{statement}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn conditional_values_check_both_arms_and_track_possible_moves() {
    let path = directory().join("conditional.nova");
    for (body, code) in [
        ("let a=1 ? 2 : 3", "N3001"),
        ("let a=true ? 2 : false", "N2101"),
        ("let a=true ? 2 :", "N1101"),
        (
            "let a=[1];let b=[2];let c=true ? a : b;print(\"{a[0]}\")",
            "N4101",
        ),
        (
            "let a=[1];let b=[2];let c=false ? a : b;print(\"{c[0]}\")",
            "",
        ),
    ] {
        std::fs::write(&path, format!("func main(){{{body}}}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), code.is_empty(), "{body}: {error}");
        assert!(error.contains(code), "{body}: {error}");
    }
}

#[test]
fn option_defaulting_protects_owned_payloads_and_checks_mutability() {
    let path = directory().join("option.nova");
    for (body, code) in [
        ("let a=1 ?? 2", "N2101"),
        ("let a:Option<int>=none;let b=a ?? false", "N2101"),
        ("let a:Option<int>=none;a ??= 2", "N3004"),
        (
            "var a:Option<Array<int>>=none;a ??= [1];let b=a ?? [2];let c=a ?? [3]",
            "N4101",
        ),
        (
            "var a:Array<Option<int>>=[none];a[0] ??= 2;let x=a[0] ?? 0",
            "",
        ),
    ] {
        std::fs::write(&path, format!("func main(){{{body}}}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), code.is_empty(), "{body}: {error}");
        assert!(error.contains(code), "{body}: {error}");
    }
}

#[test]
fn safe_field_requires_visible_copy_payload_and_option() {
    let path = directory().join("safe.nova");
    for (body, code) in [
        ("let s=S(1);let x=s?.n", "N2101"),
        ("let s:Option<S>=none;let x=s?.missing", "N2001"),
        ("let s:Option<S>=none;let x=s?.n ?? 8", ""),
        ("let s:Option<S>=Option::Some(S(9));let x=s?.n ?? 8", ""),
    ] {
        std::fs::write(
            &path,
            format!("struct S{{let n:int}};func main(){{{body}}}"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), code.is_empty(), "{body}: {error}");
        assert!(error.contains(code), "{body}: {error}");
    }
}

#[test]
fn scaffold_templates_check_offline_and_never_overwrite_sources() {
    let root = directory();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap()
    };
    for template in ["console", "library", "c-abi", "test", "package"] {
        let result = run(&["new", template, "--template", template]);
        assert!(result.status.success(), "{result:?}");
        let path = format!("{template}/nova.toml");
        let verify = if template == "test" || template == "package" {
            run(&["test", "--manifest-path", &path, "--offline", "--check"])
        } else {
            run(&["check", "--manifest-path", &path, "--offline"])
        };
        assert!(verify.status.success(), "{template}: {verify:?}");
        assert!(!run(&["new", template]).status.success());
    }
    let src = root.join("console/src/main.nova");
    std::fs::write(&src, "func main(){var n=0;n++;println(n)}").unwrap();
    assert!(
        run(&["check", "--manifest-path", "console/nova.toml", "--offline"])
            .status
            .success()
    );
    assert!(run(&["init", "--name", "sample"]).status.success());
    let main = root.join("src/main.nova");
    std::fs::write(&main, "my content").unwrap();
    assert!(!run(&["init", "--name", "sample"]).status.success());
    assert_eq!(std::fs::read_to_string(main).unwrap(), "my content");
    assert!(!run(&["new", "invalid", "--name", "bad\"name"])
        .status
        .success());
    assert!(!root.join("invalid").exists());
}

#[test]
fn fix_previews_and_migrates_only_resolved_print_calls() {
    let root = directory();
    let main = root.join("main.nova");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(["fix", "main.nova"])
            .args(args)
            .output()
            .unwrap()
    };
    std::fs::write(
        root.join("math.nova"),
        "public func answer()->int{return 42}",
    )
    .unwrap();
    let source = "use math::answer\nfunc main(){var unused=2;let a=1;print(\"print {++a}\")}\n";
    std::fs::write(&main, source).unwrap();
    let dry = run(&["--dry-run"]);
    assert!(dry.status.success(), "{dry:?}");
    assert_eq!(
        dry.stdout,
        b"func main(){let _unused=2;let a=1;print(\"print {++a}\")}\n"
    );
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    let preview = run(&["--migrate", "--dry-run"]);
    assert!(preview.status.success(), "{preview:?}");
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    assert!(run(&["--migrate"]).status.success());
    assert_eq!(std::fs::read(&main).unwrap(), preview.stdout);
    assert_eq!(std::fs::read_to_string(&main).unwrap(),"// nova: 0.2\nuse math::answer\nfunc main(){var unused=2;let a=1;println(\"print {+ +a}\")}\n");
    assert!(run(&["--migrate"]).status.success());
    assert_eq!(std::fs::read(&main).unwrap(), preview.stdout);
    // An unrelated binding does not intercept the migrated call.
    std::fs::write(&main,"func other(){let println=1;printLocal(println)};func printLocal(n:int){};func main(){print(\"한글\");print(\"next\")}").unwrap();
    let unrelated = run(&["--migrate"]);
    assert!(unrelated.status.success(), "{unrelated:?}");
    assert!(std::fs::read_to_string(&main)
        .unwrap()
        .contains("println(\"한글\");println(\"next\")"));
    let collision = "func println(x:string){};func main(){print(\"x\")}";
    std::fs::write(&main, collision).unwrap();
    assert!(!run(&["--migrate"]).status.success());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), collision);
}

#[test]
fn dependency_cli_validates_before_writing_and_keeps_pins_and_comments() {
    let root = directory();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap()
    };
    for name in ["app", "math"] {
        assert!(run(&["new", name, "--template", "library"])
            .status
            .success());
    }
    let path = root.join("app/nova.toml");
    let mut original = std::fs::read_to_string(&path).unwrap();
    original.push_str("\n[dependencies] # keep\n# notes\n");
    std::fs::write(&path, &original).unwrap();
    let invoke = |command: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(root.join("app"))
            .arg(command)
            .args(args)
            .arg("--offline")
            .output()
            .unwrap()
    };
    for args in [
        vec!["a", "--path", "../missing"],
        vec!["a", "--path", "../app"],
        vec!["a", "--git", "https://example.org/test", "--rev", "main"],
        vec!["a", "--path", "../math\"\n#"],
    ] {
        assert!(!invoke("add", &args).status.success());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }
    let add = invoke("add", &["m", "--path", "../math"]);
    assert!(add.status.success(), "{add:?}");
    let added = std::fs::read_to_string(&path).unwrap();
    assert!(added.contains("m = { path = \"../math\" }"));
    assert!(!invoke("add", &["m", "--path", "../math"]).status.success());
    assert!(!invoke("remove", &["missing"]).status.success());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), added);
    let tree = invoke("tree", &[]);
    assert!(tree.status.success(), "{tree:?}");
    assert_eq!(tree.stdout, b"app 0.1.0\n  m -> math 0.1.0\n");
    assert!(invoke("update", &[]).status.success());
    assert!(run(&[
        "lock",
        "--manifest-path",
        "app/nova.toml",
        "--offline",
        "--locked"
    ])
    .status
    .success());
    assert!(invoke("remove", &["m"]).status.success());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    assert!(!run(&[
        "lock",
        "--manifest-path",
        "app/nova.toml",
        "--offline",
        "--locked"
    ])
    .status
    .success());
}

#[test]
fn watch_recovers_after_a_source_edit_and_ignores_build_outputs() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let root = directory();
    let program = root.join("main.nova");
    std::fs::write(&program, "func main(){let x=unknown}").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["watch", "--runs", "2", "check", "main.nova"])
        .current_dir(&root)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pipe = child.stderr.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut runs = 0;
        for line in BufReader::new(pipe).lines() {
            let line = line.unwrap();
            if line.starts_with("watch: check") {
                runs += 1;
            }
            if line.contains("unknown") {
                let _ = tx.send(());
            }
        }
        runs
    });
    if rx.recv_timeout(Duration::from_secs(15)).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("initial diagnostic missing");
    }
    std::fs::create_dir(root.join("target")).unwrap();
    std::fs::write(root.join("target/generated.nova"), "ignored").unwrap();
    std::thread::sleep(Duration::from_millis(750));
    assert!(child.try_wait().unwrap().is_none());
    std::fs::write(program, "func main(){}").unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("watch did not rerun");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(child.wait().unwrap().success());
    assert_eq!(reader.join().unwrap(), 2);
}

#[test]
fn explain_covers_diagnostic_registry_and_all_examples_compile() {
    let root = directory();
    let source = root.join("example.nova");
    let registry = include_str!("../../../docs/development-v0.1/DIAGNOSTICS.csv");
    for line in registry.lines().skip(1).filter(|s| !s.is_empty()) {
        let code = line.split(',').next().unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .args(["explain", code])
            .output()
            .unwrap();
        assert!(output.status.success(), "{code}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(code));
        if let Some((_, example)) = text.split_once("\nExample\n") {
            std::fs::write(&source, example).unwrap();
            let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                .arg("check")
                .arg(&source)
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{code}: {example}: {}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
    }
    assert_eq!(
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .args(["explain", "N0000"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn typo_suggestions_are_scoped_unambiguous_and_not_machine_applicable() {
    let source = directory().join("names.nova");
    for (body, expected) in [
        ("let total=42;let n=toatl", Some("total")),
        ("let 점수합=42;let n=점수함", Some("점수합")),
        ("let total=42;let n=totl", Some("total")),
        ("let total=42;let n=totaal", Some("total")),
        ("let cat=1;let cut=2;let n=cot", None),
        ("let n=totl;let total=42", None),
        ("if true{let total=42};let n=totl", None),
    ] {
        std::fs::write(&source, format!("func main(){{{body}}}")).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(1), "{run:?}");
        let data: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
        assert_eq!(data["code"], "N2001");
        if let Some(word) = expected {
            assert_eq!(data["suggestions"][0]["replacement"], word, "{data}");
            assert_eq!(data["suggestions"][0]["applicability"], "MaybeIncorrect");
            assert_eq!(data["secondary"].as_array().unwrap().len(), 1);
        } else {
            assert_eq!(data["suggestions"].as_array().unwrap().len(), 0, "{data}");
        }
    }
}

#[test]
fn padded_interpolation_checks_edition_type_and_width() {
    let root = directory();
    let path = root.join("width.nova");
    for (header, expr, expected) in [
        ("", r#"$"{1:04}""#, "N2101"),
        ("// nova: 0.2\n", r#""{1:04}""#, "N1101"),
        ("// nova: 0.2\n", r#"$"{true:04}""#, "N2101"),
        (
            "// nova: 0.2\n",
            r#"$"{Duration::fromSeconds(1):04}""#,
            "N2101",
        ),
        ("// nova: 0.2\n", r#"$"{Instant::now()}""#, "N2101"),
        ("// nova: 0.2\n", r#"$"{1.5:04}""#, "N2101"),
        ("// nova: 0.2\n", r#"$"{1:065}""#, "N1101"),
        ("// nova: 0.2\n", r#"$"{1:01}""#, ""),
        ("// nova: 0.2\n", r#"r"{1:04}""#, ""),
    ] {
        std::fs::write(&path, format!("{header}func main(){{let s={expr}}}")).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(i32::from(!expected.is_empty())),
            "{expr}: {err}"
        );
        assert!(err.contains(expected), "{expr}: {err}");
    }
}

#[test]
fn only_line_output_accepts_no_argument_in_edition_02() {
    let source = directory().join("blank.nova");
    for (call, pass) in [
        ("print()", false),
        ("eprint()", false),
        ("println()", true),
        ("eprintln()", true),
    ] {
        std::fs::write(&source, format!("// nova: 0.2\nfunc main(){{{call}}}")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), pass, "{call}: {out:?}");
        if !pass {
            assert!(String::from_utf8_lossy(&out.stderr).contains("N2201"));
        }
    }
}

#[test]
fn integer_interpolation_reuses_only_non_overlapping_digit_slots() {
    let source = directory().join("digits.nova");
    for modern in [false, true] {
        let header = if modern { "// nova: 0.2\n" } else { "" };
        let body = r#"func main(){let a=123;let b=456;print("{a}-{b}");print("{b}");print("{a} {true} {b}")}"#;
        std::fs::write(&source, format!("{header}{body}")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("emit-ir")
            .arg(&source)
            .arg("--executable")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let ir = String::from_utf8(out.stdout).unwrap();
        let count = ir
            .lines()
            .filter(|l| l.contains("%digits.") && l.contains(" = alloca "))
            .count();
        assert_eq!(count, if modern { 2 } else { 0 });
        assert_eq!(
            ir.matches("call void @nova_format_padded(").count(),
            if modern { 5 } else { 0 }
        );
        assert_eq!(
            ir.matches("call void @nova_format_int(").count(),
            if modern { 0 } else { 5 }
        );
    }
}

#[test]
fn module_migration_preflights_all_calls_and_leaves_dependencies_untouched() {
    use std::fs;
    let root = directory();
    fs::create_dir_all(root.join("app/src")).unwrap();
    fs::create_dir_all(root.join("arithmetic/src")).unwrap();
    let manifest = include_str!("../../../examples/packages/app/nova.toml");
    fs::write(root.join("app/nova.toml"), manifest).unwrap();
    fs::write(
        root.join("arithmetic/nova.toml"),
        include_str!("../../../examples/packages/arithmetic/nova.toml")
            .split("[dependencies]")
            .next()
            .unwrap(),
    )
    .unwrap();
    let dep = root.join("arithmetic/src/lib.nova");
    let external = r#"public func answer(){print("dep")}"#;
    fs::write(&dep, external).unwrap();
    let main = root.join("app/src/main.nova");
    let helper = root.join("app/src/helper.nova");
    let spare = root.join("app/src/spare.nova");
    let original =
        "use math::answer\nuse helper::show\nfunc main(){answer();show();let x=1;print(\"{++x}\")}";
    fs::write(&main, original).unwrap();
    fs::write(&spare, "func spare(){}").unwrap();
    let conflict = "func println(x:string){};public func show(){print(\"risk\")}";
    fs::write(&helper, conflict).unwrap();
    let run = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([
                "fix",
                "--manifest-path",
                "app/nova.toml",
                "--offline",
                "--include-modules",
            ])
            .args(flags)
            .output()
            .unwrap()
    };
    assert_eq!(run(&[]).status.code(), Some(2));
    let failed = run(&["--migrate"]);
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("println is already bound"),
        "{failed:?}"
    );
    assert_eq!(fs::read_to_string(&main).unwrap(), original);
    assert_eq!(fs::read_to_string(&helper).unwrap(), conflict);
    let ok = "\u{feff}public func show(){print(\"한글\")}\r\n";
    fs::write(&helper, ok).unwrap();
    let preview = run(&["--migrate", "--dry-run"]);
    assert!(preview.status.success(), "{preview:?}");
    let text = String::from_utf8(preview.stdout).unwrap();
    assert!(
        text.contains("helper.nova") && text.contains("main.nova") && !text.contains("lib.nova"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(&main).unwrap(), original);
    assert_eq!(fs::read_to_string(&helper).unwrap(), ok);
    let applied = run(&["--migrate"]);
    assert!(applied.status.success(), "{applied:?}");
    assert_eq!(
        fs::read_to_string(&helper).unwrap(),
        "\u{feff}// nova: 0.2\r\npublic func show(){println(\"한글\")}\r\n"
    );
    assert!(fs::read_to_string(&main)
        .unwrap()
        .contains("println(\"{+ +x}\")"));
    let second = run(&["--migrate", "--dry-run"]);
    assert!(
        second.status.success() && second.stdout.is_empty(),
        "{second:?}"
    );
    assert_eq!(fs::read_to_string(&dep).unwrap(), external);
    assert_eq!(fs::read_to_string(&spare).unwrap(), "func spare(){}");
    assert_eq!(
        fs::read_to_string(root.join("app/nova.toml")).unwrap(),
        manifest
    );
}

#[test]
fn mutual_visitors_require_a_real_use_and_preserve_capture_loans() {
    let path = directory().join("mutual.nova");
    let sample = include_str!("../../../examples/v02/mutual_visits.nova");
    let compile = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&path)
            .output()
            .unwrap()
    };
    let valid = compile(sample);
    assert!(valid.status.success(), "{valid:?}");
    for (source, expected) in [
        ("func a(cb:func()->int){b(cb)} func b(cb:func()->int){a(cb)} func f(x:int){a(lambda()=>x)}".to_owned(), "N1102"),
        (sample.replace("second(6, values, add)", "println(total);second(6, values, add)"), "N4201"),
        (sample.replace("let values:", "var values:").replace("change total, factor", "change values").replace("total = total + v * factor", "values.push(v)"), "N4201"),
        (sample.replace("i: uint64", "i: int"), "N2101"),
    ] {
        let result = compile(&source);
        assert!(!result.status.success() && String::from_utf8_lossy(&result.stderr).contains(expected), "{source}: {result:?}");
    }
}

#[test]
fn recursive_visitors_reuse_the_lifted_callback_and_preserve_loans() {
    let path = directory().join("rounds.nova");
    let sample = include_str!("../../../examples/v02/recursive_visits.nova");
    let compile = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("mir")
            .arg(&path)
            .output()
            .unwrap()
    };
    for source in [
        sample.to_owned(),
        sample.replace(
            "count: count - 1, visit: visit, input: input",
            "input, visit, count - 1",
        ),
    ] {
        let result = compile(&source);
        assert!(result.status.success(), "{result:?}");
    }
    for (source, expected) in [
        (
            sample.replace("rounds(visit: add", "println(total);rounds(visit: add"),
            "N4201",
        ),
        (
            sample
                .replace("let values:", "var values:")
                .replace("change total, factor", "change values")
                .replace("total = total + v * factor", "values.push(v)"),
            "N4201",
        ),
        (sample.replace("i: uint64", "i: int"), "N2101"),
        (sample.replace("count - 1", "true"), "N2101"),
    ] {
        let result = compile(&source);
        assert!(
            !result.status.success() && String::from_utf8_lossy(&result.stderr).contains(expected),
            "{result:?}"
        );
    }
}

#[test]
fn captured_generic_visitors_recheck_signatures_and_borrows() {
    let path = directory().join("walk.nova");
    let sample = include_str!("../../../examples/v02/generic_visits.nova");
    for (source, expected) in [
        (sample.to_owned(), None),
        (
            sample.replace("i: uint64, v: int", "i: int, v: int"),
            Some("N2101"),
        ),
        (
            sample.replace("total = total + v", "return total + v"),
            Some("N2101"),
        ),
        (
            sample.replace("relay(values, add)", "println(total);relay(values, add)"),
            Some("N4201"),
        ),
        (
            sample
                .replace("change total", "change values")
                .replace("total = total + v", "values.push(v)"),
            Some("N4201"),
        ),
    ] {
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.success(),
            expected.is_none(),
            "{source}: {errors}"
        );
        if let Some(code) = expected {
            assert!(errors.contains(code), "{source}: {errors}");
        }
    }
}

#[test]
fn captured_map_visitors_check_types_and_loans() {
    let path = directory().join("map.nova");
    let sample = include_str!("../../../examples/v02/map_visits.nova");
    for (source,expected) in [
        (sample.to_owned(),None),
        (sample.replace("key: int, value: int", "key: bool, value: int")
            .replace("total + key + value", "total + value"),Some("N2101")),
        (sample.replace("items.forEach(add)", "println(total);items.forEach(add)"),Some("N4201")),
        ("// nova: 0.2\nfunc main(){var data:Map<int,int>=Map::new();data.forEach(lambda[change data](k:int,v:int)=>{data.insert(k,v)})}".to_owned(),Some("N4201")),
    ] {
        std::fs::write(&path,&source).unwrap();
        let result=Command::new(env!("CARGO_BIN_EXE_nova")).arg("check").arg(&path).output().unwrap();
        let errors=String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(),expected.is_none(),"{source}: {errors}");
        if let Some(code)=expected {assert!(errors.contains(code),"{source}: {errors}");}
    }
}

#[test]
fn captured_span_visitors_keep_owner_and_named_capture_loans_live() {
    let root = directory();
    let path = root.join("span_visits.nova");
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap()
    };
    let sample = include_str!("../../../examples/v02/span_visits.nova");
    for source in [
        sample.to_owned(),
        sample.replace("forEach(add)", "forEach(visit: add)"),
        sample.replace("visit: add", "add"),
    ] {
        let valid = check(&source);
        assert!(valid.status.success(), "{valid:?}");
        for (before, access, conflict) in [
            ("window.forEach", "values.push(8)", "live span"),
            ("span.forEach", "values[0] = 1", "live span"),
            ("span.forEach", "println(total)", "live lambda capture"),
        ] {
            let bad = source.replace(before, &format!("{access};{before}"));
            let result = check(&bad);
            let errors = String::from_utf8_lossy(&result.stderr);
            assert!(
                !result.status.success() && errors.contains("N4201") && errors.contains(conflict),
                "{bad}: {errors}"
            );
        }
    }
    let array = include_str!("../../../examples/v02/captured_visits.nova");
    let result = check(&array.replace(
        "values.forEach(visit:",
        "println(total);values.forEach(visit:",
    ));
    assert!(
        !result.status.success() && String::from_utf8_lossy(&result.stderr).contains("N4201"),
        "{result:?}"
    );
}

#[test]
fn captured_array_visitors_check_callback_types_and_reject_receiver_changes() {
    let root = directory();
    let path = root.join("captures.nova");
    let sample = include_str!("../../../examples/v02/captured_visits.nova");
    for (source, expected) in [
        (sample.to_owned(), None),
        (sample.replace("i: uint64", "i: int"), Some("N2101")),
        (sample.replace("total = total + value * factor", "return total + value * factor"), Some("N2101")),
        (sample.replace("visit: accumulate", "bad: accumulate"), Some("N1102")),
        ("// nova: 0.2\nfunc main(){var data:List<int>=[1];var x=0;let cb=lambda[change data,change x](i:uint64,n:int)=>{data.push(n);x=x+n};data.forEach(cb)}".to_owned(), Some("N4201")),
    ] {
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check").arg(&path).output().unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(), expected.is_none(), "{source}: {errors}");
        if let Some(code) = expected {
            assert!(errors.contains(code), "{source}: {errors}");
        }
    }
}

#[test]
fn iterable_list_closures_enforce_ownership_and_callback_boundaries() {
    let root = directory();
    let path = root.join("visits.nova");
    let example = include_str!("../../../examples/v02/list_visits.nova");
    let contract = example.split_once("struct Entry").unwrap().0;
    let check = |source: &str| {
        std::fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap()
    };
    let moved = example.replace("println(\"done\")", "println(values.length())");
    assert_ne!(moved, example);
    let failure = check(&moved);
    assert!(
        !failure.status.success() && String::from_utf8_lossy(&failure.stderr).contains("N4101"),
        "{failure:?}"
    );
    let ok=check(&format!("{contract}func main(){{var data:List<int>=[1,2];let cb=lambda(i:uint64,n:int)=>{{println(n)}};walk(data,cb);data.push(3);walk(data,cb)}}"));
    assert!(ok.status.success(), "{ok:?}");
    for (call, code) in [
        ("data.forEach(cb)", "N4201"),
        ("data.forEach(visit: (cb))", "N4201"),
        ("let alias=cb;data.forEach(alias)", "N4201"),
        ("var other:List<int>=[3];other.forEach(cb)", "N1102"),
        ("walk(data,cb)", "N4201"),
        ("let alias=cb;walk(visit:alias,source:data)", "N4201"),
        ("var other:List<int>=[3];walk(other,cb)", "N1102"),
    ] {
        let result=check(&format!("{contract}func main(){{var data:List<int>=[1,2];let cb=lambda[change data](i:uint64,n:int)=>{{data.push(n)}};{call}}}"));
        assert!(
            !result.status.success() && String::from_utf8_lossy(&result.stderr).contains(code),
            "{call}: {result:?}"
        );
        let errors = String::from_utf8_lossy(&result.stderr);
        if code == "N4201" {
            assert!(errors.contains("borrow starts here"), "{errors}");
            assert_eq!(errors.matches("error[").count(), 1, "{errors}");
        } else {
            assert!(!errors.contains("N4201"), "{errors}");
        }
    }
}

#[test]
fn forwarded_visitor_requires_a_real_traversal_and_indexed_contract() {
    let root = directory();
    let path = root.join("forward.nova");
    let contract = include_str!("../../../examples/v02/list_visits.nova")
        .split_once("struct Entry")
        .unwrap()
        .0;
    for (wrapper, expected) in [
        (
            contract
                .replace("walk", "scan")
                .replace("visit: visit", "visit"),
            "N4201",
        ),
        (
            contract
                .replace("walk", "scan")
                .replace("source.forEach(visit: visit)", ""),
            "N1102",
        ),
        (
            contract
                .replace("walk", "scan")
                .replace("Iterable", "Custom"),
            "N1102",
        ),
    ] {
        let source = format!(
            "{wrapper}
            func main() {{
                var items:List<int>=[1,2]
                scan(items,lambda[change items](i:uint64,n:int)=>{{items.push(n)}})
            }}"
        );
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && errors.contains(expected),
            "{source}: {errors}"
        );
        assert_eq!(errors.matches("error[").count(), 1, "{source}: {errors}");
    }
}

#[test]
fn forwarded_visitor_tracks_pairs_across_generic_calls_and_cycles() {
    let root = directory();
    let path = root.join("chain.nova");
    let contract = include_str!("../../../examples/v02/list_visits.nova")
        .split_once("struct Entry")
        .unwrap()
        .0;
    for (body, expected) in [
        ("relay(cb, left)", "N4201"),
        ("relay(input:left, action:cb)", "N4201"),
        ("chain(left,right,cb,other);relay(cb,left)", "N4201"),
        ("chain(left,right,cb,other)", "N1102"),
        ("relay(cb,right);relay(other,left)", "N1102"),
        ("relay(input:left,input:cb)", "N1102"),
    ] {
        let source = format!(
            r#"{contract}
func relay<C,K,V>(action:func(K,V)->void,input:C) where C implements Iterable<K,V> {{
    walk(visit:action, source:input)
}}
func chain<C,K,V>(left:C,right:C,cb:func(K,V)->void,other:func(K,V)->void) where C implements Iterable<K,V> {{
    {body}
}}
func main() {{
    var values:List<int>=[1,2]
    var spare:List<int>=[3]
    let changeValues=lambda[change values](i:uint64,n:int)=>{{values.push(n)}}
    let show=lambda(i:uint64,n:int)=>{{println(n)}}
    chain(values,spare,changeValues,show)
}}"#
        );
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && errors.contains(expected),
            "{body}: {errors}"
        );
        assert_eq!(errors.matches("error[").count(), 1, "{body}: {errors}");
    }
}

#[test]
fn forwarded_visitor_follows_immutable_aliases_and_optional_arguments() {
    let root = directory();
    let path = root.join("aliases.nova");
    let contract = include_str!("../../../examples/v02/list_visits.nova")
        .split_once("struct Entry")
        .unwrap()
        .0
        .replace(
            "source.forEach(visit: visit)",
            "let finalVisit=(visit);source.forEach(visit: finalVisit)",
        )
        .replace("-> void) where", "-> void, step:int=1) where");
    for (body, expected) in [
        ("let a=cb;let b=(a);walk(input,b)", "N4201"),
        ("let a=cb;let b=(a);walk(input,b)", "ok"),
        ("let a=cb;walk(visit:a,source:input)", "N4201"),
        ("let a=cb;walk(input,a,2)", "N4201"),
        ("let a=other;walk(input,a)", "N1102"),
        ("var a=cb;a=other;walk(input,a)", "N1102"),
        ("let a=cb;walk(visit:a)", "N1102"),
    ] {
        let source = format!(
            r#"{contract}
func relay<C,K,V>(input:C,cb:func(K,V)->void,other:func(K,V)->void) where C implements Iterable<K,V> {{
    {body}
}}
func main() {{
    var data:List<int>=[1,2]
    let changeData=lambda[change data](i:uint64,n:int)=>{{data.push(n)}}
    let show=lambda(i:uint64,n:int)=>{{println(n)}}
    relay(data,changeData,show)
}}"#
        );
        let source = if expected == "ok" {
            source
                .replace("lambda[change data]", "lambda")
                .replace("data.push(n)", "println(n)")
        } else {
            source
        };
        std::fs::write(&path, &source).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        if expected == "ok" {
            assert!(result.status.success(), "{body}: {errors}");
            continue;
        }
        assert!(
            !result.status.success() && errors.contains(expected),
            "{body}: {errors}"
        );
        assert_eq!(errors.matches("error[").count(), 1, "{body}: {errors}");
    }
}

#[test]
fn edition_output_fallback_respects_package_aliases_and_failed_imports() {
    let root = directory();
    let app = root.join("app");
    let dependency = root.join("arithmetic");
    for dir in [&app, &dependency] {
        std::fs::create_dir_all(dir.join("src")).unwrap();
    }
    let manifest = include_str!("../../../examples/packages/app/nova.toml")
        .replace("edition = \"0.1\"", "edition = \"0.2\"")
        .replace("math =", "println =");
    std::fs::write(app.join("nova.toml"), manifest).unwrap();
    std::fs::write(
        dependency.join("nova.toml"),
        include_str!("../../../examples/packages/arithmetic/nova.toml")
            .split("[dependencies]")
            .next()
            .unwrap(),
    )
    .unwrap();
    std::fs::write(
        dependency.join("src/lib.nova"),
        "public func println(n:int)->int{return n+1}",
    )
    .unwrap();
    for (imports, body, code) in [
        ("use println::println", "let n:int=println(4);print(n)", ""),
        ("use println::println as next", "println(next(4))", ""),
        ("use println::println", "let println=1;println(4)", "N2101"),
        ("use println::missing as println", "println(4)", "N2001"),
        ("use println::missing as print", "print(4)", "N2001"),
    ] {
        std::fs::write(
            app.join("src/main.nova"),
            format!("{imports}\nfunc main(){{{body}}}"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&app)
            .args(["check", "--manifest-path", "nova.toml", "--offline"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(i32::from(!code.is_empty())),
            "{imports}: {output:?}"
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{imports}: {output:?}"
        );
    }
}

#[test]
fn lexical_cleanup_preserves_identifiers_and_rejects_invalid_captures() {
    let root = directory();
    let source = root.join("main.nova");
    let check = |program: &str| {
        std::fs::write(&source, program).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for edition in ["", "// nova: 0.2\n"] {
        for program in [
            "func defer(){};func main(){defer()}",
            "func main(){let defer=1;let n=defer}",
        ] {
            let result = check(&format!("{edition}{program}"));
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
    let example = include_str!("../../../examples/v03/11_defer_cleanup.nova");
    let prefix = example
        .split_once("    if true {")
        .unwrap()
        .0
        .replace("let id:", "var id:")
        .replace("let sharedTicket", "var sharedTicket");
    for (body, expected) in [
        ("defer inspect(take sharedTicket)", Some("N2101")),
        ("let other = Ticket(31)\ndefer settle(sharedTicket, take other)", None),
        ("defer settle(sharedTicket, take sharedTicket)", Some("N4201")),
        ("defer reverseSettle(take sharedTicket, sharedTicket)", Some("N4101")),
        ("let other = Ticket(31)\ndefer settle(sharedTicket, take other)\nfinish(take sharedTicket)", Some("N4201")),
        ("let other = Ticket(31)\ndefer settle(sharedTicket, take other)\ninspect(other)", Some("N4101")),
        ("let other = Ticket(31)\ndefer reverseSettle(take other, sharedTicket)\nsharedTicket.id = 4", Some("N4201")),
        ("defer inspectPair(sharedTicket, sharedTicket)", None),
        ("var other = Ticket(31)\ndefer inspectPair(sharedTicket, other)\nother.id = 7", Some("N4201")),
        ("var other = Ticket(31)\ndefer inspectPair(sharedTicket, other)\nfinish(take sharedTicket)", Some("N4201")),
        ("var other = Ticket(31)\nif true { defer inspectPair(sharedTicket, other) }\nfinish(take other)\nfinish(take sharedTicket)", None),
        ("defer inspect(sharedTicket)\nif true { defer inspect(sharedTicket) }", None),
        ("defer inspect(sharedTicket)\nif true { defer inspect(sharedTicket) }\nfinish(take sharedTicket)", Some("N4201")),
        ("defer inspect(sharedTicket)\nsharedTicket.id = 4", Some("N4201")),
        ("finish(take sharedTicket)\ndefer inspect(sharedTicket)", Some("N4101")),
    ] {
        let result = check(&format!("{prefix}{body}\n}}\n"));
        let message=String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(), expected.is_none(), "{body} {message}");
        if let Some(code)=expected {assert!(message.contains(code),"{body} {message}");}
    }
    for misuse in [
        "finish(take owner)",
        "let other = owner",
        "owner = Ticket(42)",
        "edit(change owner)",
        "defer finish(take owner)",
        "if true { finish(take owner) }",
    ] {
        let source=example.replace("func main()", "func edit(change t: Ticket) { t = Ticket(99) }\nfunc main()").replace("let sharedTicket = Ticket(30)",&format!("var owner = Ticket(40)\ndefer inspect(owner)\n{misuse}\nlet sharedTicket = Ticket(30)"));
        let result = check(&source);
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success()
                && message.contains("cannot move or modify a resource borrowed by defer"),
            "{misuse} {message}"
        );
    }
    for (statement, code) in [
        ("using n = 1 { println(n) }", "N2101"),
        ("defer fail()", "N2101"),
        ("defer println(1)", "N2101"),
        ("defer run(false)", "N2101"),
        ("println(tail.id)", "N4101"),
        ("defer finish(take tail)", "N4101"),
    ] {
        let result = check(&example.replace("println(\"registered\")", statement));
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && message.contains(code),
            "{statement} {message}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sum_defaults_require_typed_fallbacks_and_explicit_owner_transfers() {
    let root = directory();
    let path = root.join("main.nova");
    let example = include_str!("../../../examples/v03/09_option_result.nova");
    for (from, to, error) in [
        ("good.unwrap()", "good.unwrap(1)", Some("N2201")),
        ("good.unwrap()", "present.unwrapErr()", Some("N2101")),
        ("good.unwrap()", "good.expect(false)", Some("N2101")),
        ("good.unwrap()", "good.expect()", Some("N2201")),
        (
            "(take item).unwrap()",
            "item.unwrap()",
            Some("extracting a non-Copy payload"),
        ),
        (
            "println(ticket.id)",
            "println(item.isSome())",
            Some("N4101"),
        ),
        (
            "println(error.id)",
            "println(failed.isErr())",
            Some("N4101"),
        ),
        (
            "present.unwrapOr(fallback())",
            "present.unwrapOr(missing.unwrapOr(1))",
            None,
        ),
        (
            "present.unwrapOr(fallback())",
            "present.unwrapOr(false)",
            Some("N2101"),
        ),
        ("missing.unwrapOr(8)", "missing.unwrapOr()", Some("N2201")),
        ("bad.unwrapOr(10)", "bad.unwrapOr(10, 11)", Some("N2201")),
        (
            "bad.unwrapOrElse(fallback)",
            "bad.unwrapOrElse(accepted)",
            Some("N2101"),
        ),
        (
            "missing.unwrapOrElse(fallback)",
            "missing.unwrapOrElse(fallback())",
            Some("N2101"),
        ),
        (
            "(take a).unwrapOr",
            "a.unwrapOr",
            Some("non-Copy defaults require"),
        ),
        (
            "unwrapOr(take b)",
            "unwrapOr(b)",
            Some("non-Copy defaults require"),
        ),
        ("println(c.id)", "println(b.id)", Some("N4101")),
        (
            "println(selected.id)",
            "println(failed.isErr())",
            Some("N4101"),
        ),
    ] {
        let source = example.replace(from, to);
        assert_ne!(source, example);
        std::fs::write(&path, source).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .current_dir(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), error.is_none(), "{to}: {stderr}");
        if let Some(message) = error {
            assert!(stderr.contains(message), "{to}: {stderr}");
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sum_map_checks_payload_modes_result_context_and_moves() {
    let root = directory();
    let path = root.join("main.nova");
    let example = include_str!("../../../examples/v03/09_option_result.nova");
    let source = example.replace("func main()", "func select(n:int) -> int { return n }\nfunc select(n:bool) -> int { return 0 }\nfunc consume(take t:Ticket) -> int { return t.id }\nfunc main()");
    for (from, to, error) in [
        (
            "empty.orElse(recoverMissing)",
            "empty.orElse(checkNumber)",
            Some("zero-argument callback"),
        ),
        (
            "empty.orElse(recoverMissing)",
            "empty.orElse(recoverTicket)",
            Some("preserve the unselected"),
        ),
        (
            "empty.andThen(checkNumber)",
            "empty.andThen(positive)",
            Some("same sum family"),
        ),
        (
            "bad.andThen(validateNumber)",
            "bad.andThen(checkNumber)",
            Some("same sum family"),
        ),
        (
            "bad.andThen(validateNumber)",
            "bad.andThen(retryCode)",
            Some("preserve the unselected"),
        ),
        (
            "good.orElse(retryCode)",
            "good.orElse(validateNumber)",
            Some("preserve the unselected"),
        ),
        (
            "println(previous.id)",
            "println(failed.isErr())",
            Some("N4101"),
        ),
        (
            "present.andThen(checkNumber)",
            "present.andThen(lambda(n: int) => Option::Some(n > 0))",
            None,
        ),
        ("lambda(n: int) => n + 1", "select", None),
        ("a.map(positive)", "a.map()", Some("N2201")),
        ("a.map(positive)", "a.map(1)", Some("N2101")),
        (
            "a.map(positive)",
            "a.map(fallback)",
            Some("map callback must read"),
        ),
        ("a.map(positive)", "a.mapErr(positive)", Some("N2101")),
        (
            "err.mapErr(positive)",
            "err.mapErr(inspectMap)",
            Some("map callback must read"),
        ),
        (
            "(take a).map(inspectMap)",
            "a.map(inspectMap)",
            Some("mapping an owned sum"),
        ),
        (
            "(take a).map(inspectMap)",
            "(take a).map(consume)",
            Some("map callback must read"),
        ),
        (
            "let kept = (take c).unwrapErr()",
            "println(b.isErr())\n    let kept = (take c).unwrapErr()",
            Some("N4101"),
        ),
        ("println(left.id)", "println(d.isOk())", Some("N4101")),
        (
            "let output: Option<int>",
            "let output: Option<bool>",
            Some("N2101"),
        ),
    ] {
        let program = source.replace(from, to);
        assert_ne!(source, program);
        std::fs::write(&path, program).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .current_dir(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), error.is_none(), "{to}: {stderr}");
        if let Some(message) = error {
            assert!(stderr.contains(message), "{to}: {stderr}");
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sum_conversions_check_predicates_arity_and_ownership() {
    let root = directory();
    let path = root.join("main.nova");
    let example = include_str!("../../../examples/v03/09_option_result.nova");
    for (from, to, error) in [
        (
            "present.filter(keepPositive)",
            "present.filter(lambda(n: int) => n > 0)",
            None,
        ),
        (
            "present.filter(keepPositive)",
            "present.filter(errorCode)",
            Some("N2101"),
        ),
        (
            "present.filter(keepPositive)",
            "present.filter(checkNumber)",
            Some("N2101"),
        ),
        (
            "present.filter(keepPositive)",
            "present.filter()",
            Some("N2201"),
        ),
        ("good.err().isNone()", "good.err(1).isNone()", Some("N2201")),
        ("bad.ok().isNone()", "bad.ok(false).isNone()", Some("N2201")),
        ("absent.okOr(errorCode())", "absent.okOr()", Some("N2201")),
        ("absent.filter(keepPositive)", "absent.ok()", Some("N2101")),
        ("good.err().isNone()", "good.okOr(1).isErr()", Some("N2101")),
        (
            "(take b).filter(keepTicketById)",
            "b.filter(keepTicketById)",
            Some("converting an owned sum"),
        ),
        ("(take c).ok()", "c.ok()", Some("converting an owned sum")),
        ("(take d).err()", "d.err()", Some("converting an owned sum")),
        (
            "present.okOr(take unused)",
            "present.okOr(unused)",
            Some("explicit take"),
        ),
        (
            "println(success.isOk())",
            "println(unused.id)",
            Some("N4101"),
        ),
        (
            "println(recovered.id)",
            "println(error.isErr())",
            Some("N4101"),
        ),
    ] {
        let program = example.replace(from, to);
        assert_ne!(program, example);
        std::fs::write(&path, program).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&path)
            .current_dir(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), error.is_none(), "{to}: {stderr}");
        if let Some(message) = error {
            assert!(stderr.contains(message), "{to}: {stderr}");
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fixed_array_annotations_check_length_identity_and_mutability() {
    let root = directory();
    let file = root.join("fixed.nova");
    std::fs::write(&file,"// nova: 0.2\nfunc escape()->ReadOnlySpan<int>{let a:FixedArray<int,1>=[1];return a.iter()}").unwrap();
    let out = run(&["check", file.to_str().unwrap()]);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("N4202"),
        "{out:?}"
    );
    for (body, reason) in [
        (
            "let a:FixedArray<int,3>=[1,2]",
            "requires 3 elements, found 2",
        ),
        ("let a:FixedArray<int,1025>=[]", "N8901"),
        ("let a:FixedArray<int,1_0>=[]", "N1102"),
        ("let a:FixedArray<int,1>=[true]", "N2101"),
        ("let a:FixedArray<uint8,1>=[256]", "N2102"),
        ("let a:FixedArray<int,2>=[1,2];a[0]=3", "N3004"),
        (
            "let a:FixedArray<bool,1>=[true];println(a.contains(1))",
            "N2101",
        ),
        ("let a:FixedArray<int,2>=[1,2];a.sort()", "N3004"),
        ("let a:FixedArray<int,2>=[1,2];a.set(0,3)", "N3004"),
        ("var a:FixedArray<int,2>=[1,2];a.fill(false)", "N2101"),
        ("var a:FixedArray<int,2>=[1,2];a.swap(0,true)", "N2101"),
        (
            "let a:FixedArray<int,1>=[1];var b:FixedArray<bool,1>=[false];a.copyTo(change b)",
            "N2101",
        ),
        (
            "let a:FixedArray<int,1>=[1];let b:FixedArray<int,1>=[2];a.copyTo(change b)",
            "N3004",
        ),
        ("let a:FixedArray<int,1>=[1];var b=[1];a.copyTo(b)", "N2101"),
        (
            "var a:FixedArray<int,2>=[1,2];let s=a.slice(0,1);a[0]=3;println(s[0])",
            "N4201",
        ),
        (
            "var a:FixedArray<int,2>=[1,2];let s=a.iter();a.fill(9);println(s[0])",
            "N4201",
        ),
        (
            "let a:FixedArray<int,2>=[1,2];let s=a.asSpan()",
            "N4202",
        ),
        (
            "var a:FixedArray<int,2>=[1,2];let s=a.asSpan();println(a[1]);println(s[0])",
            "N4201",
        ),
        (
            "var a:FixedArray<int,2>=[1,2];match a.first(){Option::Some(s)=>{a.reverse();println(s[0])},none=>{}}",
            "N4201",
        ),
        ("var a:FixedArray<int,2>=[1,2];a.push(3)", "length is fixed"),
        (
            "let a:FixedArray<int,2>=[1,2];let b:FixedArray<int,1>=a",
            "expected FixedArray<int32, 1>, found FixedArray<int32, 2>",
        ),
        ("let a:FixedArray<int,2>=(1,2)", "N2101"),
        ("let a:FixedArray<int,2>=[1,2];let n=a.0", "use brackets"),
        (
            "let a:FixedArray<int,0>=[];let b:FixedArray<bool,0>=a",
            "N2101",
        ),
        ("let a:FixedArray<int,2>=[1,2];let b:Array<int>=a", "N2101"),
    ] {
        std::fs::write(&file, format!("// nova: 0.2\nfunc main(){{{body}}}")).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{body}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(reason),
            "{body}: {out:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn core_prelude_import_priority_and_errors() {
    let root = directory();
    let source = root.join("main.nova");
    std::fs::write(
        root.join("math.nova"),
        "public func sqrt(x:int)->int{return x}\nprivate func hidden(){}",
    )
    .unwrap();
    for (program, expected) in [
        ("func main(){assert(true);panic(\"stop\")}", None),
        ("func main(){assert(1)}", Some("N2101")),
        ("func main(){panic(false)}", Some("N2101")),
        ("func main(){assert()}", Some("N2201")),
        ("func main(){panic(\"a\",\"b\")}", Some("N2201")),
        ("noPanic func test(x:bool){assert(x)}", Some("N3302")),
        ("noPanic func test(){panic(\"stop\")}", Some("N3302")),
        (
            "func assert(x:int)->int{return x}func main(){let n:int=assert(3)}",
            None,
        ),
        (
            "use math::sqrt as panic\nfunc main(){let n:int=panic(4)}",
            None,
        ),
        (
            "use math::missing as assert\nfunc main(){assert(true)}",
            Some("N2001"),
        ),
        (
            "use math::hidden as panic\nfunc main(){panic(\"x\")}",
            Some("N2004"),
        ),
        (
            "use math::sqrt\nfunc main(){let n:int=sqrt(4);println(n)}",
            None,
        ),
        (
            "use math::sqrt as println\nfunc main(){let n:int=println(4);print(n)}",
            None,
        ),
        (
            "use math::missing as println\nfunc main(){println(4)}",
            Some("N2001"),
        ),
        (
            "use math::hidden as args\nfunc main(){args()}",
            Some("N2004"),
        ),
    ] {
        std::fs::write(&source, format!("// nova: 0.2\n{program}")).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("check")
            .arg(&source)
            .current_dir(&root)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), expected.is_none(), "{program} {err}");
        if let Some(code) = expected {
            assert!(err.contains(code), "{err}");
        }
    }
}

#[test]
fn split_once_preserves_owned_tuple_rules() {
    let root = directory();
    let file = root.join("pair.nova");
    for (read, ok) in [
        ("print(parts.0);print(parts.1)", true),
        ("let (a,b)=parts", false),
    ] {
        let source = format!(
            r#"func f(s:string){{
            let result=s.splitOnce(":")
            match take result {{
                Option::Some(parts)=>{{ {read} }}
                none=>{{}}
            }}
        }}"#
        );
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert_eq!(output.status.success(), ok, "{output:?}");
        if !ok {
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("N4103"),
                "{output:?}"
            );
        }
    }
}

#[test]
fn builder_checks_types_mutability_and_moves() {
    let file = directory().join("builder.nova");
    for (body, code) in [
        (r#"let b=StringBuilder::new();b.append("x")"#, "N3004"),
        ("let b=StringBuilder::new();b.clear()", "N3004"),
        ("var b=StringBuilder::new();b.clear(1)", "N2201"),
        ("var b=StringBuilder::new();b.insert(1)", "N2201"),
        ("var b=StringBuilder::new();b.insert(0,1)", "N2101"),
        ("var b=StringBuilder::new();b.remove(false,0)", "N2101"),
        ("var b=StringBuilder::new();b.remove(0,false)", "N2101"),
        ("var b=StringBuilder::new();b.appendChar(1)", "N2101"),
        ("var b=StringBuilder::new();b.reserve(false)", "N2101"),
        ("var b=StringBuilder::new();b.append()", "N2201"),
        ("var b=StringBuilder::new();b.appendLine(1)", "N2101"),
        (
            "var b=StringBuilder::new();let c=b;let n=b.length()",
            "N4101",
        ),
        ("StringBuilder::new().reserve(10)", "N3004"),
    ] {
        std::fs::write(&file, format!("func main(){{{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn integer_limits_check_arguments_and_result_types() {
    let file = directory().join("limits.nova");
    for (body, code) in [
        ("float32::epsilon(1)", "N2201"),
        ("let f: float32 = float64::maxValue()", "N2101"),
        ("int8::minValue(0)", "N2201"),
        ("uint64::maxValue(1)", "N2201"),
        ("let x: int8 = uint64::maxValue()", "N2101"),
        ("let y: bool = int16::minValue()", "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn float_methods_check_arity_and_preserve_result_types() {
    let file = directory().join("rounding.nova");
    for method in ["floor", "ceil", "trunc", "round", "fract", "isFinite"] {
        let wrong = if method == "isFinite" {
            "float64"
        } else {
            "float32"
        };
        for (body, code) in [
            (format!("x.{method}(1)"), "N2201"),
            (format!("let y: {wrong} = x.{method}()"), "N2101"),
        ] {
            std::fs::write(&file, format!("func main(){{let x: float64 = 1.5;{body}}}")).unwrap();
            let output = run(&["check", file.to_str().unwrap()]);
            assert!(
                !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
                "{body}: {output:?}"
            );
        }
    }
}

#[test]
fn checked_division_and_saturation_require_matching_operands() {
    let file = directory().join("saturate.nova");
    for method in [
        "checkedDiv",
        "saturatingAdd",
        "saturatingSub",
        "saturatingMul",
    ] {
        for (args, code) in [
            ("", "N2201"),
            ("true", "N2101"),
            ("uint64::maxValue()", "N2101"),
        ] {
            std::fs::write(
                &file,
                format!("func main(){{let x: int8 = 1;let y=x.{method}({args})}}"),
            )
            .unwrap();
            let output = run(&["check", file.to_str().unwrap()]);
            assert!(
                !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
                "{method}({args}): {output:?}"
            );
        }
    }
}

#[test]
fn integer_bit_operations_reject_invalid_arguments_and_results() {
    let file = directory().join("bits.nova");
    for (body, code) in [
        ("x.countOnes(1)", "N2201"),
        ("x.countZeros(1)", "N2201"),
        ("x.leadingZeros(1)", "N2201"),
        ("x.trailingZeros(1)", "N2201"),
        ("x.swapBytes(1)", "N2201"),
        ("x.rotateLeft()", "N2201"),
        ("x.rotateRight(1,2)", "N2201"),
        ("x.rotateLeft(false)", "N2101"),
        ("x.rotateRight(int64::minValue())", "N2101"),
        ("let y:int8=x.countOnes()", "N2101"),
        ("let y:bool=x.swapBytes()", "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{let x:int8=1;{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn numeric_sign_and_magnitude_check_types() {
    let file = directory().join("sign.nova");
    for (body, code) in [
        ("x.abs(1)", "N2201"),
        ("x.sign(1)", "N2201"),
        ("float32::maxValue().sign(0)", "N2201"),
        ("let y:int8=x.abs()", "N2101"),
        ("let y:uint8=x.sign()", "N2101"),
        ("let y:int8=float32::maxValue().sign()", "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{let x:int8=1;{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn numeric_extrema_require_matching_arguments() {
    let file = directory().join("extrema.nova");
    for (body, code) in [
        ("x.min()", "N2201"),
        ("x.max(1,2)", "N2201"),
        ("x.clamp(1)", "N2201"),
        ("x.min(false)", "N2101"),
        ("x.max(uint64::maxValue())", "N2101"),
        ("x.clamp(false,1)", "N2101"),
        ("x.clamp(1,false)", "N2101"),
        (
            "float32::maxValue().clamp(0.0,float64::maxValue())",
            "N2101",
        ),
    ] {
        std::fs::write(&file, format!("func main(){{let x:int8=1;{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn integer_radix_checks_arguments() {
    let file = directory().join("radix.nova");
    for (body, code) in [
        (r#"int8::parseRadix("1")"#, "N2201"),
        ("x.toRadix()", "N2201"),
        ("int8::parseRadix(false,2)", "N2101"),
        (r#"int8::parseRadix("1",false)"#, "N2101"),
        ("x.toRadix(false)", "N2101"),
        ("let y:string=x.toRadix(2)", "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{let x:int8=1;{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn float_parse_requires_string_and_typed_result() {
    let file = directory().join("float_parse.nova");
    for (body, code) in [
        ("float32::parse()", "N2201"),
        ("double::parse(1)", "N2101"),
        (
            r#"let x:Result<float32,ParseError> = float64::parse("1")"#,
            "N2101",
        ),
        (r#"let y:float32=float::parse("1")"#, "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn exact_conversion_checks_arity_source_and_destination() {
    let file = directory().join("convert.nova");
    for (body, code) in [
        ("Convert::toInt8()", "N2201"),
        ("Convert::toDouble(1,2)", "N2201"),
        ("Convert::toUInt32(true)", "N2101"),
        (r#"Convert::toInt("7")"#, "N2101"),
        ("let n:Option<int8> = Convert::toUInt8(1)", "N2101"),
        ("let x:int8=Convert::toInt8(1)", "N2101"),
        ("let x:float32=int64::maxValue()", "N2101"),
    ] {
        std::fs::write(&file, format!("func main(){{{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn collection_endpoint_views_obey_borrow_and_arity_rules() {
    let file = directory().join("views.nova");
    for (body, code) in [
        ("a.isEmpty(0)", "N2201"),
        ("a.first(0)", "N2201"),
        ("a.last(0)", "N2201"),
("let r=a.last();let pair=(r,1)","N4202"),
("match a.first(){Option::Some(v)=>{v[0]=1},none=>{}}","N3004"),
("let s=a.asSpan();match s.last(){Option::Some(v)=>{v[0]=1},none=>{}}","N3004"),
("let s=a.asSpan();let r=s.last();s[0]=2;match r{Option::Some(v)=>{let n=v[0]},none=>{}}","N4201"),
        (
            "let r=a.first();a.push(2);match r{Option::Some(v)=>{let n=v[0]},none=>{}}",
            "N4201",
        ),
        (
            "let r=a.last();a.reserve(8);match r{Option::Some(v)=>{let n=v[0]},none=>{}}",
            "N4201",
        ),
        (
            "let s=a.asReadOnlySpan();a.push(2);let n=s.isEmpty()",
            "N4201",
        ),
    ] {
        std::fs::write(&file, format!("func main(){{var a=[1];{body}}}")).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{body}: {output:?}"
        );
    }
}

#[test]
fn mutable_string_rejects_immutable_and_borrowed_writes() {
    let file = directory().join("mutation.nova");
    for (source, code) in [
        (r#"func f(){let s="";s.append("a")}"#, "N3004"),
        (r#"func f(s:string){s.clear()}"#, "N3004"),
        (r#"func f(){"hi".trimInPlace()}"#, "N3004"),
        (r#"func f(){var s="";s.appendChar("a")}"#, "N2101"),
        (r#"func f(){var s="";s.insert(true,"x")}"#, "N2101"),
        (r#"func f(){var s="";s.remove(1)}"#, "N2201"),
        (
            r#"func f(){var s="old";let b=s.bytes();s.append("x");let x=b[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){var s="abc";let moved=take s;s.clear()}"#,
            "N4101",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let output = run(&["check", file.to_str().unwrap()]);
        assert!(
            !output.status.success() && String::from_utf8_lossy(&output.stderr).contains(code),
            "{source}: {output:?}"
        );
    }
}

#[test]
fn mutable_string_chain_uses_one_concat_and_direct_edits() {
    let file = directory().join("chain.nova");
    std::fs::write(
        &file,
        r#"// nova: 0.2
func main(){
    var text="Nova"
    text.reserve(64)
    let snapshot=text.clone()
    text += '!'
    println("[" + snapshot + "]" + text)
}
"#,
    )
    .unwrap();
    let output = run(&["emit-ir", file.to_str().unwrap(), "--executable"]);
    assert!(output.status.success(), "{output:?}");
    let ir = String::from_utf8(output.stdout).unwrap();
    assert_eq!(ir.matches("call void @nova_concat(").count(), 1);
    assert_eq!(ir.matches("call i32 @nova_string_edit(").count(), 2);
}

#[test]
fn collection_set_checks_types_moves_and_live_views() {
    let file = directory().join("set.nova");
    for (source, code) in [
        (
            r#"struct R{let x:int;drop{print("d")}} pure func f(take initVal:R,take r:R)->Array<R>{var a=[take initVal];a.set(0,take r);return take a}"#,
            "N3301",
        ),
        (
            r#"// nova: 0.2
func main(){let a=[1];a.set(0,2)}"#,
            "N3004",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];let s=a.asReadOnlySpan();s.set(0,2)}"#,
            "N2001",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];a.set(true,2)}"#,
            "N2101",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];a.set(0,true)}"#,
            "N2101",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];let s=a.asReadOnlySpan();a.set(0,2);println(s[0])}"#,
            "N4201",
        ),
        (
            r#"// nova: 0.2
func main(){var a=["a"];let b="b";a.set(0,b)}"#,
            "N2201",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];a.set(0)}"#,
            "N2201",
        ),
        (
            r#"// nova: 0.2
func main(){var a=[1];let s=a.asSpan();let b=s.readAt(0);s.set(0,2);println(b[0])}"#,
            "N4201",
        ),
        (
            r#"// nova: 0.2
func main(){var a=["a"];let b="b";a.set(9,take b);println(b)}"#,
            "N4101",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_search_checks_types_arity_and_receiver_loans() {
    let file = directory().join("search.nova");
    for (source,code) in [
("func f(){let a=[1];a.contains(true)}","N2101"),
("func f(){let a=[1];a.indexOf()}","N2201"),
("func f(){let a=[1];a.lastIndexOf(1,2)}","N2201"),
("struct R{let x:int}func f(){let a=[R(1)];a.contains(R(1))}","N2101"),
("func g(change a:Array<int>)->int{a.push(2);return 1}func f(){var a=[1];a.contains(g(change a))}","N4201"),
    ]{
        std::fs::write(&file,source).unwrap();
        let out=run(&["check",file.to_str().unwrap()]);
        assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),"{source}: {out:?}");
    }
}

#[test]
fn collection_bulk_mutation_checks_ownership_and_borrows() {
    let file = directory().join("bulk.nova");
    for (source, code) in [
        (r#"func f(){let a=[1];a.reverse()}"#, "N3004"),
        (r#"func f(){let a=[1];a.fill(0)}"#, "N3004"),
        (
            r#"func f(){var a=[1];let s=a.asReadOnlySpan();s.fill(1)}"#,
            "N2001",
        ),
        (
            r#"func f(){var a=[1];let s=a.asReadOnlySpan();s.reverse()}"#,
            "N2001",
        ),
        (
            r#"func f(){var a=[1];let s=a.asReadOnlySpan();a.fill(2);let x=s[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();let b=s.readAt(0);s.reverse();let x=b[0]}"#,
            "N4201",
        ),
        (
            r#"struct R{let x:int;drop{print("d")}}func f(){var a=[R(1)];a.fill(R(2))}"#,
            "N2101",
        ),
        (r#"func f(){var a=[1];a.fill(false)}"#, "N2101"),
        (r#"func f(){var a=[1];a.reverse(1)}"#, "N2201"),
        (
            r#"func f(){var a=[1];let s=a.asSpan();let b=s.readAt(0);s.fill(2);let x=b[0]}"#,
            "N4201",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_order_rejects_invalid_calls() {
    let file = directory().join("order.nova");
    for (source, code) in [
        ("func f(){let a=[1];a.sort()}", "N3004"),
        (
            "func f(){var a=[1];let s=a.asReadOnlySpan();s.sort()}",
            "N2001",
        ),
        (
            "func f(){var a=[1];let s=a.asReadOnlySpan();a.sort();let x=s[0]}",
            "N4201",
        ),
        ("func f(){var a=[1];a.binarySearch(false)}", "N2101"),
        (
            "struct X{let x:int}func f(){var a=[X(1)];a.sort()}",
            "N2101",
        ),
        (
            "struct X{let x:int}func f(){let a=[X(1)];a.binarySearch(X(1))}",
            "N2101",
        ),
        ("func f(){var a=[1];a.sort(1)}", "N2201"),
        ("func f(){var a=[1];a.binarySearch()}", "N2201"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn parser_depth_limit_is_a_cli_diagnostic() {
    let file = directory().join("depth.nova");
    let source = format!(
        "func f()->int{{return {}1{}}}",
        "(".repeat(180),
        ")".repeat(180)
    );
    std::fs::write(&file, source).unwrap();
    let out = run(&[
        "check",
        file.to_str().unwrap(),
        "--diagnostic-format",
        "json",
    ]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("N1102"),
        "{out:?}"
    );
}

#[test]
fn collection_copy_to_checks_types_and_both_loans() {
    let file = directory().join("copy.nova");
    for (source, code) in [
        (r#"func f(){let a=[1];var b=[2];a.copyTo(b)}"#, "N2101"),
        (
            r#"func f(){let a=[1];let b=[2];a.copyTo(change b)}"#,
            "N3004",
        ),
        (
            r#"func f(){let a=[1];var b=[true];a.copyTo(change b)}"#,
            "N2101",
        ),
        (
            r#"func f(){let a=[1];let b=[2];let s=b.asReadOnlySpan();a.copyTo(s)}"#,
            "N2101",
        ),
        (
            r#"func f(){var a=[1];let s=a.slice(0,1);s.copyTo(change a)}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();a.copyTo(s)}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();let b=s.readAt(0);b.copyTo(s)}"#,
            "N4201",
        ),
        (
            r#"func f(){let a=[1];var b=[2];let x=b.asReadOnlySpan();a.copyTo(change b);let y=x[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){let a=[1];var b=[2];let s=b.asSpan();let t=s.readAt(0);a.copyTo(s);let x=t[0]}"#,
            "N4201",
        ),
        (
            r#"struct R{let x:int;drop{print("d")}}func f(){let a=[R(1)];var b=[R(2)];a.copyTo(change b)}"#,
            "N2101",
        ),
        (
            r#"func f(){var a=[1];let b=a.slice(0,1);a.push(2);let x=b[0]}"#,
            "N4201",
        ),
        (r#"func f(){var a=[1];a.copyTo(a.asSpan())}"#, "N4201"),
        (
            r#"func f(){var a=[1];let s=a.asSpan();s.copyTo(s.slice(0,1))}"#,
            "N4201",
        ),
        (r#"func f(){var a=[1];a.copyTo()}"#, "N2201"),
        (r#"func f(){var a=[1];a.slice(0,true)}"#, "N2101"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_swap_clear_shrink_check_views_and_drop_effects() {
    let file = directory().join("swap.nova");
    for (source, code) in [
        (r#"func f(){let a=[1];a.clear()}"#, "N3004"),
        (r#"func f(){let a=[1];a.shrinkToFit()}"#, "N3004"),
        (r#"func f(){let a=[1];a.swap(0,0)}"#, "N3004"),
        (r#"func f(){var a=[1];a.swap(0,false)}"#, "N2101"),
        (r#"func f(){var a=[1];a.swap(0)}"#, "N2201"),
        (r#"func f(){var a=[1];let s=a.asSpan();s.clear()}"#, "N2001"),
        (
            r#"func f(){var a=[1];let s=a.asReadOnlySpan();s.swap(0,0)}"#,
            "N2001",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();a.clear();let x=s[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.asReadOnlySpan();a.shrinkToFit();let x=s[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();let t=s.readAt(0);s.swap(0,0);let x=t[0]}"#,
            "N4201",
        ),
        (
            r#"struct R{let x:int;drop{print("d")}}pure func f(take a:Array<R>)->Array<R>{var b=take a;b.clear();return take b}"#,
            "N3301",
        ),
        (r#"func f(){var a=[1];a.clear(0)}"#, "N2201"),
        (
            r#"func f(){var a=[1];let s=a.asSpan();s.shrinkToFit()}"#,
            "N2001",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_indexed_removal_checks_index_moves_and_loans() {
    let file = directory().join("remove.nova");
    for (source, code) in [
        ("func f(){let a=[1];a.removeAt(0)}", "N3004"),
        ("func f(a:Array<int>){a.swapRemove(0)}", "N3004"),
        ("func f(){var a=[1];a.removeAt(false)}", "N2101"),
        ("func f(){var a=[1];a.swapRemove(0.5)}", "N2101"),
        ("func f(){var a=[1];a.removeAt()}", "N2201"),
        ("func f(){var a=[1];a.swapRemove(0,1)}", "N2201"),
        (
            "func f(){var a=[1];let s=a.asSpan();s.removeAt(0)}",
            "N2001",
        ),
        (
            "func f(){var a=[1];let s=a.slice(0,1);a.removeAt(0);let x=s[0]}",
            "N4201",
        ),
        (
            "func f(){var a=[1];let s=a.asSpan();a.swapRemove(0);let x=s[0]}",
            "N4201",
        ),
        ("func f(){var a=[1];let b=take a;a.removeAt(0)}", "N4101"),
        (
            "func f(){var a=[1];a.swapRemove(a.removeAt(0) ?? 0)}",
            "N4201",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_insert_and_remove_range_check_types_ownership_and_effects() {
    let file = directory().join("insert.nova");
    for (source, code) in [
        (r#"func f(){let a=[1];a.insert(0,2)}"#, "N3004"),
        (r#"func f(){let a=[1];a.removeRange(0,1)}"#, "N3004"),
        (r#"func f(){var a=[1];a.insert(false,2)}"#, "N2101"),
        (r#"func f(){var a=[1];a.insert(0,true)}"#, "N2101"),
        (r#"func f(){var a=[1];a.removeRange(0,false)}"#, "N2101"),
        (r#"func f(){var a=[1];a.removeRange(0)}"#, "N2201"),
        (
            r#"func f(){var a=[1];let s=a.asSpan();s.insert(0,2)}"#,
            "N2001",
        ),
        (
            r#"func f(){var a=[1];let s=a.asSpan();a.insert(0,2);let x=s[0]}"#,
            "N4201",
        ),
        (
            r#"func f(){var a=[1];let s=a.slice(0,1);a.removeRange(0,1);let x=s[0]}"#,
            "N4201",
        ),
        (r#"func f(){var a=["a"];let b="b";a.insert(0,b)}"#, "N2201"),
        (
            r#"func f(){var a=["a"];let b="b";a.insert(9,take b);print(b)}"#,
            "N4101",
        ),
        (
            r#"struct R{let x:int;drop{print("d")}}pure func f(take a:Array<R>)->Array<R>{var b=take a;b.removeRange(0,1);return take b}"#,
            "N3301",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_range_insertion_checks_sources() {
    let file = directory().join("range.nova");
    for (source,code) in [
("func f(){let a=[1];a.extend([2])}","N3004"),
("func f(){var a=[1];a.extend(a)}","N4201"),
("func f(){var a=[1];let s=a.slice(0,1);a.insertRange(0,s)}","N4201"),
("func f(){var a=[1];a.insertRange(false,[2])}","N2101"),
("func f(){var a=[1];let b=[true];a.extend(b)}","N2101"),
("func f(){var a=[1];a.extend()}","N2201"),
("struct R{let x:int;drop{print(self.x)}}func f(){var a:Array<R> = Array::new();let b:Array<R> = Array::new();a.extend(b)}","N2101"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_remove_value_checks_mutability_and_equality() {
    let file = directory().join("remove.nova");
    for (source, code) in [
        ("func f(){let a=[1];a.remove(1)}", "N3004"),
        (
            "func f(){var a=[1];let s=a.slice(0,1);a.remove(1);let x=s[0]}",
            "N4201",
        ),
        ("func f(){var a=[[1]];a.remove([1])}", "N2101"),
        ("func f(){var a=[1];a.remove(false)}", "N2101"),
        ("func f(){var a=[1];a.remove()}", "N2201"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_resize_checks_length_borrows_and_fill() {
    let file = directory().join("resize.nova");
    for (source,code) in [
("func f(){let a=[1];a.resize(3,0)}","N3004"),
("func f(){var a=[1];let s=a.slice(0,1);a.resize(0,1);let x=s[0]}","N4201"),
("func f(){var a=[1];a.resize(false,1)}","N2101"),
("func f(){var a=[1];a.resize(1,false)}","N2101"),
("func f(){var a=[1];a.resize(1)}","N2201"),
("struct R{let x:int;drop{print(\"d\")}}func f(){var a:Array<R> = Array::new();let r=R(1);a.resize(3,r)}","N2101"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_retain_checks_predicate_and_exclusive_access() {
    let file = directory().join("retain.nova");
    for (body, code) in [
        ("let a=[1];a.retain(odd)", "N3004"),
        (
            "var a=[1];let s=a.slice(0,1);a.retain(odd);let x=s[0]",
            "N4201",
        ),
        ("var a=[1];a.retain(3)", "N2101"),
        ("var a=[1];a.retain()", "N2201"),
        ("var a=[1];a.asSpan().retain(odd)", "N2001"),
        ("var a=[1];a.retain(lambda(n:int)=>n+1)", "N2101"),
    ] {
        let source =
            format!("// nova: 0.2\nfunc odd(n:int)->bool{{return true}}func main(){{{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_callbacks_explain_capture_restrictions() {
    let file = directory().join("captures.nova");
    let alias = "// nova: 0.2\nfunc main(){let a=[1,2];let n=1;let larger=lambda[n](x:int)=>x>n;let f=larger;println(a.any(f))}";
    std::fs::write(&file, alias).unwrap();
    let out = run(&["check", file.to_str().unwrap()]);
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success()
            && error.contains("N1102")
            && error.contains("capture-free lambda")
            && !error.contains("N2101"),
        "{error}"
    );
    for call in [
        "any(lambda[n](x:int)=>x>n)",
        "all(lambda[n](x:int)=>x>n)",
        "count(lambda[n](x:int)=>x>n)",
        "find(lambda[n](x:int)=>x>n)",
        "findLast(lambda[n](x:int)=>x>n)",
        "filter(lambda[n](x:int)=>x>n)",
        "map(lambda[n](x:int)=>x+n)",
        "retain(lambda[n](x:int)=>x>n)",
        "reduce(lambda[n](v:int,x:int)=>v+x+n)",
        "fold(0,lambda[n](v:int,x:int)=>v+x+n)",
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];let n=1;a.{call}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && error.contains("N1102")
                && error.contains("capture-free lambda"),
            "{source}: {error}"
        );
    }
}

#[test]
fn collection_predicates_check_argument_and_result_types() {
    let file = directory().join("predicate.nova");
    for (call, code) in [
        ("any()", "N2201"),
        ("all(3)", "N2101"),
        ("count(lambda(n:int)=>n)", "N2101"),
        ("any(lambda(n:string)=>true)", "N2101"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{let a=[1];let x=a.{call}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_find_checks_borrowed_results_and_predicates() {
    let file = directory().join("find.nova");
    for (body, code) in [
        (
            "match a.find(odd){Option::Some(slot)=>{a.clear();let x=slot[0]}, none=>{}}",
            "N4201",
        ),
        (
            "match a.findLast(odd){Option::Some(slot)=>{slot.set(0,1)}, none=>{}}",
            "N2001",
        ),
        (
            "let bad=a.find(odd);a.clear();match bad{Option::Some(slot)=>{let x=slot[0]},none=>{}}",
            "N4201",
        ),
        (
            "match a.findLast(lambda(n:int)=>n+1){Option::Some(slot)=>{}, none=>{}}",
            "N2101",
        ),
    ] {
        let source = format!(
            "// nova: 0.2\nfunc odd(n:int)->bool{{return true}}func main(){{var a=[1];{body}}}"
        );
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_take_skip_check_loans_and_keep_take_reserved() {
    let file = directory().join("window.nova");
    for (body, code) in [
        (
            "let b=a.take(1);let c=b.skip(0);a.clear();let x=c[0]",
            "N4201",
        ),
        ("let b=a.skip(1);b.set(0,9)", "N2001"),
        ("let b=a.take(false)", "N2101"),
        ("let b=a.skip()", "N2201"),
        (
            "let w=a.asSpan();let b=w.skip(1);w.set(0,0);let x=b[0]",
            "N4201",
        ),
        ("let take=1", "N1101"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_filter_checks_predicate_and_move_only_elements() {
    let file = directory().join("filter.nova");
    for (body,code) in [
("struct R{let id:int;drop{println(self.id)}}func f(){var a:Array<R> = Array::new();let b=a.filter(lambda(r:R)=>true)}","N2101"),
("func f(){var a=[1];let b=a.filter(lambda(n:int)=>n)}","N2101"),
("func f(){var a=[1];let b=a.filter()}","N2201"),
]{
let source=format!("// nova: 0.2\n{body}");
std::fs::write(&file,&source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_filter_transfers_new_buffer_without_extra_retain() {
    let file = directory().join("filter-owner.nova");
    std::fs::write(
        &file,
        "// nova: 0.2\nfunc main(){let a=[1,2];let b=a.filter(lambda(n:int)=>n>1);println(b[0])}",
    )
    .unwrap();
    let out = run(&["emit-ir", file.to_str().unwrap(), "--executable"]);
    assert!(out.status.success(), "{out:?}");
    let ir = String::from_utf8(out.stdout).unwrap();
    let (_, tail) = ir.split_once(".buffer, 0").expect("filter result");
    let (init, _) = tail.split_once("store %Array").expect("result store");
    assert!(!init.contains("@nova_array_retain("), "{init}");
}

#[test]
fn collection_fold_reduce_check_seed_and_callback_types() {
    let file = directory().join("fold.nova");
    for (call, code) in [
        ("fold(0)", "N2201"),
        ("reduce()", "N2201"),
        ("fold(0,lambda(x:int,n:int)=>true)", "N2101"),
        ("reduce(lambda(x:int,n:int)=>true)", "N2101"),
        ("fold(a.remove(1),lambda(x:bool,n:int)=>x)", "N4201"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];let x=a.{call}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_map_checks_transform_parameter_and_output() {
    let file = directory().join("map.nova");
    for (body, code) in [
        ("let x=a.map()", "N2201"),
        ("let x=a.map(3)", "N2101"),
        ("let x=a.map(lambda(n:string)=>n.length())", "N2101"),
        ("let x=a.map(lambda(n:int)=>{println(n)})", "N2101"),
        ("let x:Array<bool> =a.map(lambda(n:int)=>n+1)", "N2101"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_pairs_validate_both_input_loans() {
    let file = directory().join("pairs.nova");
    for (body, code) in [
        ("let b=a.zip(1)", "N2101"),
        ("let b=a.enumerate(1)", "N2201"),
        ("let s=a.asSpan();let x=a.zip(s)", "N4201"),
        ("let s=a.asSpan();let x=s.zip(a)", "N4201"),
        (
            "let b=[1];let s=a.skip(1);a.clear();let x=b.zip(s)",
            "N4201",
        ),
        ("let x=a.zip(take a)", "N4201"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn collection_iter_checks_binders_and_live_views() {
    let file = directory().join("iter.nova");
    for (body, code) in [
        ("for x in a.iter(){a.clear()}", "N4201"),
        ("for x in a.iter(){a.push(x)}", "N4201"),
        ("for x in a.iter(){x=3}", "N3004"),
        ("for x in a.iter(1){}", "N2201"),
        ("let w=a.iter();w.set(0,1)", "N2001"),
        ("let w=a.asSpan();for x in w.iter(){w.set(0,1)}", "N4201"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{var a=[1,2];{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn math_constants_respect_local_module_and_missing_members() {
    let root = directory();
    let file = root.join("main.nova");
    let check = |source: &str, code: &str| {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert_eq!(out.status.success(), code.is_empty(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(code),
            "{out:?}"
        );
    };
    check(
        "use math\nconst HALF:float64=math::PI/2.0\nfunc main(){let t:float64=HALF}",
        "",
    );
    check("func main(){let x=PI}", "N2001");
    check("use math::UNKNOWN\nfunc main(){}", "N2001");
    std::fs::write(root.join("math.nova"), "public const PI:int=3").unwrap();
    check("use math\nfunc main(){let x:int=math::PI}", "");
    check("use math::TAU\nfunc main(){}", "N2001");
}

#[test]
fn math_constants_yield_to_dependency_alias() {
    let root = directory();
    let app = root.join("app");
    let dep = root.join("arithmetic");
    for d in [&app, &dep] {
        std::fs::create_dir_all(d.join("src")).unwrap();
    }
    std::fs::write(
        app.join("nova.toml"),
        include_str!("../../../examples/packages/app/nova.toml"),
    )
    .unwrap();
    std::fs::write(
        dep.join("nova.toml"),
        include_str!("../../../examples/packages/arithmetic/nova.toml")
            .split("[dependencies]")
            .next()
            .unwrap(),
    )
    .unwrap();
    std::fs::write(dep.join("src/lib.nova"), "public const PI:int=3").unwrap();
    for (source, ok) in [
        ("use math::PI\nfunc main(){let p:int=PI}", true),
        ("use math::TAU\nfunc main(){}", false),
    ] {
        std::fs::write(app.join("src/main.nova"), source).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&app)
            .args(["check", "--manifest-path", "nova.toml", "--offline"])
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{out:?}");
        if !ok {
            assert!(
                String::from_utf8_lossy(&out.stderr).contains("N2001"),
                "{out:?}"
            );
        }
    }
}

#[test]
fn math_operations_validate_argument_types_and_counts() {
    let file = directory().join("operations.nova");
    for (call, code) in [
        ("math::sqrt(true)", "N2101"),
        ("math::pow(1.0)", "N2201"),
        ("math::sin(1.0,2.0)", "N2201"),
        ("math::pow(1.0,false)", "N2101"),
        ("x.sqrt(1.0)", "N2201"),
        ("x.hypot()", "N2201"),
        ("x.log(2.0)", "N2201"),
        ("math::gcd(true, 2)", "N2101"),
        ("math::factorial(1.0)", "N2101"),
        ("math::lcm(2)", "N2201"),
        ("math::inverseLerp(1.0,2.0,false)", "N2101"),
    ] {
        let source = format!("use math\nfunc main(){{let x:float32=1.0;let y={call}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn console_flush_requires_modern_output_and_no_arguments() {
    let file = directory().join("flush.nova");
    for (source, ok) in [
        ("func main(){flush()}", false),
        ("// nova: 0.2\nfunc main(){flush(1)}", false),
        ("// nova: 0.2\nfunc main(){flush()}", true),
        (
            "// nova: 0.2\nfunc flush(x:int){}\nfunc main(){flush(1)}",
            true,
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert_eq!(out.status.success(), ok, "{source}: {out:?}");
    }
}

#[test]
fn file_path_checks_arguments_and_effects() {
    let file = directory().join("path.nova");
    for (source, code) in [
        (r#"pure func f(){let n=File::readAllText("x")}"#, "N3301"),
        (
            r#"pure func f(){let n=File::writeAllText("x","y")}"#,
            "N3301",
        ),
        (r#"func f(){let n=File::writeAllBytes("x","y")}"#, "N2101"),
        (r#"func f(){let n=File::readLines(1)}"#, "N2101"),
        ("func f(){let n=File::exists(1)}", "N2101"),
        ("func f(){let n=File::copy(1)}", "N2201"),
        ("func f(x:File){let n=x.seek(true)}", "N2101"),
        ("func f(x:File){let n=x.position(1)}", "N2201"),
        (r#"func f(){let n=File::append("x")}"#, "N2201"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn directory_checks_types_arity_and_effects() {
    let file = directory().join("dir.nova");
    for (source, code) in [
        ("func f(){let n=Directory::list(1)}", "N2101"),
        ("func f(){let n=Path::normalize(1)}", "N2101"),
        (r#"func f(){let n=Path::join("a",1)}"#, "N2101"),
        (r#"func f(){let n=Path::relative("a")}"#, "N2201"),
        ("func f(){let n=Directory::temp(1)}", "N2201"),
        ("func f(){let n=Directory::removeAll()}", "N2201"),
        ("pure func f(){let n=Directory::current()}", "N3301"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn duration_checks_argument_units_and_clock_effects() {
    let file = directory().join("duration.nova");
    for (source, code) in [
        ("func f(){let n=Duration::fromHours(true)}", "N2101"),
        (
            "func f(){let n=Duration::fromSeconds(0).asNanos(1)}",
            "N2201",
        ),
        (
            "func f(){let n=Instant::now().durationSince(Clock::wallNow())}",
            "N2101",
        ),
        ("pure func f(){let n=Instant::now()}", "N3301"),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn stopwatch_checks_private_state_and_module_precedence() {
    let root = directory();
    let file = root.join("main.nova");
    for (source, ok) in [
        (
            "use time::Stopwatch as Watch;func main(){var w=Watch();w.restart()}",
            true,
        ),
        (
            "use time::Stopwatch;func main(){let w=Stopwatch();w.start()}",
            false,
        ),
        (
            "use time::Stopwatch;func main(){var w=Stopwatch();w.nanos=1}",
            false,
        ),
        (
            "use time::Stopwatch;func main(){var w=Stopwatch();w.stop(true)}",
            false,
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&[
            "check",
            file.to_str().unwrap(),
            "--source-root",
            root.to_str().unwrap(),
        ]);
        assert_eq!(out.status.success(), ok, "{source}: {out:?}");
    }
    std::fs::write(root.join("time.nova"), "public const LOCAL=1").unwrap();
    std::fs::write(&file, "use time::LOCAL;func main(){let x=LOCAL}").unwrap();
    let out = run(&[
        "check",
        file.to_str().unwrap(),
        "--source-root",
        root.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn datetime_checks_inputs_and_utc_clock_effects() {
    let file = directory().join("dates.nova");
    for (source, code) in [
        (
            "use datetime;func f(){let n=datetime::fromUnixTimestamp(true)}",
            "N2101",
        ),
        ("use datetime;func f(){let n=datetime::parse(42)}", "N2101"),
        ("pure func f(){let n=Clock::localOffsetMinutes(0)}", "N3301"),
        ("func f(){let n=Clock::localOffsetMinutes(true)}", "N2101"),
        (
            "use datetime;pure func f(){let n=datetime::utcNow()}",
            "N3301",
        ),
    ] {
        std::fs::write(&file, source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(code),
            "{source}: {out:?}"
        );
    }
}

#[test]
fn random_mutation_requires_explicit_writable_state_and_items() {
    let file = directory().join("sampling.nova");
    for (body, ok) in [
        ("var s=Random::seed(3);let x=random::next(change s)", true),
        ("var s=random::seed(3);let x=random::next(s)", false),
        ("let s=random::seed(3);let x=random::next(change s)", false),
        (
            "var s=random::seed(3);let a=[1,2];random::shuffle(change s,change a)",
            false,
        ),
        (
            "var s=random::seed(3);let x=random::range(change s,0,true)",
            false,
        ),
    ] {
        let source = format!("use random;func main(){{{body}}}");
        std::fs::write(&file, &source).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        assert_eq!(out.status.success(), ok, "{source}: {out:?}");
    }
}

#[test]
fn lint_discarded_calls_distinguishes_result_unit_and_explicit_bindings() {
    let root = directory();
    let file = root.join("main.nova");
    let path = file.to_str().unwrap();
    let source = r#"func value()->int{return 42}
func work()->Result<int,int>{return Result::Success(1)}
func consume(){print("ok")}
func main(){
    work()
    (value())
    consume()
    let _ignored=work()
    let _number=value()
    print("{value()}")
}"#;
    std::fs::write(&file, source).unwrap();
    let out = run(&["lint", path, "--diagnostic-format", "json"]);
    assert!(out.status.success(), "{out:?}");
    let messages = String::from_utf8(out.stderr).unwrap();
    assert_eq!(messages.matches("[unused-result]").count(), 1, "{messages}");
    assert_eq!(messages.matches("[unused-return]").count(), 1, "{messages}");
    assert_eq!(messages.lines().count(), 2, "{messages}");
    let denied = run(&[
        "lint",
        path,
        "--allow",
        "unused-return",
        "--deny",
        "main::unused-result",
    ]);
    let message = String::from_utf8_lossy(&denied.stderr);
    assert!(
        !denied.status.success()
            && message.contains("[unused-result]")
            && !message.contains("[unused-return]"),
        "{denied:?}"
    );
    let fixed = run(&["lint", path, "--fix"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn lint_deduplicates_discarded_calls_across_generic_instances() {
    let root = directory();
    let file = root.join("main.nova");
    std::fs::write(
        root.join("utils.nova"),
        "public func echo<T>(x:T)->T{return x} public func visit<T>(x:T){echo(x)}",
    )
    .unwrap();
    std::fs::write(&file, "use utils::visit;func main(){visit(1);visit(true)}").unwrap();
    let path = file.to_str().unwrap();
    let out = run(&[
        "lint",
        path,
        "--source-root",
        root.to_str().unwrap(),
        "--deny",
        "utils::unused-return",
    ]);
    let message = String::from_utf8_lossy(&out.stderr);
    assert_eq!(message.matches("[unused-return]").count(), 1, "{out:?}");
    assert!(!out.status.success());
    let allowed = run(&[
        "lint",
        path,
        "--source-root",
        root.to_str().unwrap(),
        "--deny",
        "all",
        "--allow",
        "utils::unused-return",
    ]);
    assert!(allowed.status.success(), "{allowed:?}");
}

#[test]
fn lint_unnecessary_var_respects_assignments_change_and_mutable_views() {
    let file = directory().join("main.nova");
    std::fs::write(
        &file,
        r#"func replace(change x:int){x=2}
struct Cell{var n:int}
func main(){
    var readOnly=1
    var updated=2
    updated+=1
    var passed=1
    replace(change passed)
    var array=[1,2]
    array[0]=3
    var viewSource=[1,2]
    let writable=viewSource.asSpan()
    writable[0]=0
    var cell=Cell(1)
    cell.n=3
    var items=[1,2]
    items.push(3)
    print("{readOnly} {updated} {passed} {cell.n}")
}"#,
    )
    .unwrap();
    let out = run(&[
        "lint",
        file.to_str().unwrap(),
        "--allow",
        "all",
        "--deny",
        "unnecessary-var",
    ]);
    let messages = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && messages.contains("readOnly does not require mutation"),
        "{out:?}"
    );
    assert_eq!(
        messages.matches("[unnecessary-var]").count(),
        1,
        "{messages}"
    );
}

#[test]
fn lint_unreachable_reports_first_statement_after_each_definite_exit() {
    let file = directory().join("main.nova");
    std::fs::write(
        &file,
        r#"func f(flag:bool){
    if flag {return}
    print("reachable")
    while flag {
        if flag {break} else {continue}
        print("dead loop")
        print("dead again")
    }
    if flag {return} else {return}
    print("dead branch")
}"#,
    )
    .unwrap();
    let out = run(&["lint", file.to_str().unwrap(), "--deny", "unreachable-code"]);
    let messages = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && messages.contains("dead loop") && messages.contains("dead branch"),
        "{out:?}"
    );
    assert_eq!(
        messages.matches("[unreachable-code]").count(),
        2,
        "{messages}"
    );
}

#[test]
fn productivity_match_diagnostics_identify_covered_and_missing_cases() {
    let file = directory().join("arms.nova");
    for (arms, code, detail) in [
        ("true=>{},true=>{},false=>{}", "N3102", "covering pattern"),
        ("true=>{}", "N3101", "missing: false"),
    ] {
        std::fs::write(
            &file,
            format!("// nova: 0.2\nfunc f(b:bool){{match b{{{arms}}}}}"),
        )
        .unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && error.contains(code) && error.contains(detail),
            "{error}"
        );
    }
}

#[test]
fn lint_redundant_clone_checks_builtin_collection_and_string_results() {
    let file = directory().join("owned.nova");
    let source = r#"// nova: 0.2
struct Custom {func lines(self)->Array<int>{return [1]}}
func main(){
    let values=[1,2]
    let _a=values.map(lambda(n:int)=>n+1).clone()
    let _b=(values.filter(lambda(n:int)=>n>1)).clone()
    let _c=values.zip(values).clone()
    let _d=values.enumerate().clone()
    let _e="hello".toUtf8().clone()
    let _f="a,b".split(",").clone()
    let _g="hello".chars().clone()
    let _h="hello".lines().clone()
    let _i="hello".toStringBuilder().clone()
    let _j=StringBuilder::new().clone()
    let _k=StringBuilder::new().toString().clone()
    let _named=values.clone()
    let _user=Custom().lines().clone()
}"#;
    std::fs::write(&file, source).unwrap();
    let out = run(&[
        "lint",
        file.to_str().unwrap(),
        "--allow",
        "all",
        "--deny",
        "redundant-clone",
        "--fix",
    ]);
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(
        message.matches("[redundant-clone]").count(),
        11,
        "{message}"
    );
    assert!(
        !message.contains("_named") && !message.contains("_user"),
        "{message}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn lint_redundant_clone_preserves_named_owners_and_user_methods() {
    let file = directory().join("main.nova");
    let source = r#"struct S{let n:int;func clone(self)->S{return S(self.n+1)}}
func main(){
let text="hello"
let _keep=text.clone()
let _double=text.clone().clone()
let _literal="abc".clone()
let values=[1,2]
let _snapshot=values.clone()
let _array=values.clone().clone()
let _temporary=[3,4].clone()
let _custom=S(1).clone().clone()
print(text)
}"#;
    std::fs::write(&file, source).unwrap();
    let out = run(&[
        "lint",
        file.to_str().unwrap(),
        "--allow",
        "all",
        "--deny",
        "redundant-clone",
        "--fix",
    ]);
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(message.matches("[redundant-clone]").count(), 4, "{message}");
    assert!(
        !message.contains("_custom")
            && !message.contains("_keep")
            && !message.contains("_snapshot"),
        "{message}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn testing_assertions_check_signatures_and_explain_failures() {
    let file = directory().join("main.nova");
    for body in [
        "testing::assert(1)",
        "testing::assertSome(true)",
        "testing::assertApproxEqual(1.0,1.0)",
        "testing::fail()",
    ] {
        std::fs::write(&file, format!("use testing;func main(){{{body}}}")).unwrap();
        let out = run(&["check", file.to_str().unwrap()]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("error[N2"),
            "{body}: {out:?}"
        );
    }
    let out = run(&["explain", "N8401"]);
    assert!(
        out.status.success()
            && String::from_utf8_lossy(&out.stdout).contains("Test assertion failed"),
        "{out:?}"
    );
}
