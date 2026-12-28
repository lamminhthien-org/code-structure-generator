import { ArrowLeft, ArrowRight, Crosshair, ExternalLink, Pin, Sparkles, X } from "lucide-react";
import {
  kindColor,
  type AggregatedRefEdge,
  type IndexedSymbol,
  type SymbolIndex,
} from "./types";

interface SymbolDetailCardProps {
  symbol: IndexedSymbol;
  index: SymbolIndex;
  incoming: AggregatedRefEdge[];
  outgoing: AggregatedRefEdge[];
  focusedId: string | null;
  pinnedSymbolIds: string[];
  onClose: () => void;
  onFocusSymbol: (id: string) => void;
  onTogglePinSymbol: (id: string) => void;
  onOpenAiDoc: (ids: string[]) => void;
  onInspectFile: (fileId: string) => void;
}

export default function SymbolDetailCard({
  symbol,
  index,
  incoming,
  outgoing,
  focusedId,
  pinnedSymbolIds,
  onClose,
  onFocusSymbol,
  onTogglePinSymbol,
  onOpenAiDoc,
  onInspectFile,
}: SymbolDetailCardProps) {
  return (
    <div className="graph-detail-card" style={{ width: 310 }}>
      <div className="graph-detail-header">
        <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
          <span
            className="symbol-kind-badge"
            style={{
              color: kindColor(symbol.kind),
              borderColor: `${kindColor(symbol.kind)}44`,
              background: `${kindColor(symbol.kind)}18`,
            }}
          >
            {symbol.kind}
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
            {symbol.name}
          </strong>
        </div>
        <button
          className="btn btn-sm"
          style={{ padding: "2px 4px" }}
          onClick={onClose}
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
        {symbol.filePath}:{symbol.startLine}-{symbol.endLine}
      </div>

      {symbol.signature && <div className="symbol-detail-sig mono">{symbol.signature}</div>}

      <div className="graph-detail-stats">
        <span className="graph-pill">
          <ArrowLeft size={10} style={{ marginRight: 3 }} />
          {incoming.length} callers/refs
        </span>
        <span className="graph-pill">
          <ArrowRight size={10} style={{ marginRight: 3 }} />
          {outgoing.length} uses
        </span>
        <span className="graph-pill">{symbol.visibility}</span>
      </div>

      {incoming.length > 0 && (
        <div className="symbol-ref-list">
          <div className="symbol-ref-list-title">Referenced by</div>
          {incoming.slice(0, 6).map((e) => {
            const caller = index.byId.get(e.fromId);
            if (!caller) return null;
            return (
              <button
                key={e.id}
                className="symbol-ref-row"
                onClick={() => onFocusSymbol(caller.id)}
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
          className={`btn btn-sm ${pinnedSymbolIds.includes(symbol.id) ? "btn-accent" : ""}`}
          style={{ flex: 1 }}
          onClick={() => onTogglePinSymbol(symbol.id)}
        >
          <Pin size={12} />
          {pinnedSymbolIds.includes(symbol.id) ? "Pinned" : "Pin for AI Doc"}
        </button>
        <button
          className="btn btn-sm btn-accent"
          style={{ flex: 1 }}
          onClick={() => onOpenAiDoc([symbol.id])}
        >
          <Sparkles size={12} />
          AI Doc
        </button>
      </div>

      <div style={{ display: "flex", gap: 6, marginTop: 6 }}>
        {symbol.id !== focusedId && (
          <button
            className="btn btn-sm btn-primary"
            style={{ flex: 1 }}
            onClick={() => onFocusSymbol(symbol.id)}
          >
            <Crosshair size={12} />
            Focus Symbol
          </button>
        )}
        <button
          className="btn btn-sm"
          style={{ flex: 1 }}
          onClick={() => onInspectFile(symbol.fileId)}
        >
          <ExternalLink size={12} />
          Inspect File
        </button>
      </div>
    </div>
  );
}
