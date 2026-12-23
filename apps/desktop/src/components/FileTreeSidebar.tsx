import { useEffect, useMemo, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  ChevronsDownUp,
  Folder,
  FolderOpen,
  Search,
  X,
} from "lucide-react";
import type { FileNode, Language } from "../types";

interface FileTreeSidebarProps {
  files: FileNode[];
  selectedFileId: string | null;
  onSelectFile: (fileId: string) => void;
  hasProject: boolean;
}

interface TreeFolderNode {
  type: "folder";
  name: string;
  path: string;
  children: TreeNode[];
  fileCount: number;
}

interface TreeFileNode {
  type: "file";
  name: string;
  path: string;
  file: FileNode;
}

type TreeNode = TreeFolderNode | TreeFileNode;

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

function buildFileTree(files: FileNode[]): TreeNode[] {
  interface MutableFolder {
    name: string;
    path: string;
    folders: Map<string, MutableFolder>;
    files: TreeFileNode[];
  }

  const root: MutableFolder = {
    name: "",
    path: "",
    folders: new Map(),
    files: [],
  };

  for (const file of files) {
    const normalized = file.rel_path.replace(/\\/g, "/");
    const parts = normalized.split("/").filter(Boolean);
    if (parts.length === 0) continue;

    let current = root;
    for (let i = 0; i < parts.length - 1; i++) {
      const seg = parts[i];
      const folderPath = current.path ? `${current.path}/${seg}` : seg;
      let next = current.folders.get(seg);
      if (!next) {
        next = {
          name: seg,
          path: folderPath,
          folders: new Map(),
          files: [],
        };
        current.folders.set(seg, next);
      }
      current = next;
    }

    const fileName = parts[parts.length - 1];
    current.files.push({
      type: "file",
      name: fileName,
      path: normalized,
      file,
    });
  }

  function finalize(folder: MutableFolder): { nodes: TreeNode[]; count: number } {
    const folderNodes: TreeFolderNode[] = [];
    let totalCount = folder.files.length;

    const sortedFolders = Array.from(folder.folders.values()).sort((a, b) =>
      a.name.localeCompare(b.name, undefined, { sensitivity: "base" })
    );

    for (const sub of sortedFolders) {
      const { nodes, count } = finalize(sub);
      totalCount += count;
      folderNodes.push({
        type: "folder",
        name: sub.name,
        path: sub.path,
        children: nodes,
        fileCount: count,
      });
    }

    const sortedFiles = [...folder.files].sort((a, b) =>
      a.name.localeCompare(b.name, undefined, { sensitivity: "base" })
    );

    return {
      nodes: [...folderNodes, ...sortedFiles],
      count: totalCount,
    };
  }

  return finalize(root).nodes;
}

function getAncestorFolderPaths(relPath: string): string[] {
  const parts = relPath.replace(/\\/g, "/").split("/").filter(Boolean);
  const paths: string[] = [];
  for (let i = 0; i < parts.length - 1; i++) {
    paths.push(parts.slice(0, i + 1).join("/"));
  }
  return paths;
}

export default function FileTreeSidebar({
  files,
  selectedFileId,
  onSelectFile,
  hasProject,
}: FileTreeSidebarProps) {
  const [fileFilter, setFileFilter] = useState("");
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(
    () => new Set()
  );

  const filteredFiles = useMemo(() => {
    const q = fileFilter.trim().toLowerCase();
    if (!q) return files;
    return files.filter((f) => f.rel_path.toLowerCase().includes(q));
  }, [files, fileFilter]);

  const treeNodes = useMemo(() => buildFileTree(filteredFiles), [filteredFiles]);

  // Expand top-level folders when a new project is loaded
  useEffect(() => {
    if (files.length === 0) {
      setExpandedFolders(new Set());
      return;
    }
    const initial = new Set<string>();
    const topLevel = buildFileTree(files);
    if (topLevel.length <= 8) {
      for (const node of topLevel) {
        if (node.type === "folder") {
          initial.add(node.path);
        }
      }
    }
    setExpandedFolders(initial);
  }, [files]);

  // Auto-expand ancestor folders of the currently selected file
  useEffect(() => {
    if (!selectedFileId) return;
    const selected = files.find((f) => f.id === selectedFileId);
    if (!selected) return;
    const ancestors = getAncestorFolderPaths(selected.rel_path);
    if (ancestors.length === 0) return;
    setExpandedFolders((prev) => {
      let changed = false;
      for (const a of ancestors) {
        if (!prev.has(a)) {
          changed = true;
          break;
        }
      }
      if (!changed) return prev;
      const next = new Set(prev);
      for (const a of ancestors) next.add(a);
      return next;
    });
  }, [selectedFileId, files]);

  const isFiltering = fileFilter.trim().length > 0;

  function toggleFolder(path: string) {
    setExpandedFolders((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }

  function collapseAll() {
    setExpandedFolders(new Set());
  }

  function renderNodes(nodes: TreeNode[], depth: number) {
    return nodes.map((node) => {
      if (node.type === "folder") {
        const isOpen = isFiltering || expandedFolders.has(node.path);
        return (
          <div key={`dir:${node.path}`} className="tree-branch">
            <button
              className="tree-row tree-folder"
              style={{ paddingLeft: 8 + depth * 14 }}
              onClick={() => toggleFolder(node.path)}
              title={node.path}
            >
              <span className="tree-chevron">
                {isOpen ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
              </span>
              {isOpen ? (
                <FolderOpen size={14} className="tree-folder-icon open" />
              ) : (
                <Folder size={14} className="tree-folder-icon" />
              )}
              <span className="tree-label">{node.name}</span>
              <span className="tree-count">{node.fileCount}</span>
            </button>
            {isOpen && node.children.length > 0 && (
              <div className="tree-children">
                {renderNodes(node.children, depth + 1)}
              </div>
            )}
          </div>
        );
      }

      const badge = languageBadge(node.file.language);
      const isActive = selectedFileId === node.file.id;
      return (
        <button
          key={node.file.id}
          className={`tree-row tree-file ${isActive ? "active" : ""}`}
          style={{ paddingLeft: 8 + depth * 14 + 16 }}
          onClick={() => onSelectFile(node.file.id)}
          title={node.file.rel_path}
        >
          <span className={`lang-badge ${badge.cls}`}>{badge.label}</span>
          <span className="tree-label">{node.name}</span>
        </button>
      );
    });
  }

  return (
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
              pointerEvents: "none",
            }}
          />
          <input
            className="input"
            style={{ paddingLeft: 28, paddingRight: fileFilter ? 26 : 10 }}
            placeholder="Filter files..."
            value={fileFilter}
            onChange={(e) => setFileFilter(e.target.value)}
          />
          {fileFilter && (
            <button
              className="tree-clear-btn"
              onClick={() => setFileFilter("")}
              title="Clear filter"
            >
              <X size={12} />
            </button>
          )}
        </div>
        <div className="sidebar-count">
          <span>Explorer</span>
          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <span className="mono">
              {filteredFiles.length}
              {hasProject ? ` / ${files.length}` : ""}
            </span>
            {hasProject && (
              <button
                className="tree-icon-btn"
                onClick={collapseAll}
                title="Collapse all folders"
              >
                <ChevronsDownUp size={13} />
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="file-list tree-list">
        {!hasProject ? (
          <div className="empty-state" style={{ padding: "24px 12px" }}>
            Scan a project to browse files.
          </div>
        ) : treeNodes.length === 0 ? (
          <div className="empty-state" style={{ padding: "24px 12px" }}>
            No matching files.
          </div>
        ) : (
          renderNodes(treeNodes, 0)
        )}
      </div>
    </aside>
  );
}
