use super::{Kind, Manifest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// Each package name has exactly one origin in a resolved path graph.
#[derive(Debug)]
pub struct Graph {
    pub root: String,
    pub packages: BTreeMap<String, Manifest>,
    pub edges: BTreeMap<String, BTreeMap<String, String>>,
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
                if !meta.is_dir() || meta.is_symlink() {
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
        let mut graph = Self {
            root: entry.name.clone(),
            packages: BTreeMap::new(),
            edges: BTreeMap::new(),
        };
        graph.visit(entry, &mut Vec::new(), &mut 0)?;
        Ok(graph)
    }

    fn visit(
        &mut self,
        package: Manifest,
        chain: &mut Vec<String>,
        edges: &mut usize,
    ) -> Result<(), String> {
        let name = package.name.clone();
        if let Some(existing) = self.packages.get(&name) {
            if existing.path != package.path {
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
        let deps = package.dependencies.clone();
        self.packages.insert(name.clone(), package);
        chain.push(name.clone());
        let mut outgoing = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (alias, path) in deps {
            let read = || {
                let path = dependency_path(&self.packages[&name], &path)?;
                Manifest::read(&path)
            };
            let child = read().map_err(|e| format!("{} -> {alias}: {e}", chain.join(" -> ")))?;
            if !seen.insert(child.root.clone()) {
                return Err(format!("{name}: duplicate dependency source for {alias}"));
            }
            let child_name = child.name.clone();
            self.visit(child, chain, edges)?;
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
