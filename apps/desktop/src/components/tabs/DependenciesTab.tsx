import { AlertTriangle } from "lucide-react";
import type { ProjectMap } from "../../types";

interface DependenciesTabProps {
  projectMap: ProjectMap;
  onInspectFile: (fileId: string) => void;
}

export default function DependenciesTab({
  projectMap,
  onInspectFile,
}: DependenciesTabProps) {
  return (
    <>
      {projectMap.metrics.cycles.length > 0 && (
        <div className="alert alert-error">
          <AlertTriangle size={16} />
          <div>
            <strong>
              {projectMap.metrics.cycles.length} Circular Dependency Cycle(s)
              Detected:
            </strong>
            {projectMap.metrics.cycles.map((cycle, idx) => (
              <div key={idx} className="mono" style={{ marginTop: 4 }}>
                {cycle.join(" → ")} → {cycle[0]}
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="grid-2">
        <div className="card">
          <h3 className="card-title">
            <span>Top High-Impact Hubs</span>
            <span className="mono">
              {Math.min(15, projectMap.metrics.top_hubs.length)}
            </span>
          </h3>
          <table className="data-table">
            <thead>
              <tr>
                <th>File</th>
                <th>In</th>
                <th>Out</th>
              </tr>
            </thead>
            <tbody>
              {projectMap.metrics.top_hubs.slice(0, 15).map((hub) => (
                <tr key={hub.file_id}>
                  <td>
                    <button
                      className="link-btn"
                      onClick={() => onInspectFile(hub.file_id)}
                    >
                      {hub.file_id}
                    </button>
                  </td>
                  <td className="mono">{hub.in_degree}</td>
                  <td className="mono">{hub.out_degree}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="card">
          <h3 className="card-title">
            <span>Entry Points</span>
            <span className="mono">
              {projectMap.metrics.entry_points.length}
            </span>
          </h3>
          {projectMap.metrics.entry_points.length === 0 ? (
            <span style={{ color: "var(--text-muted)" }}>
              No entry points detected
            </span>
          ) : (
            projectMap.metrics.entry_points.map((ep) => (
              <div key={ep} style={{ padding: "3px 0" }}>
                <button className="link-btn" onClick={() => onInspectFile(ep)}>
                  {ep}
                </button>
              </div>
            ))
          )}
        </div>
      </div>

      <div className="card">
        <h3 className="card-title">
          <span>File Dependency Edges</span>
          <span className="mono">{projectMap.file_edges.length}</span>
        </h3>
        <table className="data-table">
          <thead>
            <tr>
              <th>From</th>
              <th>To</th>
              <th>Imported Names</th>
            </tr>
          </thead>
          <tbody>
            {projectMap.file_edges.slice(0, 200).map((edge, i) => (
              <tr key={i}>
                <td>
                  <button
                    className="link-btn"
                    onClick={() => onInspectFile(edge.from_file_id)}
                  >
                    {edge.from_file_id}
                  </button>
                </td>
                <td>
                  <button
                    className="link-btn"
                    onClick={() => onInspectFile(edge.to_file_id)}
                  >
                    {edge.to_file_id}
                  </button>
                </td>
                <td className="mono">
                  {edge.imported_names.join(", ") || edge.specifier}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
