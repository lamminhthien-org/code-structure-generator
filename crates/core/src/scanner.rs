use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};

use crate::model::Language;

const BUILD_SKIPPED_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    ".git",
    ".github",
    "build",
    ".test-fixtures",
];

const TEST_DIRS: &[&str] = &[
    "__tests__",
    "__mocks__",
    "tests",
    "test",
    "e2e",
    "cypress",
    "playwright",
];

const SKIPPED_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    ".git",
    ".github",
    "build",
    "__tests__",
    "__mocks__",
    "tests",
    "test",
    "e2e",
    "cypress",
    "playwright",
    ".test-fixtures",
];

/// Returns `true` if the file path looks like a unit/integration/e2e test file.
pub fn is_test_file(path: &Path) -> bool {
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = file_name.to_ascii_lowercase();

    // Rust test file conventions
    if lower == "tests.rs"
        || lower.ends_with("_test.rs")
        || lower.ends_with("_tests.rs")
        || (lower.starts_with("test_") && lower.ends_with(".rs"))
    {
        return true;
    }

    // JS/TS test & spec file conventions (*.test.*, *.spec.*, *.e2e.*)
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        let stem_lower = stem.to_ascii_lowercase();
        if stem_lower.ends_with(".test")
            || stem_lower.ends_with(".spec")
            || stem_lower.ends_with(".e2e")
            || stem_lower.ends_with("_test")
            || stem_lower.ends_with("_spec")
        {
            return true;
        }
    }

    false
}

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
/// skipping common build/dependency directories (`node_modules`, `target`, `dist`, `.git`, `.github`, `build`).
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
        if is_test_file(&abs_path) {
            continue;
        }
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

/// Discover test files under `root` (files matching test naming conventions or located
/// inside test directories such as `__tests__`, `tests`, `test`, `e2e`, `cypress`, `playwright`),
/// while still respecting `.gitignore` and skipping build/dependency directories.
pub fn discover_test_files(root: &Path) -> Result<Vec<DiscoveredFile>, String> {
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
                    if BUILD_SKIPPED_DIRS.contains(&name) {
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
        let in_test_dir = rel.components().any(|c| {
            c.as_os_str()
                .to_str()
                .is_some_and(|name| TEST_DIRS.contains(&name))
        });

        if !is_test_file(&abs_path) && !in_test_dir {
            continue;
        }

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
        fs::create_dir_all(root.join(".github/workflows")).unwrap();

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
        fs::write(root.join(".github/workflows/ci.js"), "console.log('ci');").unwrap();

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

    #[test]
    fn skips_test_files_and_test_directories() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("src/__tests__")).unwrap();
        fs::create_dir_all(root.join("tests")).unwrap();
        fs::create_dir_all(root.join("e2e")).unwrap();
        fs::create_dir_all(root.join(".github/actions")).unwrap();

        fs::write(root.join("src/service.ts"), "export const run = () => {};").unwrap();
        fs::write(root.join("src/service.test.ts"), "test('ok', () => {});").unwrap();
        fs::write(root.join("src/service.spec.tsx"), "test('ok', () => {});").unwrap();
        fs::write(root.join("src/lib.rs"), "pub fn ok() {}").unwrap();
        fs::write(root.join("src/lib_test.rs"), "#[test] fn t() {}").unwrap();
        fs::write(root.join("src/tests.rs"), "#[test] fn t() {}").unwrap();
        fs::write(root.join("src/__tests__/helper.ts"), "export {};").unwrap();
        fs::write(root.join("tests/integration.rs"), "#[test] fn it() {}").unwrap();
        fs::write(root.join("e2e/app.e2e.ts"), "export {};").unwrap();
        fs::write(root.join(".github/actions/check.test.ts"), "test('ci', () => {});").unwrap();

        let discovered = discover_files(root).unwrap();
        let rels: Vec<&str> = discovered.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["src/lib.rs", "src/service.ts"]);

        let discovered_tests = discover_test_files(root).unwrap();
        let test_rels: Vec<&str> = discovered_tests.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            test_rels,
            vec![
                "e2e/app.e2e.ts",
                "src/__tests__/helper.ts",
                "src/lib_test.rs",
                "src/service.spec.tsx",
                "src/service.test.ts",
                "src/tests.rs",
                "tests/integration.rs",
            ]
        );
    }
}
