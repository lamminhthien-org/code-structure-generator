mod architecture;
mod business_rules;
mod focused_context;
mod knowledge_pack;
mod skill;
mod symbol_ai_doc;
mod util;

pub use architecture::{export_architecture_docs, render_architecture_docs};
pub use business_rules::{export_business_rules_docs, render_business_rules_docs};
pub use focused_context::render_focused_context;
pub use knowledge_pack::{
    export_knowledge_pack, render_knowledge_index, KnowledgePackManifest, ModuleDocEntry,
};
pub use skill::{
    default_analysis_dir, export_project_analysis, get_ai_skill_status, install_ai_skill,
    install_ai_skill_in_home, render_code_structure_skill, AnalysisExportResult,
    SkillInstallResult, SKILL_NAME,
};
pub use symbol_ai_doc::{export_symbol_ai_doc, render_symbol_ai_doc, SymbolAiDocOptions};

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use csg_core::{
        build_project_map, ExportKind, ExportRecord, FileNode, ImportRecord, Language, ProjectMap,
        Span, SymbolKind, SymbolNode, SymbolRef, Visibility,
    };

    use super::*;

    fn sample_project_map() -> ProjectMap {
        let app = FileNode {
            id: "src/app.ts".to_string(),
            rel_path: "src/app.ts".to_string(),
            abs_path: "/repo/src/app.ts".to_string(),
            language: Language::TypeScript,
            size_bytes: 240,
            line_count: 25,
            imports: vec![
                ImportRecord {
                    raw_specifier: "./services/user".to_string(),
                    resolved_file_id: Some("src/services/user.ts".to_string()),
                    external_package: None,
                    imported_names: vec!["fetchUser".to_string()],
                    is_type_only: false,
                    is_dynamic: false,
                    line: 1,
                },
                ImportRecord {
                    raw_specifier: "react".to_string(),
                    resolved_file_id: None,
                    external_package: Some("react".to_string()),
                    imported_names: vec!["useState".to_string()],
                    is_type_only: false,
                    is_dynamic: false,
                    line: 2,
                },
            ],
            exports: vec![ExportRecord {
                name: "App".to_string(),
                local_name: None,
                kind: ExportKind::Named,
                reexport_source: None,
                line: 5,
            }],
            symbols: vec![SymbolNode {
                id: "src/app.ts::App".to_string(),
                name: "App".to_string(),
                kind: SymbolKind::Function,
                visibility: Visibility::Public,
                signature: "export function App()".to_string(),
                span: Span {
                    start_line: 5,
                    end_line: 20,
                },
                references: vec![SymbolRef {
                    target_name: "fetchUser".to_string(),
                    target_file_id: Some("src/services/user.ts".to_string()),
                    target_symbol_id: Some("src/services/user.ts::fetchUser".to_string()),
                    line: 10,
                    is_call: true,
                }],
            }],
            business_rules: vec![],
        };

        let user_service = FileNode {
            id: "src/services/user.ts".to_string(),
            rel_path: "src/services/user.ts".to_string(),
            abs_path: "/repo/src/services/user.ts".to_string(),
            language: Language::TypeScript,
            size_bytes: 310,
            line_count: 42,
            imports: vec![ImportRecord {
                raw_specifier: "../db/client".to_string(),
                resolved_file_id: Some("src/db/client.ts".to_string()),
                external_package: None,
                imported_names: vec!["query".to_string()],
                is_type_only: false,
                is_dynamic: false,
                line: 1,
            }],
            exports: vec![ExportRecord {
                name: "fetchUser".to_string(),
                local_name: None,
                kind: ExportKind::Named,
                reexport_source: None,
                line: 10,
            }],
            symbols: vec![SymbolNode {
                id: "src/services/user.ts::fetchUser".to_string(),
                name: "fetchUser".to_string(),
                kind: SymbolKind::Function,
                visibility: Visibility::Public,
                signature: "export async function fetchUser(id: string)".to_string(),
                span: Span {
                    start_line: 10,
                    end_line: 42,
                },
                references: vec![SymbolRef {
                    target_name: "query".to_string(),
                    target_file_id: Some("src/db/client.ts".to_string()),
                    target_symbol_id: Some("src/db/client.ts::query".to_string()),
                    line: 15,
                    is_call: true,
                }],
            }],
            business_rules: vec![],
        };

        let db_client = FileNode {
            id: "src/db/client.ts".to_string(),
            rel_path: "src/db/client.ts".to_string(),
            abs_path: "/repo/src/db/client.ts".to_string(),
            language: Language::TypeScript,
            size_bytes: 180,
            line_count: 18,
            imports: vec![],
            exports: vec![ExportRecord {
                name: "query".to_string(),
                local_name: None,
                kind: ExportKind::Named,
                reexport_source: None,
                line: 3,
            }],
            symbols: vec![SymbolNode {
                id: "src/db/client.ts::query".to_string(),
                name: "query".to_string(),
                kind: SymbolKind::Function,
                visibility: Visibility::Public,
                signature: "export function query(sql: string)".to_string(),
                span: Span {
                    start_line: 3,
                    end_line: 18,
                },
                references: vec![],
            }],
            business_rules: vec![],
        };

        build_project_map("/repo", vec![app, user_service, db_client], vec![])
    }

    fn temp_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("csg_exporter_{}_{}", prefix, nanos))
    }

    #[test]
    fn renders_and_exports_knowledge_pack() {
        let map = sample_project_map();
        let index = render_knowledge_index(&map);

        assert!(index.contains("# Codebase Knowledge Index"));
        assert!(index.contains("src/app.ts"));
        assert!(index.contains("`react`"));
        assert!(index.contains("modules/src-services.md"));
        assert!(index.contains("modules/src-db.md"));

        let out_dir = temp_dir("kp");
        let manifest = export_knowledge_pack(&map, &out_dir).expect("export knowledge pack");

        assert_eq!(manifest.total_files, 3);
        assert_eq!(manifest.total_symbols, 3);
        assert!(out_dir.join("INDEX.md").exists());
        assert!(out_dir.join("graph.json").exists());
        assert!(out_dir.join("modules/src-services.md").exists());

        let service_doc =
            fs::read_to_string(out_dir.join("modules/src-services.md")).expect("read module doc");
        assert!(service_doc.contains("L10-L42"));
        assert!(service_doc.contains("export async function fetchUser(id: string)"));
        assert!(service_doc.contains("`src/db/client.ts`"));
        assert!(service_doc.contains("`src/app.ts`"));

        let graph_json = fs::read_to_string(out_dir.join("graph.json")).expect("read graph.json");
        let parsed: ProjectMap = serde_json::from_str(&graph_json).expect("valid ProjectMap JSON");
        assert_eq!(parsed.metrics.total_files, 3);

        let _ = fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn renders_focused_context_for_file_and_symbol_targets() {
        let map = sample_project_map();

        // File target (suffix match)
        let by_file = render_focused_context(&map, "services/user.ts", 1).expect("file target");
        assert!(by_file.contains("# Focused Context: `src/services/user.ts`"));
        assert!(by_file.contains("`src/db/client.ts`"));
        assert!(by_file.contains("`src/app.ts`"));
        assert!(by_file.contains("src/app.ts::App"));

        // Symbol target
        let by_sym = render_focused_context(&map, "fetchUser", 1).expect("symbol target");
        assert!(by_sym.contains("# Focused Context: `fetchUser` (in `src/services/user.ts`)"));
        assert!(by_sym.contains("**[TARGET]**"));
        assert!(by_sym.contains("src/app.ts::App"));
        assert!(by_sym.contains("`query` in `src/db/client.ts`"));

        // Missing target
        assert!(render_focused_context(&map, "nonexistent_symbol", 1).is_err());
    }

    #[test]
    fn renders_and_exports_architecture_docs_with_mermaid() {
        let map = sample_project_map();
        let docs = render_architecture_docs(&map);

        assert!(docs.contains("# Architecture Overview"));
        assert!(docs.contains("```mermaid\nflowchart LR"));
        assert!(docs.contains("n_src_app_ts[\"src/app.ts\"]"));
        assert!(docs.contains("n_src_app_ts --> n_src_services_user_ts"));
        assert!(docs.contains("## Module Reference"));

        let out_dir = temp_dir("arch");
        let arch_path = out_dir.join("ARCHITECTURE.md");
        export_architecture_docs(&map, &arch_path).expect("export architecture docs");
        assert!(arch_path.exists());

        let _ = fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn aggregates_mermaid_at_module_level_for_large_repos() {
        let mut files = Vec::new();
        for i in 0..45 {
            let group = if i < 22 { "crates/alpha" } else { "crates/beta" };
            let id = format!("{}/src/file_{}.rs", group, i);
            let imports = if i == 0 {
                vec![ImportRecord {
                    raw_specifier: "beta".to_string(),
                    resolved_file_id: Some("crates/beta/src/file_22.rs".to_string()),
                    external_package: None,
                    imported_names: vec![],
                    is_type_only: false,
                    is_dynamic: false,
                    line: 1,
                }]
            } else {
                vec![]
            };
            files.push(FileNode {
                id: id.clone(),
                rel_path: id.clone(),
                abs_path: format!("/repo/{}", id),
                language: Language::Rust,
                size_bytes: 50,
                line_count: 10,
                imports,
                exports: vec![],
                symbols: vec![],
                business_rules: vec![],
            });
        }

        let map = build_project_map("/repo", files, vec![]);
        let docs = render_architecture_docs(&map);

        assert!(docs.contains("showing module-level dependency graph for readability"));
        assert!(docs.contains("n_crates_alpha[\"crates/alpha (22 files)\"]"));
        assert!(docs.contains("n_crates_alpha --> n_crates_beta"));
    }

    #[test]
    fn computes_sibling_analysis_dir_and_exports_bundle() {
        let base = temp_dir("sibling");
        let project_dir = base.join("your-project");
        fs::create_dir_all(&project_dir).expect("create project dir");

        let mut map = sample_project_map();
        map.root_path = project_dir.to_string_lossy().into_owned();

        let analysis_dir = default_analysis_dir(&project_dir).expect("default analysis dir");
        assert_eq!(
            analysis_dir.file_name().and_then(|n| n.to_str()),
            Some("your-project-code-structure-analyze")
        );

        let exported = export_project_analysis(&map).expect("export project analysis");
        let out_path = std::path::PathBuf::from(&exported.analysis_dir);
        assert!(out_path.join("INDEX.md").exists());
        assert!(out_path.join("ARCHITECTURE.md").exists());
        assert!(out_path.join("BUSINESS_RULES.md").exists());
        assert!(out_path.join("graph.json").exists());
        assert!(out_path.join("modules/src-services.md").exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn installs_ai_skill_into_standard_dirs() {
        let fake_home = temp_dir("skill_home");
        fs::create_dir_all(&fake_home).expect("create fake home");

        let res = install_ai_skill_in_home(&fake_home).expect("install skill");
        assert_eq!(res.skill_name, "code-structure");
        assert_eq!(res.slash_command, "/code-structure");
        assert!(res.is_installed);
        assert_eq!(res.installed_paths.len(), 2);

        let agents_skill = fake_home.join(".agents/skills/code-structure/SKILL.md");
        let claude_skill = fake_home.join(".claude/skills/code-structure/SKILL.md");
        assert!(agents_skill.exists());
        assert!(claude_skill.exists());

        let content = fs::read_to_string(&agents_skill).expect("read SKILL.md");
        assert!(content.contains("name: code-structure"));
        assert!(content.contains("-code-structure-analyze"));

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn symbol_ai_doc_validates_empty_and_missing_targets() {
        let map = sample_project_map();
        let err_empty = render_symbol_ai_doc(&map, &[], None).unwrap_err();
        assert!(err_empty.contains("At least one symbol"));

        let err_missing =
            render_symbol_ai_doc(&map, &["does_not_exist".to_string()], None).unwrap_err();
        assert!(err_missing.contains("None of the requested symbols"));
    }

    #[test]
    fn symbol_ai_doc_single_and_multiple_with_fallback_metadata() {
        let map = sample_project_map();

        // Single symbol by name (fallback from exact id)
        let single = render_symbol_ai_doc(&map, &["fetchUser".to_string()], None)
            .expect("single symbol doc");
        assert!(single.contains("# AI Function Context Document: `fetchUser`"));
        assert!(single.contains("## 1. Relevant File Paths"));
        assert!(single.contains("## 2. Call & Reference Flow"));
        assert!(single.contains("```mermaid\nflowchart LR"));
        assert!(single.contains("## 3. Function Specifications"));
        assert!(single.contains("| `id` | `string` | required |"));
        assert!(single.contains("src/app.ts::App"));
        assert!(single.contains("calls `query`"));
        assert!(single.contains("_No explicit environment variables or config constants detected._"));

        // Multiple symbols with deduplication
        let multi = render_symbol_ai_doc(
            &map,
            &[
                "src/app.ts::App".to_string(),
                "fetchUser".to_string(),
                "src/services/user.ts::fetchUser".to_string(),
            ],
            None,
        )
        .expect("multi symbol doc");
        assert!(multi.contains("# AI Function Context Document\n"));
        assert!(multi.contains("**Targets:** 2 primary"));
        assert!(multi.contains("### Primary Target Functions"));
    }

    #[test]
    fn symbol_ai_doc_expands_related_symbols_when_enabled() {
        let map = sample_project_map();
        let doc = render_symbol_ai_doc(
            &map,
            &["src/services/user.ts::fetchUser".to_string()],
            Some(SymbolAiDocOptions {
                include_related_symbols: true,
                max_hops: 1,
            }),
        )
        .expect("related symbols doc");

        assert!(doc.contains("2 related (max 1 hops)"));
        assert!(doc.contains("### Related Connected Symbols"));
        assert!(doc.contains("#### `App`"));
        assert!(doc.contains("#### `query`"));
    }

    #[test]
    fn symbol_ai_doc_extracts_ts_source_types_nested_types_env_and_consts() {
        let dir = temp_dir("ai_doc_ts");
        fs::create_dir_all(dir.join("src")).expect("create src");

        let types_src = r#"export interface Address {
  city: string;
  country: string;
}

export interface UserProfile {
  id: string;
  address: Address;
}

export interface CreateUserInput {
  name: string;
  tags: Array<string>;
}
"#;
        let config_src = r#"export const DEFAULT_TIMEOUT_MS = 5000;
export const API_VERSION = "v2";
"#;
        let service_src = r#"import { DEFAULT_TIMEOUT_MS } from "./config";
import type { CreateUserInput, UserProfile } from "./types";

/**
 * Create a new user profile via the remote API.
 */
export async function createUser(
  input: CreateUserInput,
  options?: { dryRun: boolean; retries: number },
  locale: string = "en"
): Promise<UserProfile> {
  const endpoint = process.env.API_ENDPOINT || process.env["FALLBACK_API_URL"];
  const key = import.meta.env.VITE_API_KEY;
  const timeout = configService.get("http.timeout");
  return { id: key || String(DEFAULT_TIMEOUT_MS), address: { city: locale, country: endpoint || "" } };
}
"#;
        let types_path = dir.join("src/types.ts");
        let config_path = dir.join("src/config.ts");
        let service_path = dir.join("src/service.ts");
        fs::write(&types_path, types_src).expect("write types");
        fs::write(&config_path, config_src).expect("write config");
        fs::write(&service_path, service_src).expect("write service");

        let types_file = FileNode {
            id: "src/types.ts".to_string(),
            rel_path: "src/types.ts".to_string(),
            abs_path: types_path.to_string_lossy().into_owned(),
            language: Language::TypeScript,
            size_bytes: types_src.len() as u64,
            line_count: types_src.lines().count(),
            imports: vec![],
            exports: vec![],
            symbols: vec![
                SymbolNode {
                    id: "src/types.ts::Address".to_string(),
                    name: "Address".to_string(),
                    kind: SymbolKind::Interface,
                    visibility: Visibility::Public,
                    signature: "export interface Address".to_string(),
                    span: Span { start_line: 1, end_line: 4 },
                    references: vec![],
                },
                SymbolNode {
                    id: "src/types.ts::UserProfile".to_string(),
                    name: "UserProfile".to_string(),
                    kind: SymbolKind::Interface,
                    visibility: Visibility::Public,
                    signature: "export interface UserProfile".to_string(),
                    span: Span { start_line: 6, end_line: 9 },
                    references: vec![],
                },
                SymbolNode {
                    id: "src/types.ts::CreateUserInput".to_string(),
                    name: "CreateUserInput".to_string(),
                    kind: SymbolKind::Interface,
                    visibility: Visibility::Public,
                    signature: "export interface CreateUserInput".to_string(),
                    span: Span { start_line: 11, end_line: 14 },
                    references: vec![],
                },
            ],
            business_rules: vec![],
        };

        let config_file = FileNode {
            id: "src/config.ts".to_string(),
            rel_path: "src/config.ts".to_string(),
            abs_path: config_path.to_string_lossy().into_owned(),
            language: Language::TypeScript,
            size_bytes: config_src.len() as u64,
            line_count: config_src.lines().count(),
            imports: vec![],
            exports: vec![],
            symbols: vec![
                SymbolNode {
                    id: "src/config.ts::DEFAULT_TIMEOUT_MS".to_string(),
                    name: "DEFAULT_TIMEOUT_MS".to_string(),
                    kind: SymbolKind::Const,
                    visibility: Visibility::Public,
                    signature: "export const DEFAULT_TIMEOUT_MS = 5000;".to_string(),
                    span: Span { start_line: 1, end_line: 1 },
                    references: vec![],
                },
                SymbolNode {
                    id: "src/config.ts::API_VERSION".to_string(),
                    name: "API_VERSION".to_string(),
                    kind: SymbolKind::Const,
                    visibility: Visibility::Public,
                    signature: "export const API_VERSION = \"v2\";".to_string(),
                    span: Span { start_line: 2, end_line: 2 },
                    references: vec![],
                },
            ],
            business_rules: vec![],
        };

        let service_file = FileNode {
            id: "src/service.ts".to_string(),
            rel_path: "src/service.ts".to_string(),
            abs_path: service_path.to_string_lossy().into_owned(),
            language: Language::TypeScript,
            size_bytes: service_src.len() as u64,
            line_count: service_src.lines().count(),
            imports: vec![
                ImportRecord {
                    raw_specifier: "./config".to_string(),
                    resolved_file_id: Some("src/config.ts".to_string()),
                    external_package: None,
                    imported_names: vec!["DEFAULT_TIMEOUT_MS".to_string()],
                    is_type_only: false,
                    is_dynamic: false,
                    line: 1,
                },
                ImportRecord {
                    raw_specifier: "./types".to_string(),
                    resolved_file_id: Some("src/types.ts".to_string()),
                    external_package: None,
                    imported_names: vec!["CreateUserInput".to_string(), "UserProfile".to_string()],
                    is_type_only: true,
                    is_dynamic: false,
                    line: 2,
                },
            ],
            exports: vec![],
            symbols: vec![SymbolNode {
                id: "src/service.ts::createUser".to_string(),
                name: "createUser".to_string(),
                kind: SymbolKind::Function,
                visibility: Visibility::Public,
                signature: "export async function createUser(input, options, locale)".to_string(),
                span: Span { start_line: 7, end_line: 16 },
                references: vec![SymbolRef {
                    target_name: "DEFAULT_TIMEOUT_MS".to_string(),
                    target_file_id: Some("src/config.ts".to_string()),
                    target_symbol_id: Some("src/config.ts::DEFAULT_TIMEOUT_MS".to_string()),
                    line: 15,
                    is_call: false,
                }],
            }],
            business_rules: vec![],
        };

        let map = build_project_map(
            dir.to_string_lossy().into_owned(),
            vec![types_file, config_file, service_file],
            vec![],
        );

        let doc = render_symbol_ai_doc(&map, &["src/service.ts::createUser".to_string()], None)
            .expect("render TS AI doc");

        // Doc comment & full signature
        assert!(doc.contains("Create a new user profile via the remote API."));
        assert!(doc.contains("Promise<UserProfile>"));
        // Parsed params with nested object and default value
        assert!(doc.contains("| `input` | `CreateUserInput` | required |"));
        assert!(doc.contains("| `options` | `{ dryRun: boolean; retries: number }` | optional |"));
        assert!(doc.contains("| `locale` | `string` | default: `\"en\"` |"));
        // Direct and 1-level nested types
        assert!(doc.contains("### `CreateUserInput` (`interface` in `src/types.ts:L11-L14`)"));
        assert!(doc.contains("### `UserProfile` (`interface` in `src/types.ts:L6-L9`)"));
        assert!(doc.contains("### `Address` (`interface` in `src/types.ts:L1-L4`)"));
        // Env vars
        assert!(doc.contains("`API_ENDPOINT`"));
        assert!(doc.contains("`FALLBACK_API_URL`"));
        assert!(doc.contains("`VITE_API_KEY`"));
        assert!(doc.contains("`http.timeout`"));
        // Config constants
        assert!(doc.contains("#### `DEFAULT_TIMEOUT_MS` (`const` in `src/config.ts:L1-L1`)"));
        assert!(doc.contains("export const DEFAULT_TIMEOUT_MS = 5000;"));
        // Export to disk
        let out_file = dir.join("out/ai_doc.md");
        export_symbol_ai_doc(&map, &["src/service.ts::createUser".to_string()], None, &out_file)
            .expect("export ai doc");
        assert!(out_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn symbol_ai_doc_extracts_rust_source_types_and_env() {
        let dir = temp_dir("ai_doc_rs");
        fs::create_dir_all(dir.join("src")).expect("create src");

        let rs_src = r#"pub struct JobSpec {
    pub id: String,
    pub retry: u32,
}

pub struct JobResult {
    pub ok: bool,
}

/// Execute a background job.
#[inline]
pub fn run_job(spec: &JobSpec, workers: usize) -> Result<JobResult, String> {
    let mode = std::env::var("JOB_MODE").unwrap_or_default();
    let _ = env!("CARGO_PKG_NAME");
    Ok(JobResult { ok: !mode.is_empty() && workers > 0 && spec.retry < 10 })
}
"#;
        let rs_path = dir.join("src/job.rs");
        fs::write(&rs_path, rs_src).expect("write rs");

        let rs_file = FileNode {
            id: "src/job.rs".to_string(),
            rel_path: "src/job.rs".to_string(),
            abs_path: rs_path.to_string_lossy().into_owned(),
            language: Language::Rust,
            size_bytes: rs_src.len() as u64,
            line_count: rs_src.lines().count(),
            imports: vec![],
            exports: vec![],
            symbols: vec![
                SymbolNode {
                    id: "src/job.rs::JobSpec".to_string(),
                    name: "JobSpec".to_string(),
                    kind: SymbolKind::Struct,
                    visibility: Visibility::Public,
                    signature: "pub struct JobSpec".to_string(),
                    span: Span { start_line: 1, end_line: 4 },
                    references: vec![],
                },
                SymbolNode {
                    id: "src/job.rs::JobResult".to_string(),
                    name: "JobResult".to_string(),
                    kind: SymbolKind::Struct,
                    visibility: Visibility::Public,
                    signature: "pub struct JobResult".to_string(),
                    span: Span { start_line: 6, end_line: 8 },
                    references: vec![],
                },
                SymbolNode {
                    id: "src/job.rs::run_job".to_string(),
                    name: "run_job".to_string(),
                    kind: SymbolKind::Function,
                    visibility: Visibility::Public,
                    signature: "pub fn run_job(spec: &JobSpec, workers: usize)".to_string(),
                    span: Span { start_line: 12, end_line: 16 },
                    references: vec![],
                },
            ],
            business_rules: vec![],
        };

        let map = build_project_map(dir.to_string_lossy().into_owned(), vec![rs_file], vec![]);
        let doc = render_symbol_ai_doc(&map, &["run_job".to_string()], None)
            .expect("render Rust AI doc");

        assert!(doc.contains("Execute a background job."));
        assert!(doc.contains("**Output / Return Type:** `Result<JobResult, String>`"));
        assert!(doc.contains("| `spec` | `&JobSpec` | required |"));
        assert!(doc.contains("| `workers` | `usize` | required |"));
        assert!(doc.contains("### `JobSpec` (`struct` in `src/job.rs:L1-L4`)"));
        assert!(doc.contains("### `JobResult` (`struct` in `src/job.rs:L6-L8`)"));
        assert!(doc.contains("`JOB_MODE`"));
        assert!(doc.contains("`CARGO_PKG_NAME`"));

        let _ = fs::remove_dir_all(&dir);
    }
}
