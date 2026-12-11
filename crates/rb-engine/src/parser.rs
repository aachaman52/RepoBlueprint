//! Steps 2–3: Tree-sitter CST parsing, top-level symbol extraction, static import extraction,
//! and call-site extraction inside top-level functions.

use rb_core::{
    sort_diagnostics, sort_symbols, Diagnostic, DiagnosticSeverity, DiagnosticStage, FileEntry,
    Language, SymbolKind, SymbolNode,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tree_sitter::{Language as TsLanguage, Node, Parser};

/// Raw static import extracted from a supported source file prior to repository resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawImport {
    pub source_file: String,
    pub language: Language,
    pub line: usize,
    pub specifier: String,
    pub kind: RawImportKind,
}

/// Language-specific parsed components of a static import statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RawImportKind {
    Python {
        leading_dots: usize,
        module_parts: Vec<String>,
        imported_names: Vec<String>,
    },
    JsTs,
    RustMod {
        module_name: String,
    },
    RustUse {
        path_segments: Vec<String>,
    },
}

/// Raw function call site extracted from inside a top-level function body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawCall {
    pub source_file: String,
    pub caller_name: String,
    pub caller_start_line: usize,
    pub callee_name: String,
    pub callee_qualifier: Option<String>,
    pub line: usize,
}

/// Per-file parse output used both directly and for `blake3` incremental caching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SingleFileParse {
    pub symbols: Vec<SymbolNode>,
    pub raw_imports: Vec<RawImport>,
    pub raw_calls: Vec<RawCall>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Output produced by [`parse_sources`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    pub symbols: Vec<SymbolNode>,
    pub raw_imports: Vec<RawImport>,
    pub raw_calls: Vec<RawCall>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses a single validated source file with the provided Tree-sitter [`Parser`].
pub fn parse_single_file(entry: &FileEntry, source: &str, parser: &mut Parser) -> SingleFileParse {
    let mut symbols = Vec::new();
    let mut raw_imports = Vec::new();
    let mut raw_calls = Vec::new();
    let mut diagnostics = Vec::new();

    let ts_lang = select_ts_language(&entry.path, entry.language);

    if let Err(err) = parser.set_language(&ts_lang) {
        diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Error,
            stage: DiagnosticStage::Parse,
            file_path: Some(entry.path.clone()),
            line: None,
            message: format!("Failed to configure Tree-sitter grammar: {err}"),
        });
        return SingleFileParse {
            symbols,
            raw_imports,
            raw_calls,
            diagnostics,
        };
    }

    let Some(tree) = parser.parse(source, None) else {
        diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Error,
            stage: DiagnosticStage::Parse,
            file_path: Some(entry.path.clone()),
            line: None,
            message: "Tree-sitter failed to produce a syntax tree".to_string(),
        });
        return SingleFileParse {
            symbols,
            raw_imports,
            raw_calls,
            diagnostics,
        };
    };

    let root = tree.root_node();
    if root.has_error() {
        let error_line = find_first_error_line(root);
        diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Error,
            stage: DiagnosticStage::Parse,
            file_path: Some(entry.path.clone()),
            line: error_line,
            message: format!(
                "Syntax error detected while parsing {} file",
                entry.language
            ),
        });
    }

    match entry.language {
        Language::Python => {
            extract_python_symbols_and_calls(
                root,
                source,
                &entry.path,
                &mut symbols,
                &mut raw_calls,
            );
            extract_python_imports(root, source, &entry.path, &mut raw_imports);
        }
        Language::JavaScript => {
            extract_js_ts_symbols_and_calls(
                root,
                source,
                &entry.path,
                false,
                &mut symbols,
                &mut raw_calls,
            );
            extract_js_ts_imports(root, source, &entry.path, entry.language, &mut raw_imports);
        }
        Language::TypeScript => {
            extract_js_ts_symbols_and_calls(
                root,
                source,
                &entry.path,
                true,
                &mut symbols,
                &mut raw_calls,
            );
            extract_js_ts_imports(root, source, &entry.path, entry.language, &mut raw_imports);
        }
        Language::Rust => {
            extract_rust_symbols_and_calls(root, source, &entry.path, &mut symbols, &mut raw_calls);
            extract_rust_imports(root, source, &entry.path, &mut raw_imports);
        }
    }

    sort_symbols(&mut symbols);
    sort_diagnostics(&mut diagnostics);

    SingleFileParse {
        symbols,
        raw_imports,
        raw_calls,
        diagnostics,
    }
}

/// Parses all validated supported source files using Tree-sitter without panicking on syntax errors.
pub fn parse_sources(files: &[FileEntry], sources: &BTreeMap<String, String>) -> ParseResult {
    let mut symbols = Vec::new();
    let mut raw_imports = Vec::new();
    let mut raw_calls = Vec::new();
    let mut diagnostics = Vec::new();

    let mut parser = Parser::new();

    for entry in files {
        let Some(source) = sources.get(&entry.path) else {
            continue;
        };

        let single = parse_single_file(entry, source, &mut parser);
        symbols.extend(single.symbols);
        raw_imports.extend(single.raw_imports);
        raw_calls.extend(single.raw_calls);
        diagnostics.extend(single.diagnostics);
    }

    sort_symbols(&mut symbols);
    sort_diagnostics(&mut diagnostics);

    ParseResult {
        symbols,
        raw_imports,
        raw_calls,
        diagnostics,
    }
}

fn select_ts_language(path: &str, language: Language) -> TsLanguage {
    match language {
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Language::TypeScript => {
            let is_tsx = path
                .rsplit('.')
                .next()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tsx"));
            if is_tsx {
                tree_sitter_typescript::LANGUAGE_TSX.into()
            } else {
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
            }
        }
        Language::Rust => tree_sitter_rust::LANGUAGE.into(),
    }
}

/// Finds the 1-based line of the first syntax error or missing token iteratively.
fn find_first_error_line(root: Node<'_>) -> Option<usize> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return Some(node.start_position().row + 1);
        }
        let child_count = node.child_count();
        for idx in (0..child_count).rev() {
            if let Some(child) = node.child(idx) {
                if child.has_error() || child.is_error() || child.is_missing() {
                    stack.push(child);
                }
            }
        }
    }
    None
}

fn node_text<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    node.utf8_text(source.as_bytes()).ok()
}

fn line_span(node: Node<'_>) -> (usize, usize) {
    let start = node.start_position().row + 1;
    let end = node.end_position().row + 1;
    (start, end.max(start))
}

fn extract_python_symbols_and_calls(
    root: Node<'_>,
    source: &str,
    file_path: &str,
    out_symbols: &mut Vec<SymbolNode>,
    out_calls: &mut Vec<RawCall>,
) {
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if child.has_error() && (child.is_error() || child.is_missing()) {
            continue;
        }
        match child.kind() {
            "function_definition" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    if let Some(name) = node_text(name_node, source) {
                        let (start_line, end_line) = line_span(child);
                        out_symbols.push(SymbolNode {
                            file_path: file_path.to_string(),
                            name: name.to_string(),
                            kind: SymbolKind::Function,
                            start_line,
                            end_line,
                        });
                        if let Some(body) = child.child_by_field_name("body") {
                            extract_python_calls_in_body(
                                body, source, file_path, name, start_line, out_calls,
                            );
                        }
                    }
                }
            }
            "class_definition" => {
                if let Some(name_node) = child.child_by_field_name("name") {
                    if let Some(name) = node_text(name_node, source) {
                        let (start_line, end_line) = line_span(child);
                        out_symbols.push(SymbolNode {
                            file_path: file_path.to_string(),
                            name: name.to_string(),
                            kind: SymbolKind::Class,
                            start_line,
                            end_line,
                        });
                    }
                }
            }
            "decorated_definition" => {
                if let Some(inner) = child.child_by_field_name("definition") {
                    let kind = match inner.kind() {
                        "function_definition" => Some(SymbolKind::Function),
                        "class_definition" => Some(SymbolKind::Class),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        if let Some(name_node) = inner.child_by_field_name("name") {
                            if let Some(name) = node_text(name_node, source) {
                                let (start_line, end_line) = line_span(child);
                                out_symbols.push(SymbolNode {
                                    file_path: file_path.to_string(),
                                    name: name.to_string(),
                                    kind,
                                    start_line,
                                    end_line,
                                });
                                if kind == SymbolKind::Function {
                                    if let Some(body) = inner.child_by_field_name("body") {
                                        extract_python_calls_in_body(
                                            body, source, file_path, name, start_line, out_calls,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_python_calls_in_body(
    body: Node<'_>,
    source: &str,
    file_path: &str,
    caller_name: &str,
    caller_start_line: usize,
    out_calls: &mut Vec<RawCall>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        if node.kind() == "call" {
            if let Some(func_node) = node.child_by_field_name("function") {
                let line = node.start_position().row + 1;
                match func_node.kind() {
                    "identifier" => {
                        if let Some(callee) = node_text(func_node, source) {
                            out_calls.push(RawCall {
                                source_file: file_path.to_string(),
                                caller_name: caller_name.to_string(),
                                caller_start_line,
                                callee_name: callee.trim().to_string(),
                                callee_qualifier: None,
                                line,
                            });
                        }
                    }
                    "attribute" => {
                        let obj_text = func_node
                            .child_by_field_name("object")
                            .and_then(|o| node_text(o, source))
                            .map(str::trim);
                        if let Some(attr_node) = func_node.child_by_field_name("attribute") {
                            if let Some(callee) = node_text(attr_node, source) {
                                let qualifier = obj_text
                                    .filter(|o| !matches!(*o, "self" | "cls"))
                                    .and_then(|o| o.rsplit('.').next())
                                    .map(str::to_string);
                                if !matches!(obj_text, Some("self" | "cls")) {
                                    out_calls.push(RawCall {
                                        source_file: file_path.to_string(),
                                        caller_name: caller_name.to_string(),
                                        caller_start_line,
                                        callee_name: callee.trim().to_string(),
                                        callee_qualifier: qualifier,
                                        line,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let count = node.child_count();
        for idx in (0..count).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
}

fn extract_python_imports(root: Node<'_>, source: &str, file_path: &str, out: &mut Vec<RawImport>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        match node.kind() {
            "import_statement" => {
                let line = node.start_position().row + 1;
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if child.is_error() || child.is_missing() {
                        continue;
                    }
                    let mod_node = match child.kind() {
                        "dotted_name" => Some(child),
                        "aliased_import" => child.child_by_field_name("name"),
                        _ => None,
                    };
                    if let Some(mod_node) = mod_node {
                        if let Some(text) = node_text(mod_node, source) {
                            let specifier = text.trim().to_string();
                            if !specifier.is_empty() {
                                let module_parts = specifier
                                    .split('.')
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                                    .collect();
                                out.push(RawImport {
                                    source_file: file_path.to_string(),
                                    language: Language::Python,
                                    line,
                                    specifier,
                                    kind: RawImportKind::Python {
                                        leading_dots: 0,
                                        module_parts,
                                        imported_names: Vec::new(),
                                    },
                                });
                            }
                        }
                    }
                }
            }
            "import_from_statement" => {
                let line = node.start_position().row + 1;
                let Some(module_node) = node.child_by_field_name("module_name") else {
                    continue;
                };
                if module_node.is_error() || module_node.is_missing() {
                    continue;
                }
                let Some(raw_specifier) = node_text(module_node, source) else {
                    continue;
                };
                let specifier = raw_specifier.trim().to_string();
                if specifier.is_empty() {
                    continue;
                }

                let (leading_dots, module_parts) = match module_node.kind() {
                    "dotted_name" => (
                        0usize,
                        specifier
                            .split('.')
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .collect(),
                    ),
                    "relative_import" => {
                        let mut dots = 0usize;
                        let mut parts = Vec::new();
                        let mut mcursor = module_node.walk();
                        for child in module_node.children(&mut mcursor) {
                            match child.kind() {
                                "import_prefix" => {
                                    if let Some(prefix_text) = node_text(child, source) {
                                        dots = prefix_text.chars().filter(|&c| c == '.').count();
                                    }
                                }
                                "dotted_name" => {
                                    if let Some(mod_text) = node_text(child, source) {
                                        parts = mod_text
                                            .split('.')
                                            .filter(|s| !s.is_empty())
                                            .map(str::to_string)
                                            .collect();
                                    }
                                }
                                _ => {}
                            }
                        }
                        if dots == 0 {
                            dots = specifier.chars().take_while(|&c| c == '.').count();
                        }
                        (dots, parts)
                    }
                    _ => continue,
                };

                let mut imported_names = Vec::new();
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if child.id() == module_node.id() || child.is_error() || child.is_missing() {
                        continue;
                    }
                    let name_node = match child.kind() {
                        "dotted_name" => Some(child),
                        "aliased_import" => child.child_by_field_name("name"),
                        _ => None,
                    };
                    if let Some(name_node) = name_node {
                        if let Some(name_text) = node_text(name_node, source) {
                            let trimmed = name_text.trim();
                            if !trimmed.is_empty() {
                                imported_names.push(trimmed.to_string());
                            }
                        }
                    }
                }

                out.push(RawImport {
                    source_file: file_path.to_string(),
                    language: Language::Python,
                    line,
                    specifier,
                    kind: RawImportKind::Python {
                        leading_dots,
                        module_parts,
                        imported_names,
                    },
                });
            }
            _ => {
                let count = node.child_count();
                for idx in (0..count).rev() {
                    if let Some(child) = node.child(idx) {
                        stack.push(child);
                    }
                }
            }
        }
    }
}

fn extract_js_ts_symbols_and_calls(
    root: Node<'_>,
    source: &str,
    file_path: &str,
    is_ts: bool,
    out_symbols: &mut Vec<SymbolNode>,
    out_calls: &mut Vec<RawCall>,
) {
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if child.is_error() || child.is_missing() {
            continue;
        }
        extract_js_ts_top_level_node(
            child,
            None,
            source,
            file_path,
            is_ts,
            out_symbols,
            out_calls,
        );
    }
}

fn extract_js_ts_top_level_node(
    node: Node<'_>,
    enclosing_export: Option<Node<'_>>,
    source: &str,
    file_path: &str,
    is_ts: bool,
    out_symbols: &mut Vec<SymbolNode>,
    out_calls: &mut Vec<RawCall>,
) {
    if node.is_error() || node.is_missing() {
        return;
    }

    let span_node = enclosing_export.unwrap_or(node);

    match node.kind() {
        "function_declaration" | "generator_function_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        start_line,
                        end_line,
                    });
                    if let Some(body) = node.child_by_field_name("body") {
                        extract_js_ts_calls_in_body(
                            body, source, file_path, name, start_line, out_calls,
                        );
                    }
                }
            }
        }
        "function_expression" | "function" | "generator_function" if enclosing_export.is_some() => {
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        start_line,
                        end_line,
                    });
                    if let Some(body) = node.child_by_field_name("body") {
                        extract_js_ts_calls_in_body(
                            body, source, file_path, name, start_line, out_calls,
                        );
                    }
                }
            }
        }
        "class_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Class,
                        start_line,
                        end_line,
                    });
                }
            }
        }
        "class" if enclosing_export.is_some() => {
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Class,
                        start_line,
                        end_line,
                    });
                }
            }
        }
        "interface_declaration" if is_ts => {
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Interface,
                        start_line,
                        end_line,
                    });
                }
            }
        }
        "lexical_declaration" | "variable_declaration" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() != "variable_declarator" || child.is_error() || child.is_missing() {
                    continue;
                }
                let Some(name_node) = child.child_by_field_name("name") else {
                    continue;
                };
                if name_node.kind() != "identifier" {
                    continue;
                }
                let Some(value_node) = child.child_by_field_name("value") else {
                    continue;
                };
                if !matches!(
                    value_node.kind(),
                    "arrow_function" | "function_expression" | "function" | "generator_function"
                ) {
                    continue;
                }
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(span_node);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        start_line,
                        end_line,
                    });
                    if let Some(body) = value_node.child_by_field_name("body") {
                        extract_js_ts_calls_in_body(
                            body, source, file_path, name, start_line, out_calls,
                        );
                    }
                }
            }
        }
        "export_statement" => {
            if node.child_by_field_name("source").is_some() {
                return;
            }
            if let Some(inner) = node
                .child_by_field_name("declaration")
                .or_else(|| node.child_by_field_name("value"))
            {
                extract_js_ts_top_level_node(
                    inner,
                    Some(node),
                    source,
                    file_path,
                    is_ts,
                    out_symbols,
                    out_calls,
                );
            }
        }
        _ => {}
    }
}

fn extract_js_ts_calls_in_body(
    body: Node<'_>,
    source: &str,
    file_path: &str,
    caller_name: &str,
    caller_start_line: usize,
    out_calls: &mut Vec<RawCall>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        if node.kind() == "call_expression" {
            if let Some(func_node) = node.child_by_field_name("function") {
                let line = node.start_position().row + 1;
                match func_node.kind() {
                    "identifier" => {
                        if let Some(callee) = node_text(func_node, source) {
                            let trimmed = callee.trim();
                            if !matches!(trimmed, "require" | "import") {
                                out_calls.push(RawCall {
                                    source_file: file_path.to_string(),
                                    caller_name: caller_name.to_string(),
                                    caller_start_line,
                                    callee_name: trimmed.to_string(),
                                    callee_qualifier: None,
                                    line,
                                });
                            }
                        }
                    }
                    "member_expression" => {
                        let obj_text = func_node
                            .child_by_field_name("object")
                            .and_then(|o| node_text(o, source))
                            .map(str::trim);
                        if !matches!(obj_text, Some("this" | "super")) {
                            if let Some(prop_node) = func_node.child_by_field_name("property") {
                                if let Some(callee) = node_text(prop_node, source) {
                                    let qualifier = obj_text
                                        .and_then(|o| o.rsplit('.').next())
                                        .map(str::to_string);
                                    out_calls.push(RawCall {
                                        source_file: file_path.to_string(),
                                        caller_name: caller_name.to_string(),
                                        caller_start_line,
                                        callee_name: callee.trim().to_string(),
                                        callee_qualifier: qualifier,
                                        line,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let count = node.child_count();
        for idx in (0..count).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
}

fn extract_js_ts_imports(
    root: Node<'_>,
    source: &str,
    file_path: &str,
    language: Language,
    out: &mut Vec<RawImport>,
) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        if node.kind() == "import_statement" {
            let line = node.start_position().row + 1;
            if let Some(source_node) = node.child_by_field_name("source") {
                if !source_node.is_error() && !source_node.is_missing() {
                    if let Some(raw_text) = node_text(source_node, source) {
                        let specifier = strip_js_string_quotes(raw_text);
                        if !specifier.is_empty() {
                            out.push(RawImport {
                                source_file: file_path.to_string(),
                                language,
                                line,
                                specifier,
                                kind: RawImportKind::JsTs,
                            });
                        }
                    }
                }
            }
            continue;
        }
        let count = node.child_count();
        for idx in (0..count).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
}

fn strip_js_string_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 {
        let first = trimmed.as_bytes()[0];
        let last = trimmed.as_bytes()[trimmed.len() - 1];
        if (first == b'\'' && last == b'\'') || (first == b'"' && last == b'"') {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    trimmed.to_string()
}

fn extract_rust_symbols_and_calls(
    root: Node<'_>,
    source: &str,
    file_path: &str,
    out_symbols: &mut Vec<SymbolNode>,
    out_calls: &mut Vec<RawCall>,
) {
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if child.is_error() || child.is_missing() {
            continue;
        }
        let kind = match child.kind() {
            "function_item" => Some(SymbolKind::Function),
            "struct_item" => Some(SymbolKind::Struct),
            "enum_item" => Some(SymbolKind::Enum),
            "trait_item" => Some(SymbolKind::Trait),
            _ => None,
        };
        if let Some(kind) = kind {
            if let Some(name_node) = child.child_by_field_name("name") {
                if let Some(name) = node_text(name_node, source) {
                    let (start_line, end_line) = line_span(child);
                    out_symbols.push(SymbolNode {
                        file_path: file_path.to_string(),
                        name: name.to_string(),
                        kind,
                        start_line,
                        end_line,
                    });
                    if kind == SymbolKind::Function {
                        if let Some(body) = child.child_by_field_name("body") {
                            extract_rust_calls_in_body(
                                body, source, file_path, name, start_line, out_calls,
                            );
                        }
                    }
                }
            }
        }
    }
}

fn extract_rust_calls_in_body(
    body: Node<'_>,
    source: &str,
    file_path: &str,
    caller_name: &str,
    caller_start_line: usize,
    out_calls: &mut Vec<RawCall>,
) {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        if node.kind() == "call_expression" {
            if let Some(mut func_node) = node.child_by_field_name("function") {
                if func_node.kind() == "generic_function" {
                    if let Some(inner) = func_node.child_by_field_name("function") {
                        func_node = inner;
                    }
                }
                let line = node.start_position().row + 1;
                match func_node.kind() {
                    "identifier" => {
                        if let Some(callee) = node_text(func_node, source) {
                            out_calls.push(RawCall {
                                source_file: file_path.to_string(),
                                caller_name: caller_name.to_string(),
                                caller_start_line,
                                callee_name: callee.trim().to_string(),
                                callee_qualifier: None,
                                line,
                            });
                        }
                    }
                    "scoped_identifier" => {
                        if let Some(name_node) = func_node.child_by_field_name("name") {
                            if let Some(callee) = node_text(name_node, source) {
                                let qualifier = func_node
                                    .child_by_field_name("path")
                                    .and_then(|p| node_text(p, source))
                                    .and_then(|p| p.rsplit("::").next())
                                    .map(|s| s.trim().to_string());
                                out_calls.push(RawCall {
                                    source_file: file_path.to_string(),
                                    caller_name: caller_name.to_string(),
                                    caller_start_line,
                                    callee_name: callee.trim().to_string(),
                                    callee_qualifier: qualifier,
                                    line,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let count = node.child_count();
        for idx in (0..count).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
}

fn extract_rust_imports(root: Node<'_>, source: &str, file_path: &str, out: &mut Vec<RawImport>) {
    let mut stack = vec![(root, 0usize)];
    while let Some((node, inline_mod_depth)) = stack.pop() {
        if node.is_error() || node.is_missing() {
            continue;
        }
        match node.kind() {
            "mod_item" => {
                if let Some(body) = node.child_by_field_name("body") {
                    stack.push((body, inline_mod_depth + 1));
                } else if let Some(name_node) = node.child_by_field_name("name") {
                    if let Some(mod_name) = node_text(name_node, source) {
                        let trimmed = mod_name.trim();
                        if !trimmed.is_empty() {
                            out.push(RawImport {
                                source_file: file_path.to_string(),
                                language: Language::Rust,
                                line: node.start_position().row + 1,
                                specifier: format!("mod {trimmed}"),
                                kind: RawImportKind::RustMod {
                                    module_name: trimmed.to_string(),
                                },
                            });
                        }
                    }
                }
            }
            "use_declaration" => {
                let line = node.start_position().row + 1;
                if let Some(arg) = node.child_by_field_name("argument") {
                    let paths = flatten_rust_use_tree(arg, source, false);
                    for segments in paths {
                        if segments.is_empty() {
                            continue;
                        }
                        let specifier = segments.join("::");
                        let adjusted_segments = if inline_mod_depth > 0
                            && segments.first().map(String::as_str) == Some("super")
                        {
                            let super_count = segments
                                .iter()
                                .take_while(|s| s.as_str() == "super")
                                .count();
                            if super_count <= inline_mod_depth {
                                continue;
                            }
                            segments[inline_mod_depth..].to_vec()
                        } else {
                            segments
                        };
                        if !adjusted_segments.is_empty() {
                            out.push(RawImport {
                                source_file: file_path.to_string(),
                                language: Language::Rust,
                                line,
                                specifier,
                                kind: RawImportKind::RustUse {
                                    path_segments: adjusted_segments,
                                },
                            });
                        }
                    }
                }
            }
            _ => {
                let count = node.child_count();
                for idx in (0..count).rev() {
                    if let Some(child) = node.child(idx) {
                        stack.push((child, inline_mod_depth));
                    }
                }
            }
        }
    }
}

fn flatten_rust_use_tree(node: Node<'_>, source: &str, in_use_list: bool) -> Vec<Vec<String>> {
    if node.is_error() || node.is_missing() {
        return Vec::new();
    }

    match node.kind() {
        "identifier" | "crate" | "super" => node_text(node, source)
            .map(|t| vec![vec![t.trim().to_string()]])
            .unwrap_or_default(),
        "self" => {
            if in_use_list {
                vec![Vec::new()]
            } else {
                vec![vec!["self".to_string()]]
            }
        }
        "scoped_identifier" => {
            let mut results = Vec::new();
            let prefixes = node
                .child_by_field_name("path")
                .map(|p| flatten_rust_use_tree(p, source, false))
                .unwrap_or_default();
            let name = node
                .child_by_field_name("name")
                .and_then(|n| node_text(n, source))
                .map(|s| s.trim().to_string());
            if let Some(name) = name {
                if prefixes.is_empty() {
                    results.push(vec![name]);
                } else {
                    for mut p in prefixes {
                        p.push(name.clone());
                        results.push(p);
                    }
                }
            }
            results
        }
        "use_as_clause" => node
            .child_by_field_name("path")
            .map(|p| flatten_rust_use_tree(p, source, in_use_list))
            .unwrap_or_default(),
        "use_wildcard" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let flattened = flatten_rust_use_tree(child, source, in_use_list);
                if !flattened.is_empty() {
                    return flattened;
                }
            }
            Vec::new()
        }
        "scoped_use_list" => {
            let prefixes = node
                .child_by_field_name("path")
                .map(|p| flatten_rust_use_tree(p, source, false))
                .unwrap_or_else(|| vec![Vec::new()]);
            let Some(list_node) = node.child_by_field_name("list") else {
                return prefixes;
            };
            let suffixes = flatten_rust_use_tree(list_node, source, true);
            let mut results = Vec::new();
            for prefix in &prefixes {
                for suffix in &suffixes {
                    let mut combined = prefix.clone();
                    combined.extend(suffix.iter().cloned());
                    if !combined.is_empty() {
                        results.push(combined);
                    }
                }
            }
            results
        }
        "use_list" => {
            let mut results = Vec::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                results.extend(flatten_rust_use_tree(child, source, true));
            }
            results
        }
        _ => Vec::new(),
    }
}
