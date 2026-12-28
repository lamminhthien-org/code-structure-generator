import { FileCode2 } from "lucide-react";
import { langColor, type FileSubgraph } from "./types";

interface FileGraphCanvasProps {
  subgraph: FileSubgraph;
  transform: { x: number; y: number; scale: number };
  focusedId: string | null;
  selectedId: string | null;
  activeHighlightId: string | null;
  onSelectFileId: (fileId: string) => void;
  onFocusFile: (fileId: string) => void;
  onHoverFile: (fileId: string | null) => void;
}

export default function FileGraphCanvas({
  subgraph,
  transform,
  focusedId,
  selectedId,
  activeHighlightId,
  onSelectFileId,
  onFocusFile,
  onHoverFile,
}: FileGraphCanvasProps) {
  return (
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

      <g transform={`translate(${transform.x}, ${transform.y}) scale(${transform.scale})`}>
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
              onMouseEnter={() => onHoverFile(item.file.id)}
              onMouseLeave={() => onHoverFile(null)}
              onClick={(e) => {
                e.stopPropagation();
                onSelectFileId(item.file.id);
              }}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onFocusFile(item.file.id);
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
              <foreignObject x={10} y={6} width={n.width - 16} height={n.height - 12}>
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
  );
}
