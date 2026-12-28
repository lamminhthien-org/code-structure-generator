import type { FileNode, Language } from "../../types";

export type DirectionFilter = "both" | "in" | "out";

export interface IndexedFile {
  file: FileNode;
  fileName: string;
  incomingCount: number;
  outgoingCount: number;
  isEntryPoint: boolean;
  inCycle: boolean;
}

export interface AggregatedFileEdge {
  id: string;
  fromId: string;
  toId: string;
  specifier: string;
  importedNames: string[];
  isCycle: boolean;
}

export interface PositionedFileNode {
  item: IndexedFile;
  col: number;
  x: number;
  y: number;
  width: number;
  height: number;
  role: "focus" | "incoming" | "outgoing";
}

export interface FileIndex {
  all: IndexedFile[];
  byId: Map<string, IndexedFile>;
  incoming: Map<string, AggregatedFileEdge[]>;
  outgoing: Map<string, AggregatedFileEdge[]>;
  totalEdges: number;
}

export interface FileSubgraph {
  nodes: PositionedFileNode[];
  nodeById: Map<string, PositionedFileNode>;
  edges: AggregatedFileEdge[];
  totalWidth: number;
  totalHeight: number;
  truncatedCount: number;
}

export const NODE_WIDTH = 236;
export const NODE_HEIGHT = 56;
export const COL_GAP = 110;
export const ROW_GAP = 18;
export const MAX_NODES_PER_COL = 24;
export const MAX_LIST_ITEMS = 200;

export function langColor(lang: Language): string {
  switch (lang) {
    case "TypeScript":
      return "#58a6ff";
    case "Tsx":
      return "#a371f7";
    case "JavaScript":
    case "Jsx":
      return "#d29922";
    case "Rust":
      return "#f78166";
  }
}

export function basename(path: string): string {
  const parts = path.split("/");
  return parts[parts.length - 1] || path;
}
