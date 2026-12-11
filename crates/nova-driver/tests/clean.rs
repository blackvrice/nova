use nova_driver::package::Manifest;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn package() -> Manifest {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/clean-tests")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("nova.toml"),
        include_str!("../../../examples/packages/values/nova.toml"),
    )
    .unwrap();
    fs::write(root.join("src/lib.nova"), "original").unwrap();
    Manifest::read(&root.join("nova.toml")).unwrap()
}

fn build(package: &Manifest, id: &str) -> PathBuf {
    let dir = package.build_root().unwrap().join(id);
    fs::create_dir(&dir).unwrap();
    for file in [
        "module.ll",
        "module.obj",
        "module.metadata.json",
        "runtime.rs",
        "nova-program.exe",
        "nova-program.pdb",
    ] {
        fs::write(dir.join(file), file).unwrap();
    }
    package.finish_build(&dir).unwrap();
    dir
}

fn preserved(path: &Path, bytes: &str) {
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        bytes,
        "{}",
        path.display()
    );
}

#[test]
fn clean_recognizes_linux_outputs_and_rejects_mixed_target_directories() {
    let package = package();
    let linux = package.build_root().unwrap().join("1-456-0");
    fs::create_dir(&linux).unwrap();
    for name in [
        "module.ll",
        "module.metadata.json",
        "runtime.rs",
        "module.o",
        "nova-program",
    ] {
        fs::write(linux.join(name), name).unwrap();
    }
    for name in ["module.obj", "nova-program.exe", "nova-program.pdb"] {
        let unexpected = linux.join(name);
        fs::write(&unexpected, name).unwrap();
        assert!(package.finish_build(&linux).is_err());
        fs::remove_file(unexpected).unwrap();
    }
    package.finish_build(&linux).unwrap();
    let windows = build(&package, "2-456-0");
    fs::write(windows.join("module.o"), "do not clean").unwrap();
    assert_eq!(package.clean(true).unwrap(), (1, 1));
    assert!(linux.exists());
    assert_eq!(package.clean(false).unwrap(), (1, 1));
    assert!(!linux.exists());
    preserved(&windows.join("module.o"), "do not clean");
}

#[test]
fn clean_skips_unrecorded_modified_and_extra_files_and_has_no_effect_on_inputs() {
    let package = package();
    assert_eq!(package.clean(false).unwrap(), (0, 0));
    assert!(!package.root.join("target").exists());
    let good = build(&package, "1-123-0");
    let changed = build(&package, "2-123-0");
    let extra = build(&package, "3-123-0");
    let broken = build(&package, "4-123-0");
    let partial = package.build_root().unwrap().join("5-123-0");
    fs::create_dir(&partial).unwrap();
    fs::write(partial.join("module.ll"), "partial").unwrap();
    fs::write(changed.join("module.obj"), "user edit").unwrap();
    fs::write(extra.join("notes.txt"), "notes").unwrap();
    fs::write(broken.join(".nova-build-v1"), "../../nova.toml").unwrap();
    fs::write(package.root.join("nova.lock"), "saved").unwrap();
    fs::write(package.root.join("target/foreign.exe"), "external").unwrap();
    assert_eq!(package.clean(true).unwrap(), (1, 4));
    assert!(good.exists());
    assert_eq!(package.clean(false).unwrap(), (1, 4));
    assert!(!good.exists());
    assert_eq!(package.clean(false).unwrap(), (0, 4));
    preserved(&changed.join("module.obj"), "user edit");
    preserved(&extra.join("notes.txt"), "notes");
    preserved(&partial.join("module.ll"), "partial");
    preserved(&broken.join("module.obj"), "module.obj");
    preserved(&package.root.join("src/lib.nova"), "original");
    preserved(&package.root.join("nova.lock"), "saved");
    preserved(&package.root.join("target/foreign.exe"), "external");
    assert!(package.path.is_file());
}

#[cfg(unix)]
#[test]
fn clean_never_follows_symlinked_roots_builds_or_files() {
    use std::os::unix::fs::symlink;
    let package = package();
    let foreign = package.root.join("elsewhere");
    fs::create_dir(&foreign).unwrap();
    symlink(&foreign, package.root.join("target")).unwrap();
    assert!(package.clean(false).is_err());
    assert!(package.build_root().is_err());
    fs::remove_file(package.root.join("target")).unwrap();
    let build = build(&package, "1-123-0");
    let file = foreign.join("module.obj");
    fs::write(&file, "module.obj").unwrap();
    fs::remove_file(build.join("module.obj")).unwrap();
    symlink(&file, build.join("module.obj")).unwrap();
    symlink(&foreign, package.build_root().unwrap().join("2-123-0")).unwrap();
    assert_eq!(package.clean(false).unwrap(), (0, 2));
    preserved(&file, "module.obj");
    assert!(build.join("module.obj").is_symlink());
}
