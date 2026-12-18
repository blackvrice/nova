//! A bounded, opt-in object cache. The caller explicitly supplies a trusted
//! directory. Hashes detect corruption, not a malicious writer with access to it.
use super::{sha256::Sha256, PackageIdentity};
use nova_diagnostics::json_string as quote;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_OBJECT: usize = 16 * 1024 * 1024;
const MAX_METADATA: usize = 1024 * 1024;

pub fn hash(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(bytes);
    digest.finish()
}

fn identity(package: &PackageIdentity) -> String {
    format!(
        r#"{{"name":{},"version":{},"source":{},"source_fingerprint":{}}}"#,
        quote(&package.name),
        quote(&package.version),
        quote(&package.source),
        quote(&package.checksum)
    )
}

pub struct Inputs<'a> {
    pub compiler: &'a str,
    pub compiler_build: &'a str,
    pub runtime_abi: u32,
    pub runtime: &'a [u8],
    pub target: &'a str,
    pub target_name: &'a str,
    pub profile: &'a str,
    pub options: &'a str,
    pub llvm_ir: &'a [u8],
    pub toolchain: &'a str,
    pub root: &'a str,
    pub packages: &'a [PackageIdentity],
    /// Native symbol and its lowered ABI signature, including parameter extensions.
    pub exports: Vec<(String, String)>,
}

pub struct Artifact {
    prefix: String,
    key: String,
}

impl Artifact {
    pub fn new(mut inputs: Inputs<'_>) -> Option<Self> {
        if inputs.compiler_build.len() != 64
            || !inputs
                .compiler_build
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return None;
        }
        let root = inputs.packages.iter().find(|p| p.name == inputs.root)?;
        let mut dependencies: Vec<_> = inputs
            .packages
            .iter()
            .filter(|p| p.name != inputs.root)
            .collect();
        dependencies.sort_by_key(|p| &p.name);
        let dependencies = dependencies
            .into_iter()
            .map(identity)
            .collect::<Vec<_>>()
            .join(",");
        inputs.exports.sort();
        let exports = inputs.exports.iter().map(|(symbol,signature)| {
            let layout = hash(format!("{}\0{signature}", inputs.target).as_bytes());
            format!(r#"{{"symbol":{},"visibility":"public","abi":"C","signature":{},"layout_abi_hash":"{layout}"}}"#,quote(symbol),quote(signature))
        }).collect::<Vec<_>>().join(",");
        let prefix = format!(
            concat!(
                r#"{{"schema_version":1,"kind":"native-object","compiler_version":{},"compiler_build":"{}","language_version":"0.1","#,
                r#""runtime_abi":{},"runtime_hash":"{}","target":{},"target_name":{},"profile":{},"#,
                r#""semantic_options_hash":"{}","ir_hash":"{}","toolchain_hash":"{}","#,
                r#""package_identity":{},"dependencies":[{}],"exports":[{}]"#
            ),
            quote(inputs.compiler),
            inputs.compiler_build,
            inputs.runtime_abi,
            hash(inputs.runtime),
            quote(inputs.target),
            quote(inputs.target_name),
            quote(inputs.profile),
            hash(inputs.options.as_bytes()),
            hash(inputs.llvm_ir),
            hash(inputs.toolchain.as_bytes()),
            identity(root),
            dependencies,
            exports
        );
        if prefix.len() + 256 > MAX_METADATA {
            return None;
        }
        let key = hash(prefix.as_bytes());
        Some(Self { prefix, key })
    }

    pub fn metadata(&self, object: &[u8]) -> String {
        format!(
            "{},\"cache_key\":\"{}\",\"object_checksum\":\"{}\"}}\n",
            self.prefix,
            self.key,
            hash(object)
        )
    }

    pub fn slot(&self, trusted: &Path) -> Option<Slot<'_>> {
        self.select_slot(trusted, true)
    }

    pub fn existing_slot(&self, trusted: &Path) -> Option<Slot<'_>> {
        self.select_slot(trusted, false)
    }

    fn select_slot(&self, trusted: &Path, create: bool) -> Option<Slot<'_>> {
        #[cfg(windows)]
        let _parents = guard_directories(trusted)?;
        if !cache_directory_allowed(trusted) {
            return None;
        }
        let directory = trusted.join("nova-objects-v1");
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let root = pinned::open_root(trusted)?;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let dir = &pinned::path(&root).join("nova-objects-v1");
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        let dir = &directory;
        if create {
            #[cfg(unix)]
            let created = std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700)
                .create(dir);
            #[cfg(not(unix))]
            let created = fs::create_dir(dir);
            match created {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(_) => return None,
            }
        }
        let meta = fs::symlink_metadata(dir).ok()?;
        if !meta.is_dir() || !cache_permissions_allowed(&meta) {
            return None;
        }
        // Direct-mapped cache. The first byte selects one of 256 bounded
        // slots, but acceptance always checks the complete key and metadata.
        let path = directory.join(format!("{}.record", &self.key[..2]));
        Some(Slot {
            artifact: self,
            path,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            directory: pinned::open_directory(dir)?,
        })
    }
}

// Linux x86-64 open(2) flags. Keep each parent alive while resolving the
// next component. The procfs alias follows our descriptor, not a path that
// can be redirected between a permission check and create/open/rename.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod pinned {
    use super::*;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    const O_PATH: i32 = 0o10000000;
    const O_DIRECTORY: i32 = 0o200000;
    pub(super) const O_NOFOLLOW: i32 = 0o400000;
    pub(super) const O_NONBLOCK: i32 = 0o4000;

    pub(super) fn path(file: &File) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
    }

    fn open(path: &Path) -> Option<File> {
        File::options()
            .read(true)
            .custom_flags(O_PATH | O_DIRECTORY | O_NOFOLLOW)
            .open(path)
            .ok()
    }

    pub(super) fn open_directory(path: &Path) -> Option<File> {
        let file = open(path)?;
        cache_permissions_allowed(&file.metadata().ok()?).then_some(file)
    }

    pub(super) fn open_root(root: &Path) -> Option<File> {
        let mut current = open(Path::new("/"))?;
        for part in root.components() {
            match part {
                std::path::Component::RootDir => continue,
                std::path::Component::Normal(name) => current = open(&path(&current).join(name))?,
                _ => return None,
            }
        }
        cache_permissions_allowed(&current.metadata().ok()?).then_some(current)
    }
}

// Keep the handles alive through the filesystem operation. Excluding
// FILE_SHARE_DELETE prevents ordinary rename/delete while a component is
// in use. Do not follow a junction even when opening the guard itself.
#[cfg(windows)]
fn guard_directories(path: &Path) -> Option<Vec<File>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Component;
    const FILE_LIST_DIRECTORY: u32 = 1;
    const SHARE_READ_WRITE: u32 = 3;
    const BACKUP_SEMANTICS: u32 = 0x02000000;
    const OPEN_REPARSE_POINT: u32 = 0x00200000;
    if !path.is_absolute() {
        return None;
    }
    let mut guards = Vec::new();
    let mut current = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            return None;
        }
        current.push(component);
        if matches!(component, Component::Normal(_)) {
            let file = File::options()
                .access_mode(FILE_LIST_DIRECTORY)
                .share_mode(SHARE_READ_WRITE)
                .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
                .open(&current)
                .ok()?;
            let meta = file.metadata().ok()?;
            if !meta.is_dir() || super::is_link(&meta) {
                return None;
            }
            guards.push(file);
        }
    }
    Some(guards)
}

#[cfg(all(test, windows))]
#[test]
fn directory_guards_block_renames_until_the_operation_finishes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/object-cache-tests")
        .join(format!(
            "guards-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
    let parent = root.join("parent");
    let leaf = parent.join("cache");
    fs::create_dir_all(&leaf).unwrap();
    let moved = root.join("moved");
    let guards = guard_directories(&leaf.canonicalize().unwrap()).unwrap();
    for path in [&leaf, &parent] {
        let error = fs::rename(path, &moved).unwrap_err();
        assert!(matches!(error.raw_os_error(), Some(5 | 32)), "{error}");
    }
    drop(guards);
    for path in [&leaf, &parent] {
        fs::rename(path, &moved).unwrap();
        fs::rename(&moved, path).unwrap();
    }
}

// Walk from the root so a redirected ancestor is rejected before we inspect
// its children. The caller must still control the tree during each operation.
fn cache_directory_allowed(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        use std::path::Component;
        if component == Component::ParentDir {
            return false;
        }
        current.push(component);
        if matches!(component, Component::Normal(_)) {
            let Ok(meta) = fs::symlink_metadata(&current) else {
                return false;
            };
            if !meta.is_dir() || super::is_link(&meta) {
                return false;
            }
        }
    }
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && cache_permissions_allowed(&meta))
}

// This is an additional guard, not authentication of the cache owner.
fn cache_permissions_allowed(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::mode(meta) & 0o022 != 0 {
        return false;
    }
    !super::is_link(meta)
}

pub struct Slot<'a> {
    artifact: &'a Artifact,
    path: PathBuf,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    directory: File,
}

impl Slot<'_> {
    fn record_path(&self) -> Option<PathBuf> {
        let directory = self.path.parent()?;
        if !cache_directory_allowed(directory.parent()?) {
            return None;
        }
        let meta = fs::symlink_metadata(directory).ok()?;
        if !meta.is_dir() || !cache_permissions_allowed(&meta) {
            return None;
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            use std::os::unix::fs::MetadataExt;
            let held = self.directory.metadata().ok()?;
            if (held.dev(), held.ino()) != (meta.dev(), meta.ino())
                || !cache_permissions_allowed(&held)
            {
                return None;
            }
            Some(pinned::path(&self.directory).join(self.path.file_name()?))
        }
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        Some(self.path.clone())
    }

    pub fn read(&self) -> Option<Vec<u8>> {
        self.read_record(None)
    }

    /// Require an independently supplied digest of the complete metadata
    /// file, including the object checksum and trailing newline.
    pub fn read_pinned(&self, metadata_sha256: &str) -> Option<Vec<u8>> {
        if metadata_sha256.len() != 64 || !metadata_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.read_record(Some(metadata_sha256))
    }

    fn read_record(&self, pin: Option<&str>) -> Option<Vec<u8>> {
        #[cfg(windows)]
        let _parents = guard_directories(self.path.parent()?)?;
        let path = self.record_path()?;
        let meta = fs::symlink_metadata(&path).ok()?;
        let limit = (MAX_OBJECT + MAX_METADATA) as u64;
        if !meta.is_file() || !cache_permissions_allowed(&meta) || meta.len() > limit {
            return None;
        }
        let mut options = File::options();
        options.read(true);
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        std::os::unix::fs::OpenOptionsExt::custom_flags(
            &mut options,
            pinned::O_NOFOLLOW | pinned::O_NONBLOCK,
        );
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, 0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
        let file = options.open(path).ok()?;
        #[cfg(windows)]
        drop(_parents);
        let opened = file.metadata().ok()?;
        // Concurrent publication may unlink an already opened record. No
        // legitimate publisher creates another hard link to the same file.
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::nlink(&opened) > 1 {
            return None;
        }
        if !opened.is_file() || !cache_permissions_allowed(&opened) || opened.len() > limit {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes).ok()?;
        let end = bytes.iter().take(MAX_METADATA).position(|&b| b == b'\n')? + 1;
        if pin.is_some_and(|expected| !expected.eq_ignore_ascii_case(&hash(&bytes[..end]))) {
            return None;
        }
        let object = &bytes[end..];
        // Recreate the exact expected schema from known inputs. Never use
        // cached paths, sizes, identifiers or options to drive the compiler.
        if object.is_empty()
            || object.len() > MAX_OBJECT
            || &bytes[..end] != self.artifact.metadata(object).as_bytes()
        {
            return None;
        }
        Some(object.to_vec())
    }

    pub fn publish(&self, object: &[u8]) -> std::io::Result<()> {
        #[cfg(windows)]
        let _parents = self
            .path
            .parent()
            .and_then(guard_directories)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cannot guard cache directory",
                )
            })?;
        let Some(path) = self.record_path() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "cache directory changed",
            ));
        };
        if object.is_empty() || object.len() > MAX_OBJECT {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid object size",
            ));
        }
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let stage = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&stage)?;
        let result = file
            .write_all(self.artifact.metadata(object).as_bytes())
            .and_then(|_| file.write_all(object))
            .and_then(|_| file.sync_all());
        drop(file);
        if let Err(error) = result.and_then(|_| replace_record(&stage, &path)) {
            let _ = fs::remove_file(&stage);
            return Err(error);
        }
        Ok(())
    }
}

fn replace_record(stage: &Path, destination: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    for delay in [1, 2, 4, 8, 16, 32] {
        match fs::rename(stage, destination) {
            // A concurrent reader or replacement can temporarily block the rename.
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    fs::rename(stage, destination)
}
