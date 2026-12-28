import React, { useEffect, useMemo, useRef, useState } from "react";
import { Check, Copy, Maximize2, Sparkles, ZoomIn, ZoomOut } from "lucide-react";
import AiDocModal from "./AiDocModal";
import FileDependencyGraph from "./FileDependencyGraph";
import type { ProjectMap } from "../types";
import {
  matchesKindFilter,
  type DirectionFilter,
  type KindFilter,
} from "./dependency-graph/types";
import {
  buildSymbolIndex,
  buildSymbolMarkdownNote,
  buildSymbolSubgraph,
} from "./dependency-graph/graphUtils";
import SymbolPicker from "./dependency-graph/SymbolPicker";
import SymbolGraphCanvas from "./dependency-graph/SymbolGraphCanvas";
import SymbolDetailCard from "./dependency-graph/SymbolDetailCard";

interface DependencyGraphProps {
  projectMap: ProjectMap;
  selectedFileId: string | null;
  onSelectFile: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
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

  const index = useMemo(() => buildSymbolIndex(projectMap), [projectMap]);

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

  useEffect(() => {
    const first = index.all[0]?.id ?? null;
    setFocusedId(first);
    setSelectedId(first);
    setHoveredId(null);
    setPinnedSymbolIds([]);
    setAiDocOpen(false);
    setAiDocSymbolIds([]);
  }, [index]);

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
        sym.name.toLowerCase().includes(q) || sym.filePath.toLowerCase().includes(q)
      );
    });
  }, [index.all, searchQuery, kindFilter, connectedOnly, scopeToFile, selectedFileId]);

  const subgraph = useMemo(
    () => buildSymbolSubgraph(index, focusedId, direction, maxHops),
    [focusedId, direction, maxHops, index]
  );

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

  async function handleCopyMarkdown() {
    const md = buildSymbolMarkdownNote(index, subgraph, focusedId, direction, maxHops);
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

      <div className="symbol-graph-body">
        <SymbolPicker
          index={index}
          filteredSymbols={filteredSymbols}
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
          kindFilter={kindFilter}
          onKindFilterChange={setKindFilter}
          scopeToFile={scopeToFile}
          onScopeToFileChange={setScopeToFile}
          selectedFileId={selectedFileId}
          connectedOnly={connectedOnly}
          onConnectedOnlyChange={setConnectedOnly}
          pinnedSymbolIds={pinnedSymbolIds}
          onTogglePinSymbol={togglePinSymbol}
          onClearPins={() => setPinnedSymbolIds([])}
          focusedId={focusedId}
          onFocusSymbol={handleFocusSymbol}
        />

        <div
          ref={containerRef}
          className={`graph-canvas ${isPanning ? "panning" : ""}`}
          onMouseDown={handleMouseDown}
          onMouseMove={handleMouseMove}
          onMouseUp={handleMouseUp}
          onMouseLeave={handleMouseUp}
          onWheel={handleWheel}
        >
          <SymbolGraphCanvas
            subgraph={subgraph}
            transform={transform}
            focusedId={focusedId}
            selectedId={selectedId}
            hoveredId={hoveredId}
            activeHighlightId={activeHighlightId}
            onSelectSymbol={setSelectedId}
            onFocusSymbol={handleFocusSymbol}
            onHoverSymbol={setHoveredId}
          />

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

          {selectedSymbol && (
            <SymbolDetailCard
              symbol={selectedSymbol}
              index={index}
              incoming={selectedIncoming}
              outgoing={selectedOutgoing}
              focusedId={focusedId}
              pinnedSymbolIds={pinnedSymbolIds}
              onClose={() => setSelectedId(null)}
              onFocusSymbol={handleFocusSymbol}
              onTogglePinSymbol={togglePinSymbol}
              onOpenAiDoc={openAiDocFor}
              onInspectFile={onInspectFile}
            />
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
