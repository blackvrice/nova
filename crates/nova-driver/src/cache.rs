//! Session-local, file-level parsing and lowering. Disk discovery and package
//! resolution still run for each load, so new imports and changed aliases
//! cannot reuse an obsolete module graph.
use crate::{internal, InputError};
use nova_diagnostics::Diagnostic;
use nova_source::{FileId, SourceDatabase};
use std::cell::OnceCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;

const MAX_ENTRIES: usize = 128;
const MAX_ENTRY_BYTES: usize = 256 * 1024;

pub(super) struct FileAnalysis {
    edition_02: bool,
    cached_text: Option<String>,
    lex_errors: bool,
    lex_diagnostics: Vec<Diagnostic>,
    parsed: nova_parser::Parsed,
    module: OnceCell<nova_hir::Module>,
}

impl FileAnalysis {
    pub(super) fn syntax(&self) -> &nova_parser::Parsed {
        &self.parsed
    }

    pub(super) fn diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
        self.lex_diagnostics.iter().chain(&self.parsed.diagnostics)
    }

    pub(super) fn lower(
        &self,
        sources: &SourceDatabase,
    ) -> Result<Option<nova_hir::Module>, InputError> {
        if self.lex_errors || self.parsed.has_errors() {
            return Ok(None);
        }
        if let Some(module) = self.module.get() {
            return Ok(Some(module.clone()));
        }
        let mut module =
            nova_hir::lower(sources, &self.parsed.arena, self.parsed.root).map_err(internal)?;
        if self.edition_02 {
            module.enable_edition_02();
        }
        if self.cached_text.is_some() {
            let _ = self.module.set(module.clone());
        }
        Ok(Some(module))
    }
}

type FileKey = (PathBuf, FileId, bool);

/// File-analysis lookups, including both discovery and bundle construction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub bypasses: u64,
}

/// Reuse file-local analysis for exact source snapshots within one session.
/// Each lookup checks actual bytes and the FileId used by spans. Imports,
/// package identity, and symbol resolution belong to the current bundle.
#[derive(Default)]
pub struct SourceCache {
    stats: CacheStats,
    entries: BTreeMap<FileKey, Rc<FileAnalysis>>,
    recent: VecDeque<FileKey>,
    disabled: bool,
}

impl SourceCache {
    /// Start a new measurement interval without evicting cached analyses.
    pub fn take_stats(&mut self) -> CacheStats {
        std::mem::take(&mut self.stats)
    }

    pub fn uncached() -> Self {
        Self {
            disabled: true,
            ..Self::default()
        }
    }

    pub(super) fn analyze(
        &mut self,
        sources: &SourceDatabase,
        file: FileId,
        edition_02: bool,
    ) -> Result<Rc<FileAnalysis>, InputError> {
        let source = sources.file(file).map_err(internal)?;
        let key = (source.path().to_owned(), file, edition_02);
        let keep = !self.disabled && source.text().len() <= MAX_ENTRY_BYTES;
        if let Some(index) = self.recent.iter().position(|seen| seen == &key) {
            self.recent.remove(index);
        }
        if let Some(old) = self.entries.remove(&key) {
            if keep && old.cached_text.as_deref() == Some(source.text()) {
                self.stats.hits = self.stats.hits.saturating_add(1);
                self.recent.push_back(key.clone());
                self.entries.insert(key, Rc::clone(&old));
                return Ok(old);
            }
        }
        if keep {
            self.stats.misses = self.stats.misses.saturating_add(1);
        } else {
            self.stats.bypasses = self.stats.bypasses.saturating_add(1);
        }
        let lexed = if edition_02 {
            nova_lexer::lex_package_02(sources, file)
        } else {
            nova_lexer::lex_v02(sources, file)
        }
        .map_err(internal)?;
        let parsed =
            nova_parser::parse_v02(sources, file, &nova_lexer::normalize_ends(&lexed.tokens))
                .map_err(internal)?;
        let analysis = Rc::new(FileAnalysis {
            edition_02,
            cached_text: keep.then(|| source.text().to_owned()),
            lex_errors: lexed.has_errors(),
            lex_diagnostics: lexed.diagnostics,
            parsed,
            module: OnceCell::new(),
        });
        if keep {
            if self.entries.len() >= MAX_ENTRIES {
                let oldest = self
                    .recent
                    .pop_front()
                    .expect("recency tracks cache entries");
                self.entries.remove(&oldest);
            }
            self.recent.push_back(key.clone());
            self.entries.insert(key, Rc::clone(&analysis));
        }
        Ok(analysis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_change_invalidates_cached_tokens_and_lowered_module() {
        let mut cache = SourceCache::default();
        let mut db = SourceDatabase::default();
        let file = db
            .add("counter.nova", "func main(){var x=1;x++}".into())
            .unwrap();
        let legacy = cache.analyze(&db, file, false).unwrap();
        assert!(legacy.syntax().has_errors());
        let modern = cache.analyze(&db, file, true).unwrap();
        assert!(modern.lower(&db).unwrap().unwrap().units()[0].edition_02);
        assert_eq!(cache.take_stats().misses, 2);
        assert!(Rc::ptr_eq(
            &legacy,
            &cache.analyze(&db, file, false).unwrap()
        ));
    }
    #[test]
    fn same_bytes_and_file_identity_reuse_file_local_analysis() {
        let mut cache = SourceCache::default();
        let mut original = SourceDatabase::default();
        let file = original
            .add("test.nova", "public func value()->int{return 42}".into())
            .unwrap();
        let first = cache.analyze(&original, file, false).unwrap();
        assert_eq!(
            cache.take_stats(),
            CacheStats {
                misses: 1,
                ..Default::default()
            }
        );
        assert!(Rc::ptr_eq(
            &first,
            &cache.analyze(&original, file, false).unwrap()
        ));
        assert_eq!(
            cache.take_stats(),
            CacheStats {
                hits: 1,
                ..Default::default()
            }
        );
        assert_eq!(cache.take_stats(), CacheStats::default());
        let mut disabled = SourceCache::uncached();
        disabled.analyze(&original, file, false).unwrap();
        assert_eq!(
            disabled.take_stats(),
            CacheStats {
                bypasses: 1,
                ..Default::default()
            }
        );
        assert!(first.lower(&original).unwrap().is_some());
        let mut edited = SourceDatabase::default();
        let current = edited
            .add(
                "test.nova",
                "public func value()->bool{return false}".into(),
            )
            .unwrap();
        assert!(!Rc::ptr_eq(
            &first,
            &cache.analyze(&edited, current, false).unwrap()
        ));
        assert_eq!(cache.take_stats().misses, 1);
        let another_id = edited
            .add("test.nova", original.file(file).unwrap().text().into())
            .unwrap();
        let remapped = cache.analyze(&edited, another_id, false).unwrap();
        assert!(!Rc::ptr_eq(&first, &remapped));
        assert!(remapped
            .syntax()
            .arena
            .iter()
            .all(|(_, node)| node.span.file() == another_id));
        let mut uncached = SourceCache::uncached();
        assert!(!Rc::ptr_eq(
            &uncached.analyze(&original, file, false).unwrap(),
            &uncached.analyze(&original, file, false).unwrap()
        ));
    }
}
