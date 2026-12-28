//! Module resolution helpers for TypeScript and JavaScript files.

use std::path::Path;

use csg_core::normalize_rel_path;
use oxc_resolver::{
    ResolveOptions, Resolver, TsconfigDiscovery, TsconfigOptions, TsconfigReferences,
};

pub(crate) fn build_resolver(canonical_root: &Path) -> Resolver {
    let tsconfig_path = canonical_root.join("tsconfig.json");
    let tsconfig = if tsconfig_path.is_file() {
        Some(TsconfigDiscovery::Manual(TsconfigOptions {
            config_file: tsconfig_path,
            references: TsconfigReferences::Auto,
        }))
    } else {
        None
    };

    let options = ResolveOptions {
        extensions: vec![
            ".ts".into(),
            ".tsx".into(),
            ".mts".into(),
            ".cts".into(),
            ".js".into(),
            ".jsx".into(),
            ".mjs".into(),
            ".cjs".into(),
            ".json".into(),
        ],
        condition_names: vec![
            "import".into(),
            "require".into(),
            "node".into(),
            "default".into(),
        ],
        tsconfig,
        ..ResolveOptions::default()
    };

    Resolver::new(options)
}

pub(crate) fn resolve_specifier(
    resolver: &Resolver,
    file_dir: &Path,
    root: &Path,
    canonical_root: &Path,
    specifier: &str,
) -> (Option<String>, Option<String>) {
    if let Ok(resolution) = resolver.resolve(file_dir, specifier) {
        let resolved_path = resolution.path();
        let in_node_modules = resolved_path
            .components()
            .any(|c| c.as_os_str() == "node_modules");

        if !in_node_modules {
            if let Ok(rel) = resolved_path.strip_prefix(canonical_root) {
                return (Some(normalize_rel_path(rel)), None);
            }
            if let Ok(rel) = resolved_path.strip_prefix(root) {
                return (Some(normalize_rel_path(rel)), None);
            }
            if let Ok(canon) = resolved_path.canonicalize() {
                if let Ok(rel) = canon.strip_prefix(canonical_root) {
                    return (Some(normalize_rel_path(rel)), None);
                }
            }
        }

        if !specifier.starts_with('.') && !specifier.starts_with('/') {
            return (None, Some(extract_package_name(specifier)));
        }
        return (None, None);
    }

    if specifier.starts_with('.') || specifier.starts_with('/') {
        (None, None)
    } else {
        (None, Some(extract_package_name(specifier)))
    }
}

pub(crate) fn extract_package_name(specifier: &str) -> String {
    if let Some(rest) = specifier.strip_prefix('@') {
        let mut parts = rest.splitn(3, '/');
        match (parts.next(), parts.next()) {
            (Some(scope), Some(pkg)) => format!("@{scope}/{pkg}"),
            _ => specifier.to_string(),
        }
    } else {
        specifier
            .split('/')
            .next()
            .unwrap_or(specifier)
            .to_string()
    }
}
