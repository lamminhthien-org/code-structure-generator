mod architecture;
mod business_rules;
mod focused_context;
mod knowledge_pack;
mod skill;
mod symbol_ai_doc;
mod util;

pub use architecture::{export_architecture_docs, render_architecture_docs};
pub use business_rules::{export_business_rules_docs, render_business_rules_docs};
pub use focused_context::render_focused_context;
pub use knowledge_pack::{
    export_knowledge_pack, render_knowledge_index, KnowledgePackManifest, ModuleDocEntry,
};
pub use skill::{
    default_analysis_dir, export_project_analysis, get_ai_skill_status, install_ai_skill,
    install_ai_skill_in_home, render_code_structure_skill, AnalysisExportResult,
    SkillInstallResult, SKILL_NAME,
};
pub use symbol_ai_doc::{export_symbol_ai_doc, render_symbol_ai_doc, SymbolAiDocOptions};

#[cfg(test)]
mod tests;
