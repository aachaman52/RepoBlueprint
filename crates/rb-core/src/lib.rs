//! Shared domain models, typed errors, and determinism helpers for RepoBlueprint.
//!
//! This crate contains pure data structures with zero UI, filesystem I/O,
//! network, or AI runtime dependencies.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use thiserror::Error;

/// Supported source code languages indexed by RepoBlueprint.
///
/// Non-code files (Markdown, text, JSON, TOML, YAML, lockfiles, CSS, HTML, assets)
/// are intentionally excluded so only real source code enters the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Language {
    Python,
    JavaScript,
    TypeScript,
    Rust,
}

impl Language {
    /// Classifies a file extension (without leading dot) into a supported [`Language`],
    /// returning `None` for any non-code or unsupported extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "py" => Some(Self::Python),
            "js" | "jsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            "ts" | "tsx" | "mts" | "cts" => Some(Self::TypeScript),
            "rs" => Some(Self::Rust),
            _ => None,
        }
    }

    /// Returns the canonical display label used in inventory summaries.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Rust => "Rust",
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Metadata for a single scanned source code file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Canonical repository-relative POSIX path (`/` separators, no leading `./`).
    pub path: String,
    /// Detected source code language.
    pub language: Language,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Lowercase hexadecimal `blake3` digest of the file's raw bytes.
    pub blake3_hash: String,
}

/// Severity level for non-fatal analysis diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Warning,
    Error,
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Warning => f.write_str("Warning"),
            Self::Error => f.write_str("Error"),
        }
    }
}

/// Pipeline stage that emitted a [`Diagnostic`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiagnosticStage {
    Scan,
    Parse,
    Resolve,
}

impl fmt::Display for DiagnosticStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scan => f.write_str("Scan"),
            Self::Parse => f.write_str("Parse"),
            Self::Resolve => f.write_str("Resolve"),
        }
    }
}

/// Structured non-fatal warning or error captured during analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    pub stage: DiagnosticStage,
    pub file_path: Option<String>,
    pub line: Option<usize>,
    pub message: String,
}

/// Complete deterministic source code inventory for an analyzed repository root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoInventory {
    pub root_name: String,
    pub total_files: usize,
    pub language_counts: BTreeMap<String, usize>,
    pub files: Vec<FileEntry>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Kind of top-level syntactic symbol extracted during analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SymbolKind {
    Function,
    Class,
    Interface,
    Struct,
    Enum,
    Trait,
}

impl SymbolKind {
    /// Returns the canonical label for this symbol kind.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Function => "Function",
            Self::Class => "Class",
            Self::Interface => "Interface",
            Self::Struct => "Struct",
            Self::Enum => "Enum",
            Self::Trait => "Trait",
        }
    }
}

impl fmt::Display for SymbolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One extracted top-level syntactic definition anchored to a scanned file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolNode {
    pub file_path: String,
    pub name: String,
    pub kind: SymbolKind,
    /// 1-based inclusive starting line number.
    pub start_line: usize,
    /// 1-based inclusive ending line number.
    pub end_line: usize,
}

/// One verified file-to-file static import relationship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportEdge {
    pub source_file: String,
    pub target_file: String,
    /// 1-based source line number of the import statement.
    pub line: usize,
    /// Raw module specifier text as written in source.
    pub specifier: String,
}

/// One verified symbol-to-symbol function invocation relationship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallEdge {
    pub caller_symbol_id: String,
    pub callee_symbol_id: String,
    pub callee_name: String,
    pub source_file: String,
    pub target_file: String,
    /// 1-based source line number of the call site.
    pub line: usize,
}

/// Returns the deterministic canonical identifier for a [`SymbolNode`].
pub fn symbol_id(file_path: &str, name: &str, start_line: usize) -> String {
    format!("{file_path}::{name}#L{start_line}")
}

/// Human-friendly architectural role assigned to a repository code file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FileRole {
    #[serde(rename = "Entry Point")]
    EntryPoint,
    #[serde(rename = "Core Pipeline")]
    CorePipeline,
    #[serde(rename = "Data Models")]
    DataModels,
    #[serde(rename = "UI Component")]
    UiComponent,
    #[serde(rename = "Output Generator")]
    OutputGenerator,
    #[serde(rename = "Test Suite")]
    TestSuite,
    #[serde(rename = "Configuration")]
    Configuration,
}

impl FileRole {
    /// Returns the human-readable badge label for this file role.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EntryPoint => "Entry Point",
            Self::CorePipeline => "Core Pipeline",
            Self::DataModels => "Data Models",
            Self::UiComponent => "UI Component",
            Self::OutputGenerator => "Output Generator",
            Self::TestSuite => "Test Suite",
            Self::Configuration => "Configuration",
        }
    }
}

impl fmt::Display for FileRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Plain-English summary entry for an entry point or key core file in [`ProjectSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryFileItem {
    pub file_path: String,
    pub role: FileRole,
    pub reason: String,
}

/// Repository-wide plain-English guide derived purely from scanned code files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub overview: String,
    pub entry_points: Vec<SummaryFileItem>,
    pub core_files: Vec<SummaryFileItem>,
}

/// Plain-English explanation for a single extracted top-level symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolExplanation {
    pub name: String,
    pub kind: SymbolKind,
    pub start_line: usize,
    pub end_line: usize,
    pub summary: String,
}

/// Deterministic plain-English explanation for a source code file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileExplanation {
    pub file_path: String,
    pub role: FileRole,
    pub summary: String,
    pub how_it_works: Vec<String>,
    pub edit_impact: String,
    pub symbol_summaries: Vec<SymbolExplanation>,
}

/// Ready-to-paste whole-codebase AI context prompts across three token-budget tiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextPromptPack {
    pub compact: String,
    pub standard: String,
    pub full: String,
}

/// Top-level deterministic analysis result returned by `rb-engine`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisOutput {
    pub inventory: RepoInventory,
    pub symbols: Vec<SymbolNode>,
    pub edges: Vec<ImportEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub call_edges: Vec<CallEdge>,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_summary: Option<ProjectSummary>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub explanations: BTreeMap<String, FileExplanation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_pack: Option<ContextPromptPack>,
}

/// Ranked module summary derived from graph in-degrees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedModule {
    pub path: String,
    pub in_degree: usize,
}

/// Serializable graph view written to `graph.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphOutput {
    pub node_count: usize,
    pub edge_count: usize,
    pub nodes: Vec<String>,
    pub symbols: Vec<SymbolNode>,
    pub edges: Vec<ImportEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub call_edges: Vec<CallEdge>,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_summary: Option<ProjectSummary>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub explanations: BTreeMap<String, FileExplanation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub file_hashes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_pack: Option<ContextPromptPack>,
}

/// Typed fatal errors returned by RepoBlueprint libraries and CLI.
#[derive(Debug, Error)]
pub enum RbError {
    #[error("invalid repository path `{path}`: {reason}")]
    InvalidRootPath { path: String, reason: String },

    #[error("repository path `{path}` is not a directory")]
    NotADirectory { path: String },

    #[error("I/O error during {context}: {message}")]
    Io { context: String, message: String },

    #[error("serialization error: {message}")]
    Serialization { message: String },

    #[error("internal analysis error: {message}")]
    Internal { message: String },
}

/// Normalizes a repository-relative path to canonical POSIX forward-slash form
/// without leading `./` or `/`.
pub fn normalize_rel_path(raw: &str) -> String {
    let mut normalized = raw.replace('\\', "/");
    while let Some(rest) = normalized.strip_prefix("./") {
        normalized = rest.to_string();
    }
    while let Some(rest) = normalized.strip_prefix('/') {
        normalized = rest.to_string();
    }
    normalized
}

/// Sanitizes a repository root display name so control characters cannot leak into outputs.
pub fn sanitize_root_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        "repository".to_string()
    } else {
        cleaned
    }
}

/// Sorts [`FileEntry`] records deterministically by `(path)`.
pub fn sort_files(files: &mut [FileEntry]) {
    files.sort_by(|a, b| a.path.cmp(&b.path));
}

/// Sorts [`SymbolNode`] records deterministically by
/// `(file_path, start_line, end_line, name, kind)`.
pub fn sort_symbols(symbols: &mut Vec<SymbolNode>) {
    symbols.sort_by(|a, b| {
        a.file_path
            .cmp(&b.file_path)
            .then(a.start_line.cmp(&b.start_line))
            .then(a.end_line.cmp(&b.end_line))
            .then(a.name.cmp(&b.name))
            .then(a.kind.cmp(&b.kind))
    });
    symbols.dedup();
}

/// Sorts [`ImportEdge`] records deterministically by
/// `(source_file, target_file, line, specifier)` and removes exact duplicates.
pub fn sort_edges(edges: &mut Vec<ImportEdge>) {
    edges.sort_by(|a, b| {
        a.source_file
            .cmp(&b.source_file)
            .then(a.target_file.cmp(&b.target_file))
            .then(a.line.cmp(&b.line))
            .then(a.specifier.cmp(&b.specifier))
    });
    edges.dedup();
}

/// Sorts [`CallEdge`] records deterministically by
/// `(source_file, line, caller_symbol_id, callee_symbol_id)` and removes exact duplicates.
pub fn sort_call_edges(edges: &mut Vec<CallEdge>) {
    edges.sort_by(|a, b| {
        a.source_file
            .cmp(&b.source_file)
            .then(a.line.cmp(&b.line))
            .then(a.caller_symbol_id.cmp(&b.caller_symbol_id))
            .then(a.callee_symbol_id.cmp(&b.callee_symbol_id))
    });
    edges.dedup();
}

/// Sorts [`Diagnostic`] records deterministically by
/// `(stage, file_path, line, severity, message)` and removes exact duplicates.
pub fn sort_diagnostics(diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.sort_by(|a, b| {
        a.stage
            .cmp(&b.stage)
            .then(a.file_path.cmp(&b.file_path))
            .then(a.line.cmp(&b.line))
            .then(a.severity.cmp(&b.severity))
            .then(a.message.cmp(&b.message))
    });
    diagnostics.dedup();
}
