//! Test actual process termination with panic=abort in both optimization profiles.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn check_fault(binary: &Path, case: &str, reason: &str) {
    let mut command = Command::new(binary);
    command.arg(case);
    if case == "invalid-argument" {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            command.arg(std::ffi::OsString::from_wide(&[0xd800]));
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            command.arg(std::ffi::OsString::from_vec(vec![0xff]));
        }
    }
    let mut child = command
        .current_dir(binary.parent().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("runtime did not abort for {case}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{case}: {output:?}");
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(output.status.signal(), Some(6), "{case}: {output:?}");
    }
    assert!(output.stdout.is_empty(), "{case}: {output:?}");
    let expected = if case == "recursive" {
        "Nova panic: recursive report".to_string()
    } else {
        format!("Nova panic: {reason} at file#7:11..19")
    };
    assert_eq!(stderr.trim_end(), expected, "{case}: {output:?}");
}

#[test]
fn runtime_aborts_without_cleanup_on_oom_overflow_and_recursive_reporting() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = root
        .join("../../target/runtime-faults")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&dir).unwrap();
    for level in ["0", "2"] {
        let binary = dir.join(format!("fault-O{level}{}", std::env::consts::EXE_SUFFIX));
        let build = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2021", "-Cpanic=abort", "-Dwarnings"])
            .arg(format!("-Copt-level={level}"))
            .arg(root.join("tests/support/fault_probe.rs"))
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(build.status.success(), "{build:?}");
        let counts = Command::new(&binary)
            .arg("interpolation-allocations")
            .output()
            .unwrap();
        assert!(counts.status.success(), "{counts:?}");
        // Normal parts each own a byte buffer and an owner. With borrowed
        // digits only the final buffer and owner remain.
        assert_eq!(counts.stdout, b"6 2\n", "O{level}: {counts:?}");
        for (case, reason) in [
            ("array", "Array allocation failed"),
            ("grow", "Array allocation failed"),
            ("detach", "Array allocation failed"),
            ("concat-oom", "String allocation failed"),
            ("join-overflow", "String length overflow"),
            ("format-oom", "String allocation failed"),
            ("join-oom", "String allocation failed"),
            ("builder-overflow", "StringBuilder capacity overflow"),
            ("pad-overflow", "String length overflow"),
            ("pad-oom", "String allocation failed"),
            ("repeat-overflow", "String length overflow"),
            ("repeat-limit", "String length overflow"),
            ("repeat-oom", "String allocation failed"),
            ("replace-oom", "String allocation failed"),
            ("overflow", "Array allocation size overflow"),
            ("class", "class allocation failed"),
            (
                "class-non-power-alignment",
                "invalid class allocation layout",
            ),
            ("class-over-alignment", "invalid class allocation layout"),
            ("shared", "Shared allocation failed"),
            ("shared-zero-alignment", "invalid Shared allocation layout"),
            (
                "shared-non-power-alignment",
                "invalid Shared allocation layout",
            ),
            ("mutex-layout", "invalid Mutex allocation layout"),
            ("mutex-payload", "Mutex allocation failed"),
            ("mutex-control", "Shared allocation failed"),
            ("string", "String allocation failed"),
            ("owner", "String allocation failed"),
            ("float", "String allocation failed"),
            ("bounds", "Array index out of bounds"),
            #[cfg(any(unix, windows))]
            ("invalid-argument", "Program argument is not valid Unicode"),
            ("recursive", ""),
        ] {
            check_fault(&binary, case, reason);
        }
    }
}
