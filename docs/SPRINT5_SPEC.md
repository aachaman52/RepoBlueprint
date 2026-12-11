# RepoBlueprint Sprint 5 Specification (Deterministic Function Call Graph & Blast Radius)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: Milestone 5 (Deterministic Call Graph & Blast Radius)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & Test Contract

This specification defines **Milestone 5 (Sprint 5)** of **RepoBlueprint**: adding a **100% deterministic, zero-AI function Call Graph (`CallEdge`)**, call-aware **"Before You Edit"** blast radius warnings, and a **`Calls`** view mode in `apps/web`.

---

## 1. Strict Graph Separation

- **`ImportEdge` (`edges`)**: File-to-file static module import graph (`source_file -> target_file`).
- **`CallEdge` (`call_edges`)**: Symbol-to-symbol function invocation graph (`caller_symbol_id -> callee_symbol_id`).
- Call Graphs are **never** conflated with Import Graphs, Control-Flow Graphs (CFG), or Data-Flow Graphs (DFG).

---

## 2. `CallEdge` Data Model (`rb-core`)

Each extracted top-level symbol has a deterministic ID:

```text
{file_path}::{name}#L{start_line}
```

`CallEdge` fields:
- `caller_symbol_id: String` — ID of the enclosing top-level `Function` making the call
- `callee_symbol_id: String` — ID of the resolved target `Function` `SymbolNode`
- `callee_name: String` — Invoked function name
- `source_file: String` — Canonical POSIX path of the caller file
- `target_file: String` — Canonical POSIX path of the callee file
- `line: usize` — 1-based line number of the call site

`call_edges` is sorted deterministically by `(source_file, line, caller_symbol_id, callee_symbol_id)`.

---

## 3. Call-Site Extraction & Resolution Rules (`rb-engine`)

### 3.1 Call-Site Extraction (`parser.rs`)
Walk inside top-level `Function` bodies:
- **Python**: `call` nodes (`identifier` or `attribute` `obj.func(...)`).
- **JavaScript / TypeScript**: `call_expression` nodes (`identifier` or `member_expression` `obj.func(...)`).
- **Rust**: `call_expression` nodes (`identifier`, `scoped_identifier` `mod::func(...)`, or `generic_function` `func::<T>(...)`). Method calls (`field_expression` `x.method()`) and macros (`println!`, `format!`) are ignored.

### 3.2 Strict Resolution (`graph.rs` — No Invented Edges)
A call inside `source_file` resolves **only** if a matching top-level `Function` `SymbolNode` exists in:
1. **`source_file` itself** (same-file helper call), OR
2. A **`target_file` explicitly imported by `source_file`** via a verified `ImportEdge`.

Built-ins, stdlib functions (`println!`, `console.log`, `len`, `format!`), and unimported functions sharing the same name in other files MUST produce **zero edges**.

---

## 4. Plain-English Blast Radius & `apps/web` `Calls` View

- **`edit_impact` (`explainer.rs`)**: Enriches each file's **"Before You Edit"** warning with actual incoming function call counts and calling file names.
- **`apps/web` `Calls` Mode**:
  - Top-bar `Calls` view toggle next to `Files` and `Modules`.
  - Renders top-level `Function` symbols as nodes (function name, file badge, incoming/outgoing call counts) and `CallEdge`s as directed edges.
  - Selecting a function highlights direct callers and callees and dims unrelated nodes.
  - File Inspector **"What's Inside"** shows `called by X` / `calls Y` pills on functions; clicking jumps to that function in the `Calls` view.
