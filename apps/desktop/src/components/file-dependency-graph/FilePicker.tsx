import { ArrowLeft, ArrowRight, Crosshair, FileCode2, Package, Search } from "lucide-react";
import type { FileNode } from "../../types";
import { MAX_LIST_ITEMS, langColor, type AggregatedFileEdge, type IndexedFile } from "./types";

interface FilePickerProps {
  focusedItem: IndexedFile | null;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  focusedImports: { edge: AggregatedFileEdge; item: IndexedFile }[];
  focusedDependents: { edge: AggregatedFileEdge; item: IndexedFile }[];
  focusedExternalImports: FileNode["imports"];
  hiddenFileIds: Set<string>;
  selectedId: string | null;
  onToggleFileVisibility: (fileId: string) => void;
  onSetSectionVisibility: (fileIds: string[], visible: boolean) => void;
  onSelectFileId: (fileId: string) => void;
  onFocusFile: (fileId: string) => void;
  onHoverFile: (fileId: string | null) => void;
}

export default function FilePicker({
  focusedItem,
  searchQuery,
  onSearchChange,
  focusedImports,
  focusedDependents,
  focusedExternalImports,
  hiddenFileIds,
  selectedId,
  onToggleFileVisibility,
  onSetSectionVisibility,
  onSelectFileId,
  onFocusFile,
  onHoverFile,
}: FilePickerProps) {
  return (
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
            onChange={(e) => onSearchChange(e.target.value)}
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
                        onSetSectionVisibility(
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
                        onSetSectionVisibility(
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
                      onMouseEnter={() => onHoverFile(item.file.id)}
                      onMouseLeave={() => onHoverFile(null)}
                    >
                      <input
                        type="checkbox"
                        className="ref-checkbox"
                        checked={isChecked}
                        onChange={() => onToggleFileVisibility(item.file.id)}
                        title={isChecked ? "Hide from graph" : "Show in graph"}
                      />
                      <button
                        className="ref-file-btn"
                        onClick={() => onSelectFileId(item.file.id)}
                        onDoubleClick={() => onFocusFile(item.file.id)}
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
                        onClick={() => onFocusFile(item.file.id)}
                        title="Focus this file"
                      >
                        <Crosshair size={12} />
                      </button>
                    </div>
                  );
                })
              )}
            </div>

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
                        onSetSectionVisibility(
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
                        onSetSectionVisibility(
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
                      onMouseEnter={() => onHoverFile(item.file.id)}
                      onMouseLeave={() => onHoverFile(null)}
                    >
                      <input
                        type="checkbox"
                        className="ref-checkbox"
                        checked={isChecked}
                        onChange={() => onToggleFileVisibility(item.file.id)}
                        title={isChecked ? "Hide from graph" : "Show in graph"}
                      />
                      <button
                        className="ref-file-btn"
                        onClick={() => onSelectFileId(item.file.id)}
                        onDoubleClick={() => onFocusFile(item.file.id)}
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
                        onClick={() => onFocusFile(item.file.id)}
                        title="Focus this file"
                      >
                        <Crosshair size={12} />
                      </button>
                    </div>
                  );
                })
              )}
            </div>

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
                      <Package size={11} style={{ color: "#d29922", flexShrink: 0 }} />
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
  );
}
