//! Native Tauri 2 desktop backend for RepoBlueprint.
//!
//! Invokes `rb_engine` directly in-process and stores incremental `blake3` parse
//! caches in the OS application cache directory so analyzed repositories remain untouched.

use rb_core::GraphOutput;
use rb_engine::{analyze_with_options, scanner, AnalyzeOptions};
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

/// Analyzes a local repository folder read-only and returns its [`GraphOutput`].
///
/// Incremental `.rb-cache.json` entries are stored inside the OS app cache directory
/// hashed per canonical repository path, leaving the target source folder clean.
#[tauri::command]
fn analyze_local_folder(
    app: tauri::AppHandle,
    path: String,
    use_cache: bool,
) -> Result<GraphOutput, String> {
    let repo_path = PathBuf::from(&path);
    if !repo_path.exists() {
        return Err(format!("Selected folder does not exist: `{path}`"));
    }
    if !repo_path.is_dir() {
        return Err(format!("Selected path is not a directory: `{path}`"));
    }

    let canonical = fs::canonicalize(&repo_path)
        .map_err(|err| format!("Failed to canonicalize `{path}`: {err}"))?;
    let path_hash = blake3::hash(canonical.to_string_lossy().as_bytes())
        .to_hex()
        .to_string();

    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| format!("Failed to resolve OS app cache directory: {err}"))?
        .join("repos");
    fs::create_dir_all(&cache_dir)
        .map_err(|err| format!("Failed to prepare app cache directory: {err}"))?;

    let cache_path = cache_dir.join(format!("{path_hash}.rb-cache.json"));

    let options = AnalyzeOptions {
        max_file_bytes: scanner::DEFAULT_MAX_FILE_BYTES,
        cache_path: Some(cache_path),
        use_cache,
        explain_offline: true,
    };

    let result = analyze_with_options(&canonical, &options).map_err(|err| err.to_string())?;
    Ok(result.graph_output)
}

/// Launches the Tauri 2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![analyze_local_folder])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            eprintln!("error while running RepoBlueprint desktop application: {err}");
        });
}
