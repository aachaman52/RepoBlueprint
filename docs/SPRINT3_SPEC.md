# RepoBlueprint Sprint 3 Specification (`apps/web` Static Bundle Viewer)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: Milestone 3 (Sprint 3)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & UI Contract

This specification defines the **Static Interactive Web Viewer (`apps/web`)**, enabling local-first visual exploration of RepoBlueprint `graph.json` bundles directly in the browser with **zero backend server**.

---

## 1. Scope & Architecture Boundaries

### In Scope (`apps/web`)
- Client-side Vite + React + TypeScript + Tailwind CSS + React Flow (`@xyflow/react`) + `dagre` + `lucide-react` single-page application.
- Zero backend: reads `/sample-graph.json` (preloaded RepoBlueprint self-analysis bundle) or any user-dropped/selected `graph.json` strictly via browser `File` / `fetch` APIs.
- Validates incoming JSON against the `GraphOutput` contract (`node_count`, `edge_count`, `nodes`, `symbols`, `edges`, `diagnostics`) and renders an inline error banner on invalid JSON.
- Two verified view modes derived solely from `graph.json`:
  1. **File Dependency Graph**: Every file node displays filename, directory subtitle, inferred language badge (`Rust`, `Python`, `TypeScript`, `JavaScript`, `Other`), symbol count, and incoming/outgoing import counts; directed edges represent verified `ImportEdge`s.
  2. **Module / Directory Rollup**: Groups files by parent directory/crate and renders aggregated cross-directory edges with counts.
- Interactive exploration controls:
  - Deterministic hierarchical `dagre` layout with **Reset Layout**, zoom, pan, minimap, and fit-view controls.
  - Clicking a node highlights direct incoming/outgoing connections and dims unrelated nodes/edges.
  - Top bar instant search (matching file paths or symbol names and focusing the matching node), language filter toggles, and a **Diagnostics** badge/popover.
  - Right-hand **File Inspector Panel** displaying canonical POSIX path, language, incoming/outgoing counts, sorted `SymbolNode` list (`L{start}–L{end}`), and clickable outgoing imports (with raw specifier + line number) and incoming dependents.

### Explicitly Out of Scope (Forbidden in Sprint 3)
- **No Axum HTTP server, SQLite database, or Tauri 2 desktop wrapper**.
- **No network API calls, LLM/AI calls, or telemetry**.
- **No fabricated Call Graphs, Control-Flow Graphs (CFG), or Data-Flow Graphs (DFG)**.
- **No web/UI dependencies in `crates/*` or `apps/cli`** — Rust crates remain strictly platform-agnostic.

---

## 2. `apps/web` Approved Dependency Allowlist

Strictly scoped to `apps/web/package.json`:
- Runtime: `react`, `react-dom`, `@xyflow/react`, `dagre`, `lucide-react`
- Tooling / Build: `typescript`, `vite`, `@vitejs/plugin-react`, `tailwindcss`, `@tailwindcss/vite` (or `postcss` + `autoprefixer`), `@types/react`, `@types/react-dom`, `@types/dagre`

---

## 3. Verification Checklist

1. `cargo fmt --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo run --bin repoblueprint -- analyze . --out ./tmp-out` (0 diagnostics), then delete `./tmp-out`
5. Inside `apps/web`: `npm install`, `npx tsc --noEmit`, and `npm run build`
