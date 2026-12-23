import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  Crosshair,
  ExternalLink,
  Maximize2,
  Pin,
  Search,
  Sparkles,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import AiDocModal from "./AiDocModal";
import FileDependencyGraph from "./FileDependencyGraph";
import type {
  Language,
  ProjectMap,
  SymbolKind,
  SymbolNode,
  Visibility,
} from "../types";

interface DependencyGraphProps {
  projectMap: ProjectMap;
  selectedFileId: string | null;
  onSelectFile: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
}

type KindFilter = "all" | "function" | "const" | "variable" | "type";
type DirectionFilter = "both" | "in" | "out";

interface IndexedSymbol {
  id: string;
  name: string;
  kind: SymbolKind;
  visibility: Visibility;
  signature: string;
  startLine: number;
  endLine: number;
  fileId: string;
  filePath: string;
  fileName: string;
  language: Language;
  incomingCount: number;
  outgoingCount: number;
}

interface AggregatedRefEdge {
  id: string;
  fromId: string;
  toId: string;
  count: number;
  hasCall: boolean;
  lines: number[];
}

interface PositionedNode {
  symbol: IndexedSymbol;
  col: number;
  x: number;
  y: number;
  width: number;
  height: number;
  role: "focus" | "incoming" | "outgoing";
}

const NODE_WIDTH = 236;
const NODE_HEIGHT = 60;
const COL_GAP = 110;
const ROW_GAP = 18;
const MAX_NODES_PER_COL = 24;
const MAX_LIST_ITEMS = 200;

function shortKindLabel(kind: SymbolKind): string {
  switch (kind) {
    case "Function":
      return "fn";
    case "Method":
      return "method";
    case "Const":
      return "const";
    case "Variable":
      return "var";
    case "Class":
      return "class";
    case "Struct":
      return "struct";
    case "Enum":
      return "enum";
    case "Trait":
      return "trait";
    case "Interface":
      return "iface";
    case "TypeAlias":
      return "type";
    case "Module":
      return "mod";
  }
}

function kindColor(kind: SymbolKind): string {
  switch (kind) {
    case "Function":
    case "Method":
      return "#58a6ff";
    case "Const":
      return "#d29922";
    case "Variable":
      return "#3fb950";
    case "Class":
    case "Struct":
    case "Trait":
    case "Interface":
      return "#a371f7";
    case "Enum":
    case "TypeAlias":
      return "#f78166";
    default:
      return "#8b949e";
  }
}

function matchesKindFilter(kind: SymbolKind, filter: KindFilter): boolean {
  if (filter === "all") return true;
  if (filter === "function") return kind === "Function" || kind === "Method";
  if (filter === "const") return kind === "Const";
  if (filter === "variable") return kind === "Variable";
  return (
    kind === "Class" ||
    kind === "Struct" ||
    kind === "Enum" ||
    kind === "Trait" ||
    kind === "Interface" ||
    kind === "TypeAlias"
  );
}

function basename(path: string): string {
  const parts = path.split("/");
  return parts[parts.length - 1] || path;
}

export default function DependencyGraph({
  projectMap,
  selectedFileId,
  onSelectFile,
  onInspectFile,
}: DependencyGraphProps) {
  const [graphMode, setGraphMode] = useState<"symbols" | "files">("files");
  const [searchQuery, setSearchQuery] = useState("");
  const [kindFilter, setKindFilter] = useState<KindFilter>("all");
  const [connectedOnly, setConnectedOnly] = useState(false);
  const [scopeToFile, setScopeToFile] = useState(true);
  const [direction, setDirection] = useState<DirectionFilter>("both");
  const [maxHops, setMaxHops] = useState<1 | 2>(1);

  // Build lightweight symbol index + reference adjacency maps once per projectMap
  const index = useMemo(() => {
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

    // Sort symbols by total reference degree descending, then name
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
  }, [projectMap]);

  const [focusedId, setFocusedId] = useState<string | null>(() => {
    return index.all[0]?.id ?? null;
  });
  const [selectedId, setSelectedId] = useState<string | null>(() => {
    return index.all[0]?.id ?? null;
  });
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [copiedMd, setCopiedMd] = useState(false);
  const [pinnedSymbolIds, setPinnedSymbolIds] = useState<string[]>([]);
  const [aiDocOpen, setAiDocOpen] = useState(false);
  const [aiDocSymbolIds, setAiDocSymbolIds] = useState<string[]>([]);

  // Reset focus & pins when projectMap changes
  useEffect(() => {
    const first = index.all[0]?.id ?? null;
    setFocusedId(first);
    setSelectedId(first);
    setHoveredId(null);
    setPinnedSymbolIds([]);
    setAiDocOpen(false);
    setAiDocSymbolIds([]);
  }, [index]);

  // Sync focused symbol when selectedFileId changes
  useEffect(() => {
    if (!selectedFileId) return;
    const firstInFile = index.all.find((s) => s.fileId === selectedFileId);
    if (firstInFile) {
      setFocusedId(firstInFile.id);
      setSelectedId(firstInFile.id);
      setHoveredId(null);
    }
  }, [selectedFileId, index]);

  function togglePinSymbol(id: string) {
    setPinnedSymbolIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id]
    );
  }

  function openAiDocFor(ids: string[]) {
    if (ids.length === 0) return;
    setAiDocSymbolIds(ids);
    setAiDocOpen(true);
  }

  const filteredSymbols = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return index.all.filter((sym) => {
      if (scopeToFile && selectedFileId && sym.fileId !== selectedFileId) {
        return false;
      }
      if (connectedOnly && sym.incomingCount + sym.outgoingCount === 0) {
        return false;
      }
      if (!matchesKindFilter(sym.kind, kindFilter)) return false;
      if (!q) return true;
      return (
        sym.name.toLowerCase().includes(q) ||
        sym.filePath.toLowerCase().includes(q)
      );
    });
  }, [index.all, searchQuery, kindFilter, connectedOnly, scopeToFile, selectedFileId]);

  // Build focused reference subgraph (BFS up to maxHops)
  const subgraph = useMemo(() => {
    const empty = {
      nodes: [] as PositionedNode[],
      nodeById: new Map<string, PositionedNode>(),
      edges: [] as AggregatedRefEdge[],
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

    // Incoming BFS (left columns: -1, -2)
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

    // Outgoing BFS (right columns: +1, +2)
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

    // Group nodes by column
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

    // Collect edges between visible nodes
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
  }, [focusedId, direction, maxHops, index]);

  // Pan & Zoom state
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [transform, setTransform] = useState({ x: 36, y: 36, scale: 1 });
  const [isPanning, setIsPanning] = useState(false);
  const panStartRef = useRef<{ x: number; y: number; tx: number; ty: number } | null>(null);

  function fitToView() {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pad = 40;
    const scaleX = (rect.width - pad * 2) / subgraph.totalWidth;
    const scaleY = (rect.height - pad * 2) / subgraph.totalHeight;
    const scale = Math.max(0.3, Math.min(1.1, Math.min(scaleX, scaleY)));
    const x = Math.max(20, (rect.width - subgraph.totalWidth * scale) / 2);
    const y = Math.max(20, (rect.height - subgraph.totalHeight * scale) / 2);
    setTransform({ x, y, scale });
  }

  useEffect(() => {
    const timer = window.setTimeout(fitToView, 30);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusedId, direction, maxHops, subgraph.totalWidth, subgraph.totalHeight]);

  function handleFocusSymbol(id: string) {
    setFocusedId(id);
    setSelectedId(id);
    setHoveredId(null);
  }

  function buildMarkdownNote(): string {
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

  async function handleCopyMarkdown() {
    const md = buildMarkdownNote();
    if (!md) return;
    try {
      await navigator.clipboard.writeText(md);
      setCopiedMd(true);
      window.setTimeout(() => setCopiedMd(false), 2000);
    } catch (err) {
      console.error("Failed to copy dependency graph markdown:", err);
    }
  }

  function handleMouseDown(e: React.MouseEvent) {
    if ((e.target as HTMLElement).closest("[data-graph-node='true']")) return;
    setIsPanning(true);
    panStartRef.current = {
      x: e.clientX,
      y: e.clientY,
      tx: transform.x,
      ty: transform.y,
    };
  }

  function handleMouseMove(e: React.MouseEvent) {
    if (!isPanning || !panStartRef.current) return;
    const dx = e.clientX - panStartRef.current.x;
    const dy = e.clientY - panStartRef.current.y;
    setTransform((prev) => ({
      ...prev,
      x: panStartRef.current!.tx + dx,
      y: panStartRef.current!.ty + dy,
    }));
  }

  function handleMouseUp() {
    setIsPanning(false);
    panStartRef.current = null;
  }

  function handleWheel(e: React.WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.1 : 0.9;
    setTransform((prev) => {
      const nextScale = Math.max(0.25, Math.min(2.2, prev.scale * factor));
      const rect = containerRef.current?.getBoundingClientRect();
      if (!rect) return { ...prev, scale: nextScale };
      const mx = e.clientX - rect.left;
      const my = e.clientY - rect.top;
      const ratio = nextScale / prev.scale;
      return {
        scale: nextScale,
        x: mx - (mx - prev.x) * ratio,
        y: my - (my - prev.y) * ratio,
      };
    });
  }

  const selectedSymbol = selectedId ? index.byId.get(selectedId) ?? null : null;
  const selectedIncoming = selectedSymbol ? index.incoming.get(selectedSymbol.id) ?? [] : [];
  const selectedOutgoing = selectedSymbol ? index.outgoing.get(selectedSymbol.id) ?? [] : [];

  const activeHighlightId = hoveredId ?? selectedId;

  const modeToggle = (
    <div className="graph-segmented">
      <button
        className={`graph-seg-btn ${graphMode === "symbols" ? "active" : ""}`}
        onClick={() => setGraphMode("symbols")}
        title="Symbol-level reference graph (functions, constants, variables)"
      >
        Symbols
      </button>
      <button
        className={`graph-seg-btn ${graphMode === "files" ? "active" : ""}`}
        onClick={() => setGraphMode("files")}
        title="File-level import dependency graph"
      >
        Files
      </button>
    </div>
  );

  if (graphMode === "files") {
    return (
      <FileDependencyGraph
        projectMap={projectMap}
        selectedFileId={selectedFileId}
        onSelectFile={onSelectFile}
        onInspectFile={onInspectFile}
        modeToggle={modeToggle}
      />
    );
  }

  return (
    <div className="graph-shell">
      {/* Toolbar */}
      <div className="graph-toolbar">
        <div className="graph-toolbar-left">
          {modeToggle}
          <span className="graph-pill">
            {index.connectedCount} / {index.all.length} symbols referenced
          </span>
          <span className="graph-pill">{index.totalEdges} refs</span>

          <div className="graph-segmented">
            <button
              className={`graph-seg-btn ${direction === "both" ? "active" : ""}`}
              onClick={() => setDirection("both")}
              title="Show both incoming and outgoing references"
            >
              Both
            </button>
            <button
              className={`graph-seg-btn ${direction === "in" ? "active" : ""}`}
              onClick={() => setDirection("in")}
              title="Show only symbols that reference this symbol"
            >
              Referenced By
            </button>
            <button
              className={`graph-seg-btn ${direction === "out" ? "active" : ""}`}
              onClick={() => setDirection("out")}
              title="Show only symbols used by this symbol"
            >
              Uses
            </button>
          </div>

          <div className="graph-segmented">
            <button
              className={`graph-seg-btn ${maxHops === 1 ? "active" : ""}`}
              onClick={() => setMaxHops(1)}
            >
              1 hop
            </button>
            <button
              className={`graph-seg-btn ${maxHops === 2 ? "active" : ""}`}
              onClick={() => setMaxHops(2)}
            >
              2 hops
            </button>
          </div>
        </div>

        <div className="graph-toolbar-right">
          <span className="graph-hint">Double-click a node to re-center</span>
          <button
            className="btn btn-sm"
            onClick={() =>
              setTransform((t) => ({ ...t, scale: Math.min(2.2, t.scale * 1.15) }))
            }
            title="Zoom in"
          >
            <ZoomIn size={13} />
          </button>
          <button
            className="btn btn-sm"
            onClick={() =>
              setTransform((t) => ({ ...t, scale: Math.max(0.25, t.scale * 0.85) }))
            }
            title="Zoom out"
          >
            <ZoomOut size={13} />
          </button>
          <button className="btn btn-sm" onClick={fitToView} title="Fit to view">
            <Maximize2 size={13} />
            Fit
          </button>
          <button
            className="btn btn-sm"
            onClick={handleCopyMarkdown}
            disabled={!focusedId || subgraph.nodes.length === 0}
            title="Copy dependency graph as Markdown note"
          >
            {copiedMd ? <Check size={13} /> : <Copy size={13} />}
            {copiedMd ? "Copied MD" : "Copy MD"}
          </button>
          <button
            className="btn btn-sm btn-accent"
            onClick={() =>
              openAiDocFor(
                pinnedSymbolIds.length > 0
                  ? pinnedSymbolIds
                  : focusedId
                    ? [focusedId]
                    : []
              )
            }
            disabled={pinnedSymbolIds.length === 0 && !focusedId}
            title={
              pinnedSymbolIds.length > 0
                ? `Generate AI document for ${pinnedSymbolIds.length} pinned symbol(s)`
                : "Generate AI document for the focused symbol"
            }
          >
            <Sparkles size={13} />
            {pinnedSymbolIds.length > 0
              ? `Generate AI Doc (${pinnedSymbolIds.length})`
              : "Generate AI Doc"}
          </button>
        </div>
      </div>

      {/* Main Split: Left Symbol Picker + Right Focused Canvas */}
      <div className="symbol-graph-body">
        {/* Left Symbol Explorer */}
        <aside className="symbol-picker">
          <div className="symbol-picker-header">
            <div style={{ position: "relative" }}>
              <Search
                size={13}
                style={{
                  position: "absolute",
                  left: 8,
                  top: "50%",
                  transform: "translateY(-50%)",
                  color: "var(--text-muted)",
                  pointerEvents: "none",
                }}
              />
              <input
                className="input"
                style={{ paddingLeft: 26, height: 28, fontSize: 12, width: "100%" }}
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search function, const, var..."
              />
            </div>

            <div className="symbol-filter-pills">
              {(
                [
                  ["all", "All"],
                  ["function", "Fn"],
                  ["const", "Const"],
                  ["variable", "Var"],
                  ["type", "Type"],
                ] as [KindFilter, string][]
              ).map(([key, label]) => (
                <button
                  key={key}
                  className={`symbol-filter-pill ${kindFilter === key ? "active" : ""}`}
                  onClick={() => setKindFilter(key)}
                >
                  {label}
                </button>
              ))}
            </div>

            <label className="symbol-connected-toggle">
              <input
                type="checkbox"
                checked={scopeToFile}
                onChange={(e) => setScopeToFile(e.target.checked)}
                disabled={!selectedFileId}
              />
              <span>Only symbols in selected file</span>
            </label>

            <label className="symbol-connected-toggle">
              <input
                type="checkbox"
                checked={connectedOnly}
                onChange={(e) => setConnectedOnly(e.target.checked)}
              />
              <span>Only symbols with references</span>
            </label>
          </div>

          {pinnedSymbolIds.length > 0 && (
            <div className="pinned-bar">
              <div className="pinned-bar-header">
                <span className="pinned-bar-title">
                  Pinned for AI Doc ({pinnedSymbolIds.length})
                </span>
                <button
                  className="link-btn"
                  style={{ fontSize: 11, fontFamily: "var(--font-sans)" }}
                  onClick={() => setPinnedSymbolIds([])}
                >
                  Clear
                </button>
              </div>
              <div className="pinned-chips">
                {pinnedSymbolIds.map((id) => {
                  const sym = index.byId.get(id);
                  const label = sym?.name ?? id.split(":").pop() ?? id;
                  return (
                    <span key={id} className="pinned-chip" title={sym?.filePath ?? id}>
                      <span className="pinned-chip-name">{label}</span>
                      <button
                        className="pinned-chip-remove"
                        onClick={() => togglePinSymbol(id)}
                        title={`Remove ${label}`}
                        aria-label={`Remove ${label}`}
                      >
                        <X size={10} />
                      </button>
                    </span>
                  );
                })}
              </div>
            </div>
          )}

          <div className="symbol-picker-list">
            {filteredSymbols.length === 0 ? (
              <div className="symbol-picker-empty">
                No matching symbols found.
              </div>
            ) : (
              <>
                {filteredSymbols.slice(0, MAX_LIST_ITEMS).map((sym) => {
                  const isFocused = sym.id === focusedId;
                  const isPinned = pinnedSymbolIds.includes(sym.id);
                  return (
                    <div
                      key={sym.id}
                      role="button"
                      tabIndex={0}
                      className={`symbol-picker-item ${isFocused ? "active" : ""} ${
                        isPinned ? "pinned" : ""
                      }`}
                      onClick={() => handleFocusSymbol(sym.id)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          handleFocusSymbol(sym.id);
                        }
                      }}
                      title={`${sym.filePath}:${sym.startLine}`}
                    >
                      <div className="symbol-picker-row">
                        <input
                          type="checkbox"
                          className="symbol-picker-checkbox"
                          checked={isPinned}
                          onClick={(e) => e.stopPropagation()}
                          onChange={() => togglePinSymbol(sym.id)}
                          title={isPinned ? "Unpin from AI Doc" : "Pin for AI Doc"}
                          aria-label={`Select ${sym.name} for AI Document`}
                        />
                        <span
                          className="symbol-kind-badge"
                          style={{
                            color: kindColor(sym.kind),
                            borderColor: `${kindColor(sym.kind)}44`,
                            background: `${kindColor(sym.kind)}14`,
                          }}
                        >
                          {shortKindLabel(sym.kind)}
                        </span>
                        <span className="symbol-picker-name">{sym.name}</span>
                      </div>
                      <div className="symbol-picker-meta">
                        <span className="symbol-picker-file">{sym.fileName}</span>
                        <span className="symbol-picker-counts">
                          <span title="Referenced by">←{sym.incomingCount}</span>
                          <span title="Uses">→{sym.outgoingCount}</span>
                        </span>
                      </div>
                    </div>
                  );
                })}
                {filteredSymbols.length > MAX_LIST_ITEMS && (
                  <div className="symbol-picker-empty">
                    Showing {MAX_LIST_ITEMS} of {filteredSymbols.length} symbols. Refine search to see more.
                  </div>
                )}
              </>
            )}
          </div>
        </aside>

        {/* Right Graph Canvas */}
        <div
          ref={containerRef}
          className={`graph-canvas ${isPanning ? "panning" : ""}`}
          onMouseDown={handleMouseDown}
          onMouseMove={handleMouseMove}
          onMouseUp={handleMouseUp}
          onMouseLeave={handleMouseUp}
          onWheel={handleWheel}
        >
          {subgraph.nodes.length === 0 ? (
            <div className="empty-state">
              Select a symbol from the left panel to visualize its references.
            </div>
          ) : (
            <svg
              className="graph-svg"
              width="100%"
              height="100%"
              style={{ width: "100%", height: "100%" }}
            >
              <defs>
                <marker
                  id="ref-arrow-in"
                  viewBox="0 0 10 10"
                  refX="9"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#3fb950" />
                </marker>
                <marker
                  id="ref-arrow-out"
                  viewBox="0 0 10 10"
                  refX="9"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#58a6ff" />
                </marker>
                <marker
                  id="ref-arrow-dim"
                  viewBox="0 0 10 10"
                  refX="9"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#484f58" />
                </marker>
              </defs>

              <g
                transform={`translate(${transform.x}, ${transform.y}) scale(${transform.scale})`}
              >
                {/* Edges */}
                {subgraph.edges.map((edge) => {
                  const fromNode = subgraph.nodeById.get(edge.fromId);
                  const toNode = subgraph.nodeById.get(edge.toId);
                  if (!fromNode || !toNode) return null;

                  const x1 = fromNode.x + fromNode.width;
                  const y1 = fromNode.y + fromNode.height / 2;
                  const x2 = toNode.x;
                  const y2 = toNode.y + toNode.height / 2;
                  const dx = Math.max(40, Math.abs(x2 - x1) * 0.45);
                  const pathD = `M ${x1} ${y1} C ${x1 + dx} ${y1}, ${x2 - dx} ${y2}, ${x2} ${y2}`;

                  const isIncomingToFocus = edge.toId === focusedId || fromNode.col < 0;
                  const isHighlighted =
                    !activeHighlightId ||
                    edge.fromId === activeHighlightId ||
                    edge.toId === activeHighlightId;

                  const stroke = !isHighlighted
                    ? "#30363d"
                    : isIncomingToFocus
                    ? "#3fb950"
                    : "#58a6ff";
                  const marker = !isHighlighted
                    ? "url(#ref-arrow-dim)"
                    : isIncomingToFocus
                    ? "url(#ref-arrow-in)"
                    : "url(#ref-arrow-out)";

                  const midX = (x1 + x2) / 2;
                  const midY = (y1 + y2) / 2;

                  return (
                    <g key={edge.id} style={{ opacity: isHighlighted ? 0.92 : 0.25 }}>
                      <path
                        d={pathD}
                        fill="none"
                        stroke={stroke}
                        strokeWidth={isHighlighted ? 1.8 : 1.2}
                        strokeDasharray={edge.hasCall ? undefined : "4 3"}
                        markerEnd={marker}
                      />
                      {isHighlighted && (
                        <g transform={`translate(${midX}, ${midY})`}>
                          <rect
                            x={-18}
                            y={-9}
                            width={36}
                            height={18}
                            rx={9}
                            fill="#0d1117"
                            stroke={stroke}
                            strokeWidth={0.8}
                          />
                          <text
                            textAnchor="middle"
                            dominantBaseline="central"
                            fontSize={9.5}
                            fontFamily="var(--font-mono)"
                            fill={stroke}
                          >
                            {edge.hasCall ? "call" : "ref"}
                            {edge.count > 1 ? `×${edge.count}` : ""}
                          </text>
                        </g>
                      )}
                    </g>
                  );
                })}

                {/* Nodes */}
                {subgraph.nodes.map((n) => {
                  const sym = n.symbol;
                  const isFocus = n.role === "focus";
                  const isSelected = sym.id === selectedId;
                  const isHovered = sym.id === hoveredId;
                  const accent = kindColor(sym.kind);

                  let borderColor = "#30363d";
                  if (isFocus) borderColor = "#58a6ff";
                  else if (isSelected || isHovered) borderColor = accent;
                  else if (n.role === "incoming") borderColor = "rgba(63, 185, 80, 0.45)";
                  else if (n.role === "outgoing") borderColor = "rgba(88, 166, 255, 0.45)";

                  return (
                    <g
                      key={sym.id}
                      data-graph-node="true"
                      transform={`translate(${n.x}, ${n.y})`}
                      style={{ cursor: "pointer" }}
                      onMouseEnter={() => setHoveredId(sym.id)}
                      onMouseLeave={() => setHoveredId(null)}
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedId(sym.id);
                      }}
                      onDoubleClick={(e) => {
                        e.stopPropagation();
                        handleFocusSymbol(sym.id);
                      }}
                    >
                      <rect
                        width={n.width}
                        height={n.height}
                        rx={8}
                        fill={isFocus ? "#13233a" : "#161b22"}
                        stroke={borderColor}
                        strokeWidth={isFocus || isSelected ? 2 : 1.2}
                      />
                      {/* Left kind color bar */}
                      <rect
                        x={0}
                        y={0}
                        width={4}
                        height={n.height}
                        rx={2}
                        fill={accent}
                      />
                      <foreignObject
                        x={10}
                        y={6}
                        width={n.width - 16}
                        height={n.height - 12}
                      >
                        <div className="graph-node-inner">
                          <div className="graph-node-top">
                            <span
                              className="symbol-kind-badge"
                              style={{
                                color: accent,
                                borderColor: `${accent}44`,
                                background: `${accent}18`,
                              }}
                            >
                              {shortKindLabel(sym.kind)}
                            </span>
                            <span className="graph-node-name" title={sym.name}>
                              {sym.name}
                            </span>
                          </div>
                          <div
                            className="graph-node-meta"
                            style={{ paddingLeft: 0, justifyContent: "space-between" }}
                          >
                            <span
                              style={{
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                                whiteSpace: "nowrap",
                              }}
                              title={`${sym.filePath}:${sym.startLine}`}
                            >
                              {sym.fileName}:{sym.startLine}
                            </span>
                            <span>
                              ←{sym.incomingCount} →{sym.outgoingCount}
                            </span>
                          </div>
                        </div>
                      </foreignObject>
                    </g>
                  );
                })}
              </g>
            </svg>
          )}

          {/* Legend */}
          <div className="graph-legend">
            <span className="legend-item">
              <span className="legend-dot" style={{ background: "#3fb950" }} />
              Referenced By (In)
            </span>
            <span className="legend-item">
              <span className="legend-dot" style={{ background: "#58a6ff" }} />
              Uses (Out)
            </span>
            <span className="legend-item">
              <span style={{ fontFamily: "var(--font-mono)", fontSize: 10 }}>
                ── call &nbsp; ╌╌ ref
              </span>
            </span>
            {subgraph.truncatedCount > 0 && (
              <span className="legend-item" style={{ color: "#d29922" }}>
                +{subgraph.truncatedCount} more hidden
              </span>
            )}
          </div>

          {/* Detail Card */}
          {selectedSymbol && (
            <div className="graph-detail-card" style={{ width: 310 }}>
              <div className="graph-detail-header">
                <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                  <span
                    className="symbol-kind-badge"
                    style={{
                      color: kindColor(selectedSymbol.kind),
                      borderColor: `${kindColor(selectedSymbol.kind)}44`,
                      background: `${kindColor(selectedSymbol.kind)}18`,
                    }}
                  >
                    {selectedSymbol.kind}
                  </span>
                  <strong
                    className="mono"
                    style={{
                      fontSize: 12.5,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {selectedSymbol.name}
                  </strong>
                </div>
                <button
                  className="btn btn-sm"
                  style={{ padding: "2px 4px" }}
                  onClick={() => setSelectedId(null)}
                  title="Close"
                >
                  <X size={12} />
                </button>
              </div>

              <div
                className="mono"
                style={{
                  fontSize: 11,
                  color: "var(--text-secondary)",
                  marginTop: 4,
                  wordBreak: "break-all",
                }}
              >
                {selectedSymbol.filePath}:{selectedSymbol.startLine}-{selectedSymbol.endLine}
              </div>

              {selectedSymbol.signature && (
                <div className="symbol-detail-sig mono">{selectedSymbol.signature}</div>
              )}

              <div className="graph-detail-stats">
                <span className="graph-pill">
                  <ArrowLeft size={10} style={{ marginRight: 3 }} />
                  {selectedIncoming.length} callers/refs
                </span>
                <span className="graph-pill">
                  <ArrowRight size={10} style={{ marginRight: 3 }} />
                  {selectedOutgoing.length} uses
                </span>
                <span className="graph-pill">{selectedSymbol.visibility}</span>
              </div>

              {selectedIncoming.length > 0 && (
                <div className="symbol-ref-list">
                  <div className="symbol-ref-list-title">Referenced by</div>
                  {selectedIncoming.slice(0, 6).map((e) => {
                    const caller = index.byId.get(e.fromId);
                    if (!caller) return null;
                    return (
                      <button
                        key={e.id}
                        className="symbol-ref-row"
                        onClick={() => handleFocusSymbol(caller.id)}
                      >
                        <span className="mono">{caller.name}</span>
                        <span className="symbol-ref-loc">
                          {caller.fileName}:{e.lines[0]}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}

              <div style={{ display: "flex", gap: 6, marginTop: 10 }}>
                <button
                  className={`btn btn-sm ${
                    pinnedSymbolIds.includes(selectedSymbol.id) ? "btn-accent" : ""
                  }`}
                  style={{ flex: 1 }}
                  onClick={() => togglePinSymbol(selectedSymbol.id)}
                >
                  <Pin size={12} />
                  {pinnedSymbolIds.includes(selectedSymbol.id)
                    ? "Pinned"
                    : "Pin for AI Doc"}
                </button>
                <button
                  className="btn btn-sm btn-accent"
                  style={{ flex: 1 }}
                  onClick={() => openAiDocFor([selectedSymbol.id])}
                >
                  <Sparkles size={12} />
                  AI Doc
                </button>
              </div>

              <div style={{ display: "flex", gap: 6, marginTop: 6 }}>
                {selectedSymbol.id !== focusedId && (
                  <button
                    className="btn btn-sm btn-primary"
                    style={{ flex: 1 }}
                    onClick={() => handleFocusSymbol(selectedSymbol.id)}
                  >
                    <Crosshair size={12} />
                    Focus Symbol
                  </button>
                )}
                <button
                  className="btn btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => onInspectFile(selectedSymbol.fileId)}
                >
                  <ExternalLink size={12} />
                  Inspect File
                </button>
              </div>
            </div>
          )}
        </div>
      </div>

      <AiDocModal
        isOpen={aiDocOpen}
        onClose={() => setAiDocOpen(false)}
        projectMap={projectMap}
        symbolIds={aiDocSymbolIds}
      />
    </div>
  );
}
