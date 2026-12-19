import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangleIcon } from "../icons/Icons.js";
import { Button, Callout, StatusBadge } from "../components/Primitives.js";
import {
  computeLayeredLayout,
  type GraphLayoutResult,
  type LayoutGraphEdge,
  type LayoutGraphNode,
} from "./layout.js";

export interface WhyInstalledPathItem {
  pathId: string;
  occurrenceIds: readonly string[];
  labels: readonly string[];
  directParent: string | null;
  length: number;
  isShortest: boolean;
  hasCycle: boolean;
  hasOptional: boolean;
  unknownOrigin: boolean;
}

export interface WhyInstalledGraphData {
  targetOccurrenceId: string;
  nodes: readonly LayoutGraphNode[];
  edges: readonly LayoutGraphEdge[];
  paths: readonly WhyInstalledPathItem[];
  nearestDirectParents: readonly string[];
  totalPathsFound: number;
  returnedPaths: number;
  omittedPaths: number;
  truncatedNodes: number;
  notice: string | null;
}

export interface WhyInstalledGraphProps {
  graph: WhyInstalledGraphData;
  selectedPathId: string | null;
  onSelectPath: (path: WhyInstalledPathItem) => void;
  onReturnToTree?: (() => void) | undefined;
  onExpandMorePaths?: (() => void) | undefined;
}

/**
 * Restrained directed SVG graph for "Why installed?" with off-main-thread layout
 * (Web Worker when available), synchronized keyboard-accessible path list,
 * zoom/fit/reset controls, and explicit omission notices (never silently truncates).
 */
export function WhyInstalledGraph({
  graph,
  selectedPathId,
  onSelectPath,
  onReturnToTree,
  onExpandMorePaths,
}: WhyInstalledGraphProps) {
  const [zoom, setZoom] = useState(1);
  const [layout, setLayout] = useState<GraphLayoutResult>(() =>
    computeLayeredLayout(graph.nodes, graph.edges),
  );
  const reqIdRef = useRef(0);

  // Offload layout computation to a Web Worker when available in browser runtime.
  useEffect(() => {
    const reqId = ++reqIdRef.current;
    if (typeof Worker !== "undefined") {
      try {
        const worker = new Worker(new URL("./layoutWorker.ts", import.meta.url), {
          type: "module",
        });
        worker.onmessage = (event: MessageEvent<{ requestId: number; layout: GraphLayoutResult }>) => {
          if (event.data.requestId === reqId) setLayout(event.data.layout);
          worker.terminate();
        };
        worker.onerror = () => {
          worker.terminate();
          if (reqId === reqIdRef.current) setLayout(computeLayeredLayout(graph.nodes, graph.edges));
        };
        worker.postMessage({ requestId: reqId, nodes: graph.nodes, edges: graph.edges });
        return () => worker.terminate();
      } catch {
        // Initial synchronous state already computed the deterministic fallback layout.
      }
    }
    return undefined;
  }, [graph.nodes, graph.edges]);

  const activePath = useMemo(
    () =>
      graph.paths.find((p) => p.pathId === selectedPathId) ?? graph.paths[0] ?? null,
    [graph.paths, selectedPathId],
  );

  const activeOccSet = useMemo(
    () => new Set(activePath?.occurrenceIds ?? []),
    [activePath],
  );

  const posById = useMemo(
    () => new Map(layout.nodes.map((n) => [n.id, n])),
    [layout.nodes],
  );

  const handleFit = () => {
    const fitScale = Math.min(1, 640 / Math.max(1, layout.width));
    setZoom(Number(Math.max(0.5, fitScale).toFixed(2)));
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "14px" }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
        <div style={{ display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center" }}>
          <Button variant="secondary" onClick={() => setZoom((z) => Number(Math.max(0.5, z - 0.15).toFixed(2)))}>
            Zoom out
          </Button>
          <span className="radar-mono" style={{ fontSize: "12px", minWidth: "46px", textAlign: "center" }}>
            {Math.round(zoom * 100)}%
          </span>
          <Button variant="secondary" onClick={() => setZoom((z) => Number(Math.min(2, z + 0.15).toFixed(2)))}>
            Zoom in
          </Button>
          <Button variant="ghost" onClick={handleFit}>
            Fit
          </Button>
          <Button variant="ghost" onClick={() => setZoom(1)}>
            Reset
          </Button>
        </div>
        {onReturnToTree && (
          <Button variant="secondary" onClick={onReturnToTree}>
            Return to tree
          </Button>
        )}
      </div>

      {graph.notice && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={15} />}
          title="Bounded graph view"
          description={graph.notice}
          action={
            graph.omittedPaths > 0 && onExpandMorePaths ? (
              <Button variant="secondary" onClick={onExpandMorePaths}>
                Show more paths ({graph.omittedPaths} omitted)
              </Button>
            ) : undefined
          }
        />
      )}

      <div
        style={{
          display: "flex",
          flexDirection: "column",
          gap: "14px",
        }}
      >
        <div
          aria-label="Dependency path diagram"
          style={{
            border: "1px solid var(--radar-border)",
            borderRadius: "var(--radar-radius-panel)",
            background: "var(--radar-surface-subtle)",
            overflow: "auto",
            minHeight: "200px",
            maxHeight: "360px",
            padding: "8px",
          }}
        >
          <svg
            width={Math.round(layout.width * zoom)}
            height={Math.round(layout.height * zoom)}
            style={{ maxWidth: "100%", height: "auto", display: "block" }}
            viewBox={`0 0 ${layout.width} ${layout.height}`}
            role="img"
            aria-label={`Reverse dependency graph showing ${graph.returnedPaths} of ${graph.totalPathsFound} path(s)`}
          >
            <defs>
              <marker
                id="radar-arrow"
                viewBox="0 0 10 10"
                refX="9"
                refY="5"
                markerWidth="6"
                markerHeight="6"
                orient="auto-start-reverse"
              >
                <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--radar-subtle)" />
              </marker>
              <marker
                id="radar-arrow-active"
                viewBox="0 0 10 10"
                refX="9"
                refY="5"
                markerWidth="6"
                markerHeight="6"
                orient="auto-start-reverse"
              >
                <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--radar-primary)" />
              </marker>
            </defs>

            {layout.edges.map((edge, i) => {
              const from = posById.get(edge.from);
              const to = posById.get(edge.to);
              if (!from || !to) return null;
              const isHighlighted = activeOccSet.has(edge.from) && activeOccSet.has(edge.to);
              const x1 = from.x + from.width;
              const y1 = from.y + from.height / 2;
              const x2 = to.x;
              const y2 = to.y + to.height / 2;
              const isBack = edge.kind === "cycle" || x2 <= x1;
              const pathD = isBack
                ? `M ${from.x + from.width / 2} ${from.y + from.height} Q ${(from.x + to.x) / 2} ${Math.max(y1, y2) + 56} ${to.x + to.width / 2} ${to.y + to.height}`
                : `M ${x1} ${y1} C ${(x1 + x2) / 2} ${y1}, ${(x1 + x2) / 2} ${y2}, ${x2} ${y2}`;
              const stroke =
                edge.kind === "cycle"
                  ? "var(--radar-warning)"
                  : isHighlighted
                    ? "var(--radar-primary)"
                    : "var(--radar-subtle)";
              return (
                <path
                  key={`${edge.from}-${edge.to}-${i}`}
                  d={pathD}
                  fill="none"
                  stroke={stroke}
                  strokeWidth={isHighlighted ? 2.2 : 1.3}
                  strokeDasharray={edge.kind === "optional" || edge.kind === "cycle" ? "5 4" : undefined}
                  markerEnd={isHighlighted ? "url(#radar-arrow-active)" : "url(#radar-arrow)"}
                />
              );
            })}

            {layout.nodes.map((node) => {
              const isHighlighted = activeOccSet.has(node.id);
              const stroke = node.isTarget
                ? "var(--radar-critical)"
                : node.isUnknownOrigin
                  ? "var(--radar-warning)"
                  : isHighlighted
                    ? "var(--radar-primary)"
                    : "var(--radar-border)";
              const fill = node.isTarget
                ? "var(--radar-critical-bg)"
                : isHighlighted
                  ? "var(--radar-selected)"
                  : "var(--radar-surface)";
              return (
                <g key={node.id} transform={`translate(${node.x}, ${node.y})`}>
                  <rect
                    width={node.width}
                    height={node.height}
                    rx={6}
                    fill={fill}
                    stroke={stroke}
                    strokeWidth={isHighlighted || node.isTarget ? 1.8 : 1}
                  />
                  <text
                    x={10}
                    y={21}
                    fontSize={12}
                    fontWeight={600}
                    fontFamily="var(--radar-font-code)"
                    fill="var(--radar-ink)"
                  >
                    {node.label.length > 23 ? `${node.label.slice(0, 22)}…` : node.label}
                  </text>
                  <text
                    x={10}
                    y={38}
                    fontSize={10}
                    fill="var(--radar-subtle)"
                  >
                    {node.isTarget
                      ? "Selected occurrence"
                      : node.isUnknownOrigin
                        ? "Unknown origin"
                        : node.isRoot
                          ? "Project root"
                          : node.isShared
                            ? "Shared node"
                            : node.isOptional
                              ? "Optional"
                              : node.isDirectParent
                                ? "Direct parent"
                                : "Transitive"}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>

        <section aria-label="Incoming dependency paths">
          <div style={{ fontSize: "13px", fontWeight: 600, marginBottom: "8px" }}>
            Paths ({graph.returnedPaths} of {graph.totalPathsFound})
          </div>
          {graph.nearestDirectParents.length > 0 && (
            <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginBottom: "8px" }}>
              Nearest direct parent(s):{" "}
              <span className="radar-mono">{graph.nearestDirectParents.join(", ")}</span>
            </div>
          )}
          <div role="listbox" aria-label="Supporting installation paths" style={{ display: "flex", flexDirection: "column", gap: "6px" }}>
            {graph.paths.map((p, idx) => {
              const selected = activePath?.pathId === p.pathId;
              return (
                <button
                  key={`${p.pathId}-${idx}`}
                  type="button"
                  role="option"
                  aria-selected={selected}
                  onClick={() => onSelectPath(p)}
                  onKeyDown={(e) => {
                    if (e.key === "ArrowDown") {
                      e.preventDefault();
                      const next = graph.paths[Math.min(graph.paths.length - 1, idx + 1)];
                      if (next) onSelectPath(next);
                    } else if (e.key === "ArrowUp") {
                      e.preventDefault();
                      const prev = graph.paths[Math.max(0, idx - 1)];
                      if (prev) onSelectPath(prev);
                    }
                  }}
                  style={{
                    textAlign: "left",
                    padding: "10px 12px",
                    borderRadius: "var(--radar-radius-control)",
                    border: selected
                      ? "1px solid var(--radar-primary)"
                      : "1px solid var(--radar-border)",
                    background: selected ? "var(--radar-selected)" : "var(--radar-surface)",
                    color: "var(--radar-ink)",
                    fontFamily: "inherit",
                    fontSize: "12px",
                    cursor: "pointer",
                  }}
                >
                  <div style={{ display: "flex", gap: "6px", flexWrap: "wrap", marginBottom: "4px" }}>
                    {p.isShortest && <StatusBadge tone="sample">Shortest</StatusBadge>}
                    {p.hasCycle && <StatusBadge tone="warning">Cycle</StatusBadge>}
                    {p.hasOptional && <StatusBadge tone="unknown">Optional</StatusBadge>}
                    {p.unknownOrigin && <StatusBadge tone="warning">Unknown origin</StatusBadge>}
                  </div>
                  <div className="radar-mono radar-wrap-anywhere">
                    {p.labels.join(" → ")}
                  </div>
                </button>
              );
            })}
          </div>
        </section>
      </div>
    </div>
  );
}
