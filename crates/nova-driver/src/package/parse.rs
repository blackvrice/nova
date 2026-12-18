//! Flat TOML subset used by the v1 manifest. Reject syntax we cannot represent.
use std::collections::BTreeMap;

pub(super) type Fields = BTreeMap<String, String>;
#[derive(Default)]
pub(super) struct Tables {
    pub package: Fields,
    pub targets: Vec<Fields>,
    pub dependencies: BTreeMap<String, super::Dependency>,
    pub profiles: BTreeMap<String, Fields>,
}

fn string(value: &mut &str) -> Result<String, String> {
    let mut chars = value.chars();
    let quote = chars
        .next()
        .filter(|c| matches!(c, '"' | '\''))
        .ok_or("expected a quoted string")?;
    let mut text = String::new();
    while let Some(c) = chars.next() {
        if c == quote {
            *value = chars.as_str().trim_start_matches([' ', '\t']);
            return Ok(text);
        }
        if c == '\\' && quote == '"' {
            match chars.next() {
                Some('\\') => text.push('\\'),
                Some('"') => text.push('"'),
                _ => return Err("unsupported string escape".into()),
            }
        } else if c.is_control() {
            return Err("invalid control character".into());
        } else {
            text.push(c);
        }
    }
    Err("unterminated string".into())
}

fn consume(text: &mut &str, token: &str) -> Result<(), String> {
    *text = text
        .strip_prefix(token)
        .ok_or_else(|| format!("expected {token}"))?
        .trim_start_matches([' ', '\t']);
    Ok(())
}

fn finish(text: &str) -> Result<(), String> {
    if text.is_empty() || text.starts_with('#') {
        Ok(())
    } else {
        Err("unexpected trailing input".into())
    }
}

/// Extract a trailing comment using the same quoting rules as manifest validation.
pub fn dependency_comment(line: &str) -> Result<&str, String> {
    let (_, value) = line
        .split_once('=')
        .ok_or("expected dependency assignment")?;
    let mut raw = value.trim_start_matches([' ', '\t']);
    dependency(&mut raw)?;
    Ok(if raw.starts_with('#') { raw } else { "" })
}

fn dependency(raw: &mut &str) -> Result<super::Dependency, String> {
    consume(raw, "{")?;
    let result = if raw.starts_with("path") {
        consume(raw, "path")?;
        consume(raw, "=")?;
        let path = string(raw)?;
        if !super::relative(&path, true) {
            return Err(format!("invalid dependency path {path}"));
        }
        super::Dependency::Path(path.into())
    } else {
        let (first, second) = if raw.starts_with("rev") {
            ("rev", "git")
        } else {
            ("git", "rev")
        };
        consume(raw, first)?;
        consume(raw, "=")?;
        let a = string(raw)?;
        consume(raw, ",")?;
        consume(raw, second)?;
        consume(raw, "=")?;
        let b = string(raw)?;
        let (repository, revision) = if first == "git" { (a, b) } else { (b, a) };
        super::git::validate(&repository, &revision)?;
        super::Dependency::Git {
            repository,
            revision: revision.to_ascii_lowercase(),
        }
    };
    consume(raw, "}")?;
    Ok(result)
}

#[derive(Clone, Copy)]
enum Section<'a> {
    Root,
    Package,
    Target,
    Dependencies,
    Profile(&'a str),
}

pub(super) fn parse(text: &str) -> Result<Tables, String> {
    let mut tables = Tables::default();
    let mut section = Section::Root;
    let mut schema = false;
    let mut package = false;
    let mut deps = false;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim_matches([' ', '\t']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parse_line = || -> Result<(), String> {
            if line.starts_with('[') {
                let header = line
                    .split('#')
                    .next()
                    .unwrap()
                    .trim_end_matches([' ', '\t']);
                section = match header {
                    "[package]" if !package => {
                        package = true;
                        Section::Package
                    }
                    "[dependencies]" if !deps => {
                        deps = true;
                        Section::Dependencies
                    }
                    "[[target]]" => {
                        if tables.targets.len() >= 1024 {
                            return Err("too many targets".into());
                        }
                        tables.targets.push(Fields::new());
                        Section::Target
                    }
                    "[profile.debug]" | "[profile.release]" => {
                        let name = &header[9..header.len() - 1];
                        if tables.profiles.insert(name.into(), Fields::new()).is_some() {
                            return Err(format!("duplicate profile {name}"));
                        }
                        Section::Profile(name)
                    }
                    _ => return Err(format!("unknown or duplicate table {header}")),
                };
                return Ok(());
            }
            let (key, raw) = line.split_once('=').ok_or("expected key = value")?;
            let key = key.trim_end_matches([' ', '\t']);
            let mut raw = raw.trim_start_matches([' ', '\t']);
            if matches!(section, Section::Root) {
                if key != "schema-version" || schema {
                    return Err(format!("unknown or duplicate key {key}"));
                }
                if raw.split('#').next().unwrap().trim_end_matches([' ', '\t']) != "1" {
                    return Err("unsupported schema-version (expected 1)".into());
                }
                schema = true;
                return Ok(());
            }
            let map = match section {
                Section::Package if matches!(key, "name" | "version" | "edition") => {
                    &mut tables.package
                }
                Section::Target if matches!(key, "name" | "kind" | "path") => {
                    tables.targets.last_mut().unwrap()
                }
                Section::Profile(p) if matches!(key, "opt-level" | "debug-info") => {
                    tables.profiles.get_mut(p).unwrap()
                }
                Section::Dependencies if super::valid_name(key) => {
                    let value = dependency(&mut raw)?;
                    finish(raw)?;
                    if tables.dependencies.insert(key.into(), value).is_some() {
                        return Err(format!("duplicate key {key}"));
                    }
                    return Ok(());
                }
                _ => return Err(format!("unknown or invalid key {key}")),
            };
            let value = if matches!(section, Section::Profile(_)) && key == "debug-info" {
                let boolean = raw.split('#').next().unwrap().trim_end_matches([' ', '\t']);
                if !matches!(boolean, "true" | "false") {
                    return Err("expected boolean debug-info".into());
                }
                raw = "";
                boolean.into()
            } else {
                string(&mut raw)?
            };
            finish(raw)?;
            if map.insert(key.into(), value).is_some() {
                return Err(format!("duplicate key {key}"));
            }
            Ok(())
        };
        parse_line().map_err(|error| format!("line {}: {error}", index + 1))?;
    }
    if !schema {
        return Err("missing schema-version".into());
    }
    if !package {
        return Err("missing [package]".into());
    }
    if tables.targets.is_empty() {
        return Err("missing [[target]]".into());
    }
    Ok(tables)
}
