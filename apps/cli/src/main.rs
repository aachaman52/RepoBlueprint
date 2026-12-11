//! CLI entrypoint for `repoblueprint`.

use clap::{Parser, Subcommand};
use rb_core::RbError;
use rb_engine::{analyze_with_options, cache::CACHE_FILE_NAME, scanner, AnalyzeOptions};
use std::fs;
use std::path::PathBuf;
use std::process;

#[derive(Debug, Parser)]
#[command(
    name = "repoblueprint",
    version,
    about = "Deterministic local-first codebase intelligence engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Analyze a local repository read-only and emit inventory.json, graph.json, and AGENTS.md.
    Analyze {
        /// Path to the local repository root directory.
        path: PathBuf,
        /// Output directory for generated artifacts.
        #[arg(long, default_value = "./repoblueprint-out")]
        out: PathBuf,
        /// Bypass `.rb-cache.json` and force a full Tree-sitter reparse of all supported files.
        #[arg(long)]
        no_cache: bool,
    },
}

fn run(cli: Cli) -> Result<(), RbError> {
    match cli.command {
        Commands::Analyze {
            path,
            out,
            no_cache,
        } => {
            if !path.exists() {
                return Err(RbError::InvalidRootPath {
                    path: path.display().to_string(),
                    reason: "path does not exist".to_string(),
                });
            }
            if !path.is_dir() {
                return Err(RbError::NotADirectory {
                    path: path.display().to_string(),
                });
            }

            fs::create_dir_all(&out).map_err(|err| RbError::Io {
                context: format!("creating output directory `{}`", out.display()),
                message: err.to_string(),
            })?;

            let options = AnalyzeOptions {
                max_file_bytes: scanner::DEFAULT_MAX_FILE_BYTES,
                cache_path: Some(out.join(CACHE_FILE_NAME)),
                use_cache: !no_cache,
                explain_offline: true,
            };

            let result = analyze_with_options(&path, &options)?;

            let mut inventory_json = serde_json::to_string_pretty(&result.analysis.inventory)
                .map_err(|err| RbError::Serialization {
                    message: err.to_string(),
                })?;
            inventory_json.push('\n');

            let mut graph_json =
                serde_json::to_string_pretty(&result.graph_output).map_err(|err| {
                    RbError::Serialization {
                        message: err.to_string(),
                    }
                })?;
            graph_json.push('\n');

            fs::write(out.join("inventory.json"), inventory_json).map_err(|err| RbError::Io {
                context: "writing inventory.json".to_string(),
                message: err.to_string(),
            })?;
            fs::write(out.join("graph.json"), graph_json).map_err(|err| RbError::Io {
                context: "writing graph.json".to_string(),
                message: err.to_string(),
            })?;
            fs::write(out.join("AGENTS.md"), result.agents_markdown).map_err(|err| {
                RbError::Io {
                    context: "writing AGENTS.md".to_string(),
                    message: err.to_string(),
                }
            })?;
            if let Some(pack) = &result.analysis.prompt_pack {
                fs::write(out.join("AI_PROMPT.md"), &pack.standard).map_err(|err| RbError::Io {
                    context: "writing AI_PROMPT.md".to_string(),
                    message: err.to_string(),
                })?;
            }

            println!(
                "Analyzed {} code files (parsed {}, cached {}), {} symbols, {} imports, {} calls, {} explanations ({} diagnostics) -> {}",
                result.analysis.inventory.total_files,
                result.cache_stats.parsed_files,
                result.cache_stats.cached_files,
                result.analysis.symbols.len(),
                result.analysis.edges.len(),
                result.analysis.call_edges.len(),
                result.graph_output.explanations.len(),
                result.analysis.diagnostics.len(),
                out.display()
            );

            Ok(())
        }
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("error: {err}");
        process::exit(1);
    }
}
