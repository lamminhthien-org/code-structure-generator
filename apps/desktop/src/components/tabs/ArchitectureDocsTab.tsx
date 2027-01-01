import { BookOpen, Code2, Download, Eye } from "lucide-react";
import MarkdownRenderer from "../MarkdownRenderer";

interface ArchitectureDocsTabProps {
  inTauri: boolean;
  archDocsMd: string;
  viewMode: "preview" | "raw";
  onViewModeChange: (mode: "preview" | "raw") => void;
  onExport: () => void;
}

export default function ArchitectureDocsTab({
  inTauri,
  archDocsMd,
  viewMode,
  onViewModeChange,
  onExport,
}: ArchitectureDocsTabProps) {
  return (
    <>
      <div className="section-header">
        <h2 className="section-title">
          <BookOpen size={16} />
          Architecture Docs (ARCHITECTURE.md)
        </h2>
        <div className="toolbar-inline">
          <div className="segmented-toggle">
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
              Raw Markdown
            </button>
          </div>
          <button
            className="btn btn-primary"
            onClick={onExport}
            disabled={!inTauri}
          >
            <Download size={14} />
            Export ARCHITECTURE.md
          </button>
        </div>
      </div>
      <div className="card">
        {viewMode === "preview" ? (
          <MarkdownRenderer content={archDocsMd} />
        ) : (
          <pre className="markdown-preview">{archDocsMd}</pre>
        )}
      </div>
    </>
  );
}
