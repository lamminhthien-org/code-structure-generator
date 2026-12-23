use std::path::PathBuf;

use csg_analyzer_rust::RustAnalyzer;
use csg_analyzer_ts::TsAnalyzer;
use csg_core::{
    build_project_map, discover_files, discover_test_files, impact_analysis, ImpactResult,
    LanguageAnalyzer, ProjectMap,
};
use csg_exporter::{
    export_architecture_docs, export_business_rules_docs, export_knowledge_pack,
    export_project_analysis, export_symbol_ai_doc, get_ai_skill_status, install_ai_skill,
    render_architecture_docs, render_business_rules_docs, render_focused_context,
    render_knowledge_index, render_symbol_ai_doc, AnalysisExportResult, KnowledgePackManifest,
    SkillInstallResult, SymbolAiDocOptions,
};
use rayon::prelude::*;

#[tauri::command]
fn scan_project(root_path: String) -> Result<ProjectMap, String> {
    let root = PathBuf::from(&root_path);
    if !root.is_dir() {
        return Err(format!("Directory does not exist: {root_path}"));
    }

    let discovered = discover_files(&root)?;
    let ts_analyzer = TsAnalyzer::new();
    let rust_analyzer = RustAnalyzer::new();
    let analyzers: Vec<&dyn LanguageAnalyzer> = vec![&ts_analyzer, &rust_analyzer];

    let results: Vec<Result<csg_core::FileNode, String>> = discovered
        .par_iter()
        .filter_map(|file| {
            let analyzer = analyzers.iter().find(|a| a.supports(file.language))?;
            Some(analyzer.analyze_file(&root, file))
        })
        .collect();

    let mut files = Vec::new();
    let mut diagnostics = Vec::new();
    for res in results {
        match res {
            Ok(node) => files.push(node),
            Err(err) => diagnostics.push(err),
        }
    }

    let mut map = build_project_map(root_path, files, diagnostics);

    // Also analyze dedicated test files to extract business rules without polluting production graph.
    if let Ok(test_files) = discover_test_files(&root) {
        let test_results: Vec<Result<csg_core::FileNode, String>> = test_files
            .par_iter()
            .filter_map(|file| {
                let analyzer = analyzers.iter().find(|a| a.supports(file.language))?;
                Some(analyzer.analyze_file(&root, file))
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

    Ok(map)
}

#[tauri::command]
fn get_impact(
    map: ProjectMap,
    target_file_id: String,
    max_hops: usize,
) -> Result<ImpactResult, String> {
    if !map.files.iter().any(|f| f.id == target_file_id) {
        return Err(format!("File not found in project map: {target_file_id}"));
    }
    Ok(impact_analysis(&map, &target_file_id, max_hops))
}

#[tauri::command]
fn preview_knowledge_index(map: ProjectMap) -> String {
    render_knowledge_index(&map)
}

#[tauri::command]
fn preview_focused_context(
    map: ProjectMap,
    target: String,
    max_hops: usize,
) -> Result<String, String> {
    render_focused_context(&map, &target, max_hops)
}

#[tauri::command]
fn preview_architecture_docs(map: ProjectMap) -> String {
    render_architecture_docs(&map)
}

#[tauri::command]
fn preview_business_rules(map: ProjectMap) -> String {
    render_business_rules_docs(&map)
}

#[tauri::command]
fn export_business_rules_cmd(map: ProjectMap, out_path: String) -> Result<(), String> {
    export_business_rules_docs(&map, &PathBuf::from(out_path))
}

#[tauri::command]
fn export_knowledge_pack_cmd(
    map: ProjectMap,
    out_dir: String,
) -> Result<KnowledgePackManifest, String> {
    export_knowledge_pack(&map, &PathBuf::from(out_dir))
}

#[tauri::command]
fn export_architecture_docs_cmd(map: ProjectMap, out_path: String) -> Result<(), String> {
    export_architecture_docs(&map, &PathBuf::from(out_path))
}

#[tauri::command]
fn save_project_analysis_cmd(map: ProjectMap) -> Result<AnalysisExportResult, String> {
    export_project_analysis(&map)
}

#[tauri::command]
fn install_ai_skill_cmd() -> Result<SkillInstallResult, String> {
    install_ai_skill()
}

#[tauri::command]
fn get_ai_skill_status_cmd() -> Result<SkillInstallResult, String> {
    get_ai_skill_status()
}

#[tauri::command]
fn generate_symbol_ai_doc(
    map: ProjectMap,
    symbol_ids: Vec<String>,
    options: Option<SymbolAiDocOptions>,
) -> Result<String, String> {
    render_symbol_ai_doc(&map, &symbol_ids, options)
}

#[tauri::command]
fn export_symbol_ai_doc_cmd(
    map: ProjectMap,
    symbol_ids: Vec<String>,
    options: Option<SymbolAiDocOptions>,
    out_path: String,
) -> Result<(), String> {
    export_symbol_ai_doc(&map, &symbol_ids, options, &PathBuf::from(out_path))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            scan_project,
            get_impact,
            preview_knowledge_index,
            preview_focused_context,
            preview_architecture_docs,
            preview_business_rules,
            export_business_rules_cmd,
            export_knowledge_pack_cmd,
            export_architecture_docs_cmd,
            save_project_analysis_cmd,
            install_ai_skill_cmd,
            get_ai_skill_status_cmd,
            generate_symbol_ai_doc,
            export_symbol_ai_doc_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
