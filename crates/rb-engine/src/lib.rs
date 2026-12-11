//! Deterministic static analysis engine for RepoBlueprint.
//!
//! Executes the 5-step pipeline (`Scan -> Parse -> Extract -> Resolve & Graph -> Emit`)
//! completely offline, read-only, and without panicking on malformed repository inputs,
//! with optional `blake3`-keyed incremental parse caching and deterministic offline explanations.

pub mod cache;
pub mod context_pack;
pub mod explainer;
pub mod graph;
pub mod parser;
pub mod scanner;

use crate::cache::{CachedFileEntry, ParseCache};
use rb_core::{
    sort_diagnostics, sort_edges, sort_symbols, AnalysisOutput, GraphOutput, RankedModule, RbError,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tree_sitter::Parser;

/// Cache hit/miss statistics reported for each analysis run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheStats {
    pub parsed_files: usize,
    pub cached_files: usize,
}

/// Configuration options for [`analyze_with_options`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzeOptions {
    pub max_file_bytes: u64,
    pub cache_path: Option<PathBuf>,
    pub use_cache: bool,
    pub explain_offline: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self {
            max_file_bytes: scanner::DEFAULT_MAX_FILE_BYTES,
            cache_path: None,
            use_cache: false,
            explain_offline: true,
        }
    }
}

/// Complete analysis bundle including [`AnalysisOutput`], graph-derived views, and cache stats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineResult {
    pub analysis: AnalysisOutput,
    pub graph_output: GraphOutput,
    pub ranked_modules: Vec<RankedModule>,
    pub agents_markdown: String,
    pub cache_stats: CacheStats,
    pub sources: BTreeMap<String, String>,
}

/// Runs the full deterministic analysis pipeline on `root` without an incremental cache.
pub fn analyze(root: &Path) -> Result<EngineResult, RbError> {
    analyze_with_options(root, &AnalyzeOptions::default())
}

/// Runs the full deterministic analysis pipeline with a custom per-file byte limit.
pub fn analyze_with_limit(root: &Path, max_file_bytes: u64) -> Result<EngineResult, RbError> {
    analyze_with_options(
        root,
        &AnalyzeOptions {
            max_file_bytes,
            cache_path: None,
            use_cache: false,
            explain_offline: true,
        },
    )
}

/// Runs the deterministic analysis pipeline with optional `blake3` incremental parse caching.
pub fn analyze_with_options(
    root: &Path,
    options: &AnalyzeOptions,
) -> Result<EngineResult, RbError> {
    let scan = scanner::scan_repository(root, options.max_file_bytes)?;

    let existing_cache = match (&options.cache_path, options.use_cache) {
        (Some(path), true) => ParseCache::load(path),
        _ => ParseCache::empty(),
    };

    let mut updated_cache = ParseCache::empty();
    let mut symbols = Vec::new();
    let mut raw_imports = Vec::new();
    let mut raw_calls = Vec::new();
    let mut parse_diagnostics = Vec::new();
    let mut cache_stats = CacheStats::default();
    let mut ts_parser: Option<Parser> = None;

    for entry in &scan.inventory.files {
        let Some(source) = scan.sources.get(&entry.path) else {
            continue;
        };

        if options.use_cache {
            if let Some(cached) = existing_cache.entries.get(&entry.path) {
                if cached.blake3_hash == entry.blake3_hash {
                    cache_stats.cached_files += 1;
                    symbols.extend(cached.symbols.iter().cloned());
                    raw_imports.extend(cached.raw_imports.iter().cloned());
                    raw_calls.extend(cached.raw_calls.iter().cloned());
                    parse_diagnostics.extend(cached.diagnostics.iter().cloned());
                    updated_cache
                        .entries
                        .insert(entry.path.clone(), cached.clone());
                    continue;
                }
            }
        }

        let parser = ts_parser.get_or_insert_with(Parser::new);
        let parsed = parser::parse_single_file(entry, source, parser);
        cache_stats.parsed_files += 1;

        symbols.extend(parsed.symbols.iter().cloned());
        raw_imports.extend(parsed.raw_imports.iter().cloned());
        raw_calls.extend(parsed.raw_calls.iter().cloned());
        parse_diagnostics.extend(parsed.diagnostics.iter().cloned());

        updated_cache.entries.insert(
            entry.path.clone(),
            CachedFileEntry {
                blake3_hash: entry.blake3_hash.clone(),
                symbols: parsed.symbols,
                raw_imports: parsed.raw_imports,
                raw_calls: parsed.raw_calls,
                diagnostics: parsed.diagnostics,
            },
        );
    }

    if options.use_cache {
        if let Some(cache_path) = &options.cache_path {
            updated_cache.save(cache_path)?;
        }
    }

    let resolved = graph::build_import_graph(&scan.inventory, &raw_imports);

    sort_symbols(&mut symbols);

    let mut edges = resolved.edges;
    sort_edges(&mut edges);

    let call_edges = graph::build_call_graph(&symbols, &edges, &raw_calls);

    let mut diagnostics = scan.inventory.diagnostics.clone();
    diagnostics.extend(parse_diagnostics);
    diagnostics.extend(resolved.diagnostics);
    sort_diagnostics(&mut diagnostics);

    let (explanations, project_summary) = if options.explain_offline {
        let map = explainer::explain_offline(
            &scan.inventory,
            &scan.sources,
            &symbols,
            &edges,
            &call_edges,
        );
        let summary = explainer::build_project_summary(&scan.inventory, &map, &edges);
        (map, Some(summary))
    } else {
        (BTreeMap::new(), None)
    };

    let file_hashes: BTreeMap<String, String> = scan
        .inventory
        .files
        .iter()
        .map(|f| (f.path.clone(), f.blake3_hash.clone()))
        .collect();

    let mut analysis = AnalysisOutput {
        inventory: scan.inventory,
        symbols: symbols.clone(),
        edges: edges.clone(),
        call_edges: call_edges.clone(),
        diagnostics: diagnostics.clone(),
        project_summary: project_summary.clone(),
        explanations: explanations.clone(),
        prompt_pack: None,
    };

    let prompt_pack = if options.explain_offline {
        Some(context_pack::render_ai_prompt_pack(
            &analysis,
            &resolved.ranked_modules,
        ))
    } else {
        None
    };
    analysis.prompt_pack = prompt_pack.clone();

    let graph_output = GraphOutput {
        node_count: resolved.node_count,
        edge_count: resolved.edge_count,
        nodes: resolved.nodes,
        symbols,
        edges,
        call_edges,
        diagnostics,
        project_summary,
        explanations,
        file_hashes,
        prompt_pack,
    };

    let agents_markdown = context_pack::render_agents_md(&analysis, &resolved.ranked_modules);

    Ok(EngineResult {
        analysis,
        graph_output,
        ranked_modules: resolved.ranked_modules,
        agents_markdown,
        cache_stats,
        sources: scan.sources,
    })
}
