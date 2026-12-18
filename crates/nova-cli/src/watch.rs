//! Poll source roots without following nested links or rebuilding on generated outputs.
use super::Failure;
use nova_driver::package::{Graph, Manifest};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

type Snapshot = BTreeMap<PathBuf, (u64, SystemTime)>;

fn snapshot(roots: &BTreeSet<PathBuf>) -> std::io::Result<Snapshot> {
    let mut files = BTreeMap::new();
    let mut stack = roots.iter().cloned().collect::<Vec<_>>();
    let mut visited = BTreeSet::new();
    let mut entries = 0usize;
    while let Some(dir) = stack.pop() {
        if !visited.insert(dir.clone()) {
            continue;
        }
        let children = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for entry in children {
            entries += 1;
            if entries > 100_000 {
                return Err(std::io::Error::other("watch root exceeds 100000 entries"));
            }
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let meta = match fs::symlink_metadata(&path) {
                Ok(v) => v,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if meta.is_symlink() {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            if meta.is_dir() {
                if ![".git", "target", ".nova-cache"]
                    .iter()
                    .any(|s| name.eq_ignore_ascii_case(s))
                {
                    stack.push(path);
                }
            } else if meta.is_file()
                && (matches!(name.as_ref(), "nova.toml" | "nova.lock")
                    || [".nova", ".stdout.txt", ".stderr.txt", ".exit.txt"]
                        .iter()
                        .any(|s| name.ends_with(s)))
            {
                files.insert(path, (meta.len(), meta.modified()?));
            }
        }
    }
    Ok(files)
}

fn roots(args: &[OsString]) -> Result<BTreeSet<PathBuf>, Failure> {
    let mut dirs = BTreeSet::new();
    let flags = args.iter().take_while(|s| *s != "--").collect::<Vec<_>>();
    if args[1] == "--manifest-path" {
        let path = Path::new(args.get(2).ok_or((2, "missing manifest".into()))?);
        dirs.insert(path.parent().unwrap_or(Path::new(".")).to_path_buf());
        if let Ok(graph) = Manifest::read(path).and_then(Graph::resolve) {
            dirs.extend(graph.packages.into_values().map(|p| p.root));
        }
    } else {
        if let Some(pair) = flags.windows(2).find(|pair| pair[0] == "--source-root") {
            dirs.insert(PathBuf::from(pair[1]));
        }
        for file in flags
            .iter()
            .skip(1)
            .take_while(|item| !item.to_string_lossy().starts_with('-'))
        {
            if let Some(parent) = Path::new(file).parent() {
                dirs.insert(parent.to_path_buf());
            }
        }
    }
    if dirs.is_empty() {
        return Err((2, "missing source path".into()));
    }
    dirs.into_iter()
        .map(|dir| {
            let dir = if dir.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                dir
            };
            dir.canonicalize()
                .map_err(|e| (2, format!("{}: {e}", dir.display())))
        })
        .collect()
}

pub(super) fn execute(args: &[OsString], usage: &str) -> Result<u8, Failure> {
    let invalid = || (2, format!("usage: {usage}"));
    let (limit, command) = match args {
        [flag, n, rest @ ..] if flag == "--runs" => (
            Some(
                n.to_str()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(invalid)?,
            ),
            rest,
        ),
        _ => (None, args),
    };
    if command.len() < 2
        || !matches!(
            command[0].to_str(),
            Some("build" | "run" | "test" | "check")
        )
    {
        return Err(invalid());
    }
    let read = |dirs: &BTreeSet<PathBuf>| snapshot(dirs).map_err(|e| (3, format!("watch: {e}")));
    let mut dirs = roots(command)?;
    let mut previous = read(&dirs)?;
    for iteration in 1usize.. {
        eprintln!("watch: {} (run {iteration})", command[0].to_string_lossy());
        let result = super::execute(command.to_vec());
        if limit == Some(iteration) {
            return result;
        }
        if let Err((_, message)) = result {
            eprintln!("{message}");
        }
        // Require two matching polls, so a burst of saves triggers only one command.
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let next = read(&dirs)?;
            if next == previous {
                continue;
            }
            std::thread::sleep(Duration::from_millis(150));
            if read(&dirs)? != next {
                continue;
            }
            dirs = roots(command)?;
            previous = read(&dirs)?;
            break;
        }
    }
    unreachable!()
}
