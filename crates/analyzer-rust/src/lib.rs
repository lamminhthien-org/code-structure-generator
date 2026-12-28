use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use csg_core::{DiscoveredFile, FileNode, Language, LanguageAnalyzer};

mod business_rules;
mod imports;
mod resolver;
mod symbols;
mod util;

#[cfg(test)]
mod tests;

use crate::business_rules::collect_rust_business_rules;
use crate::imports::collect_imports_and_exports;
use crate::resolver::{CrateResolver, WorkspaceCache};
use crate::symbols::collect_symbols;

/// Static analyzer for Rust (`.rs`) source files using `syn`.
#[derive(Debug, Default)]
pub struct RustAnalyzer {
    workspace_cache: Mutex<HashMap<PathBuf, Arc<WorkspaceCache>>>,
}

impl RustAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_init_cache(&self, root: &Path) -> Arc<WorkspaceCache> {
        let mut cache = self
            .workspace_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.get(root) {
            return Arc::clone(entry);
        }
        let entry = Arc::new(WorkspaceCache::new(root));
        cache.insert(root.to_path_buf(), Arc::clone(&entry));
        entry
    }
}

impl LanguageAnalyzer for RustAnalyzer {
    fn supports(&self, lang: Language) -> bool {
        lang == Language::Rust
    }

    fn analyze_file(&self, root: &Path, file: &DiscoveredFile) -> Result<FileNode, String> {
        let source = fs::read_to_string(&file.abs_path)
            .map_err(|e| format!("Failed to read '{}': {e}", file.abs_path.display()))?;
        let line_count = source.lines().count();

        let syntax = syn::parse_file(&source)
            .map_err(|e| format!("Failed to parse Rust file '{}': {e}", file.rel_path))?;

        let cache = self.get_or_init_cache(root);
        let resolver = CrateResolver::with_cache(cache, &file.abs_path);

        let mut imports = Vec::new();
        let mut exports = Vec::new();
        let mut import_map: HashMap<String, String> = HashMap::new();

        // First pass: collect imports (`mod` and `use`) and exports so `import_map` is ready
        // when walking function/method bodies for references.
        collect_imports_and_exports(
            &syntax.items,
            &resolver,
            &mut imports,
            &mut exports,
            &mut import_map,
        );

        // Second pass: collect symbols and body references.
        let mut symbols = Vec::new();
        collect_symbols(
            &syntax.items,
            &file.id,
            &resolver,
            &import_map,
            &mut symbols,
        );

        // Third pass: collect business rules from `#[test]` functions (including nested `mod tests`).
        let mut business_rules = Vec::new();
        let mut suite_stack = Vec::new();
        collect_rust_business_rules(
            &syntax.items,
            &file.id,
            &resolver,
            &import_map,
            &mut suite_stack,
            &mut business_rules,
        );

        Ok(FileNode {
            id: file.id.clone(),
            rel_path: file.rel_path.clone(),
            abs_path: file.abs_path.to_string_lossy().into_owned(),
            language: file.language,
            size_bytes: file.size_bytes,
            line_count,
            imports,
            exports,
            symbols,
            business_rules,
        })
    }
}
