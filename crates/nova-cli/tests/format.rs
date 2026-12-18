use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn directory() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/format-tests")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn invoke(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .current_dir(dir)
        .arg("fmt")
        .args(args)
        .env("NOVA_CLANG", "missing")
        .output()
        .unwrap()
}

fn pipe(input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["fmt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn fmt_stdin_preserves_comments_literal_spelling_and_end_sensitive_jumps() {
    let input=concat!("/// 주석  그대로\r\n","func main( ){let x=1\r\n +2; // trailing  \r\n",
        "if x>=2{return\r\nprint(\" a  {x+1}  \")}\r\nelse{/* outer\r\n  /* inner */  */print(\"else\")}}");
    let output = pipe(input);
    assert_eq!(
        output,
        concat!(
            "/// 주석  그대로\nfunc main() {\n    let x = 1 + 2; // trailing  \n",
            "    if x >= 2 {\n        return\n        print(\" a  {x+1}  \")\n    } else {\n",
            "        /* outer\r\n  /* inner */  */ print(\"else\")\n    }\n}\n"
        )
    );
    assert_eq!(pipe(&output), output);
    assert_eq!(pipe(" \r\n\t"), "");
}

#[test]
fn fmt_preserves_detached_and_trailing_doc_comments() {
    let input = "/// detached\n\n\npublic struct S{ /// trailing\npublic let x:int\n\n/// attached\npublic let y:int\n}";
    let output = pipe(input);
    assert_eq!(output, "/// detached\n\npublic struct S { /// trailing\n    public let x: int\n\n    /// attached\n    public let y: int\n}\n");
    assert_eq!(pipe(&output), output);
}

#[test]
fn fmt_uses_syntax_to_distinguish_generics_operators_arrays_and_match_arms() {
    let input = r#"func id<T>(x:T)->T{return x}func main(){let a:Array<int>=[-1,2];if a[0]<a[1]{match a[1]{1=>{},_=>{print("yes")}}}}"#;
    let output = pipe(input);
    assert_eq!(
        output,
        r#"func id<T>(x: T) -> T {
    return x
}
func main() {
    let a: Array<int> = [-1, 2];
    if a[0] < a[1] {
        match a[1] {
            1 => {},
            _ => {
                print("yes")
            }
        }
    }
}
"#
    );
    let long = format!(
        "func sum({})->int{{return {}}}",
        (0..40)
            .map(|i| format!("input{i}:int"))
            .collect::<Vec<_>>()
            .join(","),
        (0..40)
            .map(|i| format!("input{i}"))
            .collect::<Vec<_>>()
            .join("+")
    );
    let output = pipe(&long);
    assert!(output.lines().all(|s| s.chars().count() <= 100), "{output}");
    assert_eq!(pipe(&output), output);
}

#[test]
fn fmt_checks_the_entire_batch_budget_and_readonly_files_before_writing() {
    let dir = directory();
    let first = dir.join("first.nova");
    let second = dir.join("second.nova");
    let text = "func first(){}";
    fs::write(&first, text).unwrap();
    let file = fs::File::create(&second).unwrap();
    file.set_len((nova_driver::MAX_SOURCE_BYTES - text.len() + 1) as u64)
        .unwrap();
    for args in [
        &["first.nova", "second.nova"][..],
        &["--check", "first.nova", "second.nova"],
    ] {
        let result = invoke(&dir, args);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("N8901"));
        assert_eq!(fs::read_to_string(&first).unwrap(), text);
    }
    drop(file);
    fs::write(&second, "func second(){}").unwrap();
    let original = fs::metadata(&second).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&second, readonly).unwrap();
    let result = invoke(&dir, &["first.nova", "second.nova"]);
    fs::set_permissions(&second, original).unwrap();
    assert_eq!(result.status.code(), Some(3), "{result:?}");
    assert_eq!(fs::read_to_string(&first).unwrap(), text);
    assert_eq!(fs::read_to_string(&second).unwrap(), "func second(){}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
}

#[test]
fn fmt_check_and_batch_validation_preserve_sources_and_replace_only_successful_inputs() {
    let dir = directory();
    let file = dir.join("파일 name.nova");
    let other = dir.join("two.nova");
    let text = "func main(){print(\"ok\")}";
    fs::write(&file, text).unwrap();
    let result = invoke(&dir, &["--check", "파일 name.nova"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("formatting differs"));
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    for invalid in [b"func bad(){".as_slice(), b"/* unfinished", b"\xff"] {
        fs::write(&other, invalid).unwrap();
        let result = invoke(&dir, &["파일 name.nova", "two.nova"]);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(!result.stderr.is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        assert_eq!(fs::read(&other).unwrap(), invalid);
    }
    fs::write(&other, "func helper(){}").unwrap();
    let result = invoke(&dir, &["파일 name.nova", "two.nova", "./two.nova"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "func main() {\n    print(\"ok\")\n}\n"
    );
    assert_eq!(fs::read_to_string(&other).unwrap(), "func helper() {}\n");
    assert!(invoke(&dir, &["파일 name.nova", "two.nova", "--check"])
        .status
        .success());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    for args in [
        &[][..],
        &["--check"],
        &["-", "two.nova"],
        &["--check", "--check", "two.nova"],
        &["a.txt"],
    ] {
        assert_eq!(invoke(&dir, args).status.code(), Some(2));
    }
}

#[cfg(unix)]
#[test]
fn fmt_keeps_unix_permissions_and_rejects_symlink_replacement() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let dir = directory();
    let source = dir.join("main.nova");
    fs::write(&source, "func main(){}").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o640)).unwrap();
    symlink("main.nova", dir.join("link.nova")).unwrap();
    assert_eq!(invoke(&dir, &["link.nova"]).status.code(), Some(3));
    assert_eq!(fs::read_to_string(&source).unwrap(), "func main(){}");
    assert!(invoke(&dir, &["main.nova"]).status.success());
    assert_eq!(
        fs::metadata(source).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[test]
fn shifts_are_atomic_while_nested_type_arguments_stay_compact() {
    let dir = directory();
    let path = dir.join("shift.nova");
    fs::write(
        &path,
        "func main(){let a:Option<Option<int>>=none;let x=4>>1;let y=1<<2}",
    )
    .unwrap();
    let result = invoke(&dir, &["shift.nova"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = fs::read_to_string(path).unwrap();
    for token in ["Option<Option<int>>", "4 >> 1", "1 << 2"] {
        assert!(text.contains(token), "{text}");
    }
    assert!(invoke(&dir, &["--check", "shift.nova"]).status.success());
}
