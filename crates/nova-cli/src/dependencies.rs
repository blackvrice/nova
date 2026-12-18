//! Manage only the dependency forms supported by the package graph.
use super::Failure;
use nova_driver::package::{Graph, Manifest};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;

fn quote(value: &str) -> Result<String, Failure> {
    if value.chars().any(char::is_control) {
        return Err((2, "control character in dependency".into()));
    }
    Ok(format!(
        "\"{}\"",
        value.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

// A dependency is one physical line in the v1 manifest grammar.
fn edit(source: &str, alias: &str, entry: Option<&str>) -> Result<String, Failure> {
    if !nova_driver::package::valid_name(alias) {
        return Err((2, "invalid dependency alias".into()));
    }
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut in_deps = false;
    let mut insert = None;
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let text = line.trim();
        if text.starts_with('[') {
            in_deps = text.split('#').next().unwrap().trim() == "[dependencies]";
            if in_deps {
                insert = Some(offset + line.len());
            }
        } else if in_deps
            && text
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == alias)
        {
            if entry.is_some() {
                return Err((2, format!("dependency {alias} already exists")));
            }
            let mut result = source.to_owned();
            // Preserve any trailing comment, including when a quoted path contains '#'.
            let keep = nova_driver::package::dependency_comment(line).map_err(|e| (2, e))?;
            result.replace_range(offset..offset + line.len(), keep);
            return Ok(result);
        }
        offset += line.len();
    }
    let entry = entry.ok_or_else(|| (2, format!("unknown dependency {alias}")))?;
    let mut result = source.to_owned();
    let at = insert.unwrap_or(source.len());
    let mut addition = String::new();
    if !source[..at].ends_with('\n') {
        addition.push_str(newline);
    }
    if insert.is_none() {
        addition.push_str("[dependencies]");
        addition.push_str(newline);
    }
    addition.push_str(&format!("{alias} = {{ {entry} }}{newline}"));
    result.insert_str(at, &addition);
    Ok(result)
}

fn tree(graph: &Graph) -> Result<u8, Failure> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![(0, &graph.root, &graph.root)];
    let mut output = String::new();
    while let Some((depth, alias, name)) = stack.pop() {
        let pkg = &graph.packages[name];
        output.push_str(&"  ".repeat(depth));
        if alias != name {
            output.push_str(&format!("{alias} -> "));
        }
        output.push_str(&format!("{name} {}", pkg.version));
        if seen.insert(name) {
            if let Some(children) = graph.edges.get(name) {
                stack.extend(
                    children
                        .iter()
                        .rev()
                        .map(|(alias, child)| (depth + 1, alias, child)),
                );
            }
        } else {
            output.push_str(" (shared)");
        }
        output.push('\n');
    }
    super::write_stdout(&output, "dependency tree")?;
    Ok(0)
}

pub(super) fn execute(command: &str, args: &[OsString], usage: &str) -> Result<u8, Failure> {
    let invalid = || (2, format!("usage: {usage}"));
    let mut path = None;
    let mut offline = false;
    let mut rest = vec![];
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--manifest-path" && path.is_none() {
            path = Some(Path::new(iter.next().ok_or_else(invalid)?));
        } else if arg == "--offline" && !offline {
            offline = true;
        } else {
            rest.push(arg.to_str().ok_or_else(invalid)?);
        }
    }
    let path = path.unwrap_or_else(|| Path::new("nova.toml"));
    let (alias, entry) = match (command, rest.as_slice()) {
        ("add", [alias, "--path", dir]) => (*alias, Some(format!("path = {}", quote(dir)?))),
        ("add", [alias, "--git", url, "--rev", rev]) => (
            *alias,
            Some(format!("git = {}, rev = {}", quote(url)?, quote(rev)?)),
        ),
        ("remove", [alias]) => (*alias, None),
        ("tree" | "update", []) => {
            let package = Manifest::read(path).map_err(|e| (2, e))?;
            let graph = Graph::resolve_with_offline(package, offline).map_err(|e| (2, e))?;
            if command == "tree" {
                return tree(&graph);
            }
            graph.lock(false).map_err(|e| (2, e))?;
            return Ok(0);
        }
        _ => return Err(invalid()),
    };
    let (manifest, original) = Manifest::read_with_source(path).map_err(|e| (2, e))?;
    let replacement = edit(&original, alias, entry.as_deref())?;
    let candidate = manifest.with_source(&replacement).map_err(|e| (2, e))?;
    Graph::resolve_with_offline(candidate, offline).map_err(|e| (2, e))?;
    super::format::replace(path, &original, &replacement).map_err(|e| (3, e.to_string()))?;
    super::write_stdout(
        "Manifest changed. Run nova update to refresh nova.lock.\n",
        "manifest",
    )?;
    Ok(0)
}

#[test]
fn removing_dependency_preserves_comment_and_newline_style() {
    let original = "[dependencies]\r\nm = { path = '../a#b}' } # do not lose }\r\n";
    assert_eq!(
        edit(original, "m", None).unwrap(),
        "[dependencies]\r\n# do not lose }\r\n"
    );
}
