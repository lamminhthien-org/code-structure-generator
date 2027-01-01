use std::fs;

use csg_core::{
    build_project_map, FileNode, ImportRecord, Language, Span, SymbolKind, SymbolNode, SymbolRef,
    Visibility,
};

use super::{sample_project_map, temp_dir};
use crate::{export_symbol_ai_doc, render_symbol_ai_doc, SymbolAiDocOptions};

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
