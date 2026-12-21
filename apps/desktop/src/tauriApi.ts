import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AnalysisExportResult,
  ImpactResult,
  KnowledgePackManifest,
  ProjectMap,
  SkillInstallResult,
} from "./types";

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
  return invoke<ImpactResult>("get_impact", { map, targetFileId, maxHops });
}

export async function previewKnowledgeIndex(map: ProjectMap): Promise<string> {
  if (!isTauriRuntime()) {
    return `# Codebase Knowledge Index (Demo Preview)\n\n- **Root**: \`${map.root_path}\`\n- **Files**: ${map.metrics.total_files}\n- **Symbols**: ${map.metrics.total_symbols}\n- **Edges**: ${map.metrics.total_edges}\n\n## Top Hubs\n${map.metrics.top_hubs
      .slice(0, 5)
      .map((h) => `- \`${h.file_id}\` (in: ${h.in_degree}, out: ${h.out_degree})`)
      .join("\n")}\n\n> Open in the Tauri desktop app to scan real repositories and export full Knowledge Packs.`;
  }
  return invoke<string>("preview_knowledge_index", { map });
}

export async function previewFocusedContext(
  map: ProjectMap,
  target: string,
  maxHops: number
): Promise<string> {
  if (!isTauriRuntime()) {
    return `# Focused Context: \`${target}\` (max_hops=${maxHops})\n\n> Demo preview mode. Launch via \`tauri dev\` for full AST-backed context generation.`;
  }
  return invoke<string>("preview_focused_context", { map, target, maxHops });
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
  return invoke<string>("preview_architecture_docs", { map });
}

export async function previewBusinessRules(map: ProjectMap): Promise<string> {
  if (!isTauriRuntime()) {
    const lines = map.business_rules.map(
      (r) =>
        `- **${r.name}** (\`${r.file_id}\` L${r.span.start_line}-L${r.span.end_line}, \`${r.framework}\`)`
    );
    return `# Business Rules & Test Scenarios (Demo Preview)\n\nTotal rules: ${map.business_rules.length}\n\n${lines.join("\n")}`;
  }
  return invoke<string>("preview_business_rules", { map });
}

export async function exportBusinessRules(
  map: ProjectMap,
  outPath: string
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<void>("export_business_rules_cmd", { map, outPath });
}

export async function exportKnowledgePack(
  map: ProjectMap,
  outDir: string
): Promise<KnowledgePackManifest> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<KnowledgePackManifest>("export_knowledge_pack_cmd", {
    map,
    outDir,
  });
}

export async function exportArchitectureDocs(
  map: ProjectMap,
  outPath: string
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Exporting to disk requires the Tauri desktop runtime.");
  }
  return invoke<void>("export_architecture_docs_cmd", { map, outPath });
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
  return invoke<AnalysisExportResult>("save_project_analysis_cmd", { map });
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

function computeDemoImpact(
  map: ProjectMap,
  targetFileId: string,
  maxHops: number
): ImpactResult {
  const upstream = map.file_edges
    .filter((e) => e.from_file_id === targetFileId)
    .map((e) => e.to_file_id);
  const downstream = map.file_edges
    .filter((e) => e.to_file_id === targetFileId)
    .map((e) => e.from_file_id);
  const callers = map.symbol_edges.filter((e) => e.to_file_id === targetFileId);
  const callees = map.symbol_edges.filter((e) => e.from_file_id === targetFileId);
  return {
    target_file_id: targetFileId,
    max_hops: maxHops,
    upstream,
    downstream,
    callers,
    callees,
  };
}

export function buildDemoProjectMap(rootPath: string): ProjectMap {
  return {
    root_path: rootPath,
    scanned_at: new Date().toISOString(),
    languages: ["TypeScript", "Tsx", "Rust"],
    files: [
      {
        id: "src/app.tsx",
        rel_path: "src/app.tsx",
        abs_path: `${rootPath}/src/app.tsx`,
        language: "Tsx",
        size_bytes: 1240,
        line_count: 48,
        imports: [
          {
            raw_specifier: "./services/user",
            resolved_file_id: "src/services/user.ts",
            external_package: null,
            imported_names: ["fetchUser"],
            is_type_only: false,
            is_dynamic: false,
            line: 1,
          },
          {
            raw_specifier: "react",
            resolved_file_id: null,
            external_package: "react",
            imported_names: ["useState"],
            is_type_only: false,
            is_dynamic: false,
            line: 2,
          },
        ],
        exports: [
          {
            name: "App",
            local_name: "App",
            kind: "Named",
            reexport_source: null,
            line: 5,
          },
        ],
        symbols: [
          {
            id: "src/app.tsx:App",
            name: "App",
            kind: "Function",
            visibility: "Public",
            signature: "function App()",
            span: { start_line: 5, end_line: 45 },
            references: [
              {
                target_name: "fetchUser",
                target_file_id: "src/services/user.ts",
                target_symbol_id: "src/services/user.ts:fetchUser",
                line: 14,
                is_call: true,
              },
            ],
          },
        ],
        business_rules: [],
      },
      {
        id: "src/services/user.ts",
        rel_path: "src/services/user.ts",
        abs_path: `${rootPath}/src/services/user.ts`,
        language: "TypeScript",
        size_bytes: 890,
        line_count: 32,
        imports: [
          {
            raw_specifier: "../db/client",
            resolved_file_id: "src/db/client.ts",
            external_package: null,
            imported_names: ["query"],
            is_type_only: false,
            is_dynamic: false,
            line: 1,
          },
        ],
        exports: [
          {
            name: "fetchUser",
            local_name: "fetchUser",
            kind: "Named",
            reexport_source: null,
            line: 4,
          },
        ],
        symbols: [
          {
            id: "src/services/user.ts:fetchUser",
            name: "fetchUser",
            kind: "Function",
            visibility: "Public",
            signature: "async function fetchUser(id: string)",
            span: { start_line: 4, end_line: 30 },
            references: [
              {
                target_name: "query",
                target_file_id: "src/db/client.ts",
                target_symbol_id: "src/db/client.ts:query",
                line: 12,
                is_call: true,
              },
            ],
          },
        ],
        business_rules: [],
      },
      {
        id: "src/db/client.ts",
        rel_path: "src/db/client.ts",
        abs_path: `${rootPath}/src/db/client.ts`,
        language: "TypeScript",
        size_bytes: 512,
        line_count: 20,
        imports: [],
        exports: [
          {
            name: "query",
            local_name: "query",
            kind: "Named",
            reexport_source: null,
            line: 2,
          },
        ],
        symbols: [
          {
            id: "src/db/client.ts:query",
            name: "query",
            kind: "Function",
            visibility: "Public",
            signature: "function query(sql: string)",
            span: { start_line: 2, end_line: 18 },
            references: [],
          },
        ],
        business_rules: [],
      },
    ],
    file_edges: [
      {
        from_file_id: "src/app.tsx",
        to_file_id: "src/services/user.ts",
        specifier: "./services/user",
        imported_names: ["fetchUser"],
      },
      {
        from_file_id: "src/services/user.ts",
        to_file_id: "src/db/client.ts",
        specifier: "../db/client",
        imported_names: ["query"],
      },
    ],
    symbol_edges: [
      {
        from_file_id: "src/app.tsx",
        from_symbol_id: "src/app.tsx:App",
        to_file_id: "src/services/user.ts",
        to_symbol_id: "src/services/user.ts:fetchUser",
        to_symbol_name: "fetchUser",
        line: 14,
        is_call: true,
      },
      {
        from_file_id: "src/services/user.ts",
        from_symbol_id: "src/services/user.ts:fetchUser",
        to_file_id: "src/db/client.ts",
        to_symbol_id: "src/db/client.ts:query",
        to_symbol_name: "query",
        line: 12,
        is_call: true,
      },
    ],
    business_rules: [
      {
        id: "src/services/user.test.ts::UserService::returns user profile when id exists@L5",
        name: "returns user profile when id exists",
        suite: ["UserService"],
        file_id: "src/services/user.ts",
        span: { start_line: 5, end_line: 14 },
        framework: "vitest",
        exercised_symbols: ["fetchUser", "query"],
      },
    ],
    external_deps: ["react"],
    diagnostics: [],
    metrics: {
      total_files: 3,
      total_symbols: 3,
      total_edges: 2,
      total_business_rules: 1,
      cycles: [],
      entry_points: ["src/app.tsx"],
      orphan_files: [],
      top_hubs: [
        { file_id: "src/services/user.ts", in_degree: 1, out_degree: 1 },
        { file_id: "src/db/client.ts", in_degree: 1, out_degree: 0 },
        { file_id: "src/app.tsx", in_degree: 0, out_degree: 1 },
      ],
    },
  };
}
