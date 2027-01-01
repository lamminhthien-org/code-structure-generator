import {
  BookOpen,
  ClipboardList,
  FileCode2,
  Network,
  Share2,
  Sparkles,
} from "lucide-react";

export type ActiveTab =
  | "graph"
  | "inspector"
  | "dependencies"
  | "rules"
  | "knowledge"
  | "architecture";

interface AppTabBarProps {
  activeTab: ActiveTab;
  onSelectTab: (tab: ActiveTab) => void;
  businessRuleCount: number;
}

export default function AppTabBar({
  activeTab,
  onSelectTab,
  businessRuleCount,
}: AppTabBarProps) {
  return (
    <nav className="tabs">
      <button
        className={`tab-btn ${activeTab === "graph" ? "active" : ""}`}
        onClick={() => onSelectTab("graph")}
      >
        <Share2 size={14} />
        Dependency Graph
      </button>
      <button
        className={`tab-btn ${activeTab === "inspector" ? "active" : ""}`}
        onClick={() => onSelectTab("inspector")}
      >
        <FileCode2 size={14} />
        Inspector
      </button>
      <button
        className={`tab-btn ${activeTab === "dependencies" ? "active" : ""}`}
        onClick={() => onSelectTab("dependencies")}
      >
        <Network size={14} />
        Dependencies &amp; Hubs
      </button>
      <button
        className={`tab-btn ${activeTab === "rules" ? "active" : ""}`}
        onClick={() => onSelectTab("rules")}
      >
        <ClipboardList size={14} />
        Business Rules
        {businessRuleCount > 0 && (
          <span className="pill" style={{ marginLeft: 4 }}>
            {businessRuleCount}
          </span>
        )}
      </button>
      <button
        className={`tab-btn ${activeTab === "knowledge" ? "active" : ""}`}
        onClick={() => onSelectTab("knowledge")}
      >
        <Sparkles size={14} />
        AI Knowledge Pack
      </button>
      <button
        className={`tab-btn ${activeTab === "architecture" ? "active" : ""}`}
        onClick={() => onSelectTab("architecture")}
      >
        <BookOpen size={14} />
        Architecture Docs
      </button>
    </nav>
  );
}
