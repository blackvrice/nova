//! Project creation never opens existing files for writing.
use super::Failure;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn failure(error: std::io::Error) -> Failure {
    (2, error.to_string())
}
pub(super) fn execute(command: &str, args: &[OsString], usage: &str) -> Result<u8, Failure> {
    let invalid = || (2, format!("usage: {usage}"));
    let (root, args) = if command == "new" {
        let (root, tail) = args.split_first().ok_or_else(invalid)?;
        (PathBuf::from(root), tail)
    } else {
        (std::env::current_dir().map_err(failure)?, args)
    };
    let mut template = None;
    let mut name = None;
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err(invalid());
        };
        let value = value.to_str().ok_or_else(invalid)?;
        if flag == "--template" && template.is_none() {
            template = Some(value);
        } else if flag == "--name" && name.is_none() {
            name = Some(value);
        } else {
            return Err(invalid());
        }
    }
    let name = name
        .or_else(|| root.file_name()?.to_str())
        .ok_or_else(invalid)?;
    if !nova_driver::package::valid_name(name) {
        return Err((
            2,
            "use --name with a lowercase package name, e.g. my-app".into(),
        ));
    }
    let template = template.unwrap_or("console");
    let (kind,file,source)=match template{
        "console"=>("bin","main","func main() {\n    println(\"Hello, Nova!\")\n}\n"),
        "library"|"package"=>("lib","lib","public pure func add(a: int, b: int) -> int {\n    return a + b\n}\n"),
        "c-abi"=>("lib","lib","@symbol(\"example_add\")\npublic pure func add(a: int32, b: int32) -> int32 {\n    return a + b\n}\n"),
        "test"=>("test","main","func main() {\n    println(6 * 7)\n}\n"),
        _=>return Err(invalid())
    };
    let mut files = vec![(format!("{file}.nova"), format!("// nova: 0.2\n{source}"))];
    let mut manifest=format!("schema-version = 1\n\n[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"0.2\"\n");
    let mut target = |name: &str, kind: &str, file: &str| {
        manifest.push_str(&format!(
            "\n[[target]]\nname = \"{name}\"\nkind = \"{kind}\"\npath = \"src/{file}.nova\"\n"
        ));
    };
    target(name, kind, file);
    match template {
        "package" => {
            target(&format!("{name}-test"), "test", "suite");
            files.push((
                "suite.nova".into(),
                "// nova: 0.2\nuse lib::add\nfunc main() {\n    println(add(20, 22))\n}\n".into(),
            ));
            files.push(("suite.stdout.txt".into(), "42\n".into()));
        }
        "test" => files.push(("main.stdout.txt".into(), "42\n".into())),
        _ => {}
    }
    if command == "new" {
        fs::create_dir(&root).map_err(failure)?;
    }
    let src = root.join("src");
    let path = root.join("nova.toml");
    if path.try_exists().map_err(failure)? || src.try_exists().map_err(failure)? {
        return Err((
            2,
            "nova.toml or src already exists; no files changed".into(),
        ));
    }
    fs::create_dir(&src).map_err(failure)?;
    for (file, text) in files {
        write_new(&src.join(file), &text)?;
    }
    write_new(&path, &manifest)?;
    println!("Created {}", path.display());
    Ok(0)
}
fn write_new(path: &Path, content: &str) -> Result<(), Failure> {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .and_then(|mut f| f.write_all(content.as_bytes()))
        .map_err(|e| (2, format!("{}: {e}", path.display())))
}
