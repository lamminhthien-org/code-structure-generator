# Architecture Overview

## Metrics

| Metric | Value |
| :--- | :--- |
| Root Path | `/Users/thienlam/Code/Personal/code-structure-generator` |
| Scanned At | `2026-12-20T09:37:58.552222+00:00` |
| Languages | TypeScript, TSX, Rust |
| Files | 21 |
| Symbols | 181 |
| Dependency Edges | 101 |
| Entry Points | 3 |
| Orphan Files | 3 |
| Circular Dependencies | 0 |

## Entry Points

- `apps/desktop/src-tauri/src/lib.rs`
- `apps/desktop/src/main.tsx`
- `crates/cli/src/main.rs`

## Circular Dependency Warnings

None detected.

## External Dependencies

- `@tauri-apps/api`
- `@tauri-apps/plugin-dialog`
- `@vitejs/plugin-react`
- `architecture`
- `chrono`
- `clap`
- `focused_context`
- `graph`
- `ignore`
- `knowledge_pack`
- `lucide-react`
- `model`
- `oxc_allocator`
- `oxc_ast`
- `oxc_ast_visit`
- `oxc_parser`
- `oxc_resolver`
- `oxc_span`
- `petgraph`
- `quote`
- `rayon`
- `react`
- `react-dom`
- `scanner`
- `serde`
- `std`
- `syn`
- `vite`

## Dependency Diagram

```mermaid
flowchart LR
    n_apps_desktop_src_tauri_build_rs["apps/desktop/src-tauri/build.rs"]
    n_apps_desktop_src_tauri_src_lib_rs["apps/desktop/src-tauri/src/lib.rs"]
    n_apps_desktop_src_tauri_src_main_rs["apps/desktop/src-tauri/src/main.rs"]
    n_apps_desktop_src_App_tsx["apps/desktop/src/App.tsx"]
    n_apps_desktop_src_main_tsx["apps/desktop/src/main.tsx"]
    n_apps_desktop_src_tauriApi_ts["apps/desktop/src/tauriApi.ts"]
    n_apps_desktop_src_types_ts["apps/desktop/src/types.ts"]
    n_apps_desktop_vite_config_ts["apps/desktop/vite.config.ts"]
    n_crates_analyzer_rust_src_lib_rs["crates/analyzer-rust/src/lib.rs"]
    n_crates_analyzer_rust_src_resolver_rs["crates/analyzer-rust/src/resolver.rs"]
    n_crates_analyzer_ts_src_lib_rs["crates/analyzer-ts/src/lib.rs"]
    n_crates_cli_src_main_rs["crates/cli/src/main.rs"]
    n_crates_core_src_graph_rs["crates/core/src/graph.rs"]
    n_crates_core_src_lib_rs["crates/core/src/lib.rs"]
    n_crates_core_src_model_rs["crates/core/src/model.rs"]
    n_crates_core_src_scanner_rs["crates/core/src/scanner.rs"]
    n_crates_exporter_src_architecture_rs["crates/exporter/src/architecture.rs"]
    n_crates_exporter_src_focused_context_rs["crates/exporter/src/focused_context.rs"]
    n_crates_exporter_src_knowledge_pack_rs["crates/exporter/src/knowledge_pack.rs"]
    n_crates_exporter_src_lib_rs["crates/exporter/src/lib.rs"]
    n_crates_exporter_src_util_rs["crates/exporter/src/util.rs"]
    n_apps_desktop_src_App_tsx --> n_apps_desktop_src_tauriApi_ts
    n_apps_desktop_src_App_tsx --> n_apps_desktop_src_types_ts
    n_apps_desktop_src_main_tsx --> n_apps_desktop_src_App_tsx
    n_apps_desktop_src_tauriApi_ts --> n_apps_desktop_src_types_ts
    n_apps_desktop_src_tauri_src_lib_rs --> n_crates_analyzer_rust_src_lib_rs
    n_apps_desktop_src_tauri_src_lib_rs --> n_crates_analyzer_ts_src_lib_rs
    n_apps_desktop_src_tauri_src_lib_rs --> n_crates_core_src_lib_rs
    n_apps_desktop_src_tauri_src_lib_rs --> n_crates_exporter_src_lib_rs
    n_crates_analyzer_rust_src_lib_rs --> n_crates_analyzer_rust_src_resolver_rs
    n_crates_analyzer_rust_src_lib_rs --> n_crates_core_src_lib_rs
    n_crates_analyzer_rust_src_resolver_rs --> n_crates_core_src_lib_rs
    n_crates_analyzer_ts_src_lib_rs --> n_crates_core_src_lib_rs
    n_crates_cli_src_main_rs --> n_crates_analyzer_rust_src_lib_rs
    n_crates_cli_src_main_rs --> n_crates_analyzer_ts_src_lib_rs
    n_crates_cli_src_main_rs --> n_crates_core_src_lib_rs
    n_crates_cli_src_main_rs --> n_crates_exporter_src_lib_rs
    n_crates_core_src_graph_rs --> n_crates_core_src_model_rs
    n_crates_core_src_lib_rs --> n_crates_core_src_graph_rs
    n_crates_core_src_lib_rs --> n_crates_core_src_model_rs
    n_crates_core_src_lib_rs --> n_crates_core_src_scanner_rs
    n_crates_core_src_scanner_rs --> n_crates_core_src_model_rs
    n_crates_exporter_src_architecture_rs --> n_crates_core_src_lib_rs
    n_crates_exporter_src_architecture_rs --> n_crates_exporter_src_util_rs
    n_crates_exporter_src_focused_context_rs --> n_crates_core_src_lib_rs
    n_crates_exporter_src_focused_context_rs --> n_crates_exporter_src_util_rs
    n_crates_exporter_src_knowledge_pack_rs --> n_crates_core_src_lib_rs
    n_crates_exporter_src_knowledge_pack_rs --> n_crates_exporter_src_util_rs
    n_crates_exporter_src_lib_rs --> n_crates_exporter_src_architecture_rs
    n_crates_exporter_src_lib_rs --> n_crates_exporter_src_focused_context_rs
    n_crates_exporter_src_lib_rs --> n_crates_exporter_src_knowledge_pack_rs
    n_crates_exporter_src_lib_rs --> n_crates_exporter_src_util_rs
    n_crates_exporter_src_util_rs --> n_crates_core_src_lib_rs
```

## Module Reference

| Module | Files | Lines | Symbols | Exports | Outbound Module Deps |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `apps/desktop` | 8 | 1645 | 44 | 32 | `crates/analyzer-rust`, `crates/analyzer-ts`, `crates/core`, `crates/exporter` |
| `crates/analyzer-rust` | 2 | 1137 | 38 | 3 | `crates/core` |
| `crates/analyzer-ts` | 1 | 1364 | 35 | 1 | `crates/core` |
| `crates/cli` | 1 | 323 | 6 | 0 | `crates/analyzer-rust`, `crates/analyzer-ts`, `crates/core`, `crates/exporter` |
| `crates/core` | 4 | 706 | 30 | 48 | — |
| `crates/exporter` | 5 | 1273 | 28 | 23 | `crates/core` |

