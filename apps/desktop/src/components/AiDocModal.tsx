import React, { useEffect, useMemo, useState } from "react";
import {
  Check,
  Code2,
  Copy,
  Download,
  Eye,
  Loader2,
  Sparkles,
  X,
} from "lucide-react";
import MarkdownRenderer from "./MarkdownRenderer";
import {
  exportSymbolAiDoc,
  generateSymbolAiDoc,
  isTauriRuntime,
  pickSaveFile,
} from "../tauriApi";
import type { ProjectMap, SymbolAiDocOptions } from "../types";

interface AiDocModalProps {
  isOpen: boolean;
  onClose: () => void;
  projectMap: ProjectMap;
  symbolIds: string[];
}

function slugify(value: string): string {
  return value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48);
}

export default function AiDocModal({
  isOpen,
  onClose,
  projectMap,
  symbolIds,
}: AiDocModalProps) {
  const [includeRelated, setIncludeRelated] = useState(false);
  const [maxHops, setMaxHops] = useState<1 | 2>(1);
  const [viewMode, setViewMode] = useState<"preview" | "raw">("preview");
  const [markdown, setMarkdown] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [exportStatus, setExportStatus] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  const symbolNames = useMemo(() => {
    const nameMap = new Map<string, string>();
    for (const file of projectMap.files) {
      for (const sym of file.symbols) {
        nameMap.set(sym.id, sym.name);
      }
    }
    return symbolIds.map((id) => ({
      id,
      name: nameMap.get(id) ?? id.split(":").pop() ?? id,
    }));
  }, [projectMap, symbolIds]);

  const symbolIdsKey = symbolIds.join("|");

  // Reset transient notices when modal opens
  useEffect(() => {
    if (isOpen) {
      setCopied(false);
      setExportStatus(null);
      setError(null);
    }
  }, [isOpen, symbolIdsKey]);

  // Close on Escape
  useEffect(() => {
    if (!isOpen) return;
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        onClose();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  // Generate AI document whenever open or options/targets change
  useEffect(() => {
    if (!isOpen || symbolIds.length === 0) return;

    let cancelled = false;
    setLoading(true);
    setError(null);

    const options: SymbolAiDocOptions = {
      include_related_symbols: includeRelated,
      max_hops: maxHops,
    };

    generateSymbolAiDoc(projectMap, symbolIds, options)
      .then((doc) => {
        if (!cancelled) {
          setMarkdown(doc);
          setLoading(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen, projectMap, symbolIdsKey, includeRelated, maxHops]);

  if (!isOpen) return null;

  async function handleCopy() {
    if (!markdown) return;
    try {
      await navigator.clipboard.writeText(markdown);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to copy Markdown to clipboard."
      );
    }
  }

  async function handleExport() {
    if (!markdown) return;
    setExporting(true);
    setError(null);
    setExportStatus(null);

    const baseName =
      symbolNames.length === 1
        ? `ai-doc-${slugify(symbolNames[0].name) || "symbol"}.md`
        : `ai-doc-${symbolNames.length}-symbols.md`;

    const options: SymbolAiDocOptions = {
      include_related_symbols: includeRelated,
      max_hops: maxHops,
    };

    try {
      if (isTauriRuntime()) {
        const outPath = await pickSaveFile(baseName, "Export AI Function Document");
        if (!outPath) {
          setExporting(false);
          return;
        }
        await exportSymbolAiDoc(projectMap, symbolIds, outPath, options);
        setExportStatus(`Exported to ${outPath}`);
      } else {
        const blob = new Blob([markdown], { type: "text/markdown;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = baseName;
        document.body.appendChild(a);
        a.click();
        a.remove();
        URL.revokeObjectURL(url);
        setExportStatus(`Downloaded ${baseName}`);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setExporting(false);
    }
  }

  function handleBackdropClick(e: React.MouseEvent<HTMLDivElement>) {
    if (e.target === e.currentTarget) {
      onClose();
    }
  }

  return (
    <div
      className="ai-doc-backdrop"
      onClick={handleBackdropClick}
      role="dialog"
      aria-modal="true"
      aria-label="AI Function Document"
    >
      <div className="ai-doc-modal">
        {/* Header */}
        <div className="ai-doc-header">
          <div className="ai-doc-title-group">
            <Sparkles size={16} style={{ color: "var(--accent)", flexShrink: 0 }} />
            <h2 className="ai-doc-title">AI Function Document</h2>
            <div className="ai-doc-target-badges">
              {symbolNames.slice(0, 6).map((s) => (
                <span key={s.id} className="code-chip" title={s.id}>
                  {s.name}
                </span>
              ))}
              {symbolNames.length > 6 && (
                <span className="badge">+{symbolNames.length - 6} more</span>
              )}
            </div>
          </div>
          <button
            className="icon-btn"
            onClick={onClose}
            title="Close (Esc)"
            aria-label="Close modal"
          >
            <X size={16} />
          </button>
        </div>

        {/* Controls Bar */}
        <div className="ai-doc-controls">
          <div className="ai-doc-controls-left">
            <label className="symbol-connected-toggle">
              <input
                type="checkbox"
                checked={includeRelated}
                onChange={(e) => setIncludeRelated(e.target.checked)}
              />
              <span>Include connected symbols</span>
            </label>
            {includeRelated && (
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
            )}
          </div>

          <div className="ai-doc-controls-right">
            <div className="segmented-toggle">
              <button
                className={`seg-btn ${viewMode === "preview" ? "active" : ""}`}
                onClick={() => setViewMode("preview")}
              >
                <Eye size={12} />
                Preview
              </button>
              <button
                className={`seg-btn ${viewMode === "raw" ? "active" : ""}`}
                onClick={() => setViewMode("raw")}
              >
                <Code2 size={12} />
                Raw MD
              </button>
            </div>

            <button
              className="btn btn-sm"
              onClick={handleCopy}
              disabled={loading || !markdown}
            >
              {copied ? <Check size={13} /> : <Copy size={13} />}
              {copied ? "Copied!" : "Copy Markdown"}
            </button>

            <button
              className="btn btn-sm btn-primary"
              onClick={handleExport}
              disabled={loading || exporting || !markdown}
            >
              <Download size={13} />
              {exporting ? "Exporting..." : "Export .md"}
            </button>
          </div>
        </div>

        {/* Notices */}
        {(error || exportStatus) && (
          <div className="ai-doc-notices">
            {error && (
              <div className="alert alert-error" style={{ marginBottom: 0 }}>
                {error}
              </div>
            )}
            {exportStatus && (
              <div className="alert alert-success" style={{ marginBottom: 0 }}>
                <Check size={14} />
                <span>{exportStatus}</span>
              </div>
            )}
          </div>
        )}

        {/* Body */}
        <div className="ai-doc-body">
          {loading ? (
            <div className="ai-doc-loading">
              <Loader2 size={20} className="ai-doc-spinner" />
              <span>Generating AI function document...</span>
            </div>
          ) : markdown ? (
            viewMode === "preview" ? (
              <MarkdownRenderer content={markdown} />
            ) : (
              <pre className="markdown-preview" style={{ maxHeight: "none" }}>
                {markdown}
              </pre>
            )
          ) : (
            <div className="empty-state">No document generated.</div>
          )}
        </div>
      </div>
    </div>
  );
}
