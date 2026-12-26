# Release v0.6.1

## Performance & Responsiveness Improvements
- **Up to 12.9× Faster Large-Repo Scanning & Exporting**:
  - **TypeScript Analyzer (`csg-analyzer-ts`)**: Added per-root thread-safe `oxc_resolver::Resolver` caching shared across Rayon worker threads (eliminating per-file `tsconfig.json` re-reads and filesystem syscall storms) and skipped `TestRuleCollector` AST passes on non-test files.
  - **Rust Analyzer (`csg-analyzer-rust`)**: Added per-root `WorkspaceCache` for workspace crate discovery, module file lookups, directory existence checks, and canonical file IDs, plus reference deduplication in `BodyRefVisitor`.
  - **Knowledge Pack & Architecture Exporter (`csg-exporter`, `csg-cli`)**: Replaced quadratic `O(F × E)` per-file edge scans in `render_module_doc` with a single `O(F + E)` pre-indexed `EdgeIndex`, shared precomputed module grouping and symbol reference summaries across export passes, and switched `graph.json` writing to streaming `BufWriter` (`-31%` peak RSS memory).
- **Non-Blocking Tauri Desktop Backend & IPC State Cache**:
  - Converted all 12 heavy Tauri commands (`scan_project`, `get_impact`, `preview_*`, `export_*`, `save_project_analysis_cmd`, `generate_symbol_ai_doc`, `export_symbol_ai_doc_cmd`) to `async fn` using `tauri::async_runtime::spawn_blocking` so the desktop UI never freezes on older/constrained CPUs.
  - Added `ProjectMapState` (`Arc<RwLock<Option<ProjectMap>>>`) in `tauri::State` and updated `tauriApi.ts` to avoid round-tripping the full `ProjectMap` JSON across IPC on every user action.
- **Benchmarking**:
  - Added `scripts/bench_backend.py` to benchmark CLI scanning/exporting and peak RSS across synthetic TypeScript + Rust monorepos (200 to 10,000 files) under constrained thread counts (2, 4, and 10 threads). On 10,000 files (2 threads), full `scan+export` dropped from `6.36s` / `199 MB` to `0.49s` / `138 MB`.

---

# Release v0.6.0

## What's New
- **VS Code-Style File Tree Explorer (`FileTreeSidebar`)**:
  - Replaced the flat file list sidebar with a collapsible, nested folder tree featuring file counts per directory, language badges (`TS`, `TSX`, `JS`, `RS`), live search filtering with auto-expanded matches, and a collapse-all action.
  - Synchronizes the selected file directly with the **Dependency Graph** (both **Files** and **Symbols** modes) and **Inspector** views.
- **Enhanced File Dependency Graph with Visibility Controls**:
  - Upgraded **Files** mode (`FileDependencyGraph`) with an interactive **Imports** / **Referenced By** inspector sidebar, per-file visibility checkboxes, and `All` / `None` section toggles to isolate specific dependency paths.
  - Displays imported symbol names per edge and highlights circular dependencies directly on the graph.
- **Scanner Improvements**:
  - Updated the repository scanner to automatically ignore `.github` directories when scanning projects.
- **Documentation & E2E Benchmarks**:
  - Refreshed all README screenshots using a real-world DDD/Hexagonal NestJS e-commerce API (`raouf-b-dev/ecommerce-store-api`: 895 files, 4,122 symbols, 1,985 business rules, 3,529 edges scanned in 114 ms).

---

# Release v0.5.0

## What's New
- **AI Function Context Document Generator (`Generate AI Doc`)**:
  - Added a dedicated symbol-level AI documentation exporter (`render_symbol_ai_doc` / `export_symbol_ai_doc`) that generates structured Markdown context for one or more symbols across TypeScript/JavaScript and Rust codebases.
  - Automatically extracts relevant file paths, Mermaid `flowchart LR` call & reference flows, doc comments, full signatures with parameter/return tables, callers/callees, linked business rules, referenced data structures (including nested types), and detected environment variables or config constants.
  - Supports optional multi-hop expansion (`include_related_symbols`, `max_hops` 1–2) with automatic symbol deduplication.
- **Symbol Pinning & AI Doc Modal in Desktop UI**:
  - Added multi-symbol pinning (`Pin` button and pinned symbols bar) in the **Dependency Graph** view so you can combine multiple symbols into a single AI context document.
  - Added **Generate AI Doc** modal (`AiDocModal`) with **Preview** / **Raw MD** toggle, related-symbol hop controls, **Copy MD**, and **Export `.md`** backed by Tauri commands (`generate_symbol_ai_doc`, `export_symbol_ai_doc_cmd`).
- **Homebrew Tap Publishing & Updated Demo Screenshots**:
  - Added automated Homebrew tap formula/cask generation (`scripts/generate-homebrew.mjs`) and GitHub Actions publishing workflow (`.github/workflows/homebrew.yml`).
  - Updated README demo screenshots using the public `vercel/commerce` Next.js repository.

---

# Release v0.4.0

## What's New
- **Business Rules & Test Scenarios Extraction (Resolves #1)**:
  - Automatically analyzes test suites to extract human- and AI-readable business rules and test scenarios without polluting the production dependency graph.
  - **TypeScript / JavaScript**: Extracts nested `describe`/`context`/`suite` and `it`/`test`/`specify` scenarios (including `.only`, `.skip`, `.each`), detects the test framework (`vitest`, `jest`, `mocha`, `playwright`, `node:test`, `bun:test`), and lists exercised production symbols.
  - **Rust**: Extracts `#[test]` / `#[tokio::test]` / `#[rstest]` functions from inline `#[cfg(test)] mod tests` and dedicated test files (`tests/*.rs`, `*_test.rs`), humanizing test names and linking exercised symbols.
- **Business Rules Tab in Desktop UI**:
  - Added a dedicated **Business Rules** tab with an interactive searchable Explorer (filter by rule name, suite, test file, or exercised symbol), **Preview** / **Raw MD** modes, **Copy MD**, and **Export `BUSINESS_RULES.md`**.
- **CLI & AI Knowledge Pack Integration**:
  - Added `csg rules <path> [--out <file>]` CLI command to print or export `BUSINESS_RULES.md`.
  - Auto-saved sibling analysis folders (`<project>-code-structure-analyze`) now include `BUSINESS_RULES.md`, and the `/code-structure` AI skill documentation references it.

---

# Release v0.3.0

## What's New
- **Copy Dependency Graph as Markdown Note (`Copy MD`)**:
  - Added a **Copy MD** button to the toolbar in both **Symbols** and **Files** modes of the Dependency Graph view.
  - Copies a ready-to-paste Markdown note containing focused symbol/file metadata, a Mermaid `flowchart LR` diagram of the visible subgraph, and detailed **Referenced By / Uses** (or **Dependents / Dependencies**) lists.
- **Global `/code-structure` AI Agent Skill**:
  - Added `csg skill install` and `csg skill status` CLI commands along with Desktop UI integration to install and manage the `/code-structure` skill in `~/.agents/skills` and `~/.claude/skills`.
- **Auto-Saved Sibling Analysis Output (`<project>-code-structure-analyze`)**:
  - Scanning a project in the Desktop app or via `csg scan` now automatically exports architecture docs and the AI knowledge pack into a sibling `<project>-code-structure-analyze` folder (skippable via `--no-save` in the CLI, with a quick-copy path action in the Desktop UI).

---

# Release v0.2.0

## What's New
- **Lightweight Symbol Reference Graph (`Symbols` | `Files` Mode Toggle)**:
  - Replaced heavy full-project file graph rendering with a focused, ESLint/IDE-style **Symbol Reference Graph** for functions, methods, constants, variables, classes, and types.
  - Added a filterable symbol explorer sidebar (search by name/path, filter by `All` / `Fn` / `Const` / `Var` / `Type`, and toggle `Only symbols with references`).
  - Supports `Both` / `Referenced By` / `Uses` direction filters, `1 hop` / `2 hops` depth, `call` vs `ref` edge styling, double-click re-centering, and an interactive **Files** mode toggle (`FileDependencyGraph`) for focused file-level dependency inspection.
- **Symbol Reference Hubs in Architecture Docs (`ARCHITECTURE.md`)**:
  - Added `Symbol Reference Edges` metric, a **`Symbol Reference Hubs`** table (top 20 referenced symbols), and a **`Symbol Reference Diagram`** (Mermaid `flowchart LR` with `call` / `ref` edges) alongside the existing file/module dependency diagram.
- **High-Impact Hub Symbols in AI Knowledge Pack (`INDEX.md`)**:
  - Added a **`High-Impact Hub Symbols (Functions, Constants, Variables)`** section alongside `High-Impact Hub Files (Edit With Caution)` so AI agents can immediately spot high-fan-in functions, constants, and types before editing.

---

# Release v0.1.0

## What's New
- **Initial Release of Code Structure Generator (CSG)**: Fast, local-first codebase analyzer and dependency graph generator available as both a **Desktop App (Tauri + React)** and a **CLI (`csg`)**.
- **Multi-Language Analysis**:
  - **TypeScript / JavaScript** (`csg-analyzer-ts`): Parses imports, exports, and module dependencies across TS/JS projects.
  - **Rust** (`csg-analyzer-rust`): Parses `mod`, `use`, and crate/module dependency resolution across Rust workspaces.
- **Core Dependency Graph Engine (`csg-core`)**: Parallel repository scanning (respecting `.gitignore`), file/module graph construction with `petgraph`, and cycle/structure metrics.
- **AI-Ready Exporters (`csg-exporter`)**:
  - **Architecture Summary (`ARCHITECTURE.md`)**: High-level module overview and dependency map.
  - **Knowledge Pack (`.ai-knowledge/`)**: Structured markdown/JSON knowledge pack for LLM context.
  - **Focused Context**: Targeted dependency-aware context extraction for specific files or modules.
- **Desktop Application (`apps/desktop`)**: Cross-platform Tauri v2 + React 19 UI to select a repository, run analysis, explore structure, and export artifacts.
- **CLI (`csg`)**: Command-line interface for running analysis and generating exports in terminal or CI pipelines.
