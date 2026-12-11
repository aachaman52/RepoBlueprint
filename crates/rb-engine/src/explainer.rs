//! Deterministic Rust code-to-plain-English explainer.
//!
//! Studies real scanned source files (AST symbols, doc comments, code behavior
//! signals inside function bodies, and verified import edges) without any LLM,
//! AI API, or non-code documentation input.

use rb_core::{
    CallEdge, FileEntry, FileExplanation, FileRole, ImportEdge, Language, ProjectSummary,
    RepoInventory, SummaryFileItem, SymbolExplanation, SymbolKind, SymbolNode,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Builds a repository-wide plain-English [`ProjectSummary`] guide derived purely
/// from scanned source code files, entry points, and verified edges.
pub fn build_project_summary(
    inventory: &RepoInventory,
    explanations: &BTreeMap<String, FileExplanation>,
    edges: &[ImportEdge],
) -> ProjectSummary {
    let mut in_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for edge in edges {
        *out_counts.entry(edge.source_file.as_str()).or_insert(0) += 1;
        *in_counts.entry(edge.target_file.as_str()).or_insert(0) += 1;
    }

    let code_langs: Vec<String> = inventory
        .language_counts
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(lang, count)| format!("{lang} ({count} files)"))
        .collect();

    let lang_phrase = if code_langs.is_empty() {
        "no recognized source code files".to_string()
    } else {
        code_langs.join(", ")
    };

    let ui_count = explanations
        .values()
        .filter(|e| e.role == FileRole::UiComponent)
        .count();
    let test_count = explanations
        .values()
        .filter(|e| e.role == FileRole::TestSuite)
        .count();

    let mut arch_parts = Vec::new();
    if inventory.language_counts.get("Rust").copied().unwrap_or(0) > 0 {
        arch_parts.push("a Rust core/CLI".to_string());
    }
    if ui_count > 0 {
        arch_parts.push(format!("{ui_count} interactive UI module(s)"));
    } else if inventory
        .language_counts
        .get("TypeScript")
        .copied()
        .unwrap_or(0)
        + inventory
            .language_counts
            .get("JavaScript")
            .copied()
            .unwrap_or(0)
        > 0
    {
        arch_parts.push("TypeScript/JavaScript modules".to_string());
    }
    if inventory
        .language_counts
        .get("Python")
        .copied()
        .unwrap_or(0)
        > 0
    {
        arch_parts.push("Python modules".to_string());
    }
    if test_count > 0 {
        arch_parts.push(format!("{test_count} test suite(s)"));
    }

    let arch_phrase = if arch_parts.is_empty() {
        "a multi-file codebase".to_string()
    } else {
        arch_parts.join(", ")
    };

    let overview = format!(
        "`{}` is {} with {} source code files ({}) connected by {} verified internal import relationship(s).",
        inventory.root_name,
        arch_phrase,
        inventory.total_files,
        lang_phrase,
        edges.len()
    );

    let mut entry_points = Vec::new();
    for exp in explanations.values() {
        if exp.role == FileRole::EntryPoint {
            entry_points.push(SummaryFileItem {
                file_path: exp.file_path.clone(),
                role: exp.role,
                reason: exp.summary.clone(),
            });
        }
    }

    let mut ranked_core: Vec<(&FileExplanation, usize, usize)> = explanations
        .values()
        .filter(|exp| exp.role != FileRole::TestSuite)
        .map(|exp| {
            let in_deg = in_counts.get(exp.file_path.as_str()).copied().unwrap_or(0);
            let out_deg = out_counts.get(exp.file_path.as_str()).copied().unwrap_or(0);
            (exp, in_deg, in_deg + out_deg)
        })
        .filter(|(_, _, total_deg)| *total_deg > 0)
        .collect();

    ranked_core.sort_by(|a, b| {
        Reverse(a.1)
            .cmp(&Reverse(b.1))
            .then(Reverse(a.2).cmp(&Reverse(b.2)))
            .then(a.0.file_path.cmp(&b.0.file_path))
    });

    let core_files: Vec<SummaryFileItem> = ranked_core
        .into_iter()
        .take(6)
        .map(|(exp, _, _)| SummaryFileItem {
            file_path: exp.file_path.clone(),
            role: exp.role,
            reason: exp.summary.clone(),
        })
        .collect();

    ProjectSummary {
        overview,
        entry_points,
        core_files,
    }
}

/// Generates deterministic plain-English [`FileExplanation`] entries for every
/// code file in `inventory`.
pub fn explain_offline(
    inventory: &RepoInventory,
    sources: &BTreeMap<String, String>,
    symbols: &[SymbolNode],
    edges: &[ImportEdge],
    call_edges: &[CallEdge],
) -> BTreeMap<String, FileExplanation> {
    let mut symbols_by_file: BTreeMap<&str, Vec<&SymbolNode>> = BTreeMap::new();
    for sym in symbols {
        symbols_by_file
            .entry(sym.file_path.as_str())
            .or_default()
            .push(sym);
    }

    let mut outgoing_by_file: BTreeMap<&str, Vec<&ImportEdge>> = BTreeMap::new();
    let mut incoming_by_file: BTreeMap<&str, Vec<&ImportEdge>> = BTreeMap::new();
    for edge in edges {
        outgoing_by_file
            .entry(edge.source_file.as_str())
            .or_default()
            .push(edge);
        incoming_by_file
            .entry(edge.target_file.as_str())
            .or_default()
            .push(edge);
    }

    let mut incoming_calls_by_file: BTreeMap<&str, Vec<&CallEdge>> = BTreeMap::new();
    for call in call_edges {
        if call.source_file != call.target_file {
            incoming_calls_by_file
                .entry(call.target_file.as_str())
                .or_default()
                .push(call);
        }
    }

    let mut explanations = BTreeMap::new();

    for entry in &inventory.files {
        let file_symbols = symbols_by_file
            .get(entry.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let outgoing = outgoing_by_file
            .get(entry.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let incoming = incoming_by_file
            .get(entry.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let incoming_calls = incoming_calls_by_file
            .get(entry.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let source = sources.get(&entry.path).map(String::as_str);

        let role = infer_role(entry, file_symbols, outgoing, incoming);
        let behavior_clues = source.map(detect_behavior_clues).unwrap_or_default();
        let symbol_summaries = build_symbol_summaries(entry, source, file_symbols);
        let summary = build_file_summary(
            entry,
            role,
            source,
            &behavior_clues,
            file_symbols,
            outgoing,
            incoming,
        );
        let how_it_works = build_how_it_works(
            entry,
            role,
            &behavior_clues,
            file_symbols,
            outgoing,
            incoming,
        );
        let edit_impact = build_edit_impact(role, incoming, incoming_calls);

        explanations.insert(
            entry.path.clone(),
            FileExplanation {
                file_path: entry.path.clone(),
                role,
                summary,
                how_it_works,
                edit_impact,
                symbol_summaries,
            },
        );
    }

    explanations
}

/// Infers a human-friendly [`FileRole`] deterministically from path, language,
/// symbol composition, and graph connectivity.
pub fn infer_role(
    entry: &FileEntry,
    symbols: &[&SymbolNode],
    outgoing: &[&ImportEdge],
    incoming: &[&ImportEdge],
) -> FileRole {
    let lower = entry.path.to_ascii_lowercase();
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);

    if file_name.ends_with(".config.js")
        || file_name.ends_with(".config.mjs")
        || file_name.ends_with(".config.cjs")
        || file_name.ends_with(".config.ts")
        || file_name.ends_with(".config.mts")
        || file_name.ends_with(".config.cts")
    {
        return FileRole::Configuration;
    }

    if lower.contains("/tests/")
        || lower.starts_with("tests/")
        || file_name.contains("_test.")
        || file_name.contains(".test.")
        || file_name.contains(".spec.")
        || file_name.starts_with("test_")
        || file_name.ends_with("_tests.rs")
    {
        return FileRole::TestSuite;
    }

    if matches!(
        file_name,
        "main.rs"
            | "main.py"
            | "__main__.py"
            | "index.ts"
            | "index.tsx"
            | "index.js"
            | "index.jsx"
            | "app.ts"
            | "app.tsx"
            | "main.tsx"
    ) || (file_name == "lib.rs" && !outgoing.is_empty() && incoming.is_empty())
    {
        return FileRole::EntryPoint;
    }

    if file_name.ends_with(".tsx")
        || file_name.ends_with(".jsx")
        || lower.contains("/components/")
        || lower.contains("/ui/")
        || lower.contains("/pages/")
        || lower.contains("/views/")
    {
        return FileRole::UiComponent;
    }

    if lower.contains("context_pack")
        || lower.contains("export")
        || lower.contains("render")
        || lower.contains("output")
        || lower.contains("generator")
        || lower.contains("formatter")
    {
        return FileRole::OutputGenerator;
    }

    let type_like_count = symbols
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                SymbolKind::Struct | SymbolKind::Enum | SymbolKind::Interface | SymbolKind::Trait
            )
        })
        .count();

    if lower.contains("types")
        || lower.contains("model")
        || lower.contains("schema")
        || lower.contains("rb-core")
        || (!symbols.is_empty() && type_like_count * 2 >= symbols.len())
    {
        return FileRole::DataModels;
    }

    FileRole::CorePipeline
}

fn detect_behavior_clues(snippet: &str) -> Vec<&'static str> {
    let mut clues = Vec::new();
    if snippet.contains("clap::") || snippet.contains("Parser") && snippet.contains("Subcommand") {
        clues.push("parses command-line arguments and coordinates execution");
    }
    if snippet.contains("WalkBuilder")
        || snippet.contains("fs::read")
        || snippet.contains("fs::write")
    {
        clues.push("reads or writes files on disk safely");
    }
    if snippet.contains("tree_sitter") || snippet.contains("parser.parse") {
        clues.push("parses source code syntax trees with Tree-sitter");
    }
    if snippet.contains("DiGraph") || snippet.contains("dagre") || snippet.contains("ReactFlow") {
        clues.push("builds or lays out dependency graph nodes and edges");
    }
    if snippet.contains("serde_json")
        || snippet.contains("JSON.parse")
        || snippet.contains("JSON.stringify")
    {
        clues.push("serializes or validates structured JSON data");
    }
    if snippet.contains("blake3") {
        clues.push("computes blake3 file content fingerprints");
    }
    if snippet.contains("useState") || snippet.contains("useEffect") || snippet.contains("useMemo")
    {
        clues.push("manages interactive React state and UI updates");
    }
    if snippet.contains("return (")
        && (snippet.contains("<div") || snippet.contains("<aside") || snippet.contains("<header"))
    {
        clues.push("renders interactive UI markup and controls");
    }
    if snippet.contains("FileReader") || snippet.contains("fetch(") {
        clues.push("loads JSON bundle data inside the browser");
    }
    if snippet.contains("#[test]") || snippet.contains("assert_eq!") || snippet.contains("assert!")
    {
        clues.push("runs automated verification assertions");
    }
    clues
}

fn build_file_summary(
    entry: &FileEntry,
    role: FileRole,
    source: Option<&str>,
    behavior_clues: &[&'static str],
    symbols: &[&SymbolNode],
    outgoing: &[&ImportEdge],
    incoming: &[&ImportEdge],
) -> String {
    let file_name = short_name(&entry.path);
    let module_doc = source.and_then(|s| extract_module_doc(s, entry.language));
    if let Some(doc) = module_doc {
        let caller_note = match unique_sources(incoming).len() {
            0 => String::new(),
            1 => format!(
                " Used directly by {}.",
                short_name(unique_sources(incoming)[0])
            ),
            n => format!(" Shared across {n} other code files."),
        };
        return format!("{doc}{caller_note}");
    }

    let role_phrase = match role {
        FileRole::EntryPoint => "acts as an entry point that starts and wires components together",
        FileRole::CorePipeline => "implements core processing logic",
        FileRole::DataModels => "defines shared data structures and validation rules",
        FileRole::UiComponent => "renders interactive UI components",
        FileRole::OutputGenerator => "formats and generates output artifacts",
        FileRole::TestSuite => "verifies behavior with automated tests",
        FileRole::Configuration => "configures tooling or build behavior",
    };

    let clue_phrase = if behavior_clues.is_empty() {
        String::new()
    } else {
        format!(
            " It {}.",
            behavior_clues
                .iter()
                .take(2)
                .copied()
                .collect::<Vec<_>>()
                .join(" and ")
        )
    };

    let sym_phrase = if symbols.is_empty() {
        "with no top-level exported symbols".to_string()
    } else {
        let names: Vec<&str> = symbols.iter().take(3).map(|s| s.name.as_str()).collect();
        if symbols.len() <= 3 {
            format!("defining {}", names.join(", "))
        } else {
            format!(
                "defining {} symbols including {}",
                symbols.len(),
                names.join(", ")
            )
        }
    };

    let flow_phrase = match (outgoing.len(), incoming.len()) {
        (0, 0) => String::new(),
        (out_n, 0) => format!(" Connects to {out_n} internal import(s)."),
        (0, in_n) => format!(" Imported by {in_n} place(s) in the project."),
        (out_n, in_n) => {
            format!(" Connects {out_n} internal import(s) and serves {in_n} incoming reference(s).")
        }
    };

    format!(
        "{file_name} ({}) {role_phrase}, {sym_phrase}.{clue_phrase}{flow_phrase}",
        entry.language
    )
}

fn build_how_it_works(
    entry: &FileEntry,
    role: FileRole,
    behavior_clues: &[&'static str],
    symbols: &[&SymbolNode],
    outgoing: &[&ImportEdge],
    incoming: &[&ImportEdge],
) -> Vec<String> {
    let mut bullets = Vec::new();

    if !behavior_clues.is_empty() {
        let joined = behavior_clues
            .iter()
            .take(3)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        bullets.push(format!("In the code body, it {joined}."));
    }

    if symbols.is_empty() {
        bullets.push(format!(
            "Contains {} code with no top-level functions, classes, or types extracted.",
            entry.language
        ));
    } else {
        let preview: Vec<String> = symbols
            .iter()
            .take(4)
            .map(|s| format!("`{}` ({})", s.name, s.kind.as_str().to_lowercase()))
            .collect();
        let extra = if symbols.len() > 4 {
            format!(" and {} more", symbols.len() - 4)
        } else {
            String::new()
        };
        bullets.push(format!(
            "Exposes {} top-level definition(s): {}{extra}.",
            symbols.len(),
            preview.join(", ")
        ));
    }

    let targets = unique_targets(outgoing);
    if targets.is_empty() {
        bullets.push(
            "Does not import other code files inside this repository (self-contained or external libs only).".to_string(),
        );
    } else {
        let names: Vec<&str> = targets.iter().take(4).map(|p| short_name(p)).collect();
        let extra = if targets.len() > 4 {
            format!(" (+{} more)", targets.len() - 4)
        } else {
            String::new()
        };
        bullets.push(format!(
            "Pulls in helpers or types from {}{extra}.",
            names.join(", ")
        ));
    }

    let callers = unique_sources(incoming);
    if callers.is_empty() {
        let tail = match role {
            FileRole::EntryPoint => "Acts as a top-level starting point rather than a library.",
            FileRole::TestSuite => "Runs as an automated test suite.",
            _ => "No other code file imports it directly.",
        };
        bullets.push(tail.to_string());
    } else {
        let names: Vec<&str> = callers.iter().take(4).map(|p| short_name(p)).collect();
        let extra = if callers.len() > 4 {
            format!(" (+{} more)", callers.len() - 4)
        } else {
            String::new()
        };
        bullets.push(format!("Feeds directly into {}{extra}.", names.join(", ")));
    }

    bullets
}

fn build_edit_impact(
    role: FileRole,
    incoming: &[&ImportEdge],
    incoming_calls: &[&CallEdge],
) -> String {
    let callers = unique_sources(incoming);
    if callers.is_empty() && incoming_calls.is_empty() {
        return match role {
            FileRole::EntryPoint => {
                "Safe for other modules — nothing imports this file, though changes directly affect how the app starts up.".to_string()
            }
            FileRole::TestSuite => {
                "Safe to edit — test file only, so runtime code is unaffected.".to_string()
            }
            _ => "Safe to edit — no other code files import or call functions in this file yet."
                .to_string(),
        };
    }

    let unique_calling_fns: BTreeSet<&str> = incoming_calls
        .iter()
        .map(|c| c.caller_symbol_id.as_str())
        .collect();
    let call_files: BTreeSet<&str> = incoming_calls
        .iter()
        .map(|c| short_name(&c.source_file))
        .collect();

    if !unique_calling_fns.is_empty() {
        let file_list: Vec<&str> = call_files.iter().copied().take(4).collect();
        let more = if call_files.len() > 4 {
            format!(" (+{} more)", call_files.len() - 4)
        } else {
            String::new()
        };
        let fn_count = unique_calling_fns.len();
        let (fn_word, call_verb) = if fn_count == 1 {
            ("function", "calls")
        } else {
            ("functions", "call")
        };
        return format!(
            "{fn_count} {fn_word} in {}{more} directly {call_verb} functions in this file ({} call site(s)). Changing function signatures or return types here can break those callers.",
            file_list.join(" and "),
            incoming_calls.len()
        );
    }

    let shown: Vec<&str> = callers.iter().take(4).map(|p| short_name(p)).collect();
    let more = if callers.len() > 4 {
        format!(" and {} more", callers.len() - 4)
    } else {
        String::new()
    };

    format!(
        "Imported by {}{more}. Changing exported types, names, or signatures here can affect those dependents.",
        shown.join(", ")
    )
}

fn build_symbol_summaries(
    entry: &FileEntry,
    source: Option<&str>,
    symbols: &[&SymbolNode],
) -> Vec<SymbolExplanation> {
    let lines: Vec<&str> = source.map(|s| s.lines().collect()).unwrap_or_default();

    symbols
        .iter()
        .map(|sym| {
            let doc = if lines.is_empty() {
                None
            } else {
                extract_symbol_doc(&lines, sym.start_line, entry.language)
            };
            let body_slice =
                if !lines.is_empty() && sym.start_line >= 1 && sym.start_line <= lines.len() {
                    let end = sym.end_line.min(lines.len());
                    Some(lines[sym.start_line - 1..end].join("\n"))
                } else {
                    None
                };
            let summary = doc.unwrap_or_else(|| {
                humanize_symbol_from_code(
                    &sym.name,
                    sym.kind,
                    entry.path.as_str(),
                    body_slice.as_deref(),
                )
            });
            SymbolExplanation {
                name: sym.name.clone(),
                kind: sym.kind,
                start_line: sym.start_line,
                end_line: sym.end_line,
                summary,
            }
        })
        .collect()
}

fn extract_module_doc(source: &str, language: Language) -> Option<String> {
    let mut collected = Vec::new();
    match language {
        Language::Rust => {
            for line in source.lines().take(12) {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("//!") {
                    let clean = clean_doc_fragment(rest);
                    if !clean.is_empty() {
                        collected.push(clean);
                    }
                } else if trimmed.is_empty() && collected.is_empty() {
                    continue;
                } else {
                    break;
                }
            }
        }
        Language::Python => {
            let mut lines = source.lines().map(str::trim);
            while let Some(line) = lines.next() {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(inner) = strip_triple_quoted_start(line) {
                    if !inner.is_empty() {
                        collected.push(inner);
                    }
                    if !ends_triple_quoted(line) {
                        for next_line in lines.by_ref() {
                            let part = next_line
                                .trim_end_matches("\"\"\"")
                                .trim_end_matches("'''")
                                .trim();
                            if !part.is_empty() {
                                collected.push(clean_doc_fragment(part));
                            }
                            if next_line.contains("\"\"\"") || next_line.contains("'''") {
                                break;
                            }
                        }
                    }
                }
                break;
            }
        }
        Language::JavaScript | Language::TypeScript => {
            let mut in_block = false;
            for line in source.lines().take(15) {
                let trimmed = line.trim();
                if !in_block {
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Some(rest) = trimmed.strip_prefix("/**") {
                        in_block = true;
                        let body = rest.trim_end_matches("*/").trim();
                        let clean = clean_doc_fragment(body.trim_start_matches('*'));
                        if !clean.is_empty() {
                            collected.push(clean);
                        }
                        if trimmed.ends_with("*/") {
                            break;
                        }
                    } else {
                        break;
                    }
                } else {
                    let end = trimmed.contains("*/");
                    let body = trimmed.trim_end_matches("*/").trim_start_matches('*');
                    let clean = clean_doc_fragment(body);
                    if !clean.is_empty() {
                        collected.push(clean);
                    }
                    if end {
                        break;
                    }
                }
            }
        }
    }

    if collected.is_empty() {
        None
    } else {
        Some(truncate_sentence(&collected.join(" "), 220))
    }
}

fn extract_symbol_doc(lines: &[&str], start_line: usize, language: Language) -> Option<String> {
    if start_line == 0 || start_line > lines.len() {
        return None;
    }

    if language == Language::Python {
        let end_probe = (start_line + 3).min(lines.len());
        for line in &lines[start_line..end_probe] {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(inner) = strip_triple_quoted_start(trimmed) {
                let cleaned = clean_doc_fragment(&inner);
                if !cleaned.is_empty() {
                    return Some(truncate_sentence(&cleaned, 180));
                }
            }
            break;
        }
    }

    let mut collected = Vec::new();
    let mut idx = start_line.saturating_sub(2);
    let mut in_jsdoc = false;

    if start_line >= 2 {
        loop {
            let trimmed = lines[idx].trim();
            match language {
                Language::Rust => {
                    if let Some(rest) = trimmed.strip_prefix("///") {
                        let clean = clean_doc_fragment(rest);
                        if !clean.is_empty() {
                            collected.push(clean);
                        }
                    } else if trimmed.starts_with("#[") {
                        // Skip attributes above item.
                    } else {
                        break;
                    }
                }
                Language::JavaScript | Language::TypeScript => {
                    if !in_jsdoc && trimmed.ends_with("*/") {
                        in_jsdoc = true;
                        let body = trimmed
                            .trim_start_matches("/**")
                            .trim_start_matches("/*")
                            .trim_end_matches("*/")
                            .trim_start_matches('*');
                        let clean = clean_doc_fragment(body);
                        if !clean.is_empty() && !clean.starts_with('@') {
                            collected.push(clean);
                        }
                        if trimmed.starts_with("/**") || trimmed.starts_with("/*") {
                            break;
                        }
                    } else if in_jsdoc {
                        let start_found = trimmed.starts_with("/**") || trimmed.starts_with("/*");
                        let body = trimmed
                            .trim_start_matches("/**")
                            .trim_start_matches("/*")
                            .trim_start_matches('*');
                        let clean = clean_doc_fragment(body);
                        if !clean.is_empty() && !clean.starts_with('@') {
                            collected.push(clean);
                        }
                        if start_found {
                            break;
                        }
                    } else if let Some(rest) = trimmed.strip_prefix("//") {
                        let clean = clean_doc_fragment(rest);
                        if !clean.is_empty() {
                            collected.push(clean);
                        }
                    } else {
                        break;
                    }
                }
                Language::Python => {
                    if let Some(rest) = trimmed.strip_prefix('#') {
                        let clean = clean_doc_fragment(rest);
                        if !clean.is_empty() {
                            collected.push(clean);
                        }
                    } else if trimmed.starts_with('@') {
                        // Skip decorators.
                    } else {
                        break;
                    }
                }
            }

            if idx == 0 {
                break;
            }
            idx -= 1;
        }
    }

    if collected.is_empty() {
        None
    } else {
        collected.reverse();
        Some(truncate_sentence(&collected.join(" "), 180))
    }
}

fn strip_triple_quoted_start(line: &str) -> Option<String> {
    let trimmed = line.trim();
    for quote in ["\"\"\"", "'''"] {
        if let Some(rest) = trimmed.strip_prefix(quote) {
            let body = rest.strip_suffix(quote).unwrap_or(rest).trim();
            return Some(body.to_string());
        }
    }
    None
}

fn ends_triple_quoted(line: &str) -> bool {
    let trimmed = line.trim();
    (trimmed.starts_with("\"\"\"") && trimmed.len() >= 6 && trimmed.ends_with("\"\"\""))
        || (trimmed.starts_with("'''") && trimmed.len() >= 6 && trimmed.ends_with("'''"))
}

fn clean_doc_fragment(raw: &str) -> String {
    raw.trim()
        .replace("[`", "")
        .replace("`]", "")
        .replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_sentence(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{}...", prefix.trim_end())
}

fn humanize_symbol_from_code(
    name: &str,
    kind: SymbolKind,
    file_path: &str,
    body_slice: Option<&str>,
) -> String {
    let words = split_identifier_words(name);
    let lower_path = file_path.to_ascii_lowercase();
    let is_ui = lower_path.ends_with(".tsx") || lower_path.ends_with(".jsx");
    let starts_upper = name.chars().next().is_some_and(char::is_uppercase);
    let clues = body_slice.map(detect_behavior_clues).unwrap_or_default();

    let clue_suffix = if clues.is_empty() {
        String::new()
    } else {
        format!(" ({})", clues[0])
    };

    match kind {
        SymbolKind::Function => {
            if is_ui && starts_upper {
                format!("UI component rendering the {words} view{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("handle ") {
                format!("Handles the {rest} interaction{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("build ") {
                format!("Builds and returns {rest}{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("render ") {
                format!("Formats or renders {rest}{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("parse ") {
                format!("Parses {rest} from input code or data{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("resolve ") {
                format!("Resolves {rest} within the project{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("extract ") {
                format!("Extracts {rest} from parsed syntax{clue_suffix}.")
            } else if let Some(rest) = words.strip_prefix("validate ") {
                format!("Validates {rest} and checks required fields{clue_suffix}.")
            } else if name == "main" {
                format!("Application startup entry point{clue_suffix}.")
            } else {
                format!("Function handling {words}{clue_suffix}.")
            }
        }
        SymbolKind::Struct => format!("Data structure holding {words} fields."),
        SymbolKind::Class => format!("Class encapsulating {words} state and behavior."),
        SymbolKind::Enum => format!("Lists the possible {words} options."),
        SymbolKind::Interface | SymbolKind::Trait => {
            format!("Defines the shared contract and shape for {words}.")
        }
    }
}

fn split_identifier_words(ident: &str) -> String {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = ident.chars().collect();

    for (idx, &ch) in chars.iter().enumerate() {
        if ch == '_' || ch == '-' {
            if !current.is_empty() {
                words.push(current.to_ascii_lowercase());
                current.clear();
            }
            continue;
        }
        let prev_lower = idx > 0 && chars[idx - 1].is_ascii_lowercase();
        let next_lower = idx + 1 < chars.len() && chars[idx + 1].is_ascii_lowercase();
        if ch.is_ascii_uppercase() && !current.is_empty() && (prev_lower || next_lower) {
            words.push(current.to_ascii_lowercase());
            current.clear();
        }
        current.push(ch);
    }
    if !current.is_empty() {
        words.push(current.to_ascii_lowercase());
    }

    if words.is_empty() {
        ident.to_string()
    } else {
        words.join(" ")
    }
}

fn short_name(rel_path: &str) -> &str {
    rel_path.rsplit('/').next().unwrap_or(rel_path)
}

fn unique_targets<'a>(edges: &[&'a ImportEdge]) -> Vec<&'a str> {
    let set: BTreeSet<&'a str> = edges.iter().map(|e| e.target_file.as_str()).collect();
    set.into_iter().collect()
}

fn unique_sources<'a>(edges: &[&'a ImportEdge]) -> Vec<&'a str> {
    let set: BTreeSet<&'a str> = edges.iter().map(|e| e.source_file.as_str()).collect();
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rb_core::Language;

    #[test]
    fn offline_explainer_extracts_doc_comments_and_blast_radius() {
        let inventory = RepoInventory {
            root_name: "demo".to_string(),
            total_files: 2,
            language_counts: BTreeMap::from([("Rust".to_string(), 2)]),
            files: vec![
                FileEntry {
                    path: "src/lib.rs".to_string(),
                    language: Language::Rust,
                    size_bytes: 50,
                    blake3_hash: "a".repeat(64),
                },
                FileEntry {
                    path: "src/parser.rs".to_string(),
                    language: Language::Rust,
                    size_bytes: 120,
                    blake3_hash: "b".repeat(64),
                },
            ],
            diagnostics: Vec::new(),
        };

        let sources = BTreeMap::from([
            ("src/lib.rs".to_string(), "pub mod parser;\n".to_string()),
            (
                "src/parser.rs".to_string(),
                "//! Reads source text into structured symbols.\n\n/// Parses a single source file safely.\npub fn parse_file() {}\n".to_string(),
            ),
        ]);

        let symbols = vec![SymbolNode {
            file_path: "src/parser.rs".to_string(),
            name: "parse_file".to_string(),
            kind: SymbolKind::Function,
            start_line: 4,
            end_line: 4,
        }];

        let edges = vec![ImportEdge {
            source_file: "src/lib.rs".to_string(),
            target_file: "src/parser.rs".to_string(),
            line: 1,
            specifier: "mod parser".to_string(),
        }];

        let explained = explain_offline(&inventory, &sources, &symbols, &edges, &[]);
        let parser_exp = explained.get("src/parser.rs").expect("parser explanation");

        assert_eq!(parser_exp.role, FileRole::CorePipeline);
        assert!(parser_exp
            .summary
            .contains("Reads source text into structured symbols."));
        assert!(parser_exp.edit_impact.contains("Imported by lib.rs."));
        assert_eq!(parser_exp.symbol_summaries.len(), 1);
        assert_eq!(
            parser_exp.symbol_summaries[0].summary,
            "Parses a single source file safely."
        );
    }
}
