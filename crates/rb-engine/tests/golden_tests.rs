use rb_core::{DiagnosticStage, Language, SymbolKind};
use rb_engine::{
    analyze, analyze_with_options,
    cache::{ParseCache, CACHE_FILE_NAME},
    scanner, AnalyzeOptions,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempFixture {
    root: PathBuf,
}

impl TempFixture {
    fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "repoblueprint_golden_{label}_{}_{id}",
            std::process::id()
        ));
        if root.exists() {
            let _ = fs::remove_dir_all(&root);
        }
        fs::create_dir_all(&root).expect("create fixture root");
        Self { root }
    }

    fn write(&self, rel_path: &str, contents: &str) {
        let full = self.root.join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(full, contents).expect("write fixture file");
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn golden_python_fixture() {
    let fixture = TempFixture::new("python");
    fixture.write(".gitignore", "ignored.py\n__pycache__/\n");

    let main_py = "\
import os
from sys import path
import pkg.utils as utils
from pkg.sub.helper import compute

def decorator(fn):
    return fn

@decorator
async def run_app(x):
    def nested_helper():
        return x
    return await compute(x)

class AppRunner:
    def method_should_not_leak(self):
        return 1
";
    let pkg_init = "from . import utils\n";
    let pkg_utils = "\
def format_name(name):
    return name.strip()
";
    let sub_init = "from . import helper\n";
    let sub_helper = "\
from ..utils import format_name

async def compute(val):
    return format_name(str(val))
";

    fixture.write("main.py", main_py);
    fixture.write("pkg/__init__.py", pkg_init);
    fixture.write("pkg/utils.py", pkg_utils);
    fixture.write("pkg/sub/__init__.py", sub_init);
    fixture.write("pkg/sub/helper.py", sub_helper);
    fixture.write("ignored.py", "def should_be_ignored(): pass\n");

    let res = analyze(&fixture.root).expect("python fixture analysis should succeed");

    let paths: Vec<&str> = res
        .analysis
        .inventory
        .files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            "main.py",
            "pkg/__init__.py",
            "pkg/sub/__init__.py",
            "pkg/sub/helper.py",
            "pkg/utils.py",
        ]
    );

    let main_entry = res
        .analysis
        .inventory
        .files
        .iter()
        .find(|f| f.path == "main.py")
        .expect("main.py entry");
    assert_eq!(main_entry.language, Language::Python);
    assert_eq!(
        main_entry.blake3_hash,
        blake3::hash(main_py.as_bytes()).to_hex().to_string()
    );

    let symbols: Vec<(&str, &str, SymbolKind)> = res
        .analysis
        .symbols
        .iter()
        .map(|s| (s.file_path.as_str(), s.name.as_str(), s.kind))
        .collect();
    assert_eq!(
        symbols,
        vec![
            ("main.py", "decorator", SymbolKind::Function),
            ("main.py", "run_app", SymbolKind::Function),
            ("main.py", "AppRunner", SymbolKind::Class),
            ("pkg/sub/helper.py", "compute", SymbolKind::Function),
            ("pkg/utils.py", "format_name", SymbolKind::Function),
        ]
    );
    assert!(!symbols
        .iter()
        .any(|(_, name, _)| *name == "nested_helper" || *name == "method_should_not_leak"));

    let edges: Vec<(&str, &str, usize)> = res
        .analysis
        .edges
        .iter()
        .map(|e| (e.source_file.as_str(), e.target_file.as_str(), e.line))
        .collect();
    assert_eq!(
        edges,
        vec![
            ("main.py", "pkg/sub/helper.py", 4),
            ("main.py", "pkg/utils.py", 3),
            ("pkg/__init__.py", "pkg/utils.py", 1),
            ("pkg/sub/__init__.py", "pkg/sub/helper.py", 1),
            ("pkg/sub/helper.py", "pkg/utils.py", 1),
        ]
    );
}

#[test]
fn golden_ts_js_fixture() {
    let fixture = TempFixture::new("ts_js");

    fixture.write(
        "src/app.ts",
        "\
import React from 'react';
import { debounce } from 'lodash';
import fs from 'node:fs';
import { greet } from './mod_ts';
import { Widget } from './mod_tsx';
import { jsHelper } from './mod_js';
import { Card } from './mod_jsx';
import { dirTs } from './dir_ts';
import { dirJs } from './dir_js';
import { mjsVal } from './extra.mjs';
import { ctsVal } from './extra.cts';
import { mtsVal } from './extra.mts';
import { cjsVal } from './extra.cjs';
export * from './dir_ts';

const req = require('./mod_js');
const dyn = import('./mod_tsx');

export interface AppConfig {
    name: string;
}

export class AppService {
    run() {
        const inner = () => 1;
        return inner();
    }
}

export function startApp(): void {}

export const runArrow = () => {
    const nested = () => {};
    return nested;
};
",
    );
    fixture.write(
        "src/mod_ts.ts",
        "export function greet() { return 'hi'; }\n",
    );
    fixture.write(
        "src/mod_tsx.tsx",
        "export function Widget() { return <div />; }\n",
    );
    fixture.write(
        "src/mod_js.js",
        "\
import { greet } from '../src/mod_ts';

export const jsHelper = function helperImpl() {
    function innerJs() {}
    return innerJs;
};

export class JsClass {
    method() {}
}
",
    );
    fixture.write("src/mod_jsx.jsx", "export const Card = () => <span />;\n");
    fixture.write("src/dir_ts/index.ts", "export const dirTs = () => 1;\n");
    fixture.write(
        "src/dir_js/index.js",
        "export function dirJs() { return 2; }\n",
    );
    fixture.write("src/extra.mjs", "export function mjsVal() {}\n");
    fixture.write("src/extra.cts", "export function ctsVal() {}\n");
    fixture.write("src/extra.mts", "export function mtsVal() {}\n");
    fixture.write("src/extra.cjs", "function cjsVal() {}\n");

    let res = analyze(&fixture.root).expect("TS/JS fixture analysis should succeed");

    let symbols: Vec<(&str, &str, SymbolKind)> = res
        .analysis
        .symbols
        .iter()
        .map(|s| (s.file_path.as_str(), s.name.as_str(), s.kind))
        .collect();

    assert!(symbols.contains(&("src/app.ts", "AppConfig", SymbolKind::Interface)));
    assert!(symbols.contains(&("src/app.ts", "AppService", SymbolKind::Class)));
    assert!(symbols.contains(&("src/app.ts", "startApp", SymbolKind::Function)));
    assert!(symbols.contains(&("src/app.ts", "runArrow", SymbolKind::Function)));
    assert!(symbols.contains(&("src/mod_js.js", "jsHelper", SymbolKind::Function)));
    assert!(symbols.contains(&("src/mod_js.js", "JsClass", SymbolKind::Class)));
    assert!(symbols.contains(&("src/mod_jsx.jsx", "Card", SymbolKind::Function)));
    assert!(symbols.contains(&("src/dir_ts/index.ts", "dirTs", SymbolKind::Function)));
    assert!(symbols.contains(&("src/dir_js/index.js", "dirJs", SymbolKind::Function)));
    assert!(symbols.contains(&("src/extra.mjs", "mjsVal", SymbolKind::Function)));
    assert!(symbols.contains(&("src/extra.cts", "ctsVal", SymbolKind::Function)));
    assert!(symbols.contains(&("src/extra.mts", "mtsVal", SymbolKind::Function)));
    assert!(symbols.contains(&("src/extra.cjs", "cjsVal", SymbolKind::Function)));

    assert!(!symbols
        .iter()
        .any(|(_, name, _)| matches!(*name, "inner" | "nested" | "innerJs" | "run" | "method")));

    let edges: Vec<(&str, &str, usize)> = res
        .analysis
        .edges
        .iter()
        .map(|e| (e.source_file.as_str(), e.target_file.as_str(), e.line))
        .collect();

    assert_eq!(
        edges,
        vec![
            ("src/app.ts", "src/dir_js/index.js", 9),
            ("src/app.ts", "src/dir_ts/index.ts", 8),
            ("src/app.ts", "src/extra.cjs", 13),
            ("src/app.ts", "src/extra.cts", 11),
            ("src/app.ts", "src/extra.mjs", 10),
            ("src/app.ts", "src/extra.mts", 12),
            ("src/app.ts", "src/mod_js.js", 6),
            ("src/app.ts", "src/mod_jsx.jsx", 7),
            ("src/app.ts", "src/mod_ts.ts", 4),
            ("src/app.ts", "src/mod_tsx.tsx", 5),
            ("src/mod_js.js", "src/mod_ts.ts", 1),
        ]
    );
}

#[test]
fn golden_malformed_syntax_recovery() {
    let fixture = TempFixture::new("malformed");

    fixture.write("broken.py", "def broken(\n    x = [\n");
    fixture.write("broken.js", "function oops( { return ;;; }\n");
    fixture.write("broken.ts", "export interface Bad { x: ;;; \n");
    fixture.write(
        "valid.py",
        "import helper_py\n\ndef healthy_py():\n    return helper_py.ok()\n",
    );
    fixture.write("helper_py.py", "def ok():\n    return True\n");
    fixture.write(
        "valid.ts",
        "import { okTs } from './helper_ts';\nexport function healthyTs() { return okTs(); }\n",
    );
    fixture.write("helper_ts.ts", "export function okTs() { return 42; }\n");

    let res = analyze(&fixture.root).expect("malformed syntax must not panic or abort");

    let parse_diags: Vec<&str> = res
        .analysis
        .diagnostics
        .iter()
        .filter(|d| d.stage == DiagnosticStage::Parse)
        .filter_map(|d| d.file_path.as_deref())
        .collect();

    assert!(parse_diags.contains(&"broken.js"));
    assert!(parse_diags.contains(&"broken.py"));
    assert!(parse_diags.contains(&"broken.ts"));

    let symbols: Vec<(&str, &str)> = res
        .analysis
        .symbols
        .iter()
        .map(|s| (s.file_path.as_str(), s.name.as_str()))
        .collect();
    assert!(symbols.contains(&("valid.py", "healthy_py")));
    assert!(symbols.contains(&("helper_py.py", "ok")));
    assert!(symbols.contains(&("valid.ts", "healthyTs")));
    assert!(symbols.contains(&("helper_ts.ts", "okTs")));

    let edges: Vec<(&str, &str)> = res
        .analysis
        .edges
        .iter()
        .map(|e| (e.source_file.as_str(), e.target_file.as_str()))
        .collect();
    assert_eq!(
        edges,
        vec![("valid.py", "helper_py.py"), ("valid.ts", "helper_ts.ts"),]
    );
}

#[test]
fn golden_determinism_check() {
    let fixture = TempFixture::new("determinism");
    fixture.write(
        "a.ts",
        "import { z } from './z';\nexport function aFn() { return z(); }\n",
    );
    fixture.write(
        "b.ts",
        "import { z } from './z';\nexport const bFn = () => z();\n",
    );
    fixture.write("z.ts", "export function z() { return 1; }\n");
    fixture.write(
        "main.py",
        "import util\ndef run():\n    return util.val()\n",
    );
    fixture.write("util.py", "def val():\n    return 2\n");

    let mut inventories = Vec::new();
    let mut graphs = Vec::new();
    let mut agents = Vec::new();
    let mut hashes = Vec::new();

    for _ in 0..3 {
        let res = analyze(&fixture.root).expect("determinism run should succeed");
        let inv_json =
            serde_json::to_string_pretty(&res.analysis.inventory).expect("serialize inventory");
        let graph_json = serde_json::to_string_pretty(&res.graph_output).expect("serialize graph");
        let file_hashes: Vec<(String, String)> = res
            .analysis
            .inventory
            .files
            .iter()
            .map(|f| (f.path.clone(), f.blake3_hash.clone()))
            .collect();

        inventories.push(inv_json);
        graphs.push(graph_json);
        agents.push(res.agents_markdown);
        hashes.push(file_hashes);
    }

    assert_eq!(inventories[0], inventories[1]);
    assert_eq!(inventories[1], inventories[2]);
    assert_eq!(graphs[0], graphs[1]);
    assert_eq!(graphs[1], graphs[2]);
    assert_eq!(agents[0], agents[1]);
    assert_eq!(agents[1], agents[2]);
    assert_eq!(hashes[0], hashes[1]);
    assert_eq!(hashes[1], hashes[2]);

    assert!(agents[0].contains("## Tier 0: Repo Inventory"));
    assert!(agents[0].contains("## Tier 1: Top-Imported Modules"));
    assert!(agents[0].contains("## Tier 2: Symbol Map"));
    // `z.ts` has 2 incoming imports while `util.py` has 1, so `z.ts` must rank first.
    let z_pos = agents[0].find("| 1 | `z.ts` | 2 |").expect("z.ts rank 1");
    let u_pos = agents[0]
        .find("| 2 | `util.py` | 1 |")
        .expect("util.py rank 2");
    assert!(z_pos < u_pos);
}

#[test]
fn golden_rust_fixture() {
    let fixture = TempFixture::new("rust");

    fixture.write(
        "Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    fixture.write(
        "src/lib.rs",
        "\
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

pub mod models;
pub mod nested;

use crate::models::Item;
use crate::nested::helper::compute;

pub fn init_crate() -> usize {
    fn nested_fn() -> usize { 1 }
    let _ = BTreeMap::<String, Item>::new();
    compute(nested_fn())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoke() {}
}
",
    );
    fixture.write(
        "src/models.rs",
        "\
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Item {
    pub id: u64,
}

impl Item {
    pub fn method_should_not_leak(&self) -> u64 {
        self.id
    }
}

pub enum Status {
    Active,
    Idle,
}

pub trait Identifiable {
    fn id(&self) -> u64;
}
",
    );
    fixture.write(
        "src/nested/mod.rs",
        "\
pub mod helper;

use super::models::Item;
use self::helper::compute;

pub fn run_nested(item: &Item) -> usize {
    compute(item.id as usize)
}
",
    );
    fixture.write(
        "src/nested/helper.rs",
        "\
use crate::models::Status;

pub fn compute(val: usize) -> usize {
    let _ = Status::Active;
    val + 1
}
",
    );

    let res = analyze(&fixture.root).expect("rust fixture analysis should succeed");

    let lib_entry = res
        .analysis
        .inventory
        .files
        .iter()
        .find(|f| f.path == "src/lib.rs")
        .expect("src/lib.rs entry");
    assert_eq!(lib_entry.language, Language::Rust);

    let symbols: Vec<(&str, &str, SymbolKind)> = res
        .analysis
        .symbols
        .iter()
        .map(|s| (s.file_path.as_str(), s.name.as_str(), s.kind))
        .collect();
    assert_eq!(
        symbols,
        vec![
            ("src/lib.rs", "init_crate", SymbolKind::Function),
            ("src/models.rs", "Item", SymbolKind::Struct),
            ("src/models.rs", "Status", SymbolKind::Enum),
            ("src/models.rs", "Identifiable", SymbolKind::Trait),
            ("src/nested/helper.rs", "compute", SymbolKind::Function),
            ("src/nested/mod.rs", "run_nested", SymbolKind::Function),
        ]
    );
    assert!(!symbols
        .iter()
        .any(|(_, name, _)| *name == "nested_fn" || *name == "method_should_not_leak"));

    let edges: Vec<(&str, &str, usize)> = res
        .analysis
        .edges
        .iter()
        .map(|e| (e.source_file.as_str(), e.target_file.as_str(), e.line))
        .collect();
    assert_eq!(
        edges,
        vec![
            ("src/lib.rs", "src/models.rs", 4),
            ("src/lib.rs", "src/models.rs", 7),
            ("src/lib.rs", "src/nested/helper.rs", 8),
            ("src/lib.rs", "src/nested/mod.rs", 5),
            ("src/nested/helper.rs", "src/models.rs", 1),
            ("src/nested/mod.rs", "src/models.rs", 3),
            ("src/nested/mod.rs", "src/nested/helper.rs", 1),
            ("src/nested/mod.rs", "src/nested/helper.rs", 4),
        ]
    );
    assert_eq!(res.analysis.diagnostics, Vec::new());
}

#[test]
fn golden_incremental_cache() {
    let fixture = TempFixture::new("incremental_cache");
    let out_dir = TempFixture::new("incremental_cache_out");
    let cache_path = out_dir.root.join(CACHE_FILE_NAME);

    fixture.write(
        "src/lib.rs",
        "pub mod alpha;\npub mod beta;\npub fn entry() {}\n",
    );
    fixture.write(
        "src/alpha.rs",
        "use crate::beta::Beta;\npub struct Alpha;\n",
    );
    fixture.write("src/beta.rs", "pub struct Beta;\n");

    let cached_opts = AnalyzeOptions {
        max_file_bytes: scanner::DEFAULT_MAX_FILE_BYTES,
        cache_path: Some(cache_path.clone()),
        use_cache: true,
        explain_offline: true,
    };

    // Run 1: cold cache parses all 3 supported files.
    let run1 = analyze_with_options(&fixture.root, &cached_opts).expect("run 1");
    assert_eq!(run1.cache_stats.parsed_files, 3);
    assert_eq!(run1.cache_stats.cached_files, 0);
    assert!(cache_path.exists());

    // Run 2: unchanged repo hits cache with 0 reparses.
    let run2 = analyze_with_options(&fixture.root, &cached_opts).expect("run 2");
    assert_eq!(run2.cache_stats.parsed_files, 0);
    assert_eq!(run2.cache_stats.cached_files, 3);
    assert_eq!(run2.analysis, run1.analysis);

    // Modify 1 file: only that 1 file is reparsed.
    fixture.write(
        "src/alpha.rs",
        "use crate::beta::Beta;\npub struct Alpha;\npub fn alpha_helper() {}\n",
    );
    let run3 = analyze_with_options(&fixture.root, &cached_opts).expect("run 3");
    assert_eq!(run3.cache_stats.parsed_files, 1);
    assert_eq!(run3.cache_stats.cached_files, 2);

    // Run 4: fresh --no-cache run must match Run 3 byte-for-byte.
    let no_cache_opts = AnalyzeOptions {
        max_file_bytes: scanner::DEFAULT_MAX_FILE_BYTES,
        cache_path: None,
        use_cache: false,
        explain_offline: true,
    };
    let run4 = analyze_with_options(&fixture.root, &no_cache_opts).expect("run 4");
    assert_eq!(run4.cache_stats.parsed_files, 3);
    assert_eq!(run4.cache_stats.cached_files, 0);

    assert_eq!(run3.analysis, run4.analysis);
    assert_eq!(
        serde_json::to_string_pretty(&run3.analysis.inventory).expect("inv3"),
        serde_json::to_string_pretty(&run4.analysis.inventory).expect("inv4")
    );
    assert_eq!(
        serde_json::to_string_pretty(&run3.graph_output).expect("grp3"),
        serde_json::to_string_pretty(&run4.graph_output).expect("grp4")
    );
    assert_eq!(run3.agents_markdown, run4.agents_markdown);

    // Verify deleted files are dropped from `.rb-cache.json`.
    fs::remove_file(fixture.root.join("src/beta.rs")).expect("remove beta.rs");
    let run5 = analyze_with_options(&fixture.root, &cached_opts).expect("run 5");
    assert_eq!(run5.cache_stats.parsed_files, 0);
    assert_eq!(run5.cache_stats.cached_files, 2);
    let loaded_cache = ParseCache::load(&cache_path);
    assert!(!loaded_cache.entries.contains_key("src/beta.rs"));

    let run6 = analyze_with_options(&fixture.root, &no_cache_opts).expect("run 6");
    assert_eq!(run5.analysis, run6.analysis);
    assert_eq!(run5.agents_markdown, run6.agents_markdown);
}

#[test]
fn golden_ignores_non_code_files() {
    let fixture = TempFixture::new("code_only");

    fixture.write(
        "README.md",
        "# Fake Docs\n```python\ndef fake_doc_symbol():\n    pass\n```\n",
    );
    fixture.write(
        "ARCHITECTURE.md",
        "Conflicting architecture notes: main.py imports missing_module.py\n",
    );
    fixture.write("notes.txt", "def should_not_exist(): pass\n");
    fixture.write("Cargo.toml", "[package]\nname = \"demo\"\n");
    fixture.write("package.json", "{ \"name\": \"demo\" }\n");
    fixture.write("config.yaml", "service: fake\n");
    fixture.write("styles.css", "body { color: white; }\n");
    fixture.write("index.html", "<html></html>\n");
    fixture.write("src/lib.rs", "pub mod engine;\npub fn boot() {}\n");
    fixture.write("src/engine.rs", "pub fn run_engine() {}\n");
    fixture.write("scripts/main.py", "def real_py_fn():\n    return 1\n");

    let res = analyze(&fixture.root).expect("code-only analysis succeeds");

    let paths: Vec<&str> = res
        .analysis
        .inventory
        .files
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec!["scripts/main.py", "src/engine.rs", "src/lib.rs"]
    );
    assert_eq!(res.graph_output.nodes, paths);
    assert_eq!(
        res.analysis
            .explanations
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        paths
    );
    assert!(!res
        .analysis
        .symbols
        .iter()
        .any(|s| s.name == "fake_doc_symbol" || s.name == "should_not_exist"));

    let summary = res
        .analysis
        .project_summary
        .as_ref()
        .expect("project_summary populated");
    assert!(summary.overview.contains("3 source code files"));
    assert!(!summary.overview.contains("Fake Docs"));
}

#[test]
fn golden_call_graph() {
    let fixture = TempFixture::new("call_graph");

    // Rust: same-file helper + cross-file import call + stdlib println!/format! + unimported collision
    fixture.write(
        "src/lib.rs",
        "\
pub mod alpha;
pub mod unimported;

use crate::alpha::shared_work;

fn local_helper(v: usize) -> usize {
    v + 1
}

pub fn entry_rust() -> usize {
    let msg = format!(\"{}\", 1);
    println!(\"{msg}\");
    let x = local_helper(2);
    shared_work(x) + hidden_same_name()
}

fn hidden_same_name() -> usize { 0 }
",
    );
    fixture.write(
        "src/alpha.rs",
        "pub fn shared_work(n: usize) -> usize {\n    n * 2\n}\n",
    );
    // Notice `src/unimported.rs` defines `shared_work` too, but `entry_rust` only imports `alpha`.
    // Wait: `src/lib.rs` declares `pub mod unimported;` which creates an import edge to `unimported.rs`,
    // so put the unimported collision in a separate unimported file `src/orphan.rs`!
    fixture.write("src/unimported.rs", "pub fn unused() -> usize { 1 }\n");
    fixture.write(
        "src/orphan.rs",
        "pub fn orphan_fn() -> usize { 99 }\npub fn hidden_same_name() -> usize { 42 }\n",
    );

    // Python: same-file helper + imported cross-file call + stdlib len()/print() + unimported collision
    fixture.write(
        "py_pkg/main.py",
        "\
import py_pkg.helpers as helpers

def py_local(items):
    return len(items)

def run_py():
    print(py_local([1, 2]))
    return helpers.py_imported()
",
    );
    fixture.write("py_pkg/helpers.py", "def py_imported():\n    return 7\n");
    fixture.write(
        "py_pkg/unimported_py.py",
        "def py_imported():\n    return 999\n",
    );

    // TypeScript: same-file arrow helper + imported cross-file call + console.log + unimported collision
    fixture.write(
        "web/app.ts",
        "\
import { tsImported } from './dep';

const tsLocal = (x: number) => x + 10;

export function runTs(): number {
    console.log('hi');
    return tsLocal(1) + tsImported();
}
",
    );
    fixture.write(
        "web/dep.ts",
        "export function tsImported(): number {\n    return 5;\n}\n",
    );
    fixture.write(
        "web/orphan_ts.ts",
        "export function tsImported(): number {\n    return 500;\n}\n",
    );

    let res = analyze(&fixture.root).expect("call graph analysis succeeds");

    let simplified_calls: Vec<(&str, &str, &str, &str)> = res
        .analysis
        .call_edges
        .iter()
        .map(|c| {
            (
                c.source_file.as_str(),
                c.caller_symbol_id.as_str(),
                c.target_file.as_str(),
                c.callee_name.as_str(),
            )
        })
        .collect();

    assert!(simplified_calls.contains(&(
        "src/lib.rs",
        "src/lib.rs::entry_rust#L10",
        "src/lib.rs",
        "local_helper"
    )));
    assert!(simplified_calls.contains(&(
        "src/lib.rs",
        "src/lib.rs::entry_rust#L10",
        "src/alpha.rs",
        "shared_work"
    )));
    // `hidden_same_name` exists in `src/lib.rs` (same file), NOT `src/orphan.rs`!
    assert!(simplified_calls.contains(&(
        "src/lib.rs",
        "src/lib.rs::entry_rust#L10",
        "src/lib.rs",
        "hidden_same_name"
    )));
    assert!(!res
        .analysis
        .call_edges
        .iter()
        .any(|c| c.target_file == "src/orphan.rs"));

    assert!(simplified_calls.contains(&(
        "py_pkg/main.py",
        "py_pkg/main.py::run_py#L6",
        "py_pkg/main.py",
        "py_local"
    )));
    assert!(simplified_calls.contains(&(
        "py_pkg/main.py",
        "py_pkg/main.py::run_py#L6",
        "py_pkg/helpers.py",
        "py_imported"
    )));
    assert!(!res
        .analysis
        .call_edges
        .iter()
        .any(|c| c.target_file == "py_pkg/unimported_py.py"));

    assert!(simplified_calls.contains(&(
        "web/app.ts",
        "web/app.ts::runTs#L5",
        "web/app.ts",
        "tsLocal"
    )));
    assert!(simplified_calls.contains(&(
        "web/app.ts",
        "web/app.ts::runTs#L5",
        "web/dep.ts",
        "tsImported"
    )));
    assert!(!res
        .analysis
        .call_edges
        .iter()
        .any(|c| c.target_file == "web/orphan_ts.ts"));

    // Verify no stdlib/builtin call edges were invented.
    assert!(!res.analysis.call_edges.iter().any(|c| matches!(
        c.callee_name.as_str(),
        "println" | "format" | "len" | "print" | "log"
    )));

    // Verify call-count-enriched `edit_impact` on `src/alpha.rs`.
    let alpha_exp = res
        .analysis
        .explanations
        .get("src/alpha.rs")
        .expect("alpha explanation");
    assert!(alpha_exp
        .edit_impact
        .contains("1 function in lib.rs directly calls"));
}

#[test]
fn golden_skips_generated_and_minified_artifacts() {
    let fixture = TempFixture::new("skip_artifacts");
    fixture.write("src/app.js", "export function main() { return 1; }\n");
    fixture.write("dist/app.js", "export function bundled() {}\n");
    fixture.write("_extracted/leak.py", "def leak(): pass\n");
    fixture.write("src/vendor.min.js", "function a(){return 1}\n");
    fixture.write("src/vendor.bundle.js", "function b(){return 2}\n");

    let res = analyze(&fixture.root).expect("analyze should succeed");
    let paths: Vec<&str> = res
        .analysis
        .inventory
        .files
        .iter()
        .map(|f| f.path.as_str())
        .collect();

    assert_eq!(paths, vec!["src/app.js"]);
}

#[test]
fn golden_ai_prompt_pack() {
    let fixture = TempFixture::new("ai_prompt_pack");
    fixture.write(
        "src/lib.rs",
        "mod helper;\nuse crate::helper::compute;\n\npub fn main() {\n    compute();\n}\n",
    );
    fixture.write(
        "src/helper.rs",
        "/// Computes a deterministic value.\npub fn compute() -> i32 {\n    42\n}\n",
    );

    let first = analyze(&fixture.root).expect("first analyze");
    let second = analyze(&fixture.root).expect("second analyze");

    let pack1 = first
        .analysis
        .prompt_pack
        .as_ref()
        .expect("prompt_pack should be populated");
    let pack2 = second
        .analysis
        .prompt_pack
        .as_ref()
        .expect("prompt_pack should be populated");

    assert_eq!(pack1, pack2, "prompt_pack must be deterministic");
    assert!(pack1.compact.len() < pack1.standard.len());
    assert!(pack1.standard.len() <= pack1.full.len());
    assert!(pack1.compact.contains("src/lib.rs"));
    assert!(pack1.compact.contains("src/helper.rs"));
    assert!(!first.analysis.call_edges.is_empty());
    assert!(pack1.standard.contains("## Cross-File Function Calls"));
    assert!(pack1.standard.contains("-> `compute` (`src/helper.rs`)"));
    assert!(pack1.standard.contains("### My Task"));
    assert!(pack1.full.contains("### My Task"));
}
