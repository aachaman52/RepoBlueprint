//! Step 4: Deterministic file-level import resolution and `petgraph::DiGraph` construction.

use crate::parser::{RawCall, RawImport, RawImportKind};
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::Direction;
use rb_core::{
    sort_call_edges, sort_diagnostics, sort_edges, symbol_id, CallEdge, Diagnostic,
    DiagnosticSeverity, DiagnosticStage, ImportEdge, RankedModule, RepoInventory, SymbolKind,
    SymbolNode,
};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};

const JS_TS_RECOGNIZED_EXTS: &[&str] =
    &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];
const JS_TS_FALLBACK_SUFFIXES: &[&str] = &[".ts", ".tsx", ".js", ".jsx", "/index.ts", "/index.js"];

/// Output produced by [`build_import_graph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphResult {
    pub node_count: usize,
    pub edge_count: usize,
    pub nodes: Vec<String>,
    pub edges: Vec<ImportEdge>,
    pub ranked_modules: Vec<RankedModule>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Resolves extracted static imports strictly against `inventory` and builds a
/// `petgraph::DiGraph` of verified file-to-file [`ImportEdge`]s.
pub fn build_import_graph(inventory: &RepoInventory, raw_imports: &[RawImport]) -> GraphResult {
    let file_set: HashSet<&str> = inventory.files.iter().map(|f| f.path.as_str()).collect();
    let mut nodes: Vec<String> = inventory.files.iter().map(|f| f.path.clone()).collect();
    nodes.sort();
    nodes.dedup();

    let mut graph: DiGraph<String, ImportEdge> =
        DiGraph::with_capacity(nodes.len(), raw_imports.len());
    let mut node_indices: HashMap<&str, NodeIndex> = HashMap::with_capacity(nodes.len());
    for path in &nodes {
        let idx = graph.add_node(path.clone());
        node_indices.insert(path.as_str(), idx);
    }

    let mut edges = Vec::new();
    let mut diagnostics = Vec::new();

    for raw_import in raw_imports {
        if !file_set.contains(raw_import.source_file.as_str()) {
            continue;
        }
        match &raw_import.kind {
            RawImportKind::Python {
                leading_dots,
                module_parts,
                imported_names,
            } => resolve_python_import(
                raw_import,
                *leading_dots,
                module_parts,
                imported_names,
                &file_set,
                &mut edges,
                &mut diagnostics,
            ),
            RawImportKind::JsTs => {
                resolve_js_ts_import(raw_import, &file_set, &mut edges, &mut diagnostics);
            }
            RawImportKind::RustMod { module_name } => {
                resolve_rust_mod(raw_import, module_name, &file_set, &mut edges);
            }
            RawImportKind::RustUse { path_segments } => {
                resolve_rust_use(
                    raw_import,
                    path_segments,
                    &file_set,
                    &mut edges,
                    &mut diagnostics,
                );
            }
        }
    }

    sort_edges(&mut edges);
    sort_diagnostics(&mut diagnostics);

    for edge in &edges {
        if let (Some(&src_idx), Some(&dst_idx)) = (
            node_indices.get(edge.source_file.as_str()),
            node_indices.get(edge.target_file.as_str()),
        ) {
            graph.add_edge(src_idx, dst_idx, edge.clone());
        }
    }

    let mut ranked_modules: Vec<RankedModule> = nodes
        .iter()
        .filter_map(|path| {
            let idx = node_indices.get(path.as_str())?;
            let in_degree = graph.edges_directed(*idx, Direction::Incoming).count();
            Some(RankedModule {
                path: path.clone(),
                in_degree,
            })
        })
        .collect();

    ranked_modules.sort_by(|a, b| {
        Reverse(a.in_degree)
            .cmp(&Reverse(b.in_degree))
            .then(a.path.cmp(&b.path))
    });

    GraphResult {
        node_count: graph.node_count(),
        edge_count: graph.edge_count(),
        nodes,
        edges,
        ranked_modules,
        diagnostics,
    }
}

fn parent_segments(rel_path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = rel_path.split('/').filter(|s| !s.is_empty()).collect();
    if !parts.is_empty() {
        parts.pop();
    }
    parts
}

fn join_segments(parts: &[&str]) -> String {
    parts.join("/")
}

fn probe_python_module(base_parts: &[&str], file_set: &HashSet<&str>) -> Option<String> {
    if base_parts.is_empty() {
        return None;
    }
    let stem = join_segments(base_parts);
    let file_candidate = format!("{stem}.py");
    if file_set.contains(file_candidate.as_str()) {
        return Some(file_candidate);
    }
    let init_candidate = format!("{stem}/__init__.py");
    if file_set.contains(init_candidate.as_str()) {
        return Some(init_candidate);
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn resolve_python_import(
    raw_import: &RawImport,
    leading_dots: usize,
    module_parts: &[String],
    imported_names: &[String],
    file_set: &HashSet<&str>,
    edges: &mut Vec<ImportEdge>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if leading_dots == 0 {
        let parts: Vec<&str> = module_parts.iter().map(String::as_str).collect();
        if let Some(target_file) = probe_python_module(&parts, file_set) {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
        return;
    }

    let mut base_dir = parent_segments(&raw_import.source_file);
    let ascend = leading_dots.saturating_sub(1);
    if ascend > base_dir.len() {
        diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Warning,
            stage: DiagnosticStage::Resolve,
            file_path: Some(raw_import.source_file.clone()),
            line: Some(raw_import.line),
            message: format!(
                "Relative Python import `{}` climbs above repository root",
                raw_import.specifier
            ),
        });
        return;
    }
    base_dir.truncate(base_dir.len() - ascend);

    if !module_parts.is_empty() {
        let mut combined = base_dir;
        combined.extend(module_parts.iter().map(String::as_str));
        if let Some(target_file) = probe_python_module(&combined, file_set) {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
        return;
    }

    let mut matched_any_submodule = false;
    for name in imported_names {
        let first_segment = name.split('.').next().unwrap_or(name.as_str());
        if first_segment.is_empty() {
            continue;
        }
        let mut sub_parts = base_dir.clone();
        sub_parts.push(first_segment);
        if let Some(target_file) = probe_python_module(&sub_parts, file_set) {
            matched_any_submodule = true;
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
    }

    if !matched_any_submodule {
        let init_candidate = if base_dir.is_empty() {
            "__init__.py".to_string()
        } else {
            format!("{}/__init__.py", join_segments(&base_dir))
        };
        if file_set.contains(init_candidate.as_str()) && init_candidate != raw_import.source_file {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file: init_candidate,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
    }
}

fn resolve_js_ts_import(
    raw_import: &RawImport,
    file_set: &HashSet<&str>,
    edges: &mut Vec<ImportEdge>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !(raw_import.specifier.starts_with("./") || raw_import.specifier.starts_with("../")) {
        return;
    }

    let mut stack: Vec<&str> = parent_segments(&raw_import.source_file);
    for segment in raw_import.specifier.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    diagnostics.push(Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        stage: DiagnosticStage::Resolve,
                        file_path: Some(raw_import.source_file.clone()),
                        line: Some(raw_import.line),
                        message: format!(
                            "Relative import `{}` climbs above repository root",
                            raw_import.specifier
                        ),
                    });
                    return;
                }
            }
            other => stack.push(other),
        }
    }

    if stack.is_empty() {
        return;
    }
    let normalized = join_segments(&stack);

    let has_recognized_ext = JS_TS_RECOGNIZED_EXTS
        .iter()
        .any(|ext| normalized.ends_with(ext));

    if has_recognized_ext {
        if file_set.contains(normalized.as_str()) {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file: normalized,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
        return;
    }

    for suffix in JS_TS_FALLBACK_SUFFIXES {
        let candidate = format!("{normalized}{suffix}");
        if file_set.contains(candidate.as_str()) {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file: candidate,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
            return;
        }
    }
}

fn probe_rust_module(base_parts: &[&str], file_set: &HashSet<&str>) -> Option<String> {
    if base_parts.is_empty() {
        return None;
    }
    let stem = join_segments(base_parts);
    let file_candidate = format!("{stem}.rs");
    if file_set.contains(file_candidate.as_str()) {
        return Some(file_candidate);
    }
    let mod_candidate = format!("{stem}/mod.rs");
    if file_set.contains(mod_candidate.as_str()) {
        return Some(mod_candidate);
    }
    None
}

fn probe_rust_prefix(
    base_dir: &[&str],
    rest: &[&str],
    source_file: &str,
    file_set: &HashSet<&str>,
) -> Option<String> {
    for k in (1..=rest.len()).rev() {
        let mut combined = base_dir.to_vec();
        combined.extend_from_slice(&rest[..k]);
        if let Some(target_file) = probe_rust_module(&combined, file_set) {
            if target_file != source_file {
                return Some(target_file);
            }
        }
    }
    None
}

fn find_rust_crate_src_root<'a>(source_file: &'a str, file_set: &HashSet<&str>) -> Vec<&'a str> {
    let dir_parts = parent_segments(source_file);
    if let Some(src_pos) = dir_parts.iter().rposition(|&seg| seg == "src") {
        return dir_parts[..=src_pos].to_vec();
    }
    for len in (0..=dir_parts.len()).rev() {
        let prefix = &dir_parts[..len];
        let lib_cand = if prefix.is_empty() {
            "lib.rs".to_string()
        } else {
            format!("{}/lib.rs", join_segments(prefix))
        };
        let main_cand = if prefix.is_empty() {
            "main.rs".to_string()
        } else {
            format!("{}/main.rs", join_segments(prefix))
        };
        if file_set.contains(lib_cand.as_str()) || file_set.contains(main_cand.as_str()) {
            return prefix.to_vec();
        }
    }
    dir_parts
}

fn rust_file_name(rel_path: &str) -> &str {
    rel_path.rsplit('/').next().unwrap_or(rel_path)
}

fn resolve_rust_mod(
    raw_import: &RawImport,
    module_name: &str,
    file_set: &HashSet<&str>,
    edges: &mut Vec<ImportEdge>,
) {
    let mut parts = parent_segments(&raw_import.source_file);
    parts.push(module_name);
    if let Some(target_file) = probe_rust_module(&parts, file_set) {
        if target_file != raw_import.source_file {
            edges.push(ImportEdge {
                source_file: raw_import.source_file.clone(),
                target_file,
                line: raw_import.line,
                specifier: raw_import.specifier.clone(),
            });
        }
    }
}

fn resolve_rust_use(
    raw_import: &RawImport,
    path_segments: &[String],
    file_set: &HashSet<&str>,
    edges: &mut Vec<ImportEdge>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(first) = path_segments.first().map(String::as_str) else {
        return;
    };

    let crate_root = find_rust_crate_src_root(&raw_import.source_file, file_set);

    match first {
        "crate" => {
            let rest: Vec<&str> = path_segments[1..].iter().map(String::as_str).collect();
            if let Some(target_file) =
                probe_rust_prefix(&crate_root, &rest, &raw_import.source_file, file_set)
            {
                edges.push(ImportEdge {
                    source_file: raw_import.source_file.clone(),
                    target_file,
                    line: raw_import.line,
                    specifier: raw_import.specifier.clone(),
                });
            }
        }
        "super" => {
            let super_count = path_segments
                .iter()
                .take_while(|seg| seg.as_str() == "super")
                .count();
            let rest: Vec<&str> = path_segments[super_count..]
                .iter()
                .map(String::as_str)
                .collect();

            let base_dir = parent_segments(&raw_import.source_file);
            let file_name = rust_file_name(&raw_import.source_file);
            let extra_ascend = usize::from(matches!(file_name, "mod.rs" | "lib.rs" | "main.rs"));
            let ascend = super_count.saturating_sub(1) + extra_ascend;

            if ascend > base_dir.len() || base_dir.len() - ascend < crate_root.len() {
                diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    stage: DiagnosticStage::Resolve,
                    file_path: Some(raw_import.source_file.clone()),
                    line: Some(raw_import.line),
                    message: format!(
                        "Relative Rust `use {}` ascends past crate root",
                        raw_import.specifier
                    ),
                });
                return;
            }

            let target_base = &base_dir[..base_dir.len() - ascend];
            if let Some(target_file) =
                probe_rust_prefix(target_base, &rest, &raw_import.source_file, file_set)
            {
                edges.push(ImportEdge {
                    source_file: raw_import.source_file.clone(),
                    target_file,
                    line: raw_import.line,
                    specifier: raw_import.specifier.clone(),
                });
            } else if rest.is_empty() && !target_base.is_empty() {
                if let Some(target_file) = probe_rust_module(target_base, file_set) {
                    if target_file != raw_import.source_file {
                        edges.push(ImportEdge {
                            source_file: raw_import.source_file.clone(),
                            target_file,
                            line: raw_import.line,
                            specifier: raw_import.specifier.clone(),
                        });
                    }
                }
            }
        }
        "self" => {
            let rest: Vec<&str> = path_segments[1..].iter().map(String::as_str).collect();
            let mut self_dir = parent_segments(&raw_import.source_file);
            let file_name = rust_file_name(&raw_import.source_file);
            if !matches!(file_name, "mod.rs" | "lib.rs" | "main.rs") {
                if let Some(stem) = file_name.strip_suffix(".rs") {
                    self_dir.push(stem);
                }
            }
            if let Some(target_file) =
                probe_rust_prefix(&self_dir, &rest, &raw_import.source_file, file_set)
            {
                edges.push(ImportEdge {
                    source_file: raw_import.source_file.clone(),
                    target_file,
                    line: raw_import.line,
                    specifier: raw_import.specifier.clone(),
                });
            }
        }
        _ => {}
    }
}

/// Resolves extracted [`RawCall`] sites strictly against same-file functions or
/// functions defined in files explicitly imported via verified [`ImportEdge`]s.
pub fn build_call_graph(
    symbols: &[SymbolNode],
    import_edges: &[ImportEdge],
    raw_calls: &[RawCall],
) -> Vec<CallEdge> {
    let mut caller_ids: HashMap<(&str, &str, usize), String> = HashMap::new();
    let mut funcs_by_file: HashMap<&str, HashMap<&str, String>> = HashMap::new();

    for sym in symbols {
        if sym.kind != SymbolKind::Function {
            continue;
        }
        let id = symbol_id(&sym.file_path, &sym.name, sym.start_line);
        caller_ids.insert(
            (sym.file_path.as_str(), sym.name.as_str(), sym.start_line),
            id.clone(),
        );
        funcs_by_file
            .entry(sym.file_path.as_str())
            .or_default()
            .entry(sym.name.as_str())
            .or_insert(id);
    }

    let mut imported_targets: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for edge in import_edges {
        imported_targets
            .entry(edge.source_file.as_str())
            .or_default()
            .insert(edge.target_file.as_str());
    }

    let mut call_edges = Vec::new();

    for call in raw_calls {
        let Some(caller_id) = caller_ids.get(&(
            call.source_file.as_str(),
            call.caller_name.as_str(),
            call.caller_start_line,
        )) else {
            continue;
        };

        let check_same_file =
            call.callee_qualifier.is_none() || call.callee_qualifier.as_deref() == Some("self");

        if check_same_file {
            if let Some(callee_id) = funcs_by_file
                .get(call.source_file.as_str())
                .and_then(|map| map.get(call.callee_name.as_str()))
            {
                call_edges.push(CallEdge {
                    caller_symbol_id: caller_id.clone(),
                    callee_symbol_id: callee_id.clone(),
                    callee_name: call.callee_name.clone(),
                    source_file: call.source_file.clone(),
                    target_file: call.source_file.clone(),
                    line: call.line,
                });
                continue;
            }
        }

        let Some(targets) = imported_targets.get(call.source_file.as_str()) else {
            continue;
        };

        let mut matches: Vec<(&str, &String)> = Vec::new();
        for &target_file in targets {
            if let Some(callee_id) = funcs_by_file
                .get(target_file)
                .and_then(|map| map.get(call.callee_name.as_str()))
            {
                matches.push((target_file, callee_id));
            }
        }

        if matches.is_empty() {
            continue;
        }

        let chosen = if matches.len() == 1 {
            Some(matches[0])
        } else if let Some(qual) = call.callee_qualifier.as_deref() {
            let qual_matches: Vec<(&str, &String)> = matches
                .iter()
                .copied()
                .filter(|(tf, _)| module_stem_matches(tf, qual))
                .collect();
            if qual_matches.len() == 1 {
                Some(qual_matches[0])
            } else {
                None
            }
        } else {
            None
        };

        if let Some((target_file, callee_id)) = chosen {
            call_edges.push(CallEdge {
                caller_symbol_id: caller_id.clone(),
                callee_symbol_id: callee_id.clone(),
                callee_name: call.callee_name.clone(),
                source_file: call.source_file.clone(),
                target_file: target_file.to_string(),
                line: call.line,
            });
        }
    }

    sort_call_edges(&mut call_edges);
    call_edges
}

fn module_stem_matches(rel_path: &str, qualifier: &str) -> bool {
    let file_name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    let stem = file_name.split('.').next().unwrap_or(file_name);
    if matches!(stem, "mod" | "__init__" | "index") {
        let parts: Vec<&str> = rel_path.split('/').collect();
        if parts.len() >= 2 {
            return parts[parts.len() - 2] == qualifier;
        }
    }
    stem == qualifier
}
