use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use csg_core::normalize_rel_path;

/// Result of resolving a Rust `use` path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedUse {
    pub resolved_file_id: Option<String>,
    pub external_package: Option<String>,
}

/// Shared per-root workspace cache for Rust module and crate resolution.
#[derive(Debug)]
pub struct WorkspaceCache {
    canonical_root: PathBuf,
    workspace_crates: HashMap<String, PathBuf>,
    module_file_cache: RwLock<HashMap<(PathBuf, String), Option<PathBuf>>>,
    dir_exists_cache: RwLock<HashMap<PathBuf, bool>>,
    file_id_cache: RwLock<HashMap<PathBuf, Option<String>>>,
}

impl WorkspaceCache {
    pub fn new(root: &Path) -> Self {
        let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let workspace_crates = discover_workspace_crates(&canonical_root);
        Self {
            canonical_root,
            workspace_crates,
            module_file_cache: RwLock::new(HashMap::new()),
            dir_exists_cache: RwLock::new(HashMap::new()),
            file_id_cache: RwLock::new(HashMap::new()),
        }
    }

    fn resolve_module_file(&self, base_dir: &Path, mod_name: &str) -> Option<PathBuf> {
        let key = (base_dir.to_path_buf(), mod_name.to_string());
        if let Ok(guard) = self.module_file_cache.read() {
            if let Some(cached) = guard.get(&key) {
                return cached.clone();
            }
        }
        let resolved = resolve_module_file_uncached(base_dir, mod_name);
        if let Ok(mut guard) = self.module_file_cache.write() {
            guard.insert(key, resolved.clone());
        }
        resolved
    }

    fn is_dir(&self, path: &Path) -> bool {
        if let Ok(guard) = self.dir_exists_cache.read() {
            if let Some(&exists) = guard.get(path) {
                return exists;
            }
        }
        let exists = path.is_dir();
        if let Ok(mut guard) = self.dir_exists_cache.write() {
            guard.insert(path.to_path_buf(), exists);
        }
        exists
    }

    fn to_file_id(&self, path: &Path) -> Option<String> {
        if let Ok(guard) = self.file_id_cache.read() {
            if let Some(cached) = guard.get(path) {
                return cached.clone();
            }
        }
        let resolved = path
            .canonicalize()
            .ok()
            .and_then(|canonical| canonical.strip_prefix(&self.canonical_root).ok().map(normalize_rel_path));
        if let Ok(mut guard) = self.file_id_cache.write() {
            guard.insert(path.to_path_buf(), resolved.clone());
        }
        resolved
    }
}

/// Context for resolving module declarations and `use` paths within a workspace.
pub struct CrateResolver {
    cache: Arc<WorkspaceCache>,
    current_file: PathBuf,
    crate_src_dir: Option<PathBuf>,
}

impl CrateResolver {
    pub fn with_cache(cache: Arc<WorkspaceCache>, current_file: &Path) -> Self {
        let canonical_file = current_file
            .canonicalize()
            .unwrap_or_else(|_| current_file.to_path_buf());
        let crate_src_dir = find_crate_src_dir(&canonical_file, &cache.canonical_root);

        Self {
            cache,
            current_file: canonical_file,
            crate_src_dir,
        }
    }

    #[allow(dead_code)]
    pub fn new(root: &Path, current_file: &Path) -> Self {
        Self::with_cache(Arc::new(WorkspaceCache::new(root)), current_file)
    }

    /// Resolve an external module declaration (`mod foo;`) relative to the current file.
    pub fn resolve_mod(&self, mod_name: &str) -> Option<String> {
        let base_dir = module_child_base_dir(&self.current_file)?;
        let candidate = self.cache.resolve_module_file(&base_dir, mod_name)?;
        self.to_file_id(&candidate)
    }

    /// Resolve a flattened `use` path (segments like `["crate", "foo", "Bar"]`).
    pub fn resolve_use_segments(&self, segments: &[String]) -> ResolvedUse {
        if segments.is_empty() {
            return ResolvedUse {
                resolved_file_id: None,
                external_package: None,
            };
        }

        let first = segments[0].as_str();
        match first {
            "crate" => {
                let resolved = self
                    .crate_src_dir
                    .as_deref()
                    .and_then(|src| resolve_segments_in_src(&self.cache, src, &segments[1..]))
                    .and_then(|p| self.to_file_id(&p));
                ResolvedUse {
                    resolved_file_id: resolved,
                    external_package: None,
                }
            }
            "self" => {
                let resolved = module_child_base_dir(&self.current_file)
                    .and_then(|dir| resolve_segments_in_dir(&self.cache, &dir, &segments[1..]))
                    .and_then(|p| self.to_file_id(&p));
                ResolvedUse {
                    resolved_file_id: resolved,
                    external_package: None,
                }
            }
            "super" => {
                let mut super_count = 0usize;
                while super_count < segments.len() && segments[super_count] == "super" {
                    super_count += 1;
                }
                let resolved = self
                    .resolve_super_dir(super_count)
                    .and_then(|dir| resolve_segments_in_dir(&self.cache, &dir, &segments[super_count..]))
                    .and_then(|p| self.to_file_id(&p));
                ResolvedUse {
                    resolved_file_id: resolved,
                    external_package: None,
                }
            }
            _ => {
                let normalized = first.replace('-', "_");
                if let Some(member_src) = self.cache.workspace_crates.get(&normalized) {
                    let resolved = resolve_segments_in_src(&self.cache, member_src, &segments[1..])
                        .and_then(|p| self.to_file_id(&p));
                    ResolvedUse {
                        resolved_file_id: resolved,
                        external_package: None,
                    }
                } else {
                    ResolvedUse {
                        resolved_file_id: None,
                        external_package: Some(first.to_string()),
                    }
                }
            }
        }
    }

    fn resolve_super_dir(&self, super_count: usize) -> Option<PathBuf> {
        // For `src/foo/mod.rs`, `self` is `src/foo`, `super` is `src`.
        // For `src/foo.rs`, `self` is `src/foo` (submodules), `super` is `src` (parent dir of foo.rs).
        let mut dir = self.current_file.parent()?.to_path_buf();
        let file_name = self.current_file.file_name()?.to_str()?;
        let steps_up = if file_name == "mod.rs" {
            super_count
        } else {
            super_count.saturating_sub(1)
        };
        for _ in 0..steps_up {
            dir = dir.parent()?.to_path_buf();
        }
        Some(dir)
    }

    fn to_file_id(&self, path: &Path) -> Option<String> {
        self.cache.to_file_id(path)
    }
}

/// Determine the directory where child modules of `file` live.
/// - For `lib.rs`, `main.rs`, `mod.rs`: same directory as `file`.
/// - For `foo.rs`: `<parent>/foo/`.
fn module_child_base_dir(file: &Path) -> Option<PathBuf> {
    let parent = file.parent()?;
    let file_name = file.file_name()?.to_str()?;
    if matches!(file_name, "lib.rs" | "main.rs" | "mod.rs") {
        Some(parent.to_path_buf())
    } else {
        let stem = file.file_stem()?.to_str()?;
        Some(parent.join(stem))
    }
}

/// Resolve a single module name in `base_dir` to `<base_dir>/<name>.rs` or `<base_dir>/<name>/mod.rs`.
fn resolve_module_file_uncached(base_dir: &Path, mod_name: &str) -> Option<PathBuf> {
    let direct = base_dir.join(format!("{mod_name}.rs"));
    if direct.is_file() {
        return Some(direct);
    }
    let nested = base_dir.join(mod_name).join("mod.rs");
    if nested.is_file() {
        return Some(nested);
    }
    None
}

/// Walk `segments` starting from a crate's `src/` directory, returning the deepest
/// matching `.rs` file (falling back to `src/lib.rs` or `src/main.rs` if imported directly from root).
fn resolve_segments_in_src(
    cache: &WorkspaceCache,
    src_dir: &Path,
    segments: &[String],
) -> Option<PathBuf> {
    if let Some(found) = resolve_segments_in_dir(cache, src_dir, segments) {
        return Some(found);
    }
    if let Some(lib_rs) = cache.resolve_module_file(src_dir, "lib") {
        return Some(lib_rs);
    }
    if let Some(main_rs) = cache.resolve_module_file(src_dir, "main") {
        return Some(main_rs);
    }
    None
}

/// Walk `segments` starting from `base_dir`, returning the deepest existing module file.
fn resolve_segments_in_dir(
    cache: &WorkspaceCache,
    base_dir: &Path,
    segments: &[String],
) -> Option<PathBuf> {
    let mut current_dir = base_dir.to_path_buf();
    let mut best_match: Option<PathBuf> = None;

    for seg in segments {
        if seg == "*" || seg == "self" {
            break;
        }
        if let Some(file) = cache.resolve_module_file(&current_dir, seg) {
            best_match = Some(file);
        }
        let next_dir = current_dir.join(seg);
        if cache.is_dir(&next_dir) {
            current_dir = next_dir;
        } else {
            break;
        }
    }

    best_match
}

/// Walk up from `file` to `root` to find the nearest `Cargo.toml` and return its `src/` directory.
fn find_crate_src_dir(file: &Path, root: &Path) -> Option<PathBuf> {
    let mut dir = file.parent()?;
    loop {
        let cargo_toml = dir.join("Cargo.toml");
        if cargo_toml.is_file() {
            let src = dir.join("src");
            if src.is_dir() {
                return Some(src);
            }
            return Some(dir.to_path_buf());
        }
        if dir == root {
            break;
        }
        dir = dir.parent()?;
    }
    None
}

/// Discover package names -> `src/` directories from the root `Cargo.toml` and any workspace members.
fn discover_workspace_crates(root: &Path) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let root_manifest = root.join("Cargo.toml");
    let Ok(content) = fs::read_to_string(&root_manifest) else {
        return map;
    };
    let Ok(doc) = content.parse::<toml::Value>() else {
        return map;
    };

    register_package_from_toml(&doc, root, &mut map);

    if let Some(members) = doc
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
    {
        for member in members {
            let Some(pattern) = member.as_str() else {
                continue;
            };
            for member_dir in expand_member_pattern(root, pattern) {
                let member_toml = member_dir.join("Cargo.toml");
                if let Ok(member_content) = fs::read_to_string(&member_toml) {
                    if let Ok(member_doc) = member_content.parse::<toml::Value>() {
                        register_package_from_toml(&member_doc, &member_dir, &mut map);
                    }
                }
            }
        }
    }

    map
}

fn register_package_from_toml(doc: &toml::Value, crate_dir: &Path, map: &mut HashMap<String, PathBuf>) {
    if let Some(name) = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
    {
        let normalized = name.replace('-', "_");
        let src = crate_dir.join("src");
        let target = if src.is_dir() {
            src
        } else {
            crate_dir.to_path_buf()
        };
        map.insert(normalized, target);
    }
}

fn expand_member_pattern(root: &Path, pattern: &str) -> Vec<PathBuf> {
    if let Some(prefix) = pattern.strip_suffix("/*") {
        let parent = root.join(prefix);
        let Ok(entries) = fs::read_dir(&parent) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect()
    } else {
        let dir = root.join(pattern);
        if dir.is_dir() {
            vec![dir]
        } else {
            Vec::new()
        }
    }
}
