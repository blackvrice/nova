use nova_driver::package::{Graph, Manifest};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
static NEXT: AtomicUsize = AtomicUsize::new(0);

fn root() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/lock-tests")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn write_package(root: &Path, dir: &str, name: &str, deps: &str) -> PathBuf {
    let dir = root.join(dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/lib.nova"),
        "public func answer()->int{return 42}",
    )
    .unwrap();
    let path = dir.join("nova.toml");
    std::fs::write(&path,format!("schema-version=1\n[package]\nname='{name}'\nversion='1.0.0'\nedition='0.1'\n[[target]]\nname='{name}'\nkind='lib'\npath='src/lib.nova'\n[dependencies]\n{deps}\n")).unwrap();
    path
}

fn graph(path: &Path) -> Result<Graph, String> {
    Graph::resolve(Manifest::read(path)?)
}

#[test]
fn lock_graph_rejects_cycles_aliases_conflicts_and_missing_local_packages() {
    let root = root();
    let entry = write_package(&root, "app", "app", "m={path='../math'}");
    assert!(graph(&entry).unwrap_err().contains("app -> m"));
    write_package(&root, "math", "math", "app={path='../app'}");
    assert!(graph(&entry).unwrap_err().contains("app -> math -> app"));
    write_package(&root, "math", "math", "");
    write_package(
        &root,
        "app",
        "app",
        "m={path='../math'}\nother={path='../math'}",
    );
    assert!(graph(&entry)
        .unwrap_err()
        .contains("duplicate dependency source"));
    write_package(
        &root,
        "app",
        "app",
        "m={path='../math'}\nother={path='../math2'}",
    );
    write_package(&root, "math2", "math", "");
    assert!(graph(&entry)
        .unwrap_err()
        .contains("conflicting sources for math"));
}

fn diamond(root: &Path) -> PathBuf {
    let app = write_package(
        root,
        "app",
        "app",
        "left={path='../a'}\nright={path='../b'}",
    );
    write_package(root, "a", "a", "math={path='../math'}");
    write_package(root, "b", "b", "math={path='../math'}");
    write_package(root, "math", "math", "");
    app
}

#[test]
fn lock_tree_is_relocatable_and_validates_transitive_bytes_without_writing() {
    let a = root();
    let b = root();
    let first = diamond(&a);
    let second = diamond(&b);
    let path = a.join("app/nova.lock");
    let resolved = graph(&first).unwrap();
    assert_eq!(resolved.packages.len(), 4);
    assert!(resolved.lock(true).unwrap_err().contains("missing"));
    assert!(!path.exists());
    let text = resolved.lock_text().unwrap();
    assert!(text.contains("source = \"path:../math\""));
    assert!(text.contains("dependencies = [\"left=a\", \"right=b\"]"));
    assert_eq!(text, graph(&second).unwrap().lock_text().unwrap());
    std::fs::create_dir_all(a.join("app/target")).unwrap();
    std::fs::write(a.join("app/target/generated.nova"), "ignored").unwrap();
    std::fs::write(a.join("app/readme.txt"), "ignored").unwrap();
    resolved.lock(false).unwrap();
    resolved.lock(true).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    std::fs::write(
        a.join("math/src/lib.nova"),
        "public func answer()->int{return 43}",
    )
    .unwrap();
    assert!(graph(&first)
        .unwrap()
        .lock(true)
        .unwrap_err()
        .contains("stale"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let changed = graph(&first).unwrap();
    changed.lock(false).unwrap();
    assert_ne!(std::fs::read_to_string(&path).unwrap(), text);
    changed.lock(true).unwrap();
    std::fs::write(&path, "not a generated lock").unwrap();
    assert!(changed.lock(true).is_err());
    assert!(changed.lock(false).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "not a generated lock"
    );
}

#[test]
fn lock_parallel_writers_publish_only_complete_bytes() {
    let root = root();
    let graph = graph(&diamond(&root)).unwrap();
    let path = root.join("app/nova.lock");
    let expected = graph.lock_text().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                graph.lock(false).unwrap();
                assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
            });
        }
    });
    assert!(!std::fs::read_dir(root.join("app"))
        .unwrap()
        .any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")));
}

#[test]
fn lock_example_matches_checked_in_canonical_fingerprint() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello-package");
    graph(&root.join("nova.toml")).unwrap().lock(true).unwrap();
}
