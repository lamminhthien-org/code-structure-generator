import { useEffect, useMemo, useState } from "react";
import { Layers } from "lucide-react";
import AppHeader from "./components/AppHeader";
import AppTabBar, { type ActiveTab } from "./components/AppTabBar";
import DependencyGraph from "./components/DependencyGraph";
import FileTreeSidebar from "./components/FileTreeSidebar";
import ArchitectureDocsTab from "./components/tabs/ArchitectureDocsTab";
import BusinessRulesTab from "./components/tabs/BusinessRulesTab";
import DependenciesTab from "./components/tabs/DependenciesTab";
import InspectorTab from "./components/tabs/InspectorTab";
import KnowledgePackTab from "./components/tabs/KnowledgePackTab";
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
  ProjectMap,
  SkillInstallResult,
} from "./types";

export default function App() {
  const inTauri = isTauriRuntime();

  const [rootPath, setRootPath] = useState<string>("");
  const [projectMap, setProjectMap] = useState<ProjectMap | null>(null);
  const [selectedFileId, setSelectedFileId] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<ActiveTab>("graph");

  const [scanning, setScanning] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const [analysisDir, setAnalysisDir] = useState<string | null>(null);
  const [copiedPath, setCopiedPath] = useState(false);
  const [skillStatus, setSkillStatus] = useState<SkillInstallResult | null>(null);
  const [installingSkill, setInstallingSkill] = useState(false);

  const [impactHops, setImpactHops] = useState<number>(2);
  const [impactResult, setImpactResult] = useState<ImpactResult | null>(null);
  const [impactLoading, setImpactLoading] = useState(false);

  const [knowledgeIndexMd, setKnowledgeIndexMd] = useState<string>("");
  const [focusTarget, setFocusTarget] = useState<string>("");
  const [focusHops, setFocusHops] = useState<number>(1);
  const [focusedContextMd, setFocusedContextMd] = useState<string>("");

  const [archDocsMd, setArchDocsMd] = useState<string>("");
  const [archViewMode, setArchViewMode] = useState<"preview" | "raw">("preview");
  const [knowledgeViewMode, setKnowledgeViewMode] = useState<"preview" | "raw">("preview");

  const [businessRulesMd, setBusinessRulesMd] = useState<string>("");
  const [rulesViewMode, setRulesViewMode] = useState<"interactive" | "preview" | "raw">("interactive");
  const [rulesFilter, setRulesFilter] = useState<string>("");
  const [rulesVisibleCount, setRulesVisibleCount] = useState<number>(200);
  const [copiedRulesMd, setCopiedRulesMd] = useState(false);

  useEffect(() => {
    void getAiSkillStatus()
      .then(setSkillStatus)
      .catch(() => {});
    if (!inTauri && !projectMap) {
      void handleScan("/demo/workspace");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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

  async function handleBrowse() {
    setErrorMsg(null);
    const chosen = await pickFolder("Select Project Directory");
    if (chosen) setRootPath(chosen);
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
      if (firstId) setFocusTarget(firstId);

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
      setImpactResult(await getImpact(projectMap, fileId, impactHops));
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
      setFocusedContextMd(
        await previewFocusedContext(projectMap, focusTarget.trim(), focusHops)
      );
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
      const outPath = await pickSaveFile("ARCHITECTURE.md", "Export ARCHITECTURE.md");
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
      const outPath = await pickSaveFile("BUSINESS_RULES.md", "Export BUSINESS_RULES.md");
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

  function selectFileAndInspect(fileId: string) {
    setSelectedFileId(fileId);
    setImpactResult(null);
    setActiveTab("inspector");
  }

  return (
    <div className="app-shell">
      <AppHeader
        inTauri={inTauri}
        rootPath={rootPath}
        onRootPathChange={setRootPath}
        onBrowse={() => void handleBrowse()}
        onScan={() => void handleScan()}
        scanning={scanning}
        projectMap={projectMap}
        analysisDir={analysisDir}
        copiedPath={copiedPath}
        onCopyAnalysisPath={() => void handleCopyAnalysisPath()}
        skillStatus={skillStatus}
        installingSkill={installingSkill}
        onInstallAiSkill={() => void handleInstallAiSkill()}
      />

      <div className="workspace">
        <FileTreeSidebar
          files={projectMap?.files ?? []}
          selectedFileId={selectedFileId}
          onSelectFile={(fileId) => {
            setSelectedFileId(fileId);
            setImpactResult(null);
          }}
          hasProject={Boolean(projectMap)}
        />

        <main className="main-panel">
          <AppTabBar
            activeTab={activeTab}
            onSelectTab={setActiveTab}
            businessRuleCount={projectMap?.business_rules?.length ?? 0}
          />

          <div className={`tab-content ${activeTab === "graph" ? "tab-content-graph" : ""}`}>
            {errorMsg && <div className="alert alert-error">{errorMsg}</div>}
            {statusMsg && <div className="alert alert-success">{statusMsg}</div>}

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
                {activeTab === "graph" && (
                  <DependencyGraph
                    projectMap={projectMap}
                    selectedFileId={selectedFileId}
                    onSelectFile={(fileId) => {
                      setSelectedFileId(fileId);
                      setImpactResult(null);
                    }}
                    onInspectFile={selectFileAndInspect}
                  />
                )}

                {activeTab === "inspector" && (
                  <InspectorTab
                    selectedFile={selectedFile}
                    selectedFileRefEdges={selectedFileRefEdges}
                    impactHops={impactHops}
                    onImpactHopsChange={setImpactHops}
                    impactResult={impactResult}
                    impactLoading={impactLoading}
                    onRunImpact={(id) => void handleRunImpact(id)}
                    onInspectFile={selectFileAndInspect}
                  />
                )}

                {activeTab === "dependencies" && (
                  <DependenciesTab
                    projectMap={projectMap}
                    onInspectFile={selectFileAndInspect}
                  />
                )}

                {activeTab === "knowledge" && (
                  <KnowledgePackTab
                    inTauri={inTauri}
                    focusTarget={focusTarget}
                    onFocusTargetChange={setFocusTarget}
                    focusHops={focusHops}
                    onFocusHopsChange={setFocusHops}
                    focusedContextMd={focusedContextMd}
                    onGenerateFocusedContext={() => void handleGenerateFocusedContext()}
                    knowledgeIndexMd={knowledgeIndexMd}
                    viewMode={knowledgeViewMode}
                    onViewModeChange={setKnowledgeViewMode}
                    onExport={() => void handleExportKnowledgePack()}
                  />
                )}

                {activeTab === "rules" && (
                  <BusinessRulesTab
                    totalRules={projectMap.business_rules?.length ?? 0}
                    filteredRules={filteredBusinessRules}
                    fileIdSet={fileIdSet}
                    businessRulesMd={businessRulesMd}
                    viewMode={rulesViewMode}
                    onViewModeChange={setRulesViewMode}
                    filter={rulesFilter}
                    onFilterChange={(value) => {
                      setRulesFilter(value);
                      setRulesVisibleCount(200);
                    }}
                    visibleCount={rulesVisibleCount}
                    onShowMore={() => setRulesVisibleCount((c) => c + 200)}
                    copiedMd={copiedRulesMd}
                    onCopyMd={() => void handleCopyBusinessRulesMd()}
                    onExport={() => void handleExportBusinessRules()}
                    inTauri={inTauri}
                    onInspectFile={selectFileAndInspect}
                  />
                )}

                {activeTab === "architecture" && (
                  <ArchitectureDocsTab
                    inTauri={inTauri}
                    archDocsMd={archDocsMd}
                    viewMode={archViewMode}
                    onViewModeChange={setArchViewMode}
                    onExport={() => void handleExportArchitectureDocs()}
                  />
                )}
              </>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
