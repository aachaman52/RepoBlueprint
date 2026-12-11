//! Step 5: Deterministic 3-tier `AGENTS.md` context pack generator.

use rb_core::{AnalysisOutput, ContextPromptPack, RankedModule, SymbolNode};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Renders a deterministic, Markdown-escaped 3-tier `AGENTS.md` context pack
/// from [`AnalysisOutput`] and graph-derived [`RankedModule`] rankings.
pub fn render_agents_md(output: &AnalysisOutput, ranked_modules: &[RankedModule]) -> String {
    let mut out = String::new();
    let root_label = sanitize_inline_text(&output.inventory.root_name);

    let _ = writeln!(out, "# AGENTS.md — {root_label}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "> Generated deterministically by RepoBlueprint (`v0.1.0`) — 100% static, offline analysis."
    );
    let _ = writeln!(out);

    // Tier 0: Repo Inventory
    let _ = writeln!(out, "## Tier 0: Repo Inventory");
    let _ = writeln!(out);
    let _ = writeln!(out, "- **Repository Root:** `{root_label}`");
    let _ = writeln!(
        out,
        "- **Total Scanned Files:** {}",
        output.inventory.total_files
    );
    let _ = writeln!(
        out,
        "- **Total Extracted Symbols:** {}",
        output.symbols.len()
    );
    let _ = writeln!(
        out,
        "- **Total Verified Import Edges:** {}",
        output.edges.len()
    );
    let _ = writeln!(out, "- **Diagnostics:** {}", output.diagnostics.len());
    let _ = writeln!(out);

    if !output.inventory.language_counts.is_empty() {
        let _ = writeln!(out, "### Language Breakdown");
        let _ = writeln!(out);
        let _ = writeln!(out, "| Language | Files |");
        let _ = writeln!(out, "| :--- | ---: |");
        for (language, count) in &output.inventory.language_counts {
            let safe_lang = escape_table_cell(language);
            let _ = writeln!(out, "| {safe_lang} | {count} |");
        }
        let _ = writeln!(out);
    }

    // Tier 1: Top-Imported Modules
    let _ = writeln!(out, "## Tier 1: Top-Imported Modules");
    let _ = writeln!(out);
    let imported: Vec<&RankedModule> = ranked_modules.iter().filter(|m| m.in_degree > 0).collect();
    if imported.is_empty() {
        let _ = writeln!(out, "No verified internal file-to-file import edges found.");
    } else {
        let _ = writeln!(out, "| Rank | Module Path | Incoming Imports |");
        let _ = writeln!(out, "| ---: | :--- | ---: |");
        for (idx, module) in imported.iter().enumerate() {
            let safe_path = escape_inline_code(&module.path);
            let _ = writeln!(
                out,
                "| {} | `{}` | {} |",
                idx + 1,
                safe_path,
                module.in_degree
            );
        }
    }
    let _ = writeln!(out);

    // Tier 2: Symbol Map
    let _ = writeln!(out, "## Tier 2: Symbol Map");
    let _ = writeln!(out);
    if output.symbols.is_empty() {
        let _ = writeln!(out, "No top-level P0 symbols extracted.");
    } else {
        let mut by_file: BTreeMap<&str, Vec<&SymbolNode>> = BTreeMap::new();
        for sym in &output.symbols {
            by_file.entry(sym.file_path.as_str()).or_default().push(sym);
        }
        for (file_path, syms) in by_file {
            let safe_file = escape_inline_code(file_path);
            let _ = writeln!(out, "### `{safe_file}`");
            let _ = writeln!(out);
            for sym in syms {
                let safe_name = escape_inline_code(&sym.name);
                let _ = writeln!(
                    out,
                    "- `{}` ({}, L{}-L{})",
                    safe_name, sym.kind, sym.start_line, sym.end_line
                );
            }
            let _ = writeln!(out);
        }
    }

    out
}

fn sanitize_inline_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '`' | '\\' | '<' | '>' => '_',
            _ => c,
        })
        .collect()
}

fn escape_inline_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '`' => '\'',
            '|' => '/',
            _ => c,
        })
        .collect()
}

fn escape_table_cell(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '|' => '/',
            '`' => '\'',
            _ => c,
        })
        .collect()
}

/// Renders deterministic whole-codebase AI context prompts across three token-budget tiers
/// (`compact`, `standard`, `full`) from verified [`AnalysisOutput`] facts.
pub fn render_ai_prompt_pack(
    output: &AnalysisOutput,
    ranked_modules: &[RankedModule],
) -> ContextPromptPack {
    let root_label = sanitize_inline_text(&output.inventory.root_name);
    let mut base = String::new();

    let _ = writeln!(base, "# Codebase Context — {root_label}");
    let _ = writeln!(base);
    let _ = writeln!(
        base,
        "> **Grounding Rule:** Rely strictly on these verified code facts; do not invent files, symbols, or relationships that are not listed below."
    );
    let _ = writeln!(base);

    if let Some(summary) = &output.project_summary {
        let _ = writeln!(base, "## Project Overview");
        let _ = writeln!(base, "{}", sanitize_inline_text(&summary.overview));
        let _ = writeln!(base);

        if !summary.entry_points.is_empty() {
            let _ = writeln!(base, "## Entry Points");
            for ep in &summary.entry_points {
                let _ = writeln!(
                    base,
                    "- `{}` ({}): {}",
                    escape_inline_code(&ep.file_path),
                    ep.role.as_str(),
                    sanitize_inline_text(&ep.reason)
                );
            }
            let _ = writeln!(base);
        }

        if !summary.core_files.is_empty() {
            let _ = writeln!(base, "## Top Core Files");
            for cf in &summary.core_files {
                let _ = writeln!(
                    base,
                    "- `{}` ({}): {}",
                    escape_inline_code(&cf.file_path),
                    cf.role.as_str(),
                    sanitize_inline_text(&cf.reason)
                );
            }
            let _ = writeln!(base);
        }
    } else if !ranked_modules.is_empty() {
        let _ = writeln!(base, "## Top Core Files");
        for m in ranked_modules.iter().take(10) {
            let _ = writeln!(
                base,
                "- `{}` ({} incoming imports)",
                escape_inline_code(&m.path),
                m.in_degree
            );
        }
        let _ = writeln!(base);
    }

    let _ = writeln!(base, "## File Map");
    for file in &output.inventory.files {
        if let Some(exp) = output.explanations.get(&file.path) {
            let _ = writeln!(
                base,
                "- `{}` [{}]: {}",
                escape_inline_code(&file.path),
                exp.role.as_str(),
                sanitize_inline_text(&exp.summary)
            );
        } else {
            let _ = writeln!(
                base,
                "- `{}` [{}]",
                escape_inline_code(&file.path),
                file.language
            );
        }
    }
    let _ = writeln!(base);

    let compact = base.clone();

    // Standard tier adds imports, cross-file calls, per-file details, diagnostics, and task footer.
    let mut standard_body = base;

    if !output.edges.is_empty() {
        let _ = writeln!(standard_body, "## File Dependencies (Imports)");
        for edge in &output.edges {
            let _ = writeln!(
                standard_body,
                "- `{}` -> `{}`",
                escape_inline_code(&edge.source_file),
                escape_inline_code(&edge.target_file)
            );
        }
        let _ = writeln!(standard_body);
    }

    let cross_file_calls: Vec<_> = output
        .call_edges
        .iter()
        .filter(|c| c.source_file != c.target_file)
        .collect();
    if !cross_file_calls.is_empty() {
        let _ = writeln!(standard_body, "## Cross-File Function Calls");
        for call in cross_file_calls {
            let caller_name = call
                .caller_symbol_id
                .split("::")
                .nth(1)
                .unwrap_or(&call.caller_symbol_id);
            let _ = writeln!(
                standard_body,
                "- `{}` (`{}`) -> `{}` (`{}`)",
                escape_inline_code(caller_name),
                escape_inline_code(&call.source_file),
                escape_inline_code(&call.callee_name),
                escape_inline_code(&call.target_file)
            );
        }
        let _ = writeln!(standard_body);
    }

    let mut symbols_by_file: BTreeMap<&str, Vec<&SymbolNode>> = BTreeMap::new();
    for sym in &output.symbols {
        symbols_by_file
            .entry(sym.file_path.as_str())
            .or_default()
            .push(sym);
    }

    let _ = writeln!(standard_body, "## File Details");
    for file in &output.inventory.files {
        let _ = writeln!(standard_body, "### `{}`", escape_inline_code(&file.path));
        if let Some(exp) = output.explanations.get(&file.path) {
            if !exp.how_it_works.is_empty() {
                let _ = writeln!(standard_body, "**How It Works:**");
                for step in &exp.how_it_works {
                    let _ = writeln!(standard_body, "- {}", sanitize_inline_text(step));
                }
            }
            let _ = writeln!(
                standard_body,
                "**Before You Edit:** {}",
                sanitize_inline_text(&exp.edit_impact)
            );
        }
        if let Some(syms) = symbols_by_file.get(file.path.as_str()) {
            let _ = writeln!(standard_body, "**Symbols:**");
            for sym in syms {
                let _ = writeln!(
                    standard_body,
                    "- `{}` ({}, L{}–L{})",
                    escape_inline_code(&sym.name),
                    sym.kind.as_str(),
                    sym.start_line,
                    sym.end_line
                );
            }
        }
        let _ = writeln!(standard_body);
    }

    if !output.diagnostics.is_empty() {
        let _ = writeln!(standard_body, "## Diagnostics");
        for diag in &output.diagnostics {
            let loc = match (&diag.file_path, diag.line) {
                (Some(p), Some(l)) => format!("{}:L{}", escape_inline_code(p), l),
                (Some(p), None) => escape_inline_code(p),
                _ => "repository".to_string(),
            };
            let _ = writeln!(
                standard_body,
                "- [{:?} · {:?}] `{}`: {}",
                diag.severity,
                diag.stage,
                loc,
                sanitize_inline_text(&diag.message)
            );
        }
        let _ = writeln!(standard_body);
    }

    // Full tier appends symbol summaries and line-numbered import/call details.
    let mut full_body = standard_body.clone();
    let _ = writeln!(full_body, "## Detailed Symbol Summaries & Line References");
    for file in &output.inventory.files {
        let exp = output.explanations.get(&file.path);
        let file_imports: Vec<_> = output
            .edges
            .iter()
            .filter(|e| e.source_file == file.path)
            .collect();
        let file_calls: Vec<_> = output
            .call_edges
            .iter()
            .filter(|c| c.source_file == file.path)
            .collect();
        let has_sym_summaries = exp.is_some_and(|e| !e.symbol_summaries.is_empty());

        if !has_sym_summaries && file_imports.is_empty() && file_calls.is_empty() {
            continue;
        }

        let _ = writeln!(full_body, "### `{}`", escape_inline_code(&file.path));
        if let Some(exp) = exp {
            for sym in &exp.symbol_summaries {
                let _ = writeln!(
                    full_body,
                    "- `{}` ({}, L{}–L{}): {}",
                    escape_inline_code(&sym.name),
                    sym.kind.as_str(),
                    sym.start_line,
                    sym.end_line,
                    sanitize_inline_text(&sym.summary)
                );
            }
        }
        for edge in file_imports {
            let _ = writeln!(
                full_body,
                "- Import L{}: `{}` -> `{}` (`{}`)",
                edge.line,
                escape_inline_code(&edge.source_file),
                escape_inline_code(&edge.target_file),
                escape_inline_code(&edge.specifier)
            );
        }
        for call in file_calls {
            let caller_name = call
                .caller_symbol_id
                .split("::")
                .nth(1)
                .unwrap_or(&call.caller_symbol_id);
            let _ = writeln!(
                full_body,
                "- Call L{}: `{}` -> `{}` (`{}`)",
                call.line,
                escape_inline_code(caller_name),
                escape_inline_code(&call.callee_name),
                escape_inline_code(&call.target_file)
            );
        }
        let _ = writeln!(full_body);
    }

    const TASK_FOOTER: &str =
        "---\n### My Task\n[Describe what you want to build, debug, or refactor here]\n";
    standard_body.push_str(TASK_FOOTER);
    full_body.push_str(TASK_FOOTER);

    ContextPromptPack {
        compact,
        standard: standard_body,
        full: full_body,
    }
}
