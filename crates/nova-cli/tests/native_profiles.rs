//! A deterministic semantic oracle for formatting and native optimization.
#![cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
))]

use std::fmt::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const PRELUDE: &str = r#"
struct Marker {
    let value: int
    drop { print("drop {self.value}") }
}

func mark(value: int) -> int { print("arg {value}"); return value }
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
        Result::Success(n) => { print("성공 🙂 {n}") },
        Result::Error(n) => { print("오류 🙂 {n}") },
    }
}

func main() {
"#;

fn cases(seed: u32) -> (String, String) {
    let mut source = PRELUDE.to_owned();
    let mut expected = String::new();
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
    (source.replace('\n', "\r\n"), expected)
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
    }
    std::fs::remove_dir_all(root).unwrap();
}
