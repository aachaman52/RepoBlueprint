# RepoBlueprint Sprint 2 Specification (`v0.2.0` / Milestone 2 Scope)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: Milestone 2 (Sprint 2)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & Test Contract

This specification extends [`docs/SPRINT1_SPEC.md`](SPRINT1_SPEC.md) with **P1 Rust (`.rs`) language support** and a **JSON-based `blake3` incremental parse cache** while preserving deterministic analysis, zero target execution, and zero SQLite/UI/LLM dependencies.

---

## 1. Sprint 2 Scope Summary

### Added in Sprint 2
- **P1 Language Support: Rust (`.rs`)** via `tree-sitter-rust` (`Language::Rust`).
- **New `SymbolKind` Variants**: `Struct`, `Enum`, `Trait` in `rb-core` alongside `Function`, `Class`, `Interface`.
- **Rust Module & Import Resolution**:
  - External module declarations: `mod foo;` -> `<current_dir>/foo.rs` or `<current_dir>/foo/mod.rs`.
  - Crate-local `use` statements: `use crate::...`, `use super::...`, `use self::...` resolved to `.rs` / `/mod.rs` files within the crate root (`src/`).
  - External crates (`std::`, `serde::`, `petgraph::`, etc.) MUST produce **zero edges**.
- **Incremental `blake3` JSON Cache**:
  - Cache file `<out>/.rb-cache.json` mapping canonical relative `file_path` -> `{ blake3_hash, symbols, raw_imports, diagnostics }`.
  - Reuses cached per-file parse results when `blake3_hash` matches without invoking Tree-sitter.
  - Reparses only new or modified files and drops deleted files from the cache.
  - Rebuilds `petgraph::DiGraph` and 3-tier `AGENTS.md` deterministically from merged results.
- **CLI Additions**:
  - `--no-cache` flag on `repoblueprint analyze` to bypass cache reuse and force a full reparse.
  - CLI output includes cache statistics (`parsed X, cached Y`).
- **Golden Tests**:
  - `golden_rust_fixture` and `golden_incremental_cache` in `crates/rb-engine/tests/golden_tests.rs`.

### Still Explicitly Out of Scope in Sprint 2
- **No SQLite or database persistence** (cache remains JSON `<out>/.rb-cache.json`).
- **No Axum, React, TypeScript web UI, Tailwind CSS, React Flow, or Tauri 2**.
- **No LLM / AI API calls** (`rb-ai` remains a stubbed trait unreferenced by `rb-engine` or `apps/cli`).
- **No Call Graphs, CFG, or DFG**.
- **No `#[path = "..."]` macro-generated modules, `extern crate`, or workspace cross-crate `use other_crate::...` edges**.

---

## 2. Rust (`.rs`) Extraction & Resolution Contract

### 2.1 Top-Level Symbols
Walk only direct children of the Tree-sitter `source_file` root node:
- `function_item` -> `SymbolKind::Function`
- `struct_item` -> `SymbolKind::Struct`
- `enum_item` -> `SymbolKind::Enum`
- `trait_item` -> `SymbolKind::Trait`

Nested functions, `impl` methods, and items inside inline `mod` blocks are excluded from top-level `SymbolNode` extraction in Sprint 2.

### 2.2 Static Rust Module & `use` Resolution
1. **External `mod foo;`** (`mod_item` without an inline `declaration_list` body):
   - Probe `<current_dir>/foo.rs`, then `<current_dir>/foo/mod.rs` against `RepoInventory`.
2. **`use` declarations** (`use_declaration` rooted in `crate::`, `super::`, or `self::`):
   - `use crate::<path>`: locate nearest crate `src/` root for `source_file` (or repo root if `lib.rs`/`main.rs` is at root) and resolve longest matching module prefix `<src>/<path_prefix>.rs` or `<src>/<path_prefix>/mod.rs`.
   - `use super::<path>`: ascend from `source_file`'s module directory (`1` extra parent when `source_file` is `mod.rs`/`lib.rs`/`main.rs`, `0` extra parents for sibling `.rs` files; additional `super::` segments ascend further within crate root) and resolve `<base>/<path_prefix>.rs` or `<base>/<path_prefix>/mod.rs`.
   - `use self::<path>`: resolve relative to `source_file`'s own module directory (`<current_dir>/<stem>/<path_prefix>.rs` for `foo.rs`, or `<current_dir>/<path_prefix>.rs` for `mod.rs`/`lib.rs`/`main.rs`).
   - Non-local `use` roots (`std`, `core`, `alloc`, `serde`, external crates) produce **zero edges**.
   - Self-edges (`target_file == source_file`) are suppressed.

---

## 3. Incremental `blake3` Cache Contract (`<out>/.rb-cache.json`)

- Stored as JSON at `<out>/.rb-cache.json` (keyed by canonical POSIX relative `file_path`).
- Each entry stores `blake3_hash`, `symbols`, `raw_imports`, and per-file parse `diagnostics`.
- On `repoblueprint analyze <PATH> [--out <DIR>]`:
  1. Scan `<PATH>` and compute `blake3` hashes for all files.
  2. When `--no-cache` is **not** set and `<out>/.rb-cache.json` is valid and schema-compatible, reuse cached `symbols`, `raw_imports`, and `diagnostics` for every supported file whose `blake3_hash` matches.
  3. Parse only new or modified files via Tree-sitter.
  4. Drop deleted or removed files from the updated cache written back to `<out>/.rb-cache.json`.
  5. Rebuild `petgraph::DiGraph`, sort all collections, and emit `inventory.json`, `graph.json`, and `AGENTS.md` identically to a fresh `--no-cache` run.
- When `--no-cache` **is** set, skip reading the cache, parse all supported files fresh (`cached = 0`), and emit identical outputs.

---

## 4. Golden Test Additions (`crates/rb-engine/tests/golden_tests.rs`)

1. **`golden_rust_fixture`**:
   - Multi-file Rust crate with top-level `fn`, `struct`, `enum`, `trait`, `impl` methods (must not leak), `mod foo;`, `use crate::...`, `use super::...`, `use self::...`, and external `use std::...` / `use serde::...`.
   - Asserts exact `Language::Rust`, exact top-level symbols, exact `mod`/`use` edges with 1-based line numbers, and zero edges for `std`/`serde`.
2. **`golden_incremental_cache`**:
   - Run 1 (cold cache): parses all supported files (`cached_files == 0`).
   - Run 2 (unchanged repo): 0 reparses (`parsed_files == 0`, all hit cache).
   - Run 3 (1 modified file): reparses only that 1 file (`parsed_files == 1`).
   - Run 4 (fresh `--no-cache` run): asserts final `AnalysisOutput`, `inventory.json`, `graph.json`, and `AGENTS.md` match Run 3 **byte-for-byte**.

---

## 5. Verification Checklist

1. `cargo fmt --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo run --bin repoblueprint -- analyze . --out ./tmp-out`
5. Re-run `cargo run --bin repoblueprint -- analyze . --out ./tmp-out` (confirm cache hits), then delete `./tmp-out`.
