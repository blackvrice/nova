//! Opt-in real LLVM native tests on Linux.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::os::{fd::OwnedFd, unix::net::UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[test]
#[ignore = "requires LLVM 21.1.8 and Linux x64 GNU"]
fn process_streams_return_broken_pipe_on_linux() {
    let source = r#"
        func emit() -> Result<(), IoError> {
            let text = "buffered output"
            try Stdout::write(text.bytes())
            return Stdout::flush()
        }
        func main() {
            let result = emit()
            match result {
                Result::Error(IoError::WriteFailed(IoErrorKind::BrokenPipe, _))
                    => { let text = "broken pipe\n"; Stderr::write(text.bytes()) }
                Result::Error(IoError::FlushFailed(IoErrorKind::BrokenPipe, _))
                    => { let text = "broken pipe\n"; Stderr::write(text.bytes()) }
                _ => { let text = "unexpected\n"; Stderr::write(text.bytes()) }
            }
        }
    "#;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-linux-tests")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let path = root.join("broken_pipe.nova");
    std::fs::write(&path, source).unwrap();
    let legacy = root.join("print_broken_pipe.nova");
    std::fs::write(&legacy, r#"func main() { print("hello") }"#).unwrap();
    let run = |path: &std::path::Path, profile: &str| {
        let (writer, reader) = UnixStream::pair().unwrap();
        drop(reader);
        Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(path)
            .args(["--profile", profile])
            .current_dir(&root)
            .stdout(Stdio::from(OwnedFd::from(writer)))
            .stderr(Stdio::piped())
            .output()
            .unwrap()
    };
    for profile in ["debug", "release"] {
        let output = run(&path, profile);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stderr, b"broken pipe\n");

        let output = run(&legacy, profile);
        assert!(!output.status.success(), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("Nova panic: stdout write failed at file#0:"),
            "{error}"
        );
    }
}
