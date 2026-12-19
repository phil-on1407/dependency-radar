export interface LayoutGraphNode {
  id: string;
  label: string;
  rank: number;
  isTarget: boolean;
  isRoot: boolean;
  isDirectParent: boolean;
  isShared: boolean;
  isOptional: boolean;
  isUnknownOrigin: boolean;
}

export interface LayoutGraphEdge {
  from: string;
  to: string;
  kind: "normal" | "cycle" | "shared" | "optional" | "unknown_origin";
  requestedRange: string;
}

export interface PositionedNode extends LayoutGraphNode {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface GraphLayoutResult {
  nodes: PositionedNode[];
  edges: LayoutGraphEdge[];
  width: number;
  height: number;
}

const NODE_WIDTH = 188;
const NODE_HEIGHT = 48;
const COL_GAP = 56;
const ROW_GAP = 26;
const PADDING = 28;

/**
 * Pure deterministic layered Sugiyama-style layout (rank columns + stable ordering).
 * Used both inside the Web Worker and as an async fallback in jsdom/test environments.
 */
export function computeLayeredLayout(
  nodes: readonly LayoutGraphNode[],
  edges: readonly LayoutGraphEdge[],
): GraphLayoutResult {
  const byRank = new Map<number, LayoutGraphNode[]>();
  let maxRank = 0;
  for (const n of nodes) {
    maxRank = Math.max(maxRank, n.rank);
    const list = byRank.get(n.rank) ?? [];
    list.push(n);
    byRank.set(n.rank, list);
  }

  let maxColSize = 1;
  for (const list of byRank.values()) {
    list.sort((a, b) => a.label.localeCompare(b.label) || a.id.localeCompare(b.id));
    maxColSize = Math.max(maxColSize, list.length);
  }

  const contentHeight = maxColSize * NODE_HEIGHT + Math.max(0, maxColSize - 1) * ROW_GAP;
  const positioned: PositionedNode[] = [];

  for (let r = 0; r <= maxRank; r++) {
    const col = byRank.get(r) ?? [];
    const colHeight = col.length * NODE_HEIGHT + Math.max(0, col.length - 1) * ROW_GAP;
    const startY = PADDING + (contentHeight - colHeight) / 2;
    const x = PADDING + r * (NODE_WIDTH + COL_GAP);
    for (let i = 0; i < col.length; i++) {
      const node = col[i];
      if (!node) continue;
      positioned.push({
        ...node,
        x,
        y: startY + i * (NODE_HEIGHT + ROW_GAP),
        width: NODE_WIDTH,
        height: NODE_HEIGHT,
      });
    }
  }

  const width = Math.max(
    420,
    PADDING * 2 + (maxRank + 1) * NODE_WIDTH + maxRank * COL_GAP,
  );
  const height = Math.max(220, PADDING * 2 + contentHeight);

  return { nodes: positioned, edges: [...edges], width, height };
}
