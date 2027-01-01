import { Check, ClipboardList, Code2, Copy, Download, Eye, Search } from "lucide-react";
import MarkdownRenderer from "../MarkdownRenderer";
import type { BusinessRule } from "../../types";

interface BusinessRulesTabProps {
  totalRules: number;
  filteredRules: BusinessRule[];
  fileIdSet: Set<string>;
  businessRulesMd: string;
  viewMode: "interactive" | "preview" | "raw";
  onViewModeChange: (mode: "interactive" | "preview" | "raw") => void;
  filter: string;
  onFilterChange: (value: string) => void;
  visibleCount: number;
  onShowMore: () => void;
  copiedMd: boolean;
  onCopyMd: () => void;
  onExport: () => void;
  inTauri: boolean;
  onInspectFile: (fileId: string) => void;
}

export default function BusinessRulesTab({
  totalRules,
  filteredRules,
  fileIdSet,
  businessRulesMd,
  viewMode,
  onViewModeChange,
  filter,
  onFilterChange,
  visibleCount,
  onShowMore,
  copiedMd,
  onCopyMd,
  onExport,
  inTauri,
  onInspectFile,
}: BusinessRulesTabProps) {
  return (
    <>
      <div className="section-header">
        <h2 className="section-title">
          <ClipboardList size={16} />
          Business Rules &amp; Test Scenarios ({totalRules})
        </h2>
        <div className="toolbar-inline">
          <div className="segmented-toggle">
            <button
              className={`seg-btn ${viewMode === "interactive" ? "active" : ""}`}
              onClick={() => onViewModeChange("interactive")}
            >
              <ClipboardList size={13} />
              Explorer
            </button>
            <button
              className={`seg-btn ${viewMode === "preview" ? "active" : ""}`}
              onClick={() => onViewModeChange("preview")}
            >
              <Eye size={13} />
              Preview
            </button>
            <button
              className={`seg-btn ${viewMode === "raw" ? "active" : ""}`}
              onClick={() => onViewModeChange("raw")}
            >
              <Code2 size={13} />
              Raw MD
            </button>
          </div>
          <button
            className="btn"
            onClick={onCopyMd}
            disabled={!businessRulesMd}
          >
            {copiedMd ? <Check size={14} /> : <Copy size={14} />}
            {copiedMd ? "Copied" : "Copy MD"}
          </button>
          <button
            className="btn btn-primary"
            onClick={onExport}
            disabled={!inTauri}
          >
            <Download size={14} />
            Export BUSINESS_RULES.md
          </button>
        </div>
      </div>

      {viewMode === "interactive" ? (
        <div className="card">
          <div className="toolbar-inline" style={{ marginBottom: 12 }}>
            <div className="search-box" style={{ flex: 1 }}>
              <Search size={13} className="search-icon" />
              <input
                className="input"
                type="text"
                placeholder="Filter by rule name, suite, test file, or exercised symbol..."
                value={filter}
                onChange={(e) => onFilterChange(e.target.value)}
              />
            </div>
            <span className="muted" style={{ fontSize: 12 }}>
              Showing {filteredRules.length} of {totalRules}
            </span>
          </div>

          {filteredRules.length === 0 ? (
            <div className="empty-state" style={{ padding: "28px 12px" }}>
              {totalRules === 0
                ? "No test cases or business rules detected in this repository."
                : "No business rules match your filter."}
            </div>
          ) : (
            <div className="table-wrap">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Business Rule / Test Scenario</th>
                    <th>Suite / Context</th>
                    <th>Test File</th>
                    <th>Exercised Symbols</th>
                  </tr>
                </thead>
                <tbody>
                  {filteredRules.slice(0, visibleCount).map((rule) => (
                    <tr key={rule.id}>
                      <td>
                        <strong>{rule.name}</strong>
                        <div className="muted" style={{ fontSize: 11 }}>
                          L{rule.span.start_line}-L{rule.span.end_line} ·{" "}
                          <code>{rule.framework}</code>
                        </div>
                      </td>
                      <td>
                        {rule.suite.length > 0 ? (
                          <span className="pill">
                            {rule.suite.join(" > ")}
                          </span>
                        ) : (
                          <span className="muted">—</span>
                        )}
                      </td>
                      <td>
                        {fileIdSet.has(rule.file_id) ? (
                          <button
                            className="link-btn"
                            onClick={() => onInspectFile(rule.file_id)}
                          >
                            {rule.file_id}
                          </button>
                        ) : (
                          <code>{rule.file_id}</code>
                        )}
                      </td>
                      <td>
                        {rule.exercised_symbols.length > 0 ? (
                          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                            {rule.exercised_symbols.slice(0, 6).map((sym) => (
                              <code key={sym} className="pill">
                                {sym}
                              </code>
                            ))}
                            {rule.exercised_symbols.length > 6 && (
                              <span className="muted" style={{ fontSize: 11 }}>
                                +{rule.exercised_symbols.length - 6}
                              </span>
                            )}
                          </div>
                        ) : (
                          <span className="muted">—</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {filteredRules.length > visibleCount && (
                <div style={{ padding: "12px 0", textAlign: "center" }}>
                  <button className="btn" onClick={onShowMore}>
                    Show 200 more ({visibleCount} / {filteredRules.length})
                  </button>
                </div>
              )}
            </div>
          )}
        </div>
      ) : (
        <div className="card">
          {viewMode === "preview" ? (
            <MarkdownRenderer content={businessRulesMd} />
          ) : (
            <pre className="markdown-preview">{businessRulesMd}</pre>
          )}
        </div>
      )}
    </>
  );
}
