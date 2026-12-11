//! Read blobs by ID, never run checkout filters, hooks, build scripts or submodules.
use super::Source;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TREE_LIMIT: usize = 8 * 1024 * 1024;
const BYTE_LIMIT: usize = 64 * 1024 * 1024;

// Git for Windows normalizes the verbatim prefix into an invalid //?/ path.
// Convert only canonical drive and UNC paths before passing them to Git.
#[cfg(windows)]
fn git_path(path: PathBuf) -> PathBuf {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path;
    };
    let mut base = match prefix.kind() {
        Prefix::VerbatimDisk(letter) => PathBuf::from(format!("{}:\\", char::from(letter))),
        Prefix::VerbatimUNC(server, share) => PathBuf::from(r"\\").join(server).join(share),
        _ => return path,
    };
    if !matches!(parts.next(), Some(Component::RootDir)) {
        return path;
    }
    base.push(parts.as_path());
    base
}

struct Git {
    scratch: PathBuf,
    objects: Option<PathBuf>,
}

impl Drop for Git {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.scratch);
    }
}

impl Git {
    fn open(source: &Source<'_>) -> Result<Self, String> {
        let scratch = std::env::temp_dir().join(format!("nova-git-{}", super::unique()));
        fs::create_dir(&scratch).map_err(|e| e.to_string())?;
        let mut git = Self {
            scratch,
            objects: None,
        };
        git.run(&["init", "--bare", "--quiet", "--template=", "."], 4096)?;
        if let Some(local) = &source.local {
            // Ignore repository config, refs and the working tree. A relative
            // source supplies only the object database for the requested ID.
            let dir = local.join(".git");
            super::directory(&dir, false)?;
            let objects = dir.join("objects");
            super::directory(&objects, false)?;
            #[cfg(windows)]
            let objects = git_path(objects);
            git.objects = Some(objects);
        } else {
            git.run(
                &[
                    "-c",
                    "protocol.allow=never",
                    "-c",
                    "protocol.https.allow=always",
                    "-c",
                    "http.followRedirects=false",
                    "-c",
                    "http.version=HTTP/1.1",
                    "-c",
                    "http.lowSpeedLimit=1",
                    "-c",
                    "http.lowSpeedTime=30",
                    "-c",
                    "fetch.fsckObjects=true",
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    "--no-recurse-submodules",
                    "--depth=1",
                    "--",
                    source.repository,
                    source.revision,
                ],
                4096,
            )?;
        }
        if git.run(&["cat-file", "-t", source.revision], 32)? != b"commit\n" {
            return Err("Git revision must identify a commit".into());
        }
        Ok(git)
    }

    fn run(&self, args: &[&str], limit: usize) -> Result<Vec<u8>, String> {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                command.env_remove(name);
            }
        }
        if let Some(objects) = &self.objects {
            command.env("GIT_OBJECT_DIRECTORY", objects);
        }
        let mut child = command
            .current_dir(&self.scratch)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.scratch.join("no-global-config"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_NO_LAZY_FETCH", "1")
            .args(["-c", "core.longpaths=true"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start Git: {e}"))?;
        let mut data = Vec::new();
        let result = child
            .stdout
            .take()
            .unwrap()
            .take(limit as u64 + 1)
            .read_to_end(&mut data);
        if result.is_err() || data.len() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cannot read Git output within size limit".into());
        }
        if !child.wait().map_err(|e| e.to_string())?.success() {
            return Err(format!(
                "Git {} failed for pinned source",
                if args[0] == "-c" { "fetch" } else { args[0] }
            ));
        }
        Ok(data)
    }
}

fn safe_path(path: &str) -> bool {
    path.len() <= 1024
        && path.split('/').count() <= 64
        && super::super::relative(path, false)
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| {
            let base = part
                .split('.')
                .next()
                .unwrap()
                .trim_end()
                .to_ascii_uppercase();
            !matches!(
                base.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            ) && !((base.starts_with("COM") || base.starts_with("LPT"))
                && base.chars().count() == 4)
                && !part.eq_ignore_ascii_case(".git")
        })
}

pub(super) fn extract(source: &Source<'_>, destination: &Path) -> Result<(), String> {
    let git = Git::open(source).map_err(|e| format!("{}: {e}", source.identity))?;
    let listing = git.run(
        &["ls-tree", "-rz", "--full-tree", source.revision],
        TREE_LIMIT,
    )?;
    if !listing
        .split(|b| *b == 0)
        .any(|row| row.ends_with(b"\tnova.toml"))
    {
        return Err("pinned Git commit has no root nova.toml".into());
    }
    let mut names = BTreeSet::new();
    let mut remaining = BYTE_LIMIT;
    for row in listing.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        let row = std::str::from_utf8(row).map_err(|_| "expected UTF-8 Git path")?;
        let (meta, path) = row.split_once('\t').ok_or("invalid Git tree entry")?;
        let id = meta
            .strip_prefix("100644 blob ")
            .or_else(|| meta.strip_prefix("100755 blob "))
            .ok_or("Git sources cannot contain symlinks or submodules")?;
        if !safe_path(path) || id.len() != 40 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid Git source path or blob ID".into());
        }
        if (path != "nova.toml" && !path.ends_with(".nova"))
            || path.split('/').any(super::super::excluded_directory)
        {
            continue;
        }
        if names.len() >= 1024 || !names.insert(path.to_lowercase()) {
            return Err("Git source file count limit or case collision".into());
        }
        let limit = if path == "nova.toml" {
            remaining.min(super::super::MAX_MANIFEST as usize)
        } else {
            remaining
        };
        let bytes = git.run(&["cat-file", "blob", id], limit)?;
        remaining -= bytes.len();
        let output = destination.join(path);
        fs::create_dir_all(output.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut file = File::create_new(&output).map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn git_extraction_rejects_escape_and_device_names() {
        for path in [
            "../x.nova",
            "src/../x.nova",
            "/x.nova",
            "a\\b.nova",
            ".git/config",
            "C:/x.nova",
            "x:fork.nova",
            "NUL.nova",
            "x/COM1.nova",
            "src./a.nova",
        ] {
            assert!(!super::safe_path(path), "{path}");
        }
        assert!(super::safe_path("src/연산.nova"));
    }
}
