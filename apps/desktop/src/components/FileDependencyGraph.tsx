import React, { useEffect, useMemo, useRef, useState } from "react";
import { Check, Copy, Maximize2, ZoomIn, ZoomOut } from "lucide-react";
import type { ProjectMap } from "../types";
import type {
  AggregatedFileEdge,
  DirectionFilter,
  IndexedFile,
} from "./file-dependency-graph/types";
import {
  buildFileIndex,
  buildFileMarkdownNote,
  buildFileSubgraph,
} from "./file-dependency-graph/graphUtils";
import FilePicker from "./file-dependency-graph/FilePicker";
import FileGraphCanvas from "./file-dependency-graph/FileGraphCanvas";
import FileDetailCard from "./file-dependency-graph/FileDetailCard";

interface FileDependencyGraphProps {
  projectMap: ProjectMap;
  selectedFileId: string | null;
  onSelectFile: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
  modeToggle: React.ReactNode;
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

  const index = useMemo(() => buildFileIndex(projectMap), [projectMap]);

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
        pkg.includes(q) || imp.imported_names.some((n) => n.toLowerCase().includes(q))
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

  const subgraph = useMemo(
    () => buildFileSubgraph(index, focusedId, direction, maxHops, hiddenFileIds),
    [focusedId, direction, maxHops, index, hiddenFileIds]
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

  function handleFocusFile(id: string) {
    setFocusedId(id);
    setSelectedId(id);
    setHoveredId(null);
    setHiddenFileIds(new Set());
    onSelectFile(id);
  }

  async function handleCopyMarkdown() {
    const md = buildFileMarkdownNote(index, subgraph, focusedId, direction, maxHops);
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
        <FilePicker
          focusedItem={focusedItem}
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
          focusedImports={focusedImports}
          focusedDependents={focusedDependents}
          focusedExternalImports={focusedExternalImports}
          hiddenFileIds={hiddenFileIds}
          selectedId={selectedId}
          onToggleFileVisibility={toggleFileVisibility}
          onSetSectionVisibility={setSectionVisibility}
          onSelectFileId={setSelectedId}
          onFocusFile={handleFocusFile}
          onHoverFile={setHoveredId}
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
          <FileGraphCanvas
            subgraph={subgraph}
            transform={transform}
            focusedId={focusedId}
            selectedId={selectedId}
            activeHighlightId={activeHighlightId}
            onSelectFileId={setSelectedId}
            onFocusFile={handleFocusFile}
            onHoverFile={setHoveredId}
          />

          {selectedItem && (
            <FileDetailCard
              item={selectedItem}
              focusedId={focusedId}
              onClose={() => setSelectedId(null)}
              onFocusFile={handleFocusFile}
              onInspectFile={onInspectFile}
            />
          )}
        </div>
      </div>
    </div>
  );
}
