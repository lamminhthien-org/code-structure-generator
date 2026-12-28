import type { Language, SymbolKind, Visibility } from "../../types";

export type KindFilter = "all" | "function" | "const" | "variable" | "type";
export type DirectionFilter = "both" | "in" | "out";

export interface IndexedSymbol {
  id: string;
  name: string;
  kind: SymbolKind;
  visibility: Visibility;
  signature: string;
  startLine: number;
  endLine: number;
  fileId: string;
  filePath: string;
  fileName: string;
  language: Language;
  incomingCount: number;
  outgoingCount: number;
}

export interface AggregatedRefEdge {
  id: string;
  fromId: string;
  toId: string;
  count: number;
  hasCall: boolean;
  lines: number[];
}

export interface PositionedNode {
  symbol: IndexedSymbol;
  col: number;
  x: number;
  y: number;
  width: number;
  height: number;
  role: "focus" | "incoming" | "outgoing";
}

export interface SymbolIndex {
  all: IndexedSymbol[];
  byId: Map<string, IndexedSymbol>;
  incoming: Map<string, AggregatedRefEdge[]>;
  outgoing: Map<string, AggregatedRefEdge[]>;
  totalEdges: number;
  connectedCount: number;
}

export interface SymbolSubgraph {
  nodes: PositionedNode[];
  nodeById: Map<string, PositionedNode>;
  edges: AggregatedRefEdge[];
  totalWidth: number;
  totalHeight: number;
  truncatedCount: number;
}

export const NODE_WIDTH = 236;
export const NODE_HEIGHT = 60;
export const COL_GAP = 110;
export const ROW_GAP = 18;
export const MAX_NODES_PER_COL = 24;
export const MAX_LIST_ITEMS = 200;

export function shortKindLabel(kind: SymbolKind): string {
  switch (kind) {
    case "Function":
      return "fn";
    case "Method":
      return "method";
    case "Const":
      return "const";
    case "Variable":
      return "var";
    case "Class":
      return "class";
    case "Struct":
      return "struct";
    case "Enum":
      return "enum";
    case "Trait":
      return "trait";
    case "Interface":
      return "iface";
    case "TypeAlias":
      return "type";
    case "Module":
      return "mod";
  }
}

export function kindColor(kind: SymbolKind): string {
  switch (kind) {
    case "Function":
    case "Method":
      return "#58a6ff";
    case "Const":
      return "#d29922";
    case "Variable":
      return "#3fb950";
    case "Class":
    case "Struct":
    case "Trait":
    case "Interface":
      return "#a371f7";
    case "Enum":
    case "TypeAlias":
      return "#f78166";
    default:
      return "#8b949e";
  }
}

export function matchesKindFilter(kind: SymbolKind, filter: KindFilter): boolean {
  if (filter === "all") return true;
  if (filter === "function") return kind === "Function" || kind === "Method";
  if (filter === "const") return kind === "Const";
  if (filter === "variable") return kind === "Variable";
  return (
    kind === "Class" ||
    kind === "Struct" ||
    kind === "Enum" ||
    kind === "Trait" ||
    kind === "Interface" ||
    kind === "TypeAlias"
  );
}

export function basename(path: string): string {
  const parts = path.split("/");
  return parts[parts.length - 1] || path;
}
