import { ArrowLeft, ArrowRight, Crosshair, ExternalLink, X } from "lucide-react";
import type { IndexedFile } from "./types";

interface FileDetailCardProps {
  item: IndexedFile;
  focusedId: string | null;
  onClose: () => void;
  onFocusFile: (fileId: string) => void;
  onInspectFile: (fileId: string) => void;
}

export default function FileDetailCard({
  item,
  focusedId,
  onClose,
  onFocusFile,
  onInspectFile,
}: FileDetailCardProps) {
  return (
    <div className="graph-detail-card" style={{ width: 290 }}>
      <div className="graph-detail-header">
        <strong className="mono" style={{ fontSize: 12 }}>
          {item.fileName}
        </strong>
        <button className="btn btn-sm" style={{ padding: "2px 4px" }} onClick={onClose}>
          <X size={12} />
        </button>
      </div>
      <div
        className="mono"
        style={{ fontSize: 11, color: "var(--text-secondary)", marginTop: 4 }}
      >
        {item.file.rel_path}
      </div>
      <div className="graph-detail-stats">
        <span className="graph-pill">
          <ArrowLeft size={10} style={{ marginRight: 3 }} />
          {item.incomingCount} dependents
        </span>
        <span className="graph-pill">
          <ArrowRight size={10} style={{ marginRight: 3 }} />
          {item.outgoingCount} imports
        </span>
      </div>
      <div style={{ display: "flex", gap: 6, marginTop: 10 }}>
        {item.file.id !== focusedId && (
          <button
            className="btn btn-sm btn-primary"
            style={{ flex: 1 }}
            onClick={() => onFocusFile(item.file.id)}
          >
            <Crosshair size={12} />
            Focus File
          </button>
        )}
        <button
          className="btn btn-sm"
          style={{ flex: 1 }}
          onClick={() => onInspectFile(item.file.id)}
        >
          <ExternalLink size={12} />
          Inspect File
        </button>
      </div>
    </div>
  );
}
