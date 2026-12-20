use crate::{write_stdout, Failure};
use nova_codegen::TargetSpec;
use std::ffi::OsString;
use std::fmt::Write;

pub(super) use nova_codegen_llvm::RUNTIME_ABI;
pub(super) const COMPILER_BUILD: &str = env!("NOVA_COMPILER_BUILD");

pub(super) fn platform() -> Option<TargetSpec> {
    if cfg!(all(
        target_os = "windows",
        target_env = "msvc",
        target_arch = "x86_64"
    )) {
        Some(TargetSpec::WindowsX64Msvc)
    } else if cfg!(all(
        target_os = "linux",
        target_env = "gnu",
        target_arch = "x86_64"
    )) {
        Some(TargetSpec::LinuxX64Gnu)
    } else {
        None
    }
}

pub(super) fn execute(args: &[OsString]) -> Result<u8, Failure> {
    let (major, minor, patch) = nova_codegen_llvm::LLVM_VERSION;
    let llvm = format!("{major}.{minor}.{patch}");
    let host = platform().map(TargetSpec::triple);
    let compiler = env!("CARGO_PKG_VERSION");
    let minimum_rust = env!("CARGO_PKG_RUST_VERSION");
    let supported = [
        TargetSpec::WindowsX64Msvc.triple(),
        TargetSpec::LinuxX64Gnu.triple(),
    ];
    let usage = "nova version [--format plain|json]";
    let output = match args {
        [help] if help == "--help" => format!("{usage}\n"),
        [flag, format] if flag == "--format" && format == "json" => {
            let mut json = serde_json::json!({
                "compiler_version": compiler,
                "compiler_build": COMPILER_BUILD,
                "source_digest": env!("NOVA_SOURCE_DIGEST"),
                "language_version": "0.2",
                "default_edition": "0.1",
                "supported_editions": ["0.1", "0.2"],
                "runtime_abi": RUNTIME_ABI,
                "llvm_version": llvm,
                "minimum_rust_version": minimum_rust,
                "native_host": host,
                "native_targets": supported
            })
            .to_string();
            json.push('\n');
            json
        }
        _ if args.is_empty()
            || matches!(args, [flag, format] if flag == "--format" && format == "plain") =>
        {
            let mut plain = format!(
                "Nova {compiler} (language 0.2, default edition 0.1, runtime ABI {RUNTIME_ABI})\n"
            );
            writeln!(plain, "LLVM {llvm}, Rust {minimum_rust}+").unwrap();
            writeln!(plain, "Native host {}", host.unwrap_or("unsupported")).unwrap();
            writeln!(plain, "Native targets {}", supported.join(", ")).unwrap();
            plain
        }
        _ => return Err((2, format!("usage: {usage}"))),
    };
    write_stdout(&output, "version")?;
    Ok(0)
}
