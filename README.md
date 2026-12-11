# RepoBlueprint (`v0.1.0`)

**By Aachman Studios** · *Understand any codebase. Visualize every connection. Give AI the context it needs.*

RepoBlueprint is an open-source, local-first codebase intelligence platform powered by a deterministic Rust static analysis engine. It runs **100% offline with zero AI API keys**, turning unfamiliar repositories into interactive architecture graphs, plain-English explanations, and ready-to-paste AI context prompts.

---

## Key Features (`v0.1.0`)

- **Code-Only Static Analysis:** Scans **Rust** (`.rs`), **Python** (`.py`), **TypeScript** (`.ts`, `.tsx`, `.mts`, `.cts`), and **JavaScript** (`.js`, `.jsx`, `.mjs`, `.cjs`) using `tree-sitter` and `ignore` (respecting `.gitignore`), while skipping non-code, minified, and generated artifact directories (`dist`, `build`, `_extracted`, `*.min.js`).
- **Incremental `blake3` Caching:** Hashes every scanned source file with `blake3` and reuses cached parse results for unchanged files.
- **Three Interactive Graph Views:**
  - **Files:** File-level dependency graph built strictly from verified static imports.
  - **Modules:** Directory/crate rollup view aggregating cross-module dependencies.
  - **Calls:** Function-level call graph with a `Connected Only` filter and caller/callee highlighting.
- **Deterministic Plain-English Explainer:** Generates a **Project Guide**, per-file **What This File Does** summaries, **How It Works** flows, and **Before You Edit** blast-radius warnings directly from AST symbols, doc comments, and graph edges—with zero external AI dependencies.
- **Whole-Codebase AI Prompt Pack:** One-click copyable prompts in **Compact**, **Standard**, and **Full** tiers (plus per-file **Copy File Prompt**), and CLI exports for `AI_PROMPT.md` and `AGENTS.md`.
- **Three Delivery Surfaces:**
  - **CLI** (`apps/cli` — `repoblueprint`)
  - **Static Web Viewer** (`apps/web` — React + TypeScript + Tailwind CSS + React Flow)
  - **Native Desktop App** (`apps/desktop` — Tauri 2)

---

## Workspace Layout

```text
repoblueprint/
├── Cargo.toml                  # Workspace root
├── crates/
│   ├── rb-core/                # Shared domain models & typed errors
│   ├── rb-engine/              # Deterministic pipeline (scanner, parser, graph, explainer, context_pack)
│   └── rb-ai/                  # Stubbed AiProvider trait (unused in v0.1.0)
├── apps/
│   ├── cli/                    # `repoblueprint` CLI binary
│   ├── web/                    # Static React + Vite + React Flow viewer
│   └── desktop/                # Tauri 2 native desktop shell
└── docs/                       # Sprint 1–6 specifications
```

---

## Quickstart

### 1. CLI (`repoblueprint`)

```bash
cargo run --bin repoblueprint -- analyze <PATH> --out ./repoblueprint-out
```

Emits `inventory.json`, `graph.json`, `AGENTS.md`, `AI_PROMPT.md`, and `.rb-cache.json`. Pass `--no-cache` to force a full reparse.

### 2. Static Web Viewer (`apps/web`)

```bash
cd apps/web
npm install
npm run dev      # Start local viewer at http://localhost:5173
npm run build    # Build static bundle into apps/web/dist
```

### 3. Native Desktop App (`apps/desktop`)

Build `apps/web` first (or run `npm --prefix apps/web run dev` in a separate terminal), then launch Tauri:

```bash
cargo run --manifest-path apps/desktop/src-tauri/Cargo.toml
```

Click **Open Folder...** in the desktop window to analyze any local repository directly on your machine.

---

## License

Licensed under the [Apache-2.0](LICENSE) License. Copyright © 2026 Aachman Studios.
