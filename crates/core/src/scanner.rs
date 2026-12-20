use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};

use crate::model::Language;

const SKIPPED_DIRS: &[&str] = &["node_modules", "target", "dist", ".git", "build"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredFile {
    pub id: String,
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub language: Language,
    pub size_bytes: u64,
}

/// Detect the supported [`Language`] from a file path's extension.
pub fn detect_language(path: &Path) -> Option<Language> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        "js" | "mjs" | "cjs" => Some(Language::JavaScript),
        "jsx" => Some(Language::Jsx),
        "rs" => Some(Language::Rust),
        _ => None,
    }
}

/// Normalize a relative path to use forward slashes (`/`), suitable for stable file IDs.
pub fn normalize_rel_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Discover all supported source files under `root`, respecting `.gitignore` and
/// skipping common build/dependency directories (`node_modules`, `target`, `dist`, `.git`, `build`).
pub fn discover_files(root: &Path) -> Result<Vec<DiscoveredFile>, String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|e| format!("Failed to canonicalize root path '{}': {e}", root.display()))?;

    let mut builder = WalkBuilder::new(&canonical_root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .parents(true)
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            if entry.file_type().is_some_and(|ft| ft.is_dir()) {
                if let Some(name) = entry.file_name().to_str() {
                    if SKIPPED_DIRS.contains(&name) {
                        return false;
                    }
                }
            }
            true
        });

    let mut files = Vec::new();
    for entry in builder.build() {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        if !entry.file_type().is_some_and(|ft| ft.is_file()) {
            continue;
        }

        let abs_path = entry.path().to_path_buf();
        let Some(language) = detect_language(&abs_path) else {
            continue;
        };

        let rel = abs_path
            .strip_prefix(&canonical_root)
            .unwrap_or(&abs_path);
        let rel_path = normalize_rel_path(rel);
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);

        files.push(DiscoveredFile {
            id: rel_path.clone(),
            rel_path,
            abs_path,
            language,
            size_bytes,
        });
    }

    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn discovers_supported_languages_and_skips_ignored_dirs() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::create_dir_all(root.join("dist")).unwrap();
        fs::create_dir_all(root.join("build")).unwrap();

        fs::write(root.join("src/index.ts"), "export const a = 1;").unwrap();
        fs::write(root.join("src/App.tsx"), "export function App() {}").unwrap();
        fs::write(root.join("src/util.mjs"), "export const b = 2;").unwrap();
        fs::write(root.join("src/comp.jsx"), "export function C() {}").unwrap();
        fs::write(root.join("src/lib.rs"), "pub fn hello() {}").unwrap();
        fs::write(root.join("src/notes.md"), "# ignore me").unwrap();

        // Files in skipped directories
        fs::write(root.join("node_modules/pkg/index.js"), "module.exports = 1;").unwrap();
        fs::write(root.join("target/debug/main.rs"), "fn main() {}").unwrap();
        fs::write(root.join("dist/bundle.js"), "console.log(1);").unwrap();
        fs::write(root.join("build/out.ts"), "export {};").unwrap();

        let discovered = discover_files(root).unwrap();
        let rels: Vec<&str> = discovered.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            rels,
            vec![
                "src/App.tsx",
                "src/comp.jsx",
                "src/index.ts",
                "src/lib.rs",
                "src/util.mjs",
            ]
        );

        assert_eq!(discovered[0].language, Language::Tsx);
        assert_eq!(discovered[1].language, Language::Jsx);
        assert_eq!(discovered[2].language, Language::TypeScript);
        assert_eq!(discovered[3].language, Language::Rust);
        assert_eq!(discovered[4].language, Language::JavaScript);
    }

    #[test]
    fn respects_gitignore() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        // Initialize a .git directory so `ignore` recognizes `.gitignore`
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".gitignore"), "ignored.ts\ngenerated/\n").unwrap();

        fs::create_dir_all(root.join("generated")).unwrap();
        fs::write(root.join("kept.ts"), "export const ok = true;").unwrap();
        fs::write(root.join("ignored.ts"), "export const no = false;").unwrap();
        fs::write(root.join("generated/foo.rs"), "pub fn gen() {}").unwrap();

        let discovered = discover_files(root).unwrap();
        let rels: Vec<&str> = discovered.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["kept.ts"]);
    }
}
