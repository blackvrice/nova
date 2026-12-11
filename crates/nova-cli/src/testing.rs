//! Native fixtures run in independent processes, each with its own build directory.
use super::{frontend, load_hir, Failure, NativeBuild};
use nova_diagnostics::RenderFormat;
use nova_driver::package::{Graph, Kind};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LIMIT: usize = 8 * 1024 * 1024;

pub(super) struct Suite<'a> {
    pub build: NativeBuild<'a>,
    pub source_root: Option<&'a Path>,
    pub diagnostics: RenderFormat,
    pub timeout: Duration,
    pub check: bool,
    pub jobs: usize,
}

struct Case {
    path: PathBuf,
    name: String,
    stdout: Option<Vec<u8>>,
    stderr: Vec<u8>,
    exit: u8,
}

fn fixture(path: &Path, suffix: &str) -> Result<Option<Vec<u8>>, Failure> {
    let sidecar = path.with_extension(suffix);
    let invalid = |msg: &str| (2, format!("{}: {msg}", sidecar.display()));
    match fs::symlink_metadata(&sidecar) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(invalid(&e.to_string())),
        Ok(meta) if !meta.is_file() || meta.len() > LIMIT as u64 => {
            return Err(invalid("expected a regular fixture file up to 8 MiB"))
        }
        _ => (),
    }
    fs::read(&sidecar)
        .map(Some)
        .map_err(|e| invalid(&e.to_string()))
}

impl Case {
    fn read(path: PathBuf, name: String) -> Result<Self, Failure> {
        let stdout = fixture(&path, "stdout.txt")?;
        let stderr = fixture(&path, "stderr.txt")?.unwrap_or_default();
        let exit = match fixture(&path, "exit.txt")? {
            Some(bytes) => std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .ok_or_else(|| {
                    (
                        2,
                        format!(
                            "{}: expected exit code 0..255",
                            path.with_extension("exit.txt").display()
                        ),
                    )
                })?,
            None => 0,
        };
        Ok(Self {
            path,
            name,
            stdout,
            stderr,
            exit,
        })
    }

    fn compare(&self, result: Captured) -> Result<(), String> {
        let mut failures = vec![];
        if result.exit != Some(i32::from(self.exit)) {
            failures.push(format!(
                "exit expected {}, got {:?}",
                self.exit, result.exit
            ));
        }
        for (stream, expected, actual) in [
            ("stdout", self.stdout.as_deref(), result.stdout),
            ("stderr", Some(self.stderr.as_slice()), result.stderr),
        ] {
            if let Some(expected) = expected {
                if expected != actual {
                    let at = expected
                        .iter()
                        .zip(&actual)
                        .position(|(a, b)| a != b)
                        .unwrap_or(expected.len().min(actual.len()));
                    failures.push(format!(
                        "{stream} differs at byte {at} (expected {} bytes, got {})",
                        expected.len(),
                        actual.len()
                    ));
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join(", "))
        }
    }
}

impl Suite<'_> {
    pub fn run(self, files: Vec<PathBuf>, selected: Option<&str>) -> Result<u8, Failure> {
        let cases = if let Some(Graph { packages, root, .. }) = self.build.graph {
            let tests = packages[root]
                .targets
                .iter()
                .filter(|t| t.kind == Kind::Test && selected.map_or(true, |s| s == t.name))
                .map(|t| Case::read(t.path.clone(), t.name.clone()))
                .collect::<Result<Vec<_>, _>>()?;
            if tests.is_empty() {
                return Err((2, "no matching test target".into()));
            }
            tests
        } else {
            files
                .into_iter()
                .map(|p| {
                    let name = p.to_string_lossy();
                    let name = if name.contains(char::is_control) {
                        nova_diagnostics::json_string(&name)
                    } else {
                        name.into_owned()
                    };
                    Case::read(p, name)
                })
                .collect::<Result<Vec<_>, _>>()?
        };
        // Do not start any test until all selected inputs have passed the frontend.
        let mut programs = vec![];
        for case in &cases {
            let (sources, hir) = load_hir(
                &case.path,
                self.source_root,
                self.build.graph,
                self.diagnostics,
            )?;
            let unit = frontend(&sources, hir, true, self.diagnostics)?;
            super::validate_native(&sources, &unit, self.diagnostics)?;
            if !self.check {
                programs.push(unit);
            }
        }
        if self.check {
            println!("checked {} tests", cases.len());
            return Ok(0);
        }
        // Finish building before starting children. A link error must never
        // leave earlier tests running or include them in a partial report.
        let executables = cases
            .iter()
            .zip(programs)
            .map(|(case, unit)| self.build.compile(&unit, &case.name))
            .collect::<Result<Vec<_>, _>>()?;
        let mut failures = 0;
        for (tests, paths) in cases.chunks(self.jobs).zip(executables.chunks(self.jobs)) {
            // Collect in declaration order even when the first process times out.
            std::thread::scope(|scope| -> Result<(), Failure> {
                let mut jobs = Vec::new();
                for (case, path) in tests.iter().zip(paths) {
                    let timeout = self.timeout;
                    let task = std::thread::Builder::new()
                        .spawn_scoped(scope, move || {
                            capture(path, timeout)
                                .map(|result| result.and_then(|output| case.compare(output)))
                        })
                        .map_err(|e| (3, e.to_string()))?;
                    jobs.push((case, task));
                }
                for (case, task) in jobs {
                    let result = task
                        .join()
                        .map_err(|_| (101, "test worker panic".into()))?
                        .map_err(|e| (3, format!("{}: {e}", case.name)))?;
                    match result {
                        Ok(()) => println!("ok {}", case.name),
                        Err(reason) => {
                            failures += 1;
                            println!("FAILED {}: {reason}", case.name);
                        }
                    }
                }
                Ok(())
            })?;
        }
        println!("{} passed, {failures} failed", cases.len() - failures);
        Ok(u8::from(failures != 0))
    }
}

struct Captured {
    exit: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn read_pipe(input: impl Read + Send + 'static) -> io::Result<mpsc::Receiver<io::Result<Vec<u8>>>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        let result = input.take(LIMIT as u64 + 1).read_to_end(&mut bytes);
        let _ = tx.send(result.map(|_| bytes));
    })?;
    Ok(rx)
}

fn capture(path: &Path, timeout: Duration) -> io::Result<Result<Captured, String>> {
    let absolute = fs::canonicalize(path)?;
    let mut child = Command::new(&absolute)
        .current_dir(absolute.parent().expect("test directory"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let start = Instant::now();
    let result = (|| {
        let out = read_pipe(child.stdout.take().unwrap())?;
        let err = read_pipe(child.stderr.take().unwrap())?;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= timeout {
                return Ok(Err(format!("timeout after {} ms", timeout.as_millis())));
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let read = |rx: mpsc::Receiver<io::Result<Vec<u8>>>| {
            rx.recv_timeout(timeout.saturating_sub(start.elapsed()))
                .map_err(|_| {
                    io::Error::new(io::ErrorKind::TimedOut, "test output pipe did not close")
                })?
        };
        let stdout = read(out)?;
        let stderr = read(err)?;
        if stdout.len() > LIMIT || stderr.len() > LIMIT {
            return Ok(Err("test output exceeds 8 MiB per stream".into()));
        }
        Ok(Ok(Captured {
            exit: status.code(),
            stdout,
            stderr,
        }))
    })();
    if !matches!(result, Ok(Ok(_))) {
        let _ = child.kill();
        child.wait()?;
    }
    result
}
