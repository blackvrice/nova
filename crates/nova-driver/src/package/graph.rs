use super::{git, Dependency, Kind, Manifest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// Each package name has exactly one origin in a resolved graph.
#[derive(Debug)]
pub struct Graph {
    pub root: String,
    pub packages: BTreeMap<String, Manifest>,
    pub edges: BTreeMap<String, BTreeMap<String, String>>,
    pub(super) git_sources: BTreeMap<String, String>,
}

fn dependency_path(package: &Manifest, relative: &Path) -> Result<PathBuf, String> {
    let mut path = package.root.clone();
    for part in relative.components() {
        match part {
            Component::ParentDir => {
                if !path.pop() {
                    return Err("dependency goes above filesystem root".into());
                }
            }
            Component::CurDir => {}
            Component::Normal(name) => {
                path.push(name);
                let meta = path
                    .symlink_metadata()
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                if !meta.is_dir() || super::is_link(&meta) {
                    return Err(format!("invalid dependency directory {}", path.display()));
                }
            }
            _ => return Err("expected a relative dependency".into()),
        }
    }
    Ok(path.join("nova.toml"))
}

impl Graph {
    pub(crate) fn library_entry(&self, package: &str) -> Result<&Path, String> {
        let manifest = self.packages.get(package).ok_or("unknown dependency")?;
        manifest
            .targets
            .iter()
            .find(|target| target.kind == Kind::Lib)
            .map(|target| target.path.as_path())
            .ok_or_else(|| format!("no library target for {package}"))
    }

    pub fn resolve(entry: Manifest) -> Result<Self, String> {
        Self::resolve_with_offline(entry, true)
    }

    pub fn resolve_with_offline(entry: Manifest, offline: bool) -> Result<Self, String> {
        let mut graph = Self {
            root: entry.name.clone(),
            packages: BTreeMap::new(),
            edges: BTreeMap::new(),
            git_sources: BTreeMap::new(),
        };
        graph.visit(entry, None, &mut Vec::new(), &mut 0, offline)?;
        Ok(graph)
    }

    fn visit(
        &mut self,
        package: Manifest,
        origin: Option<String>,
        chain: &mut Vec<String>,
        edges: &mut usize,
        offline: bool,
    ) -> Result<(), String> {
        let name = package.name.clone();
        if let Some(existing) = self.packages.get(&name) {
            if existing.path != package.path || self.git_sources.get(&name) != origin.as_ref() {
                return Err(format!(
                    "conflicting sources for {name} via {}: {} ({}) and {} ({})",
                    chain.join(" -> "),
                    existing.path.display(),
                    existing.version,
                    package.path.display(),
                    package.version
                ));
            }
            if chain.contains(&name) {
                return Err(format!(
                    "dependency cycle: {} -> {name}",
                    chain.join(" -> ")
                ));
            }
            return Ok(());
        }
        *edges += package.dependencies.len();
        if self.packages.len() >= 256 || *edges > 4096 || chain.len() >= 64 {
            return Err("package graph limit exceeded".into());
        }
        if let Some(source) = origin {
            self.git_sources.insert(name.clone(), source);
        }
        let deps = package.dependencies.clone();
        self.packages.insert(name.clone(), package);
        chain.push(name.clone());
        let mut outgoing = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (alias, dependency) in deps {
            let read = || -> Result<_, String> {
                let owner = &self.packages[&name];
                match dependency {
                    Dependency::Path(path) => {
                        let path = dependency_path(owner, &path)?;
                        Ok((Manifest::read(&path)?, None))
                    }
                    Dependency::Git {
                        repository,
                        revision,
                    } => {
                        let source = git::Source::new(
                            &self.packages[&self.root].root,
                            &owner.root,
                            &repository,
                            &revision,
                        )?;
                        let existing = self
                            .git_sources
                            .iter()
                            .find(|(_, origin)| **origin == source.identity);
                        let manifest = match existing {
                            Some((name, _)) => Manifest::read(&self.packages[name].path)?,
                            None => source.resolve(offline)?,
                        };
                        Ok((manifest, Some(source.identity)))
                    }
                }
            };
            let (child, origin) =
                read().map_err(|e| format!("{} -> {alias}: {e}", chain.join(" -> ")))?;
            if !seen.insert(child.root.clone()) {
                return Err(format!("{name}: duplicate dependency source for {alias}"));
            }
            let child_name = child.name.clone();
            self.visit(child, origin, chain, edges, offline)?;
            if self.packages[&child_name]
                .targets
                .iter()
                .filter(|t| t.kind == Kind::Lib)
                .count()
                != 1
            {
                return Err(format!(
                    "dependency {alias} must have exactly one library target"
                ));
            }
            outgoing.insert(alias, child_name);
        }
        chain.pop();
        self.edges.insert(name, outgoing);
        Ok(())
    }
}
