pub mod graph;
pub mod model;
pub mod scanner;

use std::path::Path;

pub use graph::{build_project_map, impact_analysis, ImpactResult};
pub use model::{
    BusinessRule, DependencyEdge, ExportKind, ExportRecord, FileNode, HubMetric, ImportRecord,
    Language, ProjectMap, ProjectMetrics, ReferenceEdge, Span, SymbolKind, SymbolNode, SymbolRef,
    Visibility,
};
pub use scanner::{
    detect_language, discover_files, discover_test_files, normalize_rel_path, DiscoveredFile,
};

/// Trait implemented by language-specific static analyzers (TypeScript/JS, Rust, etc.).
pub trait LanguageAnalyzer: Send + Sync {
    fn supports(&self, lang: Language) -> bool;
    fn analyze_file(&self, root: &Path, file: &DiscoveredFile) -> Result<FileNode, String>;
}
