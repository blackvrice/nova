use nova_driver::package::{Graph, Manifest};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args([
            "-c",
            "user.name=Nova Tests",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.hooksPath=disabled",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn setup() -> (PathBuf, String) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/git-tests")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    let repo = root.join("math");
    fs::create_dir_all(repo.join("src")).unwrap();
    fs::create_dir_all(root.join("app/src")).unwrap();
    fs::write(
        repo.join("nova.toml"),
        include_str!("../../../examples/packages/values/nova.toml"),
    )
    .unwrap();
    fs::write(
        repo.join("src/lib.nova"),
        "public func twenty()->int{return 20}",
    )
    .unwrap();
    fs::write(repo.join("untrusted.exe"), "never extract").unwrap();
    git(
        &repo,
        &["init", "-q", "--template=", "--object-format=sha1"],
    );
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "first"]);
    let rev = git(&repo, &["rev-parse", "HEAD"]);
    fs::write(
        root.join("app/src/main.nova"),
        "use math::twenty\nfunc main(){let x=twenty()}",
    )
    .unwrap();
    set_dependency(&root, &format!("git='../math',rev='{rev}'"));
    (root, rev)
}

fn set_dependency(root: &Path, source: &str) {
    let contents = include_str!("../../../examples/packages/app/nova.toml")
        .split("[dependencies]")
        .next()
        .unwrap();
    fs::write(
        root.join("app/nova.toml"),
        format!("{contents}\n[dependencies]\nmath={{{source}}}\n"),
    )
    .unwrap();
}

fn resolve(root: &Path, offline: bool) -> Result<Graph, String> {
    Graph::resolve_with_offline(Manifest::read(&root.join("app/nova.toml"))?, offline)
}

#[test]
fn git_pinned_sources_ignore_worktree_and_recover_from_corruption() {
    let (root, rev) = setup();
    let repo = root.join("math");
    fs::write(repo.join("src/lib.nova"), "changed").unwrap();
    git(&repo, &["commit", "-qam", "second"]);
    assert!(resolve(&root, true)
        .unwrap_err()
        .contains("offline Git cache miss"));
    assert!(!root.join("app/.nova-cache").exists());
    let graph = resolve(&root, false).unwrap();
    let snapshot = &graph.packages["values"].root;
    assert!(!snapshot.join("untrusted.exe").exists());
    let lib = snapshot.join("src/lib.nova");
    assert_eq!(
        fs::read_to_string(&lib).unwrap(),
        "public func twenty()->int{return 20}"
    );
    graph.lock(false).unwrap();
    let original = graph.lock_text().unwrap();
    assert!(original.contains(&format!("git+path:../math#{rev}")));
    assert!(!original.contains(".nova-cache"));
    let loaded = nova_driver::load_package(&graph.packages["app"].targets[0].path, &graph).unwrap();
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    assert!(loaded.module.is_some());
    let cache = snapshot.parent().unwrap();
    fs::write(cache.join("interrupted.tmp"), "partial").unwrap();
    resolve(&root, true).unwrap().lock(true).unwrap();
    fs::write(&lib, "changed").unwrap();
    assert!(resolve(&root, true)
        .unwrap_err()
        .contains("checksum mismatch"));
    assert_eq!(fs::read_to_string(&lib).unwrap(), "changed");
    let rebuilt = resolve(&root, false).unwrap();
    assert_ne!(&rebuilt.packages["values"].root, snapshot);
    rebuilt.lock(true).unwrap();
    fs::write(cache.join("current"), "../../outside").unwrap();
    assert!(resolve(&root, true)
        .unwrap_err()
        .contains("invalid Git cache"));
    resolve(&root, false).unwrap().lock(true).unwrap();
    fs::rename(&repo, root.join("unavailable")).unwrap();
    assert_eq!(resolve(&root, true).unwrap().lock_text().unwrap(), original);
}

#[test]
fn git_pins_reject_moving_refs_bad_urls_noncommits_and_local_transitive_reads() {
    let (root, rev) = setup();
    for source in [
        "git='../math',rev='main'".to_owned(),
        "git='../math',rev='1234567'".to_owned(),
        "git='../math'".to_owned(),
        format!("git='../math',rev='{rev}',path='junk'"),
        format!("git='file:///tmp/repo',rev='{rev}'"),
        format!("git='https://user:password@example.org/a.git',rev='{rev}'"),
        format!("git='http://example.org/a.git',rev='{rev}'"),
        format!("git='ext::bad',rev='{rev}'"),
        format!("git='--upload-pack=x',rev='{rev}'"),
    ] {
        set_dependency(&root, &source);
        assert!(
            Manifest::read(&root.join("app/nova.toml")).is_err(),
            "{source}"
        );
    }
    set_dependency(
        &root,
        &format!("rev='{rev}',git='https://example.org/owner/project.git'"),
    );
    assert!(resolve(&root, true)
        .unwrap_err()
        .contains("offline Git cache miss"));
    let repo = root.join("math");
    let blob = git(&repo, &["rev-parse", "HEAD:src/lib.nova"]);
    set_dependency(&root, &format!("rev='{blob}',git='../math'"));
    assert!(resolve(&root, false)
        .unwrap_err()
        .contains("must identify a commit"));
    let path = repo.join("nova.toml");
    fs::write(
        &path,
        format!(
            "{}\n[dependencies]\nx={{path='../app'}}\n",
            fs::read_to_string(&path).unwrap()
        ),
    )
    .unwrap();
    git(&repo, &["commit", "-qam", "invalid dependency"]);
    let rev = git(&repo, &["rev-parse", "HEAD"]);
    set_dependency(&root, &format!("rev='{rev}',git='../math'"));
    assert!(resolve(&root, false)
        .unwrap_err()
        .contains("only on pinned HTTPS"));
}

#[test]
fn git_cache_binds_contents_to_revision_and_preserves_locked_graph() {
    let (root, _) = setup();
    let repo = root.join("math");
    let initial = resolve(&root, false).unwrap();
    initial.lock(false).unwrap();
    let lock = root.join("app/nova.lock");
    let bytes = fs::read(&lock).unwrap();
    let old = &initial.packages["values"].root;
    fs::write(
        repo.join("src/lib.nova"),
        "public func twenty()->int{return 21}",
    )
    .unwrap();
    git(&repo, &["commit", "-qam", "change result"]);
    let rev = git(&repo, &["rev-parse", "HEAD"]);
    set_dependency(&root, &format!("git='../math',rev='{rev}'"));
    assert!(resolve(&root, true).is_err());
    let new = resolve(&root, false).unwrap();
    assert!(new.lock(true).unwrap_err().contains("stale"));
    assert_eq!(fs::read(&lock).unwrap(), bytes);
    let cache = new.packages["values"].root.parent().unwrap();
    fs::copy(old.parent().unwrap().join("current"), cache.join("current")).unwrap();
    fs::rename(old, cache.join(old.file_name().unwrap())).unwrap();
    assert!(resolve(&root, true)
        .unwrap_err()
        .contains("checksum mismatch"));
    let restored = resolve(&root, false).unwrap();
    assert_eq!(restored.lock_text().unwrap(), new.lock_text().unwrap());
    restored.lock(false).unwrap();
    resolve(&root, true).unwrap().lock(true).unwrap();
}

#[test]
fn git_parallel_publishers_never_expose_partial_sources() {
    let (root, _) = setup();
    let texts = std::thread::scope(|scope| {
        (0..4)
            .map(|_| scope.spawn(|| resolve(&root, false).unwrap().lock_text().unwrap()))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    let expected = resolve(&root, true).unwrap().lock_text().unwrap();
    assert!(texts.iter().all(|t| *t == expected));
}
