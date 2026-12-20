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
