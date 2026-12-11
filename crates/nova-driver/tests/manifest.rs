use nova_driver::package::{Dependency, Kind, Manifest};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
const EXAMPLE: &str = include_str!("../../../examples/hello-package/nova.toml");

fn package() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/package-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    for name in ["main.nova", "greeting.nova", "문#서.nova"] {
        std::fs::write(root.join("src").join(name), "").unwrap();
    }
    root.join("nova.toml")
}

#[test]
fn manifest_resolves_profiles_targets_and_literal_hashes_relative_to_itself() {
    let file = package();
    let source = EXAMPLE
        .replace("0.1.0", "1.2.3-rc.1+build.01")
        .replace("\"src/main.nova\"", "'src/문#서.nova' # inline comment")
        + "\n[dependencies]\nmath = { path = '../math' }\n";
    std::fs::write(&file, source.replace('\n', "\r\n")).unwrap();
    let p = Manifest::read(&file).unwrap();
    assert_eq!(p.name, "hello");
    assert_eq!(p.version, "1.2.3-rc.1+build.01");
    assert!(!p.debug.optimize && p.debug.debug_info);
    assert!(p.release.optimize && !p.release.debug_info);
    assert_eq!(
        p.select(None, true).unwrap().path,
        p.root.join("src/문#서.nova")
    );
    assert_eq!(p.select(Some("greeting"), false).unwrap().kind, Kind::Lib);
    assert!(p.select(None, false).is_err());
    assert!(p.select(Some("greeting"), true).is_err());
    assert_eq!(
        p.dependencies["math"],
        Dependency::Path(PathBuf::from("../math"))
    );
}

#[test]
fn manifest_rejects_duplicate_unknown_or_unsafe_inputs_before_compilation() {
    let file = package();
    for (old, new, message) in [
        ("schema-version = 1", "schema-version = 2", "schema-version"),
        ("[package]", "[package]\n[package]", "duplicate"),
        ("[package]", "[package]\nname='again'", "duplicate"),
        ("[package]", "[package]\npost-install='x'", "unknown"),
        ("name = \"hello\"", "name='Hello'", "package name"),
        ("0.1.0", "01.1.0", "version"),
        ("0.1.0", "1.2.3-01", "version"),
        ("0.1.0", "1.2.3+build..01", "version"),
        ("0.1.0", "1.2", "version"),
        ("edition = \"0.1\"", "edition = '1.0'", "edition"),
        ("kind = \"lib\"", "kind='dll'", "target kind"),
        ("name = \"greeting\"", "name='hello'", "duplicate target"),
        (
            "src/greeting.nova",
            "src/MAIN.nova",
            "duplicate target path",
        ),
        ("src/main.nova", "../escape.nova", "invalid target path"),
        ("src/main.nova", "C:/outside.nova", "invalid target path"),
        ("src/main.nova", "/outside.nova", "invalid target path"),
        ("src/main.nova", "src/foo.txt", "invalid target path"),
        ("src/main.nova", "src/missing.nova", "missing.nova"),
        ("debug-info = true", "debug-info = 'true'", "boolean"),
        ("opt-level = \"2\"", "opt-level = '3'", "opt-level"),
        ("[profile.release]", "[profile.debug]", "duplicate profile"),
        (
            "[profile.release]",
            "[profile.release] injection",
            "unknown",
        ),
        ("edition = \"0.1\"", "edition = '0.1' 'tail'", "trailing"),
        ("edition = \"0.1\"", "edition = '0.1", "unterminated"),
        (
            "[package]",
            "[dependencies]\na={path='../a'}\na={path='../b'}\n[package]",
            "duplicate",
        ),
        (
            "[package]",
            "[dependencies]\na={path='../a',cmd='x'}\n[package]",
            "expected }",
        ),
    ] {
        std::fs::write(&file, EXAMPLE.replacen(old, new, 1)).unwrap();
        let error = Manifest::read(&file).unwrap_err();
        assert!(error.contains(message), "{new}: {error}");
    }
    std::fs::write(&file, vec![b' '; 1024 * 1024 + 1]).unwrap();
    assert!(Manifest::read(&file).unwrap_err().contains("1 MiB"));
    std::fs::write(&file, [0xff]).unwrap();
    assert!(Manifest::read(&file).is_err());
}

#[cfg(unix)]
#[test]
fn manifest_rejects_target_symlink_escape() {
    let file = package();
    std::os::unix::fs::symlink(
        "../nova.toml",
        file.parent().unwrap().join("src/alias.nova"),
    )
    .unwrap();
    std::fs::write(&file, EXAMPLE.replace("src/main.nova", "src/alias.nova")).unwrap();
    assert!(Manifest::read(&file).unwrap_err().contains("symlink"));
}
