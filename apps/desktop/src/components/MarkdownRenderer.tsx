import { useEffect, useId, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import mermaid from "mermaid";
import { Check, Copy, RotateCcw, ZoomIn, ZoomOut } from "lucide-react";

let mermaidInitialized = false;

function ensureMermaidInit() {
  if (mermaidInitialized) return;
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "loose",
    theme: "base",
    flowchart: {
      curve: "basis",
      padding: 16,
      useMaxWidth: false,
    },
    themeVariables: {
      darkMode: true,
      background: "#0d1117",
      primaryColor: "#161b22",
      primaryTextColor: "#e6edf3",
      primaryBorderColor: "#58a6ff",
      secondaryColor: "#1c2128",
      secondaryTextColor: "#e6edf3",
      secondaryBorderColor: "#a371f7",
      tertiaryColor: "#21262d",
      tertiaryTextColor: "#c9d1d9",
      tertiaryBorderColor: "#3fb950",
      lineColor: "#58a6ff",
      textColor: "#e6edf3",
      mainBkg: "#161b22",
      nodeBorder: "#58a6ff",
      clusterBkg: "#12171e",
      clusterBorder: "#30363d",
      edgeLabelBackground: "#0d1117",
      fontFamily:
        '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif',
      fontSize: "13px",
    },
  });
  mermaidInitialized = true;
}

function MermaidDiagram({ code }: { code: string }) {
  const reactId = useId().replace(/:/g, "");
  const [svg, setSvg] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [zoom, setZoom] = useState<number>(1);
  const [copied, setCopied] = useState<boolean>(false);

  useEffect(() => {
    let cancelled = false;
    ensureMermaidInit();

    async function renderChart() {
      try {
        const id = `mermaid-${reactId}-${Date.now()}`;
        const { svg: rendered } = await mermaid.render(id, code.trim());
        if (!cancelled) {
          setSvg(rendered);
          setError(null);
        }
      } catch (err) {
        if (!cancelled) {
          setError(String(err));
          setSvg("");
        }
      }
    }

    void renderChart();
    return () => {
      cancelled = true;
    };
  }, [code, reactId]);

  function handleCopy() {
    void navigator.clipboard?.writeText(code);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  }

  return (
    <div className="mermaid-card">
      <div className="mermaid-toolbar">
        <span className="mermaid-badge">Mermaid Diagram</span>
        <div className="mermaid-controls">
          <button
            className="btn btn-sm"
            onClick={() => setZoom((z) => Math.max(0.4, Number((z - 0.15).toFixed(2))))}
            title="Zoom out"
          >
            <ZoomOut size={12} />
          </button>
          <span className="mono mermaid-zoom-label">
            {Math.round(zoom * 100)}%
          </span>
          <button
            className="btn btn-sm"
            onClick={() => setZoom((z) => Math.min(2.2, Number((z + 0.15).toFixed(2))))}
            title="Zoom in"
          >
            <ZoomIn size={12} />
          </button>
          <button
            className="btn btn-sm"
            onClick={() => setZoom(1)}
            title="Reset zoom"
          >
            <RotateCcw size={12} />
          </button>
          <button
            className="btn btn-sm"
            onClick={handleCopy}
            title="Copy Mermaid source"
          >
            {copied ? <Check size={12} /> : <Copy size={12} />}
            {copied ? "Copied" : "Copy"}
          </button>
        </div>
      </div>

      {error ? (
        <div className="mermaid-error">
          <div className="alert alert-error" style={{ marginBottom: 8 }}>
            Failed to render Mermaid diagram: {error}
          </div>
          <pre className="markdown-preview">{code}</pre>
        </div>
      ) : svg ? (
        <div className="mermaid-viewport">
          <div
            className="mermaid-svg-wrap"
            style={{
              transform: `scale(${zoom})`,
              transformOrigin: "top left",
            }}
            dangerouslySetInnerHTML={{ __html: svg }}
          />
        </div>
      ) : (
        <div className="mermaid-loading">Rendering diagram...</div>
      )}
    </div>
  );
}

interface MarkdownRendererProps {
  content: string;
}

export default function MarkdownRenderer({ content }: MarkdownRendererProps) {
  return (
    <div className="md-rendered">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          code({ className, children, ...props }) {
            const match = /language-(\w+)/.exec(className || "");
            const lang = match?.[1];
            const raw = String(children).replace(/\n$/, "");

            if (lang === "mermaid") {
              return <MermaidDiagram code={raw} />;
            }

            const isBlock = Boolean(match) || raw.includes("\n");
            if (isBlock) {
              return (
                <pre className="md-code-block">
                  <code className={className} {...props}>
                    {raw}
                  </code>
                </pre>
              );
            }

            return (
              <code className="md-inline-code" {...props}>
                {children}
              </code>
            );
          },
          table({ children }) {
            return (
              <div className="md-table-wrap">
                <table className="md-table">{children}</table>
              </div>
            );
          },
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
