import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  BookOpen,
  Check,
  ClipboardList,
  Code2,
  Copy,
  Download,
  Eye,
  FileCode2,
  FolderOpen,
  GitBranch,
  Layers,
  Network,
  Play,
  Search,
  Share2,
  Sparkles,
  Terminal,
} from "lucide-react";
import DependencyGraph from "./components/DependencyGraph";
import MarkdownRenderer from "./components/MarkdownRenderer";
import {
  exportArchitectureDocs,
  exportBusinessRules,
  exportKnowledgePack,
  getAiSkillStatus,
  getImpact,
  installAiSkill,
  isTauriRuntime,
  pickFolder,
  pickSaveFile,
  previewArchitectureDocs,
  previewBusinessRules,
  previewFocusedContext,
  previewKnowledgeIndex,
  saveProjectAnalysis,
  scanProject,
} from "./tauriApi";
import type {
  FileNode,
  ImpactResult,
  Language,
  ProjectMap,
  SkillInstallResult,
} from "./types";

type ActiveTab =
  | "graph"
  | "inspector"
  | "dependencies"
  | "rules"
  | "knowledge"
  | "architecture";

function languageBadge(lang: Language): { label: string; cls: string } {
  switch (lang) {
    case "TypeScript":
      return { label: "TS", cls: "lang-ts" };
    case "Tsx":
      return { label: "TSX", cls: "lang-tsx" };
    case "JavaScript":
      return { label: "JS", cls: "lang-js" };
    case "Jsx":
      return { label: "JSX", cls: "lang-js" };
    case "Rust":
      return { label: "RS", cls: "lang-rs" };
  }
}

export default function App() {
  const inTauri = isTauriRuntime();

  const [rootPath, setRootPath] = useState<string>("");
  const [projectMap, setProjectMap] = useState<ProjectMap | null>(null);
  const [selectedFileId, setSelectedFileId] = useState<string | null>(null);
  const [fileFilter, setFileFilter] = useState<string>("");
  const [activeTab, setActiveTab] = useState<ActiveTab>("graph");

  const [scanning, setScanning] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  // Auto-saved analysis folder & AI Skill state
  const [analysisDir, setAnalysisDir] = useState<string | null>(null);
  const [copiedPath, setCopiedPath] = useState(false);
  const [skillStatus, setSkillStatus] = useState<SkillInstallResult | null>(null);
  const [installingSkill, setInstallingSkill] = useState(false);

  // Impact Analysis state
  const [impactHops, setImpactHops] = useState<number>(2);
  const [impactResult, setImpactResult] = useState<ImpactResult | null>(null);
  const [impactLoading, setImpactLoading] = useState(false);

  // Knowledge Pack & Focused Context state
  const [knowledgeIndexMd, setKnowledgeIndexMd] = useState<string>("");
  const [focusTarget, setFocusTarget] = useState<string>("");
  const [focusHops, setFocusHops] = useState<number>(1);
  const [focusedContextMd, setFocusedContextMd] = useState<string>("");

  // Architecture Docs state
  const [archDocsMd, setArchDocsMd] = useState<string>("");
  const [archViewMode, setArchViewMode] = useState<"preview" | "raw">("preview");
  const [knowledgeViewMode, setKnowledgeViewMode] = useState<"preview" | "raw">("preview");

  // Business Rules state
  const [businessRulesMd, setBusinessRulesMd] = useState<string>("");
  const [rulesViewMode, setRulesViewMode] = useState<"interactive" | "preview" | "raw">("interactive");
  const [rulesFilter, setRulesFilter] = useState<string>("");
  const [rulesVisibleCount, setRulesVisibleCount] = useState<number>(200);
  const [copiedRulesMd, setCopiedRulesMd] = useState(false);

  // Load demo data automatically when opened in a plain browser, and check AI skill status
  useEffect(() => {
    void getAiSkillStatus()
      .then(setSkillStatus)
      .catch(() => {});
    if (!inTauri && !projectMap) {
      void handleScan("/demo/workspace");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filteredFiles = useMemo(() => {
    if (!projectMap) return [];
    const q = fileFilter.trim().toLowerCase();
    if (!q) return projectMap.files;
    return projectMap.files.filter((f) =>
      f.rel_path.toLowerCase().includes(q)
    );
  }, [projectMap, fileFilter]);

  const selectedFile: FileNode | null = useMemo(() => {
    if (!projectMap || !selectedFileId) return null;
    return projectMap.files.find((f) => f.id === selectedFileId) ?? null;
  }, [projectMap, selectedFileId]);

  const selectedFileRefEdges = useMemo(() => {
    if (!projectMap || !selectedFile) return { outgoing: [], incoming: [] };
    return {
      outgoing: projectMap.symbol_edges.filter(
        (e) => e.from_file_id === selectedFile.id
      ),
      incoming: projectMap.symbol_edges.filter(
        (e) => e.to_file_id === selectedFile.id
      ),
    };
  }, [projectMap, selectedFile]);

  async function handleBrowse() {
    setErrorMsg(null);
    const chosen = await pickFolder("Select Project Directory");
    if (chosen) {
      setRootPath(chosen);
    }
  }

  async function handleScan(overridePath?: string) {
    const targetPath = (overridePath ?? rootPath).trim();
    if (!targetPath) {
      setErrorMsg("Enter or browse for a project directory first.");
      return;
    }
    setScanning(true);
    setErrorMsg(null);
    setStatusMsg(null);
    setImpactResult(null);
    setFocusedContextMd("");

    try {
      const map = await scanProject(targetPath);
      setRootPath(map.root_path);
      setProjectMap(map);
      const firstId = map.files[0]?.id ?? null;
      setSelectedFileId(firstId);
      if (firstId) {
        setFocusTarget(firstId);
      }

      const [idxMd, archMd, rulesMd, saved] = await Promise.all([
        previewKnowledgeIndex(map),
        previewArchitectureDocs(map),
        previewBusinessRules(map),
        saveProjectAnalysis(map),
      ]);
      setKnowledgeIndexMd(idxMd);
      setArchDocsMd(archMd);
      setBusinessRulesMd(rulesMd);
      setAnalysisDir(saved.analysis_dir);
      setCopiedPath(false);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setScanning(false);
    }
  }

  async function handleCopyAnalysisPath() {
    if (!analysisDir) return;
    try {
      await navigator.clipboard.writeText(analysisDir);
      setCopiedPath(true);
      setTimeout(() => setCopiedPath(false), 2000);
    } catch (err) {
      setErrorMsg(`Failed to copy path: ${String(err)}`);
    }
  }

  async function handleInstallAiSkill() {
    setInstallingSkill(true);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const res = await installAiSkill();
      setSkillStatus(res);
      setStatusMsg(
        `Registered AI skill ${res.slash_command} in ${res.installed_paths.join(", ")}.`
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setInstallingSkill(false);
    }
  }

  async function handleRunImpact(fileId: string) {
    if (!projectMap) return;
    setImpactLoading(true);
    setErrorMsg(null);
    try {
      const res = await getImpact(projectMap, fileId, impactHops);
      setImpactResult(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setImpactLoading(false);
    }
  }

  async function handleGenerateFocusedContext() {
    if (!projectMap || !focusTarget.trim()) return;
    setErrorMsg(null);
    try {
      const md = await previewFocusedContext(
        projectMap,
        focusTarget.trim(),
        focusHops
      );
      setFocusedContextMd(md);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  async function handleExportKnowledgePack() {
    if (!projectMap) return;
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const outDir = await pickFolder("Choose Output Directory for Knowledge Pack");
      if (!outDir) return;
      const manifest = await exportKnowledgePack(projectMap, outDir);
      setStatusMsg(
        `Exported Knowledge Pack to ${manifest.out_dir} (${manifest.module_docs.length} module docs, ${manifest.total_files} files).`
      );
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  async function handleExportArchitectureDocs() {
    if (!projectMap) return;
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const outPath = await pickSaveFile(
        "ARCHITECTURE.md",
        "Export ARCHITECTURE.md"
      );
      if (!outPath) return;
      await exportArchitectureDocs(projectMap, outPath);
      setStatusMsg(`Exported Architecture Docs to ${outPath}.`);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  async function handleExportBusinessRules() {
    if (!projectMap) return;
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const outPath = await pickSaveFile(
        "BUSINESS_RULES.md",
        "Export BUSINESS_RULES.md"
      );
      if (!outPath) return;
      await exportBusinessRules(projectMap, outPath);
      setStatusMsg(`Exported Business Rules to ${outPath}.`);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }

  async function handleCopyBusinessRulesMd() {
    if (!businessRulesMd) return;
    try {
      await navigator.clipboard.writeText(businessRulesMd);
      setCopiedRulesMd(true);
      setTimeout(() => setCopiedRulesMd(false), 2000);
    } catch (err) {
      setErrorMsg(`Failed to copy markdown: ${String(err)}`);
    }
  }

  const fileIdSet = useMemo(() => {
    return new Set(projectMap?.files.map((f) => f.id) ?? []);
  }, [projectMap]);

  const filteredBusinessRules = useMemo(() => {
    if (!projectMap) return [];
    const q = rulesFilter.trim().toLowerCase();
    const list = projectMap.business_rules ?? [];
    if (!q) return list;
    return list.filter(
      (r) =>
        r.name.toLowerCase().includes(q) ||
        r.file_id.toLowerCase().includes(q) ||
        r.suite.some((s) => s.toLowerCase().includes(q)) ||
        r.exercised_symbols.some((sym) => sym.toLowerCase().includes(q))
    );
  }, [projectMap, rulesFilter]);

  function selectFileAndInspect(fileId: string) {
    setSelectedFileId(fileId);
    setImpactResult(null);
    setActiveTab("inspector");
  }

  return (
    <div className="app-shell">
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

      {/* Top Bar */}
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
            onChange={(e) => setRootPath(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleScan();
            }}
          />
          <button
            className="btn"
            onClick={() => void handleBrowse()}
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
            onClick={() => void handleScan()}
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
                onClick={() => void handleCopyAnalysisPath()}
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
              onClick={() => void handleInstallAiSkill()}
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

      <div className="workspace">
        {/* Left Sidebar */}
        <aside className="sidebar">
          <div className="sidebar-header">
            <div style={{ position: "relative" }}>
              <Search
                size={13}
                style={{
                  position: "absolute",
                  left: 9,
                  top: 9,
                  color: "var(--text-muted)",
                }}
              />
              <input
                className="input"
                style={{ paddingLeft: 28 }}
                placeholder="Filter files..."
                value={fileFilter}
                onChange={(e) => setFileFilter(e.target.value)}
              />
            </div>
            <div className="sidebar-count">
              <span>Files</span>
              <span className="mono">
                {filteredFiles.length}
                {projectMap ? ` / ${projectMap.files.length}` : ""}
              </span>
            </div>
          </div>

          <div className="file-list">
            {filteredFiles.map((file) => {
              const badge = languageBadge(file.language);
              return (
                <button
                  key={file.id}
                  className={`file-item ${
                    selectedFileId === file.id ? "active" : ""
                  }`}
                  onClick={() => {
                    setSelectedFileId(file.id);
                    setImpactResult(null);
                  }}
                  title={file.rel_path}
                >
                  <span className={`lang-badge ${badge.cls}`}>
                    {badge.label}
                  </span>
                  <span className="file-path">{file.rel_path}</span>
                  <span className="export-count" title="Exports">
                    {file.exports.length} exp
                  </span>
                </button>
              );
            })}
            {!projectMap && (
              <div className="empty-state" style={{ padding: "24px 12px" }}>
                Scan a project to browse files.
              </div>
            )}
          </div>
        </aside>

        {/* Main View */}
        <main className="main-panel">
          <nav className="tabs">
            <button
              className={`tab-btn ${activeTab === "graph" ? "active" : ""}`}
              onClick={() => setActiveTab("graph")}
            >
              <Share2 size={14} />
              Dependency Graph
            </button>
            <button
              className={`tab-btn ${activeTab === "inspector" ? "active" : ""}`}
              onClick={() => setActiveTab("inspector")}
            >
              <FileCode2 size={14} />
              Inspector
            </button>
            <button
              className={`tab-btn ${
                activeTab === "dependencies" ? "active" : ""
              }`}
              onClick={() => setActiveTab("dependencies")}
            >
              <Network size={14} />
              Dependencies &amp; Hubs
            </button>
            <button
              className={`tab-btn ${activeTab === "rules" ? "active" : ""}`}
              onClick={() => setActiveTab("rules")}
            >
              <ClipboardList size={14} />
              Business Rules
              {projectMap && (projectMap.business_rules?.length ?? 0) > 0 && (
                <span className="pill" style={{ marginLeft: 4 }}>
                  {projectMap.business_rules.length}
                </span>
              )}
            </button>
            <button
              className={`tab-btn ${activeTab === "knowledge" ? "active" : ""}`}
              onClick={() => setActiveTab("knowledge")}
            >
              <Sparkles size={14} />
              AI Knowledge Pack
            </button>
            <button
              className={`tab-btn ${
                activeTab === "architecture" ? "active" : ""
              }`}
              onClick={() => setActiveTab("architecture")}
            >
              <BookOpen size={14} />
              Architecture Docs
            </button>
          </nav>

          <div className={`tab-content ${activeTab === "graph" ? "tab-content-graph" : ""}`}>
            {errorMsg && <div className="alert alert-error">{errorMsg}</div>}
            {statusMsg && (
              <div className="alert alert-success">{statusMsg}</div>
            )}

            {!projectMap ? (
              <div className="empty-state">
                <Layers
                  size={36}
                  style={{ color: "var(--text-muted)", marginBottom: 12 }}
                />
                <div>
                  Enter a repository path and click <strong>Scan Project</strong>{" "}
                  to analyze its structure.
                </div>
              </div>
            ) : (
              <>
                {/* TAB 0: DEPENDENCY GRAPH */}
                {activeTab === "graph" && (
                  <DependencyGraph
                    projectMap={projectMap}
                    onInspectFile={selectFileAndInspect}
                  />
                )}

                {/* TAB 1: INSPECTOR */}
                {activeTab === "inspector" && (
                  <>
                    {!selectedFile ? (
                      <div className="empty-state">
                        Select a file from the left sidebar to inspect its
                        imports, exports, symbols, and call edges.
                      </div>
                    ) : (
                      <>
                        <div className="section-header">
                          <div>
                            <h2 className="section-title mono">
                              {selectedFile.rel_path}
                            </h2>
                            <div
                              style={{
                                fontSize: 12,
                                color: "var(--text-secondary)",
                                marginTop: 2,
                              }}
                            >
                              {selectedFile.language} · {selectedFile.line_count}{" "}
                              lines · {selectedFile.size_bytes} bytes
                            </div>
                          </div>

                          <div className="toolbar-inline">
                            <select
                              className="select"
                              value={impactHops}
                              onChange={(e) =>
                                setImpactHops(Number(e.target.value))
                              }
                            >
                              <option value={1}>1 hop</option>
                              <option value={2}>2 hops</option>
                              <option value={3}>3 hops</option>
                            </select>
                            <button
                              className="btn btn-accent"
                              onClick={() =>
                                void handleRunImpact(selectedFile.id)
                              }
                              disabled={impactLoading}
                            >
                              <GitBranch size={14} />
                              {impactLoading
                                ? "Analyzing..."
                                : "Impact Analysis"}
                            </button>
                          </div>
                        </div>

                        {impactResult &&
                          impactResult.target_file_id === selectedFile.id && (
                            <div className="card">
                              <h3 className="card-title">
                                <span>
                                  Impact Analysis ({impactResult.max_hops}-hop)
                                </span>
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
                                    <span style={{ color: "var(--text-muted)" }}>
                                      None
                                    </span>
                                  ) : (
                                    impactResult.upstream.map((id) => (
                                      <div key={id}>
                                        <button
                                          className="link-btn"
                                          onClick={() =>
                                            selectFileAndInspect(id)
                                          }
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
                                    Downstream Blast Radius (files depending on
                                    this)
                                  </div>
                                  {impactResult.downstream.length === 0 ? (
                                    <span style={{ color: "var(--text-muted)" }}>
                                      None
                                    </span>
                                  ) : (
                                    impactResult.downstream.map((id) => (
                                      <div key={id}>
                                        <button
                                          className="link-btn"
                                          onClick={() =>
                                            selectFileAndInspect(id)
                                          }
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
                              <span className="mono">
                                {selectedFile.imports.length}
                              </span>
                            </h3>
                            {selectedFile.imports.length === 0 ? (
                              <span style={{ color: "var(--text-muted)" }}>
                                No imports
                              </span>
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
                                            onClick={() =>
                                              selectFileAndInspect(
                                                imp.resolved_file_id!
                                              )
                                            }
                                          >
                                            {imp.resolved_file_id}
                                          </button>
                                        ) : (
                                          <span className="code-chip">
                                            {imp.external_package ??
                                              imp.raw_specifier}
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
                              <span className="mono">
                                {selectedFile.exports.length}
                              </span>
                            </h3>
                            {selectedFile.exports.length === 0 ? (
                              <span style={{ color: "var(--text-muted)" }}>
                                No exports
                              </span>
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
                                        <span className="badge">
                                          {exp.kind}
                                        </span>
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
                            <span className="mono">
                              {selectedFile.symbols.length}
                            </span>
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
                                      L{sym.span.start_line}-L
                                      {sym.span.end_line}
                                    </td>
                                    <td>
                                      <span className="badge">{sym.kind}</span>
                                    </td>
                                    <td>
                                      <span
                                        className={`badge ${
                                          sym.visibility === "Public"
                                            ? "badge-pub"
                                            : "badge-priv"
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
                              <span className="mono">
                                {selectedFileRefEdges.outgoing.length}
                              </span>
                            </h3>
                            {selectedFileRefEdges.outgoing.length === 0 ? (
                              <span style={{ color: "var(--text-muted)" }}>
                                None
                              </span>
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
                                          onClick={() =>
                                            selectFileAndInspect(e.to_file_id)
                                          }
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
                              <span className="mono">
                                {selectedFileRefEdges.incoming.length}
                              </span>
                            </h3>
                            {selectedFileRefEdges.incoming.length === 0 ? (
                              <span style={{ color: "var(--text-muted)" }}>
                                None
                              </span>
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
                                          onClick={() =>
                                            selectFileAndInspect(e.from_file_id)
                                          }
                                        >
                                          {e.from_file_id}
                                        </button>
                                      </td>
                                      <td className="mono">
                                        {e.from_symbol_id}
                                      </td>
                                      <td className="mono">
                                        {e.to_symbol_name}
                                      </td>
                                    </tr>
                                  ))}
                                </tbody>
                              </table>
                            )}
                          </div>
                        </div>
                      </>
                    )}
                  </>
                )}

                {/* TAB 2: DEPENDENCIES & HUBS */}
                {activeTab === "dependencies" && (
                  <>
                    {projectMap.metrics.cycles.length > 0 && (
                      <div className="alert alert-error">
                        <AlertTriangle size={16} />
                        <div>
                          <strong>
                            {projectMap.metrics.cycles.length} Circular
                            Dependency Cycle(s) Detected:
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
                            {projectMap.metrics.top_hubs
                              .slice(0, 15)
                              .map((hub) => (
                                <tr key={hub.file_id}>
                                  <td>
                                    <button
                                      className="link-btn"
                                      onClick={() =>
                                        selectFileAndInspect(hub.file_id)
                                      }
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
                              <button
                                className="link-btn"
                                onClick={() => selectFileAndInspect(ep)}
                              >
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
                        <span className="mono">
                          {projectMap.file_edges.length}
                        </span>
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
                                  onClick={() =>
                                    selectFileAndInspect(edge.from_file_id)
                                  }
                                >
                                  {edge.from_file_id}
                                </button>
                              </td>
                              <td>
                                <button
                                  className="link-btn"
                                  onClick={() =>
                                    selectFileAndInspect(edge.to_file_id)
                                  }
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
                )}

                {/* TAB 3: AI KNOWLEDGE PACK */}
                {activeTab === "knowledge" && (
                  <>
                    <div className="section-header">
                      <h2 className="section-title">
                        <Sparkles size={16} />
                        AI Knowledge Pack
                      </h2>
                      <button
                        className="btn btn-primary"
                        onClick={() => void handleExportKnowledgePack()}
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
                          onChange={(e) => setFocusTarget(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter")
                              void handleGenerateFocusedContext();
                          }}
                        />
                        <select
                          className="select"
                          value={focusHops}
                          onChange={(e) => setFocusHops(Number(e.target.value))}
                        >
                          <option value={1}>1 hop</option>
                          <option value={2}>2 hops</option>
                          <option value={3}>3 hops</option>
                        </select>
                        <button
                          className="btn btn-accent"
                          onClick={() => void handleGenerateFocusedContext()}
                        >
                          Generate Context
                        </button>
                      </div>
                      {focusedContextMd && (
                        <pre className="markdown-preview">
                          {focusedContextMd}
                        </pre>
                      )}
                    </div>

                    <div className="card">
                      <h3 className="card-title">
                        <span>INDEX.md Preview</span>
                        <div className="segmented-toggle">
                          <button
                            className={`seg-btn ${knowledgeViewMode === "preview" ? "active" : ""}`}
                            onClick={() => setKnowledgeViewMode("preview")}
                          >
                            <Eye size={12} />
                            Preview
                          </button>
                          <button
                            className={`seg-btn ${knowledgeViewMode === "raw" ? "active" : ""}`}
                            onClick={() => setKnowledgeViewMode("raw")}
                          >
                            <Code2 size={12} />
                            Raw
                          </button>
                        </div>
                      </h3>
                      {knowledgeViewMode === "preview" ? (
                        <MarkdownRenderer content={knowledgeIndexMd} />
                      ) : (
                        <pre className="markdown-preview">
                          {knowledgeIndexMd}
                        </pre>
                      )}
                    </div>
                  </>
                )}

                {/* TAB 3: BUSINESS RULES */}
                {activeTab === "rules" && (
                  <>
                    <div className="section-header">
                      <h2 className="section-title">
                        <ClipboardList size={16} />
                        Business Rules &amp; Test Scenarios (
                        {projectMap.business_rules?.length ?? 0})
                      </h2>
                      <div className="toolbar-inline">
                        <div className="segmented-toggle">
                          <button
                            className={`seg-btn ${rulesViewMode === "interactive" ? "active" : ""}`}
                            onClick={() => setRulesViewMode("interactive")}
                          >
                            <ClipboardList size={13} />
                            Explorer
                          </button>
                          <button
                            className={`seg-btn ${rulesViewMode === "preview" ? "active" : ""}`}
                            onClick={() => setRulesViewMode("preview")}
                          >
                            <Eye size={13} />
                            Preview
                          </button>
                          <button
                            className={`seg-btn ${rulesViewMode === "raw" ? "active" : ""}`}
                            onClick={() => setRulesViewMode("raw")}
                          >
                            <Code2 size={13} />
                            Raw MD
                          </button>
                        </div>
                        <button
                          className="btn"
                          onClick={() => void handleCopyBusinessRulesMd()}
                          disabled={!businessRulesMd}
                        >
                          {copiedRulesMd ? <Check size={14} /> : <Copy size={14} />}
                          {copiedRulesMd ? "Copied" : "Copy MD"}
                        </button>
                        <button
                          className="btn btn-primary"
                          onClick={() => void handleExportBusinessRules()}
                          disabled={!inTauri}
                        >
                          <Download size={14} />
                          Export BUSINESS_RULES.md
                        </button>
                      </div>
                    </div>

                    {rulesViewMode === "interactive" ? (
                      <div className="card">
                        <div className="toolbar-inline" style={{ marginBottom: 12 }}>
                          <div className="search-box" style={{ flex: 1 }}>
                            <Search size={13} className="search-icon" />
                            <input
                              className="input"
                              type="text"
                              placeholder="Filter by rule name, suite, test file, or exercised symbol..."
                              value={rulesFilter}
                              onChange={(e) => {
                                setRulesFilter(e.target.value);
                                setRulesVisibleCount(200);
                              }}
                            />
                          </div>
                          <span className="muted" style={{ fontSize: 12 }}>
                            Showing {filteredBusinessRules.length} of{" "}
                            {projectMap.business_rules?.length ?? 0}
                          </span>
                        </div>

                        {filteredBusinessRules.length === 0 ? (
                          <div className="empty-state" style={{ padding: "28px 12px" }}>
                            {(projectMap.business_rules?.length ?? 0) === 0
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
                                {filteredBusinessRules
                                  .slice(0, rulesVisibleCount)
                                  .map((rule) => (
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
                                          onClick={() => selectFileAndInspect(rule.file_id)}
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
                            {filteredBusinessRules.length > rulesVisibleCount && (
                              <div style={{ padding: "12px 0", textAlign: "center" }}>
                                <button
                                  className="btn"
                                  onClick={() =>
                                    setRulesVisibleCount((c) => c + 200)
                                  }
                                >
                                  Show 200 more ({rulesVisibleCount} /{" "}
                                  {filteredBusinessRules.length})
                                </button>
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    ) : (
                      <div className="card">
                        {rulesViewMode === "preview" ? (
                          <MarkdownRenderer content={businessRulesMd} />
                        ) : (
                          <pre className="markdown-preview">{businessRulesMd}</pre>
                        )}
                      </div>
                    )}
                  </>
                )}

                {/* TAB 4: ARCHITECTURE DOCS */}
                {activeTab === "architecture" && (
                  <>
                    <div className="section-header">
                      <h2 className="section-title">
                        <BookOpen size={16} />
                        Architecture Docs (ARCHITECTURE.md)
                      </h2>
                      <div className="toolbar-inline">
                        <div className="segmented-toggle">
                          <button
                            className={`seg-btn ${archViewMode === "preview" ? "active" : ""}`}
                            onClick={() => setArchViewMode("preview")}
                          >
                            <Eye size={13} />
                            Preview
                          </button>
                          <button
                            className={`seg-btn ${archViewMode === "raw" ? "active" : ""}`}
                            onClick={() => setArchViewMode("raw")}
                          >
                            <Code2 size={13} />
                            Raw Markdown
                          </button>
                        </div>
                        <button
                          className="btn btn-primary"
                          onClick={() => void handleExportArchitectureDocs()}
                          disabled={!inTauri}
                        >
                          <Download size={14} />
                          Export ARCHITECTURE.md
                        </button>
                      </div>
                    </div>
                    <div className="card">
                      {archViewMode === "preview" ? (
                        <MarkdownRenderer content={archDocsMd} />
                      ) : (
                        <pre className="markdown-preview">{archDocsMd}</pre>
                      )}
                    </div>
                  </>
                )}
              </>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
