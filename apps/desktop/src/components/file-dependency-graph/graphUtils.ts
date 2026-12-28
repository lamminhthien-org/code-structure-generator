import type { ProjectMap } from "../../types";
import {
  COL_GAP,
  MAX_NODES_PER_COL,
  NODE_HEIGHT,
  NODE_WIDTH,
  ROW_GAP,
  basename,
  type AggregatedFileEdge,
  type DirectionFilter,
  type FileIndex,
  type FileSubgraph,
  type IndexedFile,
  type PositionedFileNode,
} from "./types";

export function buildFileIndex(projectMap: ProjectMap): FileIndex {
  const entrySet = new Set(projectMap.metrics.entry_points);
  const cycleFileSet = new Set<string>();
  const cycleEdgeSet = new Set<string>();
  for (const cycle of projectMap.metrics.cycles) {
    for (let i = 0; i < cycle.length; i++) {
      cycleFileSet.add(cycle[i]);
      cycleEdgeSet.add(`${cycle[i]}->${cycle[(i + 1) % cycle.length]}`);
    }
  }

  const byId = new Map<string, IndexedFile>();
  const all: IndexedFile[] = [];

  for (const file of projectMap.files) {
    const item: IndexedFile = {
      file,
      fileName: basename(file.rel_path),
      incomingCount: 0,
      outgoingCount: 0,
      isEntryPoint: entrySet.has(file.id),
      inCycle: cycleFileSet.has(file.id),
    };
    byId.set(file.id, item);
    all.push(item);
  }

  const edgeMap = new Map<string, AggregatedFileEdge>();
  for (const e of projectMap.file_edges) {
    if (e.from_file_id === e.to_file_id) continue;
    if (!byId.has(e.from_file_id) || !byId.has(e.to_file_id)) continue;
    const key = `${e.from_file_id}->${e.to_file_id}`;
    const existing = edgeMap.get(key);
    if (existing) {
      for (const name of e.imported_names) {
        if (!existing.importedNames.includes(name)) {
          existing.importedNames.push(name);
        }
      }
    } else {
      edgeMap.set(key, {
        id: key,
        fromId: e.from_file_id,
        toId: e.to_file_id,
        specifier: e.specifier,
        importedNames: [...e.imported_names],
        isCycle: cycleEdgeSet.has(key),
      });
    }
  }

  const incoming = new Map<string, AggregatedFileEdge[]>();
  const outgoing = new Map<string, AggregatedFileEdge[]>();

  for (const edge of edgeMap.values()) {
    const fromItem = byId.get(edge.fromId);
    const toItem = byId.get(edge.toId);
    if (fromItem) fromItem.outgoingCount += 1;
    if (toItem) toItem.incomingCount += 1;

    const outList = outgoing.get(edge.fromId) ?? [];
    outList.push(edge);
    outgoing.set(edge.fromId, outList);

    const inList = incoming.get(edge.toId) ?? [];
    inList.push(edge);
    incoming.set(edge.toId, inList);
  }

  all.sort((a, b) => {
    const degA = a.incomingCount + a.outgoingCount;
    const degB = b.incomingCount + b.outgoingCount;
    if (degB !== degA) return degB - degA;
    return a.file.rel_path.localeCompare(b.file.rel_path);
  });

  return { all, byId, incoming, outgoing, totalEdges: edgeMap.size };
}

export function buildFileSubgraph(
  index: FileIndex,
  focusedId: string | null,
  direction: DirectionFilter,
  maxHops: 1 | 2,
  hiddenFileIds: Set<string>
): FileSubgraph {
  const empty: FileSubgraph = {
    nodes: [],
    nodeById: new Map<string, PositionedFileNode>(),
    edges: [],
    totalWidth: 400,
    totalHeight: 300,
    truncatedCount: 0,
  };
  if (!focusedId) return empty;
  const focusItem = index.byId.get(focusedId);
  if (!focusItem) return empty;

  const colMap = new Map<string, number>();
  const roleMap = new Map<string, "focus" | "incoming" | "outgoing">();
  colMap.set(focusItem.file.id, 0);
  roleMap.set(focusItem.file.id, "focus");
  let truncatedCount = 0;

  if (direction === "both" || direction === "in") {
    let frontier = [focusItem.file.id];
    for (let hop = 1; hop <= maxHops; hop++) {
      const nextFrontier: string[] = [];
      const candidates = new Set<string>();
      for (const id of frontier) {
        for (const e of index.incoming.get(id) ?? []) {
          if (!colMap.has(e.fromId) && !hiddenFileIds.has(e.fromId)) {
            candidates.add(e.fromId);
          }
        }
      }
      const sorted = Array.from(candidates).sort();
      const kept = sorted.slice(0, MAX_NODES_PER_COL);
      if (sorted.length > MAX_NODES_PER_COL) {
        truncatedCount += sorted.length - MAX_NODES_PER_COL;
      }
      for (const id of kept) {
        colMap.set(id, -hop);
        roleMap.set(id, "incoming");
        nextFrontier.push(id);
      }
      frontier = nextFrontier;
    }
  }

  if (direction === "both" || direction === "out") {
    let frontier = [focusItem.file.id];
    for (let hop = 1; hop <= maxHops; hop++) {
      const nextFrontier: string[] = [];
      const candidates = new Set<string>();
      for (const id of frontier) {
        for (const e of index.outgoing.get(id) ?? []) {
          if (!colMap.has(e.toId) && !hiddenFileIds.has(e.toId)) {
            candidates.add(e.toId);
          }
        }
      }
      const sorted = Array.from(candidates).sort();
      const kept = sorted.slice(0, MAX_NODES_PER_COL);
      if (sorted.length > MAX_NODES_PER_COL) {
        truncatedCount += sorted.length - MAX_NODES_PER_COL;
      }
      for (const id of kept) {
        colMap.set(id, hop);
        roleMap.set(id, "outgoing");
        nextFrontier.push(id);
      }
      frontier = nextFrontier;
    }
  }

  const byCol = new Map<number, IndexedFile[]>();
  for (const [id, col] of colMap.entries()) {
    const item = index.byId.get(id);
    if (!item) continue;
    const list = byCol.get(col) ?? [];
    list.push(item);
    byCol.set(col, list);
  }

  const sortedCols = Array.from(byCol.keys()).sort((a, b) => a - b);
  let maxColHeight = NODE_HEIGHT;
  for (const col of sortedCols) {
    const list = byCol.get(col)!;
    list.sort((a, b) => a.file.rel_path.localeCompare(b.file.rel_path));
    const h = list.length * NODE_HEIGHT + Math.max(0, list.length - 1) * ROW_GAP;
    if (h > maxColHeight) maxColHeight = h;
  }

  const padX = 40;
  const padY = 40;
  const nodes: PositionedFileNode[] = [];
  const nodeById = new Map<string, PositionedFileNode>();

  sortedCols.forEach((col, colIdx) => {
    const list = byCol.get(col)!;
    const colHeight =
      list.length * NODE_HEIGHT + Math.max(0, list.length - 1) * ROW_GAP;
    const startY = padY + (maxColHeight - colHeight) / 2;
    const x = padX + colIdx * (NODE_WIDTH + COL_GAP);

    list.forEach((item, rowIdx) => {
      const y = startY + rowIdx * (NODE_HEIGHT + ROW_GAP);
      const pos: PositionedFileNode = {
        item,
        col,
        x,
        y,
        width: NODE_WIDTH,
        height: NODE_HEIGHT,
        role: roleMap.get(item.file.id) ?? "focus",
      };
      nodes.push(pos);
      nodeById.set(item.file.id, pos);
    });
  });

  const edges: AggregatedFileEdge[] = [];
  const seen = new Set<string>();
  for (const n of nodes) {
    for (const e of index.outgoing.get(n.item.file.id) ?? []) {
      if (nodeById.has(e.toId) && !seen.has(e.id)) {
        seen.add(e.id);
        edges.push(e);
      }
    }
  }

  const totalWidth = Math.max(
    400,
    padX * 2 +
      sortedCols.length * NODE_WIDTH +
      Math.max(0, sortedCols.length - 1) * COL_GAP
  );
  const totalHeight = Math.max(300, padY * 2 + maxColHeight);

  return { nodes, nodeById, edges, totalWidth, totalHeight, truncatedCount };
}

export function buildFileMarkdownNote(
  index: FileIndex,
  subgraph: FileSubgraph,
  focusedId: string | null,
  direction: DirectionFilter,
  maxHops: 1 | 2
): string {
  const focusItem = focusedId ? index.byId.get(focusedId) : null;
  if (!focusItem || subgraph.nodes.length === 0) return "";

  const dirLabel =
    direction === "both"
      ? "Both (Dependents & Dependencies)"
      : direction === "in"
        ? "Dependents"
        : "Dependencies";

  const tags: string[] = [];
  if (focusItem.isEntryPoint) tags.push("Entry Point");
  if (focusItem.inCycle) tags.push("In Cycle");

  const lines: string[] = [
    `# File Dependency Graph: \`${focusItem.file.rel_path}\``,
    "",
    `- **Language:** ${focusItem.file.language} · **Symbols:** ${focusItem.file.symbols.length}${
      tags.length > 0 ? ` · **Tags:** ${tags.join(", ")}` : ""
    }`,
    `- **View:** ${dirLabel} · ${maxHops} hop${maxHops > 1 ? "s" : ""} · ${subgraph.nodes.length} files · ${subgraph.edges.length} edges${
      subgraph.truncatedCount > 0 ? ` (+${subgraph.truncatedCount} hidden)` : ""
    }`,
    "",
    "## Graph",
    "",
    "```mermaid",
    "flowchart LR",
  ];

  const nodeIdMap = new Map<string, string>();
  subgraph.nodes.forEach((n, idx) => {
    const mId = `f${idx}`;
    nodeIdMap.set(n.item.file.id, mId);
    const safeLabel = n.item.file.rel_path.replace(/"/g, "'");
    lines.push(`  ${mId}["${safeLabel}"]`);
  });

  const focusMermaidId = nodeIdMap.get(focusItem.file.id);
  if (focusMermaidId) {
    lines.push(`  style ${focusMermaidId} stroke:#58a6ff,stroke-width:2px`);
  }

  for (const edge of subgraph.edges) {
    const fromM = nodeIdMap.get(edge.fromId);
    const toM = nodeIdMap.get(edge.toId);
    if (!fromM || !toM) continue;
    const imported =
      edge.importedNames.length > 0
        ? edge.importedNames.slice(0, 3).join(", ") +
          (edge.importedNames.length > 3 ? ` +${edge.importedNames.length - 3}` : "")
        : "";
    const label = [edge.isCycle ? "cycle" : "", imported]
      .filter(Boolean)
      .join(": ")
      .replace(/[|"]/g, "'");
    if (label) {
      lines.push(`  ${fromM} -->|${label}| ${toM}`);
    } else {
      lines.push(`  ${fromM} --> ${toM}`);
    }
  }

  lines.push("```", "");

  const incomingNodes = subgraph.nodes.filter((n) => n.role === "incoming");
  if (incomingNodes.length > 0) {
    lines.push(`## Dependents (${incomingNodes.length})`, "");
    for (const n of incomingNodes) {
      const directEdge = subgraph.edges.find(
        (e) => e.fromId === n.item.file.id && e.toId === focusItem.file.id
      );
      const importsText =
        directEdge && directEdge.importedNames.length > 0
          ? ` — imports: \`${directEdge.importedNames.join("`, `")}\``
          : "";
      lines.push(`- \`${n.item.file.rel_path}\`${importsText}`);
    }
    lines.push("");
  }

  const outgoingNodes = subgraph.nodes.filter((n) => n.role === "outgoing");
  if (outgoingNodes.length > 0) {
    lines.push(`## Dependencies (${outgoingNodes.length})`, "");
    for (const n of outgoingNodes) {
      const directEdge = subgraph.edges.find(
        (e) => e.fromId === focusItem.file.id && e.toId === n.item.file.id
      );
      const importsText =
        directEdge && directEdge.importedNames.length > 0
          ? ` — imports: \`${directEdge.importedNames.join("`, `")}\``
          : "";
      lines.push(`- \`${n.item.file.rel_path}\`${importsText}`);
    }
    lines.push("");
  }

  return lines.join("\n");
}
