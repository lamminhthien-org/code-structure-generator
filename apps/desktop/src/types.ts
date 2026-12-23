export type Language = "TypeScript" | "Tsx" | "JavaScript" | "Jsx" | "Rust";

export type Visibility = "Public" | "Crate" | "Private";

export type SymbolKind =
  | "Function"
  | "Method"
  | "Class"
  | "Struct"
  | "Enum"
  | "Trait"
  | "Interface"
  | "TypeAlias"
  | "Const"
  | "Module"
  | "Variable";

export type ExportKind = "Named" | "Default" | "ReExport" | "Wildcard";

export interface Span {
  start_line: number;
  end_line: number;
}

export interface SymbolRef {
  target_name: string;
  target_file_id: string | null;
  target_symbol_id: string | null;
  line: number;
  is_call: boolean;
}

export interface SymbolNode {
  id: string;
  name: string;
  kind: SymbolKind;
  visibility: Visibility;
  signature: string;
  span: Span;
  references: SymbolRef[];
}

export interface ImportRecord {
  raw_specifier: string;
  resolved_file_id: string | null;
  external_package: string | null;
  imported_names: string[];
  is_type_only: boolean;
  is_dynamic: boolean;
  line: number;
}

export interface ExportRecord {
  name: string;
  local_name: string | null;
  kind: ExportKind;
  reexport_source: string | null;
  line: number;
}

export interface BusinessRule {
  id: string;
  name: string;
  suite: string[];
  file_id: string;
  span: Span;
  framework: string;
  exercised_symbols: string[];
}

export interface FileNode {
  id: string;
  rel_path: string;
  abs_path: string;
  language: Language;
  size_bytes: number;
  line_count: number;
  imports: ImportRecord[];
  exports: ExportRecord[];
  symbols: SymbolNode[];
  business_rules: BusinessRule[];
}

export interface DependencyEdge {
  from_file_id: string;
  to_file_id: string;
  specifier: string;
  imported_names: string[];
}

export interface ReferenceEdge {
  from_file_id: string;
  from_symbol_id: string;
  to_file_id: string;
  to_symbol_id: string;
  to_symbol_name: string;
  line: number;
  is_call: boolean;
}

export interface HubMetric {
  file_id: string;
  in_degree: number;
  out_degree: number;
}

export interface ProjectMetrics {
  total_files: number;
  total_symbols: number;
  total_edges: number;
  total_business_rules: number;
  cycles: string[][];
  entry_points: string[];
  orphan_files: string[];
  top_hubs: HubMetric[];
}

export interface ProjectMap {
  root_path: string;
  scanned_at: string;
  languages: Language[];
  files: FileNode[];
  file_edges: DependencyEdge[];
  symbol_edges: ReferenceEdge[];
  business_rules: BusinessRule[];
  external_deps: string[];
  diagnostics: string[];
  metrics: ProjectMetrics;
}

export interface ImpactResult {
  target_file_id: string;
  max_hops: number;
  upstream: string[];
  downstream: string[];
  callers: ReferenceEdge[];
  callees: ReferenceEdge[];
}

export interface ModuleDocEntry {
  module_name: string;
  slug: string;
  rel_path: string;
  file_count: number;
  export_count: number;
  symbol_count: number;
}

export interface KnowledgePackManifest {
  out_dir: string;
  index_path: string;
  graph_json_path: string;
  module_docs: ModuleDocEntry[];
  total_files: number;
  total_symbols: number;
}

export interface AnalysisExportResult {
  analysis_dir: string;
  total_files: number;
  total_symbols: number;
  module_doc_count: number;
}

export interface SkillInstallResult {
  skill_name: string;
  slash_command: string;
  installed_paths: string[];
  is_installed: boolean;
}

export interface SymbolAiDocOptions {
  include_related_symbols?: boolean;
  max_hops?: number;
}
