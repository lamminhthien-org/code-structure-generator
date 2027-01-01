import {
  AlertTriangle,
  Check,
  Copy,
  FolderOpen,
  Layers,
  Play,
  Terminal,
} from "lucide-react";
import type { ProjectMap, SkillInstallResult } from "../types";

interface AppHeaderProps {
  inTauri: boolean;
  rootPath: string;
  onRootPathChange: (value: string) => void;
  onBrowse: () => void;
  onScan: () => void;
  scanning: boolean;
  projectMap: ProjectMap | null;
  analysisDir: string | null;
  copiedPath: boolean;
  onCopyAnalysisPath: () => void;
  skillStatus: SkillInstallResult | null;
  installingSkill: boolean;
  onInstallAiSkill: () => void;
}

export default function AppHeader({
  inTauri,
  rootPath,
  onRootPathChange,
  onBrowse,
  onScan,
  scanning,
  projectMap,
  analysisDir,
  copiedPath,
  onCopyAnalysisPath,
  skillStatus,
  installingSkill,
  onInstallAiSkill,
}: AppHeaderProps) {
  return (
    <>
      {!inTauri && (
        <div className="demo-banner">
          <AlertTriangle size={14} />
          <span>
            Browser Preview Mode — Tauri native runtime not detected. Showing
            sample workspace data; run via <code>tauri dev</code> to scan local
            projects and export files.
          </span>
        </div>
      )}

      <header className="topbar">
        <div className="brand">
          <Layers size={18} className="brand-icon" />
          <span>CSG</span>
        </div>

        <div className="path-group">
          <input
            className="input"
            type="text"
            placeholder="/path/to/repository"
            value={rootPath}
            onChange={(e) => onRootPathChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") onScan();
            }}
          />
          <button
            className="btn"
            onClick={onBrowse}
            disabled={!inTauri}
            title={
              inTauri
                ? "Browse for project folder"
                : "Folder dialog requires Tauri desktop runtime"
            }
          >
            <FolderOpen size={14} />
            Browse
          </button>
          <button
            className="btn btn-primary"
            onClick={onScan}
            disabled={scanning}
          >
            <Play size={14} />
            {scanning ? "Scanning..." : "Scan Project"}
          </button>
        </div>

        {projectMap && (
          <div className="stats-row">
            <span className="stat-pill">
              Files <strong>{projectMap.metrics.total_files}</strong>
            </span>
            <span className="stat-pill">
              Symbols <strong>{projectMap.metrics.total_symbols}</strong>
            </span>
            <span className="stat-pill">
              Edges <strong>{projectMap.metrics.total_edges}</strong>
            </span>
            <span
              className={`stat-pill ${
                projectMap.metrics.cycles.length > 0 ? "warn" : ""
              }`}
            >
              Cycles <strong>{projectMap.metrics.cycles.length}</strong>
            </span>
          </div>
        )}
      </header>

      {(analysisDir || skillStatus) && (
        <div className="analysis-bar">
          {analysisDir && (
            <div className="analysis-path-group">
              <span className="analysis-label">AI Context Folder:</span>
              <code className="analysis-path" title={analysisDir}>
                {analysisDir}
              </code>
              <button
                className="btn btn-sm"
                onClick={onCopyAnalysisPath}
                title="Copy analysis folder path for AI agents"
              >
                {copiedPath ? <Check size={13} /> : <Copy size={13} />}
                {copiedPath ? "Copied!" : "Copy Path"}
              </button>
            </div>
          )}

          <div className="analysis-skill-group">
            <button
              className={`btn btn-sm ${
                skillStatus?.is_installed ? "btn-success-subtle" : ""
              }`}
              onClick={onInstallAiSkill}
              disabled={installingSkill}
              title="Install /code-structure skill into ~/.agents/skills and ~/.claude/skills for any AI agent CLI"
            >
              <Terminal size={13} />
              {installingSkill
                ? "Installing..."
                : skillStatus?.is_installed
                ? "AI Skill Installed (/code-structure)"
                : "Register AI Skill (/code-structure)"}
            </button>
          </div>
        </div>
      )}
    </>
  );
}
