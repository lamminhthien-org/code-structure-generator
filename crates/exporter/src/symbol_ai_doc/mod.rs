mod render;
mod resolve;
mod sections;
mod signature;
mod source;
mod types;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use csg_core::{BusinessRule, FileNode, ProjectMap, ReferenceEdge, SymbolNode};
use serde::{Deserialize, Serialize};

use self::render::build_function_details;
use self::resolve::{
    build_file_roles, expand_related_symbols, resolve_data_structures, resolve_primary_targets,
};
use self::sections::render_document;
use self::source::SourceCache;
use self::types::{detect_config_constants, detect_env_vars, is_data_structure_kind};

const MAX_RELATED_SYMBOLS: usize = 15;
const MAX_DATA_STRUCTURES: usize = 25;
const MAX_TYPE_SNIPPET_LINES: usize = 60;
const MAX_CONST_SNIPPET_LINES: usize = 20;
const MAX_CONST_ITEMS: usize = 20;
const MAX_SIGNATURE_LINES: usize = 10;
const MAX_MERMAID_EDGES: usize = 30;

fn default_max_hops() -> usize {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolAiDocOptions {
    #[serde(default)]
    pub include_related_symbols: bool,
    #[serde(default = "default_max_hops")]
    pub max_hops: usize,
}

impl Default for SymbolAiDocOptions {
    fn default() -> Self {
        Self {
            include_related_symbols: false,
            max_hops: default_max_hops(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SymbolRefEntry<'a> {
    pub(super) file: &'a FileNode,
    pub(super) symbol: &'a SymbolNode,
}

pub(super) struct ParsedParam {
    pub(super) name: String,
    pub(super) param_type: String,
    pub(super) optional_or_default: String,
}

pub(super) struct FunctionDetails<'a> {
    pub(super) entry: SymbolRefEntry<'a>,
    pub(super) doc_comment: Option<String>,
    pub(super) full_signature: String,
    pub(super) params: Vec<ParsedParam>,
    pub(super) return_type: Option<String>,
    pub(super) callers: Vec<&'a ReferenceEdge>,
    pub(super) callees: Vec<&'a ReferenceEdge>,
    pub(super) business_rules: Vec<&'a BusinessRule>,
}

pub(super) struct EnvVarHit {
    pub(super) key: String,
    pub(super) file_rel_path: String,
    pub(super) line: usize,
    pub(super) source_scope: &'static str,
}

/// Render a rich, AI-ready Markdown context document for one or more selected symbols.
pub fn render_symbol_ai_doc(
    map: &ProjectMap,
    symbol_ids: &[String],
    options: Option<SymbolAiDocOptions>,
) -> Result<String, String> {
    if symbol_ids.is_empty() {
        return Err("At least one symbol must be selected".to_string());
    }

    let opts = options.unwrap_or_default();
    let max_hops = opts.max_hops.clamp(1, 2);

    // Build lookup indexes
    let mut by_id: HashMap<&str, SymbolRefEntry<'_>> = HashMap::new();
    let mut by_name: HashMap<&str, Vec<SymbolRefEntry<'_>>> = HashMap::new();
    let mut files_by_id: HashMap<&str, &FileNode> = HashMap::new();
    let mut type_symbols_by_name: HashMap<&str, Vec<SymbolRefEntry<'_>>> = HashMap::new();

    for file in &map.files {
        files_by_id.insert(file.id.as_str(), file);
        for sym in &file.symbols {
            let entry = SymbolRefEntry { file, symbol: sym };
            by_id.insert(sym.id.as_str(), entry);
            by_name.entry(sym.name.as_str()).or_default().push(entry);
            if is_data_structure_kind(sym.kind) {
                type_symbols_by_name
                    .entry(sym.name.as_str())
                    .or_default()
                    .push(entry);
            }
        }
    }

    let primary_targets = resolve_primary_targets(symbol_ids, &by_id, &by_name)?;

    let (related_targets, related_id_set): (Vec<SymbolRefEntry<'_>>, BTreeSet<&str>) =
        if opts.include_related_symbols {
            expand_related_symbols(map, &primary_targets, &by_id, max_hops)
        } else {
            (Vec::new(), BTreeSet::new())
        };

    let mut cache = SourceCache::new(&map.root_path);

    let primary_details: Vec<FunctionDetails<'_>> = primary_targets
        .iter()
        .map(|&entry| build_function_details(map, entry, &mut cache))
        .collect();

    let related_details: Vec<FunctionDetails<'_>> = related_targets
        .iter()
        .map(|&entry| build_function_details(map, entry, &mut cache))
        .collect();

    let data_structures = resolve_data_structures(
        &primary_details,
        &related_details,
        &type_symbols_by_name,
        &mut cache,
    );

    let env_vars = detect_env_vars(&primary_targets, &mut cache);
    let config_consts = detect_config_constants(map, &primary_targets, &by_id, &files_by_id);

    let file_roles = build_file_roles(
        &primary_targets,
        &related_targets,
        &primary_details,
        &data_structures,
        &config_consts,
        &files_by_id,
    );

    Ok(render_document(
        map,
        max_hops,
        &primary_targets,
        &related_targets,
        &related_id_set,
        &primary_details,
        &related_details,
        &data_structures,
        &env_vars,
        &config_consts,
        &file_roles,
        &by_id,
        &mut cache,
    ))
}

/// Export the rendered AI Function Context Document to `out_path`.
pub fn export_symbol_ai_doc(
    map: &ProjectMap,
    symbol_ids: &[String],
    options: Option<SymbolAiDocOptions>,
    out_path: &Path,
) -> Result<(), String> {
    let markdown = render_symbol_ai_doc(map, symbol_ids, options)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {e}"))?;
        }
    }
    fs::write(out_path, markdown)
        .map_err(|e| format!("Failed to write AI document to {}: {e}", out_path.display()))
}
