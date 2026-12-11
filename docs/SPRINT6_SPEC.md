# RepoBlueprint Sprint 6 Specification (Native Desktop App via Tauri 2)

- **Project**: `RepoBlueprint` by `Aachman Studios` (`aachaman52/RepoBlueprint`)
- **Version**: Milestone 6 (Native Desktop Shell via Tauri 2)
- **License**: `Apache-2.0`
- **Status**: Implementable Engineering & Packaging Contract

This specification defines **Milestone 6** of **RepoBlueprint**: wrapping the existing deterministic Rust analysis core (`rb-core` + `rb-engine`) and shared React UI (`apps/web`) inside a native **Tauri 2** desktop shell (`apps/desktop`) with zero HTTP servers or CLI subprocesses.

---

## 1. Architecture & Isolation

1. **Direct Rust Core Integration (`apps/desktop/src-tauri`)**:
   - Depends directly on `rb-core`, `rb-engine`, `blake3`, `serde`, `serde_json`, `tauri` (`2`), and `tauri-plugin-dialog` (`2`).
   - Does **not** spawn `repoblueprint` CLI subprocesses or run an Axum/HTTP backend.
   - Exposes the Tauri command:
     ```rust
     analyze_local_folder(path: String, use_cache: bool) -> Result<GraphOutput, String>
     ```
2. **OS App Cache Storage (Zero Repo Pollution)**:
   - Incremental `.rb-cache.json` files are stored in the OS application cache directory (`app.path().app_cache_dir()/repos/<blake3_of_canonical_path>.rb-cache.json`), never inside the analyzed source repository.
3. **Shared Frontend Adapter (`apps/web`)**:
   - Detects `window.__TAURI_INTERNALS__` at runtime.
   - In a normal browser, `apps/web` remains a 100% standalone static bundle viewer (`npm run build`).
   - Inside Tauri desktop, `TopBar.tsx` displays **"Open Folder..."** (using `@tauri-apps/plugin-dialog` + `@tauri-apps/api/core`) and **"Re-analyze"** (when a local folder is loaded).

---

## 2. Standalone vs. Workspace Build Note

- `apps/desktop/src-tauri` is included in the root `Cargo.toml` workspace (and may also be checked directly via `cargo check` inside `apps/desktop/src-tauri`).
- Note that `tauri::generate_context!()` expects `apps/web/dist` to exist when building `apps/desktop/src-tauri`; run `npm run build` in `apps/web` before running `cargo check` / `cargo test` on the desktop crate.

---

## 3. Verification Checklist

1. `cargo fmt --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. Inside `apps/web`: `npx tsc --noEmit` and `npm run build`
5. Inside `apps/desktop/src-tauri`: `cargo check`
