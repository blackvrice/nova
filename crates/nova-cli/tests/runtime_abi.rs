#![cfg(any(
    all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"),
    all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"),
))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn success(output: Output) -> Output {
    assert!(output.status.success(), "{output:?}");
    output
}

fn revision(compiler: &Path) -> u64 {
    let output = success(
        Command::new(compiler)
            .args(["version", "--format", "json"])
            .output()
            .unwrap(),
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    json["runtime_abi"].as_u64().unwrap()
}

#[test]
#[ignore = "requires the previous Nova compiler, its runtime source, and Clang 21.1.8"]
fn runtime_abi_cross_links_only_supported_directions() {
    let baseline =
        PathBuf::from(std::env::var_os("NOVA_ABI_BASELINE_COMPILER").expect("baseline compiler"));
    let baseline_runtime =
        PathBuf::from(std::env::var_os("NOVA_ABI_BASELINE_RUNTIME").expect("baseline runtime"));
    let candidate = std::env::var_os("NOVA_ABI_CANDIDATE_COMPILER")
        .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_nova")), PathBuf::from);
    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let runtime = crate_root.join("runtime/stage_a.rs");
    let clang = std::env::var_os("NOVA_CLANG").unwrap_or_else(|| "clang".into());
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let target = if cfg!(windows) {
        "x86_64-pc-windows-msvc"
    } else {
        "x86_64-unknown-linux-gnu"
    };
    assert_eq!(revision(&baseline), 1);
    assert_eq!(revision(&candidate), 2);

    let dir = crate_root
        .join("../../target/runtime-abi")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("probe.nova");
    std::fs::write(&source, "func main(){print(\"ABI check\")}\n").unwrap();
    let emit = |compiler: &Path, label: &str| {
        let ir = dir.join(format!("{label}.ll"));
        success(
            Command::new(compiler)
                .arg("emit-ir")
                .arg(&source)
                .args(["--executable", "--target", target])
                .arg("-o")
                .arg(&ir)
                .output()
                .unwrap(),
        );
        ir
    };
    let old_ir = emit(&baseline, "old");
    let new_ir = emit(&candidate, "new");

    for level in ["0", "2"] {
        let object = |ir: &Path, label| {
            let path = dir.join(format!("{label}-O{level}.o"));
            success(
                Command::new(&clang)
                    .args(["-target", target, "-c", "-Xclang", "-llvm-verify-each"])
                    .arg(format!("-O{level}"))
                    .arg(ir)
                    .arg("-o")
                    .arg(&path)
                    .output()
                    .unwrap(),
            );
            path
        };
        let old = object(&old_ir, "old");
        let new = object(&new_ir, "new");
        for (label, object, source, allowed) in [
            ("old-old", &old, &baseline_runtime, true),
            ("new-new", &new, &runtime, true),
            ("old-new", &old, &runtime, true),
            ("new-old", &new, &baseline_runtime, false),
        ] {
            let binary = dir.join(format!("{label}-O{level}{}", std::env::consts::EXE_SUFFIX));
            let mut link_object = std::ffi::OsString::from("-Clink-arg=");
            link_object.push(object);
            let linked = Command::new(&rustc)
                .args(["--edition=2021", "--target", target, "-Cpanic=abort"])
                .arg(format!("-Copt-level={level}"))
                .arg(link_object)
                .arg(source)
                .arg("-o")
                .arg(&binary)
                .output()
                .unwrap();
            if allowed {
                success(linked);
                let executed = success(Command::new(binary).output().unwrap());
                assert_eq!(executed.stdout, b"ABI check\n", "{label} at O{level}");
                assert!(
                    executed.stderr.is_empty(),
                    "{label} at O{level}: {executed:?}"
                );
            } else {
                assert!(!linked.status.success(), "{label} linked at O{level}");
                assert!(
                    String::from_utf8_lossy(&linked.stderr).contains("nova_runtime_abi_v2"),
                    "{linked:?}"
                );
                assert!(!binary.exists());
            }
        }
    }
}
