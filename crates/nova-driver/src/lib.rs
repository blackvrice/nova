//! P11 filesystem discovery. Compiler Core only receives immutable source/HIR.
mod cache;
pub mod package;
pub use cache::{CacheStats, SourceCache};
use nova_ast::NodeKind;
use nova_diagnostics::{Diagnostic, DiagnosticCode, Label, Severity};
use nova_hir::Module;
use nova_source::{FileId, SourceDatabase, Span};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

pub const MAX_MODULES: usize = 1024;
/// Shared input budget for one module discovery, including editor overlays.
pub const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
#[derive(Debug)]
pub struct Loaded {
    pub sources: SourceDatabase,
    pub module: Option<Module>,
    pub diagnostics: Vec<Diagnostic>,
}
#[derive(Debug)]
pub struct InputError {
    pub code: u16,
    pub message: String,
}
impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "N{:04}: {}", self.code, self.message)
    }
}
impl std::error::Error for InputError {}
fn input(message: impl std::fmt::Display) -> InputError {
    InputError {
        code: 8001,
        message: message.to_string(),
    }
}
fn internal(message: impl std::fmt::Display) -> InputError {
    InputError {
        code: 101,
        message: message.to_string(),
    }
}
struct File {
    package: Option<String>,
    import_targets: BTreeMap<String, String>,
    path: PathBuf,
    text: String,
    discovery_id: FileId,
    first_use: Option<Span>,
}
fn diagnostic(code: u16, span: Span, message: String, previous: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: DiagnosticCode::new(code).expect("stable module diagnostic"),
        severity: Severity::Error,
        primary: Label {
            span,
            message: message.clone(),
        },
        message,
        secondary: previous
            .into_iter()
            .map(|span| Label {
                span,
                message: "first declaration of this module path".into(),
            })
            .collect(),
        notes: vec![],
        suggestions: vec![],
    }
}
/// Read one UTF-8 source file without discovering its imports.
pub fn read_source(path: &Path) -> Result<String, InputError> {
    SourceBudget::default().read(path)
}

/// One cumulative byte allowance per source batch, independent of file count.
pub struct SourceBudget {
    remaining: usize,
}

impl Default for SourceBudget {
    fn default() -> Self {
        Self {
            remaining: MAX_SOURCE_BYTES,
        }
    }
}

impl SourceBudget {
    pub fn read(&mut self, path: &Path) -> Result<String, InputError> {
        read_bounded(path, None, &mut self.remaining)
    }
}

fn read_bounded(
    path: &Path,
    overlay: Option<&str>,
    remaining: &mut usize,
) -> Result<String, InputError> {
    read_open_source(path, overlay, remaining, None)
}

fn read_open_source(
    path: &Path,
    overlay: Option<&str>,
    remaining: &mut usize,
    opened: Option<std::fs::File>,
) -> Result<String, InputError> {
    use std::io::Read;
    let limit = || InputError {
        code: 8901,
        message: format!(
            "{}: source bundle exceeds {MAX_SOURCE_BYTES} bytes",
            path.display()
        ),
    };
    if let Some(text) = overlay {
        *remaining = remaining.checked_sub(text.len()).ok_or_else(limit)?;
        return Ok(text.to_owned());
    }
    let io_error = |e| input(format!("{}: {e}", path.display()));
    let file = match opened {
        Some(file) => file,
        None => std::fs::File::open(path).map_err(io_error)?,
    };
    if file.metadata().map_err(io_error)?.len() > *remaining as u64 {
        return Err(limit());
    }
    // Metadata can be stale. Read one extra byte to distinguish an exact fit
    // from growth during the read, without allocating from an untrusted size.
    let mut bytes = Vec::new();
    file.take(*remaining as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    *remaining = remaining.checked_sub(bytes.len()).ok_or_else(limit)?;
    String::from_utf8(bytes).map_err(|e| {
        input(format!(
            "{}: invalid UTF-8 at byte {}",
            path.display(),
            e.utf8_error().valid_up_to()
        ))
    })
}
#[test]
fn overlays_charge_utf8_bytes_before_copying() {
    let path = Path::new("unsaved.nova");
    let mut remaining = 4;
    assert_eq!(
        read_bounded(path, Some("한"), &mut remaining).unwrap(),
        "한"
    );
    assert_eq!(remaining, 1);
    assert_eq!(
        read_bounded(path, Some("글"), &mut remaining)
            .unwrap_err()
            .code,
        8901
    );
    assert_eq!(read_bounded(path, Some("x"), &mut remaining).unwrap(), "x");
    assert_eq!(remaining, 0);
    assert_eq!(read_bounded(path, Some(""), &mut remaining).unwrap(), "");
}

// Canonical paths detect junction/symlink aliases. File identity additionally
// detects hard links, which canonicalization deliberately leaves distinct.
#[cfg(windows)]
fn physical_identity(file: &std::fs::File) -> Result<(u64, u64), InputError> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct Information {
        attributes: u32,
        created: [u32; 2],
        accessed: [u32; 2],
        written: [u32; 2],
        volume: u32,
        size: [u32; 2],
        links: u32,
        index_high: u32,
        index_low: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(
            handle: *mut std::ffi::c_void,
            information: *mut Information,
        ) -> i32;
    }
    let mut information = Information::default();
    // SAFETY: live File owns the handle; the writable C-layout buffer has the
    // complete BY_HANDLE_FILE_INFORMATION layout and outlives the OS call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut information) } == 0 {
        return Err(input(std::io::Error::last_os_error()));
    }
    Ok((
        information.volume.into(),
        (u64::from(information.index_high) << 32) | u64::from(information.index_low),
    ))
}
#[cfg(any(windows, unix))]
type SourceIdentity = (u64, u64);
#[cfg(not(any(windows, unix)))]
type SourceIdentity = PathBuf;

#[derive(Default)]
struct OpenSource {
    identity: Option<SourceIdentity>,
    handle: Option<std::fs::File>,
}

impl OpenSource {
    fn new(path: &Path, overlay: bool) -> Result<Self, InputError> {
        if overlay && !path.exists() {
            return Ok(Self::default());
        }
        // Windows needs a handle for identity even with an editor overlay.
        // Unix overlays only need metadata, never the on-disk contents.
        let handle = if cfg!(windows) || !overlay {
            Some(std::fs::File::open(path).map_err(|e| input(format!("{}: {e}", path.display())))?)
        } else {
            None
        };
        #[cfg(windows)]
        let identity = physical_identity(handle.as_ref().expect("Windows file opened above"))?;
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            let metadata = match &handle {
                Some(file) => file.metadata(),
                None => std::fs::metadata(path),
            }
            .map_err(input)?;
            (metadata.dev(), metadata.ino())
        };
        #[cfg(not(any(unix, windows)))]
        let identity = std::fs::canonicalize(path).map_err(input)?;
        Ok(Self {
            identity: Some(identity),
            handle,
        })
    }
}

// Verify spelling before canonicalization: case-insensitive Windows lookup is
// insufficient for Nova's case-sensitive logical module paths.
enum ModuleSource {
    File(PathBuf),
    Embedded(&'static str, &'static str),
}

// Keep one directory iterator for sibling imports in a single discovery.
// Never persist spelling decisions across loads or cache unbounded directory
// contents. Canonicalization and physical identity still run for each file.
struct DirectoryScan {
    path: PathBuf,
    entries: std::fs::ReadDir,
    seen: std::collections::HashSet<std::ffi::OsString>,
}

impl DirectoryScan {
    fn contains(
        scan: &mut Option<Self>,
        path: &Path,
        logical: &str,
        name: &std::ffi::OsStr,
    ) -> Result<bool, InputError> {
        if !scan
            .as_ref()
            .is_some_and(|s| s.path == path && s.seen.len() < MAX_MODULES)
        {
            let missing = || InputError {
                code: 2001,
                message: format!("module {logical} does not exist"),
            };
            let io_error = |e: std::io::Error| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    missing()
                } else {
                    input(e)
                }
            };
            if !std::fs::metadata(path).map_err(io_error)?.is_dir() {
                return Err(missing());
            }
            *scan = Some(Self {
                path: path.to_owned(),
                entries: std::fs::read_dir(path).map_err(io_error)?,
                seen: Default::default(),
            });
        }
        let current = scan.as_mut().expect("directory opened above");
        if current.seen.contains(name) {
            return Ok(true);
        }
        for item in &mut current.entries {
            let entry = match item {
                Ok(item) => item.file_name(),
                Err(error) => {
                    *scan = None;
                    return Err(input(error));
                }
            };
            let matched = entry == name;
            if current.seen.len() < MAX_MODULES {
                current.seen.insert(entry);
            }
            if matched {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn exact_path(
    scan: &mut Option<DirectoryScan>,
    root: &Path,
    logical: &str,
    overlays: &BTreeMap<PathBuf, &str>,
) -> Result<ModuleSource, InputError> {
    let parts = logical.split("::").collect::<Vec<_>>();
    let mut path = root.to_path_buf();
    for (index, part) in parts.iter().enumerate() {
        let name = if index + 1 == parts.len() {
            format!("{part}.nova")
        } else {
            (*part).into()
        };
        let matched = DirectoryScan::contains(scan, &path, logical, std::ffi::OsStr::new(&name))?;
        if !matched {
            if index + 1 == parts.len() && !overlays.is_empty() {
                let parent = std::fs::canonicalize(&path).map_err(input)?;
                let candidate = parent.join(&name);
                if candidate.starts_with(root)
                    && overlays.contains_key(&candidate)
                    && !candidate.exists()
                {
                    return Ok(ModuleSource::File(candidate));
                }
            }
            // Only a missing exact module can fall back. Never hide read failures,
            // invalid links, or a missing member of a project module.
            if logical == "debug" {
                return Ok(ModuleSource::Embedded(
                    "<std>/debug.nova",
                    include_str!("stdlib/debug.nova"),
                ));
            }
            if logical == "testing" {
                return Ok(ModuleSource::Embedded(
                    "<std>/testing.nova",
                    include_str!("stdlib/testing.nova"),
                ));
            }
            if logical == "random" {
                return Ok(ModuleSource::Embedded(
                    "<std>/random.nova",
                    include_str!("stdlib/random.nova"),
                ));
            }
            if logical == "datetime" {
                return Ok(ModuleSource::Embedded(
                    "<std>/datetime.nova",
                    include_str!("stdlib/datetime.nova"),
                ));
            }
            if logical == "time" {
                return Ok(ModuleSource::Embedded(
                    "<std>/time.nova",
                    include_str!("stdlib/time.nova"),
                ));
            }
            if logical == "math" {
                return Ok(ModuleSource::Embedded(
                    "<std>/math.nova",
                    include_str!("stdlib/math.nova"),
                ));
            }
            return Err(InputError {
                code: 2001,
                message: format!("module {logical} does not exist with exact spelling"),
            });
        }
        path.push(name);
    }
    let path = std::fs::canonicalize(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            InputError {
                code: 2001,
                message: format!("module {logical} does not exist"),
            }
        } else {
            input(e)
        }
    })?;
    if !path.starts_with(root) {
        return Err(input(format!(
            "module {logical} resolves outside source root"
        )));
    }
    Ok(ModuleSource::File(path))
}

/// Read only modules reached by direct item imports. Entry is FileId 0; other
/// files are assigned IDs in root-relative UTF-8 byte order after discovery.
pub fn load(entry: &Path, source_root: Option<&Path>) -> Result<Loaded, InputError> {
    SourceCache::default().load(entry, source_root, &BTreeMap::new())
}

/// Canonicalize a local document, accepting a new file in an existing directory.
pub fn document_path(path: &Path) -> std::io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or(error)?;
            let name = path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
            Ok(parent.canonicalize()?.join(name))
        }
        Err(error) => Err(error),
    }
}

/// Run normal module discovery with editor buffers taking precedence over
/// disk contents. Overlay keys are canonical document paths.
pub fn load_with_overlays(
    entry: &Path,
    source_root: Option<&Path>,
    overlays: &BTreeMap<PathBuf, &str>,
) -> Result<Loaded, InputError> {
    SourceCache::default().load(entry, source_root, overlays)
}

impl SourceCache {
    /// Load the current graph, reusing unchanged file analysis from this session.
    pub fn load(
        &mut self,
        entry: &Path,
        source_root: Option<&Path>,
        overlays: &BTreeMap<PathBuf, &str>,
    ) -> Result<Loaded, InputError> {
        discover(entry, source_root, None, overlays, self)
    }
}

pub fn load_package(entry: &Path, graph: &package::Graph) -> Result<Loaded, InputError> {
    if !graph
        .packages
        .get(&graph.root)
        .is_some_and(|root| root.targets.iter().any(|target| target.path == entry))
    {
        return Err(input("entry is not a root package target"));
    }
    discover(
        entry,
        None,
        Some(graph),
        &BTreeMap::new(),
        &mut SourceCache::default(),
    )
}

/// Analyze a target or a source module under a package target's source root.
/// Package resolution remains offline and does not publish a lockfile.
pub fn load_package_document(
    entry: &Path,
    manifest: &Path,
    overlays: &BTreeMap<PathBuf, &str>,
) -> Result<Loaded, InputError> {
    SourceCache::default().load_package_document(entry, manifest, overlays)
}

impl SourceCache {
    /// Load the current offline package graph with session-local source reuse.
    pub fn load_package_document(
        &mut self,
        entry: &Path,
        manifest: &Path,
        overlays: &BTreeMap<PathBuf, &str>,
    ) -> Result<Loaded, InputError> {
        let manifest = package::Manifest::read(manifest).map_err(|message| InputError {
            code: 8101,
            message,
        })?;
        let graph =
            package::Graph::resolve_with_offline(manifest, true).map_err(|message| InputError {
                code: 8102,
                message,
            })?;
        let package = &graph.packages[&graph.root];
        let path = entry.strip_prefix(&package.root).map_err(input)?;
        if path.components().any(|part| {
            part.as_os_str()
                .to_str()
                .is_some_and(package::excluded_directory)
        }) {
            return Err(input("editor document is outside the package source tree"));
        }
        let root = package
            .targets
            .iter()
            .filter_map(|target| target.path.parent())
            .filter(|root| entry.starts_with(root))
            .max_by_key(|root| root.components().count())
            .unwrap_or(&package.root);
        discover(entry, Some(root), Some(&graph), overlays, self)
    }
}

fn discover(
    entry: &Path,
    source_root: Option<&Path>,
    graph: Option<&package::Graph>,
    overlays: &BTreeMap<PathBuf, &str>,
    cache: &mut SourceCache,
) -> Result<Loaded, InputError> {
    if entry.extension() != Some(std::ffi::OsStr::new("nova")) {
        return Err(input("input must be a .nova file"));
    }
    let default_root = entry
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let root_path = source_root.unwrap_or(default_root);
    let root = std::fs::canonicalize(root_path)
        .map_err(|e| input(format!("{}: {e}", root_path.display())))?;
    if !root.is_dir() {
        return Err(input("source root is not a directory"));
    }
    let physical = if overlays.contains_key(entry) {
        document_path(entry)
    } else {
        std::fs::canonicalize(entry)
    }
    .map_err(|e| input(format!("{}: {e}", entry.display())))?;
    let mut budget = SourceBudget::default();

    if !physical.starts_with(&root) {
        return Err(input(format!(
            "{}: entry resolves outside source root",
            entry.display()
        )));
    }
    let entry_parent = if default_root == root_path {
        root.clone()
    } else {
        std::fs::canonicalize(default_root).map_err(input)?
    };
    let logical_entry = entry_parent.join(
        entry
            .file_name()
            .ok_or_else(|| input("entry has no filename"))?,
    );
    let relative = logical_entry
        .strip_prefix(&root)
        .map_err(|_| input("entry resolves outside source root"))?;
    let logical = relative
        .with_extension("")
        .components()
        .map(|c| {
            c.as_os_str()
                .to_str()
                .ok_or_else(|| input("module path must be UTF-8"))
        })
        .collect::<Result<Vec<_>, _>>()?
        .join("::");
    let entry_overlay = overlays.get(&physical).copied();
    let entry_file = OpenSource::new(&physical, entry_overlay.is_some())?;
    let text = read_open_source(
        &physical,
        entry_overlay,
        &mut budget.remaining,
        entry_file.handle,
    )?;
    let mut discovery = SourceDatabase::default();
    let discovery_id = discovery.add(entry, text.clone()).map_err(internal)?;
    let mut files = BTreeMap::from([(
        logical.clone(),
        File {
            package: graph.map(|g| g.root.clone()),
            import_targets: BTreeMap::new(),
            path: entry.to_path_buf(),
            text,
            discovery_id,
            first_use: None,
        },
    )]);
    let mut physical_paths = BTreeMap::new();
    if let Some(identity) = entry_file.identity {
        physical_paths.insert(identity, logical.clone());
    }
    let edition = |owner: Option<&String>| {
        owner
            .and_then(|name| graph?.packages.get(name))
            .is_some_and(|m| m.edition_02)
    };
    let mut scan = None;
    let mut queue = VecDeque::from([logical.clone()]);
    let mut diagnostics = vec![];
    while let Some(current) = queue.pop_front() {
        let file = files[&current].discovery_id;
        let analysis =
            cache.analyze(&discovery, file, edition(files[&current].package.as_ref()))?;
        let parsed = analysis.syntax();
        for (_, node) in parsed.arena.iter() {
            if !matches!(node.kind, NodeKind::Import { .. }) || node.children.is_empty() {
                continue;
            }
            let segments = node
                .children
                .iter()
                .map(|&id| discovery.slice(parsed.arena.get(id).expect("parsed child").span))
                .collect::<Result<Vec<_>, _>>()
                .map_err(internal)?;
            let module_len = (segments.len() - 1).max(1);
            let spelling = segments[..module_len].join("::");
            let mut target = spelling.clone();
            let mut package = files[&current].package.clone();
            let mut library = None;
            let mut base = root.as_path();
            if let (Some(graph), Some(owner)) = (graph, package.as_ref()) {
                let edges = graph
                    .edges
                    .get(owner)
                    .ok_or_else(|| input("missing dependency edges"))?;
                if let Some(dependency) = edges.get(&spelling) {
                    let module = graph.library_entry(dependency).map_err(input)?;
                    target = format!("@{dependency}");
                    package = Some(dependency.clone());
                    library = Some(module);
                } else if owner != &graph.root {
                    let entry = graph.library_entry(owner).map_err(input)?;
                    base = entry
                        .parent()
                        .ok_or_else(|| input("missing library directory"))?;
                    target = if entry.file_stem() == Some(spelling.as_ref()) {
                        format!("@{owner}")
                    } else {
                        format!("@{owner}::{spelling}")
                    };
                }
                files
                    .get_mut(&current)
                    .unwrap()
                    .import_targets
                    .insert(spelling.clone(), target.clone());
            }
            if files.contains_key(&target) {
                continue;
            }
            if let Some((_, previous)) = files
                .iter()
                .find(|(path, _)| path.eq_ignore_ascii_case(&target))
            {
                diagnostics.push(diagnostic(
                    2002,
                    node.span,
                    format!("ASCII case-only module path collision: {target}"),
                    previous.first_use,
                ));
                continue;
            }
            let lookup = match library {
                Some(path) => Ok(ModuleSource::File(path.to_owned())),
                None if graph.is_some()
                    && segments[..module_len - 1]
                        .iter()
                        .any(|name| package::excluded_directory(name)) =>
                {
                    Err(InputError {
                        code: 2001,
                        message: format!(
                            "module {spelling} is excluded from the package source tree"
                        ),
                    })
                }
                None => exact_path(&mut scan, base, &spelling, overlays),
            };
            let (path, embedded) = match lookup {
                Ok(ModuleSource::File(path)) => (path, None),
                Ok(ModuleSource::Embedded(name, text)) => (PathBuf::from(name), Some(text)),
                Err(error) => {
                    diagnostics.push(diagnostic(error.code, node.span, error.message, None));
                    continue;
                }
            };
            let OpenSource { identity, handle } = if embedded.is_some() {
                OpenSource::default()
            } else {
                match OpenSource::new(&path, overlays.contains_key(&path)) {
                    Ok(source) => source,
                    Err(error) => {
                        diagnostics.push(diagnostic(error.code, node.span, error.message, None));
                        continue;
                    }
                }
            };
            if let Some(previous) = identity.as_ref().and_then(|id| physical_paths.get(id)) {
                diagnostics.push(diagnostic(
                    2002,
                    node.span,
                    format!("module {target} and {previous} resolve to the same physical file"),
                    files[previous].first_use,
                ));
                continue;
            }
            if files.len() == MAX_MODULES {
                diagnostics.push(diagnostic(
                    8901,
                    node.span,
                    "source bundle exceeds 1,024 modules".into(),
                    None,
                ));
                continue;
            }
            let text = match read_open_source(
                &path,
                embedded.or_else(|| overlays.get(&path).copied()),
                &mut budget.remaining,
                handle,
            ) {
                Ok(text) => text,
                Err(error) => {
                    diagnostics.push(diagnostic(error.code, node.span, error.message, None));
                    continue;
                }
            };
            let discovery_id = discovery.add(&path, text.clone()).map_err(internal)?;
            if let Some(identity) = identity {
                physical_paths.insert(identity, target.clone());
            }
            files.insert(
                target.clone(),
                File {
                    package,
                    import_targets: BTreeMap::new(),
                    path,
                    text,
                    discovery_id,
                    first_use: Some(node.span),
                },
            );
            queue.push_back(target);
        }
    }
    drop(scan);
    let mut order = files
        .keys()
        .filter(|&name| name != &logical)
        .cloned()
        .collect::<Vec<_>>();
    order.sort_by_cached_key(|name| format!("{}.nova", name.replace("::", "/")));
    order.insert(0, logical);
    let mut sources = SourceDatabase::default();
    let mut mapping = BTreeMap::new();
    for path in &order {
        let file = &files[path];
        mapping.insert(
            file.discovery_id,
            sources
                .add(&file.path, file.text.clone())
                .map_err(internal)?,
        );
    }
    for diagnostic in &mut diagnostics {
        for label in std::iter::once(&mut diagnostic.primary).chain(&mut diagnostic.secondary) {
            label.span = Span::new(
                mapping[&label.span.file()],
                label.span.start(),
                label.span.end(),
            )
            .map_err(internal)?;
        }
    }
    let mut inputs = vec![];
    for path in order {
        let file = mapping[&files[&path].discovery_id];
        let analysis = cache.analyze(&sources, file, edition(files[&path].package.as_ref()))?;
        diagnostics.extend(analysis.diagnostics().cloned());
        if let Some(mut module) = analysis.lower(&sources)? {
            if let Some(package) = files[&path].package.as_ref() {
                module = module
                    .with_package(package.clone(), files[&path].import_targets.clone())
                    .map_err(internal)?;
            }
            inputs.push((path, module));
        }
    }
    diagnostics.sort_by_key(|d| {
        (
            d.primary.span.file(),
            d.primary.span.start(),
            d.code.to_string(),
        )
    });
    let module = if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        None
    } else {
        let mut bundle = Module::bundle(inputs).map_err(internal)?;
        let embedded = |path: &str| {
            files
                .values()
                .find(|f| f.path == Path::new(path))
                .map(|f| mapping[&f.discovery_id])
        };
        let debug = embedded("<std>/debug.nova");
        let testing = embedded("<std>/testing.nova");
        if debug.is_some() || testing.is_some() {
            bundle
                .record_debug_locations(&sources, debug, testing)
                .map_err(internal)?;
        }
        Some(bundle)
    };
    Ok(Loaded {
        sources,
        module,
        diagnostics,
    })
}
