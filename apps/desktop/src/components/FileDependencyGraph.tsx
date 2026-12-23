import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  Crosshair,
  ExternalLink,
  FileCode2,
  Maximize2,
  Package,
  Search,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import type { FileNode, Language, ProjectMap } from "../types";

interface FileDependencyGraphProps {
  projectMap: ProjectMap;
  selectedFileId: string | null;
  onSelectFile: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
  modeToggle: React.ReactNode;
}

type DirectionFilter = "both" | "in" | "out";

interface IndexedFile {
  file: FileNode;
  fileName: string;
  incomingCount: number;
  outgoingCount: number;
  isEntryPoint: boolean;
  inCycle: boolean;
}

interface AggregatedFileEdge {
  id: string;
  fromId: string;
  toId: string;
  specifier: string;
  importedNames: string[];
  isCycle: boolean;
}

interface PositionedFileNode {
  item: IndexedFile;
  col: number;
  x: number;
  y: number;
  width: number;
  height: number;
  role: "focus" | "incoming" | "outgoing";
}

const NODE_WIDTH = 236;
const NODE_HEIGHT = 56;
const COL_GAP = 110;
const ROW_GAP = 18;
const MAX_NODES_PER_COL = 24;
const MAX_LIST_ITEMS = 200;

function langColor(lang: Language): string {
  switch (lang) {
    case "TypeScript":
      return "#58a6ff";
    case "Tsx":
      return "#a371f7";
    case "JavaScript":
    case "Jsx":
      return "#d29922";
    case "Rust":
      return "#f78166";
  }
}

function basename(path: string): string {
  const parts = path.split("/");
  return parts[parts.length - 1] || path;
}

export default function FileDependencyGraph({
  projectMap,
  selectedFileId,
  onSelectFile,
  onInspectFile,
  modeToggle,
}: FileDependencyGraphProps) {
  const [searchQuery, setSearchQuery] = useState("");
  const [direction, setDirection] = useState<DirectionFilter>("both");
  const [maxHops, setMaxHops] = useState<1 | 2>(1);

  const index = useMemo(() => {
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
  }, [projectMap]);

  const [focusedId, setFocusedId] = useState<string | null>(
    () => selectedFileId ?? index.all[0]?.file.id ?? null
  );
  const [selectedId, setSelectedId] = useState<string | null>(
    () => selectedFileId ?? index.all[0]?.file.id ?? null
  );
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [hiddenFileIds, setHiddenFileIds] = useState<Set<string>>(() => new Set());
  const [copiedMd, setCopiedMd] = useState(false);

  useEffect(() => {
    const target =
      selectedFileId && index.byId.has(selectedFileId)
        ? selectedFileId
        : index.all[0]?.file.id ?? null;
    setFocusedId(target);
    setSelectedId(target);
    setHoveredId(null);
    setHiddenFileIds(new Set());
  }, [index, selectedFileId]);

  const focusedItem = focusedId ? index.byId.get(focusedId) ?? null : null;

  const focusedImports = useMemo(() => {
    if (!focusedId) return [];
    const edges = index.outgoing.get(focusedId) ?? [];
    const q = searchQuery.trim().toLowerCase();
    return edges
      .map((edge) => ({ edge, item: index.byId.get(edge.toId) }))
      .filter((entry): entry is { edge: AggregatedFileEdge; item: IndexedFile } => {
        if (!entry.item) return false;
        if (!q) return true;
        return (
          entry.item.file.rel_path.toLowerCase().includes(q) ||
          entry.edge.importedNames.some((n) => n.toLowerCase().includes(q))
        );
      })
      .sort((a, b) => a.item.file.rel_path.localeCompare(b.item.file.rel_path));
  }, [focusedId, index, searchQuery]);

  const focusedDependents = useMemo(() => {
    if (!focusedId) return [];
    const edges = index.incoming.get(focusedId) ?? [];
    const q = searchQuery.trim().toLowerCase();
    return edges
      .map((edge) => ({ edge, item: index.byId.get(edge.fromId) }))
      .filter((entry): entry is { edge: AggregatedFileEdge; item: IndexedFile } => {
        if (!entry.item) return false;
        if (!q) return true;
        return (
          entry.item.file.rel_path.toLowerCase().includes(q) ||
          entry.edge.importedNames.some((n) => n.toLowerCase().includes(q))
        );
      })
      .sort((a, b) => a.item.file.rel_path.localeCompare(b.item.file.rel_path));
  }, [focusedId, index, searchQuery]);

  const focusedExternalImports = useMemo(() => {
    if (!focusedItem) return [];
    const q = searchQuery.trim().toLowerCase();
    return focusedItem.file.imports.filter((imp) => {
      if (imp.resolved_file_id) return false;
      if (!q) return true;
      const pkg = (imp.external_package ?? imp.raw_specifier).toLowerCase();
      return (
        pkg.includes(q) ||
        imp.imported_names.some((n) => n.toLowerCase().includes(q))
      );
    });
  }, [focusedItem, searchQuery]);

  function toggleFileVisibility(fileId: string) {
    setHiddenFileIds((prev) => {
      const next = new Set(prev);
      if (next.has(fileId)) {
        next.delete(fileId);
      } else {
        next.add(fileId);
      }
      return next;
    });
  }

  function setSectionVisibility(fileIds: string[], visible: boolean) {
    setHiddenFileIds((prev) => {
      const next = new Set(prev);
      for (const id of fileIds) {
        if (visible) next.delete(id);
        else next.add(id);
      }
      return next;
    });
  }

  const subgraph = useMemo(() => {
    const empty = {
      nodes: [] as PositionedFileNode[],
      nodeById: new Map<string, PositionedFileNode>(),
      edges: [] as AggregatedFileEdge[],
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
  }, [focusedId, direction, maxHops, index, hiddenFileIds]);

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

  function handleFocusFile(id: string) {
    setFocusedId(id);
    setSelectedId(id);
    setHoveredId(null);
    setHiddenFileIds(new Set());
    onSelectFile(id);
  }

  function buildMarkdownNote(): string {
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

  async function handleCopyMarkdown() {
    const md = buildMarkdownNote();
    if (!md) return;
    try {
      await navigator.clipboard.writeText(md);
      setCopiedMd(true);
      window.setTimeout(() => setCopiedMd(false), 2000);
    } catch (err) {
      console.error("Failed to copy file dependency graph markdown:", err);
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

  const selectedItem = selectedId ? index.byId.get(selectedId) ?? null : null;
  const activeHighlightId = hoveredId ?? selectedId;

  return (
    <div className="graph-shell">
      <div className="graph-toolbar">
        <div className="graph-toolbar-left">
          {modeToggle}
          <span className="graph-pill">{index.all.length} files</span>
          <span className="graph-pill">{index.totalEdges} edges</span>

          <div className="graph-segmented">
            <button
              className={`graph-seg-btn ${direction === "both" ? "active" : ""}`}
              onClick={() => setDirection("both")}
            >
              Both
            </button>
            <button
              className={`graph-seg-btn ${direction === "in" ? "active" : ""}`}
              onClick={() => setDirection("in")}
            >
              Dependents
            </button>
            <button
              className={`graph-seg-btn ${direction === "out" ? "active" : ""}`}
              onClick={() => setDirection("out")}
            >
              Dependencies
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
          <span className="graph-hint">Double-click a file to re-center</span>
          <button
            className="btn btn-sm"
            onClick={() =>
              setTransform((t) => ({ ...t, scale: Math.min(2.2, t.scale * 1.15) }))
            }
          >
            <ZoomIn size={13} />
          </button>
          <button
            className="btn btn-sm"
            onClick={() =>
              setTransform((t) => ({ ...t, scale: Math.max(0.25, t.scale * 0.85) }))
            }
          >
            <ZoomOut size={13} />
          </button>
          <button className="btn btn-sm" onClick={fitToView}>
            <Maximize2 size={13} />
            Fit
          </button>
          <button
            className="btn btn-sm"
            onClick={handleCopyMarkdown}
            disabled={!focusedId || subgraph.nodes.length === 0}
            title="Copy file dependency graph as Markdown note"
          >
            {copiedMd ? <Check size={13} /> : <Copy size={13} />}
            {copiedMd ? "Copied MD" : "Copy MD"}
          </button>
        </div>
      </div>

      <div className="symbol-graph-body">
        <aside className="symbol-picker">
          <div className="symbol-picker-header">
            {focusedItem && (
              <div className="focus-file-banner" title={focusedItem.file.rel_path}>
                <div className="focus-file-banner-top">
                  <FileCode2
                    size={13}
                    style={{ color: langColor(focusedItem.file.language), flexShrink: 0 }}
                  />
                  <span className="focus-file-banner-name">{focusedItem.fileName}</span>
                </div>
                <div className="focus-file-banner-path">{focusedItem.file.rel_path}</div>
              </div>
            )}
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
                placeholder="Filter imports & references..."
              />
            </div>
          </div>

          <div className="symbol-picker-list">
            {!focusedItem ? (
              <div className="empty-state" style={{ padding: "20px 10px" }}>
                Select a file from the left tree to explore its references.
              </div>
            ) : (
              <>
                {/* Imports / Dependencies (Outgoing) */}
                <div className="ref-section">
                  <div className="ref-section-header">
                    <span className="ref-section-title">
                      <ArrowRight size={12} style={{ color: "#58a6ff" }} />
                      Imports ({focusedImports.length})
                    </span>
                    {focusedImports.length > 0 && (
                      <div className="ref-section-actions">
                        <button
                          className="ref-mini-btn"
                          onClick={() =>
                            setSectionVisibility(
                              focusedImports.map((e) => e.item.file.id),
                              true
                            )
                          }
                        >
                          All
                        </button>
                        <button
                          className="ref-mini-btn"
                          onClick={() =>
                            setSectionVisibility(
                              focusedImports.map((e) => e.item.file.id),
                              false
                            )
                          }
                        >
                          None
                        </button>
                      </div>
                    )}
                  </div>
                  {focusedImports.length === 0 ? (
                    <div className="ref-empty">No internal file imports</div>
                  ) : (
                    focusedImports.slice(0, MAX_LIST_ITEMS).map(({ edge, item }) => {
                      const isChecked = !hiddenFileIds.has(item.file.id);
                      const isSelected = selectedId === item.file.id;
                      return (
                        <div
                          key={`out:${item.file.id}`}
                          className={`ref-file-row ${isSelected ? "active" : ""} ${
                            !isChecked ? "unchecked" : ""
                          }`}
                          onMouseEnter={() => setHoveredId(item.file.id)}
                          onMouseLeave={() => setHoveredId(null)}
                        >
                          <input
                            type="checkbox"
                            className="ref-checkbox"
                            checked={isChecked}
                            onChange={() => toggleFileVisibility(item.file.id)}
                            title={isChecked ? "Hide from graph" : "Show in graph"}
                          />
                          <button
                            className="ref-file-btn"
                            onClick={() => setSelectedId(item.file.id)}
                            onDoubleClick={() => handleFocusFile(item.file.id)}
                            title={item.file.rel_path}
                          >
                            <div className="symbol-picker-row">
                              <FileCode2
                                size={12}
                                style={{
                                  color: langColor(item.file.language),
                                  flexShrink: 0,
                                }}
                              />
                              <span className="symbol-picker-name">{item.fileName}</span>
                            </div>
                            <div className="symbol-picker-file">{item.file.rel_path}</div>
                            {edge.importedNames.length > 0 && (
                              <div className="ref-imported-names">
                                {edge.importedNames.slice(0, 4).join(", ")}
                                {edge.importedNames.length > 4
                                  ? ` +${edge.importedNames.length - 4}`
                                  : ""}
                              </div>
                            )}
                          </button>
                          <button
                            className="ref-focus-btn"
                            onClick={() => handleFocusFile(item.file.id)}
                            title="Focus this file"
                          >
                            <Crosshair size={12} />
                          </button>
                        </div>
                      );
                    })
                  )}
                </div>

                {/* Imported By / Dependents (Incoming) */}
                <div className="ref-section">
                  <div className="ref-section-header">
                    <span className="ref-section-title">
                      <ArrowLeft size={12} style={{ color: "#3fb950" }} />
                      Referenced By ({focusedDependents.length})
                    </span>
                    {focusedDependents.length > 0 && (
                      <div className="ref-section-actions">
                        <button
                          className="ref-mini-btn"
                          onClick={() =>
                            setSectionVisibility(
                              focusedDependents.map((e) => e.item.file.id),
                              true
                            )
                          }
                        >
                          All
                        </button>
                        <button
                          className="ref-mini-btn"
                          onClick={() =>
                            setSectionVisibility(
                              focusedDependents.map((e) => e.item.file.id),
                              false
                            )
                          }
                        >
                          None
                        </button>
                      </div>
                    )}
                  </div>
                  {focusedDependents.length === 0 ? (
                    <div className="ref-empty">No files import this file</div>
                  ) : (
                    focusedDependents.slice(0, MAX_LIST_ITEMS).map(({ edge, item }) => {
                      const isChecked = !hiddenFileIds.has(item.file.id);
                      const isSelected = selectedId === item.file.id;
                      return (
                        <div
                          key={`in:${item.file.id}`}
                          className={`ref-file-row ${isSelected ? "active" : ""} ${
                            !isChecked ? "unchecked" : ""
                          }`}
                          onMouseEnter={() => setHoveredId(item.file.id)}
                          onMouseLeave={() => setHoveredId(null)}
                        >
                          <input
                            type="checkbox"
                            className="ref-checkbox"
                            checked={isChecked}
                            onChange={() => toggleFileVisibility(item.file.id)}
                            title={isChecked ? "Hide from graph" : "Show in graph"}
                          />
                          <button
                            className="ref-file-btn"
                            onClick={() => setSelectedId(item.file.id)}
                            onDoubleClick={() => handleFocusFile(item.file.id)}
                            title={item.file.rel_path}
                          >
                            <div className="symbol-picker-row">
                              <FileCode2
                                size={12}
                                style={{
                                  color: langColor(item.file.language),
                                  flexShrink: 0,
                                }}
                              />
                              <span className="symbol-picker-name">{item.fileName}</span>
                            </div>
                            <div className="symbol-picker-file">{item.file.rel_path}</div>
                            {edge.importedNames.length > 0 && (
                              <div className="ref-imported-names">
                                {edge.importedNames.slice(0, 4).join(", ")}
                                {edge.importedNames.length > 4
                                  ? ` +${edge.importedNames.length - 4}`
                                  : ""}
                              </div>
                            )}
                          </button>
                          <button
                            className="ref-focus-btn"
                            onClick={() => handleFocusFile(item.file.id)}
                            title="Focus this file"
                          >
                            <Crosshair size={12} />
                          </button>
                        </div>
                      );
                    })
                  )}
                </div>

                {/* External Packages */}
                {focusedExternalImports.length > 0 && (
                  <div className="ref-section">
                    <div className="ref-section-header">
                      <span className="ref-section-title">
                        <Package size={12} style={{ color: "#d29922" }} />
                        External Imports ({focusedExternalImports.length})
                      </span>
                    </div>
                    {focusedExternalImports.map((imp, idx) => (
                      <div
                        key={`ext:${imp.raw_specifier}:${idx}`}
                        className="ref-external-row"
                        title={`Line ${imp.line}: ${imp.raw_specifier}`}
                      >
                        <div className="symbol-picker-row">
                          <Package
                            size={11}
                            style={{ color: "#d29922", flexShrink: 0 }}
                          />
                          <span className="symbol-picker-name">
                            {imp.external_package ?? imp.raw_specifier}
                          </span>
                          <span className="ref-line-tag">L{imp.line}</span>
                        </div>
                        {imp.imported_names.length > 0 && (
                          <div className="ref-imported-names">
                            {imp.imported_names.slice(0, 4).join(", ")}
                            {imp.imported_names.length > 4
                              ? ` +${imp.imported_names.length - 4}`
                              : ""}
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>
        </aside>

        <div
          ref={containerRef}
          className={`graph-canvas ${isPanning ? "panning" : ""}`}
          onMouseDown={handleMouseDown}
          onMouseMove={handleMouseMove}
          onMouseUp={handleMouseUp}
          onMouseLeave={handleMouseUp}
          onWheel={handleWheel}
        >
          <svg
            className="graph-svg"
            width="100%"
            height="100%"
            style={{ width: "100%", height: "100%" }}
          >
            <defs>
              <marker
                id="file-arrow-in"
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
                id="file-arrow-out"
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
                id="file-arrow-cycle"
                viewBox="0 0 10 10"
                refX="9"
                refY="5"
                markerWidth="6"
                markerHeight="6"
                orient="auto-start-reverse"
              >
                <path d="M 0 1 L 10 5 L 0 9 z" fill="#f85149" />
              </marker>
            </defs>

            <g
              transform={`translate(${transform.x}, ${transform.y}) scale(${transform.scale})`}
            >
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

                const isIncoming = edge.toId === focusedId || fromNode.col < 0;
                const isHighlighted =
                  !activeHighlightId ||
                  edge.fromId === activeHighlightId ||
                  edge.toId === activeHighlightId;

                const stroke = edge.isCycle
                  ? "#f85149"
                  : !isHighlighted
                  ? "#30363d"
                  : isIncoming
                  ? "#3fb950"
                  : "#58a6ff";
                const marker = edge.isCycle
                  ? "url(#file-arrow-cycle)"
                  : isIncoming
                  ? "url(#file-arrow-in)"
                  : "url(#file-arrow-out)";

                return (
                  <path
                    key={edge.id}
                    d={pathD}
                    fill="none"
                    stroke={stroke}
                    strokeWidth={isHighlighted ? 1.8 : 1.2}
                    style={{ opacity: isHighlighted ? 0.9 : 0.25 }}
                    markerEnd={marker}
                  />
                );
              })}

              {subgraph.nodes.map((n) => {
                const item = n.item;
                const isFocus = n.role === "focus";
                const isSelected = item.file.id === selectedId;
                const accent = langColor(item.file.language);

                return (
                  <g
                    key={item.file.id}
                    data-graph-node="true"
                    transform={`translate(${n.x}, ${n.y})`}
                    style={{ cursor: "pointer" }}
                    onMouseEnter={() => setHoveredId(item.file.id)}
                    onMouseLeave={() => setHoveredId(null)}
                    onClick={(e) => {
                      e.stopPropagation();
                      setSelectedId(item.file.id);
                    }}
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      handleFocusFile(item.file.id);
                    }}
                  >
                    <rect
                      width={n.width}
                      height={n.height}
                      rx={8}
                      fill={isFocus ? "#13233a" : "#161b22"}
                      stroke={
                        item.inCycle
                          ? "#f85149"
                          : isFocus || isSelected
                          ? "#58a6ff"
                          : "#30363d"
                      }
                      strokeWidth={isFocus || isSelected ? 2 : 1.2}
                    />
                    <rect x={0} y={0} width={4} height={n.height} rx={2} fill={accent} />
                    <foreignObject
                      x={10}
                      y={6}
                      width={n.width - 16}
                      height={n.height - 12}
                    >
                      <div className="graph-node-inner">
                        <div className="graph-node-top">
                          <FileCode2 size={12} style={{ color: accent, flexShrink: 0 }} />
                          <span className="graph-node-name" title={item.file.rel_path}>
                            {item.fileName}
                          </span>
                          {item.isEntryPoint && (
                            <span className="graph-entry-tag">entry</span>
                          )}
                        </div>
                        <div
                          className="graph-node-meta"
                          style={{ paddingLeft: 0, justifyContent: "space-between" }}
                        >
                          <span>{item.file.symbols.length} symbols</span>
                          <span>
                            ←{item.incomingCount} →{item.outgoingCount}
                          </span>
                        </div>
                      </div>
                    </foreignObject>
                  </g>
                );
              })}
            </g>
          </svg>

          {selectedItem && (
            <div className="graph-detail-card" style={{ width: 290 }}>
              <div className="graph-detail-header">
                <strong className="mono" style={{ fontSize: 12 }}>
                  {selectedItem.fileName}
                </strong>
                <button
                  className="btn btn-sm"
                  style={{ padding: "2px 4px" }}
                  onClick={() => setSelectedId(null)}
                >
                  <X size={12} />
                </button>
              </div>
              <div
                className="mono"
                style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 4 }}
              >
                {selectedItem.file.rel_path}
              </div>
              <div className="graph-detail-stats">
                <span className="graph-pill">
                  <ArrowLeft size={10} style={{ marginRight: 3 }} />
                  {selectedItem.incomingCount} dependents
                </span>
                <span className="graph-pill">
                  <ArrowRight size={10} style={{ marginRight: 3 }} />
                  {selectedItem.outgoingCount} imports
                </span>
              </div>
              <div style={{ display: "flex", gap: 6, marginTop: 10 }}>
                {selectedItem.file.id !== focusedId && (
                  <button
                    className="btn btn-sm btn-primary"
                    style={{ flex: 1 }}
                    onClick={() => handleFocusFile(selectedItem.file.id)}
                  >
                    <Crosshair size={12} />
                    Focus File
                  </button>
                )}
                <button
                  className="btn btn-sm"
                  style={{ flex: 1 }}
                  onClick={() => onInspectFile(selectedItem.file.id)}
                >
                  <ExternalLink size={12} />
                  Inspect File
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
