import { Code2, Download, Eye, Sparkles } from "lucide-react";
import MarkdownRenderer from "../MarkdownRenderer";

interface KnowledgePackTabProps {
  inTauri: boolean;
  focusTarget: string;
  onFocusTargetChange: (value: string) => void;
  focusHops: number;
  onFocusHopsChange: (hops: number) => void;
  focusedContextMd: string;
  onGenerateFocusedContext: () => void;
  knowledgeIndexMd: string;
  viewMode: "preview" | "raw";
  onViewModeChange: (mode: "preview" | "raw") => void;
  onExport: () => void;
}

export default function KnowledgePackTab({
  inTauri,
  focusTarget,
  onFocusTargetChange,
  focusHops,
  onFocusHopsChange,
  focusedContextMd,
  onGenerateFocusedContext,
  knowledgeIndexMd,
  viewMode,
  onViewModeChange,
  onExport,
}: KnowledgePackTabProps) {
  return (
    <>
      <div className="section-header">
        <h2 className="section-title">
          <Sparkles size={16} />
          AI Knowledge Pack
        </h2>
        <button
          className="btn btn-primary"
          onClick={onExport}
          disabled={!inTauri}
        >
          <Download size={14} />
          Export Knowledge Pack
        </button>
      </div>

      <div className="card">
        <h3 className="card-title">
          <span>Focused Context Generator</span>
        </h3>
        <div className="toolbar-inline" style={{ marginBottom: 10 }}>
          <input
            className="input"
            style={{ flex: 1, minWidth: 220 }}
            placeholder="File path suffix or symbol name (e.g. fetchUser)"
            value={focusTarget}
            onChange={(e) => onFocusTargetChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") onGenerateFocusedContext();
            }}
          />
          <select
            className="select"
            value={focusHops}
            onChange={(e) => onFocusHopsChange(Number(e.target.value))}
          >
            <option value={1}>1 hop</option>
            <option value={2}>2 hops</option>
            <option value={3}>3 hops</option>
          </select>
          <button
            className="btn btn-accent"
            onClick={onGenerateFocusedContext}
          >
            Generate Context
          </button>
        </div>
        {focusedContextMd && (
          <pre className="markdown-preview">{focusedContextMd}</pre>
        )}
      </div>

      <div className="card">
        <h3 className="card-title">
          <span>INDEX.md Preview</span>
          <div className="segmented-toggle">
            <button
              className={`seg-btn ${viewMode === "preview" ? "active" : ""}`}
              onClick={() => onViewModeChange("preview")}
            >
              <Eye size={12} />
              Preview
            </button>
            <button
              className={`seg-btn ${viewMode === "raw" ? "active" : ""}`}
              onClick={() => onViewModeChange("raw")}
            >
              <Code2 size={12} />
              Raw
            </button>
          </div>
        </h3>
        {viewMode === "preview" ? (
          <MarkdownRenderer content={knowledgeIndexMd} />
        ) : (
          <pre className="markdown-preview">{knowledgeIndexMd}</pre>
        )}
      </div>
    </>
  );
}
