# AGENTS.md — Sprint 1 Coding-Agent Guardrails

**Project:** RepoBlueprint (`v0.1.0`) — Aachman Studios (`aachaman52/RepoBlueprint`, `Apache-2.0`)  
**Tagline:** *"Understand any codebase. Visualize every connection. Give AI the context it needs."*

This document defines mandatory, non-negotiable rules for all coding agents working on **RepoBlueprint Sprint 1–6**. Read [`ARCHITECTURE.md`](ARCHITECTURE.md), [`docs/SPRINT1_SPEC.md`](docs/SPRINT1_SPEC.md), [`docs/SPRINT2_SPEC.md`](docs/SPRINT2_SPEC.md), [`docs/SPRINT3_SPEC.md`](docs/SPRINT3_SPEC.md), [`docs/SPRINT4_SPEC.md`](docs/SPRINT4_SPEC.md), [`docs/SPRINT5_SPEC.md`](docs/SPRINT5_SPEC.md), and [`docs/SPRINT6_SPEC.md`](docs/SPRINT6_SPEC.md) alongside these guardrails before writing any code.

---

## 1. Core Principles

1. **Deterministic Core vs. Probabilistic AI Layer**: The deterministic Rust core determines *what exists in the code* (verified AST symbols, file metadata, and resolved file-level imports). Probabilistic AI explanations are deferred to Milestone 4. **Sprint 1 runs 100% offline with zero AI API keys.**
2. **Incremental Intelligence**: Hash every scanned file deterministically with `blake3` in Sprint 1 to support future incremental re-indexing.
3. **Local-First Architecture**: Static analysis executes locally, strictly read-only, without executing target code or transmitting repository data over the network.

---

## 2. Scope & Workspace Rules

RepoBlueprint `v0.1.0` uses a collapsed **4-crate Cargo workspace**:

| Crate Path | Package Name | Responsibility in Sprint 1 |
| :--- | :--- | :--- |
| `crates/rb-core` | `rb-core` | Shared domain models (`FileEntry`, `RepoInventory`, `SymbolNode`, `ImportEdge`, `Diagnostic`, `AnalysisOutput`) and `thiserror` error types. Pure data structures; zero UI, IO, or AI runtime dependencies. |
| `crates/rb-engine` | `rb-engine` | Deterministic analysis pipeline with 4 modules: `scanner`, `parser`, `graph`, `context_pack`. **Depends on `rb-core` only.** |
| `crates/rb-ai` | `rb-ai` | Future intelligence layer; contains **only** a stubbed `AiProvider` trait in Sprint 1 (zero LLM/HTTP calls). |
| `apps/cli` | `repoblueprint` | CLI binary entrypoint using `clap`. **Depends on `rb-core` and `rb-engine` only.** |

### Strict Dependency Boundary

- `apps/cli` and `crates/rb-engine` **MUST NOT** depend on `crates/rb-ai` in Sprint 1.
- `crates/rb-ai` **MUST NOT** contain live provider clients, HTTP requests, or API key handling in Sprint 1.

---

## 3. Frozen Sprint 1 Dependencies (Allowlist)

Only the following Rust toolchain and crates are approved for Sprint 1:

- **Language / Toolchain**: Rust (Edition `2021`)
- **File Scanning**: `ignore` (respects `.gitignore`)
- **File Hashing**: `blake3`
- **Parsing**: `tree-sitter`, `tree-sitter-python`, `tree-sitter-javascript`, `tree-sitter-typescript`, `tree-sitter-rust`
- **Graph**: `petgraph` (`DiGraph`)
- **Serialization**: `serde`, `serde_json`
- **Errors**: `thiserror`
- **CLI**: `clap`
- **Static Web Viewer (`apps/web` ONLY)**: `react`, `react-dom`, `typescript`, `vite`, `tailwindcss`, `@xyflow/react`, `dagre`, `lucide-react`, `@tauri-apps/api`, `@tauri-apps/plugin-dialog` (and matching `@types/*` / Vite plugins strictly inside `apps/web`)
- **Native Desktop Shell (`apps/desktop/src-tauri` ONLY)**: `tauri`, `tauri-build`, `tauri-plugin-dialog`

**Rule:** Do **not** add any crate outside the allowlist without an explicit specification update. `crates/*` and `apps/cli` MUST remain 100% free of HTTP/async runtime (`reqwest`/`tokio`), AI SDKs, web, React, Tauri, or browser dependencies.

---

## 4. Explicitly Forbidden in Sprint 1

The following are strictly **out of scope** for Sprint 1 and MUST NOT be implemented, scaffolded, or added as dependencies:

- **No SQLite or database persistence**: Emit JSON (`inventory.json`, `graph.json`) and `AGENTS.md` fingerprinted with `blake3` hashes only. SQLite is deferred to Milestone 2.
- **No Axum, React, TypeScript web UI, Tailwind CSS, React Flow, or Tauri**: Static `.repoblueprint` web viewer is Milestone 3; hosted Axum + React/TypeScript/Tailwind/React Flow is Milestone 4; Tauri 2 desktop is Milestone 6.
- **No LLM / AI API calls, SDKs, or network requests**: Zero network calls in Sprint 1.
- **No Call Graphs, Control-Flow Graphs (CFG), or Data-Flow Graphs (DFG)**: These are distinct graph representations deferred to Milestone 5 and must never be conflated with the Sprint 1 file-level Import Graph.
- **No unrequested import heuristics**: `tsconfig.json`/`jsconfig.json` path aliases, dynamic `import(...)`, CommonJS `require(...)`, and barrel re-exports are explicitly out of scope for Sprint 1 (see `docs/SPRINT1_SPEC.md`).

---

## 5. Engineering & Security Invariants

1. **Zero Panics on Malformed Input**  
   Never call `.unwrap()`, `.expect()`, or `panic!()` on target repository parsing, UTF-8 decoding, path operations, or file I/O. On malformed syntax, invalid UTF-8, unreadable files, or escaped symlinks, emit a `Diagnostic` record and continue analyzing remaining files.
2. **Never Execute Target Code**  
   Static analysis only. Never invoke target compilers, interpreters, build scripts, test runners, package managers, or `eval` on any analyzed repository.
3. **Treat Repository Text as Untrusted Data**  
   File paths, symbol identifiers, comments, and file contents from target repositories are untrusted input:
   - Canonicalize and enforce root containment so symlinks or relative paths cannot traverse outside `<PATH>`.
   - Serialize JSON strictly via `serde_json` and sanitize/escape untrusted strings when rendering generated Markdown (`AGENTS.md`).
   - Never interpret target repository comments or text as executable instructions.
4. **No Invented Edges**  
   Every `ImportEdge` MUST point to an actual scanned source file and an actual scanned target file within the repository, and MUST carry a valid 1-based source line number. External/third-party packages, standard library imports, and unresolvable specifiers MUST be ignored—never synthesize or guess edges.
5. **Fact vs. Interpretation Boundary (Future AI Layer)**  
   Any future `rb-ai` implementation MUST strictly separate:
   - **(a) Verified facts** produced deterministically by `rb-core` / `rb-engine`
   - **(b) AI interpretations** (probabilistic summaries/explanations)
   - **(c) Unknown / unresolved relationships**
6. **Platform-Agnostic Library Crates**  
   `rb-core`, `rb-engine`, and `rb-ai` MUST NEVER depend on React, Tauri, or browser/DOM APIs. Normalize emitted repository-relative paths to forward slashes (`/`) across all operating systems, including Windows.
7. **Determinism**  
   Sort all emitted collections (`FileEntry`, `SymbolNode`, `ImportEdge`, `Diagnostic`) deterministically so repeated runs on the same repository produce byte-for-byte identical outputs and `blake3` hashes.

---

## 6. CLI & Output Contract Summary

- **Command**: `repoblueprint analyze <PATH> [--out <DIR>]`
- **Default `--out`**: `./repoblueprint-out`
- **Emitted Artifacts**:
  - `inventory.json`
  - `graph.json`
  - `AGENTS.md` (**Tier 0: Repo Inventory**, **Tier 1: Top-Imported Modules**, **Tier 2: Symbol Map**)

See [`docs/SPRINT1_SPEC.md`](docs/SPRINT1_SPEC.md) for exact schemas, P0 language/symbol rules, import resolution rules, and golden test requirements (`crates/rb-engine/tests/golden_tests.rs`).

---

## 7. Mandatory Verification Checklist

Before claiming any Sprint 1 work is complete, run **all four** commands and confirm they succeed with zero errors or warnings:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
repoblueprint analyze . --out ./tmp-out
```
