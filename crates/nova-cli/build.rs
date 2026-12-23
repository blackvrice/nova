//! Fingerprint compiler sources without requiring a Git checkout.
#[path = "../nova-driver/src/package/sha256.rs"]
mod sha256;

use sha256::Sha256;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

fn gather(dir: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            // Native runs can leave generated runtime Rust beside a crate.
            if entry.file_name() == "target" && dir.join("Cargo.toml").is_file() {
                continue;
            }
            gather(&path, output)?;
        } else if matches!(
            path.extension().and_then(|suffix| suffix.to_str()),
            Some("rs" | "toml")
        ) || path
            .file_name()
            .is_some_and(|name| name == ".cargo-checksum.json")
        {
            output.push(path);
        }
    }
    Ok(())
}

fn field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Reserve enough stack for the parser to reach its 128-level diagnostic
    // in unoptimized Windows builds. Only the CLI binary needs this reserve.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        match env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg-bin=nova=/STACK:8388608"),
            Ok("gnu") => println!("cargo:rustc-link-arg-bin=nova=-Wl,--stack,8388608"),
            _ => {}
        }
    }
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
        .join("../..");
    // The installed compiler emits a standalone Rust runtime for rustc.
    let runtime = root.join("crates/nova-cli/runtime");
    let data = fs::read_to_string(runtime.join("grapheme_data.rs"))?;
    let module = fs::read_to_string(runtime.join("grapheme.rs"))?
        .replace("include!(\"grapheme_data.rs\");", &data);
    let map = fs::read_to_string(runtime.join("map.rs"))?;
    let source = fs::read_to_string(runtime.join("stage_a.rs"))?
        .replace("mod map;", &format!("mod map {{\n{map}\n}}"))
        .replace("mod grapheme;", &format!("mod grapheme {{\n{module}\n}}"));
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("runtime.rs"),
        source,
    )?;
    let mut inputs = vec![
        root.join("Cargo.toml"),
        root.join("Cargo.lock"),
        root.join(".cargo/config.toml"),
    ];
    for dir in [root.join("crates"), root.join("vendor")] {
        println!("cargo:rerun-if-changed={}", dir.display());
        gather(&dir, &mut inputs)?;
    }
    let mut inputs = inputs
        .into_iter()
        .map(|path| {
            let key = path
                .strip_prefix(&root)
                .expect("workspace source")
                .to_str()
                .expect("portable workspace path")
                .replace('\\', "/");
            (key, path)
        })
        .collect::<Vec<_>>();
    inputs.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    let mut identity = Sha256::new();
    field(&mut identity, b"nova-compiler-build-v1");
    for (key, path) in inputs {
        println!("cargo:rerun-if-changed={}", path.display());
        field(&mut identity, key.as_bytes());
        let bytes = fs::read(path)?;
        field(&mut identity, &bytes);
    }
    // Snapshot the portable prefix before adding target-specific build inputs.
    println!(
        "cargo:rustc-env=NOVA_SOURCE_DIGEST={}",
        identity.clone().finish()
    );
    for key in ["TARGET", "PROFILE", "CARGO_ENCODED_RUSTFLAGS"] {
        field(&mut identity, key.as_bytes());
        field(&mut identity, env::var(key).unwrap_or_default().as_bytes());
    }
    let version = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .arg("-vV")
        .output()?;
    if !version.status.success() {
        return Err(io::Error::other("could not identify the Rust compiler").into());
    }
    field(&mut identity, &version.stdout);
    println!("cargo:rustc-env=NOVA_COMPILER_BUILD={}", identity.finish());
    Ok(())
}
