use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Language {
    TypeScript,
    Tsx,
    JavaScript,
    Jsx,
    Rust,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Visibility {
    Public,
    Crate,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SymbolKind {
    Function,
    Method,
    Class,
    Struct,
    Enum,
    Trait,
    Interface,
    TypeAlias,
    Const,
    Module,
    Variable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ExportKind {
    Named,
    Default,
    ReExport,
    Wildcard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolRef {
    pub target_name: String,
    pub target_file_id: Option<String>,
    pub target_symbol_id: Option<String>,
    pub line: usize,
    pub is_call: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolNode {
    pub id: String,
    pub name: String,
    pub kind: SymbolKind,
    pub visibility: Visibility,
    pub signature: String,
    pub span: Span,
    pub references: Vec<SymbolRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub raw_specifier: String,
    pub resolved_file_id: Option<String>,
    pub external_package: Option<String>,
    pub imported_names: Vec<String>,
    pub is_type_only: bool,
    pub is_dynamic: bool,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportRecord {
    pub name: String,
    pub local_name: Option<String>,
    pub kind: ExportKind,
    pub reexport_source: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessRule {
    pub id: String,
    pub name: String,
    pub suite: Vec<String>,
    pub file_id: String,
    pub span: Span,
    pub framework: String,
    pub exercised_symbols: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileNode {
    pub id: String,
    pub rel_path: String,
    pub abs_path: String,
    pub language: Language,
    pub size_bytes: u64,
    pub line_count: usize,
    pub imports: Vec<ImportRecord>,
    pub exports: Vec<ExportRecord>,
    pub symbols: Vec<SymbolNode>,
    #[serde(default)]
    pub business_rules: Vec<BusinessRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyEdge {
    pub from_file_id: String,
    pub to_file_id: String,
    pub specifier: String,
    pub imported_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceEdge {
    pub from_file_id: String,
    pub from_symbol_id: String,
    pub to_file_id: String,
    pub to_symbol_id: String,
    pub to_symbol_name: String,
    pub line: usize,
    pub is_call: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubMetric {
    pub file_id: String,
    pub in_degree: usize,
    pub out_degree: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProjectMetrics {
    pub total_files: usize,
    pub total_symbols: usize,
    pub total_edges: usize,
    #[serde(default)]
    pub total_business_rules: usize,
    pub cycles: Vec<Vec<String>>,
    pub entry_points: Vec<String>,
    pub orphan_files: Vec<String>,
    pub top_hubs: Vec<HubMetric>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMap {
    pub root_path: String,
    pub scanned_at: String,
    pub languages: Vec<Language>,
    pub files: Vec<FileNode>,
    pub file_edges: Vec<DependencyEdge>,
    pub symbol_edges: Vec<ReferenceEdge>,
    #[serde(default)]
    pub business_rules: Vec<BusinessRule>,
    pub external_deps: Vec<String>,
    pub diagnostics: Vec<String>,
    pub metrics: ProjectMetrics,
}
