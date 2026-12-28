//! TypeScript and JavaScript static analyzer powered by Oxc.

mod business_rules;
mod imports;
mod resolver;
mod symbols;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use csg_core::{DiscoveredFile, FileNode, Language, LanguageAnalyzer, Span};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_resolver::Resolver;
use oxc_span::SourceType;

use crate::resolver::build_resolver;
use crate::symbols::FileExtractor;

/// TypeScript / JavaScript analyzer implementing [`csg_core::LanguageAnalyzer`].
#[derive(Debug, Default)]
pub struct TsAnalyzer {
    resolver_cache: Mutex<HashMap<PathBuf, Arc<(PathBuf, Resolver)>>>,
}

impl TsAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_init_resolver(&self, root: &Path) -> Arc<(PathBuf, Resolver)> {
        let mut cache = self
            .resolver_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.get(root) {
            return Arc::clone(entry);
        }
        let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let resolver = build_resolver(&canonical_root);
        let entry = Arc::new((canonical_root, resolver));
        cache.insert(root.to_path_buf(), Arc::clone(&entry));
        entry
    }
}

impl LanguageAnalyzer for TsAnalyzer {
    fn supports(&self, lang: Language) -> bool {
        matches!(
            lang,
            Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx
        )
    }

    fn analyze_file(&self, root: &Path, file: &DiscoveredFile) -> Result<FileNode, String> {
        let source = fs::read_to_string(&file.abs_path).map_err(|e| {
            format!(
                "Failed to read file '{}': {e}",
                file.abs_path.display()
            )
        })?;

        let line_count = source.lines().count();
        let line_index = LineIndex::new(&source);

        let source_type = match file.language {
            Language::TypeScript => SourceType::ts(),
            Language::Tsx => SourceType::tsx(),
            Language::JavaScript => SourceType::mjs(),
            Language::Jsx => SourceType::jsx(),
            other => {
                return Err(format!(
                    "Unsupported language {other:?} for TsAnalyzer on '{}'",
                    file.rel_path
                ));
            }
        };

        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &source, source_type).parse();
        if parsed.panicked {
            return Err(format!(
                "Oxc parser panicked while parsing '{}'",
                file.rel_path
            ));
        }

        let cached = self.get_or_init_resolver(root);
        let (canonical_root, resolver) = cached.as_ref();
        let file_dir = file
            .abs_path
            .parent()
            .unwrap_or_else(|| Path::new("."));

        let mut extractor = FileExtractor {
            file_id: &file.id,
            source: &source,
            line_index: &line_index,
            resolver,
            root,
            canonical_root: canonical_root.as_path(),
            file_dir,
            imports: Vec::new(),
            exports: Vec::new(),
            symbols: Vec::new(),
            business_rules: Vec::new(),
            imported_bindings: HashMap::new(),
            exported_local_names: HashSet::new(),
            local_symbol_names: HashSet::new(),
        };

        extractor.extract_program(&parsed.program);

        Ok(FileNode {
            id: file.id.clone(),
            rel_path: file.rel_path.clone(),
            abs_path: file.abs_path.to_string_lossy().into_owned(),
            language: file.language,
            size_bytes: file.size_bytes,
            line_count,
            imports: extractor.imports,
            exports: extractor.exports,
            symbols: extractor.symbols,
            business_rules: extractor.business_rules,
        })
    }
}

/// Precomputed line start byte offsets for fast 1-indexed line lookup.
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(source: &str) -> Self {
        let mut starts = vec![0usize];
        for (idx, b) in source.bytes().enumerate() {
            if b == b'\n' {
                starts.push(idx + 1);
            }
        }
        Self { starts }
    }

    pub(crate) fn line_of(&self, byte_offset: u32) -> usize {
        let offset = byte_offset as usize;
        match self.starts.binary_search(&offset) {
            Ok(idx) => idx + 1,
            Err(idx) => idx.max(1),
        }
    }

    pub(crate) fn span_of(&self, span: oxc_span::Span) -> Span {
        let start_line = self.line_of(span.start);
        let end_offset = if span.end > span.start {
            span.end - 1
        } else {
            span.end
        };
        let end_line = self.line_of(end_offset).max(start_line);
        Span {
            start_line,
            end_line,
        }
    }
}
