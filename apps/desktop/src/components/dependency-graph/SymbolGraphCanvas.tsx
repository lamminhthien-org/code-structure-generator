import { kindColor, shortKindLabel, type SymbolSubgraph } from "./types";

interface SymbolGraphCanvasProps {
  subgraph: SymbolSubgraph;
  transform: { x: number; y: number; scale: number };
  focusedId: string | null;
  selectedId: string | null;
  hoveredId: string | null;
  activeHighlightId: string | null;
  onSelectSymbol: (id: string) => void;
  onFocusSymbol: (id: string) => void;
  onHoverSymbol: (id: string | null) => void;
}

export default function SymbolGraphCanvas({
  subgraph,
  transform,
  focusedId,
  selectedId,
  hoveredId,
  activeHighlightId,
  onSelectSymbol,
  onFocusSymbol,
  onHoverSymbol,
}: SymbolGraphCanvasProps) {
  if (subgraph.nodes.length === 0) {
    return (
      <div className="empty-state">
        Select a symbol from the left panel to visualize its references.
      </div>
    );
  }

  return (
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
              onMouseEnter={() => onHoverSymbol(sym.id)}
              onMouseLeave={() => onHoverSymbol(null)}
              onClick={(e) => {
                e.stopPropagation();
                onSelectSymbol(sym.id);
              }}
              onDoubleClick={(e) => {
                e.stopPropagation();
                onFocusSymbol(sym.id);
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
              <rect x={0} y={0} width={4} height={n.height} rx={2} fill={accent} />
              <foreignObject x={10} y={6} width={n.width - 16} height={n.height - 12}>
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
  );
}
