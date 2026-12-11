//! Pinned Git sources. Only the manifest and Nova sources are materialized.
//! A reader never invokes Git on a repository supplied by the project cache.
mod objects;

use super::{lock, sha256::Sha256, Dependency, Manifest};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn validate(repository: &str, revision: &str) -> Result<(), String> {
    if revision.len() != 40
        || !revision.bytes().all(|b| b.is_ascii_hexdigit())
        || revision.bytes().all(|b| b == b'0')
    {
        return Err("expected a full 40-hex Git commit ID".into());
    }
    let valid = if let Some(remote) = repository.strip_prefix("https://") {
        remote.split_once('/').is_some_and(|(host, path)| {
            host.contains('.')
                && host.split('.').all(|label| {
                    !label.is_empty()
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                })
                && path.split('/').all(|part| {
                    !matches!(part, "" | "." | "..")
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-._~".contains(&c))
                })
        })
    } else {
        (repository.starts_with("./") || repository.starts_with("../"))
            && super::relative(repository, true)
            && !repository.contains('#')
    };
    if !valid || repository.len() > 2048 {
        return Err(
            "expected an HTTPS Git URL without credentials or a relative Git directory".into(),
        );
    }
    Ok(())
}

fn digest(data: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(data);
    hash.finish()
}

fn unique() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = format!(
        "{}-{}-{:?}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
        std::time::SystemTime::now()
    );
    digest(id.as_bytes())[..24].to_owned()
}

fn directory(path: &Path, create: bool) -> Result<(), String> {
    if create {
        match fs::create_dir(path) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(format!("cannot create Git cache: {e}")),
        }
    }
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Git cache unavailable: {e}"))?;
    if !meta.is_dir() || super::is_link(&meta) {
        return Err("invalid Git cache directory".into());
    }
    Ok(())
}

pub(super) struct Source<'a> {
    pub identity: String,
    root: &'a Path,
    local: Option<PathBuf>,
    repository: &'a str,
    revision: &'a str,
}

impl<'a> Source<'a> {
    pub fn new(
        root: &'a Path,
        owner: &Path,
        repository: &'a str,
        revision: &'a str,
    ) -> Result<Self, String> {
        validate(repository, revision)?;
        let mut local = None;
        let location = if repository.starts_with("https://") {
            repository.to_owned()
        } else {
            let mut path = owner.to_owned();
            for part in Path::new(repository).components() {
                match part {
                    Component::ParentDir if path.pop() => (),
                    Component::CurDir => (),
                    Component::Normal(name) => path.push(name),
                    _ => return Err("invalid Git repository path".into()),
                }
            }
            let label = lock::source(root, &path)?;
            local = Some(path);
            label
        };
        Ok(Self {
            identity: format!("git+{location}#{revision}"),
            root,
            local,
            repository,
            revision,
        })
    }

    pub fn resolve(&self, offline: bool) -> Result<Manifest, String> {
        let mut cache = self.root.to_owned();
        for name in [".nova-cache", "git-v1", &digest(self.identity.as_bytes())] {
            cache.push(name);
            directory(&cache, !offline).map_err(|e| {
                if offline {
                    format!("offline Git cache miss for {}: {e}", self.identity)
                } else {
                    e
                }
            })?;
        }
        match read_cache(&cache, &self.identity) {
            Ok(manifest) => return Ok(manifest),
            Err(error) if offline => {
                return Err(format!(
                    "offline Git cache miss for {}: {error}",
                    self.identity
                ))
            }
            Err(_) => (),
        }

        // Each publisher owns a new directory. The pointer becomes visible only
        // after all files and their digest have been checked and synced.
        let generation = unique();
        let tree = cache.join(&generation);
        fs::create_dir(&tree).map_err(|e| e.to_string())?;
        let result = (|| {
            objects::extract(self, &tree)?;
            let manifest = read_tree(&tree)?;
            let checksum = cache_checksum(&manifest, &self.identity)?;
            let marker = cache.join(format!("{generation}.tmp"));
            let mut file = File::create_new(&marker).map_err(|e| e.to_string())?;
            let write = writeln!(file, "{generation} {checksum}").and_then(|_| file.sync_all());
            drop(file);
            if let Err(e) = write.and_then(|_| fs::rename(&marker, cache.join("current"))) {
                let _ = fs::remove_file(&marker);
                return Err(format!("cannot publish Git cache: {e}"));
            }
            Ok(manifest)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&tree);
        }
        result
    }
}

fn read_tree(tree: &Path) -> Result<Manifest, String> {
    let manifest = Manifest::read(&tree.join("nova.toml"))?;
    if !manifest.dependencies.values().all(|dep| matches!(dep, Dependency::Git { repository, .. } if repository.starts_with("https://"))) {
        return Err("Git packages may depend only on pinned HTTPS Git sources".into());
    }
    Ok(manifest)
}

fn cache_checksum(manifest: &Manifest, identity: &str) -> Result<String, String> {
    Ok(digest(
        format!("{identity}\0{}", manifest.source_digest()?).as_bytes(),
    ))
}

fn read_cache(cache: &Path, identity: &str) -> Result<Manifest, String> {
    let marker = cache.join("current");
    let meta = fs::symlink_metadata(&marker).map_err(|e| e.to_string())?;
    if !meta.is_file() || super::is_link(&meta) || meta.len() != 90 {
        return Err("invalid Git cache marker".into());
    }
    let mut text = String::new();
    File::open(marker)
        .and_then(|f| f.take(91).read_to_string(&mut text))
        .map_err(|e| e.to_string())?;
    let (generation, checksum) = text
        .strip_suffix('\n')
        .and_then(|s| s.split_once(' '))
        .ok_or("invalid Git cache marker")?;
    if generation.len() != 24
        || !generation.bytes().all(|c| c.is_ascii_hexdigit())
        || checksum.len() != 64
    {
        return Err("invalid Git cache generation".into());
    }
    let tree = cache.join(generation);
    directory(&tree, false)?;
    let manifest = read_tree(&tree)?;
    if cache_checksum(&manifest, identity)? != checksum {
        return Err("Git source checksum mismatch".into());
    }
    Ok(manifest)
}
