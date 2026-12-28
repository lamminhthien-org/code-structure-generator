import type { ProjectMap, SymbolNode } from "../../types";
import {
  COL_GAP,
  MAX_NODES_PER_COL,
  NODE_HEIGHT,
  NODE_WIDTH,
  ROW_GAP,
  basename,
  shortKindLabel,
  type AggregatedRefEdge,
  type DirectionFilter,
  type IndexedSymbol,
  type PositionedNode,
  type SymbolIndex,
  type SymbolSubgraph,
} from "./types";

export function buildSymbolIndex(projectMap: ProjectMap): SymbolIndex {
  const byId = new Map<string, IndexedSymbol>();
  const byFileAndName = new Map<string, IndexedSymbol>();
  const all: IndexedSymbol[] = [];

  for (const file of projectMap.files) {
    const fName = basename(file.rel_path);
    for (const sym of file.symbols as SymbolNode[]) {
      const item: IndexedSymbol = {
        id: sym.id,
        name: sym.name,
        kind: sym.kind,
        visibility: sym.visibility,
        signature: sym.signature,
        startLine: sym.span.start_line,
        endLine: sym.span.end_line,
        fileId: file.id,
        filePath: file.rel_path,
        fileName: fName,
        language: file.language,
        incomingCount: 0,
        outgoingCount: 0,
      };
      byId.set(sym.id, item);
      byFileAndName.set(`${file.id}::${sym.name}`, item);
      all.push(item);
    }
  }

  const edgeMap = new Map<string, AggregatedRefEdge>();
  for (const e of projectMap.symbol_edges) {
    const fromSym = byId.get(e.from_symbol_id);
    const toSym =
      (e.to_symbol_id ? byId.get(e.to_symbol_id) : undefined) ??
      byFileAndName.get(`${e.to_file_id}::${e.to_symbol_name}`);
    if (!fromSym || !toSym || fromSym.id === toSym.id) continue;

    const key = `${fromSym.id}->${toSym.id}`;
    const existing = edgeMap.get(key);
    if (existing) {
      existing.count += 1;
      if (e.is_call) existing.hasCall = true;
      if (existing.lines.length < 8 && !existing.lines.includes(e.line)) {
        existing.lines.push(e.line);
      }
    } else {
      edgeMap.set(key, {
        id: key,
        fromId: fromSym.id,
        toId: toSym.id,
        count: 1,
        hasCall: e.is_call,
        lines: [e.line],
      });
    }
  }

  const incoming = new Map<string, AggregatedRefEdge[]>();
  const outgoing = new Map<string, AggregatedRefEdge[]>();

  for (const edge of edgeMap.values()) {
    const fromSym = byId.get(edge.fromId);
    const toSym = byId.get(edge.toId);
    if (fromSym) fromSym.outgoingCount += 1;
    if (toSym) toSym.incomingCount += 1;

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
    return a.name.localeCompare(b.name);
  });

  return {
    all,
    byId,
    incoming,
    outgoing,
    totalEdges: edgeMap.size,
    connectedCount: all.filter((s) => s.incomingCount + s.outgoingCount > 0).length,
  };
}

export function buildSymbolSubgraph(
  index: SymbolIndex,
  focusedId: string | null,
  direction: DirectionFilter,
  maxHops: 1 | 2
): SymbolSubgraph {
  const empty: SymbolSubgraph = {
    nodes: [],
    nodeById: new Map<string, PositionedNode>(),
    edges: [],
    totalWidth: 400,
    totalHeight: 300,
    truncatedCount: 0,
  };
  if (!focusedId) return empty;
  const focusSym = index.byId.get(focusedId);
  if (!focusSym) return empty;

  const colMap = new Map<string, number>();
  const roleMap = new Map<string, "focus" | "incoming" | "outgoing">();
  colMap.set(focusSym.id, 0);
  roleMap.set(focusSym.id, "focus");

  let truncatedCount = 0;

  if (direction === "both" || direction === "in") {
    let frontier = [focusSym.id];
    for (let hop = 1; hop <= maxHops; hop++) {
      const nextFrontier: string[] = [];
      const candidates = new Map<string, number>();
      for (const id of frontier) {
        for (const e of index.incoming.get(id) ?? []) {
          if (!colMap.has(e.fromId)) {
            candidates.set(e.fromId, (candidates.get(e.fromId) ?? 0) + e.count);
          }
        }
      }
      const sorted = Array.from(candidates.entries()).sort((a, b) => b[1] - a[1]);
      const kept = sorted.slice(0, MAX_NODES_PER_COL);
      if (sorted.length > MAX_NODES_PER_COL) {
        truncatedCount += sorted.length - MAX_NODES_PER_COL;
      }
      for (const [id] of kept) {
        colMap.set(id, -hop);
        roleMap.set(id, "incoming");
        nextFrontier.push(id);
      }
      frontier = nextFrontier;
    }
  }

  if (direction === "both" || direction === "out") {
    let frontier = [focusSym.id];
    for (let hop = 1; hop <= maxHops; hop++) {
      const nextFrontier: string[] = [];
      const candidates = new Map<string, number>();
      for (const id of frontier) {
        for (const e of index.outgoing.get(id) ?? []) {
          if (!colMap.has(e.toId)) {
            candidates.set(e.toId, (candidates.get(e.toId) ?? 0) + e.count);
          }
        }
      }
      const sorted = Array.from(candidates.entries()).sort((a, b) => b[1] - a[1]);
      const kept = sorted.slice(0, MAX_NODES_PER_COL);
      if (sorted.length > MAX_NODES_PER_COL) {
        truncatedCount += sorted.length - MAX_NODES_PER_COL;
      }
      for (const [id] of kept) {
        colMap.set(id, hop);
        roleMap.set(id, "outgoing");
        nextFrontier.push(id);
      }
      frontier = nextFrontier;
    }
  }

  const byCol = new Map<number, IndexedSymbol[]>();
  for (const [id, col] of colMap.entries()) {
    const sym = index.byId.get(id);
    if (!sym) continue;
    const list = byCol.get(col) ?? [];
    list.push(sym);
    byCol.set(col, list);
  }

  const sortedCols = Array.from(byCol.keys()).sort((a, b) => a - b);
  let maxColHeight = NODE_HEIGHT;
  for (const col of sortedCols) {
    const list = byCol.get(col)!;
    list.sort((a, b) => a.name.localeCompare(b.name));
    const h = list.length * NODE_HEIGHT + Math.max(0, list.length - 1) * ROW_GAP;
    if (h > maxColHeight) maxColHeight = h;
  }

  const padX = 40;
  const padY = 40;
  const nodes: PositionedNode[] = [];
  const nodeById = new Map<string, PositionedNode>();

  sortedCols.forEach((col, colIdx) => {
    const list = byCol.get(col)!;
    const colHeight =
      list.length * NODE_HEIGHT + Math.max(0, list.length - 1) * ROW_GAP;
    const startY = padY + (maxColHeight - colHeight) / 2;
    const x = padX + colIdx * (NODE_WIDTH + COL_GAP);

    list.forEach((sym, rowIdx) => {
      const y = startY + rowIdx * (NODE_HEIGHT + ROW_GAP);
      const positioned: PositionedNode = {
        symbol: sym,
        col,
        x,
        y,
        width: NODE_WIDTH,
        height: NODE_HEIGHT,
        role: roleMap.get(sym.id) ?? "focus",
      };
      nodes.push(positioned);
      nodeById.set(sym.id, positioned);
    });
  });

  const edges: AggregatedRefEdge[] = [];
  const seenEdgeIds = new Set<string>();
  for (const n of nodes) {
    for (const e of index.outgoing.get(n.symbol.id) ?? []) {
      if (nodeById.has(e.toId) && !seenEdgeIds.has(e.id)) {
        seenEdgeIds.add(e.id);
        edges.push(e);
      }
    }
  }

  const totalWidth = Math.max(
    400,
    padX * 2 + sortedCols.length * NODE_WIDTH + Math.max(0, sortedCols.length - 1) * COL_GAP
  );
  const totalHeight = Math.max(300, padY * 2 + maxColHeight);

  return {
    nodes,
    nodeById,
    edges,
    totalWidth,
    totalHeight,
    truncatedCount,
  };
}

export function buildSymbolMarkdownNote(
  index: SymbolIndex,
  subgraph: SymbolSubgraph,
  focusedId: string | null,
  direction: DirectionFilter,
  maxHops: 1 | 2
): string {
  const focusSym = focusedId ? index.byId.get(focusedId) : null;
  if (!focusSym || subgraph.nodes.length === 0) return "";

  const dirLabel =
    direction === "both"
      ? "Both (Referenced By & Uses)"
      : direction === "in"
        ? "Referenced By"
        : "Uses";

  const lines: string[] = [
    `# Dependency Graph: \`${focusSym.name}\``,
    "",
    `- **Kind:** ${focusSym.kind} (${focusSym.visibility})`,
    `- **File:** \`${focusSym.filePath}:${focusSym.startLine}-${focusSym.endLine}\``,
  ];
  if (focusSym.signature) {
    lines.push(`- **Signature:** \`${focusSym.signature.replace(/`/g, "'")}\``);
  }
  lines.push(
    `- **View:** ${dirLabel} · ${maxHops} hop${maxHops > 1 ? "s" : ""} · ${subgraph.nodes.length} nodes · ${subgraph.edges.length} edges${
      subgraph.truncatedCount > 0 ? ` (+${subgraph.truncatedCount} hidden)` : ""
    }`,
    "",
    "## Graph",
    "",
    "```mermaid",
    "flowchart LR"
  );

  const nodeIdMap = new Map<string, string>();
  subgraph.nodes.forEach((n, idx) => {
    const mId = `n${idx}`;
    nodeIdMap.set(n.symbol.id, mId);
    const safeLabel = `${shortKindLabel(n.symbol.kind)} ${n.symbol.name} (${n.symbol.fileName}:${n.symbol.startLine})`.replace(
      /"/g,
      "'"
    );
    lines.push(`  ${mId}["${safeLabel}"]`);
  });

  const focusMermaidId = nodeIdMap.get(focusSym.id);
  if (focusMermaidId) {
    lines.push(`  style ${focusMermaidId} stroke:#58a6ff,stroke-width:2px`);
  }

  for (const edge of subgraph.edges) {
    const fromM = nodeIdMap.get(edge.fromId);
    const toM = nodeIdMap.get(edge.toId);
    if (!fromM || !toM) continue;
    const arrow = edge.hasCall ? "-->" : "-.->";
    const label = `${edge.hasCall ? "call" : "ref"}${edge.count > 1 ? ` x${edge.count}` : ""}`;
    lines.push(`  ${fromM} ${arrow}|${label}| ${toM}`);
  }

  lines.push("```", "");

  const incomingNodes = subgraph.nodes.filter((n) => n.role === "incoming");
  if (incomingNodes.length > 0) {
    lines.push(`## Referenced By (${incomingNodes.length})`, "");
    for (const n of incomingNodes) {
      const directEdge = subgraph.edges.find(
        (e) => e.fromId === n.symbol.id && e.toId === focusSym.id
      );
      const edgeMeta = directEdge
        ? ` — ${directEdge.hasCall ? "call" : "ref"} x${directEdge.count}${
            directEdge.lines.length > 0 ? ` (L${directEdge.lines.join(", L")})` : ""
          }`
        : "";
      lines.push(
        `- \`${n.symbol.name}\` (${shortKindLabel(n.symbol.kind)}) — \`${n.symbol.filePath}:${n.symbol.startLine}\`${edgeMeta}`
      );
    }
    lines.push("");
  }

  const outgoingNodes = subgraph.nodes.filter((n) => n.role === "outgoing");
  if (outgoingNodes.length > 0) {
    lines.push(`## Uses (${outgoingNodes.length})`, "");
    for (const n of outgoingNodes) {
      const directEdge = subgraph.edges.find(
        (e) => e.fromId === focusSym.id && e.toId === n.symbol.id
      );
      const edgeMeta = directEdge
        ? ` — ${directEdge.hasCall ? "call" : "ref"} x${directEdge.count}${
            directEdge.lines.length > 0 ? ` (L${directEdge.lines.join(", L")})` : ""
          }`
        : "";
      lines.push(
        `- \`${n.symbol.name}\` (${shortKindLabel(n.symbol.kind)}) — \`${n.symbol.filePath}:${n.symbol.startLine}\`${edgeMeta}`
      );
    }
    lines.push("");
  }

  return lines.join("\n");
}
