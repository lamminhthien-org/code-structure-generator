<div align="center">

<img src="apps/desktop/src-tauri/icons/icon.png" alt="Code Structure Generator Logo" width="128" height="128" />

# Code Structure Generator (CSG)

**A blazing-fast, deterministic code structure mapper built with Rust, Oxc, Syn & Tauri v2**

[![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![TypeScript / JS](https://img.shields.io/badge/TS%20%2F%20JS-Oxc%20Engine-3178C6?style=flat-square&logo=typescript&logoColor=white)](https://oxc.rs/)
[![macOS](https://img.shields.io/badge/macOS-Apple%20Silicon%20%26%20Intel-000000?style=flat-square&logo=apple&logoColor=white)](https://www.apple.com/macos/)
[![Windows](https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=windows&logoColor=white)](https://www.microsoft.com/windows)
[![Linux](https://img.shields.io/badge/Linux-FCC624?style=flat-square&logo=linux&logoColor=black)](https://www.kernel.org/)

*Map every file, dependency, import, export, and function reference across TypeScript, JavaScript, and Rust codebases — with zero AI required — to generate AI Agent Knowledge Packs and human-readable architecture docs.*

<br />

![Code Structure Generator — File Dependency Graph & VS Code-style Explorer](docs/screenshots/file-graph.png)

</div>

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/file-graph.png" alt="File Dependency Graph with VS Code-style File Tree Explorer" />
      <br />
      <sub><b>File Dependency Graph, Visibility Toggles & VS Code-style File Tree</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/symbol-graph.png" alt="Symbol Reference Graph (Functions, Constants, Variables)" />
      <br />
      <sub><b>Symbol Reference Graph (Symbols | Files Toggle, AI Doc Pinning)</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/inspector.png" alt="File Inspector and Impact Analysis" />
      <br />
      <sub><b>File Inspector, Symbols & N-Hop Impact Analysis</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/dependencies.png" alt="Dependencies, Hubs and Entry Points" />
      <br />
      <sub><b>High-Impact Hubs, Entry Points & Dependency Edges</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/knowledge-pack.png" alt="AI Knowledge Pack and Focused Context" />
      <br />
      <sub><b>AI Agent Knowledge Pack (File & Symbol Hubs) & Focused Context</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/architecture.png" alt="Architecture Docs with Mermaid Diagrams" />
      <br />
      <sub><b>Human-Readable Architecture Docs (File & Symbol Reference Mermaid Diagrams)</b></sub>
    </td>
  </tr>
</table>

---

## Why Deterministic Static Analysis?

Instead of burning tokens having an LLM grep through hundreds of files, **Code Structure Generator** parses your codebase natively in Rust in milliseconds and outputs structured, zero-hallucination context for both AI coding agents and human engineers:

- **Zero AI / Zero Node.js runtime needed**: Pure native Rust using **Oxc** (`oxc_parser`, `oxc_semantic`, `oxc_resolver`) for TypeScript/JavaScript and **`syn` + `toml`** for Rust.
- **Full Dependency & Reference Graph**: Uses `ignore` (ripgrep `.gitignore`-aware walker), `rayon` (multi-core parallel parsing), and `petgraph` (Tarjan SCC circular dependency detection, hub scoring, entry points, and N-hop blast-radius impact analysis).
- **AI Agent Knowledge Pack**: Exports a progressive-disclosure knowledge directory (`INDEX.md`, sharded `modules/<module>.md`, and `graph.json`) so agents like Claude Code, Cursor, Codex, or Antigravity know *exactly* where every export, signature, caller, and high-risk hub lives.
- **Human-Readable Documentation**: Generates `ARCHITECTURE.md` with sanitized **Mermaid** (`flowchart LR`) dependency diagrams, module tables, and cycle warnings.
- **Dual Interface**: Ships as both a fast scriptable CLI (`csg`) and a cross-platform **Tauri v2** desktop app.

---

## Workspace Architecture

```text
code-structure-generator/
├── build.sh                     # Cross-platform auto-detect build script (macOS / Windows / Linux)
├── crates/
│   ├── core/                    # Canonical IR, .gitignore scanner (ignore), graph engine (petgraph)
│   ├── analyzer-ts/             # TS/TSX/JS/JSX analyzer (oxc_parser + oxc_semantic + oxc_resolver)
│   ├── analyzer-rust/           # Rust analyzer (syn + Cargo.toml/mod-tree + use/pub/call resolution)
│   ├── exporter/                # AI Knowledge Pack, focused N-hop context, Architecture Docs (Mermaid)
│   └── cli/                     # Fast `csg` CLI binary (clap + rayon)
├── apps/
│   └── desktop/                 # Cross-platform Tauri v2 desktop app (React + TypeScript + Vite)
│       ├── src/                 # Inspector, Dependencies & Hubs, AI Knowledge Pack, Architecture Docs
│       └── src-tauri/           # Tauri v2 Rust backend calling workspace crates directly
└── docs/
    └── screenshots/             # Desktop UI screenshots
```

---

## Quick Start

### 1. Auto-Build (`./build.sh`)

`build.sh` automatically detects your host OS and CPU architecture (**macOS Apple Silicon `arm64`**, **macOS Intel `x86_64`**, **Windows `x86_64` / `arm64`**, or **Linux `x86_64` / `arm64`**), ensures the Rust target is installed, and builds both the `csg` CLI binary and the Tauri v2 desktop bundle:

```bash
# Auto-detect OS & architecture and build CLI + Desktop app (release)
./build.sh

# Build only the CLI binary (`csg`)
./build.sh --cli-only

# Build only the Tauri v2 Desktop app
./build.sh --desktop-only

# Fast debug build
./build.sh --debug
```

#### Explicit Platform / Architecture Overrides

```bash
# macOS
./build.sh --target macos-arm64      # Apple Silicon (aarch64-apple-darwin)
./build.sh --target macos-x86        # Intel Mac (x86_64-apple-darwin)
./build.sh --target macos-universal  # Universal binary (arm64 + x86_64)

# Windows (run via Git Bash / MSYS2 on Windows)
./build.sh --target windows-x86      # x86_64-pc-windows-msvc
./build.sh --target windows-arm64    # aarch64-pc-windows-msvc

# Linux
./build.sh --target linux-x86        # x86_64-unknown-linux-gnu
./build.sh --target linux-arm64      # aarch64-unknown-linux-gnu
```

### 2. Run in Development Mode

```bash
# Run the Tauri v2 desktop app in dev mode
cd apps/desktop
npm install
npm run tauri:dev
```

---

## CLI Usage (`csg`)

```bash
# Scan a repository and print summary metrics (optionally emit full ProjectMap JSON)
cargo run -p csg-cli -- scan /path/to/repo --json map.json

# Generate an AI Agent Knowledge Pack (INDEX.md + modules/*.md + graph.json)
cargo run -p csg-cli -- knowledge /path/to/repo --out .ai-knowledge

# Generate a focused N-hop task context around a specific file or symbol
cargo run -p csg-cli -- context /path/to/repo --target src/article/article.controller.ts --hops 2

# Export human-readable Architecture Docs with Mermaid dependency diagram
cargo run -p csg-cli -- docs /path/to/repo --out ARCHITECTURE.md

# Run N-hop upstream/downstream blast-radius impact analysis
cargo run -p csg-cli -- impact /path/to/repo --target src/user/user.entity.ts --hops 2
```

### AI Knowledge Pack Output Structure

```text
.ai-knowledge/
├── INDEX.md             # Compact master index: entry points, high-impact hubs, cycles, module table
├── graph.json           # Full machine-readable IR for scripts, RAG, or MCP servers
└── modules/
    ├── src-article.md   # Sharded per-module doc: files, exports, signatures, deps, callers/callees
    ├── src-user.md
    └── ...
```

---

## Performance & Verification

Tested against this mixed Rust + TypeScript repository and real-world NestJS applications (`raouf-b-dev/ecommerce-store-api` and `nestjs-realworld-example-app`):

| Repository | Languages | Files | Symbols | Dependency Edges | Cycles Found | Scan Time |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `raouf-b-dev/ecommerce-store-api` | TypeScript / JS | 895 | 4,122 | 3,529 | 7 | **114 ms** |
| `nestjs-realworld-example-app` | TypeScript / JS | 36 | 110 | 72 | 1 | **16–21 ms** |
| `code-structure-generator` (self-scan) | Rust + TypeScript / TSX | 21 | 181 | 101 | 0 | **34 ms** |

### Run Tests

```bash
# Rust workspace unit tests (24 tests across core, analyzer-ts, analyzer-rust, exporter)
cargo test --workspace

# Desktop frontend typecheck & Vite production build
cd apps/desktop && npm run build

# Tauri v2 backend check
cd apps/desktop/src-tauri && cargo check
```

---

## Manual Platform Build Commands (npm)

You can also invoke platform targets directly inside `apps/desktop`:

```bash
cd apps/desktop

# macOS
npm run build:macos:arm64      # aarch64-apple-darwin
npm run build:macos:x86        # x86_64-apple-darwin
npm run build:macos:universal  # universal-apple-darwin
npm run build:macos            # x86 + arm64

# Linux
npm run build:linux:x86        # x86_64-unknown-linux-gnu
npm run build:linux:arm64      # aarch64-unknown-linux-gnu
npm run build:linux            # x86 + arm64

# Windows
npm run build:windows:x86      # x86_64-pc-windows-msvc
npm run build:windows:arm64    # aarch64-pc-windows-msvc
npm run build:windows          # x86 + arm64
```
