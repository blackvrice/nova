//! Package builds live in a fixed namespace. Clean only complete, unmodified
//! build directories, and never follow paths from a receipt or a manifest.
use super::{is_link, sha256::Sha256, Manifest};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};

const RECEIPT: &str = ".nova-build-v1";
const COMMON: &[&str] = &["module.ll", "module.metadata.json", "runtime.rs"];
const WINDOWS: &[&str] = &["module.obj", "nova-program.exe"];
const LINUX: &[&str] = &["module.o", "nova-program"];
const OPTIONAL: &[&str] = &[
    "nova-program.pdb",
    "nova-program.exe.lib",
    "nova-program.exe.exp",
];

fn directory(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unsafe package output directory: {}", path.display()),
        ));
    }
    Ok(())
}

fn checksum(path: &Path) -> io::Result<String> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || is_link(&meta) || meta.len() > 512 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected output type or size",
        ));
    }
    let mut file = File::open(path)?.take(meta.len() + 1);
    let mut digest = Sha256::new();
    let mut buffer = [0; 32 * 1024];
    let mut size = 0;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
        size += n as u64;
    }
    if size != meta.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "output changed while reading",
        ));
    }
    Ok(digest.finish())
}

fn valid_id(id: &str) -> bool {
    let mut parts = id.split('-');
    (0..3).all(|_| {
        parts.next().is_some_and(|part| {
            !part.is_empty() && part.len() <= 39 && part.bytes().all(|c| c.is_ascii_digit())
        })
    }) && parts.next().is_none()
}

impl Manifest {
    fn output_root(&self, create: bool) -> io::Result<PathBuf> {
        let mut path = self.root.clone();
        for name in ["target", "nova-build-v1"] {
            path.push(name);
            if create {
                match fs::create_dir(&path) {
                    Ok(()) => (),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e),
                }
            }
            directory(&path)?;
        }
        Ok(path)
    }

    pub fn build_root(&self) -> io::Result<PathBuf> {
        self.output_root(true)
    }

    fn receipt(&self, path: &Path, sealed: bool) -> io::Result<(String, Vec<PathBuf>)> {
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "unrecognized package build");
        let id = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|id| valid_id(id))
            .ok_or_else(invalid)?;
        directory(path)?;
        let mut files = Vec::new();
        let mut marked = false;
        for item in fs::read_dir(path)? {
            let entry = item?;
            let name = entry.file_name();
            let name = name.to_str().ok_or_else(invalid)?;
            if name == RECEIPT {
                marked = true;
            } else if files.len() < COMMON.len() + WINDOWS.len() + OPTIONAL.len() {
                files.push(name.to_owned());
            } else {
                return Err(invalid());
            }
        }
        let (required, optional) = if files.iter().any(|name| name == "module.o") {
            (LINUX, &[][..])
        } else {
            (WINDOWS, OPTIONAL)
        };
        if marked != sealed
            || !COMMON
                .iter()
                .chain(required)
                .all(|name| files.iter().any(|file| file == name))
            || files.iter().any(|file| {
                !COMMON.contains(&file.as_str())
                    && !required.contains(&file.as_str())
                    && !optional.contains(&file.as_str())
            })
        {
            return Err(invalid());
        }
        files.sort();
        let mut text = format!(
            "# Nova build v1\n{}\n{id}\n",
            super::artifact::hash(self.name.as_bytes())
        );
        let mut paths = Vec::new();
        for name in files {
            let file = path.join(&name);
            writeln!(text, "{} {name}", checksum(&file)?).unwrap();
            paths.push(file);
        }
        Ok((text, paths))
    }

    pub fn finish_build(&self, path: &Path) -> io::Result<()> {
        if path.parent() != Some(self.output_root(false)?.as_path()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unexpected package build path",
            ));
        }
        let (text, _) = self.receipt(path, false)?;
        let mut file = File::create_new(path.join(RECEIPT))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }

    pub fn clean(&self, dry_run: bool) -> io::Result<(usize, usize)> {
        let root = match self.output_root(false) {
            Ok(path) => path,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((0, 0)),
            Err(e) => return Err(e),
        };
        let mut count = 0;
        let mut kept = 0;
        for item in fs::read_dir(&root)? {
            let path = item?.path();
            let marker = path.join(RECEIPT);
            let check = || -> Option<Vec<PathBuf>> {
                directory(&path).ok()?;
                let meta = fs::symlink_metadata(&marker).ok()?;
                if !meta.is_file() || is_link(&meta) || meta.len() > 4096 {
                    return None;
                }
                let mut recorded = Vec::new();
                File::open(&marker)
                    .ok()?
                    .take(4097)
                    .read_to_end(&mut recorded)
                    .ok()?;
                let (text, files) = self.receipt(&path, true).ok()?;
                (recorded == text.as_bytes()).then_some(files)
            };
            let Some(files) = check() else {
                kept += 1;
                continue;
            };
            if !dry_run {
                // Remove known files individually. A concurrent new file can
                // prevent rmdir, but can never be swept up recursively.
                self.output_root(false)?;
                directory(&path)?;
                for file in files {
                    fs::remove_file(file)?;
                }
                fs::remove_file(marker)?;
                fs::remove_dir(path)?;
            }
            count += 1;
        }
        Ok((count, kept))
    }
}
