# Code Structure Generator — Architecture & Implementation Plan

A fast, deterministic (no-AI), cross-platform tool built with **Rust + Tauri v2** that maps every file, dependency, import, export, and function reference in **TypeScript, JavaScript, and Rust** codebases—and exports both **AI-optimized context** and **human-readable documentation**.

---

## 1. Rust Ecosystem & Library Selection

Everything runs natively in Rust with zero Node.js runtime dependency:

| Layer | Crate / Tool | Why |
| :--- | :--- | :--- |
| **TS / JS Parsing & Semantics** | `oxc_parser`, `oxc_semantic`, `oxc_ast`, `oxc_span`, `oxc_allocator` | Powers `oxlint` & Rolldown. Fastest Rust JS/TS parser; provides full AST, scope trees, symbol tables, binding/reference tracking, and module records. |
| **TS / JS Module Resolution** | `oxc_resolver` | Full Node ESM/CJS resolution, `package.json` `exports`/`imports`, and `tsconfig.json` `paths` / `extends` / `references` support. |
| **Rust Parsing (Fast Tier)** | `syn` (`full`, `visit`) + `cargo_metadata` / `toml` | Pure Rust, millisecond-speed AST extraction of `mod`, `use`, `pub` / `pub use` exports, functions, structs/traits/impls, and call/path references without compiling the target repo. |
| **Rust Semantics (Optional Deep Tier)** | `rust-analyzer scip` (`scip-rust`) *(Phase 2)* | Optional semantic indexer for exact trait-method dispatch and macro-expanded cross-references when needed. |
| **File Discovery & Parallelism** | `ignore` (ripgrep), `rayon` | `.gitignore`-aware directory walking + multi-core parallel parsing. |
| **Graph Engine** | `petgraph` | Directed file-dependency graph and symbol-reference / call graph (cycle detection, impact/blast-radius analysis, entry points, hub scoring). |
| **Desktop App & CLI** | **Tauri v2** (React + TypeScript + Vite + Tailwind) + `clap` CLI | Cross-platform desktop UI + scriptable CLI sharing the exact same Rust core library. |

---

## 2. Workspace Layout (Cargo Workspace + Tauri v2)

```text
code-structure-generator/
├── Cargo.toml                     # Cargo workspace root
├── crates/
│   ├── core/                      # Canonical IR (ProjectMap, FileNode, Symbol, Import, Export, Reference, Graph)
│   ├── analyzer-ts/               # TypeScript / JavaScript analyzer (oxc_parser + oxc_semantic + oxc_resolver)
│   ├── analyzer-rust/             # Rust analyzer (syn + Cargo.toml/mod-tree + use/pub/call resolution)
│   ├── exporter/                  # AI context (compact repo-map, JSON, XML/MD) & Human docs (Markdown + Mermaid)
│   └── cli/                       # Fast CLI binary (`csg scan`, `csg export`, `csg impact`)
├── apps/
│   └── desktop/                   # Tauri v2 desktop app (React + Vite + Tailwind)
│       ├── src/                   # UI: Workspace picker, File/Symbol tree, Dependency graph, Export preview
│       └── src-tauri/             # Tauri Rust backend calling workspace crates directly
└── PLAN.md
```

---

## 3. Canonical Data Model (`crates/core`)

A language-agnostic Intermediate Representation (IR) shared by all analyzers, exporters, CLI, and Tauri UI:

- **`ProjectMap`**: `root_path`, `scanned_at`, `languages`, `files: Vec<FileNode>`, `file_edges: Vec<DependencyEdge>`, `symbol_edges: Vec<ReferenceEdge>`, `external_deps`, `diagnostics`, `metrics` (cycles, orphan files, top hubs).
- **`FileNode`**: `id`, `rel_path`, `language` (`Ts | Tsx | Js | Jsx | Rust`), `size_bytes`, `line_count`, `imports: Vec<ImportRecord>`, `exports: Vec<ExportRecord>`, `symbols: Vec<SymbolNode>`.
- **`ImportRecord`**: `raw_specifier`, `resolved_file_id` (or external package/crate), `imported_names`, `is_type_only`, `is_dynamic`, `line`.
- **`ExportRecord`**: `name`, `local_name`, `kind` (`Named | Default | ReExport | Wildcard`), `reexport_source`, `line`.
- **`SymbolNode`**: `id`, `name`, `kind` (`Function | Method | Class | Struct | Enum | Trait | Interface | TypeAlias | Const | Module`), `visibility` (`Public | Crate | Private`), `signature`, `span` (`start_line`, `end_line`), `references: Vec<SymbolRef>`.
- **`Graph` (`petgraph`)**:
  - **File Dependency Graph**: who imports whom, circular dependencies, entry points, blast-radius (reverse dependencies).
  - **Symbol Reference / Call Graph**: function/symbol definitions -> call sites & cross-file references.

---

## 4. Output Formats (`crates/exporter`)

1. **AI Agent Knowledge Pack (for other AI agents to work accurately & fast)**:
   Designed for **progressive disclosure** and zero-hallucination navigation by coding agents (Cursor, Claude Code, Antigravity, Codex, etc.):
   - **Master Knowledge Index (`INDEX.md` / `CODEBASE_KNOWLEDGE.md`)**: Compact, token-budgeted overview containing project entry points, workspace/package layout, high-impact hub files ("edit with caution"), circular dependency warnings, and a directory of module docs so an agent knows *where to look first*.
   - **Per-Module Knowledge Docs (`modules/<module>.md`)**: Sharded per crate / package / top-level folder, listing exact file paths, line ranges, public exports, function/type signatures, inbound/outbound file dependencies, and cross-file function references (callers & callees).
   - **Focused Task Context (`csg context --target <file|symbol> --hops 2`)**: Extracts a minimal N-hop subgraph around a target file or symbol (its dependencies, reverse-dependencies, and callers/callees) for targeted agent tasks.
   - **Machine-Readable Graph (`graph.json`)**: Full canonical IR for agent scripts, RAG pipelines, or MCP servers.
2. **Human-Readable Documentation**:
   - **Architecture Overview (`ARCHITECTURE.md`)**: Module summary, entry points, external dependencies, circular dependency warnings, and **Mermaid** dependency diagrams (`flowchart LR`).
   - **Per-Module Reference Docs**: Exports, signatures, and cross-references.

---

## 5. Multi-Agent Execution Plan

Once approved, we will execute in 3 parallelized waves using specialized subagents:

### Wave 1 — Foundation (Sequential / Fast Setup)
- **Agent A (Workspace & Core IR)**: Initialize Cargo workspace, `crates/core` (IR structs, `ignore` file scanner, `petgraph` graph builder, cycle/hub/impact algorithms, unit tests).

### Wave 2 — Analyzers & Exporters (3 Agents in Parallel)
- **Agent B (`crates/analyzer-ts`)**: Implement TS/JS parser, `oxc_semantic` symbol/reference/call extractor, `oxc_resolver` path/tsconfig resolution, and fixture tests.
- **Agent C (`crates/analyzer-rust`)**: Implement Rust `syn` AST extractor (`mod`, `use`, `pub`/`pub use`, functions/structs/traits/impls, call references), Cargo workspace/module-tree resolver, and fixture tests.
- **Agent D (`crates/exporter`)**: Implement the **AI Agent Knowledge Pack** exporter (`INDEX.md` master knowledge doc, sharded `modules/<module>.md` docs, focused N-hop `context` slices, `graph.json`) and Human Docs exporter (`ARCHITECTURE.md` + Mermaid diagrams) with unit tests.

### Wave 3 — CLI & Tauri v2 Desktop App (2 Agents in Parallel)
- **Agent E (`crates/cli`)**: Wire `core` + `analyzer-ts` + `analyzer-rust` + `exporter` into a `clap` CLI (`csg scan`, `csg knowledge`, `csg context --target <file|symbol>`, `csg docs`, `csg impact`) and run end-to-end verification on this repository itself.
- **Agent F (`apps/desktop` — Tauri v2)**: Scaffold Tauri v2 + React + Vite + Tailwind app, expose Tauri commands (`scan_project`, `get_file_details`, `export_knowledge_pack`, `export_context`, `export_docs`), and build the interactive UI (project picker, file/symbol explorer, dependency graph view, and one-click Knowledge Pack / Docs export & preview).

### Wave 4 — Integration & Verification
- Run `cargo test --workspace`, `cargo clippy`, CLI self-scan on `code-structure-generator`, and verify Tauri frontend/backend build (`npm run build` + `cargo check` in `src-tauri`).
