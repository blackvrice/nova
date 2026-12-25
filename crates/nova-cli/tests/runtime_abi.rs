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

// Compare actual lowered C entry points, not their Rust parameter names.
// The baseline was emitted from bf8d08b with the same flags at opt-level 0.
fn runtime_exports(ir: &str) -> Vec<String> {
    let mut exports = Vec::new();
    for line in ir.lines().filter(|s| s.starts_with("define ")) {
        let Some((prefix, tail)) = line.split_once(" @nova_") else {
            continue;
        };
        let (name, tail) = tail.split_once('(').unwrap();
        let (args, _) = tail.split_once(')').unwrap();
        let ret = prefix
            .trim_start_matches("define ")
            .trim_start_matches("dso_local ");
        assert!(
            matches!(ret, "void" | "ptr" | "i32" | "i64"),
            "unexpected runtime ABI: {line}"
        );
        let args = args
            .split(',')
            .filter(|arg| !arg.is_empty())
            .map(|arg| {
                let ty = arg.split_whitespace().next().unwrap();
                assert!(
                    matches!(ty, "ptr" | "i32" | "i64"),
                    "unexpected argument: {line}"
                );
                assert!(
                    !arg.split_whitespace()
                        .any(|s| matches!(s, "signext" | "zeroext" | "inreg")
                            || s.starts_with("byval")
                            || s.starts_with("sret")),
                    "ABI attribute: {line}"
                );
                ty
            })
            .collect::<Vec<_>>();
        exports.push(format!("{ret} @nova_{name}({})", args.join(", ")));
    }
    exports.sort();
    exports
}

#[test]
fn runtime_preserves_v01_exports_and_only_declared_additions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ir = success(
        Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args([
                "--edition=2021",
                "--crate-type=lib",
                "--emit=llvm-ir",
                "-Cpanic=abort",
                "-Copt-level=0",
                "-Awarnings",
            ])
            .arg(root.join("runtime/stage_a.rs"))
            .args(["-o", "-"])
            .output()
            .unwrap(),
    );
    let actual = runtime_exports(std::str::from_utf8(&ir.stdout).unwrap());
    let mut expected = include_str!("support/abi-v0.1.0.txt")
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(expected.len(), 97);
    expected.extend([
        "i32 @nova_builder_edit(ptr, i32, i64, ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_builder_write(ptr, i32, ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_builder_text(ptr, ptr, i64, i32, i32, i32)".to_owned(),
        "i64 @nova_string_format(ptr, ptr, i64, ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_string_to_utf8(ptr, ptr, i64, i32, i32, i32)".to_owned(),
        "i32 @nova_string_is_valid_utf8(ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_string_pad(ptr, ptr, i64, i64, i32, i32, i32, i32, i32)".to_owned(),
        "i32 @nova_string_slice_scalars(ptr, ptr, i64, i64, i64, i32, i32, i32, i32)".to_owned(),
        "void @nova_string_join(ptr, ptr, i64, ptr, i64, i32, i32, i32)".to_owned(),
        "i32 @nova_string_split_once(ptr, ptr, ptr, i64, ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_string_split(ptr, ptr, i64, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "i64 @nova_clock_local_offset(i64)".to_owned(),
        "i64 @nova_file_cursor(ptr, ptr, i64, i32)".to_owned(),
        "i64 @nova_file_path(ptr, ptr, i64, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "i64 @nova_stdin_text(ptr, i32, i32, i32, i32)".to_owned(),
        "i64 @nova_float_math(i32, i32, i64, i64)".to_owned(),
        "i64 @nova_collection_order(ptr, i64, i32, ptr)".to_owned(),
        "i64 @nova_string_capacity(ptr, i64)".to_owned(),
        "i32 @nova_string_edit(ptr, i32, ptr, i64, ptr, i64, i32, i32, i32)".to_owned(),
        "i32 @nova_float_parse(ptr, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "i32 @nova_integer_parse_radix(ptr, ptr, i64, i64, i64, i64, i32, i32, i32)".to_owned(),
        "i32 @nova_integer_format_radix(ptr, i64, i32, i64, i32, i32, i32)".to_owned(),
        "void @nova_string_repeat(ptr, ptr, i64, i64, i32, i32, i32)".to_owned(),
        "void @nova_string_replace(ptr, ptr, i64, ptr, i64, ptr, i64, i32, i32, i32, i32)"
            .to_owned(),
        "void @nova_string_transform(ptr, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "i64 @nova_string_match(ptr, i64, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "i32 @nova_string_search(ptr, i64, ptr, i64, i32, i32, i32, i32)".to_owned(),
        "void @nova_string_chars(ptr, ptr, i64, i32, i32, i32)".to_owned(),
        "i32 @nova_string_is_blank(ptr, i64, i32, i32, i32)".to_owned(),
        "void @nova_format_time(ptr, i64, i32, i32, i32, i32)".to_owned(),
        "void @nova_format_padded(ptr, ptr, i64, i32, i32)".to_owned(),
        "void @nova_output(ptr, i64, i32, i32, i32, i32)".to_owned(),
    ]);
    expected.sort();
    assert_eq!(actual, expected);
}
