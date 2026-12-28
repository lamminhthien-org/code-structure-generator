use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use csg_core::{DiscoveredFile, ExportKind, Language, LanguageAnalyzer, SymbolKind, Visibility};

use super::RustAnalyzer;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempProject {
    root: PathBuf,
}

impl TempProject {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "csg_rust_analyzer_test_{name}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp project dir");
        Self { root }
    }

    fn write(&self, rel: &str, content: &str) -> DiscoveredFile {
        let abs = self.root.join(rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&abs, content).expect("write fixture file");
        let size_bytes = content.len() as u64;
        DiscoveredFile {
            id: rel.to_string(),
            rel_path: rel.to_string(),
            abs_path: abs,
            language: Language::Rust,
            size_bytes,
        }
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn supports_only_rust() {
    let analyzer = RustAnalyzer::new();
    assert!(analyzer.supports(Language::Rust));
    assert!(!analyzer.supports(Language::TypeScript));
    assert!(!analyzer.supports(Language::JavaScript));
}

#[test]
fn analyzes_modules_imports_exports_symbols_and_references() {
    let proj = TempProject::new("multi_file");
    proj.write(
        "Cargo.toml",
        r#"[package]
name = "demo-crate"
version = "0.1.0"
edition = "2021"
"#,
    );

    let lib_file = proj.write(
        "src/lib.rs",
        r#"pub mod foo;
mod bar;

use crate::foo::{helper, Widget as W};
use serde::Serialize;

pub use crate::bar::run_bar;
pub use crate::foo::*;

pub const VERSION: &str = "1.0";
pub type WidgetAlias = W;

pub struct App {
    pub count: usize,
}

impl App {
    pub fn start(&self) -> usize {
        let v = helper();
        self.finish(v)
    }

    pub(crate) fn finish(&self, x: usize) -> usize {
        bar::run_bar(x)
    }
}

pub enum Mode {
    Fast,
}

pub trait Runner {
    fn run(&self);
}
"#,
    );

    let foo_file = proj.write(
        "src/foo.rs",
        r#"pub struct Widget;

pub fn helper() -> usize {
    42
}
"#,
    );

    let bar_file = proj.write(
        "src/bar/mod.rs",
        r#"use super::foo::helper;

pub fn run_bar(x: usize) -> usize {
    x + helper()
}
"#,
    );

    let analyzer = RustAnalyzer::new();
    let lib_node = analyzer.analyze_file(&proj.root, &lib_file).unwrap();

    // Modules resolved as imports
    let mod_foo = lib_node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "mod foo")
        .expect("mod foo import");
    assert_eq!(mod_foo.resolved_file_id.as_deref(), Some("src/foo.rs"));

    let mod_bar = lib_node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "mod bar")
        .expect("mod bar import");
    assert_eq!(mod_bar.resolved_file_id.as_deref(), Some("src/bar/mod.rs"));

    // Flattened `use crate::foo::{helper, Widget as W};`
    let helper_imp = lib_node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "crate::foo::helper")
        .expect("helper import");
    assert_eq!(helper_imp.resolved_file_id.as_deref(), Some("src/foo.rs"));
    assert_eq!(helper_imp.external_package, None);

    // External crate import
    let serde_imp = lib_node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "serde::Serialize")
        .expect("serde import");
    assert_eq!(serde_imp.resolved_file_id, None);
    assert_eq!(serde_imp.external_package.as_deref(), Some("serde"));

    // Exports: Named, ReExport, Wildcard
    assert!(lib_node.exports.iter().any(|e| e.name == "foo" && e.kind == ExportKind::Named));
    assert!(lib_node.exports.iter().any(|e| e.name == "VERSION" && e.kind == ExportKind::Named));
    assert!(lib_node.exports.iter().any(|e| e.name == "App" && e.kind == ExportKind::Named));
    assert!(lib_node.exports.iter().any(|e| {
        e.name == "run_bar"
            && e.kind == ExportKind::ReExport
            && e.reexport_source.as_deref() == Some("src/bar/mod.rs")
    }));
    assert!(lib_node.exports.iter().any(|e| {
        e.name == "*"
            && e.kind == ExportKind::Wildcard
            && e.reexport_source.as_deref() == Some("src/foo.rs")
    }));

    // Symbols and visibilities
    let start_sym = lib_node
        .symbols
        .iter()
        .find(|s| s.name == "start" && s.kind == SymbolKind::Method)
        .expect("App::start method");
    assert_eq!(start_sym.visibility, Visibility::Public);
    assert!(start_sym.span.start_line >= 1);
    assert!(start_sym.span.end_line >= start_sym.span.start_line);

    // Reference linking from `App::start` -> `helper()` in `src/foo.rs` and `self.finish(v)`
    assert!(start_sym.references.iter().any(|r| {
        r.target_name == "helper"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/foo.rs")
    }));
    assert!(start_sym.references.iter().any(|r| {
        r.target_name == "finish" && r.is_call
    }));

    let finish_sym = lib_node
        .symbols
        .iter()
        .find(|s| s.name == "finish" && s.kind == SymbolKind::Method)
        .expect("App::finish method");
    assert_eq!(finish_sym.visibility, Visibility::Crate);
    assert!(finish_sym.references.iter().any(|r| {
        r.target_name == "run_bar"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/bar/mod.rs")
    }));

    // Check `super::foo::helper` resolution in `src/bar/mod.rs`
    let bar_node = analyzer.analyze_file(&proj.root, &bar_file).unwrap();
    let super_imp = bar_node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "super::foo::helper")
        .expect("super import");
    assert_eq!(super_imp.resolved_file_id.as_deref(), Some("src/foo.rs"));

    let run_bar_sym = bar_node
        .symbols
        .iter()
        .find(|s| s.name == "run_bar")
        .expect("run_bar fn");
    assert!(run_bar_sym.references.iter().any(|r| {
        r.target_name == "helper"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/foo.rs")
    }));

    // Check `src/foo.rs` symbols
    let foo_node = analyzer.analyze_file(&proj.root, &foo_file).unwrap();
    assert!(foo_node.symbols.iter().any(|s| s.name == "Widget" && s.kind == SymbolKind::Struct));
    assert!(foo_node.symbols.iter().any(|s| s.name == "helper" && s.kind == SymbolKind::Function));
}

#[test]
fn resolves_workspace_member_crate_imports() {
    let proj = TempProject::new("workspace");
    proj.write(
        "Cargo.toml",
        r#"[workspace]
members = ["crates/*"]
"#,
    );
    proj.write(
        "crates/alpha/Cargo.toml",
        r#"[package]
name = "alpha-core"
version = "0.1.0"
edition = "2021"
"#,
    );
    proj.write(
        "crates/alpha/src/lib.rs",
        "pub mod utils;\n",
    );
    proj.write(
        "crates/alpha/src/utils.rs",
        "pub fn greet() {}\n",
    );
    proj.write(
        "crates/beta/Cargo.toml",
        r#"[package]
name = "beta-app"
version = "0.1.0"
edition = "2021"
"#,
    );
    let beta_lib = proj.write(
        "crates/beta/src/lib.rs",
        r#"use alpha_core::utils::greet;

pub fn main_entry() {
    greet();
}
"#,
    );

    let analyzer = RustAnalyzer::new();
    let node = analyzer.analyze_file(&proj.root, &beta_lib).unwrap();
    let imp = node
        .imports
        .iter()
        .find(|i| i.raw_specifier == "alpha_core::utils::greet")
        .expect("workspace member import");
    assert_eq!(
        imp.resolved_file_id.as_deref(),
        Some("crates/alpha/src/utils.rs")
    );
    assert_eq!(imp.external_package, None);

    let entry = node
        .symbols
        .iter()
        .find(|s| s.name == "main_entry")
        .expect("main_entry fn");
    assert!(entry.references.iter().any(|r| {
        r.target_name == "greet"
            && r.is_call
            && r.target_file_id.as_deref() == Some("crates/alpha/src/utils.rs")
    }));
}
