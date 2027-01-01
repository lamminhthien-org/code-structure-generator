import type { ImpactResult, ProjectMap, SymbolAiDocOptions, SymbolNode } from "./types";

export function buildDemoSymbolAiDoc(
  map: ProjectMap,
  symbolIds: string[],
  options?: SymbolAiDocOptions
): string {
  const includeRelated = Boolean(options?.include_related_symbols);
  const maxHops = Math.max(1, Math.min(2, options?.max_hops ?? 1));

  const symById = new Map<string, { fileId: string; filePath: string; sym: SymbolNode }>();
  for (const file of map.files) {
    for (const sym of file.symbols) {
      symById.set(sym.id, { fileId: file.id, filePath: file.rel_path, sym });
    }
  }

  const targetIds = new Set<string>(symbolIds.filter((id) => symById.has(id)));
  const includedIds = new Set<string>(targetIds);

  if (includeRelated) {
    let frontier = Array.from(targetIds);
    for (let hop = 0; hop < maxHops; hop++) {
      const next: string[] = [];
      for (const id of frontier) {
        for (const edge of map.symbol_edges) {
          if (edge.from_symbol_id === id && symById.has(edge.to_symbol_id) && !includedIds.has(edge.to_symbol_id)) {
            includedIds.add(edge.to_symbol_id);
            next.push(edge.to_symbol_id);
          }
          if (edge.to_symbol_id === id && symById.has(edge.from_symbol_id) && !includedIds.has(edge.from_symbol_id)) {
            includedIds.add(edge.from_symbol_id);
            next.push(edge.from_symbol_id);
          }
        }
      }
      frontier = next;
    }
  }

  const includedEntries = Array.from(includedIds)
    .map((id) => symById.get(id)!)
    .filter(Boolean);

  if (includedEntries.length === 0) {
    return "# AI Function Document (Demo Preview)\n\nNo matching symbols found in the current project map.";
  }

  const targetNames = Array.from(targetIds)
    .map((id) => symById.get(id)?.sym.name)
    .filter(Boolean)
    .join(", ");

  const relevantFiles = Array.from(new Set(includedEntries.map((e) => e.filePath))).sort();
  const dataStructures = includedEntries.filter((e) =>
    ["Struct", "Interface", "TypeAlias", "Enum", "Class", "Trait"].includes(e.sym.kind)
  );
  const configs = includedEntries.filter((e) =>
    ["Const", "Variable"].includes(e.sym.kind)
  );

  const lines: string[] = [
    `# AI Function Document: ${targetNames || "Selected Symbols"}`,
    "",
    `> Generated in **browser demo preview** mode${
      includeRelated ? ` (including connected symbols, ${maxHops} hop${maxHops > 1 ? "s" : ""})` : ""
    }. Launch the Tauri desktop app for full AST-backed analysis.`,
    "",
    "## Relevant File Paths",
    "",
    ...relevantFiles.map((f) => `- \`${f}\``),
    "",
    "## Function Specifications",
    "",
  ];

  for (const entry of includedEntries) {
    const { sym, filePath } = entry;
    const isTarget = targetIds.has(sym.id);
    const callers = map.symbol_edges
      .filter((e) => e.to_symbol_id === sym.id)
      .map((e) => symById.get(e.from_symbol_id))
      .filter(Boolean);
    const callees = map.symbol_edges
      .filter((e) => e.from_symbol_id === sym.id)
      .map((e) => symById.get(e.to_symbol_id))
      .filter(Boolean);

    lines.push(`### \`${sym.name}\`${isTarget ? " (target)" : " (related)"}`);
    lines.push(`- **Kind:** ${sym.kind} · **Visibility:** ${sym.visibility}`);
    lines.push(`- **Location:** \`${filePath}:${sym.span.start_line}-${sym.span.end_line}\``);
    if (sym.signature) {
      lines.push(`- **Signature:** \`${sym.signature.replace(/`/g, "'")}\``);
    }
    lines.push(
      callers.length > 0
        ? `- **Callers (${callers.length}):** ${callers.map((c) => `\`${c!.sym.name}\` (\`${c!.filePath}\`)`).join(", ")}`
        : "- **Callers:** None recorded"
    );
    lines.push(
      callees.length > 0
        ? `- **Callees (${callees.length}):** ${callees.map((c) => `\`${c!.sym.name}\` (\`${c!.filePath}\`)`).join(", ")}`
        : "- **Callees:** None recorded"
    );
    lines.push("");
  }

  lines.push("## Referenced Data Structures", "");
  if (dataStructures.length > 0) {
    for (const ds of dataStructures) {
      lines.push(`- \`${ds.sym.name}\` (${ds.sym.kind}) — \`${ds.filePath}:${ds.sym.span.start_line}\``);
    }
  } else {
    lines.push("- None directly referenced in demo snapshot.");
  }
  lines.push("");

  lines.push("## Configurations", "");
  if (configs.length > 0) {
    for (const cfg of configs) {
      lines.push(`- \`${cfg.sym.name}\` (${cfg.sym.kind}) — \`${cfg.filePath}:${cfg.sym.span.start_line}\``);
    }
  } else {
    lines.push("- No constant or variable configuration symbols directly referenced.");
  }
  lines.push("");

  return lines.join("\n");
}

export function computeDemoImpact(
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
