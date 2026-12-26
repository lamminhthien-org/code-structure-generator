use std::path::PathBuf;
use std::sync::{Arc, RwLock};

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

#[derive(Default)]
pub struct ProjectMapState(pub Arc<RwLock<Option<ProjectMap>>>);

async fn with_project_map<T, F>(
    map: Option<ProjectMap>,
    state: tauri::State<'_, ProjectMapState>,
    f: F,
) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&ProjectMap) -> Result<T, String> + Send + 'static,
{
    let cache = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(ref provided) = map {
            f(provided)
        } else {
            let guard = cache
                .read()
                .map_err(|_| "Failed to acquire read lock on cached project map".to_string())?;
            let cached = guard
                .as_ref()
                .ok_or_else(|| "No project map cached. Please scan a project first.".to_string())?;
            f(cached)
        }
    })
    .await
    .map_err(|e| format!("Background task failed: {e}"))?
}

#[tauri::command]
async fn scan_project(
    root_path: String,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<ProjectMap, String> {
    let cache = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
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

        let mut guard = cache
            .write()
            .map_err(|_| "Failed to acquire write lock on project map cache".to_string())?;
        *guard = Some(map.clone());

        Ok(map)
    })
    .await
    .map_err(|e| format!("Background task failed: {e}"))?
}

#[tauri::command]
async fn get_impact(
    map: Option<ProjectMap>,
    target_file_id: String,
    max_hops: usize,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<ImpactResult, String> {
    with_project_map(map, state, move |m| {
        if !m.files.iter().any(|f| f.id == target_file_id) {
            return Err(format!("File not found in project map: {target_file_id}"));
        }
        Ok(impact_analysis(m, &target_file_id, max_hops))
    })
    .await
}

#[tauri::command]
async fn preview_knowledge_index(
    map: Option<ProjectMap>,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<String, String> {
    with_project_map(map, state, |m| Ok(render_knowledge_index(m))).await
}

#[tauri::command]
async fn preview_focused_context(
    map: Option<ProjectMap>,
    target: String,
    max_hops: usize,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<String, String> {
    with_project_map(map, state, move |m| {
        render_focused_context(m, &target, max_hops)
    })
    .await
}

#[tauri::command]
async fn preview_architecture_docs(
    map: Option<ProjectMap>,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<String, String> {
    with_project_map(map, state, |m| Ok(render_architecture_docs(m))).await
}

#[tauri::command]
async fn preview_business_rules(
    map: Option<ProjectMap>,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<String, String> {
    with_project_map(map, state, |m| Ok(render_business_rules_docs(m))).await
}

#[tauri::command]
async fn export_business_rules_cmd(
    map: Option<ProjectMap>,
    out_path: String,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<(), String> {
    with_project_map(map, state, move |m| {
        export_business_rules_docs(m, &PathBuf::from(out_path))
    })
    .await
}

#[tauri::command]
async fn export_knowledge_pack_cmd(
    map: Option<ProjectMap>,
    out_dir: String,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<KnowledgePackManifest, String> {
    with_project_map(map, state, move |m| {
        export_knowledge_pack(m, &PathBuf::from(out_dir))
    })
    .await
}

#[tauri::command]
async fn export_architecture_docs_cmd(
    map: Option<ProjectMap>,
    out_path: String,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<(), String> {
    with_project_map(map, state, move |m| {
        export_architecture_docs(m, &PathBuf::from(out_path))
    })
    .await
}

#[tauri::command]
async fn save_project_analysis_cmd(
    map: Option<ProjectMap>,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<AnalysisExportResult, String> {
    with_project_map(map, state, export_project_analysis).await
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
async fn generate_symbol_ai_doc(
    map: Option<ProjectMap>,
    symbol_ids: Vec<String>,
    options: Option<SymbolAiDocOptions>,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<String, String> {
    with_project_map(map, state, move |m| {
        render_symbol_ai_doc(m, &symbol_ids, options)
    })
    .await
}

#[tauri::command]
async fn export_symbol_ai_doc_cmd(
    map: Option<ProjectMap>,
    symbol_ids: Vec<String>,
    options: Option<SymbolAiDocOptions>,
    out_path: String,
    state: tauri::State<'_, ProjectMapState>,
) -> Result<(), String> {
    with_project_map(map, state, move |m| {
        export_symbol_ai_doc(m, &symbol_ids, options, &PathBuf::from(out_path))
    })
    .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ProjectMapState::default())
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
