# RepoBlueprint Sprint 1 Specification (`v0.1.0`)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: `v0.1.0` (Sprint 1 / Milestone 1)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & Test Contract

This specification defines the exact, frozen engineering contract for Sprint 1 (`v0.1.0`) of **RepoBlueprint**. Coding agents and reviewers must treat every rule below as normative.

---

## 1. Sprint 1 Scope Summary & Explicit Non-Goals

### In Scope (Sprint 1 / Milestone 1)
- 4-crate Cargo workspace (`crates/rb-core`, `crates/rb-engine`, `crates/rb-ai` stub, `apps/cli`).
- 100% offline, deterministic static analysis CLI: `repoblueprint analyze <PATH> [--out <DIR>]`.
- P0 languages only: **Python**, **JavaScript**, **TypeScript**.
- Extraction of **top-level symbol definitions** (`SymbolNode`) and **explicit static file-level imports** (`ImportEdge` via `petgraph::DiGraph`).
- File fingerprinting via `blake3` and `.gitignore`-aware scanning via `ignore`.
- Emission of `inventory.json`, `graph.json`, and a 3-tier `AGENTS.md` context pack.
- Comprehensive golden tests in `crates/rb-engine/tests/golden_tests.rs`.

### Explicitly Out of Scope (Forbidden in Sprint 1)
- **No SQLite or database persistence** (stateless JSON + `blake3` hashes only; SQLite waits for Milestone 2 incremental indexing).
- **No Axum HTTP server, React, TypeScript web UI, Tailwind CSS, React Flow, or Tauri 2 desktop app** (deferred to Milestones 3–6).
- **No LLM / AI API calls, SDKs, or network requests** (`crates/rb-ai` contains only the stubbed `AiProvider` trait; `apps/cli` and `rb-engine` MUST NOT depend on `rb-ai`).
- **No Call Graphs, Control-Flow Graphs (CFG), or Data-Flow Graphs (DFG)** (deferred to Milestone 5).
- **No P1–P3 languages** (Rust, Go, Java, C/C++, C#, etc. are deferred to Milestone 2+).
- **No semantic type-checking, macro/template evaluation, or target code execution**.

---

## 2. Frozen Sprint 1 Technology & Dependency Allowlist

Only the following toolchain and dependencies are approved for Sprint 1:

| Category | Approved Crate / Tool | Usage |
| :--- | :--- | :--- |
| **Language** | Rust (Edition `2021`) | Workspace-wide toolchain |
| **File Scanning** | `ignore` | `.gitignore`-aware directory traversal |
| **File Hashing** | `blake3` | Deterministic per-file content hashes |
| **Parsing** | `tree-sitter`, `tree-sitter-python`, `tree-sitter-javascript`, `tree-sitter-typescript` | Syntactic CST parsing for P0 languages |
| **Graph** | `petgraph` (`DiGraph`) | File-level directed import graph |
| **Serialization** | `serde`, `serde_json` | Deterministic JSON serialization |
| **Errors** | `thiserror` | Typed workspace/library error definitions |
| **CLI** | `clap` | CLI argument parsing in `apps/cli` |

Do not add any unapproved dependencies without an explicit spec update.

---

## 3. CLI Contract (`repoblueprint`)

### 3.1 Command Signature

```text
repoblueprint analyze <PATH> [--out <DIR>]
```

- **`<PATH>`** (required positional argument): Path to the local repository root directory to analyze.
- **`--out <DIR>`** (optional flag): Output directory for generated artifacts.
  - **Default**: `./repoblueprint-out`

### 3.2 Behavior & Exit Codes

| Exit Code | Condition |
| :--- | :--- |
| `0` | Analysis completed and all output artifacts (`inventory.json`, `graph.json`, `AGENTS.md`) were written to `<DIR>`. Note: Non-fatal file/parse `Diagnostic` entries inside target files **still exit `0`**. |
| Non-zero | Invalid CLI arguments, nonexistent or unreadable `<PATH>`, `<PATH>` is not a directory, or failure to create/write to `<DIR>`. |

### 3.3 Emitted Artifacts in `<DIR>`

Running `repoblueprint analyze <PATH> [--out <DIR>]` MUST create `<DIR>` (if absent) and write exactly these three files:

1. **`inventory.json`**:
   - Serialized `RepoInventory` (via `serde_json::to_string_pretty` for deterministic, readable output).
   - Contains root metadata, language summary counts, deterministically sorted `FileEntry` records (relative POSIX path, language, byte size, `blake3` hex digest), and sorted scan `Diagnostic`s.
2. **`graph.json`**:
   - Serialized graph output derived from `petgraph::DiGraph` and `AnalysisOutput`.
   - Contains deterministically sorted `SymbolNode`s, deterministically sorted `ImportEdge`s, node/edge summary counts, and parse/resolution `Diagnostic`s.
3. **`AGENTS.md`**:
   - Deterministic 3-tier repository context pack formatted as valid Markdown:
     - **Tier 0: Repo Inventory** — Root summary, total scanned files, language breakdown counts, total symbols, total verified import edges, and diagnostic count.
     - **Tier 1: Top-Imported Modules** — Repository files ranked deterministically by **in-degree descending** (total incoming verified `ImportEdge` count in `petgraph::DiGraph`, where distinct import statements in the same source file remain separate `ImportEdge`s by line), tie-broken **lexicographically by canonical relative path ascending**.
     - **Tier 2: Symbol Map** — Per-file listing (sorted by canonical relative path ascending) of extracted top-level `SymbolNode`s (sorted by `start_line` ascending, then `end_line` ascending, then `name` ascending, then `kind` ascending, matching `(file_path, start_line, end_line, name, kind)`), showing symbol name, kind, and 1-based line span.

---

## 4. `rb-core` Data Model Contracts

All six core domain structs live in `crates/rb-core` and derive `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`.

### 4.1 Path Normalization & Determinism Rules

- **Canonical Relative Paths**: Every `path` stored in `FileEntry`, `SymbolNode`, `ImportEdge`, and `Diagnostic` MUST be a repository-relative path using forward slashes (`/`) across all operating systems (including Windows), with no leading `./` or `\`.
- **Deterministic Ordering**: All output collections MUST be explicitly sorted before serialization or Markdown rendering so repeated runs produce byte-for-byte identical output.

### 4.2 Model Definitions

| Type | Responsibility | Required Core Fields & Deterministic Sort Key |
| :--- | :--- | :--- |
| **`FileEntry`** | Metadata for one scanned file. | `path: String` (canonical POSIX relative path), `language: Language` (e.g., `Python`, `JavaScript`, `TypeScript`, `Other`), `size_bytes: u64`, `blake3_hash: String` (lowercase hex).<br>**Sort key**: `(path)`. |
| **`RepoInventory`** | Complete file inventory for `<PATH>`. | `root_name: String` (sanitized directory name, not machine-specific absolute path if avoidable or consistent metadata), `total_files: usize`, `language_counts: BTreeMap<String, usize>`, `files: Vec<FileEntry>`, `diagnostics: Vec<Diagnostic>`. |
| **`SymbolNode`** | One extracted top-level syntactic definition. | `file_path: String`, `name: String`, `kind: SymbolKind` (`Function`, `Class`, `Interface`), `start_line: usize` (1-based), `end_line: usize` (1-based).<br>**Sort key**: `(file_path, start_line, end_line, name, kind)`. |
| **`ImportEdge`** | One verified file-to-file static import relationship. | `source_file: String`, `target_file: String`, `line: usize` (1-based), `specifier: String` (raw import text).<br>**Sort key**: `(source_file, target_file, line, specifier)`. |
| **`Diagnostic`** | Non-fatal warning/error captured during scan, parse, or resolution. | `severity: DiagnosticSeverity` (`Warning`, `Error`), `stage: DiagnosticStage` (`Scan`, `Parse`, `Resolve`), `file_path: Option<String>`, `line: Option<usize>`, `message: String`.<br>**Sort key**: `(stage, file_path, line, severity, message)`. |
| **`AnalysisOutput`** | Top-level deterministic result returned by `rb-engine`. | `inventory: RepoInventory`, `symbols: Vec<SymbolNode>`, `edges: Vec<ImportEdge>`, `diagnostics: Vec<Diagnostic>`. |

*(Note: `graph.json` may serialize a dedicated `GraphOutput` view struct or `AnalysisOutput` fields alongside summary `node_count` / `edge_count` derived from `petgraph::DiGraph`, preserving the sorted `symbols`, `edges`, and `diagnostics`.)*

---

## 5. Local-First Security & Operational Boundaries

1. **Read-Only Access & Zero Target Execution**:
   - Never modify files inside `<PATH>`.
   - Never spawn target runtimes, compilers, linters, package managers, or shell commands against `<PATH>`.
2. **`.gitignore` Compliance**:
   - Use the `ignore` crate (`WalkBuilder`) so ignored artifacts (`node_modules/`, `.git/`, `target/`, `__pycache__/`, `.venv/`, etc.) are skipped automatically according to repository `.gitignore` rules.
3. **Path Canonicalization & Symlink Containment**:
   - Canonicalize `<PATH>` once at scan start.
   - For every discovered entry, verify its canonical path starts with the canonical `<PATH>` prefix. If a symlink escapes `<PATH>` (or forms a symlink loop / cannot be canonicalized), **skip it and emit a `Diagnostic`**—never follow it outside the repository root.
4. **Safe File Handling & Zero Panics**:
   - Never call `.unwrap()` or `.expect()` on filesystem I/O, path conversion, UTF-8 decoding, or Tree-sitter parsing of target files.
   - Enforce a reasonable maximum per-file byte limit (e.g., 2 MiB or configurable constant); skip oversized, unreadable, or non-UTF-8/binary files with a `Diagnostic`.
5. **Untrusted Repository Text**:
   - Treat all file names, symbol names, import strings, and file contents as untrusted input.
   - Use `serde_json` for JSON serialization (guarantees valid escaping).
   - Escape or fence untrusted identifiers/paths when generating `AGENTS.md` so repository text cannot break Markdown structure or inject raw control sequences.

---

## 6. P0 Languages, Extensions & Top-Level Symbols

Sprint 1 supports **only** the following three P0 languages, locked to **top-level symbol definitions** and **file-level imports**:

| Language | Recognized Extensions | Extracted Top-Level `SymbolKind`s | Out of Scope in Sprint 1 |
| :--- | :--- | :--- | :--- |
| **Python** | `.py` | - Top-level `function` definitions (`def ...` / `async def ...`, including decorated top-level functions)<br>- Top-level `class` definitions (`class ...`) | Nested functions, class methods, lambdas, decorators as separate symbols, module-level variable assignments, type annotations/semantics. |
| **JavaScript** | `.js`, `.jsx`, `.mjs`, `.cjs` | - Top-level `function` declarations (`function foo() {}` / `async function foo() {}`, exported or unexported)<br>- Named top-level `function` expressions assigned at module top level (e.g. `const foo = function bar() {}` / `const foo = () => {}` where cleanly identifiable via top-level declaration)<br>- Top-level `class` declarations (`class Foo {}`, exported or unexported) | Nested functions, class methods, anonymous callbacks, computed property names, runtime bindings. |
| **TypeScript** | `.ts`, `.tsx`, `.mts`, `.cts` | - Top-level `function` declarations (including `export function ...` / `export default function ...`)<br>- Top-level `class` declarations (including `export class ...`)<br>- Top-level `interface` declarations (`interface Foo {}` / `export interface Foo {}`) | Type aliases, enums, namespaces, class methods, nested functions, type-checker resolution. |

**Syntactic Scope Note**: Because Tree-sitter provides syntactic CST parsing rather than full compiler semantics, nested/local symbols, method interiors, and semantic type resolution are explicitly out of scope for Sprint 1.

---

## 7. Import Resolution Rules (100% Edge Accuracy on Supported Patterns)

Every `ImportEdge` emitted in Sprint 1 MUST obey the **No Invented Edges** invariant:
- `source_file` and `target_file` MUST both be actual scanned files present in `RepoInventory`.
- `line` MUST be a valid 1-based line number in `source_file`.
- External, stdlib, or unresolvable imports MUST NOT generate synthetic/guessed edges.

### 7.1 Supported Python Import Patterns

1. **Absolute / Package Imports** (resolved relative to repository root `<PATH>`):
   - `import module`
   - `import pkg.module`
   - `import pkg.module as alias`
   - `from module import x` / `from module import x, y`
   - `from pkg.module import x`
2. **Relative Imports** (resolved relative to `source_file`'s parent directory):
   - `from . import x` (resolves to `<current_dir>/__init__.py` or `<current_dir>/x.py` / `<current_dir>/x/__init__.py` if `x` is a submodule in the package)
   - `from .mod import x` (resolves `<current_dir>/mod.py` or `<current_dir>/mod/__init__.py`)
   - `from ..pkg.mod import x` (ascends `N - 1` parent directories for `N` leading dots; stays strictly within `<PATH>`)
3. **Python Target File Matching Order**:
   - Given a resolved module path `a/b/c`:
     1. `a/b/c.py`
     2. `a/b/c/__init__.py`
   - If neither exists in the scanned `RepoInventory`, treat as external/stdlib (e.g., `os`, `sys`, `typing`, `requests`) and **emit zero edges**.
   - If a relative import climbs above repository root `<PATH>`, emit a `Diagnostic` (do not escape root or invent an edge).

### 7.2 Supported JavaScript / TypeScript Import Patterns

1. **Static Relative ES Imports**:
   - `import ... from './foo'` / `import ... from '../bar/baz'`
   - `import './side_effect'`
   - *(Note: Applies to static `import` declarations whose module specifier starts with `./` or `../`.)*
2. **Deterministic Resolution Order** (normalized against `source_file`'s parent directory, staying within `<PATH>`):
   - **If specifier already includes a recognized extension** (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`):
     - Match exact normalized file path in `RepoInventory`.
   - **If specifier omits an extension**, probe in this exact deterministic order:
     1. `<resolved>.ts`
     2. `<resolved>.tsx`
     3. `<resolved>.js`
     4. `<resolved>.jsx`
     5. `<resolved>/index.ts`
     6. `<resolved>/index.js`
   - First match found in `RepoInventory` wins and produces one `ImportEdge`.
   - Note: In TypeScript ESM projects where source imports `./foo.js` while `./foo.ts` exists on disk, if exact `./foo.js` is absent, **do not guess** unless explicitly matched by the deterministic order above (keep resolution strictly deterministic and predictable).

### 7.3 External Packages

- Non-relative JS/TS specifiers (e.g., `react`, `lodash`, `@scope/pkg`, `node:fs`) MUST be ignored with **zero `ImportEdge`s**.
- Unresolvable stdlib/third-party Python imports (e.g., `os`, `json`, `pytest`) MUST be ignored with **zero `ImportEdge`s**.

### 7.4 Explicitly Out-of-Scope Import Patterns (Sprint 1)

The following patterns are **explicitly out of scope** for Sprint 1 and MUST NOT be fabricated or partially guessed:
- `tsconfig.json` / `jsconfig.json` path aliases (e.g., `@/*`, `~/...`)
- Dynamic `import(...)` expressions
- CommonJS `require(...)` calls
- Barrel re-exports (`export * from './mod'` / `export { x } from './mod'` transitive re-export resolution)
- Runtime or computed imports (`importlib.import_module(...)`, `__import__(...)`, template/string interpolation)

---

## 8. Golden Test Suite Requirements (`crates/rb-engine/tests/golden_tests.rs`)

Sprint 1 implementation MUST include `crates/rb-engine/tests/golden_tests.rs` implementing all **four** mandatory golden/integration tests against clean, self-contained fixtures:

| Test Case | Fixture Setup | Required Assertions |
| :--- | :--- | :--- |
| **1. Python Fixture** | Multi-file Python package with top-level `def` / `class`, `import mod`, `from pkg.mod import sym`, relative `.` and `..` imports, `pkg/__init__.py`, and external/stdlib imports (`os`, `sys`). | - Exact `FileEntry` set & `blake3` hashes.<br>- Exact top-level functions & classes (no nested methods leaked).<br>- 100% edge accuracy on supported Python imports with valid 1-based line numbers.<br>- Zero edges for external/stdlib imports. |
| **2. TypeScript / JavaScript Fixture** | Multi-file TS/JS project (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`) with top-level functions, classes, and TS interfaces, relative `./` and `../` ES imports exercising all fallback extensions (`.ts`, `.tsx`, `.js`, `.jsx`, `/index.ts`, `/index.js`), plus external imports (`react`, `lodash`) and out-of-scope patterns (`require`, dynamic `import()`). | - Exact top-level symbols (`Function`, `Class`, `Interface`).<br>- 100% edge accuracy on supported relative ES imports following exact fallback order.<br>- Zero invented edges for external packages or out-of-scope patterns. |
| **3. Malformed Syntax Recovery Fixture** | Repository containing intentionally broken Python, JS, and TS syntax alongside valid files. | - Engine completes with **zero panics**.<br>- Returns valid `AnalysisOutput`.<br>- Emits `Diagnostic` records for malformed files while still indexing valid sibling files. |
| **4. Determinism Check** | Runs the full analysis + serialization + `context_pack` pipeline multiple times (at least 2–3 runs) on the same fixture. | - Byte-for-byte identical `inventory.json`.<br>- Byte-for-byte identical `graph.json`.<br>- Byte-for-byte identical 3-tier `AGENTS.md`.<br>- Identical `blake3` hashes across runs. |

---

## 9. Sprint 1 Module & Verification Checklist

### 9.1 Module Implementation Map

- `crates/rb-core/src/lib.rs`: `FileEntry`, `RepoInventory`, `SymbolNode`, `ImportEdge`, `Diagnostic`, `AnalysisOutput`, `RbError` (`thiserror`), canonical path/sort helpers.
- `crates/rb-engine/src/scanner.rs`: `ignore` walk, symlink containment, size/UTF-8 safety, `blake3` hashing, `RepoInventory` construction.
- `crates/rb-engine/src/parser.rs`: `tree-sitter` language dispatch (Python, JS, TS), top-level symbol extraction, raw static import extraction, syntax error `Diagnostic` emission.
- `crates/rb-engine/src/graph.rs`: Python & JS/TS import resolution, `petgraph::DiGraph` construction, sorted `ImportEdge` & in-degree ranking.
- `crates/rb-engine/src/context_pack.rs`: Deterministic 3-tier `AGENTS.md` renderer (Tier 0: Repo Inventory, Tier 1: Top-Imported Modules, Tier 2: Symbol Map) with Markdown escaping.
- `crates/rb-ai/src/lib.rs`: Stubbed `AiProvider` trait only.
- `apps/cli/src/main.rs`: `clap` parser for `repoblueprint analyze <PATH> [--out <DIR>]` (default `./repoblueprint-out`) writing `inventory.json`, `graph.json`, `AGENTS.md`.

### 9.2 Canonical Verification Commands

All four commands MUST pass before Sprint 1 work is considered complete:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
repoblueprint analyze . --out ./tmp-out
```
