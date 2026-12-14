//! Source-only formatter. Parse and verify the entire replacement before writing.
mod layout;
use super::{render, write_stdout, Failure};
use nova_diagnostics::RenderFormat;
use nova_source::SourceDatabase;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn execute(args: &[OsString], usage: &str) -> Result<u8, Failure> {
    let invalid = || (2, format!("usage: {usage}"));
    let mut check = false;
    let mut paths = vec![];
    for arg in args {
        if arg == "--check" && !check {
            check = true;
        } else if arg == "-"
            || (Path::new(arg).extension() == Some("nova".as_ref())
                && !arg.to_string_lossy().starts_with('-'))
        {
            paths.push(Path::new(arg));
        } else {
            return Err(invalid());
        }
    }
    if paths.is_empty() || (paths.len() > 1 && paths.contains(&Path::new("-"))) {
        return Err(invalid());
    }
    let mut changed = false;
    let mut updates = Vec::new();
    let mut budget = nova_driver::SourceBudget::default();
    let mut seen = std::collections::BTreeSet::new();
    for path in paths {
        let stdin = path == Path::new("-");
        let input = if stdin {
            let mut bytes = Vec::new();
            std::io::stdin()
                .take(nova_driver::MAX_SOURCE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| (1, format!("stdin: {e}")))?;
            if bytes.len() > nova_driver::MAX_SOURCE_BYTES {
                return Err((
                    1,
                    format!(
                        "N8901: stdin exceeds {} bytes",
                        nova_driver::MAX_SOURCE_BYTES
                    ),
                ));
            }
            String::from_utf8(bytes).map_err(|e| (1, format!("stdin: {e}")))?
        } else {
            let metadata =
                fs::symlink_metadata(path).map_err(|e| (1, format!("{}: {e}", path.display())))?;
            if !metadata.is_file() {
                return Err((
                    3,
                    format!("{}: expected a regular source file", path.display()),
                ));
            }
            let key = path.canonicalize().map_err(|e| (1, e.to_string()))?;
            if !seen.insert(key) {
                continue;
            }
            budget.read(path).map_err(|e| (1, e.to_string()))?
        };
        let output = format_source(path, &input)?;
        if check {
            if output != input {
                changed = true;
                let index = input
                    .split_inclusive('\n')
                    .zip(output.split_inclusive('\n'))
                    .take_while(|(a, b)| a == b)
                    .count();
                eprintln!("{}:{}: formatting differs", path.display(), index + 1);
                if let Some(old) = input.lines().nth(index) {
                    eprintln!("- {old}");
                }
                if let Some(new) = output.lines().nth(index) {
                    eprintln!("+ {new}");
                }
            }
        } else if stdin {
            write_stdout(&output, "formatted source")?;
        } else if output != input {
            updates.push((path, input, output));
        }
    }
    // Reject known conflicts across the whole batch before the first write.
    for (path, input, _) in &updates {
        verify_original(path, input).map_err(|e| (3, format!("{}: {e}", path.display())))?;
    }
    for (path, input, output) in updates {
        replace(path, &input, &output).map_err(|e| (3, format!("{}: {e}", path.display())))?;
    }
    Ok(u8::from(changed))
}

pub(super) fn format_source(path: &Path, text: &str) -> Result<String, Failure> {
    let original = document(path, text)?;
    let output = layout::print(&original.atoms);
    if text == output {
        return Ok(output);
    }
    let invalid = || {
        (
            101,
            format!("formatter could not preserve syntax in {}", path.display()),
        )
    };
    let formatted = document(path, &output).map_err(|_| invalid())?;
    if !original.equivalent(&formatted) || layout::print(&formatted.atoms) != output {
        return Err(invalid());
    }
    Ok(output)
}

fn document<'a>(path: &Path, text: &'a str) -> Result<layout::Document<'a>, Failure> {
    let mut db = SourceDatabase::default();
    let file = db
        .add(path, text.to_owned())
        .map_err(|e| (101, e.to_string()))?;
    let lexed = nova_lexer::lex(&db, file).map_err(|e| (101, e.to_string()))?;
    if lexed.has_errors() {
        return Err((1, render(&db, &lexed.diagnostics, RenderFormat::Plain)?));
    }
    let normalized = nova_lexer::normalize_ends(&lexed.tokens);
    let parsed = nova_parser::parse(&db, file, &normalized).map_err(|e| (101, e.to_string()))?;
    if parsed.has_errors() || !parsed.synthetic_tokens.is_empty() {
        return Err((1, render(&db, &parsed.diagnostics, RenderFormat::Plain)?));
    }
    Ok(layout::Document::new(
        text,
        &lexed.tokens,
        &normalized,
        &parsed,
    ))
}

fn verify_original(path: &Path, original: &str) -> std::io::Result<()> {
    let changed = || std::io::Error::other("source changed during formatting");
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() != original.len() as u64 {
        return Err(changed());
    }
    if meta.permissions().readonly() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "expected a writable regular file",
        ));
    }
    let mut file = File::open(path)?;
    let mut buffer = [0; 8192];
    for chunk in original.as_bytes().chunks(buffer.len()) {
        file.read_exact(&mut buffer[..chunk.len()])?;
        if &buffer[..chunk.len()] != chunk {
            return Err(changed());
        }
    }
    if file.read(&mut buffer[..1])? != 0 {
        return Err(changed());
    }
    Ok(())
}

pub(super) fn replace(path: &Path, original: &str, output: &str) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "expected a writable regular file",
        ));
    }
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let stage = path.with_file_name(format!(
        ".nova-fmt-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&stage)?;
    let result = file
        .write_all(output.as_bytes())
        .and_then(|_| file.set_permissions(meta.permissions()))
        .and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| {
        verify_original(path, original)?;
        fs::rename(&stage, path)
    });
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    }
    result
}

#[cfg(test)]
#[test]
fn fmt_round_trips_repository_examples_without_writing() {
    let mut pending = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")];
    let mut count = 0;
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir()
                && !matches!(
                    entry.file_name().to_str(),
                    Some("target" | ".nova-cache" | ".git")
                )
            {
                pending.push(path);
            } else if kind.is_file() && path.extension() == Some("nova".as_ref()) {
                let input = fs::read_to_string(&path).unwrap();
                let output = format_source(&path, &input)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                assert_eq!(
                    format_source(&path, &output).unwrap(),
                    output,
                    "{}",
                    path.display()
                );
                count += 1;
            }
        }
    }
    assert!(count >= 50);
}
