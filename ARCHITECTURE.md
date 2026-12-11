# RepoBlueprint Architecture

> **"Understand any codebase. Visualize every connection. Give AI the context it needs."**

- **Project**: `RepoBlueprint` (`v0.1.0` proposed)
- **Organization**: `Aachman Studios`
- **Repository**: `aachaman52/RepoBlueprint`
- **License**: `Apache-2.0`

This document describes the system architecture, workspace layout, technology roadmap, deterministic pipeline, and security boundaries of **RepoBlueprint**, clearly separating **Sprint 1 (`v0.1.0`) implemented scope** from **later milestones (Milestones 2–6)**.

---

## 1. Core Engineering Principles

1. **Deterministic Core vs. Probabilistic AI Layer**: The deterministic Rust core determines *what exists in the code* (file inventory, syntactic AST symbols, resolved file-level imports). A probabilistic AI layer (deferred to Milestone 4) explains *what it means*. Sprint 1 executes 100% offline with zero AI API keys and zero LLM calls.
2. **Incremental Intelligence**: Content hashing via `blake3` provides deterministic file fingerprinting in Sprint 1 and serves as the stable cache key for incremental re-indexing in Milestone 2+.
3. **Local-First Architecture**: Static analysis executes locally, strictly read-only, without executing target repository code or transmitting source code to external services in Sprint 1.

---

## 2. Four Major Product Layers

RepoBlueprint is organized into four distinct architectural layers so that deterministic analysis remains pure, testable, and decoupled from UI, storage, and AI providers:

| Layer | Responsibility | Sprint 1 (`v0.1.0`) Status | Future Milestones (M2–M6) |
| :--- | :--- | :--- | :--- |
| **1. Analysis Engine** | Deterministic file discovery, `blake3` hashing, syntactic Tree-sitter parsing, top-level symbol extraction, import resolution, and graph construction (`rb-engine` + `rb-core`). | **Active (Core Focus)** — P0 languages (Python, JavaScript, TypeScript), top-level symbols, file-level import `DiGraph`. | M2: Incremental indexing + P1–P3 languages.<br>M5: Call Graph, CFG, DFG extractors. |
| **2. Intelligence Layer** | Probabilistic AI explanations, architectural summaries, Q&A, and semantic enrichment (`rb-ai`). | **Stubbed Only** — `AiProvider` trait stub in `crates/rb-ai`; not wired into `rb-engine` or `apps/cli`. | M4: Active `AiProvider` implementations with strict fact-vs-interpretation separation. |
| **3. Visualization Layer** | Interactive codebase diagrams and multi-mode graph exploration. | **Out of Scope** — No UI or viewer in Sprint 1; emits structured `inventory.json` and `graph.json`. | M3: Static interactive web viewer for `.repoblueprint` bundles.<br>M4–M5: React + TypeScript + Tailwind CSS + React Flow supporting 5 distinct graph modes. |
| **4. Delivery Layer** | User-facing interfaces and automation surfaces (`apps/cli`, HTTP API, desktop app, CI/IDE). | **Active (CLI)** — `repoblueprint analyze <PATH> [--out <DIR>]` emitting JSON + 3-tier `AGENTS.md`. | M4: Hosted Axum HTTP service.<br>M6: Tauri 2 desktop app, IDE/MCP/CI integrations. |

---

## 3. High-Level System Architecture

RepoBlueprint processes a local codebase through a strictly one-way deterministic pipeline into a shared knowledge model (`rb-core::AnalysisOutput`), which then feeds downstream consumers:

```text
+-------------------------------------------------------------------------+
|                              INPUT SOURCES                              |
|  Local Repository Directory (<PATH>)  +  .gitignore / Ignore Rules      |
+-------------------------------------------------------------------------+
                                     |
                                     v  (Read-only scan; zero code execution)
+-------------------------------------------------------------------------+
|                    REPOBLUEPRINT RUST CORE (rb-engine)                  |
|                                                                         |
|   [1. scanner] ---> [2. parser] ---> [3. Extract] ---> [4. graph]       |
|   ignore + blake3   tree-sitter      P0 top-level      petgraph DiGraph |
|   (file discovery)  (syntax CST)     symbols/imports   (file edges)     |
|                                                            |            |
|                                                            v            |
|                                                   [5. context_pack]     |
+-------------------------------------------------------------------------+
                                     |
                                     v
+-------------------------------------------------------------------------+
|               SHARED PROJECT KNOWLEDGE MODEL (rb-core)                  |
|  AnalysisOutput { RepoInventory, Vec<SymbolNode>, Vec<ImportEdge>,      |
|                   Vec<Diagnostic> }                                     |
+-------------------------------------------------------------------------+
          |                                                 |
          v  (Sprint 1: Active)                             v  (Future Milestones)
+-----------------------------------+   +---------------------------------+
|      SPRINT 1 DELIVERY (CLI)      |   |    FUTURE SURFACES & LAYERS     |
|  apps/cli (`repoblueprint`)       |   |  - M2: SQLite incremental cache |
|   - inventory.json                |   |  - M3: Static .repoblueprint    |
|   - graph.json                    |   |        bundle web viewer        |
|   - AGENTS.md (3-tier pack)       |   |  - M4: rb-ai (AiProvider) +     |
|                                   |   |        Axum + React/Flow UI     |
|  (100% offline, zero AI/DB/UI)    |   |  - M5: Call / CFG / DFG modes   |
|                                   |   |  - M6: Tauri 2 desktop + IDE/CI |
+-----------------------------------+   +---------------------------------+
```

---

## 4. Cargo Workspace Tree (4-Crate `v0.1.0` Adjustment)

### Critical Engineering Adjustment: 14 Crates Collapsed to 4

An early architectural draft envisioned 14 granular crates. For `v0.1.0`, the workspace is deliberately collapsed to **4 Cargo workspace members** to eliminate premature abstraction overhead, simplify compilation, and keep boundaries crisp while preserving clean module separation inside `rb-engine`:

```text
RepoBlueprint/
├── Cargo.toml                  # Workspace manifest (Rust Edition 2021)
├── README.md                   # Project overview & quickstart
├── AGENTS.md                   # Coding-agent guardrails & verification checklist
├── ARCHITECTURE.md             # System architecture (this document)
├── docs/
│   └── SPRINT1_SPEC.md         # Exact Sprint 1 engineering & test specification
├── crates/
│   ├── rb-core/                # Shared domain models & typed errors (pure data)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── lib.rs          # FileEntry, RepoInventory, SymbolNode,
│   │                           # ImportEdge, Diagnostic, AnalysisOutput
│   ├── rb-engine/              # Deterministic static analysis pipeline
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── scanner.rs      # Step 1: Directory walk (.gitignore) + blake3 hash
│   │   │   ├── parser.rs       # Steps 2-3: Tree-sitter CST parse & extraction
│   │   │   ├── graph.rs        # Step 4: Relative/module import resolution + DiGraph
│   │   │   └── context_pack.rs # Step 5: Deterministic 3-tier AGENTS.md formatter
│   │   └── tests/
│   │       └── golden_tests.rs # Python, TS/JS, malformed recovery, determinism
│   └── rb-ai/                  # Future probabilistic intelligence layer (stubbed)
│       ├── Cargo.toml
│       └── src/
│           └── lib.rs          # AiProvider trait stub only (zero LLM/HTTP calls)
└── apps/
    └── cli/                    # `repoblueprint` CLI binary (clap)
        ├── Cargo.toml
        └── src/
            └── main.rs         # `repoblueprint analyze <PATH> [--out <DIR>]`
```

### Workspace Dependency Graph & Isolation Rules

```text
  apps/cli (repoblueprint)
      ├──▶ crates/rb-engine
      │        └──▶ crates/rb-core
      └──▶ crates/rb-core

  crates/rb-ai (stubbed AiProvider trait; unreferenced in Sprint 1)
      └──▶ crates/rb-core
```

**Strict Sprint 1 Dependency Invariants**:
- `crates/rb-core` has zero UI, IO, network, or AI runtime dependencies (`serde`, `thiserror` only).
- `crates/rb-engine` depends **only** on `rb-core` within the workspace. It **MUST NOT** depend on `rb-ai`.
- `apps/cli` depends **only** on `rb-core` and `rb-engine` within the workspace. It **MUST NOT** depend on `rb-ai` in Sprint 1.
- All library crates (`rb-core`, `rb-engine`, `rb-ai`) are strictly platform-agnostic and must never depend on React, Tauri, or browser/DOM APIs.

---

## 5. `rb-core` Domain Model Overview

`crates/rb-core` defines the canonical Knowledge Model shared across all layers (see `docs/SPRINT1_SPEC.md` for exact field contracts and sort keys):

| Model | Role |
| :--- | :--- |
| `FileEntry` | Scanned repository file record: canonical POSIX relative path, detected language, byte size, `blake3` content hash. |
| `RepoInventory` | Root metadata, language breakdown, summary counts, sorted `Vec<FileEntry>`, and scan diagnostics. |
| `SymbolNode` | Extracted top-level syntactic definition (function, class, interface) anchored to a `FileEntry` path and 1-based line span. |
| `ImportEdge` | Verified file-to-file import relationship (`source` file, `target` file, 1-based source line number, raw specifier). Never invented for external/unresolved packages. |
| `Diagnostic` | Structured non-fatal warning or error (e.g., syntax parse error, unreadable file, non-UTF-8 content, escaped symlink, size limit exceeded) allowing analysis to continue without panicking. |
| `AnalysisOutput` | Complete deterministic analysis result aggregating `RepoInventory`, sorted `SymbolNode`s, sorted `ImportEdge`s, and sorted `Diagnostic`s. |

---

## 6. Frozen Sprint 1 vs. Later-Milestone Technology Table

Only the **Sprint 1 (Frozen)** column is approved for `v0.1.0`. Adding any unapproved crate requires an explicit specification update.

| Capability | Sprint 1 (`v0.1.0` — Frozen) | Later Milestones (M2–M6 — Deferred) |
| :--- | :--- | :--- |
| **Core Language & Edition** | Rust (Edition `2021`) | Rust (Edition `2021`+) |
| **File Discovery** | `ignore` (respects `.gitignore`) | `ignore` + incremental file watcher / git diff integration (M2) |
| **File Hashing** | `blake3` (per-file content fingerprints) | `blake3` incremental change detection & cache keying (M2) |
| **Parsing** | `tree-sitter`, `tree-sitter-python`, `tree-sitter-javascript`, `tree-sitter-typescript` | Additional P1–P3 `tree-sitter` grammars (Rust, Go, Java, C/C++, C#, etc.) (M2) |
| **Graph Engine** | `petgraph` (`DiGraph`) for file-level import graphs | `petgraph` + specialized Call Graph, CFG, DFG builders (M5) |
| **Serialization & Errors** | `serde`, `serde_json`, `thiserror` | Same core serialization + `.repoblueprint` bundle schema (M3) |
| **Storage / Cache** | Stateless JSON outputs (`inventory.json`, `graph.json`) keyed/fingerprinted with `blake3` hashes | **SQLite** introduced only in M2 when incremental indexing requires persistent state |
| **AI / Intelligence Layer** | `crates/rb-ai` with stubbed `AiProvider` trait only (zero network/LLM calls) | Pluggable LLM providers behind `AiProvider` with strict fact-vs-interpretation boundary (M4) |
| **Visualization** | None (CLI + JSON + `AGENTS.md` only) | M3: **Static interactive web viewer** for `.repoblueprint` bundles<br>M4–M5: **React + TypeScript + Tailwind CSS + React Flow** interactive canvas |
| **Delivery / Packaging** | `clap` (`repoblueprint` CLI binary) | M4: **Axum** hosted HTTP backend<br>M6: **Tauri 2** desktop app + IDE/MCP/CI integrations |

---

## 7. Five-Step Deterministic Pipeline

The Sprint 1 engine executes five deterministic stages in sequence (`Scan -> Parse -> Extract -> Resolve & Graph -> Emit`):

1. **Scan (`rb-engine::scanner`)**:
   - Walks `<PATH>` using `ignore` (honoring `.gitignore`, `.ignore`, and hidden-file rules configured for repo scanning).
   - Canonicalizes paths, verifies symlink containment within `<PATH>`, reads bytes safely, hashes file contents with `blake3`, detects P0 language by file extension, and records any I/O, size, encoding, or symlink issues as `Diagnostic` entries.
   - Outputs a deterministically sorted `RepoInventory`.
2. **Parse (`rb-engine::parser`)**:
   - Feeds each recognized P0 source file (`.py`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts`) into `tree-sitter` with the matching grammar.
   - **Important Syntactic Boundary**: `tree-sitter` provides fast, error-tolerant **syntactic CST/AST parsing, not full compiler semantics or type-checking**. Malformed files never panic; `tree-sitter` error nodes emit a `Diagnostic` while preserving partial recovery where valid.
3. **Extract (`rb-engine::parser`)**:
   - Walks top-level CST nodes to extract Sprint 1 P0 symbol definitions (`SymbolNode`) and raw static import statements (`ImportSite` records with 1-based line numbers).
   - Deep nested scopes, type inference, and runtime/dynamic expressions are intentionally excluded in Sprint 1.
4. **Resolve & Graph (`rb-engine::graph`)**:
   - Resolves extracted import specifiers strictly against the scanned `RepoInventory` using language-specific Sprint 1 resolution rules (Python module/relative imports; JS/TS relative ES imports with deterministic extension fallback).
   - Constructs a `petgraph::DiGraph` of verified file-to-file `ImportEdge`s. External packages and unresolvable imports are ignored (never synthesized).
5. **Emit (`apps/cli` + `rb-engine::context_pack`)**:
   - Assembles the sorted `AnalysisOutput`.
   - Serializes `inventory.json` and `graph.json` via `serde_json` and renders the deterministic 3-tier `AGENTS.md` (`Tier 0: Repo Inventory`, `Tier 1: Top-Imported Modules`, `Tier 2: Symbol Map`) via `context_pack`.

---

## 8. Language Tiers (P0–P3)

| Tier | Languages | Target Milestone | Sprint 1 Scope |
| :--- | :--- | :--- | :--- |
| **P0** | **Python** (`.py`), **JavaScript** (`.js`, `.jsx`, `.mjs`, `.cjs`), **TypeScript** (`.ts`, `.tsx`, `.mts`, `.cts`) | **Milestone 1 (Sprint 1)** | **Implemented**: Top-level symbol extraction + explicit static file-level import resolution. |
| **P1** | Rust, Go, Java | Milestone 2+ | Deferred (discovered in `RepoInventory` only as non-P0 files if present, or unparsed). |
| **P2** | C, C++, C# | Milestone 2+ | Deferred. |
| **P3** | Ruby, PHP, Kotlin, Swift, Shell, SQL, etc. | Milestone 2+ | Deferred. |

---

## 9. Five Distinct Visualization Modes

RepoBlueprint's visualization roadmap (Milestones 3–5) enforces strict separation between five distinct graph representations. **Call Graph, Control-Flow Graph (CFG), and Data-Flow Graph (DFG) are separate program-analysis structures and are NEVER conflated with Sprint 1's file-level Import Graph:**

| Mode | Graph Type | Milestone | Ground Truth & Semantics |
| :--- | :--- | :--- | :--- |
| **1. Dependency / Import Graph** | File-to-file directed graph (`ImportEdge`s) | **Data in M1**; Viewer in M3–M4 | Verified static import statements between scanned repository files (`petgraph::DiGraph`). |
| **2. Module / Architecture Map** | Hierarchical directory / package / crate map | M3–M4 | Aggregated module boundaries and cross-boundary dependency rollups derived from Mode 1 + directory structure. |
| **3. Call Graph** | Symbol-to-symbol invocation graph | **M5 (Deferred)** | Caller -> callee relationships across functions and methods. Requires call-site resolution; not in Sprint 1. |
| **4. Control-Flow Graph (CFG)** | Intra-procedural basic-block graph | **M5 (Deferred)** | Execution paths, branches, loops, and exception edges inside a single function. Distinct from Call/Import graphs. |
| **5. Data-Flow Graph (DFG)** | Variable definition-use propagation graph | **M5 (Deferred)** | Value origin, mutation, and sink propagation across expressions and statements. Distinct from CFG/Call/Import graphs. |

---

## 10. Six-Milestone Roadmap

- **Milestone 1 (Sprint 1 — Frozen Scope)**: Deterministic Rust core & CLI (`rb-core`, `rb-engine`, `rb-ai` stub, `apps/cli`), P0 languages (Python, JavaScript, TypeScript), top-level symbol extraction + file-level import graph (`petgraph::DiGraph`), JSON outputs (`inventory.json`, `graph.json`) fingerprinted with `blake3`, and 3-tier `AGENTS.md`. *No SQLite, no Axum/React/Tauri, no LLM calls, no Call/CFG/DFG graphs.*
- **Milestone 2**: Incremental indexing & persistence (SQLite introduced only when incremental indexing needs it, keyed by `blake3` file hashes) + P1–P3 language expansion.
- **Milestone 3**: Static interactive web viewer for `.repoblueprint` bundles (shipped before introducing a hosted server).
- **Milestone 4**: Hosted web surface & AI intelligence layer — `rb-ai` `AiProvider` implementations (strictly distinguishing verified source facts, AI interpretations, and unknown/unresolved relationships), Axum backend, and React + TypeScript + Tailwind CSS + React Flow frontend.
- **Milestone 5**: Deep program analysis & all 5 distinct visualization modes (Dependency/Import Graph, Module/Architecture Map, Call Graph, Control-Flow Graph, Data-Flow Graph).
- **Milestone 6**: Desktop application via **Tauri 2** plus IDE, MCP, and CI ecosystem integrations.

---

## 11. Security, Privacy & Local-First Controls

1. **Read-Only Analysis & Zero Target Execution**: RepoBlueprint only opens target files for reading. It never invokes target compilers, interpreters (`python`, `node`, `tsc`), build scripts, test runners, or dynamic `eval`.
2. **Untrusted Repository Text**: Target file paths, identifiers, comments, and source contents are treated strictly as untrusted data. Repository text is never interpreted as prompts or instructions, is serialized safely via `serde_json`, and is escaped/sanitized when rendered into `AGENTS.md`.
3. **Path Canonicalization & Symlink Containment**: Every scanned path is canonicalized and verified to remain inside the analyzed repository root `<PATH>`. Symlinks resolving outside `<PATH>` are skipped with a `Diagnostic`.
4. **Bounded Resource Handling & Zero Panics**: Oversized, binary, non-UTF-8, or malformed files emit a `Diagnostic` and never cause panics or abort the whole run.
5. **100% Offline Sprint 1 Operation**: Zero network requests, telemetry, or external API keys exist in Sprint 1.
6. **Future Milestone 4 AI Controls (`rb-ai`)**:
   - **Fact vs. Interpretation Separation**: All AI outputs must explicitly separate (a) verified deterministic facts from `rb-core`/`rb-engine`, (b) probabilistic AI interpretations, and (c) unknown or unresolved relationships.
   - **Opt-In & Redaction Boundaries**: External LLM transmission in Milestone 4+ will require explicit user opt-in and secret/path redaction filters before any snippet leaves the local machine.
