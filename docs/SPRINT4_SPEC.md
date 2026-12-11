# RepoBlueprint Sprint 4 Specification (Deterministic Code-Only Understanding)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: Milestone 4 (Deterministic Code-Only Edition)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & UI Contract

This specification defines **Milestone 4** of **RepoBlueprint**: a **100% deterministic, zero-AI, code-only analyzer** that scans strictly supported source code files, studies their real AST symbols, doc comments, code behavior, and import connections, and renders plain-English explanations inside `apps/web`.

---

## 1. Core Boundaries

1. **100% Deterministic & Zero AI / Zero HTTP**:
   - Zero `reqwest`, `tokio`, LLM APIs, or network calls anywhere in the workspace.
   - `crates/rb-ai` remains an unused stub (`AiProvider` trait only).
2. **Strict Code-Only Allowlist (`scanner.rs` & `rb-core`)**:
   - Only real supported source code extensions are scanned and indexed: `.py`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts`, `.rs`.
   - All non-code files (`.md`, `.txt`, `.rst`, `.json`, `.toml`, `.yaml`, `.yml`, `.lock`, `.css`, `.html`, assets, etc.) are completely skipped at scan time and never read, hashed, or stored in `RepoInventory` or `graph.json`.

---

## 2. Plain-English Explanation Data Model (`rb-core`)

`AnalysisOutput` and `GraphOutput` include:

- **`project_summary: Option<ProjectSummary>`**:
  - `overview: String` — Plain-English summary derived purely from scanned code languages, file counts, and verified edges.
  - `entry_points: Vec<SummaryFileItem>` — Detected entry-point files (`main.rs`, `index.ts`, `App.tsx`, `main.py`, etc.) with a 1-line description of what each starts.
  - `core_files: Vec<SummaryFileItem>` — Most-imported code files with a 1-line explanation of their role.
- **`explanations: BTreeMap<String, FileExplanation>`**:
  - `file_path: String`
  - `role: FileRole` — `"Entry Point"`, `"Core Pipeline"`, `"Data Models"`, `"UI Component"`, `"Output Generator"`, `"Test Suite"`
  - `summary: String` — 1–2 plain-English sentences derived from doc comments, code behavior, symbols, and imports
  - `how_it_works: Vec<String>` — 2–4 plain-English bullets describing what the file processes and connects to
  - `edit_impact: String` — Plain-English "Before You Edit" warning from incoming edges
  - `symbol_summaries: Vec<SymbolExplanation>` — `{ name, kind, start_line, end_line, summary }`
- **`file_hashes: BTreeMap<String, String>`** (on `GraphOutput`):
  - Maps canonical relative code file path to its `blake3` digest.

---

## 3. Web Viewer (`apps/web`)

- Removes the `Other` filter/badge (100% real code files only) and removes all AI UI/network calls.
- Top-bar **Project Guide** button opens the repo-wide overview (*What This Codebase Does*, *Entry Points*, *Core Files*) with click-to-focus.
- `InspectorPanel.tsx` displays **Plain-English Guide** always visible at the top and **Technical Specs** collapsed by default at the bottom.
