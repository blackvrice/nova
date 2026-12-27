mod artifact;
mod dependencies;
mod doc;
mod explain;
mod format;
mod lint;
mod lsp;
mod runtime;
mod scaffold;
mod testing;
mod version;
mod watch;
use nova_codegen::{
    CodegenBackend, CodegenError, CodegenOptions, CodegenUnit, OptimizationLevel, TargetSpec,
};
use nova_codegen_llvm::{emit_ir, toolchain::ClangTool, LlvmBackend};
use nova_diagnostics::{Diagnostic, DiagnosticCode, Label, RenderFormat, Severity};
use nova_source::SourceDatabase;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering};

enum MirFormat {
    Text,
    Dot,
    PanicRisks,
}

static DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

const DIAGNOSTIC_USAGE: &str = "[--diagnostic-format plain|json]";
const COMMAND_USAGE: [(&str, &str); 25] = [("explain","nova explain <code>"),("watch","nova watch [--runs <n>] build|run|test|check <command arguments>"),
("add","nova add <alias> (--path <dir> | --git <url> --rev <commit>) [--manifest-path <nova.toml>] [--offline]"),
("remove","nova remove <alias> [--manifest-path <nova.toml>] [--offline]"),
("update","nova update [--manifest-path <nova.toml>] [--offline]"),
("tree","nova tree [--manifest-path <nova.toml>] [--offline]"),
("fix","nova fix <file.nova> [--dry-run] [--migrate] | nova fix --manifest-path nova.toml --migrate [--include-modules] [--dry-run]"),("new","nova new <path> [--name <name>] [--template console|library|package|c-abi|test]"),("init","nova init [--name <name>] [--template console|library|package|c-abi|test]"),
    ("lint", "nova lint <file.nova> [--allow <rule>] [--warn <rule>] [--deny <rule>] [--fix]"),
    ("lsp", "nova lsp"),
    ("test", "nova test <file.nova>... [--check] [--profile debug|release] [--timeout-ms <n>] [--jobs <n>]"),
    ("doc", "nova doc <file.nova> [--format html|json] [-o <new-path>]"),
    ("fmt", "nova fmt <file.nova>... [--check]\n       nova fmt - [--check]"),
    ("clean", "nova clean --manifest-path <nova.toml> [--dry-run]"),
    ("lock", "nova lock --manifest-path <nova.toml> [--locked] [--offline]"),
    ("check", "nova check <file.nova> [--emit=tokens|ast|hir|typed-hir|mir]"),
    ("tokens", "nova tokens <file.nova> [--normalized]"),
    ("ast", "nova ast <file.nova>"),
    ("hir", "nova hir <file.nova>"),
    ("resolve", "nova resolve <file.nova>"),
    ("mir", "nova mir <file.nova> [--format text|dot|panic-risks] [--function <name|module::name>] [--deny-panic-risks]"),
    (
        "emit-ir",
        "nova emit-ir <file.nova> [-o <new-path>] [--executable] [--target x86_64-pc-windows-msvc|x86_64-unknown-linux-gnu]",
    ),
    ("build", "nova build <file.nova> [-o <new-path>] [--profile debug|release] [--emit=llvm]"),
    ("run", "nova run <file.nova> [--profile debug|release]"),
];

fn command_usage(command: &str, usage: &str) -> String {
    if matches!(
        command,
        "explain"
            | "watch"
            | "tree"
            | "add"
            | "remove"
            | "update"
            | "new"
            | "init"
            | "lock"
            | "clean"
            | "fmt"
            | "lsp"
    ) {
        usage.to_owned()
    } else if matches!(command, "tokens" | "ast") {
        format!("{usage} {DIAGNOSTIC_USAGE}")
    } else {
        let package = usage.replace(
            if command == "test" {
                "<file.nova>..."
            } else {
                "<file.nova>"
            },
            "--manifest-path <nova.toml> [--package-target <name>] [--locked] [--offline]",
        );
        let cache = if matches!(command, "build" | "run" | "test") {
            " [--no-cache] [-v]"
        } else {
            ""
        };
        let child = if command == "run" {
            " [-- <args>...]"
        } else {
            ""
        };
        format!("{usage} [--source-root <directory>] {DIAGNOSTIC_USAGE}{child}\n       {package}{cache} {DIAGNOSTIC_USAGE}{child}")
    }
}

fn main() -> ExitCode {
    match execute(std::env::args_os().skip(1).collect()) {
        Ok(code) => ExitCode::from(code),
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}
type Failure = (u8, String);
fn execute(args: Vec<OsString>) -> Result<u8, Failure> {
    if args
        .first()
        .is_some_and(|name| name == "version" || name == "--version")
    {
        return version::execute(&args[1..]);
    }
    if args.len() == 1 && (args[0] == "--help" || args[0] == "help") {
        for (command, usage) in COMMAND_USAGE {
            println!("{}", command_usage(command, usage));
        }
        println!(
            "nova version [--format plain|json]\nNOVA_CLANG / NOVA_RUSTC select native tools."
        );
        return Ok(0);
    }
    let command = args.first().ok_or((
        2,
        "usage: nova check|tokens|ast|hir|resolve|mir|emit-ir|build|run|test|doc <file.nova>\n       nova fmt <file.nova>...\n       nova lock|clean --manifest-path <nova.toml>\nSee nova --help for options."
            .into(),
    ))?;
    let command = command.to_str().ok_or((2, "invalid command".into()))?;
    let (_, usage) = COMMAND_USAGE
        .iter()
        .find(|(name, _)| *name == command)
        .ok_or_else(|| (2, format!("unknown command: {command}")))?;
    let usage = command_usage(command, usage);
    if args.len() == 2 && args[1] == "--help" {
        println!("{usage}");
        return Ok(0);
    }
    if command == "explain" {
        return explain::execute(&args[1..], &usage);
    }
    if command == "watch" {
        return watch::execute(&args[1..], &usage);
    }
    if matches!(command, "add" | "remove" | "tree" | "update") {
        return dependencies::execute(command, &args[1..], &usage);
    }
    if matches!(command, "new" | "init") {
        return scaffold::execute(command, &args[1..], &usage);
    }
    if command == "lsp" {
        if args.len() != 1 {
            return Err((2, "usage: nova lsp".into()));
        }
        return lsp::run();
    }
    if command == "fmt" {
        return format::execute(&args[1..], &usage);
    }
    let fixing = command == "fix";
    let command = if fixing { "lint" } else { command };
    let usage_error = |message: String| (2, format!("{message}\nusage: {usage}"));
    let input = args
        .get(1)
        .ok_or_else(|| usage_error("missing input file".into()))?;
    let package = input == "--manifest-path" && !matches!(command, "tokens" | "ast");
    if matches!(command, "lock" | "clean") && !package {
        return Err(usage_error(format!("{command} requires --manifest-path")));
    }
    let mut source = if package {
        PathBuf::from(
            args.get(2)
                .ok_or_else(|| usage_error("option requires a value: --manifest-path".into()))?,
        )
    } else {
        PathBuf::from(input)
    };
    if !package && source.extension() != Some(OsStr::new("nova")) {
        return Err(usage_error("input must be a .nova file".into()));
    }
    if command == "clean" {
        let dry_run = match &args[3..] {
            [] => false,
            [arg] if arg == "--dry-run" => true,
            _ => return Err(usage_error("clean only accepts --dry-run".into())),
        };
        let manifest = nova_driver::package::Manifest::read(&source).map_err(|e| (2, e))?;
        let (count, kept) = manifest.clean(dry_run).map_err(|e| (3, e.to_string()))?;
        let action = if dry_run { "would remove" } else { "removed" };
        let builds = if count == 1 { "build" } else { "builds" };
        println!("{action} {count} package {builds}, skipped {kept}");
        return Ok(0);
    }
    let mut output = None;
    let mut emit = None;
    let mut source_root = None;
    let mut ir_target = None;
    let mut ir_executable = false;
    let mut normalized_tokens = false;
    let mut mir_format = None;
    let mut deny_panic_risks = false;
    let mut doc_json = None;
    let mut lint_policy = lint::Policy::default();
    let mut lint_fix = fixing;
    let mut dry_run = false;
    let mut migrate = false;
    let mut include_modules = false;
    let mut mir_function = None;
    let mut diagnostic_format = None;
    let mut optimization = OptimizationLevel::None;
    let mut profile_seen = false;
    let mut package_target = None;
    let mut locked = false;
    let mut offline = false;
    let mut no_cache = false;
    let mut verbose = false;
    let mut remaining = args[if package { 3 } else { 2 }..].iter();
    let mut child_args = &[][..];
    let mut check_tests = false;
    let mut timeout_ms = None;
    let mut jobs = None;
    let mut fixtures = Vec::new();
    if command == "test" && !package {
        fixtures.push(source.clone());
        while let Some(next) = remaining.as_slice().first() {
            if next.to_string_lossy().starts_with('-') {
                break;
            }
            let path = PathBuf::from(next);
            if path.extension() != Some(OsStr::new("nova")) {
                return Err(usage_error("test inputs must be .nova files".into()));
            }
            fixtures.push(path);
            remaining.next();
        }
    }
    while let Some(flag) = remaining.next() {
        if command == "run" && flag == "--" {
            child_args = remaining.as_slice();
            break;
        }
        let option = flag.to_string_lossy();
        if let Some(kind) = option.strip_prefix("--emit=") {
            if emit.is_some() {
                return Err(usage_error("repeated option: --emit".into()));
            }
            emit = Some(match (command, kind) {
                ("check", "tokens") => "tokens",
                ("check", "ast") => "ast",
                ("check", "hir") => "hir",
                ("check", "typed-hir") => "typed-hir",
                ("check", "mir") => "mir",
                ("build", "llvm") => "llvm",
                _ => return Err(usage_error(format!("unsupported option: {option}"))),
            });
            continue;
        }
        let toggle = match (command, option.as_ref()) {
            ("emit-ir", "--executable") => Some(&mut ir_executable),
            ("mir", "--deny-panic-risks") => Some(&mut deny_panic_risks),
            ("tokens", "--normalized") => Some(&mut normalized_tokens),
            (_, "--locked") if package => Some(&mut locked),
            (_, "--offline") if package => Some(&mut offline),
            ("test", "--check") => Some(&mut check_tests),
            ("lint", "--dry-run") if fixing => Some(&mut dry_run),
            ("lint", "--include-modules") if fixing && package => Some(&mut include_modules),
            ("lint", "--migrate") if fixing => Some(&mut migrate),
            ("lint", "--fix") => Some(&mut lint_fix),
            ("build" | "run" | "test", "--no-cache") if package => Some(&mut no_cache),
            ("build" | "run" | "test", "-v") if package => Some(&mut verbose),
            _ => None,
        };
        if let Some(enabled) = toggle {
            if *enabled {
                return Err(usage_error(format!("repeated option: {option}")));
            }
            *enabled = true;
            continue;
        }
        if command == "lock" {
            return Err(usage_error(format!("unsupported option: {option}")));
        }
        let seen = match option.as_ref() {
            "-o" if matches!(command, "build" | "emit-ir" | "doc") => output.is_some(),
            "--source-root" if !package && !matches!(command, "tokens" | "ast") => {
                source_root.is_some()
            }
            "--package-target" if package => package_target.is_some(),
            "--profile" if matches!(command, "build" | "run" | "test") => profile_seen,
            "--timeout-ms" if command == "test" => timeout_ms.is_some(),
            "--jobs" if command == "test" => jobs.is_some(),
            "--target" if command == "emit-ir" => ir_target.is_some(),
            "--format" if command == "mir" => mir_format.is_some(),
            "--format" if command == "doc" => doc_json.is_some(),
            "--function" if command == "mir" => mir_function.is_some(),
            "--diagnostic-format" => diagnostic_format.is_some(),
            "--allow" | "--warn" | "--deny" if command == "lint" => false,
            _ => return Err(usage_error(format!("unsupported option: {option}"))),
        };
        if seen {
            return Err(usage_error(format!("repeated option: {option}")));
        }
        let value = remaining
            .next()
            .ok_or_else(|| usage_error(format!("option requires a value: {option}")))?;
        if command == "lint" && matches!(option.as_ref(), "--allow" | "--warn" | "--deny") {
            let selector = value
                .to_str()
                .ok_or_else(|| usage_error("invalid lint selector".into()))?;
            lint_policy.add(&option, selector).map_err(usage_error)?;
        } else if flag == "-o" {
            output = Some(PathBuf::from(value));
        } else if flag == "--package-target" {
            package_target = Some(
                value
                    .to_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| usage_error("invalid package target".into()))?,
            );
        } else if flag == "--jobs" {
            jobs = Some(
                value
                    .to_str()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|n| (1..=64).contains(n))
                    .ok_or_else(|| usage_error("expected --jobs from 1 to 64".into()))?,
            );
        } else if flag == "--timeout-ms" {
            timeout_ms = Some(
                value
                    .to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|&n| n > 0)
                    .ok_or_else(|| {
                        usage_error("expected a positive timeout in milliseconds".into())
                    })?,
            );
        } else if flag == "--source-root" {
            source_root = Some(PathBuf::from(value));
        } else if flag == "--target" {
            ir_target = [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu]
                .into_iter()
                .find(|target| value == target.triple());
            if ir_target.is_none() {
                return Err(usage_error(format!(
                    "unsupported IR target: {}",
                    value.to_string_lossy()
                )));
            }
        } else if flag == "--function" {
            mir_function = Some(
                value
                    .to_str()
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| usage_error("invalid MIR function name".into()))?,
            );
        } else if flag == "--format" && command == "doc" {
            doc_json = Some(match value.to_str() {
                Some("html") => false,
                Some("json") => true,
                _ => {
                    return Err(usage_error(
                        "invalid documentation format (expected html or json)".into(),
                    ))
                }
            });
        } else if flag == "--format" {
            mir_format = Some(match value.to_str() {
                Some("text") => MirFormat::Text,
                Some("dot") => MirFormat::Dot,
                Some("panic-risks") => MirFormat::PanicRisks,
                _ => {
                    return Err(usage_error(format!(
                        "invalid MIR format: {} (expected text, dot or panic-risks)",
                        value.to_string_lossy()
                    )));
                }
            });
        } else if flag == "--diagnostic-format" {
            diagnostic_format = Some(match value.to_str() {
                Some("plain") => RenderFormat::Plain,
                Some("json") => RenderFormat::Json,
                _ => {
                    return Err(usage_error(format!(
                        "invalid diagnostic format: {} (expected plain or json)",
                        value.to_string_lossy()
                    )));
                }
            });
        } else {
            optimization = if value == "debug" {
                OptimizationLevel::None
            } else if value == "release" {
                OptimizationLevel::Default
            } else {
                return Err(usage_error(format!(
                    "invalid profile: {} (expected debug or release)",
                    value.to_string_lossy()
                )));
            };
            profile_seen = true;
        }
    }
    let profile_name = if optimization == OptimizationLevel::Default {
        "release"
    } else {
        "debug"
    };
    let mut runtime_debug = false;
    let mut check_binary = false;
    if deny_panic_risks {
        if matches!(mir_format, Some(MirFormat::Text | MirFormat::Dot)) {
            return Err(usage_error(
                "--deny-panic-risks requires --format panic-risks".into(),
            ));
        }
        mir_format = Some(MirFormat::PanicRisks);
    }
    if include_modules && !migrate {
        return Err(usage_error("--include-modules requires --migrate".into()));
    }
    let mut package_graph = None;
    let mut target_name = String::new();
    if package {
        use nova_driver::package::{Graph, Kind, Manifest};
        let manifest = Manifest::read(&source).map_err(|message| (2, message))?;
        let graph =
            Graph::resolve_with_offline(manifest, offline).map_err(|message| (2, message))?;
        if command == "lock" || locked {
            graph.lock(locked).map_err(|message| (2, message))?;
        }
        if command == "lock" {
            return Ok(0);
        }
        let manifest = &graph.packages[&graph.root];
        if command != "test" {
            let target = manifest
                .select(
                    package_target,
                    ir_executable || matches!(command, "build" | "run"),
                )
                .map_err(|message| (2, message))?;
            source = target.path.clone();
            target_name.clone_from(&target.name);
            check_binary = command == "check" && matches!(target.kind, Kind::Bin | Kind::Test);
        }
        let profile = if optimization == OptimizationLevel::Default {
            manifest.release
        } else {
            manifest.debug
        };
        optimization = if profile.optimize {
            OptimizationLevel::Default
        } else {
            OptimizationLevel::None
        };
        runtime_debug = profile.debug_info;
        package_graph = Some(graph);
    }
    let diagnostic_format = diagnostic_format.unwrap_or(RenderFormat::Plain);
    let build = NativeBuild {
        graph: package_graph.as_ref(),
        profile_name,
        optimization,
        runtime_debug,
        no_cache,
        verbose,
    };
    if command == "test" {
        return testing::Suite {
            build,
            source_root: source_root.as_deref(),
            diagnostics: diagnostic_format,
            check: check_tests,
            jobs: jobs.unwrap_or(1),
            timeout: std::time::Duration::from_millis(timeout_ms.unwrap_or(30_000)),
        }
        .run(fixtures, package_target);
    }
    if matches!(command, "tokens" | "ast") {
        return inspect_source(&source, command, normalized_tokens, diagnostic_format);
    }
    let (sources, hir) = load_hir(
        &source,
        source_root.as_deref(),
        package_graph.as_ref(),
        diagnostic_format,
    )?;
    if command == "lint" {
        let fix = lint_fix.then_some(lint::Fix {
            dry_run,
            migrate,
            include_modules,
            fixing,
            source: &source,
            source_root: source_root.as_deref(),
            graph: package_graph.as_ref(),
        });
        return lint::run(sources, hir, &lint_policy, fix, diagnostic_format);
    }
    if command == "hir" {
        write_stdout(&format!("root {}\n{}", hir.root().0, hir.dump()), "HIR")?;
        return Ok(0);
    }
    if command == "resolve" {
        let resolved = nova_resolve::resolve(&hir);
        write_stdout(&resolved.dump_with_scopes(), "name resolution")?;
        if !resolved.diagnostics.is_empty() {
            return Err((
                1,
                render(&sources, &resolved.diagnostics, diagnostic_format)?,
            ));
        }
        return Ok(0);
    }
    let executable = check_binary || ir_executable || matches!(command, "build" | "run");
    let mir_units = if command == "mir" {
        hir.units().to_vec()
    } else {
        vec![]
    };
    if command == "doc" {
        frontend(&sources, hir.clone(), false, diagnostic_format)?;
        let api = doc::collect(&sources, &hir)?;
        let document = api.generate(sources, &hir, diagnostic_format, doc_json.unwrap_or(false))?;
        if let Some(path) = output {
            publish(&path, |file| file.write_all(document.as_bytes()))?;
        } else {
            write_stdout(&document, "API documentation")?;
        }
        return Ok(0);
    }
    let entry = hir.units().first().map(|u| u.file);
    let mut dump = String::new();
    if emit == Some("hir") {
        dump = format!("root {}\n{}", hir.root().0, hir.dump());
    }
    let unit = frontend_with_dump(
        &sources,
        hir,
        executable,
        diagnostic_format,
        (emit == Some("typed-hir")).then_some(&mut dump),
    )?;
    if command == "check" {
        match emit {
            Some(kind @ ("tokens" | "ast")) => {
                let file = entry.ok_or_else(|| (101, "missing entry source".to_owned()))?;
                return inspect_loaded(&sources, file, kind, false, diagnostic_format);
            }
            Some("hir" | "typed-hir") => write_stdout(&dump, "HIR")?,
            Some("mir") => write_stdout(&unit.mir().dump(), "MIR")?,
            _ => {}
        }
        return Ok(0);
    }
    if command == "mir" {
        let mir = unit.mir();
        let selected = if let Some(selector) = mir_function {
            let (file, name) = if let Some((module, name)) = selector.rsplit_once("::") {
                let module = mir_units
                    .iter()
                    .find(|unit| unit.path == module)
                    .ok_or_else(|| usage_error(format!("no MIR module named {module}")))?;
                (Some(module.file), name)
            } else {
                (None, selector)
            };
            let mut bodies = mir.bodies.iter().filter(|body| {
                mir.callees[body.callee.0].name == name
                    && file.map_or(true, |file| body.source.span.file() == file)
            });
            let body = bodies
                .next()
                .ok_or_else(|| usage_error(format!("no MIR function body named {selector}")))?;
            if bodies.next().is_some() {
                return Err(usage_error(format!(
                    "ambiguous MIR function name: {selector}"
                )));
            }
            Some(body.callee)
        } else {
            None
        };
        let mut denied = false;
        let dump = match (mir_format.unwrap_or(MirFormat::Text), selected) {
            (MirFormat::Text, None) => mir.dump(),
            (MirFormat::Dot, None) => mir.dump_dot(),
            (MirFormat::Text, Some(callee)) => mir.dump_body(callee),
            (MirFormat::Dot, Some(callee)) => mir.dump_body_dot(callee),
            (MirFormat::PanicRisks, filter) => {
                use std::fmt::Write as _;
                let mut report = String::new();
                for (id, witness) in mir.panic_risks() {
                    if filter.is_some_and(|selected| selected != id) {
                        continue;
                    }
                    let span = witness.span;
                    let file = sources
                        .file(span.file())
                        .map_err(|e| (101, e.to_string()))?;
                    let location = file
                        .location(span.start())
                        .map_err(|e| (101, e.to_string()))?;
                    writeln!(
                        report,
                        "{}:{}:{}: possible panic in {} [fn{}]",
                        file.path().display(),
                        location.line,
                        location.column,
                        mir.callees[id.0].name,
                        id.0
                    )
                    .unwrap();
                }
                if report.is_empty() {
                    report.push_str("No panic risks identified in the selected MIR bodies.\n");
                } else {
                    denied = deny_panic_risks;
                }
                report
            }
        };
        write_stdout(&dump, "MIR")?;
        return Ok(u8::from(denied));
    }
    validate_native(&sources, &unit, diagnostic_format)?;
    drop(sources);
    if command == "emit-ir" || emit == Some("llvm") {
        let target = if emit == Some("llvm") {
            version::platform().ok_or_else(|| (3, "unsupported native LLVM target".to_owned()))?
        } else {
            ir_target.unwrap_or(TargetSpec::WindowsX64Msvc)
        };
        let ir = emit_ir(&unit, target, executable).map_err(backend_error)?;
        if let Some(path) = output {
            publish(&path, |file| file.write_all(ir.text.as_bytes()))?;
            return Ok(0);
        }
        write_stdout(&ir.text, "LLVM IR")?;
        return Ok(0);
    }
    let executable = build.compile(&unit, &target_name)?;
    if command == "build" {
        let final_path = if let Some(output) = output {
            publish(&output, |file| {
                std::io::copy(&mut fs::File::open(&executable)?, file)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = file.metadata()?.permissions().mode();
                    // Add execute permission only for readers allowed by the umask.
                    file.set_permissions(fs::Permissions::from_mode(mode | ((mode & 0o444) >> 2)))?;
                }
                Ok(())
            })?;
            output
        } else {
            executable
        };
        println!("{}", final_path.display());
        return Ok(0);
    }
    let status = Command::new(&executable)
        .args(child_args)
        .status()
        .map_err(|e| (3, format!("could not execute Native program: {e}")))?;
    // Portable process API does not expose a Windows abort code as u8. Report
    // it and return nonzero; preserve ordinary 0..255 child exit codes exactly.
    match status.code() {
        Some(code) if (0..=255).contains(&code) => Ok(code as u8),
        code => {
            eprintln!("Native process terminated: {code:?}");
            Ok(1)
        }
    }
}
fn validate_native(
    sources: &SourceDatabase,
    unit: &CodegenUnit,
    diagnostic_format: RenderFormat,
) -> Result<(), Failure> {
    if let Some(source) = unit.mir().unsupported_native_array() {
        return source_failure(
            sources,
            source.span,
            1102,
            "Array element type is unsupported in native execution".into(),
            diagnostic_format,
        );
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct NativeBuild<'a> {
    graph: Option<&'a nova_driver::package::Graph>,
    profile_name: &'a str,
    optimization: OptimizationLevel,
    runtime_debug: bool,
    no_cache: bool,
    verbose: bool,
}

impl NativeBuild<'_> {
    fn compile(self, unit: &CodegenUnit, target_name: &str) -> Result<PathBuf, Failure> {
        let Self {
            graph: package_graph,
            profile_name,
            optimization,
            runtime_debug,
            no_cache,
            verbose,
        } = self;
        let target = version::platform().ok_or_else(|| {
            (
                3,
                "Native run/link requires Windows x64 MSVC or Linux x64 GNU".into(),
            )
        })?;
        let linux = target == TargetSpec::LinuxX64Gnu;
        // Entry validation happens before creating any output or invoking tools.
        let ir = emit_ir(unit, target, true).map_err(backend_error)?;
        let runtime_source = runtime::for_module(&ir.text);
        let package_manifest = package_graph.map(|g| &g.packages[&g.root]);
        let directory = work_directory(package_manifest)?;
        let object = directory.join(if linux { "module.o" } else { "module.obj" });
        let backend = LlvmBackend {
            clang: ClangTool::new(
                std::env::var_os("NOVA_CLANG").unwrap_or_else(|| OsString::from("clang")),
            ),
        };
        let options = CodegenOptions {
            object_path: object.clone(),
            optimization,
            executable: true,
        };
        if let Some(graph) = package_graph {
            artifact::PackageBuild {
                graph,
                runtime: runtime_source.as_bytes(),
                name: target_name,
                profile: profile_name,
                runtime_debug,
                no_cache,
                verbose,
            }
            .compile(&backend, unit, target, &options, &ir.text)?;
        } else {
            backend
                .codegen_unit(unit, &target, &options)
                .map_err(backend_error)?;
        }
        fs::write(directory.join("module.ll"), ir.text).map_err(|e| (3, e.to_string()))?;
        let runtime = directory.join("runtime.rs");
        fs::write(&runtime, runtime_source).map_err(|e| (3, e.to_string()))?;
        let executable = directory.join(if linux {
            "nova-program"
        } else {
            "nova-program.exe"
        });
        let rustc = std::env::var_os("NOVA_RUSTC").unwrap_or_else(|| OsString::from("rustc"));
        let object = fs::canonicalize(&object).map_err(|e| (3, e.to_string()))?;
        let libraries = unit
            .mir()
            .foreign_functions()
            .map(|function| function.library.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let mut linker = Command::new(rustc);
        if !linux {
            linker.args(libraries.iter().map(|name| format!("-l{name}")));
        }
        linker
            .arg(&runtime)
            .args(runtime_debug.then_some("-Cdebuginfo=1"))
            .args([
                "--edition=2021",
                "--crate-name=nova_stage_a_runtime",
                "--target",
                target.triple(),
                "-Cpanic=abort",
                "-Copt-level=0",
                "-C",
            ])
            .arg(format!("link-arg={}", object.display()));
        if linux {
            // GNU --as-needed considers libraries in argument order.
            for library in libraries {
                linker.arg(format!("-Clink-arg=-l{library}"));
            }
            // LLVM may lower rounding intrinsics to libm calls in the Nova object.
            linker.arg("-Clink-arg=-lm");
        } else {
            linker.args(["-C", "link-arg=/Brepro"]);
        }
        let status = linker
            .arg(format!(
                "--remap-path-prefix={}=/nova-stage-a",
                directory.display()
            ))
            .arg("-o")
            .arg(&executable)
            .output()
            .map_err(|e| (3, format!("could not invoke Rust runtime linker: {e}")))?;
        if !status.status.success() {
            return Err((
                3,
                format!(
                    "Runtime compile/link failed: {}",
                    String::from_utf8_lossy(&status.stderr)
                ),
            ));
        }
        if let Some(manifest) = package_manifest {
            manifest
                .finish_build(&directory)
                .map_err(|e| (3, format!("cannot record package build: {e}")))?;
        }
        Ok(executable)
    }
}

fn write_stdout(text: &str, description: &str) -> Result<(), Failure> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|e| (3, format!("could not write {description}: {e}")))
}

fn inspect_source(
    path: &Path,
    command: &str,
    normalized_tokens: bool,
    format: RenderFormat,
) -> Result<u8, Failure> {
    let text = nova_driver::read_source(path).map_err(|e| (1, e.to_string()))?;
    let mut sources = SourceDatabase::default();
    let file = sources.add(path, text).map_err(|e| (101, e.to_string()))?;
    inspect_loaded(&sources, file, command, normalized_tokens, format)
}

fn inspect_loaded(
    sources: &SourceDatabase,
    file: nova_source::FileId,
    command: &str,
    normalized_tokens: bool,
    format: RenderFormat,
) -> Result<u8, Failure> {
    let mut lexed = nova_lexer::lex_v02(sources, file).map_err(|e| (101, e.to_string()))?;
    if normalized_tokens || command == "ast" {
        lexed.tokens = nova_lexer::normalize_ends(&lexed.tokens);
    }
    if command == "ast" {
        let parsed = nova_parser::parse_v02(sources, file, &lexed.tokens)
            .map_err(|e| (101, e.to_string()))?;
        let dump = format!("root {}\n{}", parsed.root.index(), parsed.arena.dump());
        write_stdout(&dump, "AST")?;
        let has_parse_errors = parsed.has_errors();
        lexed.diagnostics.extend(parsed.diagnostics);
        if has_parse_errors && lexed.diagnostics.is_empty() {
            return Err((
                101,
                "parser produced an error node without a diagnostic".into(),
            ));
        }
        lexed
            .diagnostics
            .sort_by_key(|d| (d.primary.span.start(), d.code.to_string()));
    } else {
        let dump = lexed.dump(sources).map_err(|e| (101, e.to_string()))?;
        write_stdout(&dump, "tokens")?;
    }
    if lexed.has_errors() {
        return Err((1, render(sources, &lexed.diagnostics, format)?));
    }
    Ok(0)
}

fn backend_error(error: CodegenError) -> Failure {
    let code = match error {
        CodegenError::InvalidMir(_) | CodegenError::VerificationFailed { .. } => 101,
        CodegenError::InvalidEntry { .. } => 1,
        _ => 3,
    };
    (code, error.to_string())
}
fn load_hir(
    path: &Path,
    source_root: Option<&Path>,
    graph: Option<&nova_driver::package::Graph>,
    diagnostic_format: RenderFormat,
) -> Result<(SourceDatabase, nova_hir::Module), Failure> {
    let loaded = match graph {
        Some(graph) => nova_driver::load_package(path, graph),
        None => nova_driver::load(path, source_root),
    }
    .map_err(|e| (if e.code == 101 { 101 } else { 1 }, e.to_string()))?;
    let sources = loaded.sources;
    let Some(hir) = loaded.module else {
        return Err((1, render(&sources, &loaded.diagnostics, diagnostic_format)?));
    };
    Ok((sources, hir))
}

fn frontend(
    sources: &SourceDatabase,
    hir: nova_hir::Module,
    executable: bool,
    diagnostic_format: RenderFormat,
) -> Result<CodegenUnit, Failure> {
    frontend_with_dump(sources, hir, executable, diagnostic_format, None)
}

fn frontend_with_dump(
    sources: &SourceDatabase,
    hir: nova_hir::Module,
    executable: bool,
    diagnostic_format: RenderFormat,
    dump: Option<&mut String>,
) -> Result<CodegenUnit, Failure> {
    let unit = match frontend_unit_with_dump(hir, dump, |_, _| {}) {
        Ok(unit) => unit,
        Err(FrontendFailure::Diagnostics(diagnostics)) => {
            return Err((1, render(sources, &diagnostics, diagnostic_format)?))
        }
        Err(FrontendFailure::Other(error)) => return Err(error),
    };
    if executable {
        if let Err(error) = unit.executable_entry() {
            if let CodegenError::InvalidEntry {
                code,
                message,
                source: Some(source),
            } = error
            {
                return source_failure(sources, source.span, code, message, diagnostic_format);
            }
            return Err(backend_error(error));
        }
    }
    Ok(unit)
}

enum FrontendFailure {
    Diagnostics(Vec<Diagnostic>),
    Other(Failure),
}

fn frontend_unit(hir: nova_hir::Module) -> Result<CodegenUnit, FrontendFailure> {
    frontend_unit_with_dump(hir, None, |_, _| {})
}

fn frontend_unit_with_dump(
    hir: nova_hir::Module,
    dump: Option<&mut String>,
    inspect: impl FnOnce(&nova_hir::Module, &nova_typecheck::Checked),
) -> Result<CodegenUnit, FrontendFailure> {
    let analysis = nova_typecheck::analyze(hir).map_err(|e| {
        let code = if e == nova_typecheck::CheckError::UnsupportedFloatHost {
            3
        } else {
            101
        };
        FrontendFailure::Other((code, e.to_string()))
    })?;
    let nova_typecheck::Specialized {
        module: hir,
        checked,
        ..
    } = analysis.view();
    if checked.has_errors() {
        return Err(FrontendFailure::Diagnostics(
            analysis.into_parts().checked.diagnostics,
        ));
    }
    inspect(hir, checked);
    if let Some(dump) = dump {
        use std::fmt::Write;
        writeln!(dump, "root {}", hir.root().0).unwrap();
        dump.push_str(&hir.dump());
        dump.push_str("\ntyped-hir\n");
        dump.push_str(&checked.dump());
    }
    let mir = match nova_mir::lower_analysis(&analysis, false) {
        Ok(mir) => mir,
        Err(nova_mir::LoweringError::UnprovenNoPanic(errors)) => {
            let diagnostics = errors
                .into_iter()
                .map(|(declaration, source)| Diagnostic {
                    code: DiagnosticCode::new(3302).expect("effect diagnostic"),
                    severity: Severity::Error,
                    message: "cannot prove noPanic for this function".into(),
                    primary: Label {
                        span: source.span,
                        message: "operation or call may panic or is outside the verified subset"
                            .into(),
                    },
                    secondary: vec![Label {
                        span: declaration,
                        message: "declared noPanic here".into(),
                    }],
                    notes: vec![],
                    suggestions: vec![],
                })
                .collect();
            return Err(FrontendFailure::Diagnostics(diagnostics));
        }
        Err(nova_mir::LoweringError::Impure(errors)) => {
            let diagnostics = errors
                .into_iter()
                .map(|error| Diagnostic {
                    code: DiagnosticCode::new(3301).expect("effect diagnostic"),
                    severity: Severity::Error,
                    message: if error.writes_parameter {
                        "pure function may modify caller-owned state"
                    } else {
                        "pure function may perform I/O"
                    }
                    .into(),
                    primary: Label {
                        span: error.source.span,
                        message: "effect occurs here".into(),
                    },
                    secondary: vec![Label {
                        span: error.declaration,
                        message: "declared pure here".into(),
                    }],
                    notes: vec![],
                    suggestions: vec![],
                })
                .collect::<Vec<_>>();
            return Err(FrontendFailure::Diagnostics(diagnostics));
        }
        Err(nova_mir::LoweringError::InvalidMir(errors))
            if !errors.is_empty()
                && errors.iter().all(|e| {
                    matches!(
                        e.violation,
                        nova_mir::Violation::MovedRead
                            | nova_mir::Violation::UninitializedField
                            | nova_mir::Violation::RepeatedFieldInitialization
                            | nova_mir::Violation::BorrowConflict
                            | nova_mir::Violation::CaptureConflict
                            | nova_mir::Violation::EscapingSpan
                    ) && e.source.is_some()
                }) =>
        {
            let diagnostics: Vec<_> = errors
                .into_iter()
                .map(|error| {
                    let (code, message, primary, secondary) = match error.violation {
                        nova_mir::Violation::EscapingSpan => (
                            4202,
                            "returned span does not borrow from the declared source parameter",
                            "span escapes here",
                            "borrow starts here",
                        ),
                        nova_mir::Violation::CaptureConflict => (
                            4201,
                            "access conflicts with a live lambda capture",
                            "conflicting access here",
                            "capture starts here",
                        ),
                        nova_mir::Violation::BorrowConflict => (
                            4201,
                            "access conflicts with a live span",
                            "conflicting access here",
                            "borrow starts here",
                        ),
                        nova_mir::Violation::UninitializedField => (
                            4101,
                            "field is not initialized on every path reaching this use or return",
                            "field must be initialized here",
                            "field declared here",
                        ),
                        nova_mir::Violation::RepeatedFieldInitialization => (
                            3004,
                            "let field may already be initialized on an incoming path",
                            "the field can only be initialized once",
                            "let field declared here",
                        ),
                        _ => (
                            4101,
                            "use of an owned value after a move on at least one path",
                            "moved value used here",
                            "value moved here",
                        ),
                    };
                    Diagnostic {
                        code: DiagnosticCode::new(code).expect("registered ownership diagnostic"),
                        severity: Severity::Error,
                        message: message.into(),
                        primary: Label {
                            span: error.source.expect("ownership use source").span,
                            message: primary.into(),
                        },
                        secondary: error
                            .move_origin
                            .into_iter()
                            .map(|source| Label {
                                span: source.span,
                                message: secondary.into(),
                            })
                            .collect(),
                        notes: vec![],
                        suggestions: vec![],
                    }
                })
                .collect();
            return Err(FrontendFailure::Diagnostics(diagnostics));
        }
        Err(error) => return Err(FrontendFailure::Other((101, error.to_string()))),
    };
    Ok(CodegenUnit::from_verified(mir))
}

fn source_failure<T>(
    sources: &SourceDatabase,
    span: nova_source::Span,
    code: u16,
    message: String,
    format: RenderFormat,
) -> Result<T, Failure> {
    let diagnostic = Diagnostic {
        code: DiagnosticCode::new(code).expect("stable diagnostic code"),
        severity: Severity::Error,
        message: message.clone(),
        primary: Label { span, message },
        secondary: vec![],
        notes: vec![],
        suggestions: vec![],
    };
    Err((1, render(sources, &[diagnostic], format)?))
}
fn render(
    sources: &SourceDatabase,
    diagnostics: &[Diagnostic],
    format: RenderFormat,
) -> Result<String, Failure> {
    let mut result = String::new();
    for diagnostic in diagnostics {
        result.push_str(
            &nova_diagnostics::render(diagnostic, sources, format)
                .map_err(|e| (101, e.to_string()))?,
        );
        if format == RenderFormat::Plain {
            result.push('\n');
        }
    }
    if format == RenderFormat::Json && result.ends_with('\n') {
        result.pop(); // main writes the final line ending.
    }
    Ok(result)
}
fn work_directory(manifest: Option<&nova_driver::package::Manifest>) -> Result<PathBuf, Failure> {
    let root = if let Some(package) = manifest {
        package.build_root().map_err(|e| (3, e.to_string()))?
    } else {
        let root = PathBuf::from("target/nova-stage-a");
        fs::create_dir_all(&root).map_err(|e| (3, e.to_string()))?;
        root
    };
    for _ in 0..100 {
        let id = DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| (3, e.to_string()))?
            .as_nanos();
        let path = root.join(format!("{}-{stamp}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err((3, e.to_string())),
        }
    }
    Err((3, "could not create unique build directory".into()))
}
fn publish(
    destination: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> Result<(), Failure> {
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|e| (3, format!("{}: {e}", destination.display())))?;
    let result = write(&mut output).and_then(|()| output.flush());
    drop(output);
    if let Err(e) = result {
        let _ = fs::remove_file(destination);
        return Err((3, e.to_string()));
    }
    Ok(())
}
