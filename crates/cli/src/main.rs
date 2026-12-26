use std::fs;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::process;
use std::time::Instant;

use clap::{Parser, Subcommand};
use csg_analyzer_rust::RustAnalyzer;
use csg_analyzer_ts::TsAnalyzer;
use csg_core::{
    build_project_map, discover_files, discover_test_files, impact_analysis, FileNode,
    LanguageAnalyzer, ProjectMap,
};
use csg_exporter::{
    export_architecture_docs, export_business_rules_docs, export_knowledge_pack,
    export_project_analysis, get_ai_skill_status, install_ai_skill, render_business_rules_docs,
    render_focused_context,
};
use rayon::prelude::*;

#[derive(Parser, Debug)]
#[command(
    name = "csg",
    version,
    about = "Code Structure Generator — static architecture & AI knowledge pack CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan a repository, save analysis to `<project>-code-structure-analyze`, and print a summary
    Scan {
        /// Path to the repository root
        path: PathBuf,
        /// Optional output path to write the full ProjectMap JSON
        #[arg(long)]
        json: Option<PathBuf>,
        /// Skip writing the sibling `<project>-code-structure-analyze` folder
        #[arg(long, default_value_t = false)]
        no_save: bool,
    },
    /// Export the AI Agent Knowledge Pack (INDEX.md, modules/*.md, graph.json)
    Knowledge {
        /// Path to the repository root
        path: PathBuf,
        /// Output directory (defaults to <path>/.ai-knowledge)
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Render focused N-hop AI context for a target file or symbol
    Context {
        /// Path to the repository root
        path: PathBuf,
        /// Target file path (exact or suffix) or symbol name
        #[arg(long)]
        target: String,
        /// Number of dependency hops to include
        #[arg(long, default_value_t = 2)]
        hops: usize,
        /// Optional output file path (prints to stdout if omitted)
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Export human-readable ARCHITECTURE.md with Mermaid dependency diagram
    Docs {
        /// Path to the repository root
        path: PathBuf,
        /// Output file path (defaults to <path>/ARCHITECTURE.md)
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Export Business Rules & Test Scenarios (BUSINESS_RULES.md) extracted from test suites
    Rules {
        /// Path to the repository root
        path: PathBuf,
        /// Optional output file path (prints to stdout if omitted)
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Analyze upstream dependencies, downstream blast radius, callers, and callees
    Impact {
        /// Path to the repository root
        path: PathBuf,
        /// Target file path (exact or suffix)
        #[arg(long)]
        target: String,
        /// Maximum traversal hops
        #[arg(long, default_value_t = 2)]
        hops: usize,
    },
    /// Install or check the global `/code-structure` AI agent skill
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },
}

#[derive(Subcommand, Debug)]
enum SkillAction {
    /// Install `/code-structure` skill into ~/.agents/skills and ~/.claude/skills
    Install,
    /// Show whether the `/code-structure` skill is installed
    Status,
}

fn scan_project(root: &Path) -> Result<(ProjectMap, u128), String> {
    let start = Instant::now();
    let canonical_root = root
        .canonicalize()
        .map_err(|e| format!("Failed to resolve path '{}': {e}", root.display()))?;

    let discovered = discover_files(&canonical_root)?;
    let ts_analyzer = TsAnalyzer::new();
    let rust_analyzer = RustAnalyzer::new();
    let analyzers: Vec<&dyn LanguageAnalyzer> = vec![&ts_analyzer, &rust_analyzer];

    let results: Vec<Result<FileNode, String>> = discovered
        .par_iter()
        .filter_map(|file| {
            let analyzer = analyzers.iter().find(|a| a.supports(file.language))?;
            Some(analyzer.analyze_file(&canonical_root, file))
        })
        .collect();

    let mut files = Vec::with_capacity(results.len());
    let mut diagnostics = Vec::new();

    for res in results {
        match res {
            Ok(node) => files.push(node),
            Err(err) => diagnostics.push(err),
        }
    }

    let mut map = build_project_map(
        canonical_root.to_string_lossy().into_owned(),
        files,
        diagnostics,
    );

    // Also analyze dedicated test files (`*.test.ts`, `*.spec.ts`, `tests/*.rs`, etc.)
    // to extract business rules without adding test files to the production dependency graph.
    if let Ok(test_files) = discover_test_files(&canonical_root) {
        let test_results: Vec<Result<FileNode, String>> = test_files
            .par_iter()
            .filter_map(|file| {
                let analyzer = analyzers.iter().find(|a| a.supports(file.language))?;
                Some(analyzer.analyze_file(&canonical_root, file))
            })
            .collect();

        for res in test_results {
            if let Ok(node) = res {
                map.business_rules.extend(node.business_rules);
            }
        }
        map.business_rules.sort_by(|a, b| {
            a.file_id
                .cmp(&b.file_id)
                .then_with(|| a.span.start_line.cmp(&b.span.start_line))
                .then_with(|| a.name.cmp(&b.name))
        });
        map.metrics.total_business_rules = map.business_rules.len();
    }

    let elapsed_ms = start.elapsed().as_millis();
    Ok((map, elapsed_ms))
}

fn resolve_target_file<'a>(map: &'a ProjectMap, target: &str) -> Result<&'a str, String> {
    let normalized = target.trim().replace('\\', "/");
    if let Some(f) = map.files.iter().find(|f| f.id == normalized) {
        return Ok(&f.id);
    }
    let suffix_matches: Vec<&str> = map
        .files
        .iter()
        .filter(|f| f.id.ends_with(&normalized))
        .map(|f| f.id.as_str())
        .collect();
    match suffix_matches.len() {
        1 => Ok(suffix_matches[0]),
        0 => Err(format!("Target file '{}' not found in project map", target)),
        _ => Err(format!(
            "Target '{}' is ambiguous; matches: {}",
            target,
            suffix_matches.join(", ")
        )),
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Scan {
            path,
            json,
            no_save,
        } => {
            let (map, elapsed_ms) = scan_project(&path)?;
            let m = &map.metrics;

            println!("Scanned: {}", map.root_path);
            println!(
                "Files: {} | Symbols: {} | Rules: {} | Edges: {} | Cycles: {} | Elapsed: {} ms",
                m.total_files,
                m.total_symbols,
                m.total_business_rules,
                m.total_edges,
                m.cycles.len(),
                elapsed_ms
            );

            if !no_save {
                let saved = export_project_analysis(&map)?;
                println!("Saved analysis to: {}", saved.analysis_dir);
            }

            if !m.cycles.is_empty() {
                println!("\nCycles ({}):", m.cycles.len());
                for (i, cycle) in m.cycles.iter().enumerate() {
                    println!("  {}. {}", i + 1, cycle.join(" -> "));
                }
            }

            if !m.top_hubs.is_empty() {
                println!("\nTop Hubs:");
                for hub in m.top_hubs.iter().take(5) {
                    println!(
                        "  - {} (in: {}, out: {})",
                        hub.file_id, hub.in_degree, hub.out_degree
                    );
                }
            }

            if !map.diagnostics.is_empty() {
                println!("\nDiagnostics ({}):", map.diagnostics.len());
                for diag in &map.diagnostics {
                    println!("  - {}", diag);
                }
            }

            if let Some(json_path) = json {
                if let Some(parent) = json_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).map_err(|e| {
                            format!("Failed to create directory '{}': {e}", parent.display())
                        })?;
                    }
                }
                let file = fs::File::create(&json_path).map_err(|e| {
                    format!("Failed to write JSON to '{}': {e}", json_path.display())
                })?;
                let mut writer = BufWriter::new(file);
                serde_json::to_writer_pretty(&mut writer, &map)
                    .map_err(|e| format!("Failed to serialize ProjectMap: {e}"))?;
                writer.flush().map_err(|e| {
                    format!("Failed to write JSON to '{}': {e}", json_path.display())
                })?;
                println!("\nWrote ProjectMap JSON to {}", json_path.display());
            }
        }

        Commands::Knowledge { path, out } => {
            let (map, elapsed_ms) = scan_project(&path)?;
            let out_dir = out.unwrap_or_else(|| path.join(".ai-knowledge"));
            let manifest = export_knowledge_pack(&map, &out_dir)?;

            println!("Exported AI Knowledge Pack to {} ({} ms)", manifest.out_dir, elapsed_ms);
            println!("  Index: {}", manifest.index_path);
            println!("  Graph: {}", manifest.graph_json_path);
            println!(
                "  Modules: {} | Files: {} | Symbols: {}",
                manifest.module_docs.len(),
                manifest.total_files,
                manifest.total_symbols
            );
            for module in &manifest.module_docs {
                println!(
                    "    - {} ({} files, {} symbols) -> {}",
                    module.module_name, module.file_count, module.symbol_count, module.rel_path
                );
            }
        }

        Commands::Context {
            path,
            target,
            hops,
            out,
        } => {
            let (map, _elapsed_ms) = scan_project(&path)?;
            let rendered = render_focused_context(&map, &target, hops)?;

            if let Some(out_path) = out {
                if let Some(parent) = out_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).map_err(|e| {
                            format!("Failed to create directory '{}': {e}", parent.display())
                        })?;
                    }
                }
                fs::write(&out_path, &rendered).map_err(|e| {
                    format!("Failed to write context to '{}': {e}", out_path.display())
                })?;
                println!("Wrote focused context to {}", out_path.display());
            } else {
                print!("{rendered}");
            }
        }

        Commands::Docs { path, out } => {
            let (map, elapsed_ms) = scan_project(&path)?;
            let out_path = out.unwrap_or_else(|| path.join("ARCHITECTURE.md"));
            export_architecture_docs(&map, &out_path)?;
            println!(
                "Exported architecture docs to {} ({} files, {} symbols, {} ms)",
                out_path.display(),
                map.metrics.total_files,
                map.metrics.total_symbols,
                elapsed_ms
            );
        }

        Commands::Rules { path, out } => {
            let (map, elapsed_ms) = scan_project(&path)?;
            if let Some(out_path) = out {
                export_business_rules_docs(&map, &out_path)?;
                println!(
                    "Exported business rules to {} ({} rules from {} files, {} ms)",
                    out_path.display(),
                    map.business_rules.len(),
                    map.metrics.total_files,
                    elapsed_ms
                );
            } else {
                print!("{}", render_business_rules_docs(&map));
            }
        }

        Commands::Impact { path, target, hops } => {
            let (map, _elapsed_ms) = scan_project(&path)?;
            let file_id = resolve_target_file(&map, &target)?;
            let impact = impact_analysis(&map, file_id, hops);

            println!(
                "Impact Analysis for `{}` (max hops: {})",
                impact.target_file_id, impact.max_hops
            );

            println!("\nUpstream Dependencies ({}):", impact.upstream.len());
            if impact.upstream.is_empty() {
                println!("  (none)");
            } else {
                for dep in &impact.upstream {
                    println!("  - {}", dep);
                }
            }

            println!("\nDownstream Blast Radius ({}):", impact.downstream.len());
            if impact.downstream.is_empty() {
                println!("  (none)");
            } else {
                for dep in &impact.downstream {
                    println!("  - {}", dep);
                }
            }

            println!("\nCallers ({}):", impact.callers.len());
            if impact.callers.is_empty() {
                println!("  (none)");
            } else {
                for edge in &impact.callers {
                    let kind = if edge.is_call { "call" } else { "ref" };
                    println!(
                        "  - {} ({}:L{}) -> {} [{}]",
                        edge.from_symbol_id, edge.from_file_id, edge.line, edge.to_symbol_name, kind
                    );
                }
            }

            println!("\nCallees ({}):", impact.callees.len());
            if impact.callees.is_empty() {
                println!("  (none)");
            } else {
                for edge in &impact.callees {
                    let kind = if edge.is_call { "call" } else { "ref" };
                    println!(
                        "  - {} (L{}) -> {} in {} [{}]",
                        edge.from_symbol_id, edge.line, edge.to_symbol_name, edge.to_file_id, kind
                    );
                }
            }
        }

        Commands::Skill { action } => match action {
            SkillAction::Install => {
                let res = install_ai_skill()?;
                println!(
                    "Installed AI skill '{}' (invoke with {})",
                    res.skill_name, res.slash_command
                );
                for p in &res.installed_paths {
                    println!("  - {}", p);
                }
            }
            SkillAction::Status => {
                let res = get_ai_skill_status()?;
                if res.is_installed {
                    println!(
                        "AI skill '{}' ({}) is installed:",
                        res.skill_name, res.slash_command
                    );
                    for p in &res.installed_paths {
                        println!("  - {}", p);
                    }
                } else {
                    println!(
                        "AI skill '{}' is not installed. Run `csg skill install` to register it.",
                        res.skill_name
                    );
                }
            }
        },
    }

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}
