//! A deterministic semantic oracle for formatting and native optimization.
#![cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
))]

use std::fmt::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn pinned_cache_rejects_another_valid_native_object_with_updated_checksum() {
    use nova_driver::package::artifact::hash;
    use std::fs;
    let sequence = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("pin-{}-{sequence}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    let root = root.canonicalize().unwrap();
    fs::write(
        root.join("nova.toml"),
        include_str!("../../../examples/packages/app/nova.toml")
            .split("[dependencies]")
            .next()
            .unwrap(),
    )
    .unwrap();
    let run = |cache: &str, message: &str, pin: Option<&str>, state: &str| {
        let dir = root.join(cache);
        fs::create_dir_all(&dir).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        fs::write(
            root.join("src/main.nova"),
            format!("func main() {{ print(\"{message}\") }}"),
        )
        .unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_nova"));
        command
            .current_dir(&root)
            .env("NOVA_OBJECT_CACHE", &dir)
            .env_remove("NOVA_OBJECT_CACHE_PIN")
            .args(["run", "--manifest-path", "nova.toml", "--offline", "-v"]);
        if let Some(pin) = pin {
            command.env("NOVA_OBJECT_CACHE_PIN", pin);
        }
        let result = command.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, format!("{message}\n").as_bytes());
        assert_eq!(
            String::from_utf8_lossy(&result.stderr).trim(),
            format!("object cache: {state}")
        );
        let mut records = fs::read_dir(dir.join("nova-objects-v1")).unwrap();
        let path = records.next().unwrap().unwrap().path();
        assert!(records.next().is_none());
        path
    };
    let path = run("original", "first", None, "miss");
    let metadata = fs::read(
        fs::read_dir(root.join("target/nova-build-v1"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
            .join("module.metadata.json"),
    )
    .unwrap();
    let pin = hash(&metadata);
    run("original", "first", Some(&pin), "hit");
    let alternate = fs::read(run("alternate", "other", None, "miss")).unwrap();
    let replacement = &alternate[alternate.iter().position(|&b| b == b'\n').unwrap() + 1..];
    let original = fs::read(&path).unwrap();
    let object = original.strip_prefix(metadata.as_slice()).unwrap();
    assert_ne!(hash(object), hash(replacement));
    let mut substituted = String::from_utf8(metadata)
        .unwrap()
        .replace(&hash(object), &hash(replacement))
        .into_bytes();
    assert_ne!(hash(&substituted), pin);
    substituted.extend_from_slice(replacement);
    fs::write(&path, &substituted).unwrap();
    run("original", "first", Some(&pin), "miss");
    assert_eq!(fs::read(path).unwrap(), substituted);
}

const PRELUDE: &str = r#"// nova: 0.2
struct Point { let x:int }
struct Marker {
    let value: int
    drop { println("drop {self.value}") }
}

func mark(value: int) -> int { println("arg {value}"); return value }
func fail(value: int) -> Result<int, int> { return Result::Error(value) }

func sample(a: int, b: int, stop: bool) -> Result<int, int> {
    let first = Marker(a)
    let second = Marker(b)
    let values = [a, b]
    if stop || mark(-1) == 0 {
        let early = try fail(a + b)
    }
    return Result::Success(values[0] * values[1] - b)
}

func display(value: Result<int, int>) {
    match value {
        Result::Success(n) => { println("성공 🙂 {n}") },
        Result::Error(n) => { println("오류 🙂 {n}") },
    }
}

func main() {
"#;

fn cases(seed: u32) -> (String, String) {
    let mut source = PRELUDE.to_owned();
    source.push_str(
        r#"
    println($"{{{mark(8) + 1}}} {mark(9)}")
    println($"{{ok}}")
    let lo:int64 = -9223372036854775808
    let hi:uint64 = 18446744073709551615
    let small:int8 = -7
    let byteMax:uint8 = 255
    println($"🙂 {small:04} {byteMax:02} {lo:021} {hi:01} {0:064}")
    println($"{mark(value: 3):03} {true ? mark(4) : mark(5):04} {true}")
    let full: Option<Point> = Option::Some(Point(11))
    let missing: Option<Point> = none
    let read = full?.x ?? mark(998)
    let alt = missing?.x ?? 42
    println("{read} {alt}")
    var maybe: Option<int> = none
    maybe ??= mark(20)
    maybe ??= mark(21)
    let joined = maybe ?? mark(22)
    let empty: Option<int> = none
    let alternate = empty ?? maybe ?? mark(23)
    let fallback = empty ?? mark(24)
    println("{joined} {alternate} {fallback}")
    const lazy = true ? 3 : 5 / 0
    let selected = false ? mark(12) : true ? mark(13) : mark(14)
    let text = selected == 13 ? "chosen" : "wrong"
    println("{lazy} {selected} {text}")
    var numbers = [6,7]
    let old = numbers[mark(1)]++
    let current = --numbers[mark(1)]
    var count = 1
    let before = count--
    ++count
    println("{old} {current} {before} {count}")
    const pow = 2 ** 3 ** 2
    const frac = 2.0 ** -3.0
    var power = 3
    power **= 4
    let base = 2.0
    println("{pow} {power} {-2 ** 2} {base ** -3.0 == frac} {0 ** 0}")
    var slots = [5, 8]
    slots[mark(0)] += mark(4)
    var flags = slots[0]
    flags <<= 2
    flags |= 3
    flags >>= 1
    flags &= 15
    flags ^= 1
    flags *= 6
    flags /= 2
    flags -= 1
    flags %= 4
    println("{slots[0]} {flags}")
    let path = r"C:\nova\{file}"
    println(path)
    let nested: Option<Option<int8>> = Option::Some(none)
    const mask: uint8 = ~0
    const shifted = -8 >> 2
    let high: uint8 = 128
    let n = -8
    println("{mask} {shifted} {high >> 1} {high << 1} {n >> 2} {~n & 3 ^ 1 | 16} {1 << 2 + 1}")
"#,
    );
    let mut expected = String::from(
        "arg 8\narg 9\n{9} 9\n{ok}\n🙂 -007 255 -09223372036854775808 18446744073709551615 0000000000000000000000000000000000000000000000000000000000000000\narg 3\narg 4\n003 0004 true\n11 42\narg 20\narg 24\n20 20 24\narg 13\n3 13 chosen\narg 1\narg 1\n7 7 1 1\n512 81 -4 true 1\narg 0\narg 4\n9 1\nC:\\nova\\{file}\n255 -2 64 0 -2 18 8\n",
    );
    source.push_str(
        r##"    println(r#"{"id": 3}
second"#)
"##,
    );
    expected.push_str("{\"id\": 3}\r\nsecond\n");
    let literal = "🙂 한글 {ignored}  \r\n  \"quoted\"# \nend\\n";
    source.push_str("    let rawText = r##\"");
    source.push_str("__MIXED_RAW_LITERAL__");
    source.push_str("\"##\n");
    source.push_str(
        r#"    println($"outer {mark(5)} {$"inner {mark(6):03} {rawText}"} {mark(7):02}")
"#,
    );
    expected.push_str("arg 5\narg 6\narg 7\nouter 5 inner 006 ");
    expected.push_str(literal);
    expected.push_str(" 07\n");
    // More implicit operands than the scratch budget, followed by a forced width.
    source.push_str("    println($\"");
    source.push_str(&"{small}".repeat(18));
    source.push_str("{small:05}\")\n");
    expected.push_str(&"-7".repeat(18));
    expected.push_str("-0007\n");
    let mut state = seed;
    let mut operand = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((state >> 16) % 127) as i32 - 63
    };
    for index in 0..32 {
        let a = operand();
        let b = operand();
        let stop = index % 2 == 0;
        let reverse = index % 4 >= 2;
        let arguments = if reverse {
            writeln!(expected, "arg {b}\narg {a}").unwrap();
            format!("b:mark({b}),a:mark({a})")
        } else {
            writeln!(expected, "arg {a}\narg {b}").unwrap();
            format!("a:mark({a}),b:mark({b})")
        };
        writeln!(
            source,
            "\tdisplay /* outer /* nested */ comment */ (sample({arguments},stop:{stop}))"
        )
        .unwrap();
        if !stop {
            writeln!(expected, "arg -1").unwrap();
        }
        writeln!(expected, "drop {b}\ndrop {a}").unwrap();
        if stop {
            writeln!(expected, "오류 🙂 {}", a + b).unwrap();
        } else {
            writeln!(expected, "성공 🙂 {}", a * b - b).unwrap();
        }
    }
    source.push_str("}\n");
    let source = source
        .replace('\n', "\r\n")
        .replace("__MIXED_RAW_LITERAL__", literal);
    (source, expected)
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn generated_programs_preserve_observable_behavior_across_formatting_and_profiles() {
    let seed = 421031;
    let (source, expected) = cases(seed);
    let sequence = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("{seed}-{}-{sequence}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for name in ["original", "formatted"] {
        std::fs::write(root.join(format!("{name}.nova")), &source).unwrap();
        std::fs::write(root.join(format!("{name}.stdout.txt")), &expected).unwrap();
    }
    let nova = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "seed {seed}, directory {}, {args:?}\n{}\n{}",
            root.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    nova(&["fmt", "formatted.nova"]);
    assert_ne!(
        std::fs::read_to_string(root.join("formatted.nova")).unwrap(),
        source
    );
    nova(&["fmt", "--check", "formatted.nova"]);
    for profile in ["debug", "release"] {
        nova(&[
            "test",
            "original.nova",
            "formatted.nova",
            "--profile",
            profile,
            "--timeout-ms",
            "45000",
        ]);
        for (expr, reason) in [
            ("2 ** -1", "invalid exponent"),
            ("2 ** 31", "overflow"),
            ("2.0 ** 0.5", "invalid exponent"),
        ] {
            std::fs::write(
                root.join("power.nova"),
                format!("func main(){{print(\"{{{expr}}}\")}}"),
            )
            .unwrap();
            let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&root)
                .args(["run", "power.nova", "--profile", profile])
                .output()
                .unwrap();
            let message = String::from_utf8_lossy(&run.stderr);
            assert!(
                !run.status.success() && message.contains(reason),
                "{expr}: {message}"
            );
        }
        for (expr, site, index, reason) in [
            (
                "nums[mark(1)]++",
                "nums[mark(1)]",
                1,
                "Array index out of bounds",
            ),
            (
                "--nums[mark(-1)]",
                "nums[mark(-1)]",
                -1,
                "Array index out of bounds",
            ),
            ("++nums[mark(0)]", "++nums[mark(0)]", 0, "Int32 overflow"),
        ] {
            let source=format!("// nova: 0.2\nfunc mark(i:int)->int{{println(i);return i}}\nfunc main(){{var nums=[2147483647];let result={expr};println(result)}}");
            let start = source.find(site).unwrap();
            let end = start + site.len();
            std::fs::write(root.join("update.nova"), source).unwrap();
            let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&root)
                .args(["run", "update.nova", "--profile", profile])
                .output()
                .unwrap();
            assert!(!run.status.success(), "{expr}");
            assert_eq!(run.stdout, format!("{index}\n").as_bytes(), "{expr}");
            let message = String::from_utf8_lossy(&run.stderr);
            assert!(
                message.contains(&format!("{reason} at file#0:{start}..{end}")),
                "{expr}: {message}"
            );
        }
        for expr in ["1 << count", "1 >> count"] {
            for count in [-1, 32] {
                let source = format!("func main(){{let count = {count}; print(\"{{{expr}}}\")}}");
                let start = source.find(expr).unwrap();
                let end = start + expr.len();
                std::fs::write(root.join("invalid.nova"), source).unwrap();
                let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                    .current_dir(&root)
                    .args(["run", "invalid.nova", "--profile", profile])
                    .output()
                    .unwrap();
                assert!(!run.status.success());
                let message = String::from_utf8_lossy(&run.stderr);
                assert!(
                    message.contains(&format!(
                        "shift count outside integer width at file#0:{start}..{end}"
                    )),
                    "{message}"
                );
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn edition_output_separates_streams_and_keeps_legacy_module_newlines() {
    let sequence = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("output-{sequence}"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("legacy.nova"),
        r#"public func legacy(){ print("old") }"#,
    )
    .unwrap();
    std::fs::write(
        root.join("main.nova"),
        r#"// nova: 0.2
use legacy::legacy
func main(){
print("새")
print(42)
flush()
println()
legacy()
println(true)
eprint("오류")
flush()
flush()
eprintln(7)
eprintln()
}"#,
    )
    .unwrap();
    for profile in ["debug", "release"] {
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([
                "run",
                "main.nova",
                "--source-root",
                ".",
                "--profile",
                profile,
            ])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(run.stdout, "새42\nold\ntrue\n".as_bytes());
        assert_eq!(run.stderr, "오류7\n\n".as_bytes());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires Clang 21.1.8 and the host linker"]
fn manifest_edition_cache_and_migration_preserve_program_output() {
    use std::fs;
    let sequence = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("edition-{}-{sequence}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    let root = root.canonicalize().unwrap();
    let manifest = include_str!("../../../examples/packages/app/nova.toml")
        .split("[dependencies]")
        .next()
        .unwrap();
    let set_edition = |edition: &str| {
        fs::write(
            root.join("nova.toml"),
            manifest.replace("edition = \"0.1\"", &format!("edition = \"{edition}\"")),
        )
        .unwrap()
    };
    let main = root.join("src/main.nova");
    let helper = root.join("src/helper.nova");
    let cache = root.join("cache");
    fs::create_dir(&cache).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&cache, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let nova = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .env("NOVA_OBJECT_CACHE", &cache)
            .env_remove("NOVA_OBJECT_CACHE_PIN")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        out
    };
    let run = || nova(&["run", "--manifest-path", "nova.toml", "--offline", "-v"]);
    fs::write(
        &main,
        "use helper::show\nfunc main(){show();print(\"7\")}\n",
    )
    .unwrap();
    fs::write(&helper, "public func show(){print(\"3\")}\n").unwrap();
    set_edition("0.1");
    let baseline = run();
    assert_eq!(baseline.stdout, b"3\n7\n");
    set_edition("0.2");
    let modern = run();
    assert_eq!(modern.stdout, b"37");
    assert!(String::from_utf8_lossy(&modern.stderr).contains("object cache: miss"));
    set_edition("0.1");
    assert_eq!(run().stdout, baseline.stdout);
    for name in ["src/helper.nova", "src/main.nova"] {
        let args = ["fix", name, "--migrate"];
        nova(&args);
        let first = fs::read(root.join(name)).unwrap();
        nova(&args);
        assert_eq!(first, fs::read(root.join(name)).unwrap());
    }
    assert_eq!(run().stdout, baseline.stdout);
    set_edition("0.2");
    assert_eq!(run().stdout, baseline.stdout);
    fs::write(&main, r#"func main(){println($"value {7:04}")}"#).unwrap();
    assert_eq!(run().stdout, b"value 0007\n");

    // A package-level migration preserves legacy unary operators and newlines.
    set_edition("0.1");
    let original = "use helper::show\nfunc main(){show();let x=7;print(\"{++x} {--x}\")}\n";
    let library = "public func show(){print(\"legacy\")}\n";
    fs::write(&main, original).unwrap();
    fs::write(&helper, library).unwrap();
    let expected = run().stdout;
    assert_eq!(expected, b"legacy\n7 7\n");
    let args = [
        "fix",
        "--manifest-path",
        "nova.toml",
        "--offline",
        "--migrate",
        "--include-modules",
    ];
    nova(&args);
    let migrated = (fs::read(&main).unwrap(), fs::read(&helper).unwrap());
    nova(&args);
    assert_eq!(
        migrated,
        (fs::read(&main).unwrap(), fs::read(&helper).unwrap())
    );
    set_edition("0.2");
    assert_eq!(run().stdout, expected);
    // Simulate restoring the previous source snapshot and manifest.
    fs::write(&main, original).unwrap();
    fs::write(&helper, library).unwrap();
    set_edition("0.1");
    assert_eq!(run().stdout, expected);
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires Clang 21.1.8 and a supported native linker"]
fn productivity_examples_match_their_golden_output() {
    use std::fs;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/v02")
        .canonicalize()
        .unwrap();
    let temp = std::env::temp_dir().join(format!(
        "nova-v02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&temp).unwrap();
    let input = temp.join("input.txt");
    let data = "Nova\r\n한글🙂\nsecond chunk";
    fs::write(&input, data).unwrap();
    let main = temp.join("src");
    fs::create_dir(&main).unwrap();
    for file in ["nova.toml", "src/main.nova", "src/pricing.nova"] {
        fs::copy(root.join("package").join(file), temp.join(file)).unwrap();
    }
    for profile in ["debug", "release"] {
        let run = |args: &[&str]| {
            let out = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&temp)
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            out.stdout
        };
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
        cmd.current_dir(&temp).arg("test");
        for name in [
            "../v03/01_hello_world",
            "../v03/06_math_calculator",
            "../v03/07_array_operations",
            "../v03/08_dynamic_list",
            "../v03/03_string_processing",
            "../v03/04_unicode_korean",
            "../v03/09_option_result",
            "../v03/10_error_propagation",
            "../v03/11_defer_cleanup",
            "../v03/12_using_file",
            "../v03/18_generic_collection",
            "../v03/19_memory_safety",
            "calculator",
            "todo_list",
            "list_visits",
            "captured_visits",
            "span_visits",
            "map_visits",
            "generic_visits",
            "recursive_visits",
            "mutual_visits",
            "student_management",
            "inventory_system",
            "vector_math",
            "collections",
            "object_oriented",
            "generic_library",
            "game_simulation",
            "file_processor",
            if cfg!(windows) {
                "c_interop/windows"
            } else {
                "c_interop/linux"
            },
        ] {
            assert!(root.join(format!("{name}.stdout.txt")).is_file());
            cmd.arg(root.join(format!("{name}.nova")));
        }
        let out = cmd
            .args(["--profile", profile, "--timeout-ms", "45000", "--jobs", "2"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            run(&[
                "run",
                "--manifest-path",
                "nova.toml",
                "--offline",
                "--profile",
                profile
            ]),
            fs::read(root.join("package/src/main.stdout.txt")).unwrap()
        );
        let using_file = root.join("../v03/12_using_file.nova");
        assert_eq!(
            run(&[
                "run",
                using_file.to_str().unwrap(),
                "--profile",
                profile,
                "--",
                "input.txt",
                "scratch.txt"
            ]),
            b"1\nleaving\nfalse\n1\nleaving\nfalse\ntrue\nleaving\ntrue\n"
        );
        let file = root.join("file_processor.nova");
        assert_eq!(
            run(&[
                "run",
                file.to_str().unwrap(),
                "--profile",
                profile,
                "--",
                "input.txt"
            ]),
            format!("bytes={}\n", data.len()).as_bytes()
        );
    }
    fs::remove_dir_all(temp).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn qualified_module_calls_use_project_definitions() {
    let sequence = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("qualified-{sequence}"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("math.nova"),
        "public func twice(n:int)->int{return n+n}",
    )
    .unwrap();
    std::fs::write(root.join("main.nova"),"// nova: 0.2\nuse math\nuse math as m\nuse math::twice\nfunc main(){println(math::twice(m::twice(twice(2))))}").unwrap();
    for profile in ["debug", "release"] {
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args([
                "run",
                "main.nova",
                "--source-root",
                ".",
                "--profile",
                profile,
            ])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(run.stdout, b"16\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_queries_distinguish_units_and_whitespace() {
    check_native_program(
        r#"// nova: 0.2
pure func blank(s:string)->bool{return s.isBlank()}
pure func size(s:string)->uint64{return s.length()}
func main(){
    let s="A\u{d55c}\u{65e5}\u{1f642}e\u{301}"
    let scalars: Array<char> = s.chars()
    println(scalars.length())
    println(scalars[1])
    println(scalars[3])
    let empty = "".chars()
    println(empty.length())
    let owned = "日".concat("A").chars()
    println(owned[0])
    println(size(s))
    println(s.scalarLength())
    println(s.byteLength())
    println(s.graphemeLength())
    println(blank(""))
    println(blank(" \u{3000}\u{a0}"))
    println(blank("  \u{d55c} "))
    println(blank("\u{200b}"))
    println(blank("\0"))
    println("".length())
    println(" ".isEmpty())
    println(" ".concat("\u{3000}").isBlank())
}"#,
        "6\n한\n🙂\n0\n日\n6\n6\n14\n5\ntrue\ntrue\nfalse\nfalse\nfalse\n0\nfalse\ntrue\n",
    );
}

fn check_native_program(source: &str, expected: &str) {
    for profile in ["debug", "release"] {
        let run = run_native_profile(source, profile);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8(run.stdout).unwrap(), expected);
    }
}

fn run_native_profile(source: &str, profile: &str) -> std::process::Output {
    // Keep generated object paths below the Windows linker path limit.
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!(
            "u-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.nova"), source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .current_dir(&root)
        .args([
            "run",
            "main.nova",
            "--source-root",
            ".",
            "--profile",
            profile,
        ])
        .output()
        .unwrap()
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn fixed_array_inline_values_keep_length_and_check_indices() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var a:FixedArray<int,3>=[1,2,3]
    match a.first(){Option::Some(s)=>{println(s[0])},none=>{}}
    match a.last(){Option::Some(s)=>{println(s[0])},none=>{}}
    match a.get(1){Option::Some(s)=>{println(s[0])},none=>{}}
    match a.get(-1){Option::Some(s)=>{},none=>{println("missing")}}
    match a.getChange(1){Option::Some(s)=>{s[0]=7},none=>{}}
    let w=a.asSpan()
    w[2]=9
    println(a.slice(1,3)[0])
    println(a.skip(2)[0])
    println(a.take(8).length())
    println(a.asReadOnlySpan()[2])
    for x in a.iter(){println(x)}
    let slot=a.changeAt(2)
    slot[0]=6
    println(a.readAt(2)[0])
    let z:FixedArray<bool,0>=[]
    match z.last(){Option::Some(s)=>{},none=>{println("empty")}}
    println(z.slice(0,0).length())
}"#,
        "1\n3\n2\nmissing\n7\n9\n3\n9\n1\n7\n9\n6\nempty\n0\n",
    );

    check_native_program(
        r#"// nova: 0.2
func main(){
    let a:FixedArray<int,2>=[7,9]
    var b:FixedArray<int,3>=[0,0,5]
    println(a.copyTo(change b))
    println(b[1])
    println(b[2])
    println(b.copyTo(change b))
    var dst=[1,2,3]
    let before=dst.clone()
    println(a.copyTo(change dst))
    println(dst[0])
    println(before[0])
    println(a.copyTo(dst.asSpan().slice(1,3)))
    println(dst[2])
    println(dst.slice(1,3).copyTo(change b))
    println(b[0])
    println(dst.copyTo(change b))
    println(b[2])
    var small:FixedArray<int,1>=[42]
    println(a.copyTo(change small))
    println(small[0])
    let z:FixedArray<int,0>=[]
    println(z.copyTo(change small))
    println(small[0])
}"#,
        "true\n9\n5\ntrue\ntrue\n7\n1\ntrue\n9\ntrue\n7\ntrue\n9\nfalse\n42\ntrue\n42\n",
    );

    check_native_program(
        r#"// nova: 0.2
func edit(change a:FixedArray<int,4>){
    println(a.set(1,-3))
    a.sort()
    println(a[0])
    println(a[3])
    a.reverse()
    println(a[0])
    println(a.swap(0,3))
    println(a[0])
}
func main(){
    var a:FixedArray<int,4>=[8,0,5,5]
    let snapshot=a.clone()
    edit(change a)
    println(a.set(-1,9))
    println(a.set(4,9))
    println(a.swap(0,4))
    println(a[0])
    println(snapshot[1])
    a.fill(a[2])
    println(a[0])
    println(a[3])
    var empty:FixedArray<bool,0>=[]
    empty.reverse()
    empty.sort()
    empty.fill(true)
    println(empty.set(0,false))
    println(empty.swap(0,0))
    var bytes:FixedArray<uint8,1>=[0]
    bytes.fill(255)
    bytes.reverse()
    bytes.sort()
    println(bytes.swap(0,0))
    println(bytes[0])
}"#,
        "true\n-3\n8\n8\ntrue\n-3\nfalse\nfalse\nfalse\n-3\n0\n5\n5\nfalse\nfalse\ntrue\n255\n",
    );

    check_native_program(
        r#"// nova: 0.2
func showIndex(x:Option<uint64>){
match x {
Option::Some(i)=>{println(i)}
none=>{println("missing")}
}
}
func make()->FixedArray<int,3>{return [4,5,6]}
func pick<T>(a:FixedArray<T,3>,i:int)->T{return a[i]}
func identity<T>(x:T)->T{return x}
func update(change x:FixedArray<int,3>,i:int){x[i]=9}
func main(){
    var a:FixedArray<int,3>=make()
    let b=identity(a.clone())
    update(change a,1)
    println(pick(a,1))
    println(pick(b,1))
    println(b.length())
    let z:FixedArray<bool,0>=[]
    println(z.isEmpty())
    let flags:FixedArray<bool,3>=[true,false,true]
    println(pick(flags,2))
    let bytes:FixedArray<uint8,2>=[0,255]
    println(bytes[1])
    let letters:FixedArray<char,1>=['한']
    println(letters[0])
    let f:FixedArray<float64,2>=[1.5,2.5]
    println(f[1])
    println(f.contains(2.5))
    println(z.contains(false))
    showIndex(z.binarySearch(true))
    showIndex(flags.indexOf(true))
    showIndex(flags.lastIndexOf(true))
    showIndex(bytes.binarySearch(255))
    showIndex(make().indexOf(7))
}"#,
        "9\n5\n3\ntrue\ntrue\n255\n한\n2.5\ntrue\nfalse\nmissing\n0\n2\n1\nmissing\n",
    );
    for statement in ["println(x[-1])", "x[2]=0", "println(z[0])"] {
        let program=format!("// nova: 0.2\nfunc main(){{var x:FixedArray<int,2>=[1,2];let z:FixedArray<int,0>=[];{statement};println(99)}}");
        for profile in ["debug", "release"] {
            let out = run_native_profile(&program, profile);
            assert!(
                !out.status.success()
                    && out.stdout.is_empty()
                    && String::from_utf8_lossy(&out.stderr).contains("Array index out of bounds"),
                "{profile} {statement}: {out:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn core_assert_and_panic_report_the_original_call() {
    check_native_program("// nova: 0.2\nfunc probe()->bool{println(7);return true}func main(){assert(probe());println(8)}","7\n8\n");
    check_native_program("// nova: 0.2\nfunc assert(x:int)->int{return x}func panic(x:int)->int{return x}func main(){print(assert(panic(7)))}","7");
    for (call, reason) in [
        ("assert(false)", "assertion failed"),
        (r#"panic("stop")"#, "stop"),
    ] {
        let source = format!("// nova: 0.2\nfunc main(){{{call};println(99)}}");
        let start = source.find(call).unwrap();
        for profile in ["debug", "release"] {
            let out = run_native_profile(&source, profile);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{profile} {out:?}"
            );
            assert!(
                err.contains(&format!(
                    "Nova panic: {reason} at file#0:{start}..{}",
                    start + call.len()
                )),
                "{profile}: {err}"
            );
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn forced_extraction_reports_call_span_without_printing_payload() {
    for profile in ["debug", "release"] {
        for (binding, call, reason, message) in [
            (
                "Option<int> = none",
                "v.unwrap()",
                "expected Some, found None",
                None,
            ),
            (
                "Option<int> = none",
                "v.expect(\"missing item\")",
                "expected Some, found None",
                Some("missing item"),
            ),
            (
                "Result<int,string> = Result::Error(\"private-data\")",
                "v.unwrap()",
                "expected Success, found Error",
                None,
            ),
            (
                "Result<int,string> = Result::Error(\"private-data\")",
                "v.expect(\"failed request\")",
                "expected Success, found Error",
                Some("failed request"),
            ),
            (
                "Result<int,int> = Result::Success(5)",
                "v.unwrapErr()",
                "expected Error, found Success",
                None,
            ),
        ] {
            let source =
                format!("// nova: 0.2\nfunc main() {{ let v: {binding}\n println({call}) }}");
            let start = source.find(call).unwrap();
            let end = start + call.len();
            let out = run_native_profile(&source, profile);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{profile} {source} {out:?}"
            );
            assert!(
                stderr.contains(&format!("Nova panic: {reason} at file#0:{start}..{end}")),
                "{profile} {stderr}"
            );
            assert!(!stderr.contains("private-data"));
            if let Some(msg) = message {
                assert_eq!(
                    stderr.lines().filter(|line| *line == msg).count(),
                    1,
                    "{stderr}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_search_matches_exact_sequences() {
    check_native_program(
        r#"// nova: 0.2
pure func probe(s:string,p:string)->bool{return s.contains(p)}
func report(s:string,p:string){
    print(probe(s,p))
    print(s.startsWith(p))
    println(s.endsWith(p))
}
func main(){
    report("한🙂日","🙂")
    report("한🙂日","한🙂")
    report("한🙂日","🙂日")
    report("ABC","abc")
    report("","")
    report("🙂","")
    report("","x")
    report("e\u{301}","é")
    report("e\u{301}","\u{301}")
    report("A\0B","\0B")
    report("한".concat("日"),"한".concat("日"))
}"#,
        concat!(
            "truefalsefalse\ntruetruefalse\ntruefalsetrue\nfalsefalsefalse\n",
            "truetruetrue\ntruetruetrue\nfalsefalsefalse\nfalsefalsefalse\n",
            "truefalsetrue\ntruefalsetrue\ntruetruetrue\n"
        ),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_match_positions_and_counts() {
    check_native_program(
        r#"// nova: 0.2
func report(s:string,p:string){
    let first=s.indexOf(p)
    let last=s.lastIndexOf(p)
    let count=s.count(p)
    println("{first.unwrapOr(99)} {last.unwrapOr(99)} {count}")
}
func main(){
    report("한🙂日🙂","🙂")
    report("aaa","aa")
    report("ababa","aba")
    report("🙂日","")
    report("","")
    report("","x")
    report("e\u{301}é","é")
    report("x\0x\0","\0")
    report("한".concat("한"),"한")
}"#,
        "1 3 2\n0 1 1\n0 2 1\n0 2 3\n0 0 1\n99 99 0\n2 2 1\n1 3 2\n0 1 2\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_transforms_preserve_clusters() {
    check_native_program(
        r#"// nova: 0.2
pure func flip(s:string)->string{return s.reverse()}
func main(){
    let s="  한ß  "
    println(s.toUpper())
    println(s.trimStart())
    println(s.trimEnd())
    println(s.trim().toUpper().reverse())
    println("İ".toLower())
    println("　Ａ\u{a0}".trim())
    println(flip("Ae\u{301}👩‍💻한"))
    println(flip("").isEmpty())
    println("　 ".trim().isEmpty())
    println("Ab".concat("Ｃ").toLower())
    println(s)
}"#,
        "  한SS  \n한ß  \n  한ß\nSS한\ni\u{307}\nＡ\n한👩‍💻e\u{301}A\ntrue\ntrue\nabｃ\n  한ß  \n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_replacement_and_repetition() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    let s="aaaaa"
    println(s.replace("aa","b"))
    println(s.replaceFirst("aa","b"))
    println("한🙂".replace("","-"))
    println("한🙂".replaceFirst("","-"))
    println("".replace("","!"))
    println("x".replace("x","xx"))
    println("A\0B".replace("\0",""))
    println("abc".replaceFirst("X","Y"))
    println("한".concat("🙂").repeat(3))
    println("x".repeat(0).isEmpty())
    println("".repeat(1000000000).isEmpty())
    println("a".repeat(5).replace("aa","한").reverse())
    println(s)
}"#,
        "bba\nbaaa\n-한-🙂-\n-한🙂\n!\nxx\nAB\nabc\n한🙂한🙂한🙂\ntrue\ntrue\na한한\naaaaa\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_split_and_lines_own_their_fields() {
    check_native_program(
        r#"// nova: 0.2
func parts()->Array<string>{return "한::".concat("::日::").split(":".concat(":"))}
func main(){
    let original=parts()
    let a=take original
    println(a.length())
    println(a[0])
    println(a[1].isEmpty())
    println(a[2])
    println(a[3].isEmpty())
    let b="한🙂".split("")
    println(b.length())
    println(b[2])
    let c="".split(",")
    println(c.length())
    let d="".lines()
    println(d.length())
    let rows="one\r\n\n세\n".lines()
    println(rows.length())
    println(rows[0])
    println(rows[1].isEmpty())
    println(rows[2])
    let tail="a\r".lines()
    println(tail[0].length())
}"#,
        "4\n한\ntrue\n日\ntrue\n4\n🙂\n1\n0\n3\none\ntrue\n세\n2\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_split_once_returns_owned_pair() {
    check_native_program(
        r#"// nova: 0.2
pure func pair(s:string,p:string)->Option<(string,string)>{return s.splitOnce(p)}
func report(s:string,p:string){
    let result=pair(s,p)
    match take result {
        Option::Some(parts) => {
            println("[{parts.0}][{parts.1}]")
        }
        none => { println("missing") }
    }
}
func main(){
    report("한::日::🙂","::")
    report("abc","x")
    report("한🙂","")
    report("","")
    report("","x")
    report(":a",":")
    report("a:",":")
    report("a\0b","\0")
    let owned="A".concat("🙂B").splitOnce("🙂")
    match take owned {
        Option::Some(parts) => {
            println(parts.0.concat(parts.1))
        }
        none => { println("unexpected") }
    }
}"#,
        "[한][日::🙂]\nmissing\n[][한🙂]\n[][]\nmissing\n[][a]\n[a][]\n[a][b]\nAB\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_join_borrows_fields() {
    check_native_program(
        r#"// nova: 0.2
pure func combine(a:Array<string>)->string{return "🙂".join(a)}
func main(){
    var a: Array<string> = ["한","","日"]
    let result=combine(a)
    println(a[0])
    a[0]="changed"
    println(result)
    println("".join(a))
    println("-".join("".lines()).isEmpty())
    println("::".join(["solo"]))
    println("::".join("::a::::b::".split("::")))
    println("A".concat("B").join(["1","2","3"]))
    println("\0".join(["x","y"]).length())
    println(",".join([]).isEmpty())
}"#,
        "한\n한🙂🙂日\nchanged日\ntrue\nsolo\n::a::::b::\n1AB2AB3\n3\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_scalar_ranges_distinguish_bytes_and_counts() {
    check_native_program(r#"// nova: 0.2
func show(result:Result<string,BoundaryError>){
    match result {
        Result::Success(value)=>{println("[{value}]")}
        Result::Error(error)=>{
            match error {
                BoundaryError::InvalidRange=>{println("range")}
                BoundaryError::NotCharBoundary=>{println("boundary")}
            }
        }
    }
}
func main(){
    let s="A한🙂e\u{301}日"
    show(s.slice(1,3))
    show(s.substring(1,3))
    show(s.sliceBytes(1,3))
    show(s.sliceBytes(1,8))
    show(s.slice(4,5))
    show(s.slice(s.length(),s.length()))
    show(s.substring(s.length(),0))
    show("".slice(0,0))
    show(s.slice(3,2))
    show(s.slice(0,7))
    show(s.substring(7,0))
    show(s.substring(1,18446744073709551615))
    show("🙂".concat("한").substring(0,2))
    let nul="x\0y".slice(1,2)
    println((take nul).unwrap().byteLength())
}"#, "[한🙂]\n[한🙂e]\nboundary\n[한🙂]\n[\u{301}]\n[]\n[]\n[]\nrange\nrange\nrange\nrange\n[🙂한]\n1\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_padding_counts_scalars() {
    check_native_program(
        r#"// nova: 0.2
pure func pad(s:string,n:uint64,c:char)->string{return s.padRight(n,c)}
func main(){
    let s="한🙂"
    println(s.padLeft(4))
    println(s.padRight(4).concat("!"))
    println(s.padLeft(7,'日'))
    println(pad(s,5,'🙂'))
    println("e\u{301}".padLeft(3,'.'))
    println("".padLeft(3,'x'))
    println(s.padRight(0))
    println(s.padLeft(2,'x'))
    println("A".concat("B").padLeft(3,'0').toString())
    println("x".padRight(4,'\0').byteLength())
    println(s)
}"#,
        "  한🙂\n한🙂  !\n日日日日日한🙂\n한🙂🙂🙂🙂\n.e\u{301}\nxxx\n한🙂\n한🙂\n0AB\n4\n한🙂\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_utf8_owned_roundtrip_and_invalid_bytes() {
    check_native_program(r#"// nova: 0.2
pure func valid(a:Array<uint8>)->bool{return string::isValidUtf8(a)}
func main(){
    let text="한🙂"
    var data=text.toUtf8()
    println(valid(data))
    println(data.length())
    println(data[0])
    data[0]=255
    println(string::isValidUtf8(data))
    println(data[0])
    println(text)
    let original="日".concat("🙂e\u{301}").toUtf8()
    println(string::isValidUtf8(original))
    let result=string::fromUtf8(take original)
    println((take result).unwrap())
    println(string::isValidUtf8("".toUtf8()))
    println(string::isValidUtf8([65,0,66]))
    println(string::isValidUtf8([192,128]))
    println(string::isValidUtf8([237,160,128]))
    println(string::isValidUtf8([240,159,153]))
    println(string::isValidUtf8([244,144,128,128]))
    println(string::isValidUtf8([128]))
    let nul="A\0B".toUtf8()
    println(nul[1])
}"#, "true\n7\n237\nfalse\n255\n한🙂\ntrue\n日🙂e\u{301}\ntrue\ntrue\nfalse\nfalse\nfalse\nfalse\nfalse\n0\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_format_validates_templates_and_borrows_arguments() {
    check_native_program(r##"// nova: 0.2
func show(result:Result<string,uint64>){
    match result {
        Result::Success(text)=>{println(text)}
        Result::Error(offset)=>{println("error {offset}")}
    }
}
func main(){
    var args: Array<string> = ["한", "🙂"]
    let result=r"{{{}}} {}".format(args)
    args[0]="new"
    show(result)
    println(args[0])
    show(r"{}:{}".format([r"{}", "ok"]))
    show(r"{{}}".format([]))
    show(r"".format([]))
    show(r"한{}".format([]))
    show(r"🙂}".format([]))
    show(r"{0}".format(["x"]))
    show(r"日".format(["extra"]))
    show(r"{}{}".format(["x"]))
    show(r"{} {".format(["x"]))
    show(r"{}".concat("!").format(["a".concat("b")]))
    let n=7
    show(r"n={}".format([$"{n:04}"]))
}"##, "{한} 🙂\nnew\n{}:ok\n{}\n\nerror 3\nerror 4\nerror 0\nerror 3\nerror 2\nerror 3\nab!\nn=0007\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_builder_growth_and_snapshots() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var b: StringBuilder = StringBuilder::new()
    println(b.length())
    println(b.toString().isEmpty())
    b.reserve(80)
    let cap=b.capacity()
    b.append("한🙂")
    b.appendChar('日')
    let first=b.toString()
    b.appendLine("!")
    println(first)
    println(b.length())
    print(b.toString())
    for i in 0 until 64 { b.append("x") }
    println(b.capacity()==cap)
    println(b.length())
    var c=b.clone()
    c.append("y")
    println(b.length())
    println(c.length())
    println(c.toString().endsWith("xy"))
    c.appendLine()
    println(c.length())
    var moved=take c
    moved.append("!")
    println(moved.length())
}"#,
        "0\ntrue\n한🙂日\n5\n한🙂日!\ntrue\n69\n69\n70\ntrue\n71\n72\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_builder_function_boundaries() {
    check_native_program(
        r#"// nova: 0.2
func create()->StringBuilder {
    var b=StringBuilder::new()
    b.append("ab")
    return b
}
func add(change b:StringBuilder){
    b.appendChar('한')
}
func snapshot(b:StringBuilder)->string{return b.toString()}
func finish(take b:StringBuilder)->string{return b.toString()}
func main(){
    var b=create()
    let saved=snapshot(b)
    add(change b)
    println(saved)
    println(snapshot(b))
    println(finish(take b))
}"#,
        "ab\nab한\nab한\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn unicode_string_builder_edits_preserve_shared_values() {
    check_native_program(r#"// nova: 0.2
func edit(change b:StringBuilder)->bool{return b.insert(1,"한".concat("🙂"))}
func main(){
    var b=StringBuilder::new()
    println(b.remove(0,0))
    println(b.insert(0,"AB"))
    let original=b.clone()
    println(edit(change b))
    println(b.toString())
    println(original.toString())
    let saved=b.clone()
    println(b.remove(1,2))
    println(b.toString())
    println(saved.toString())
    println(b.insert(2,"!"))
    println(b.insert(3,""))
    println(b.insert(4,"?"))
    println(b.remove(1,18446744073709551615))
    println(b.remove(4,0))
    println(b.toString())
    let before=b.capacity()
    let other=b.clone()
    b.clear()
    println(b.length())
    b.append("X")
    println(b.capacity()==before)
    println(other.toString())
    println(b.insert(0,"0123456789"))
    println(b.toString())
    println(b.remove(1,10))
    println(b.toString())
}"#, "true\ntrue\ntrue\nA한🙂B\nAB\ntrue\nAB\nA한🙂B\ntrue\ntrue\nfalse\nfalse\nfalse\nAB!\n0\ntrue\nAB!\ntrue\n0123456789X\ntrue\n0\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn integer_limits_preserve_width_and_sign() {
    check_native_program(r#"// nova: 0.2
pure func lower() -> int8 { return int8::minValue() }
func main() {
    println(lower())
    println(int8::maxValue())
    println(uint8::minValue())
    println(uint8::maxValue())
    println(int16::minValue())
    println(int16::maxValue())
    println(uint16::minValue())
    println(uint16::maxValue())
    println(int32::minValue())
    println(int32::maxValue())
    println(uint32::minValue())
    println(uint32::maxValue())
    println(int64::minValue())
    println(int64::maxValue())
    println(uint64::minValue())
    println(uint64::maxValue())
    match uint::parse("4294967295") {
        Result::Success(value) => { println(value == uint::maxValue()) }
        Result::Error(error) => { println(false) }
    }
    match byte::parse("255") {
        Result::Success(value) => { println(value == byte::maxValue()) }
        Result::Error(error) => { println(false) }
    }
    println(uint::maxValue() == uint32::maxValue())
    println(byte::maxValue() == uint8::maxValue())
    println(int::maxValue() - 1)
    match int8::parse("-128") {
        Result::Success(value) => { println(value == lower()) }
        Result::Error(error) => { println(false) }
    }
}
"#,"-128\n127\n0\n255\n-32768\n32767\n0\n65535\n-2147483648\n2147483647\n0\n4294967295\n-9223372036854775808\n9223372036854775807\n0\n18446744073709551615\ntrue\ntrue\ntrue\ntrue\n2147483646\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn float_limits_are_finite_and_epsilon_is_one_ulp_at_one() {
    check_native_program(
        r#"// nova: 0.2
func main() {
    let a: float32 = float32::maxValue()
    let b: float64 = float64::maxValue()
    println(!a.isInfinite() && a == 3.4028234663852886e38 && (a * 2.0).isInfinite())
    println(!b.isInfinite() && b == 1.7976931348623157e308 && (b * 2.0).isInfinite())
    println(float32::minValue() == -a && float::maxValue() == a)
    println(float64::minValue() == -b && double::maxValue() == b)
    let x: float32 = float32::epsilon()
    let y: float64 = float64::epsilon()
    println(x == 1.1920928955078125e-7)
    println(y == 2.220446049250313e-16)
}
"#,
        "true\ntrue\ntrue\ntrue\ntrue\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn float_rounding_and_classification() {
    for width in ["float32", "float64"] {
        let source=r#"// nova: 0.2
pure func verify(x: WIDTH) -> bool {
    return x.isFinite() && x.floor() == -3.0 && x.ceil() == -2.0 && x.round() == -3.0 && x.trunc() == -2.0 && x.fract() == -0.5
}
func main() {
    let p: WIDTH = 2.5
    let q: WIDTH = 2.25
    let z: WIDTH = -0.0
    let inf: WIDTH = -1.0 / 0.0
    let nan: WIDTH = 0.0 / 0.0
    println(verify(-p))
    println(p.round() == 3.0 && q.round() == 2.0 && q.floor() == 2.0 && q.ceil() == 3.0 && q.fract() == 0.25)
    println(z.isFinite() && 1.0 / z.round() == inf && 1.0 / z.trunc() == inf)
    println(!inf.isFinite() && !(-inf).isFinite() && inf.floor() == inf && inf.ceil() == inf && inf.round() == inf && inf.trunc() == inf && inf.fract().isNaN())
    println(!nan.isFinite() && nan.floor().isNaN() && nan.ceil().isNaN() && nan.trunc().isNaN() && nan.round().isNaN() && nan.fract().isNaN())
    let big: WIDTH = WIDTH::maxValue()
    println(big.isFinite() && big.round() == big && big.fract() == 0.0)
}
"#.replace("WIDTH",width);
        check_native_program(&source, &"true\n".repeat(6));
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn integer_checked_division_and_saturation() {
    let mut source = String::from("// nova: 0.2\n");
    let mut calls = String::new();
    let mut expected = String::new();
    for bits in [8, 16, 32, 64] {
        for signed in [true, false] {
            let prefix = if signed { "" } else { "u" };
            let t = format!("{prefix}int{bits}");
            let min = if signed { -(1i128 << (bits - 1)) } else { 0 };
            let max = (1i128 << (bits - i32::from(signed))) - 1;
            source.push_str(&format!(
                r#"
pure func div_{t}(x:{t},y:{t})->Option<{t}>{{return x.checkedDiv(y)}}
func show_{t}(value:Option<{t}>){{
    match value{{
        Option::Some(n) => {{println(n)}}
        none => {{println("none")}}
    }}
}}
func test_{t}(x:{t},y:{t}){{
    show_{t}(div_{t}(x,y))
    show_{t}(x.checkedAdd(y))
    show_{t}(x.checkedSub(y))
    show_{t}(x.checkedMul(y))
    println(x.wrappingAdd(y))
    println(x.wrappingSub(y))
    println(x.wrappingMul(y))
    println(x.saturatingAdd(y))
    println(x.saturatingSub(y))
    println(x.saturatingMul(y))
}}
"#
            ));
            let mut cases = vec![
                (max, 0),
                (max, 1),
                (max, 2),
                (0, 1),
                (min, max),
                (max, max),
                (min, 1),
                (min, 2),
                (0, max),
                (7, 3),
            ];
            if signed {
                cases.extend([
                    (min, -1),
                    (min, min),
                    (max, -2),
                    (max, -1),
                    (-7, 3),
                    (-7, -3),
                    (-2, min),
                ]);
            }
            for (x, y) in cases {
                calls.push_str(&format!("test_{t}({x},{y})\n"));
                for result in [
                    x.checked_div(y),
                    x.checked_add(y),
                    x.checked_sub(y),
                    x.checked_mul(y),
                ] {
                    match result.filter(|n| (min..=max).contains(n)) {
                        Some(n) => expected.push_str(&format!("{n}\n")),
                        None => expected.push_str("none\n"),
                    }
                }
                // u64::MAX squared exceeds i128. Keep its low bits before
                // interpreting the result in the destination signedness.
                let modulus = 1i128 << bits;
                for n in [x + y, x - y, x.wrapping_mul(y)] {
                    let low = n.rem_euclid(modulus);
                    let wrapped = if low > max { low - modulus } else { low };
                    expected.push_str(&format!("{wrapped}\n"));
                }
                for n in [x + y, x - y, x.saturating_mul(y)] {
                    expected.push_str(&format!("{}\n", n.clamp(min, max)));
                }
            }
        }
    }
    source.push_str(&format!("func main(){{\n{calls}}}"));
    check_native_program(&source, &expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn integer_bit_operations_match_fixed_width_reference() {
    use std::fmt::Write;
    let mut source = String::from("// nova: 0.2\n");
    let mut calls = String::new();
    let mut expected = String::new();
    macro_rules! cases {
        ($rust:ty,$nova:literal) => {{
            let t = $nova;
            writeln!(
                source,
                r#"
pure func left_{t}(x:{t},n:uint64)->{t}{{return x.rotateLeft(n)}}
func test_{t}(x:{t},n:uint64){{
    let ones:uint64=x.countOnes()
    println(ones)
    println(x.countZeros())
    println(x.leadingZeros())
    println(x.trailingZeros())
    println(x.swapBytes())
    println(left_{t}(x,n))
    println(x.rotateRight(n))
}}
"#
            )
            .unwrap();
            let width = u64::from(<$rust>::BITS);
            for x in [
                0 as $rust,
                1,
                <$rust>::MIN,
                <$rust>::MAX,
                !0,
                0x8123456789abcdefu64 as $rust,
            ] {
                for n in [0, 1, width - 1, width, width + 3, u64::MAX] {
                    writeln!(calls, "test_{t}({x},{n})").unwrap();
                    let k = (n % width) as u32;
                    writeln!(
                        expected,
                        "{}\n{}\n{}\n{}\n{}\n{}\n{}",
                        x.count_ones(),
                        x.count_zeros(),
                        x.leading_zeros(),
                        x.trailing_zeros(),
                        x.swap_bytes(),
                        x.rotate_left(k),
                        x.rotate_right(k)
                    )
                    .unwrap();
                }
            }
        }};
    }
    cases!(i8, "int8");
    cases!(u8, "uint8");
    cases!(i16, "int16");
    cases!(u16, "uint16");
    cases!(i32, "int32");
    cases!(u32, "uint32");
    cases!(i64, "int64");
    cases!(u64, "uint64");
    writeln!(source, "func main(){{\n{calls}}}").unwrap();
    check_native_program(&source, &expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn numeric_sign_and_absolute_value() {
    use std::fmt::Write;
    let mut source = String::from("// nova: 0.2\n");
    let mut calls = String::new();
    let mut expected = String::new();
    for bits in [8, 16, 32, 64] {
        for signed in [true, false] {
            let prefix = if signed { "" } else { "u" };
            let t = format!("{prefix}int{bits}");
            writeln!(
                source,
                r#"
pure func magnitude_{t}(x:{t})->uint{bits}{{return x.abs()}}
func test_{t}(x:{t}){{
    let s:{t}=x.sign()
    println(s)
    println(magnitude_{t}(x))
}}
"#
            )
            .unwrap();
            let high = (1i128 << (bits - i32::from(signed))) - 1;
            let mut values = vec![0, 1, high - 1, high];
            if signed {
                values.extend([-1, -high, -high - 1]);
            }
            for x in values {
                writeln!(calls, "test_{t}({x})").unwrap();
                writeln!(expected, "{}\n{}", x.signum(), x.unsigned_abs()).unwrap();
            }
        }
    }
    for t in ["float32", "float64"] {
        writeln!(
            source,
            r#"
pure func sign_{t}(x:{t})->{t}{{return x.sign()}}
func test_{t}(){{
    let neg:{t} = -1.0 / 0.0
    let nan:{t} = 0.0 / 0.0
    println(sign_{t}(-0.25) == -1.0 && sign_{t}(0.25) == 1.0)
    println(sign_{t}(neg) == -1.0 && sign_{t}(-neg) == 1.0)
    println(1.0 / sign_{t}(-0.0) == neg && 1.0 / sign_{t}(0.0) == -neg)
    println(sign_{t}(nan).isNaN() && nan.abs().isNaN())
    println(neg.abs() == -neg && sign_{t}(-0.0).abs() == 0.0)
}}
"#
        )
        .unwrap();
        writeln!(calls, "test_{t}()").unwrap();
        expected.push_str(&"true\n".repeat(5));
    }
    writeln!(source, "func main(){{\n{calls}}}").unwrap();
    check_native_program(&source, &expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn numeric_extrema_and_clamp() {
    use std::fmt::Write;
    check_native_program(
        r#"// nova: 0.2
func trace(x:int)->int { println(x); return x }
func main() { println(trace(8).clamp(trace(5),trace(2))) }
"#,
        "8\n5\n2\n5\n",
    );
    let mut source = String::from("// nova: 0.2\n");
    let mut calls = String::new();
    let mut expected = String::new();
    for t in [
        "int8", "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64", "float32",
        "float64",
    ] {
        let float = t.starts_with("float");
        let one = if float { "1.0" } else { "1" };
        let two = if float { "2.0" } else { "2" };
        let three = if float { "3.0" } else { "3" };
        writeln!(
            source,
            r#"
pure func bound_{t}(x:{t},a:{t},b:{t})->{t}{{return x.clamp(a,b)}}
func test_{t}(){{
    let lo={t}::minValue()
    let hi={t}::maxValue()
    let a:{t}={one}
    let b:{t}={two}
    let c:{t}={three}
    println(lo.min(hi) == lo && hi.min(lo) == lo && lo.max(hi) == hi && hi.max(lo) == hi)
    println(bound_{t}(lo,a,c) == a && bound_{t}(hi,a,c) == c)
    println(bound_{t}(b,c,a) == b && bound_{t}(lo,c,a) == a && bound_{t}(hi,c,a) == c)
    println(bound_{t}(hi,a,a) == a && bound_{t}(lo,lo,hi) == lo && bound_{t}(hi,lo,hi) == hi)
"#
        )
        .unwrap();
        expected.push_str(&"true\n".repeat(4));
        if float {
            writeln!(
                source,
                r#"
    let z:{t}=0.0
    let n:{t} = -0.0
    let inf:{t}=1.0 / 0.0
    let nan:{t}=0.0 / 0.0
    println(1.0 / z.min(n) == -inf && 1.0 / n.min(z) == -inf)
    println(1.0 / z.max(n) == inf && 1.0 / n.max(z) == inf)
    println(1.0 / n.clamp(z,n) == -inf && 1.0 / z.clamp(n,z) == inf)
    println(nan.min(a).isNaN() && a.min(nan).isNaN() && nan.max(a).isNaN() && a.max(nan).isNaN())
    println(nan.clamp(a,c).isNaN() && b.clamp(nan,c).isNaN() && b.clamp(a,nan).isNaN())
    println(inf.clamp(lo,hi) == hi && (-inf).clamp(lo,hi) == lo)
"#
            )
            .unwrap();
            expected.push_str(&"true\n".repeat(6));
        }
        source.push_str("}\n");
        writeln!(calls, "test_{t}()").unwrap();
    }
    writeln!(source, "func main(){{\n{calls}}}").unwrap();
    check_native_program(&source, &expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn integer_radix_roundtrip() {
    use std::fmt::Write;
    let mut source = String::from("// nova: 0.2\n");
    let mut calls = String::new();
    let mut expected = String::new();
    for bits in [8, 16, 32, 64] {
        for signed in [true, false] {
            let prefix = if signed { "" } else { "u" };
            let t = format!("{prefix}int{bits}");
            writeln!(
                source,
                r#"
func show_{t}(x:{t}){{
    var base:uint64=2
    while base <= 36 {{
        match x.toRadix(base) {{
            Option::Some(text) => {{
                match {t}::parseRadix(text,base) {{
                    Result::Success(value) => {{println(value == x)}}
                    Result::Error(error) => {{println(false)}}
                }}
                println(text)
            }}
            none => {{println(false)}}
        }}
        base=base+1
    }}
}}
"#
            )
            .unwrap();
            let min = if signed { -(1i128 << (bits - 1)) } else { 0 };
            let max = (1i128 << (bits - i32::from(signed))) - 1;
            for x in [min, max] {
                writeln!(calls, "show_{t}({x})").unwrap();
                for base in 2..=36u32 {
                    let mut n = x.unsigned_abs();
                    let mut digits = Vec::new();
                    loop {
                        digits.push(char::from_digit((n % u128::from(base)) as u32, base).unwrap());
                        n /= u128::from(base);
                        if n == 0 {
                            break;
                        }
                    }
                    if x < 0 {
                        digits.push('-');
                    }
                    writeln!(
                        expected,
                        "true\n{}",
                        digits.iter().rev().collect::<String>()
                    )
                    .unwrap();
                }
            }
        }
    }
    writeln!(source, "func main(){{\n{calls}}}").unwrap();
    check_native_program(&source, &expected);
}
#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn integer_radix_errors_and_signs() {
    check_native_program(r#"// nova: 0.2
func show(result:Result<int8,ParseError>){
    match result {
        Result::Success(n) => {println(n)}
        Result::Error(e) => {
            match e {
                ParseError::InvalidInput => {println("invalid")}
                ParseError::OutOfRange => {println("range")}
            }
        }
    }
}
func main(){
    show(int8::parseRadix("-80",16))
    show(int8::parseRadix("+7F",16))
    show(int8::parseRadix("80",16))
    show(int8::parseRadix("-81",16))
    show(int8::parseRadix("2",2))
    show(int8::parseRadix(" 1",8))
    show(int8::parseRadix("0x1",16))
    show(int8::parseRadix("1",1))
    show(int8::parseRadix("z",37))
    show(int8::parseRadix("zzzzzzzzzzzzzzzzzzzz!",36))
    show(int8::parseRadix("１",10))
    let x:int8=42
    println(x.toRadix(0).isNone())
    println(x.toRadix(uint64::maxValue()).isNone())
}
"#,"-128\n127\nrange\nrange\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ntrue\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn float_parse_roundtrips_and_errors() {
    for (width, alias, small, large) in [
        ("float32", "float", "1e-45", "1e39"),
        ("float64", "double", "5e-324", "1e309"),
    ] {
        let source = r#"// nova: 0.2
pure func readNumber(text:string)->Result<WIDTH,ParseError>{
    return ALIAS::parse(text)
}
func show(text:string){
    match readNumber(text){
        Result::Success(value) => {println(value)}
        Result::Error(e) => {
            match e {
                ParseError::InvalidInput => {println("invalid")}
                ParseError::OutOfRange => {println("range")}
            }
        }
    }
}
func main(){
    show("+12.5e-1")
    show("-0.0")
    show("0e-999")
    show("inf")
    show("-inf")
    show("NaN")
    show("LARGE")
    show("-1e-999")
    show(" 1")
    show("1_0")
    show("1e+")
    show("1x")
    show("nan")
    show("")
    show("１")
    let text=WIDTH::maxValue().toString()
    match WIDTH::parse(text){
        Result::Success(n) => {println(n==WIDTH::maxValue())}
        Result::Error(e) => {println(false)}
    }
    match WIDTH::parse("SMALL"){
        Result::Success(n) => {println(n>0.0 && n.isFinite())}
        Result::Error(e) => {println(false)}
    }
    println(text.length()>0)
}
"#
        .replace("WIDTH", width)
        .replace("ALIAS", alias)
        .replace("LARGE", large)
        .replace("SMALL", small);
        check_native_program(&source,"1.25\n-0\n0\ninf\n-inf\nNaN\nrange\nrange\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ntrue\ntrue\ntrue\n");
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn exact_numeric_conversion_matrix() {
    use std::fmt::Write;
    let types = [
        "Int8", "Int16", "Int32", "Int64", "UInt8", "UInt16", "UInt32", "UInt64", "Float32",
        "Float64",
    ];
    let mut source = String::from("// nova: 0.2\nfunc main(){\n");
    for from in types {
        let one = if from.starts_with("Float") {
            "1.0"
        } else {
            "1"
        };
        writeln!(source, "let x{from}:{}={one}", from.to_lowercase()).unwrap();
        for to in types {
            let want = if to.starts_with("Float") { "1.0" } else { "1" };
            writeln!(
                source,
                "println(Convert::to{to}(x{from}).unwrap() == {want})"
            )
            .unwrap();
        }
    }
    source.push_str("}\n");
    check_native_program(&source, &"true\n".repeat(100));
}
#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn exact_numeric_conversion_boundaries() {
    check_native_program(
        r#"// nova: 0.2
pure func narrow(x:int64)->Option<int8>{return Convert::toInt8(x)}
func main(){
    println(narrow(-128).unwrap() == -128 && narrow(128).isNone())
    println(Convert::toByte(-1).isNone() && Convert::toByte(255).unwrap() == 255)
    println(Convert::toInt64(uint64::maxValue()).isNone())
    println(Convert::toUInt64(int64::minValue()).isNone())
    let n:int64=16777217
    println(Convert::toFloat(n).isNone() && Convert::toFloat(n-1).isSome())
    println(Convert::toDouble(uint64::maxValue()).isNone())
    println(Convert::toDouble(int64::minValue()).isSome())
    let nan:float64=0.0/0.0
    let inf:float64=1.0/0.0
    let zero:float64 = -0.0
    println(Convert::toInt(nan).isNone() && Convert::toUInt(inf).isNone())
    println(Convert::toUInt64(zero).unwrap() == 0)
    println(Convert::toInt8(1.5).isNone() && Convert::toInt8(-128.0).isSome())
    println(Convert::toUInt64(18446744073709551616.0).isNone())
    println(Convert::toInt64(-9223372036854775808.0).isSome())
    let tenth:float64=0.1
    let half:float64=0.5
    println(Convert::toFloat32(tenth).isNone() && Convert::toFloat32(half).isSome() && Convert::toFloat32(0.1).isSome())
    println(Convert::toFloat32(float64::maxValue()).isNone())
    println(Convert::toFloat32(nan).unwrap().isNaN() && Convert::toFloat32(inf).unwrap().isInfinite())
    println(1.0 / Convert::toFloat32(zero).unwrap() < 0.0)
}
"#,
        &"true\n".repeat(16),
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_endpoint_views_and_empty_queries() {
    check_native_program(
        r#"// nova: 0.2
struct Item {
    let id:int
    drop {println(self.id)}
}
func inspect(s:ReadOnlySpan<int>){
    println(s.isEmpty())
    match s.first(){Option::Some(slot)=>{println(slot[0])},none=>{println("empty")}}
    match s.last(){Option::Some(slot)=>{println(slot[0])},none=>{println("empty")}}
}
func main(){
    var a:List<int> = Array::new()
    a.reserve(16)
    println(a.isEmpty())
    inspect(a.asReadOnlySpan())
    match a.last(){Option::Some(slot)=>{println(slot[0])},none=>{a.push(7)}}
    match a.first(){Option::Some(slot)=>{println(slot[0])},none=>{println("missing")}}
    a.push(9)
    let s=a.asSpan()
    println(s.isEmpty())
    match s.last(){Option::Some(slot)=>{println(slot[0])},none=>{println("missing")}}
    s[0]=8
    inspect(a.asReadOnlySpan())
    let b:Array<int> = a.clone()
    println(b.isEmpty())
    var m:Map<int,int> = Map::new()
    println(m.isEmpty())
    m.insert(1,2)
    println(m.isEmpty())
    let items=[Item(42)]
    match items.last(){Option::Some(slot)=>{println(slot[0].id)},none=>{println("missing")}}
    println("done")
}
"#,
        "true\ntrue\nempty\nempty\n7\nfalse\n9\nfalse\n8\n9\nfalse\ntrue\nfalse\n42\ndone\n42\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn mutable_string_edits_and_snapshots() {
    check_native_program(r#"// nova: 0.2
func extend(change text:string){text.append(" Nova")}
func main(){
    var text="안녕하세요"
    extend(change text)
    text.appendChar('🙂')
    text.insert(0,"Hello ")
    println(text)
    let snapshot=text.clone()
    println(text.remove(1,18446744073709551615))
    println(text.truncate(99))
    text.remove(0,6)
    text.truncate(5)
    println(text)
    println(snapshot)
    text.clear()
    text.reserve(64)
    let cap=text.capacity()
    text.append("  日中é  ")
    text.trimStartInPlace()
    text.trimEndInPlace()
    println(text)
    text.append(text)
    println(text)
    text.replaceInPlace("日中","🙂")
    println(text)
    text.clear()
    text.append(" x ")
    text.trimInPlace()
    text.shrinkToFit()
    println(cap>=64 && text.capacity()==1)
    var builder=snapshot.toStringBuilder()
    let result=builder.toString()
    builder.append("!")
    println(result)
    println(builder.toString())
    let viewBytes=text.bytes()
    println(viewBytes[0])
    text.append("y")
    println(text)
}
"#,"Hello 안녕하세요 Nova🙂\nfalse\nfalse\n안녕하세요\nHello 안녕하세요 Nova🙂\n日中é\n日中é日中é\n🙂é🙂é\ntrue\nHello 안녕하세요 Nova🙂\nHello 안녕하세요 Nova🙂!\n120\nxy\n");
}
#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn mutable_string_map_key_and_array_are_independent() {
    check_native_program(
        r#"// nova: 0.2
func show(k:string,v:int){println(k)}
func main(){
    var s="no".concat("va")
    let key=s.clone()
    var table:Map<string,int> = Map::new()
    table.insert(take key,1)
    let items:List<string> = [s.clone()]
    s.insert(2,s)
    println(s)
    println(items[0])
    table.forEach(show)
    println(table.remove("nova").isSome())
}
"#,
        "nonovava\nnova\nnova\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn mutable_string_operators_preserve_order() {
    check_native_program(r#"// nova: 0.2
const GREETING = "Hi" + " " + '한'
func trace(x:string)->string{println(x);return x.clone()}
func main(){
    var a="Hello"
    var b=a.clone()
    b.append(" World")
    b+=" Nova"
    println(a)
    println(b)
    a+='🙂'
    a+=a
    println(a)
    let c=trace("ab")+trace("cd")+'!'+trace("끝")
    println(c)
    println(GREETING)
    let d=b+'?'
    println(d)
    println(b)
}
"#,"Hello\nHello World Nova\nHello🙂Hello🙂\nab\ncd\n끝\nabcd!끝\nHi 한\nHello World Nova?\nHello World Nova\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_set_bounds_cow_span_and_drop() {
    check_native_program(
        r#"// nova: 0.2
struct Item { let id:int
    drop { println(self.id) }
}
func main(){
    var empty:Array<int> = Array::new()
    println(empty.set(0,1))
    var a:List<int> = [1,2]
    let b=a.clone()
    println(a.set(0,3))
    println(a.set(-1,4))
    println(a.set(2,5))
    println(a[0])
    println(b[0])
    let slots=a.asSpan()
    println(slots.set(1,6))
    let big:uint64=18446744073709551615
    println(slots.set(big,7))
    println(a[1])
    var items=[Item(10)]
    var next=Item(20)
    println(items.set(0,take next))
    var extra=Item(30)
    println(items.set(1,take extra))
}
"#,
        "false\ntrue\nfalse\nfalse\n3\n1\ntrue\nfalse\n6\n10\ntrue\n30\nfalse\n20\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_search_equality_positions_and_borrowed_views() {
    check_native_program(r#"// nova: 0.2
func show(x:Option<uint64>){
    match x {
        Option::Some(i)=>{println(i)}
        none=>{println("missing")}
    }
}
func main(){
    var a:List<int> = [2,7,2,4]
    println(a.contains(a[0]))
    show(a.indexOf(2))
    show(a.lastIndexOf(2))
    let r=a.asReadOnlySpan()
    show(r.indexOf(9))
    println(r.contains(7))
    let w=a.asSpan()
    show(w.lastIndexOf(4))
    var empty:Array<int> = Array::new()
    show(empty.lastIndexOf(0))
    println(empty.contains(0))
    let words=["a","한🙂","b","한🙂"]
    let key="한".concat("🙂")
    println(words.contains(key))
    show(words.lastIndexOf(key))
    println(key)
    let flags=[true,false]
    println(flags.contains(false))
    let chars=['a','🙂']
    show(chars.indexOf('🙂'))
    let nums=[-0.0,2.0]
    println(nums.contains(0.0))
    let nan:float64=0.0/0.0
    let other=[nan]
    println(other.contains(nan))
    let bytes=key.bytes()
    show(bytes.indexOf(240))
    println(words.contains("a"))
}
"#,"true\n0\n2\nmissing\ntrue\n3\nmissing\nfalse\ntrue\n3\n한🙂\ntrue\n1\ntrue\nfalse\n3\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_fill_reverse_preserve_owners_and_views() {
    check_native_program(
        r#"// nova: 0.2
struct Item { let x:int
    drop {println(self.x)}
}
func once()->int{println("once");return 8}
func main(){
    var a:List<int> = [1,2,3]
    let original=a.clone()
    a.reverse()
    println(a[0])
    println(original[0])
    let slots=a.asSpan()
    slots.reverse()
    println(slots[0])
    slots.fill(once())
    println(a[2])
    var empty:Array<int> = Array::new()
    empty.reverse()
    empty.fill(once())
    println(empty.length())
    var text=["no".concat("va"),"other"]
    text.fill(text[0])
    println(text[1])
    let before=text.clone()
    var name="a".concat("b")
    text.fill(name)
    name.append("c")
    println(text[0])
    println(before[1])
    var items=[Item(10),Item(20)]
    items.reverse()
    println("done")
}
"#,
        "3\n1\n1\nonce\n8\nonce\n0\nnova\nab\nnova\ndone\n10\n20\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_order_search_first_and_preserve_shared_values() {
    check_native_program(
        r#"// nova: 0.2
func show(x:Option<uint64>){
    match x {
        Option::Some(i)=>{println(i)}
        none=>{println("missing")}
    }
}
func main(){
    var a:List<int> = [7,-3,7,4]
    let before=a.clone()
    a.sort()
    println(a[0])
    println(before[0])
    show(a.binarySearch(7))
    show(a.binarySearch(8))
    let r=a.asReadOnlySpan()
    show(r.binarySearch(-3))
    let w=a.asSpan()
    w.reverse()
    w.sort()
    show(w.binarySearch(4))
    var empty:Array<int> = Array::new()
    empty.sort()
    show(empty.binarySearch(2))
    var text=["🙂","나".concat("비"),"A","나비"]
    let snap=text.clone()
    text.sort()
    println(text[0])
    println(text[3])
    println(snap[0])
    show(text.binarySearch("나비"))
    let nan:float64=0.0/0.0
    var nums=[nan,-0.0,0.0,-2.0]
    nums.sort()
    println(nums[3].isNaN())
    show(nums.binarySearch(0.0))
    show(nums.binarySearch(nan))
    var flags=[true,false]
    flags.sort()
    show(flags.binarySearch(false))
    var chars=['🙂','b','한']
    chars.sort()
    show(chars.binarySearch('한'))
    var big:Array<uint64> = [18446744073709551615,0,1]
    big.sort()
    show(big.binarySearch(18446744073709551615))
}
"#,
        "-3\n7\n2\nmissing\n0\n1\nmissing\nA\n🙂\n🙂\n1\ntrue\n1\nmissing\n0\n1\n2\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_order_all_numeric_widths() {
    let mut program = String::from("// nova: 0.2\nfunc main(){\n");
    let mut expected = String::new();
    for (ty, lo, hi) in [
        ("int8", "-128", "127"),
        ("int16", "-32768", "32767"),
        ("int32", "-2147483648", "2147483647"),
        ("int64", "-9223372036854775808", "9223372036854775807"),
        ("uint8", "0", "255"),
        ("uint16", "0", "65535"),
        ("uint32", "0", "4294967295"),
        ("uint64", "0", "18446744073709551615"),
        ("float32", "-2.0", "2.0"),
        ("float64", "-2.0", "2.0"),
    ] {
        program.push_str(&format!("var a_{ty}:Array<{ty}> = [{hi},{lo},{hi}]\na_{ty}.sort()\nprintln(a_{ty}[0]=={lo})\nmatch a_{ty}.binarySearch({hi}) {{Option::Some(i)=>{{println(i)}}, none=>{{println(false)}}}}\n"));
        expected.push_str("true\n1\n");
    }
    program.push_str("}\n");
    check_native_program(&program, &expected);
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_copy_to_checks_capacity_and_preserves_owners() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    let src:List<int> = [9,1,2,8]
    var dst=[4,5,6]
    let original=dst.clone()
    println(src.copyTo(change dst))
    println(dst[0])
    let slice=src.slice(1,3)
    println(slice.copyTo(change dst))
    println(dst[0])
    println(dst[2])
    println(original[0])
    let w=dst.asSpan()
    let tail=w.slice(1,3)
    println(slice.copyTo(tail))
    println(dst[1])
    println(dst[2])
    var a=[1,2,3,4]
    let s=a.asSpan()
    let (left,right)=s.splitAt(2)
    println(left.copyTo(right))
    println(a[2])
    var text=["ab".concat("cd"),"한"]
    var names=text.clone()
    println(text.copyTo(change names))
    text.fill("z")
    println(names[0])
    println(names[1])
    println(names.copyTo(change names))
    println(src.slice(2,4).copyTo(dst.asSpan().slice(1,3)))
    println(dst[1])
    println(dst[2])
    let empty:Array<int> = Array::new()
    println(empty.copyTo(change dst))
}
"#,
        "false\n4\ntrue\n1\n6\n4\ntrue\n1\n2\ntrue\n1\ntrue\nabcd\n한\ntrue\ntrue\n2\n8\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_swap_clear_shrink_preserve_capacity_and_drop_order() {
    check_native_program(r#"// nova: 0.2
struct Item { let id:int
    drop {println(self.id)}
}
func second(change index:int)->int{index=1;return 1}
func main(){
    var a:List<int> = [1,2,3]
    a.reserve(10)
    let copy=a.clone()
    println(a.swap(2,0))
    println(a.swap(-1,0))
    println(a.swap(0,3))
    println(a.swap(2,2))
    println(a[0])
    println(copy[0])
    let s=a.asSpan()
    println(s.swap(0,1))
    println(a[0])
    a.shrinkToFit()
    println(a.capacity())
    a.clear()
    println(a.capacity())
    println(a.isEmpty())
    println(a.swap(0,0))
    a.shrinkToFit()
    println(a.capacity())
    a.push(5)
    println(a[0])
    var order=[4,9]
    var index=0
    println(order.swap(index,second(change index)))
    println(order[0])
    let big:uint64=18446744073709551615
    println(order.swap(big,1))
    var text=["a".concat("b"),"c"]
    text.reserve(10)
    let old=text.clone()
    var other=text.clone()
    other.clear()
    println(other.capacity()==old.capacity())
    println(other.isEmpty())
    text.shrinkToFit()
    text.clear()
    text.clear()
    println(text.capacity())
    println(old[0])
    var items=[Item(10),Item(20),Item(30)]
    items.reserve(10)
    items.shrinkToFit()
    println(items.swap(0,2))
    println("clear")
    items.clear()
    println("cleared")
    var x=Item(40)
    items.push(take x)
}
"#,"true\nfalse\nfalse\ntrue\n3\n1\ntrue\n2\n3\n3\ntrue\nfalse\n0\n5\ntrue\n9\nfalse\ntrue\ntrue\n2\nab\ntrue\nclear\n10\n20\n30\ncleared\n40\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_pop_transfers_last_slot_and_preserves_shared_values() {
    check_native_program(
        r#"// nova: 0.2
struct Item { let id:int
    drop { println(self.id) }
}
func main(){
    var words:List<string>=["first","la".concat("st")]
    words.reserve(12)
    let cap=words.capacity()
    let original=words.clone()
    let tail=words.pop()
    println(words.length())
    println(words.pop() ?? "missing")
    println(words.pop().isNone())
    println(words.capacity()==cap)
    words.shrinkToFit()
    println(words.capacity())
    println(tail ?? "missing")
    println(original[1])
    var items=[Item(10),Item(20)]
    let removed=items.pop()
    items.clear()
    println("end")
}
"#,
        "1\nfirst\ntrue\ntrue\n0\nlast\nlast\n10\nend\n20\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_indexed_removal_transfers_owners_and_distinguishes_order() {
    check_native_program(
        r#"// nova: 0.2
struct Item { let id:int
    drop { println(self.id) }
}
func main(){
    var a:List<int> = [1,2,3,4]
    let before=a.clone()
    println(a.removeAt(-1).isNone())
    let big:uint64=18446744073709551615
    println(a.swapRemove(big).isNone())
    println(a.removeAt(1) ?? 0)
    println(a[1])
    println(before[1])
    println(a.swapRemove(0) ?? 0)
    println(a[0])
    println(a[1])
    println(a.removeAt(1) ?? 0)
    println(a.swapRemove(0) ?? 0)
    println(a.removeAt(0).isNone())
    println(a.capacity())
    var texts=["a".concat("b"),"한","🙂"]
    let old=texts.clone()
    let removed=texts.removeAt(0)
    texts.clear()
    println(removed ?? "")
    println(old[1])
    var items=[Item(10),Item(20),Item(30),Item(40)]
    let first=items.removeAt(1)
    let second=items.swapRemove(0)
    println("clear")
    items.clear()
    println("end")
}
"#,
        "true\ntrue\n2\n3\n2\n1\n4\n3\n3\n4\ntrue\n4\nab\n한\nclear\n30\n40\nend\n10\n20\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_insert_and_remove_range_preserve_shared_buffers_and_drop_order() {
    check_native_program(r#"// nova: 0.2
struct Item { let id:int
    drop { println(self.id) }
}
func main(){
    var a:List<int> = Array::new()
    println(a.insert(0,2))
    println(a.insert(0,1))
    println(a.insert(2,4))
    let old=a.clone()
    println(a.insert(2,3))
    println(a[2])
    println(old[2])
    println(a.insert(-1,9))
    println(a.insert(5,9))
    println(a.removeRange(3,2))
    println(a.removeRange(-1,1))
    let huge:uint64=18446744073709551615
    println(a.removeRange(0,huge))
    println(a.removeRange(4,4))
    let cap=a.capacity()
    println(a.removeRange(1,3))
    println(a[0])
    println(a[1])
    println(a.removeRange(0,2))
    println(a.isEmpty() && cap==a.capacity())
    var words=["a".concat("b"),"cd","ef"]
    let backup=words.clone()
    let x="한".concat("글")
    println(words.insert(1,take x))
    println(words.removeRange(2,4))
    println(words[1])
    println(backup[1])
    var items=[Item(1),Item(4)]
    var b=Item(2)
    var c=Item(3)
    var fail=Item(5)
    println(items.insert(1,take b))
    println(items.insert(2,take c))
    println(items.insert(5,take fail))
    println(items.removeRange(1,3))
    println("remaining")
    items.clear()
}
"#,"true\ntrue\ntrue\ntrue\n3\n4\nfalse\nfalse\nfalse\nfalse\nfalse\ntrue\ntrue\n1\n4\ntrue\ntrue\ntrue\ntrue\n한글\ncd\ntrue\ntrue\n5\nfalse\n3\n2\ntrue\nremaining\n4\n1\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_range_insertion_preserves_sources_and_suffixes() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var a:List<int> = Array::new()
    println(a.extend([1,4]))
    let old=a.clone()
    var src=[0,2,3]
    println(a.insertRange(1,src.slice(1,3)))
    println(a[1])
    println(a[2])
    println(a[3])
    println(old[1])
    println(a.insertRange(-1,src))
    println(a.insertRange(5,[]))
    println(a.insertRange(4,[]))
    println(a.extend(src.asSpan()))
    println(a[6])
    var b=["a","z"]
    let c=b.clone()
    println(b.insertRange(1,c))
    println(b[2])
    println(b[3])
    println(c[0])
    var d=[[1]]
    println(d.extend([[2],[3]]))
    println(d[2][0])
}"#,
        "true\ntrue\n2\n3\n4\n4\nfalse\nfalse\ntrue\ntrue\n3\ntrue\nz\nz\na\ntrue\n3\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_remove_first_match_preserves_capacity_and_borrows_key() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var a=[2,1,2]
    let old=a.clone()
    let cap=a.capacity()
    println(a.remove(9))
    println(a.remove(2))
    println(a[0])
    println(a[1])
    println(old[0])
    println(a.capacity()==cap)
    var b=["alpha","beta","alpha"]
    let key="alpha"
    println(b.remove(key))
    println(b[0])
    println(b[1])
    println(key)
    println(b.remove("alpha"))
    println(b.remove("beta"))
    println(b.remove("missing"))
}"#,
        "false\ntrue\n1\n2\n2\ntrue\ntrue\nbeta\nalpha\nalpha\ntrue\ntrue\nfalse\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_resize_borrows_fill_and_preserves_snapshots() {
    check_native_program(r#"// nova: 0.2
func main(){
    var a:List<int> = Array::new()
    println(a.resize(3,7))
    let old=a.clone()
    println(a.resize(5,9))
    println(a[2])
    println(a[4])
    println(old[2])
    let cap=a.capacity()
    println(a.resize(1,0))
    println(a.capacity()==cap)
    println(a.resize(1,3))
    println(a.resize(-1,2))
    let huge:uint64=18446744073709551615
    println(a.resize(huge,0))
    println(a[0])
    var b=["x"]
    let key="ab"+"cd"
    println(b.resize(4,key))
    let copy=b.clone()
    println(b.resize(0,key))
    println(b.isEmpty())
    println(copy[3])
    println(key)
    var row=[8]
    var c=[[0]]
    println(c.resize(3,row))
    row.clear()
    println(c[2][0])
    println(c.resize(0,row))
}"#, "true\ntrue\n7\n9\n7\ntrue\ntrue\ntrue\nfalse\nfalse\n7\ntrue\ntrue\ntrue\nabcd\nabcd\ntrue\n8\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_retain_visits_once_and_drops_only_rejected_elements() {
    check_native_program(
        r#"// nova: 0.2
func odd(n:int)->bool{println(n);return n%2==1}
func keep(s:string)->bool{return s.length()==2}
struct Item {let id:int
    drop {println(self.id)}
}
func good(x:Item)->bool{return x.id!=2}
func main(){
    var a=[1,2,3,4]
    let cap=a.capacity()
    let old=a.clone()
    a.retain(odd)
    println(a[0])
    println(a[1])
    println(old[1])
    println(a.capacity()==cap)
    a.retain(lambda(n:int)=>n<0)
    a.retain(odd)
    println(a.isEmpty())
    var b=["bad","ok","bad"]
    b.retain(keep)
    println(b[0])
    var items:Array<Item> = Array::new()
    var x=Item(1)
    var y=Item(2)
    var z=Item(3)
    items.push(take x)
    items.push(take y)
    items.push(take z)
    items.retain(good)
    println("done")
    items.clear()
}"#,
        "1\n2\n3\n4\n1\n3\n2\ntrue\ntrue\nok\n2\ndone\n3\n1\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_predicates_short_circuit_and_count_across_views() {
    check_native_program(
        r#"// nova: 0.2
func even(n:int)->bool{println(n);return n%2==0}
func main(){
    var a:List<int> = [1,2,3,4]
    println(a.any(even))
    println(a.all(even))
    println(a.slice(1,4).all(even))
    println(a.asSpan().count(even))
    println(a.count(lambda(n:int)=>n>2))
    let names=["ab","c","def"]
    println(names.count(lambda(s:string)=>s.length()>1))
    var empty:Array<int> = Array::new()
    println(empty.any(even))
    println(empty.all(even))
    println(empty.count(even))
}"#,
        "1\n2\ntrue\n1\nfalse\n2\n3\nfalse\n1\n2\n3\n4\n2\n2\n2\nfalse\ntrue\n0\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_find_borrows_first_and_last_matching_slots() {
    check_native_program(
        r#"// nova: 0.2
func even(n:int)->bool{println(n);return n%2==0}
func main(){
    var a:List<int> = [1,2,3,4,5]
    match a.find(even){
        Option::Some(slot)=>{println(slot[0])}
        none=>{println("missing")}
    }
    match a.slice(1,5).findLast(even){
        Option::Some(slot)=>{println(slot[0])}
        none=>{println("missing")}
    }
    match a.asSpan().find(lambda(n:int)=>n>9){
        Option::Some(slot)=>{println(slot[0])}
        none=>{println("none")}
    }
    a.clear()
    match a.findLast(even){
        Option::Some(slot)=>{println(slot[0])}
        none=>{println("none")}
    }
    let b=["red","ab","ok"]
    match b.findLast(lambda(s:string)=>s.length()==2){
        Option::Some(slot)=>{println(slot.contains("ok"))}
        none=>{println("missing")}
    }
}"#,
        "1\n2\n2\n5\n4\n4\nnone\nnone\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_take_skip_clamp_once_and_preserve_mutability() {
    check_native_program(
        r#"// nova: 0.2
func amount()->int{println("once");return 2}
func main(){
    var a:List<int> = [1,2,3,4]
    let b=a.take(amount())
    println(b.length())
    println(b[1])
    let c=a.skip(1).take(2)
    println(c[0])
    println(c[1])
    let huge:uint64=18446744073709551615
    println(a.skip(huge).isEmpty())
    println(a.take(huge).length())
    println(a.take(-1).isEmpty())
    println(a.skip(-1).length())
    let w=a.asSpan().skip(1).take(2)
    println(w.set(1,9))
    println(a[2])
    a.clear()
    println(a.take(2).isEmpty())
    println(a.skip(0).isEmpty())
}"#,
        "once\n2\n2\n2\n3\ntrue\n4\ntrue\n4\ntrue\n9\ntrue\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_filter_evaluates_once_and_keeps_independent_owners() {
    check_native_program(
        r#"// nova: 0.2
func even(n:int)->bool{println(n);return n%2==0}
func main(){
    var a:List<int> = [1,2,3,4]
    var b=a.filter(even)
    println(b.length())
    println(b[0])
    println(b[1])
    b.clear()
    println(a[1])
    let noneFound=a.skip(1).filter(lambda(n:int)=>n<0)
    println(noneFound.capacity())
    let all=a.asSpan().filter(lambda(n:int)=>n>0)
    a.clear()
    println(all[3])
    println(a.filter(even).isEmpty())
    var names=["a","long","ok"]
    let kept=names.filter(lambda(s:string)=>s.length()>1)
    names.clear()
    println(kept[0])
    println(kept[1])
    var rows=[[1],[2],[3]]
    let good=rows.filter(lambda(row:Array<int>)=>row[0]>1)
    rows.clear()
    println(good[1][0])
}"#,
        "1\n2\n3\n4\n2\n2\n4\n2\n0\n4\ntrue\nlong\nok\n3\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_fold_reduce_preserve_order_and_owned_accumulators() {
    check_native_program(r#"// nova: 0.2
func step(a:int,n:int)->int{println(n);return a*10+n}
struct Box {let n:int}
func add(a:Box,b:int)->Box{return Box(a.n+b)}
func append(a:Array<int>,b:int)->Array<int>{var c=a.clone();c.push(b);return take c}
func main(){
    var a:List<int> = [1,2,3]
    println(a.fold(4,step))
    println(a.reduce(step) ?? 0)
    println(a.skip(1).fold(0,lambda(x:int,y:int)=>x-y))
    println(a.asSpan().reduce(step) ?? 0)
    let empty=a.take(0)
    println(empty.fold(7,step))
    println(empty.reduce(step).isNone())
    println(a.take(1).reduce(step) ?? 0)
    println(a.fold(a[0],lambda(x:int,n:int)=>x+n))
    let sum=a.fold(Box(10),add)
    println(sum.n)
    let seed=[8]
    let result=a.fold(seed,append)
    println(result[3])
    println(seed.length())
    let words=["ab","c","de"]
    println(words.fold(0,lambda(total:int,s:string)=>total+1))
    let prefix="go"
    println(words.fold(prefix,lambda(acc:string,s:string)=>acc+s))
    println(prefix)
    println(words.reduce(lambda(x:string,y:string)=>x+y) ?? "none")
    println(words[0])
}"#, "1\n2\n3\n4123\n2\n3\n123\n-5\n2\n3\n123\n7\ntrue\n1\n7\n16\n3\n1\n3\ngoabcde\ngo\nabcde\nab\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_map_transforms_elements_and_transfers_owned_results() {
    check_native_program(
        r#"// nova: 0.2
struct Item {let id:int
    drop {println(self.id)}
}
func make(n:int)->Item{return Item(n)}
func word(n:int)->string{println(n);return "a"+"b"}
func pair(n:int)->Array<int>{return [n,n+1]}
func main(){
    var a:List<int> = [1,2,3]
    let nested:Array<int> = a.map(lambda(n:int)=>n*2).map(lambda(n:int)=>n+1)
    println(nested[1])
    let flags=a.map(lambda(n:int)=>n>1)
    println(flags[0])
    println(flags[2])
    let names=a.skip(1).map(word)
    let rows=a.asSpan().map(pair)
    println(a.take(0).map(word).isEmpty())
    var items=a.map(make)
    a.clear()
    println(names[1])
    println(rows[2][1])
    let ids=items.map(lambda(i:Item)=>i.id)
    items.clear()
    println(ids[1])
}"#,
        "5\nfalse\ntrue\n2\n3\ntrue\nab\n4\n3\n2\n1\n2\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_pairs_keep_owned_fields_and_stop_at_shorter_input() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var a:List<int> = [1,2,3]
    let indexed=a.skip(1).enumerate()
    println(indexed[0].0)
    println(indexed[1].1)
    var b=["a"+"a","b"+"b"]
    let pairs=a.zip(b)
    let flipped=b.zip(a.asSpan())
    println(pairs.length())
    println(flipped.length())
    println(a.take(0).zip(b).isEmpty())
    let same=a.zip(a)
    var rows=[[7],[8]]
    let nested=rows.zip(b.take(1))
    rows.clear()
    a.clear()
    b.clear()
    println(pairs[1].0)
    println(pairs[1].1)
    println(flipped[0].0)
    println(flipped[0].1)
    println(same[2].1)
    println(nested[0].0[0])
    println(nested[0].1)
}"#,
        "0\n3\n2\n2\ntrue\n2\nbb\naa\n1\n3\n7\naa\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn collection_iter_handles_loop_control_nested_views_and_owned_items() {
    check_native_program(
        r#"// nova: 0.2
func main(){
    var a:List<int> = [1,2,3,4]
    for x in a.iter(){
        if x==2 {continue}
        if x==4 {break}
        println(x)
    }
    for x in a.skip(1).iter(){println(x)}
    let s=a.asSpan()
    for x in s.iter(){println(x)}
    let r=a.iter()
    println(r.length())
    for x in a.take(2).iter(){
        for y in a.skip(2).iter(){println(x*10+y)}
    }
    a.clear()
    for x in a.iter(){println("bad")}
    var names=["a"+"b","cd"]
    for name in names.iter(){println(name)}
    names.clear()
    let rows=[[5],[9]]
    for row in rows.iter(){println(row[0])}
}"#,
        "1\n3\n2\n3\n4\n1\n2\n3\n4\n4\n13\n14\n23\n24\nab\ncd\n5\n9\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn math_constants_support_module_item_and_alias_imports() {
    check_native_program(r#"// nova: 0.2
use math
use math as m
use math::PI as circle
func main(){
    println(math::PI)
    println(m::TAU)
    println(circle)
    println(math::E)
    println(m::SQRT2)
    println(math::LN2)
    println(math::LN10)
}"#, "3.141592653589793\n6.283185307179586\n3.141592653589793\n2.718281828459045\n1.4142135623730951\n0.6931471805599453\n2.302585092994046\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn math_operations_preserve_precision_and_domain_results() {
    check_native_program(r#"// nova: 0.2
use math
use math::sqrt
func close(a:float64,b:float64)->bool{return (a-b).abs() < 0.000000000001}
func main(){
    println(sqrt(16.0))
    println(math::abs(-3.5))
    println(math::min(-3.0,5.0))
    println(math::max(-3.0,5.0))
    println(math::clamp(9.0,1.0,5.0))
    println(math::sign(-2.0))
    println(math::floor(-1.5))
    println(math::ceil(-1.5))
    println(math::round(-1.5))
    println(math::trunc(-1.5))
    println(close(math::cbrt(-8.0),-2.0))
    println(close(math::pow(2.0,3.0),8.0))
    println(close(math::exp(1.0),math::E))
    println(close(math::exp2(3.0),8.0))
    println(close(math::log(math::E),1.0))
    println(close(math::log2(8.0),3.0))
    println(close(math::log10(100.0),2.0))
    println(math::remainder(-5.0,2.0))
    println(math::hypot(3.0,4.0))
    println(close(math::sin(math::PI/2.0),1.0))
    println(close(math::cos(math::PI),-1.0))
    println(close(math::tan(math::PI/4.0),1.0))
    println(close(math::asin(1.0),math::PI/2.0))
    println(close(math::acos(-1.0),math::PI))
    println(close(math::atan(1.0),math::PI/4.0))
    println(close(math::atan2(1.0,-1.0),math::PI*0.75))
    println(close(math::sinh(1.0),1.1752011936438014))
    println(close(math::cosh(1.0),1.5430806348152437))
    println(close(math::tanh(1.0),0.7615941559557649))
    println(close(math::radians(180.0),math::PI))
    println(close(math::degrees(math::PI),180.0))
    println(sqrt(-1.0).isNaN())
    println(math::log(0.0).isInfinite())
    println(math::exp(1000.0).isInfinite())
    println(math::remainder(1.0,0.0).isNaN())
    let f:float32=9.0
    let g:float32=f.sqrt()
    println(g)
    println(g.pow(2.0))
}"#,concat!("4\n3.5\n-3\n5\n5\n-1\n-2\n-1\n-2\n-1\n","true\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\n-1\n5\n","true\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\n3\n9\n"));
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn math_float32_boundaries_and_named_coordinates() {
    check_native_program(
        r#"// nova: 0.2
use math
func main(){
    let a:float32=2.0
    let b:float32=100.0
    let c:float32=0.0
    println((a.sqrt()*a.sqrt()-a).abs()<0.000001)
    println(b.exp().isInfinite())
    println(c.log().isInfinite())
    println(a.asin().isNaN())
    println(a.remainder(c).isNaN())
    println(math::sqrt(-0.0))
    println(math::sign(-0.0))
    println(math::atan2(y:1.0,x:0.0)==math::PI/2.0)
}
"#,
        "true\ntrue\ntrue\ntrue\ntrue\n-0\n-0\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn math_checked_integers_and_interpolation_boundaries() {
    check_native_program(r#"// nova: 0.2
use math
func main(){
    println(math::gcd(54,24))
    println(math::gcd(0,0))
    println(math::gcd(uint64::maxValue(),0))
    println(math::lcm(0,0) ?? 1)
    println(math::lcm(12,18) ?? 0)
    println(math::lcm(uint64::maxValue(),uint64::maxValue()) ?? 0)
    println(math::lcm(uint64::maxValue(),2).isNone())
    println(math::factorial(0) ?? 0)
    println(math::factorial(20) ?? 0)
    println(math::factorial(21).isNone())
    println(math::factorial(uint64::maxValue()).isNone())
    println(math::lerp(1.0,5.0,1.5))
    println(math::inverseLerp(5.0,1.0,2.0))
    println(math::inverseLerp(1.0,1.0,2.0).isNaN())
    println(math::smoothstep(0.0,1.0,-1.0))
    println(math::smoothstep(0.0,1.0,2.0))
    println(math::smoothstep(1.0,0.0,0.25))
    println(math::smoothstep(1.0,1.0,1.0).isNaN())
    println(math::lerp(-1.0e308,1.0e308,0.5))
    println(math::inverseLerp(-1.0e308,1.0e308,0.0))
}"#,"6\n0\n18446744073709551615\n0\n36\n18446744073709551615\ntrue\n1\n2432902008176640000\ntrue\ntrue\n7\n0.75\ntrue\n0\n1\n0.84375\ntrue\n0\n0.5\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn console_input_utf8_empty_line_eof_and_errors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!(
            "stdin-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.nova"),
        r#"// nova: 0.2
func consume() -> Result<(), IoError> {
    let line = try Stdin::readLine()
    println(line ?? "EOF")
    let ch = try Stdin::readChar()
    println(ch ?? '?')
    let rest = try Stdin::readToEnd()
    println(rest ?? "EOF")
    let end = try Stdin::readToEnd()
    println(end.isNone())
    return Result::Success(())
}
func main(){
    if consume().isError(){ println("error") }
}"#,
    )
    .unwrap();
    for profile in ["debug", "release"] {
        let exe = root.join(format!("console-{profile}{}", std::env::consts::EXE_SUFFIX));
        let build = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(["build", "main.nova", "--profile", profile, "-o"])
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        for (input, expected) in [
            ("平\r\n🌏한\n끝".as_bytes(), "平\n🌏\n한\n끝\ntrue\n"),
            (b"\nX".as_slice(), "\nX\nEOF\ntrue\n"),
            (b"", "EOF\n?\nEOF\ntrue\n"),
            (b"last", "last\n?\nEOF\ntrue\n"),
            (b"\xff\n", "error\n"),
            (b"a\n\xf0\x90", "a\nerror\n"),
            (b"a\nX\xff", "a\nX\nerror\n"),
        ] {
            let path = root.join("input.bin");
            std::fs::write(&path, input).unwrap();
            let run = Command::new(&exe)
                .current_dir(&root)
                .stdin(std::fs::File::open(path).unwrap())
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&run.stdout),
                expected,
                "{profile} {input:?}"
            );
            assert!(run.stderr.is_empty());
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn file_path_text_lines_and_binary_roundtrip() {
    check_native_program(
        r#"// nova: 0.2
func exercise() -> Result<(), IoError> {
    let path = "파일.txt"
    try File::writeAllText(path, "한글\r\n\n")
    try File::append(path, "끝")
    let lines = try File::readLines(path)
    println(lines.length())
    println(lines[0])
    println(lines[1])
    println(lines[2])
    try File::writeAllText(path, "🌏")
    let text = try File::readAllText(path)
    println(text)
    let data: Array<uint8> = [0,255,1]
    try File::writeAllBytes(path,data)
    let raw = try File::readAllBytes(path)
    println(raw[0])
    println(raw[1])
    println(raw[2])
    println(File::readAllText(path).isError())
    println(File::readLines(path).isError())
    println(File::readAllBytes("missing").isError())
    println(File::writeAllText("", "bad").isError())
    try File::writeAllText(path, "")
    let empty = try File::readAllBytes(path)
    println(empty.length())
    return Result::Success(())
}
func main(){if exercise().isError(){println("error")}}
"#,
        "3\n한글\n\n끝\n🌏\n0\n255\n1\ntrue\ntrue\ntrue\ntrue\n0\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn file_path_management_and_cursor() {
    check_native_program(
        r#"// nova: 0.2
func exercise()->Result<(), IoError>{
let path="한.txt"
let file=try File::create(path)
let data="abc한"
try file.write(data.bytes())
let size=try file.size()
println(size)
let pos=try file.position()
println(pos)
let moved=try file.seek(1)
println(moved)
let next=try file.position()
println(next)
let replacement="Z"
try file.write(replacement.bytes())
try File::close(take file)
println(File::copy(path,path).isError())
try File::copy(path,"copy.txt")
try File::move("copy.txt","moved.txt")
let originalPresent=try File::exists("copy.txt")
println(originalPresent)
let present=try File::exists("moved.txt")
println(present)
let text=try File::readAllText("moved.txt")
println(text)
try File::remove("moved.txt")
println(File::remove("moved.txt").isError())
println(File::move(path,"").isError())
try File::remove(path)
return Result::Success(())
}
func main(){if exercise().isError(){println("error")}}
"#,
        "6\n6\n1\n1\ntrue\nfalse\ntrue\naZc한\ntrue\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn directory_operations_and_sorted_entries() {
    check_native_program(
        r#"// nova: 0.2
func exercise()->Result<(), IoError>{
let cwd=try Directory::current()
let tmp=try Directory::temp()
let here=try Directory::exists(cwd)
println(here)
println(tmp.length()>0)
try Directory::create("tree")
println(Directory::create("tree").isError())
let empty=try Directory::list("tree")
println(empty.length())
try Directory::createAll("tree/한글/sub")
try Directory::createAll("tree/한글/sub")
try File::writeAllText("tree/z","abc")
try File::writeAllText("tree/a","")
let names=try Directory::list("tree")
let dirs=try Directory::listDirectories("tree")
let files=try Directory::listFiles("tree")
println(names.length())
println(dirs.length())
println(dirs[0])
println(files.length())
println(files[0])
println(files[1])
let isDir=try Directory::exists("tree/z")
println(isDir)
println(Directory::remove("tree").isError())
try Directory::remove("tree/한글/sub")
try Directory::removeAll("tree")
let remains=try Directory::exists("tree")
println(remains)
println(Directory::list("tree").isError())
println(Directory::createAll("").isError())
return Result::Success(())
}
func main(){if exercise().isError(){println("error")}}
"#,
        "true\ntrue\ntrue\n0\n3\n1\n한글\n2\na\nz\nfalse\ntrue\nfalse\ntrue\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn path_operations_native_separators_and_errors() {
    let expected=format!("base{0}한.txt\nbase{0}한.txt\nbase\n한.txt\n한\ntxt\n한.md\n한\nchild\n..{0}two\n.\ntrue\ntrue\ntrue\ntrue\ntrue\n",std::path::MAIN_SEPARATOR);
    check_native_program(
        r#"// nova: 0.2
func exercise()->Result<(),IoError>{
let a=try Path::join("base","한.txt")
let b=try Path::combine("base","한.txt")
println(a)
println(b)
let parent=try Path::parent(a)
println(parent)
let name=try Path::fileName(a)
println(name)
let stem=try Path::fileStem(a)
println(stem)
let ext=try Path::extension(a)
println(ext)
let changed=try Path::changeExtension(name,"md")
println(changed)
let removed=try Path::changeExtension(changed,"")
println(removed)
let n=try Path::normalize("base/./../child")
println(n)
let rel=try Path::relative("base/one","base/two")
println(rel)
let same=try Path::relative("base","base")
println(same)
let absolute=try Path::absolute(a)
let isAbs=try Path::isAbsolute(absolute)
println(isAbs)
let isRel=try Path::isRelative(a)
println(isRel)
let real=try Path::canonicalize(".")
let valid=try Directory::exists(real)
println(valid)
println(Path::canonicalize("missing-dir").isError())
println(Path::changeExtension("a.txt","a/b").isError())
return Result::Success(())
}
func main(){if exercise().isError(){println("error")}}
"#,
        &expected,
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn duration_units_and_instant_elapsed() {
    check_native_program(
        r#"// nova: 0.2
pure func scale(n:uint64)->uint64{return Duration::fromSeconds(n).asMillis()}
func main(){
println(Duration::fromNanos(uint64::maxValue()).asNanos())
println(Duration::fromMicros(1999).asMillis())
println(Duration::fromMillis(2).asMicros())
println(scale(5))
println(Duration::fromMinutes(2).asSeconds())
println(Duration::fromHours(1).asNanos())
let start=Instant::now()
let end=Instant::now()
println(start.durationSince(end).asNanos())
println(end.durationSince(start).asNanos()<=start.elapsed().asNanos())
}"#,
        "18446744073709551615\n1\n2000\n5000\n120\n3600000000000\n0\ntrue\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn duration_overflow_is_checked() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("dur-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.nova"),
        "func main(){let d=Duration::fromHours(5124096)}",
    )
    .unwrap();
    for profile in ["debug", "release"] {
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .current_dir(&root)
            .args(["run", "main.nova", "--profile", profile])
            .output()
            .unwrap();
        let message = String::from_utf8_lossy(&run.stderr);
        assert!(
            !run.status.success() && message.contains("overflow"),
            "{profile}: {message}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn stopwatch_monotonic_transitions_and_resume() {
    check_native_program(
        r#"// nova: 0.2
use time::Stopwatch
func main(){
    var watch = Stopwatch()
    println(watch.isRunning())
    println(watch.elapsed().asNanos())
    watch.start()
    var attempts = 0
    while watch.elapsed().asNanos() == 0 && attempts < 100000 {
        attempts += 1
    }
    let first = watch.elapsed().asNanos()
    println(first > 0)
    watch.start()
    println(watch.isRunning())
    watch.stop()
    let frozen = watch.elapsed().asNanos()
    println(frozen >= first)
    watch.stop()
    println(watch.elapsed().asNanos() == frozen)
    watch.start()
    println(watch.elapsed().asNanos() >= frozen)
    watch.reset()
    println(watch.isRunning())
    println(watch.elapsed().asNanos())
    watch.restart()
    println(watch.isRunning())
    watch.stop()
    println(watch.isRunning())
}"#,
        "false\n0\ntrue\ntrue\ntrue\ntrue\ntrue\nfalse\n0\ntrue\nfalse\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn datetime_utc_calendar_and_full_range_roundtrip() {
    check_native_program(r#"// nova: 0.2
use datetime
func roundtrip(t:int64){
    let date=datetime::fromUnixTimestamp(t)
    println(date.format())
    match datetime::parse(date.format()){
        Option::Some(v)=>{println(v.toUnixTimestamp()==t)}
        Option::None=>{println(false)}
    }
}
func main(){
    let date = datetime::fromUnixTimestamp(-1)
    println(date.year())
    println(date.month())
    println(date.day())
    println(date.hour())
    println(date.minute())
    println(date.second())
    println(date.millisecond())
    println(date.dayOfWeek())
    println(date.isLeapYear())
    println(date.toUnixTimestamp())
    println(date.format())
    println(datetime::parse(date.format()).isSome())
    roundtrip(int64::minValue())
    roundtrip(int64::maxValue())
    roundtrip(0)
    roundtrip(951782400000)
    println(datetime::fromUnixTimestamp(951782400000).isLeapYear())
    println(datetime::fromUnixTimestamp(-2208988800000).isLeapYear())
    println(datetime::parse("1900-02-29T00:00:00.000Z").isNone())
    println(datetime::parse("2024-02-29T00:00:00.000Z").isSome())
    println(datetime::parse("2024-02-29T00:00:60.000Z").isNone())
    println(datetime::parse("2024-02-29T00:00:00.000X").isNone())
    println(datetime::parse("+292278994-08-17T07:12:55.808Z").isNone())
    println(datetime::parse("-292275055-05-16T16:47:04.191Z").isNone())
    let now = datetime::utcNow()
    println(now.month() >= 1 && now.month() <= 12)
}"#,"1969\n12\n31\n23\n59\n59\n999\n3\nfalse\n-1\n1969-12-31T23:59:59.999Z\ntrue\n-292275055-05-16T16:47:04.192Z\ntrue\n+292278994-08-17T07:12:55.807Z\ntrue\n1970-01-01T00:00:00.000Z\ntrue\n2000-02-29T00:00:00.000Z\ntrue\ntrue\nfalse\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn datetime_offset_roundtrip_and_local_now() {
    check_native_program(r#"// nova: 0.2
use datetime
func main(){
    match datetime::withOffset(0,-210){
        Option::Some(d)=>{
            println(d.format())
            println(d.dayOfWeek())
            println(d.offsetMinutes())
        }
        Option::None=>{println("missing")}
    }
    match datetime::parse("1970-01-01T05:30:00.000+05:30") {
        Option::Some(d)=>{println(d.toUnixTimestamp())}
        Option::None=>{println("missing")}
    }
    println(datetime::parse("1969-12-31T20:30:00.000-03:30").isSome())
    println(datetime::parse("1970-01-01T00:00:00.000+24:00").isNone())
    println(datetime::parse("1970-01-01T00:00:00.000+01:60").isNone())
    println(datetime::withOffset(int64::maxValue(),1).isNone())
    println(datetime::withOffset(int64::minValue(),-1).isNone())
    println(datetime::utcNow().isUtc())
    match datetime::now(){
        Option::Some(local)=>{
            println(local.isUtc())
            match datetime::parse(local.format()){
                Option::Some(other)=>{println(other.toUnixTimestamp()==local.toUnixTimestamp())}
                Option::None=>{println("invalid")}
            }
        }
        Option::None=>{println("missing")}
    }
}"#,"1969-12-31T20:30:00.000-03:30\n3\n-210\n0\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\nfalse\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn random_reproducible_sampling_rejection_and_shuffle() {
    // After the first word, a bound of 2^63+1 rejects words 2 and 3.
    // Verify both the accepted residue and the next raw word.
    check_native_program(r#"// nova: 0.2
use random
func main(){
    var state = random::seed(0)
    println(random::next(change state))
    println(random::nextBool(change state))
    let real = random::nextFloat(change state)
    println(real * 9007199254740992.0 == 238094247788840.0)
    println(random::nextInt(change state, 10).unwrap())
    println(random::range(change state, 11, 15).unwrap())
    var items = ["a","b","c","d","e"]
    let selected = random::choice(change state, items)
    println((take selected).unwrap())
    random::shuffle(change state, change items)
    for item in items.iter() { print(item) }
    println()
    var replay = random::seed(0)
    println(random::nextInt(change replay, 0).isNone())
    println(random::range(change replay, 7, 7).isNone())
    println(random::range(change replay, 8, 7).isNone())
    var empty: Array<int> = []
    println(random::choice(change replay, empty).isNone())
    random::shuffle(change replay, change empty)
    var single = [42]
    random::shuffle(change replay, change single)
    println(random::next(change replay))
    println(random::nextInt(change replay, 9223372036854775809).unwrap())
    println(random::next(change replay))
    println(random::range(change replay, 18446744073709551614, uint64::maxValue()).unwrap())
    var nums = [1,2,3,4]
    let copy = nums.clone()
    random::shuffle(change replay, change nums)
    println(copy[0] == 1 && copy[3] == 4)
    println(nums[0]+nums[1]+nums[2]+nums[3])
}"#,"16294208416658607535\nfalse\ntrue\n4\n14\na\nbecad\ntrue\ntrue\ntrue\ntrue\n16294208416658607535\n8686239339925766635\n1961750202426094747\n18446744073709551614\ntrue\n10\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn generic_alias_keeps_method_owners_across_interface_specializations() {
    check_native_program(
        r#"// nova: 0.2
interface Copyable { func copy(self)->Self }
struct Box<T> implements Copyable {
    let value:T
    func copy(self)->Box<T>{return self}
}
type Wrapped<T> = Box<T>
func main(){
    let i:Wrapped<int> = Box(42)
    let b:Wrapped<bool> = Box(true)
    println(i.copy().value)
    println(b.copy().value)
    println(i.copy().value)
}"#,
        "42\ntrue\n42\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn productivity_alias_const_and_enumerated_destructuring() {
    check_native_program(
        r#"// nova: 0.2
type Rows<T> = Array<T>
const (base, step) = (2*3, 1+2)
func main(){
    let rows:Rows<int> = [base, base+step]
    let indexed = rows.enumerate()
    for pair in indexed.iter(){
        let (i, value) = pair
        println($"{i}={value}")
    }
}"#,
        "0=6\n1=9\n",
    );
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn time_display_interpolation_output_and_conversion() {
    check_native_program(r#"// nova: 0.2
func main(){
let d=Duration::fromNanos(uint64::maxValue())
println(d)
println(d.toString())
let n=7
println($"value={d} {n:03}")
let wall=Clock::wallNow()
let text=wall.toString()
println(text.endsWith("ms"))
let line=$"{wall}"
println(line.startsWith(text) && line.length()==text.length())
}"#,"18446744073709551615ns\n18446744073709551615ns\nvalue=18446744073709551615ns 007\ntrue\ntrue\n");
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn testing_assertions_accept_matching_values() {
    check_native_program(
        r#"// nova: 0.2
use testing
func main(){
    testing::assert(true)
    testing::assertTrue(true)
    testing::assertFalse(false)
    testing::assertEqual(42,42)
    testing::assertNotEqual(true,false)
    testing::assertApproxEqual(1.25,1.0,0.25)
    let some:Option<int>=Option::Some(3)
    let empty:Option<int>=none
    let ok:Result<int,string>=Result::Success(1)
    let bad:Result<int,string>=Result::Error("bad")
    testing::assertSome(some)
    testing::assertNone(empty)
    testing::assertOk(ok)
    testing::assertErr(bad)
    testing::assertEqual("한","한")
    testing::assertNotEqual("한글","한")
    println("passed")
}"#,
        "passed\n",
    );
}
#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn testing_failures_report_reason_and_stop() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("assert-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for (source, location, reason) in [
        (
            r#"// nova: 0.2
use testing
func main(){
    let marker = "한"; testing::assertEqual(2,3)
    println("continued")
}"#,
            "4:23",
            "assertEqual expected 3, got 2",
        ),
        (
            r#"// nova: 0.2
use testing as t
func main(){
    let empty:Option<int>=none
    t::assertSome(empty)
    println("continued")
}"#,
            "5:5",
            "assertSome found None",
        ),
    ] {
        std::fs::write(root.join("main.nova"), source).unwrap();
        for profile in ["debug", "release"] {
            let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&root)
                .args(["run", "main.nova", "--profile", profile])
                .output()
                .unwrap();
            let message = String::from_utf8_lossy(&run.stderr);
            assert!(
                !run.status.success()
                    && run.stdout.is_empty()
                    && message.starts_with(&format!(
                        "main.nova:{location}: Nova panic: N8401 testing: {reason} at file#0:"
                    )),
                "{profile}: {message}"
            );
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn debug_module_locations_streams_and_assertions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("dbg-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for profile in ["debug", "release"] {
        for fail in [false, true] {
            let source = r#"// nova: 0.2
use debug as dbg
func main(){
    let loc = dbg::sourceLocation()
    dbg::debugPrint(loc)
    dbg::debugPrint(42)
    dbg::debugPrint(dbg::typeName(42))
    dbg::debugPrint(dbg::sizeOf(loc))
    dbg::debugPrint(dbg::alignOf(loc))
    let sample = Sample(true, 7)
    dbg::debugPrint(dbg::typeName(sample))
    dbg::debugPrint(dbg::sizeOf(sample))
    dbg::debugPrint(dbg::alignOf(sample))
    dbg::debugAssert(true)
    dbg::debugAssert(CONDITION, "broken")
    println("done")
}
struct Sample { let flag:bool
let n:int }"#
                .replace("CONDITION", if fail { "false" } else { "true" });
            std::fs::write(root.join("main.nova"), source).unwrap();
            let run = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&root)
                .args(["run", "main.nova", "--profile", profile])
                .output()
                .unwrap();
            let message = String::from_utf8_lossy(&run.stderr);
            assert_eq!(run.status.success(), !fail, "{profile}: {message}");
            assert!(
                message.starts_with("main.nova:4:15\n42\nint\n24\n8\nSample\n8\n4\n"),
                "{profile}: {message}"
            );
            if fail {
                assert!(
                    run.stdout.is_empty()
                        && message.contains("\nmain.nova:15:5: Nova panic: ")
                        && message.contains("N8402 debugAssert: broken"),
                    "{message}"
                );
            } else {
                assert_eq!(run.stdout, b"done\n");
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and a supported x64 native linker"]
fn debug_module_location_unicode_columns_and_local_precedence() {
    check_native_program(
        r#"// nova: 0.2
use debug::sourceLocation
func main(){
    print("한"); println(sourceLocation())
}"#,
        "한main.nova:4:25\n",
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/native-profile-tests")
        .join(format!("localdbg-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("debug.nova"),
        r#"public func sourceLocation()->string{return "custom"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("main.nova"),
        "use debug;func main(){print(debug::sourceLocation())}",
    )
    .unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_nova"))
        .current_dir(&root)
        .args(["run", "main.nova", "--source-root", "."])
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"custom\n");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn v03_examples_match_fixtures_and_real_input() {
    use std::fs;
    use std::process::Stdio;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/v03")
        .canonicalize()
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "nova-v03-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("reports")).unwrap();
    fs::write(dir.join("reports/b.txt"), "one\r\n\n한글🙂").unwrap();
    fs::write(dir.join("reports/a.txt"), "").unwrap();
    fs::write(dir.join("name.txt"), "한글🙂\r\n").unwrap();
    for profile in ["debug", "release"] {
        let mut test = Command::new(env!("CARGO_BIN_EXE_nova"));
        test.current_dir(&dir).arg("test");
        for i in 1..=20 {
            let prefix = format!("{i:02}_");
            let paths: Vec<_> = fs::read_dir(&root)
                .unwrap()
                .map(|item| item.unwrap().path())
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "nova")
                        && p.file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with(&prefix)
                })
                .collect();
            assert_eq!(paths.len(), 1, "{prefix}");
            assert!(paths[0].with_extension("stdout.txt").is_file());
            test.arg(&paths[0]);
        }
        let out = test
            .args(["--profile", profile, "--timeout-ms", "45000", "--jobs", "2"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{profile}: {out:?}");
        for (name, arg, expected) in [
            ("02_console_input", None, "Hello, 한글🙂!\n"),
            ("13_file_reader", Some("reports/b.txt"), "one\n\n한글🙂\n"),
            ("13_file_reader", Some("missing"), "cannot read file\n"),
            ("14_directory_browser", Some("reports"), "a.txt\nb.txt\n"),
            (
                "14_directory_browser",
                Some("missing"),
                "cannot read directory\n",
            ),
        ] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_nova"));
            cmd.current_dir(&dir)
                .arg("run")
                .arg(root.join(format!("{name}.nova")))
                .args(["--profile", profile]);
            if let Some(path) = arg {
                cmd.args(["--", path]);
            } else {
                cmd.stdin(Stdio::from(fs::File::open(dir.join("name.txt")).unwrap()));
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{profile} {name}: {out:?}");
            assert_eq!(out.stdout, expected.as_bytes(), "{profile} {name}");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires LLVM 21.1.8 and native linking"]
fn v03_projects_process_real_data() {
    use std::fs;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/v03/projects")
        .canonicalize()
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "nova-projects-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    for profile in ["debug", "release"] {
        let build = |name: &str| {
            let path = dir.join(format!("{name}-{profile}{}", std::env::consts::EXE_SUFFIX));
            let out = Command::new(env!("CARGO_BIN_EXE_nova"))
                .current_dir(&dir)
                .arg("build")
                .arg(root.join(format!("{name}.nova")))
                .args(["--profile", profile, "-o"])
                .arg(&path)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{profile} {name}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            path
        };
        let run = |exe: &PathBuf, args: &[&str], input: &str| {
            let stdin = dir.join("stdin.txt");
            fs::write(&stdin, input).unwrap();
            let out = Command::new(exe)
                .current_dir(&dir)
                .args(args)
                .stdin(fs::File::open(stdin).unwrap())
                .output()
                .unwrap();
            assert!(
                out.status.success() && out.stderr.is_empty(),
                "{profile} {exe:?}: {out:?}"
            );
            String::from_utf8(out.stdout).unwrap()
        };
        let calc = build("calculator");
        for (input, expected) in [
            ("3 hypot 4", "5"),
            ("3 / 2", "1.5"),
            ("1 / 0", "division by zero"),
            ("x + 1", "invalid number"),
            ("2 ^ 4", "unknown operator"),
            ("1e308 * 1e308", "out of range"),
        ] {
            assert_eq!(run(&calc, &[], input), format!("{expected}\n"), "{input}");
        }
        let text = build("text_analyzer");
        fs::write(dir.join("in.txt"), "한🙂\r\n한\n").unwrap();
        assert_eq!(
            run(&text, &["in.txt", "out.txt", "한", "글"], ""),
            "lines=2 scalars=6 matches=2\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("out.txt")).unwrap(),
            "글🙂\r\n글\n"
        );
        assert_eq!(
            run(&text, &["missing", "out.txt", "a", "b"], ""),
            "file error\n"
        );
        let grades = build("grades");
        fs::write(dir.join("scores.csv"), "1,60\n2,90\n3,90\n").unwrap();
        for (input, output) in [("scores.csv", "rank.csv"), ("rank.csv", "again.csv")] {
            assert_eq!(
                run(&grades, &[input, output], ""),
                "students=3 average=80 best=90\n"
            );
            assert_eq!(
                fs::read_to_string(dir.join(output)).unwrap(),
                "2,90\n3,90\n1,60\n"
            );
        }
        fs::write(dir.join("scores.csv"), "1,101\n").unwrap();
        assert_eq!(
            run(&grades, &["scores.csv", "rank.csv"], ""),
            "invalid student\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("rank.csv")).unwrap(),
            "2,90\n3,90\n1,60\n"
        );
        let game = build("expedition");
        let play = || {
            let log = run(&game, &[], "");
            let (steps, time) = log.split_once("elapsed=").unwrap();
            time.trim()
                .strip_suffix("ns")
                .unwrap()
                .parse::<u64>()
                .unwrap();
            let mut lines = steps.lines().collect::<Vec<_>>();
            let summary = lines.pop().unwrap();
            assert!((5..=7).contains(&lines.len()), "{log}");
            assert_eq!(summary, format!("distance={} supplies=0", lines.len()));
            for (i, line) in lines.iter().enumerate() {
                assert!(line.starts_with(&format!("step={} energy=", i + 1)));
            }
            steps.to_owned()
        };
        assert_eq!(play(), play());
    }
    fs::remove_dir_all(dir).unwrap();
}
