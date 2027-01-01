import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  buildDemoProjectMap,
  buildDemoSymbolAiDoc,
  computeDemoImpact,
} from "./demoData";
import type {
  AnalysisExportResult,
  ImpactResult,
  KnowledgePackManifest,
  ProjectMap,
  SkillInstallResult,
  SymbolAiDocOptions,
} from "./types";

export { buildDemoProjectMap } from "./demoData";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export async function pickFolder(title = "Select Project Folder"): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  if (typeof selected === "string") {
    return selected;
  }
  return null;
}

export async function pickSaveFile(
  defaultPath: string,
  title = "Save File"
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await save({
    defaultPath,
    title,
    filters: [{ name: "Markdown", extensions: ["md"] }],
  });
  return selected ?? null;
}

export async function scanProject(rootPath: string): Promise<ProjectMap> {
  if (!isTauriRuntime()) {
    return buildDemoProjectMap(rootPath || "/demo/workspace");
  }
  return invoke<ProjectMap>("scan_project", { rootPath });
}

export async function getImpact(
  map: ProjectMap,
  targetFileId: string,
  maxHops: number
): Promise<ImpactResult> {
  if (!isTauriRuntime()) {
    return computeDemoImpact(map, targetFileId, maxHops);
  }
  return invoke<ImpactResult>("get_impact", { map: null, targetFileId, maxHops });
}

export async function previewKnowledgeIndex(map: ProjectMap): Promise<string> {
  if (!isTauriRuntime()) {
    return `# Codebase Knowledge Index (Demo Preview)\n\n- **Root**: \`${map.root_path}\`\n- **Files**: ${map.metrics.total_files}\n- **Symbols**: ${map.metrics.total_symbols}\n- **Edges**: ${map.metrics.total_edges}\n\n## Top Hubs\n${map.metrics.top_hubs
      .slice(0, 5)
      .map((h) => `- \`${h.file_id}\` (in: ${h.in_degree}, out: ${h.out_degree})`)
      .join("\n")}\n\n> Open in the Tauri desktop app to scan real repositories and export full Knowledge Packs.`;
  }
  return invoke<string>("preview_knowledge_index", { map: null });
}

export async function previewFocusedContext(
  _map: ProjectMap,
  target: string,
  maxHops: number
): Promise<string> {
  if (!isTauriRuntime()) {
    return `# Focused Context: \`${target}\` (max_hops=${maxHops})\n\n> Demo preview mode. Launch via \`tauri dev\` for full AST-backed context generation.`;
  }
  return invoke<string>("preview_focused_context", { map: null, target, maxHops });
}

export async function previewArchitectureDocs(map: ProjectMap): Promise<string> {
  if (!isTauriRuntime()) {
    const edges = map.file_edges
      .map(
        (e) =>
          `  ${e.from_file_id.replace(/[^a-zA-Z0-9]/g, "_")} --> ${e.to_file_id.replace(/[^a-zA-Z0-9]/g, "_")}`
      )
      .join("\n");
    return `# Architecture Overview (Demo Preview)\n\n\`\`\`mermaid\nflowchart LR\n${edges}\n\`\`\`\n\n## External Dependencies\n${map.external_deps.map((d) => `- \`${d}\``).join("\n")}`;
  }
  return invoke<string>("preview_architecture_docs", { map: null });
}

export async function previewBusinessRules(map: ProjectMap): Promise<string> {
  if (!isTauriRuntime()) {
    const lines = map.business_rules.map(
      (r) =>
        `- **${r.name}** (\`${r.file_id}\` L${r.span.start_line}-L${r.span.end_line}, \`${r.framework}\`)`
    );
    return `# Business Rules & Test Scenarios (Demo Preview)\n\nTotal rules: ${map.business_rules.length}\n\n${lines.join("\n")}`;
  }
  return invoke<string>("preview_business_rules", { map: null });
}

export async function exportBusinessRules(
  _map: ProjectMap,
  outPath: string
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<void>("export_business_rules_cmd", { map: null, outPath });
}

export async function exportKnowledgePack(
  _map: ProjectMap,
  outDir: string
): Promise<KnowledgePackManifest> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<KnowledgePackManifest>("export_knowledge_pack_cmd", {
    map: null,
    outDir,
  });
}

export async function exportArchitectureDocs(
  _map: ProjectMap,
  outPath: string
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<void>("export_architecture_docs_cmd", { map: null, outPath });
}

export async function saveProjectAnalysis(
  map: ProjectMap
): Promise<AnalysisExportResult> {
  if (!isTauriRuntime()) {
    const cleanRoot = map.root_path.replace(/\/+$/, "");
    return {
      analysis_dir: `${cleanRoot}-code-structure-analyze`,
      total_files: map.metrics.total_files,
      total_symbols: map.metrics.total_symbols,
      module_doc_count: 1,
    };
  }
  return invoke<AnalysisExportResult>("save_project_analysis_cmd", { map: null });
}

export async function installAiSkill(): Promise<SkillInstallResult> {
  if (!isTauriRuntime()) {
    return {
      skill_name: "code-structure",
      slash_command: "/code-structure",
      installed_paths: [
        "~/.agents/skills/code-structure/SKILL.md",
        "~/.claude/skills/code-structure/SKILL.md",
      ],
      is_installed: true,
    };
  }
  return invoke<SkillInstallResult>("install_ai_skill_cmd");
}

export async function getAiSkillStatus(): Promise<SkillInstallResult> {
  if (!isTauriRuntime()) {
    return {
      skill_name: "code-structure",
      slash_command: "/code-structure",
      installed_paths: [],
      is_installed: false,
    };
  }
  return invoke<SkillInstallResult>("get_ai_skill_status_cmd");
}

export async function generateSymbolAiDoc(
  map: ProjectMap,
  symbolIds: string[],
  options?: SymbolAiDocOptions
): Promise<string> {
  if (!isTauriRuntime()) {
    return buildDemoSymbolAiDoc(map, symbolIds, options);
  }
  return invoke<string>("generate_symbol_ai_doc", { map: null, symbolIds, options });
}

export async function exportSymbolAiDoc(
  _map: ProjectMap,
  symbolIds: string[],
  outPath: string,
  options?: SymbolAiDocOptions
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<void>("export_symbol_ai_doc_cmd", {
    map: null,
    symbolIds,
    options,
    outPath,
  });
}
