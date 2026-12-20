use std::path::PathBuf;

use csg_analyzer_rust::RustAnalyzer;
use csg_analyzer_ts::TsAnalyzer;
use csg_core::{
    build_project_map, discover_files, impact_analysis, ImpactResult, LanguageAnalyzer, ProjectMap,
};
use csg_exporter::{
    export_architecture_docs, export_knowledge_pack, export_project_analysis, get_ai_skill_status,
    install_ai_skill, render_architecture_docs, render_focused_context, render_knowledge_index,
    AnalysisExportResult, KnowledgePackManifest, SkillInstallResult,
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

    Ok(build_project_map(root_path, files, diagnostics))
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
            export_knowledge_pack_cmd,
            export_architecture_docs_cmd,
            save_project_analysis_cmd,
            install_ai_skill_cmd,
            get_ai_skill_status_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
