//! Package discovery is separate from source parsing and tool invocation.
pub mod artifact;
mod git;
mod graph;
mod lock;
mod output;
mod parse;
pub use graph::Graph;
pub use lock::PackageIdentity;
pub use parse::dependency_comment;
mod sha256;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_MANIFEST: u64 = 1024 * 1024;

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Junctions and other reparse points can also redirect directory walks.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}

pub(super) fn excluded_directory(name: &str) -> bool {
    [".git", "target", ".nova-cache"]
        .iter()
        .any(|excluded| name.eq_ignore_ascii_case(excluded))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Bin,
    Lib,
    Test,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub name: String,
    pub kind: Kind,
    pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Profile {
    pub optimize: bool,
    pub debug_info: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dependency {
    Path(PathBuf),
    Git {
        repository: String,
        revision: String,
    },
}

#[derive(Debug)]
pub struct Manifest {
    pub edition_02: bool,
    pub root: PathBuf,
    pub path: PathBuf,
    pub name: String,
    pub version: String,
    pub targets: Vec<Target>,
    pub dependencies: BTreeMap<String, Dependency>,
    pub debug: Profile,
    pub release: Profile,
}

pub fn valid_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

fn number(value: &str) -> bool {
    !value.is_empty()
        && (value == "0" || !value.starts_with('0'))
        && value.bytes().all(|b| b.is_ascii_digit())
}

fn version(value: &str) -> bool {
    let identifiers = |value: &str, pre: bool| {
        value.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && (!pre || !part.bytes().all(|b| b.is_ascii_digit()) || number(part))
        })
    };
    let value = match value.split_once('+') {
        Some((version, build)) if identifiers(build, false) => version,
        Some(_) => return false,
        None => value,
    };
    let core = match value.split_once('-') {
        Some((core, pre)) if identifiers(pre, true) => core,
        Some(_) => return false,
        None => value,
    };
    core.split('.').count() == 3 && core.split('.').all(number)
}

fn relative(path: &str, dependency: bool) -> bool {
    !path.contains([':', '\\'])
        && path.split('/').all(|part| {
            dependency && matches!(part, "." | "..")
                || (!part.is_empty()
                    && !part.ends_with(['.', ' '])
                    && !part.contains(['<', '>', '"', '|', '?', '*']))
        })
}

fn field<'a>(map: &'a parse::Fields, key: &str) -> Result<&'a str, String> {
    map.get(key)
        .map(String::as_str)
        .ok_or_else(|| format!("missing key {key}"))
}

impl Manifest {
    pub fn read(path: &Path) -> Result<Self, String> {
        Self::read_with_source(path)
            .map(|(manifest, _)| manifest)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn read_with_source(path: &Path) -> Result<(Self, String), String> {
        let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !metadata.is_file() || is_link(&metadata) || metadata.len() > MAX_MANIFEST {
            return Err("expected a regular manifest of at most 1 MiB".into());
        }
        let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
        let root = path
            .parent()
            .ok_or("missing manifest directory")?
            .to_owned();
        let mut source = String::new();
        fs::File::open(&path)
            .map_err(|e| e.to_string())?
            .take(MAX_MANIFEST + 1)
            .read_to_string(&mut source)
            .map_err(|e| e.to_string())?;
        if source.len() as u64 > MAX_MANIFEST {
            return Err("manifest too large".into());
        }
        let manifest = Self::parse_at(path, root, &source)?;
        Ok((manifest, source))
    }
    pub fn with_source(&self, source: &str) -> Result<Self, String> {
        if source.len() as u64 > MAX_MANIFEST {
            return Err("manifest too large".into());
        }
        Self::parse_at(self.path.clone(), self.root.clone(), source)
    }
    fn parse_at(path: PathBuf, root: PathBuf, source: &str) -> Result<Self, String> {
        let parsed = parse::parse(source)?;
        let name = field(&parsed.package, "name")?;
        if !valid_name(name) {
            return Err(format!("invalid package name {name}"));
        }
        let ver = field(&parsed.package, "version")?;
        if !version(ver) {
            return Err(format!("invalid semantic version {ver}"));
        }
        let edition_02 = match field(&parsed.package, "edition")? {
            "0.1" => false,
            "0.2" => true,
            _ => return Err("unsupported edition (expected 0.1 or 0.2)".into()),
        };
        let mut names = BTreeSet::new();
        let mut paths = BTreeSet::new();
        let mut targets = Vec::new();
        for target in &parsed.targets {
            let name = field(target, "name")?;
            if !valid_name(name) || !names.insert(name) {
                return Err(format!("invalid or duplicate target name {name}"));
            }
            let kind = match field(target, "kind")? {
                "bin" => Kind::Bin,
                "lib" => Kind::Lib,
                "test" => Kind::Test,
                other => return Err(format!("unsupported target kind {other}")),
            };
            let path = field(target, "path")?;
            if !relative(path, false) || Path::new(path).extension() != Some("nova".as_ref()) {
                return Err(format!("invalid target path {path}"));
            }
            if !paths.insert(path.to_lowercase()) {
                return Err(format!("duplicate target path {path}"));
            }
            let mut full = root.clone();
            for segment in path.split('/') {
                full.push(segment);
                let meta = fs::symlink_metadata(&full).map_err(|e| format!("{path}: {e}"))?;
                if is_link(&meta) {
                    return Err(format!("symlink in target path {path}"));
                }
            }
            if !full.is_file()
                || !fs::canonicalize(&full)
                    .map_err(|e| e.to_string())?
                    .starts_with(&root)
            {
                return Err(format!(
                    "target outside package or not a regular file: {path}"
                ));
            }
            targets.push(Target {
                name: name.into(),
                kind,
                path: full,
            });
        }
        let dependencies = parsed.dependencies;
        let profile = |key: &str, default: bool| -> Result<Profile, String> {
            let fields = parsed.profiles.get(key);
            let optimize = match fields.and_then(|f| f.get("opt-level")).map(String::as_str) {
                Some("0") => false,
                Some("2") => true,
                None => default,
                _ => return Err(format!("profile {key} requires opt-level \"0\" or \"2\"")),
            };
            Ok(Profile {
                optimize,
                debug_info: fields
                    .and_then(|f| f.get("debug-info"))
                    .is_some_and(|s| s == "true"),
            })
        };
        Ok(Self {
            root,
            path,
            name: name.into(),
            edition_02,
            version: ver.into(),
            targets,
            dependencies,
            debug: profile("debug", false)?,
            release: profile("release", true)?,
        })
    }

    pub fn select(&self, name: Option<&str>, binary: bool) -> Result<&Target, String> {
        let mut matching = self.targets.iter().filter(|t| {
            name.map_or(t.kind != Kind::Test, |name| name == t.name)
                && (!binary || t.kind == Kind::Bin)
        });
        let target = matching.next().ok_or_else(|| {
            format!(
                "no matching {}target in package {}",
                if binary { "binary " } else { "" },
                self.name
            )
        })?;
        if matching.next().is_some() {
            return Err("select a target with --package-target <name>".into());
        }
        Ok(target)
    }
}
