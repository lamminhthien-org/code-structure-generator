import { GitBranch } from "lucide-react";
import type { FileNode, ImpactResult, ReferenceEdge } from "../../types";

interface InspectorTabProps {
  selectedFile: FileNode | null;
  selectedFileRefEdges: {
    outgoing: ReferenceEdge[];
    incoming: ReferenceEdge[];
  };
  impactHops: number;
  onImpactHopsChange: (hops: number) => void;
  impactResult: ImpactResult | null;
  impactLoading: boolean;
  onRunImpact: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
}

export default function InspectorTab({
  selectedFile,
  selectedFileRefEdges,
  impactHops,
  onImpactHopsChange,
  impactResult,
  impactLoading,
  onRunImpact,
  onInspectFile,
}: InspectorTabProps) {
  if (!selectedFile) {
    return (
      <div className="empty-state">
        Select a file from the left sidebar to inspect its imports, exports,
        symbols, and call edges.
      </div>
    );
  }

  return (
    <>
      <div className="section-header">
        <div>
          <h2 className="section-title mono">{selectedFile.rel_path}</h2>
          <div
            style={{
              fontSize: 12,
              color: "var(--text-secondary)",
              marginTop: 2,
            }}
          >
            {selectedFile.language} · {selectedFile.line_count} lines ·{" "}
            {selectedFile.size_bytes} bytes
          </div>
        </div>

        <div className="toolbar-inline">
          <select
            className="select"
            value={impactHops}
            onChange={(e) => onImpactHopsChange(Number(e.target.value))}
          >
            <option value={1}>1 hop</option>
            <option value={2}>2 hops</option>
            <option value={3}>3 hops</option>
          </select>
          <button
            className="btn btn-accent"
            onClick={() => onRunImpact(selectedFile.id)}
            disabled={impactLoading}
          >
            <GitBranch size={14} />
            {impactLoading ? "Analyzing..." : "Impact Analysis"}
          </button>
        </div>
      </div>

      {impactResult && impactResult.target_file_id === selectedFile.id && (
        <div className="card">
          <h3 className="card-title">
            <span>Impact Analysis ({impactResult.max_hops}-hop)</span>
            <span className="mono">
              {impactResult.upstream.length} upstream ·{" "}
              {impactResult.downstream.length} downstream
            </span>
          </h3>
          <div className="grid-2">
            <div>
              <div
                style={{
                  fontSize: 11.5,
                  color: "var(--text-secondary)",
                  marginBottom: 6,
                }}
              >
                Upstream Dependencies (this file depends on)
              </div>
              {impactResult.upstream.length === 0 ? (
                <span style={{ color: "var(--text-muted)" }}>None</span>
              ) : (
                impactResult.upstream.map((id) => (
                  <div key={id}>
                    <button
                      className="link-btn"
                      onClick={() => onInspectFile(id)}
                    >
                      {id}
                    </button>
                  </div>
                ))
              )}
            </div>
            <div>
              <div
                style={{
                  fontSize: 11.5,
                  color: "var(--text-secondary)",
                  marginBottom: 6,
                }}
              >
                Downstream Blast Radius (files depending on this)
              </div>
              {impactResult.downstream.length === 0 ? (
                <span style={{ color: "var(--text-muted)" }}>None</span>
              ) : (
                impactResult.downstream.map((id) => (
                  <div key={id}>
                    <button
                      className="link-btn"
                      onClick={() => onInspectFile(id)}
                    >
                      {id}
                    </button>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      <div className="grid-2">
        {/* Imports */}
        <div className="card">
          <h3 className="card-title">
            <span>Imports</span>
            <span className="mono">{selectedFile.imports.length}</span>
          </h3>
          {selectedFile.imports.length === 0 ? (
            <span style={{ color: "var(--text-muted)" }}>No imports</span>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Line</th>
                  <th>Target</th>
                  <th>Names</th>
                </tr>
              </thead>
              <tbody>
                {selectedFile.imports.map((imp, i) => (
                  <tr key={`${imp.raw_specifier}-${i}`}>
                    <td className="mono">L{imp.line}</td>
                    <td>
                      {imp.resolved_file_id ? (
                        <button
                          className="link-btn"
                          onClick={() => onInspectFile(imp.resolved_file_id!)}
                        >
                          {imp.resolved_file_id}
                        </button>
                      ) : (
                        <span className="code-chip">
                          {imp.external_package ?? imp.raw_specifier}
                        </span>
                      )}
                    </td>
                    <td className="mono">
                      {imp.imported_names.join(", ") || "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        {/* Exports */}
        <div className="card">
          <h3 className="card-title">
            <span>Exports</span>
            <span className="mono">{selectedFile.exports.length}</span>
          </h3>
          {selectedFile.exports.length === 0 ? (
            <span style={{ color: "var(--text-muted)" }}>No exports</span>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Line</th>
                  <th>Name</th>
                  <th>Kind</th>
                </tr>
              </thead>
              <tbody>
                {selectedFile.exports.map((exp, i) => (
                  <tr key={`${exp.name}-${i}`}>
                    <td className="mono">L{exp.line}</td>
                    <td className="mono">{exp.name}</td>
                    <td>
                      <span className="badge">{exp.kind}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>

      {/* Symbols */}
      <div className="card">
        <h3 className="card-title">
          <span>Symbols</span>
          <span className="mono">{selectedFile.symbols.length}</span>
        </h3>
        {selectedFile.symbols.length === 0 ? (
          <span style={{ color: "var(--text-muted)" }}>
            No symbols extracted
          </span>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Range</th>
                <th>Kind</th>
                <th>Vis</th>
                <th>Signature</th>
              </tr>
            </thead>
            <tbody>
              {selectedFile.symbols.map((sym) => (
                <tr key={sym.id}>
                  <td className="mono">
                    L{sym.span.start_line}-L{sym.span.end_line}
                  </td>
                  <td>
                    <span className="badge">{sym.kind}</span>
                  </td>
                  <td>
                    <span
                      className={`badge ${
                        sym.visibility === "Public" ? "badge-pub" : "badge-priv"
                      }`}
                    >
                      {sym.visibility}
                    </span>
                  </td>
                  <td className="mono">{sym.signature}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Call / Reference Edges */}
      <div className="grid-2">
        <div className="card">
          <h3 className="card-title">
            <span>Outgoing References</span>
            <span className="mono">{selectedFileRefEdges.outgoing.length}</span>
          </h3>
          {selectedFileRefEdges.outgoing.length === 0 ? (
            <span style={{ color: "var(--text-muted)" }}>None</span>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Line</th>
                  <th>Target Symbol</th>
                  <th>Target File</th>
                </tr>
              </thead>
              <tbody>
                {selectedFileRefEdges.outgoing.map((e, i) => (
                  <tr key={i}>
                    <td className="mono">L{e.line}</td>
                    <td className="mono">
                      {e.to_symbol_name}
                      {e.is_call ? "()" : ""}
                    </td>
                    <td>
                      <button
                        className="link-btn"
                        onClick={() => onInspectFile(e.to_file_id)}
                      >
                        {e.to_file_id}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        <div className="card">
          <h3 className="card-title">
            <span>Incoming Callers</span>
            <span className="mono">{selectedFileRefEdges.incoming.length}</span>
          </h3>
          {selectedFileRefEdges.incoming.length === 0 ? (
            <span style={{ color: "var(--text-muted)" }}>None</span>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>From File</th>
                  <th>Caller</th>
                  <th>Target</th>
                </tr>
              </thead>
              <tbody>
                {selectedFileRefEdges.incoming.map((e, i) => (
                  <tr key={i}>
                    <td>
                      <button
                        className="link-btn"
                        onClick={() => onInspectFile(e.from_file_id)}
                      >
                        {e.from_file_id}
                      </button>
                    </td>
                    <td className="mono">{e.from_symbol_id}</td>
                    <td className="mono">{e.to_symbol_name}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </>
  );
}
