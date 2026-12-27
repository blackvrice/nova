#[path = "../src/runtime.rs"]
mod runtime;
use nova_codegen::{CodegenBackend, CodegenOptions, CodegenUnit, OptimizationLevel, TargetSpec};
use nova_codegen_llvm::{emit_ir, toolchain::ClangTool, LlvmBackend};
use nova_driver::package::artifact::hash;
use nova_driver::SourceCache;
use nova_source::SourceDatabase;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

type Samples = BTreeMap<&'static str, Vec<f64>>;

fn measure<T>(samples: &mut Samples, phase: &'static str, run: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = run();
    samples
        .entry(phase)
        .or_default()
        .push(start.elapsed().as_secs_f64() * 1000.0);
    result
}

fn statistics(samples: Samples) -> Value {
    json!(samples
        .into_iter()
        .map(|(phase, mut values)| {
            values.sort_by(f64::total_cmp);
            let count = values.len();
            let median = (values[(count - 1) / 2] + values[count / 2]) / 2.0;
            let mean = values.iter().sum::<f64>() / count as f64;
            let variance = values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / count as f64;
            (
                phase,
                json!({ "median_ms": median, "stddev_ms": variance.sqrt(), "samples_ms": values }),
            )
        })
        .collect::<BTreeMap<_, _>>())
}

struct Native {
    backend: LlvmBackend,
    target: TargetSpec,
    rustc: OsString,
    runtime: PathBuf,
}

impl Native {
    fn link(&self, object: &Path, program: &Path) {
        let output = Command::new(&self.rustc)
            .arg(&self.runtime)
            .args([
                "--edition=2021",
                "--target",
                self.target.triple(),
                "-Cpanic=abort",
                "-Copt-level=0",
            ])
            .arg(format!("-Clink-arg={}", object.display()))
            .arg("-o")
            .arg(program)
            .output()
            .expect("run Rust runtime linker");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn benchmark_file(
    native: &Native,
    directory: &Path,
    name: &str,
    text: &str,
    expected: &[u8],
    runs: usize,
) -> Value {
    let mut samples = Samples::new();
    let mut sources = SourceDatabase::default();
    let file = sources
        .add(directory.join(format!("{name}.nova")), text.to_owned())
        .unwrap();
    let mut sizes = Vec::with_capacity(runs);
    for trial in 0..runs {
        let lexed = measure(&mut samples, "lex", || {
            nova_lexer::lex_v02(&sources, file).unwrap()
        });
        assert!(!lexed.has_errors(), "{name}: lex diagnostics");
        let tokens = measure(&mut samples, "normalize", || {
            nova_lexer::normalize_ends(&lexed.tokens)
        });
        let parsed = measure(&mut samples, "parse", || {
            nova_parser::parse_v02(&sources, file, &tokens).unwrap()
        });
        assert!(!parsed.has_errors(), "{name}: parse diagnostics");
        let hir = measure(&mut samples, "hir", || {
            nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap()
        });
        let typed = measure(&mut samples, "resolve_check_specialize", || {
            nova_typecheck::analyze(hir).unwrap()
        });
        assert!(
            !typed.view().checked.has_errors(),
            "{name}: {:?}",
            typed.view().checked.diagnostics
        );
        let unit = measure(&mut samples, "mir_validate", || {
            CodegenUnit::from_verified(nova_mir::lower_analysis(&typed, false).unwrap())
        });
        let ir = measure(&mut samples, "emit_ir", || {
            emit_ir(&unit, native.target, true).unwrap()
        });
        std::hint::black_box(&ir);
        let options = CodegenOptions {
            object_path: directory.join(format!("{name}-{trial}.o")),
            optimization: OptimizationLevel::Default,
            executable: true,
        };
        let object = measure(&mut samples, "verified_object_build", || {
            native
                .backend
                .codegen_unit(&unit, &native.target, &options)
                .unwrap()
        });
        let program = directory.join(format!("{name}-{trial}{}", std::env::consts::EXE_SUFFIX));
        measure(&mut samples, "runtime_compile_link", || {
            fs::write(&native.runtime, runtime::for_module(&ir.text)).unwrap();
            native.link(&object.path, &program)
        });
        sizes.push(fs::metadata(&program).unwrap().len());
        let output = measure(&mut samples, "program_wall", || {
            Command::new(&program).output().unwrap()
        });
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{name}: {output:?}"
        );
        assert_eq!(output.stdout, expected, "{name}: stdout differs");
    }
    json!({
        "name": name, "source_bytes": text.len(), "sources_sha256": hash(text.as_bytes()),
        "stdout_sha256": hash(expected), "executable_sizes_bytes": sizes, "phases": statistics(samples)
    })
}

fn benchmark_modules(directory: &Path, runs: usize) -> Value {
    const MODULES: usize = 32;
    let mut source = String::new();
    let entry = directory.join("entry.nova");
    let mut bytes = 0;
    let mut inputs = Vec::with_capacity(MODULES + 1);
    for module in 0..MODULES {
        writeln!(source, "use module{module}::value{module}").unwrap();
        let text = format!("public func value{module}() -> int {{ return {module} }}\n");
        bytes += text.len();
        let name = format!("module{module}.nova");
        fs::write(directory.join(&name), &text).unwrap();
        inputs.push((name, text));
    }
    source.push_str("func main() { print(\"{value0()} {value31()}\") }\n");
    bytes += source.len();
    fs::write(&entry, &source).unwrap();
    inputs.push(("entry.nova".to_owned(), source));
    let overlays = BTreeMap::new();
    let mut samples = Samples::new();
    let mut lookups = BTreeMap::<&str, Vec<Value>>::new();
    let edited_path = directory.join(&inputs[31].0);
    let edited_text = inputs[31].1.replace("return 31", "return 99");
    assert_ne!(edited_text, inputs[31].1);
    let mut record = |phase, cache: &mut SourceCache| {
        let stats = cache.take_stats();
        lookups.entry(phase).or_default().push(json!({
            "hits": stats.hits, "misses": stats.misses, "bypasses": stats.bypasses
        }));
        stats
    };
    for _ in 0..runs {
        let mut cache = SourceCache::default();
        let cold = measure(&mut samples, "cold_session_load", || {
            cache.load(&entry, Some(directory), &overlays).unwrap()
        });
        let initial = record("cold_session_load", &mut cache);
        let warm = measure(&mut samples, "warm_session_load", || {
            cache.load(&entry, Some(directory), &overlays).unwrap()
        });
        let reused = record("warm_session_load", &mut cache);
        assert!(initial.misses > 0 && reused.misses == 0 && reused.hits > 0);
        let mut disabled = SourceCache::uncached();
        let uncached = measure(&mut samples, "cache_disabled_load", || {
            disabled.load(&entry, Some(directory), &overlays).unwrap()
        });
        let bypassed = record("cache_disabled_load", &mut disabled);
        assert_eq!(bypassed.bypasses, reused.hits);
        assert!(
            cold.diagnostics.is_empty()
                && warm.diagnostics.is_empty()
                && uncached.diagnostics.is_empty()
        );
        let module = cold.module.expect("module benchmark must load");
        assert_eq!(warm.module.as_ref(), Some(&module));
        assert_eq!(uncached.module.as_ref(), Some(&module));
        assert_eq!(module.units().len(), MODULES + 1);
        // Keep file size and import topology fixed. Only the leaf's bytes change.
        fs::write(&edited_path, &edited_text).unwrap();
        let incremental = measure(&mut samples, "single_edit_load", || {
            cache.load(&entry, Some(directory), &overlays).unwrap()
        });
        let changed = record("single_edit_load", &mut cache);
        assert!(changed.hits > 0 && changed.misses > 0 && changed.misses < initial.misses);
        let fresh = disabled.load(&entry, Some(directory), &overlays).unwrap();
        assert!(incremental.diagnostics.is_empty() && fresh.diagnostics.is_empty());
        assert_ne!(incremental.module.as_ref(), Some(&module));
        assert_eq!(incremental.module.unwrap(), fresh.module.unwrap());
        fs::write(&edited_path, &inputs[31].1).unwrap();
    }
    json!({
        "name": "module_discovery", "modules": MODULES + 1, "source_bytes": bytes,
        "sources_sha256": hash(&serde_json::to_vec(&inputs).unwrap()), "phases": statistics(samples),
        "edit_sha256": hash(edited_text.as_bytes()), "cache_lookups": lookups
    })
}

fn command_version(command: &OsStr) -> String {
    let output = Command::new(command)
        .arg("--version")
        .output()
        .expect("query tool version");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[cfg(not(windows))]
fn proc_value(path: &str, key: &str) -> Option<String> {
    fs::read_to_string(path).ok()?.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}

#[cfg(windows)]
fn host_metrics() -> (Option<String>, Option<String>, Option<u64>) {
    // Query the parent benchmark by PID, after all timed regions. The
    // localized power plan display name is not part of the comparison.
    let query = format!(
        r#"
        [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
        @{{
            bytes = (Get-Process -Id {}).PeakWorkingSet64
            cpu = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').ProcessorNameString
            scheme = (& "$env:SystemRoot\System32\powercfg.exe" /getactivescheme |
                ForEach-Object {{ [guid]$id = [guid]::Empty
                    foreach ($word in ($_ -split '\s+')) {{
                        if ([guid]::TryParse($word, [ref]$id)) {{ $id.ToString(); break }}
                    }}
                }})
        }} | ConvertTo-Json -Compress
    "#,
        std::process::id()
    );
    let shell = PathBuf::from(std::env::var_os("SystemRoot").expect("Windows system root"))
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let output = Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", &query])
        .output()
        .expect("query benchmark process working set");
    let text = String::from_utf8(output.stdout).expect("UTF-8 host metrics");
    let data: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("Windows host metrics");
    let bytes = data["bytes"]
        .as_u64()
        .filter(|&n| n > 0)
        .expect("missing benchmark process peak working set");
    let cpu = data["cpu"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| std::env::var("PROCESSOR_IDENTIFIER").ok());
    let scheme = data["scheme"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    (cpu, scheme, Some(bytes.div_ceil(1024)))
}

#[cfg(not(windows))]
fn host_metrics() -> (Option<String>, Option<String>, Option<u64>) {
    let cpu = proc_value("/proc/cpuinfo", "model name");
    let governor = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .ok()
        .map(|value| value.trim().to_owned());
    let rss = proc_value("/proc/self/status", "VmHWM")
        .and_then(|value| value.split_whitespace().next()?.parse::<u64>().ok());
    (cpu, governor, rss)
}

fn main() {
    let mut args = std::env::args()
        .skip(1)
        .filter(|argument| argument != "--bench");
    let runs = args.next().map_or(5, |argument| {
        argument
            .parse::<usize>()
            .expect("expected a repetition count")
    });
    assert!(
        (1..=30).contains(&runs) && args.next().is_none(),
        "expected one repetition count from 1 to 30"
    );
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => TargetSpec::WindowsX64Msvc,
        ("linux", "x86_64") => TargetSpec::LinuxX64Gnu,
        _ => panic!("native benchmark requires an x86_64 Windows or Linux host"),
    };
    let stamps = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("nova-bench-{}-{stamps}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    let native = Native {
        backend: LlvmBackend {
            clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap_or_else(|| "clang".into())),
        },
        target,
        rustc: std::env::var_os("NOVA_RUSTC").unwrap_or_else(|| "rustc".into()),
        runtime: directory.join("runtime.rs"),
    };
    let clang = native.backend.checked_version().unwrap();
    let containers = r#"func main() {
    var values: Array<int> = []
    var table: Map<int,int> = Map::new()
    for i in 0 until 20000 {
        values.push(i)
        let inserted = table.insert(i, i + 1)
    }
    var sum: int64 = 0
    for i in 0 until 20000 {
        match table.remove(values[i]) {
            Option::Some(value) => { sum = sum + value }
            none => { print("missing") }
        }
    }
    print("{sum} {table.length()}")
}
"#;
    let output_loop = "func main() { for i in 0 until 1024 { print(\"row {i}\") } }\n";
    let output_lines = (0..1024).map(|i| format!("row {i}\n")).collect::<String>();
    let mut large = (0..512)
        .map(|i| format!("func offset{i}(value: int) -> int {{ return value + {i} }}\n"))
        .collect::<String>();
    large.push_str("func main() { var total: int64 = 0; for i in 0 until 400000 { total = total + i }; print(\"{total + offset511(42)}\") }\n");
    let reports = [
        benchmark_file(
            &native,
            &directory,
            "large_source",
            &large,
            b"79999800553\n",
            runs,
        ),
        benchmark_file(
            &native,
            &directory,
            "generic_ownership",
            include_str!("../../../tools/tests/fixtures/stage-d/generics.nova"),
            include_bytes!("../../../tools/tests/fixtures/stage-d/generics.stdout.txt"),
            runs,
        ),
        benchmark_file(
            &native,
            &directory,
            "containers",
            containers,
            b"200010000 0\n",
            runs,
        ),
        benchmark_file(
            &native,
            &directory,
            "stdout_loop",
            output_loop,
            output_lines.as_bytes(),
            runs,
        ),
        benchmark_modules(&directory, runs),
    ];
    let (cpu, power_policy, high_water_kib) = host_metrics();
    let report = json!({
        "schema": 2,
        "compiler_build": env!("NOVA_COMPILER_BUILD"),
        "target": target.triple(),
        "cpu": cpu,
        "logical_cpus": std::thread::available_parallelism().ok().map(usize::from),
        "cpu_governor": power_policy,
        "rustc": command_version(&native.rustc),
        "clang": clang.output.trim(),
        "object_optimization": "O2",
        "runtime_optimization": "O0",
        "repetitions": runs,
        "benchmark_process_peak_rss_kib": high_water_kib,
        "cases": reports,
    });
    fs::remove_dir_all(&directory).expect("remove this run's temporary files");
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
