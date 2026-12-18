use nova_driver::package::{
    artifact::{Artifact, Inputs},
    PackageIdentity,
};
use std::fs;
use std::path::PathBuf;

fn directory() -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/object-cache-tests")
        .join(format!(
            "{}-{:?}-{}",
            std::process::id(),
            std::thread::current().id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&path).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    path.canonicalize().unwrap()
}

#[cfg(any(unix, windows))]
#[test]
fn cache_rechecks_ancestors_after_slot_selection() {
    let root = directory();
    let parent = root.join("parent");
    let trusted = parent.join("cache");
    fs::create_dir_all(&trusted).unwrap();
    #[cfg(unix)]
    fs::set_permissions(
        &trusted,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    // PathBuf::push normalizes .. on verbatim Windows paths.
    let mut raw = trusted.as_os_str().to_owned();
    raw.push(std::path::MAIN_SEPARATOR_STR);
    raw.push("..");
    raw.push(std::path::MAIN_SEPARATOR_STR);
    raw.push("cache");
    assert!(artifact.slot(std::path::Path::new(&raw)).is_none());
    let slot = artifact.slot(&trusted).unwrap();
    slot.publish(b"original").unwrap();
    assert_eq!(slot.read().unwrap(), b"original");
    let moved = root.join("moved");
    fs::rename(&parent, &moved).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&moved, &parent).unwrap();
    #[cfg(windows)]
    {
        let result = std::process::Command::new("cmd")
            .current_dir(&root)
            .args(["/c", "mklink", "/J", "parent", "moved"])
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    assert!(artifact.slot(&trusted).is_none());
    assert!(slot.read().is_none());
    assert_eq!(
        slot.publish(b"replacement").unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        artifact.slot(&moved.join("cache")).unwrap().read().unwrap(),
        b"original"
    );
}

#[cfg(unix)]
#[test]
fn cache_rejects_group_and_world_writable_directories_and_records() {
    use std::os::unix::fs::PermissionsExt;
    let root = directory();
    let cache = root.join("nova-objects-v1");
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    for bit in [0o020, 0o002] {
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700 | bit)).unwrap();
        assert!(artifact.slot(&root).is_none());
    }
    assert!(!cache.exists());
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let slot = artifact.slot(&root).unwrap();
    slot.publish(b"valid").unwrap();
    let record = fs::read_dir(&cache)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let alias = root.join("external-alias");
    fs::hard_link(&record, &alias).unwrap();
    assert!(slot.read().is_none());
    let original = fs::read(&alias).unwrap();
    slot.publish(b"independent").unwrap();
    assert_eq!(slot.read().unwrap(), b"independent");
    assert_eq!(fs::read(alias).unwrap(), original);
    for bit in [0o020, 0o002] {
        fs::set_permissions(&cache, fs::Permissions::from_mode(0o700 | bit)).unwrap();
        assert!(artifact.slot(&root).is_none());
        fs::set_permissions(&cache, fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&record, fs::Permissions::from_mode(0o600 | bit)).unwrap();
        assert!(slot.read().is_none());
        slot.publish(b"valid").unwrap();
        assert_eq!(slot.read().unwrap(), b"valid");
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn stale_cache_slot_cannot_follow_a_replacement_directory() {
    let root = directory();
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    let old = artifact.slot(&root).unwrap();
    old.publish(b"original").unwrap();
    fs::rename(root.join("nova-objects-v1"), root.join("saved")).unwrap();
    let new = artifact.slot(&root).unwrap();
    new.publish(b"replacement").unwrap();
    assert!(old.read().is_none());
    assert_eq!(
        old.publish(b"stale").unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(new.read().unwrap(), b"replacement");
    fs::rename(root.join("nova-objects-v1"), root.join("other")).unwrap();
    fs::rename(root.join("saved"), root.join("nova-objects-v1")).unwrap();
    assert_eq!(old.read().unwrap(), b"original");
    assert!(new.read().is_none());
}

fn packages() -> Vec<PackageIdentity> {
    ["app", "math", "base"]
        .into_iter()
        .map(|name| PackageIdentity {
            name: name.into(),
            version: "1.0.0".into(),
            source: format!("path:../{name}"),
            checksum: "a".repeat(64),
        })
        .collect()
}

fn inputs(packages: &[PackageIdentity]) -> Inputs<'_> {
    Inputs {
        compiler: "0.1",
        compiler_build: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        runtime_abi: 1,
        runtime: b"runtime",
        target: "x86_64-pc-windows-msvc",
        target_name: "app",
        profile: "debug",
        options: "-O0",
        llvm_ir: b"test IR",
        toolchain: "clang 21",
        root: "app",
        packages,
        exports: vec![
            ("entry".into(), "void ()".into()),
            ("add".into(), "i32 (i32, i32)".into()),
        ],
    }
}

#[test]
fn artifact_canonical_metadata_binds_all_semantic_inputs() {
    let mut packages = packages();
    let expected = Artifact::new(inputs(&packages)).unwrap().metadata(b"abc");
    assert!(expected.contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    assert!(expected.contains("\"layout_abi_hash\""));
    assert_eq!(expected.lines().count(), 1);
    packages.reverse();
    let mut reordered = inputs(&packages);
    reordered.exports.reverse();
    assert_eq!(Artifact::new(reordered).unwrap().metadata(b"abc"), expected);
    for n in 0..13 {
        let mut changed = packages.clone();
        if n == 0 {
            changed[0].checksum = "b".repeat(64);
        }
        let mut data = inputs(&changed);
        match n {
            0 => (),
            12 => {
                data.compiler_build =
                    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            }
            1 => data.compiler = "0.2",
            2 => data.runtime_abi = 2,
            3 => data.runtime = b"runtime2",
            4 => data.target = "x86_64-unknown-linux-gnu",
            5 => data.target_name = "example",
            6 => data.profile = "release",
            7 => data.options = "-O2",
            8 => data.llvm_ir = b"different IR",
            9 => data.toolchain = "clang 22",
            10 => data.exports[0].1 = "i32 ()".into(),
            11 => data.root = "math",
            _ => unreachable!(),
        }
        assert_ne!(
            Artifact::new(data).unwrap().metadata(b"abc"),
            expected,
            "{n}"
        );
    }
    let mut data = inputs(&packages);
    data.exports.push(("x".into(), "x".repeat(1024 * 1024)));
    assert!(Artifact::new(data).is_none());
}

#[test]
fn artifact_cache_corrupt_truncated_mismatched_and_oversized_records_are_misses() {
    let dir = directory();
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    assert!(artifact.slot(std::path::Path::new("relative")).is_none());
    let slot = artifact.slot(&dir).unwrap();
    assert_eq!(slot.read(), None);
    slot.publish(b"abc").unwrap();
    let cache = dir.join("nova-objects-v1");
    let path = fs::read_dir(&cache)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let record = fs::read(&path).unwrap();
    let mut wrong = inputs(&packages);
    wrong.runtime_abi += 1;
    let foreign = Artifact::new(wrong).unwrap().metadata(b"abc") + "abc";
    for invalid in [
        vec![],
        b"partial".to_vec(),
        record[..record.len() - 1].to_vec(),
        foreign.into_bytes(),
        (artifact.metadata(b"abc") + "abd").into_bytes(),
        vec![b' '; 1024 * 1024 + 1],
    ] {
        fs::write(&path, invalid).unwrap();
        assert_eq!(slot.read(), None);
    }
    fs::File::create(&path)
        .unwrap()
        .set_len(18 * 1024 * 1024)
        .unwrap();
    assert!(slot.read().is_none());
    slot.publish(b"abc").unwrap();
    fs::write(cache.join("interrupted.tmp"), "incomplete").unwrap();
    assert_eq!(slot.read().unwrap(), b"abc");
    assert_eq!(fs::read(&path).unwrap(), record);
    let invalid = dir.join("unavailable");
    fs::write(&invalid, "data").unwrap();
    assert!(artifact.slot(&invalid).is_none());
    assert_eq!(fs::read(invalid).unwrap(), b"data");
}

#[test]
fn pinned_metadata_rejects_self_consistent_substitution() {
    let dir = directory();
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    assert!(artifact.existing_slot(&dir).is_none());
    assert!(!dir.join("nova-objects-v1").exists());
    let writer = artifact.slot(&dir).unwrap();
    let trusted = b"original";
    let pin = nova_driver::package::artifact::hash(artifact.metadata(trusted).as_bytes());
    writer.publish(trusted).unwrap();
    let reader = artifact.existing_slot(&dir).unwrap();
    assert_eq!(reader.read_pinned(&pin.to_uppercase()).unwrap(), trusted);
    for invalid in ["", "not a digest", &pin[..63], &"x".repeat(64)] {
        assert!(reader.read_pinned(invalid).is_none());
    }
    writer.publish(b"substitute").unwrap();
    assert_eq!(reader.read().unwrap(), b"substitute");
    assert!(reader.read_pinned(&pin).is_none());
}

#[test]
fn artifact_parallel_publishers_make_only_complete_records_visible() {
    let dir = directory();
    let packages = packages();
    let artifact = Artifact::new(inputs(&packages)).unwrap();
    let slot = artifact.slot(&dir).unwrap();
    std::thread::scope(|scope| {
        for i in 0..8 {
            let slot = &slot;
            scope.spawn(move || {
                slot.publish(&vec![i; 1024]).unwrap();
                let bytes = slot.read().unwrap();
                assert_eq!(bytes.len(), 1024);
                assert!(bytes.iter().all(|&b| b == bytes[0]));
            });
        }
    });
    assert_eq!(
        fs::read_dir(dir.join("nova-objects-v1")).unwrap().count(),
        1
    );
}
