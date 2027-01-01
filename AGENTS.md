# Repository Agent Guidelines

## File Length & Modularity
- Keep source files focused and readable: target **~300–400 lines max per file**.
- Before letting a `.rs`, `.ts`, `.tsx`, `.js`, or `.css` file grow past **400 lines**, split it into cohesive submodules or components:
  - **Rust**: use directory modules (`foo/mod.rs`, `foo/<concern>.rs`) and move large unit test suites into `tests/`.
  - **TypeScript / React**: extract sub-components (e.g., `components/tabs/`), pure helpers/data modules, and shared types.
  - **CSS**: split styles by feature/section under `styles/` and `@import` them from `styles.css` in cascade order.
- Preserve existing public APIs, exports, and behavior when splitting files.

## Verification Before Committing
- Rust crates: `cargo test --workspace`
- Desktop app: `cd apps/desktop && npm run build` (runs `tsc --noEmit && vite build`)
- Confirm the branch is `Main` (capital `M`) before pushing.
