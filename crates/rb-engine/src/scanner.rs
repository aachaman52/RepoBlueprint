//! Step 1: `.gitignore`-aware repository scanner enforcing a strict code-only allowlist,
//! symlink containment, and `blake3` content hashing.

use ignore::WalkBuilder;
use rb_core::{
    normalize_rel_path, sanitize_root_name, sort_diagnostics, sort_files, Diagnostic,
    DiagnosticSeverity, DiagnosticStage, FileEntry, Language, RbError, RepoInventory,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Default maximum byte size read per source file (2 MiB).
pub const DEFAULT_MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// Generated, bundle, and unpacked artifact directories skipped even when not in `.gitignore`.
const SKIP_ARTIFACT_DIRS: &[&str] = &[
    "dist",
    "build",
    ".next",
    ".nuxt",
    "out",
    "coverage",
    "_extracted",
    "APK_ANALYSIS",
];

fn is_skipped_artifact_dir(name: &str) -> bool {
    SKIP_ARTIFACT_DIRS
        .iter()
        .any(|dir| name.eq_ignore_ascii_case(dir))
}

fn is_minified_or_bundle_js(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".min.js") || lower.ends_with(".bundle.js")
}

/// Output produced by [`scan_repository`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanResult {
    pub inventory: RepoInventory,
    /// Validated UTF-8 source text for supported code files keyed by canonical relative POSIX path.
    pub sources: BTreeMap<String, String>,
}

/// Scans `root` read-only using `ignore::WalkBuilder`, enforcing root containment,
/// skipping all non-code files at scan time, and computing `blake3` hashes for code files.
pub fn scan_repository(root: &Path, max_file_bytes: u64) -> Result<ScanResult, RbError> {
    let canonical_root = fs::canonicalize(root).map_err(|err| RbError::InvalidRootPath {
        path: root.display().to_string(),
        reason: err.to_string(),
    })?;

    if !canonical_root.is_dir() {
        return Err(RbError::NotADirectory {
            path: root.display().to_string(),
        });
    }

    let root_name = canonical_root
        .file_name()
        .and_then(|s| s.to_str())
        .map(sanitize_root_name)
        .unwrap_or_else(|| "repository".to_string());

    let mut files = Vec::new();
    let mut diagnostics = Vec::new();
    let mut language_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut sources: BTreeMap<String, String> = BTreeMap::new();

    let walker = WalkBuilder::new(&canonical_root)
        .follow_links(false)
        .git_ignore(true)
        .ignore(true)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .hidden(true)
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_some_and(|ft| ft.is_dir()) {
                return !is_skipped_artifact_dir(&name);
            }
            !is_minified_or_bundle_js(&name)
        })
        .build();

    for entry_result in walker {
        let entry = match entry_result {
            Ok(entry) => entry,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: None,
                    line: None,
                    message: format!("Directory traversal error: {err}"),
                });
                continue;
            }
        };

        if entry.depth() == 0 {
            continue;
        }

        let raw_path = entry.path();
        let rel_hint = raw_path
            .strip_prefix(&canonical_root)
            .ok()
            .and_then(|p| p.to_str())
            .map(normalize_rel_path);

        let is_symlink = entry.file_type().is_some_and(|ft| ft.is_symlink());
        let is_dir = entry.file_type().is_some_and(|ft| ft.is_dir());
        if is_dir && !is_symlink {
            continue;
        }

        let canon_entry = match fs::canonicalize(raw_path) {
            Ok(path) => path,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: rel_hint,
                    line: None,
                    message: format!("Skipped unresolvable path or broken symlink: {err}"),
                });
                continue;
            }
        };

        if !canon_entry.starts_with(&canonical_root) {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                stage: DiagnosticStage::Scan,
                file_path: rel_hint,
                line: None,
                message: "Skipped symlink or path resolving outside repository root".to_string(),
            });
            continue;
        }

        if canon_entry.is_dir() {
            continue;
        }

        // Strict code-only allowlist: non-code files (`.md`, `.txt`, `.json`, `.toml`,
        // `.yaml`, `.lock`, `.css`, `.html`, assets, etc.) are completely skipped before
        // reading bytes, hashing, or entering `RepoInventory`.
        let Some(language) = canon_entry
            .extension()
            .and_then(|ext| ext.to_str())
            .and_then(Language::from_extension)
        else {
            continue;
        };

        let rel_path = match canon_entry.strip_prefix(&canonical_root) {
            Ok(stripped) => match stripped.to_str() {
                Some(s) => normalize_rel_path(s),
                None => {
                    diagnostics.push(Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        stage: DiagnosticStage::Scan,
                        file_path: rel_hint,
                        line: None,
                        message: "Skipped file with non-UTF-8 path".to_string(),
                    });
                    continue;
                }
            },
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: rel_hint,
                    line: None,
                    message: format!("Failed to normalize relative path: {err}"),
                });
                continue;
            }
        };

        if rel_path.is_empty() {
            continue;
        }

        let metadata = match fs::metadata(&canon_entry) {
            Ok(meta) => meta,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: Some(rel_path),
                    line: None,
                    message: format!("Failed to read file metadata: {err}"),
                });
                continue;
            }
        };

        if !metadata.is_file() {
            continue;
        }

        if metadata.len() > max_file_bytes {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                stage: DiagnosticStage::Scan,
                file_path: Some(rel_path),
                line: None,
                message: format!(
                    "Skipped oversized code file ({} bytes > limit {} bytes)",
                    metadata.len(),
                    max_file_bytes
                ),
            });
            continue;
        }

        let bytes = match fs::read(&canon_entry) {
            Ok(data) => data,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: Some(rel_path),
                    line: None,
                    message: format!("Failed to read file contents: {err}"),
                });
                continue;
            }
        };

        let blake3_hash = blake3::hash(&bytes).to_hex().to_string();

        *language_counts
            .entry(language.as_str().to_string())
            .or_insert(0) += 1;

        files.push(FileEntry {
            path: rel_path.clone(),
            language,
            size_bytes: bytes.len() as u64,
            blake3_hash,
        });

        if bytes.contains(&0) {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                stage: DiagnosticStage::Scan,
                file_path: Some(rel_path),
                line: None,
                message: "Skipped binary source file containing NUL bytes during parsing"
                    .to_string(),
            });
            continue;
        }

        match std::str::from_utf8(&bytes) {
            Ok(text) => {
                sources.insert(rel_path, text.to_string());
            }
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Scan,
                    file_path: Some(rel_path),
                    line: None,
                    message: format!("Skipped non-UTF-8 source file during parsing: {err}"),
                });
            }
        }
    }

    sort_files(&mut files);
    sort_diagnostics(&mut diagnostics);
    let total_files = files.len();

    Ok(ScanResult {
        inventory: RepoInventory {
            root_name,
            total_files,
            language_counts,
            files,
            diagnostics,
        },
        sources,
    })
}
