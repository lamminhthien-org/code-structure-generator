import { Search, X } from "lucide-react";
import {
  MAX_LIST_ITEMS,
  kindColor,
  shortKindLabel,
  type IndexedSymbol,
  type KindFilter,
  type SymbolIndex,
} from "./types";

interface SymbolPickerProps {
  index: SymbolIndex;
  filteredSymbols: IndexedSymbol[];
  searchQuery: string;
  onSearchChange: (value: string) => void;
  kindFilter: KindFilter;
  onKindFilterChange: (filter: KindFilter) => void;
  scopeToFile: boolean;
  onScopeToFileChange: (value: boolean) => void;
  selectedFileId: string | null;
  connectedOnly: boolean;
  onConnectedOnlyChange: (value: boolean) => void;
  pinnedSymbolIds: string[];
  onTogglePinSymbol: (id: string) => void;
  onClearPins: () => void;
  focusedId: string | null;
  onFocusSymbol: (id: string) => void;
}

export default function SymbolPicker({
  index,
  filteredSymbols,
  searchQuery,
  onSearchChange,
  kindFilter,
  onKindFilterChange,
  scopeToFile,
  onScopeToFileChange,
  selectedFileId,
  connectedOnly,
  onConnectedOnlyChange,
  pinnedSymbolIds,
  onTogglePinSymbol,
  onClearPins,
  focusedId,
  onFocusSymbol,
}: SymbolPickerProps) {
  return (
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
            onChange={(e) => onSearchChange(e.target.value)}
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
              onClick={() => onKindFilterChange(key)}
            >
              {label}
            </button>
          ))}
        </div>

        <label className="symbol-connected-toggle">
          <input
            type="checkbox"
            checked={scopeToFile}
            onChange={(e) => onScopeToFileChange(e.target.checked)}
            disabled={!selectedFileId}
          />
          <span>Only symbols in selected file</span>
        </label>

        <label className="symbol-connected-toggle">
          <input
            type="checkbox"
            checked={connectedOnly}
            onChange={(e) => onConnectedOnlyChange(e.target.checked)}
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
              onClick={onClearPins}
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
                    onClick={() => onTogglePinSymbol(id)}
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
          <div className="symbol-picker-empty">No matching symbols found.</div>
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
                  onClick={() => onFocusSymbol(sym.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onFocusSymbol(sym.id);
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
                      onChange={() => onTogglePinSymbol(sym.id)}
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
  );
}
