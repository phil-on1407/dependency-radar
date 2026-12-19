import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangleIcon, PackageIcon } from "../icons/Icons.js";
import { Button, Callout, SearchInput, StatusBadge } from "../components/Primitives.js";

export interface DependencyTreeNode {
  pathId: string;
  occurrenceId: string;
  parentPathId: string | null;
  workspace: string;
  packageName: string;
  canonicalName: string;
  version: string;
  alias: string | null;
  depth: number;
  directOrTransitive: string;
  scope: string;
  status: string;
  advisoryIds: readonly string[];
  childCount: number;
  sourceLocator: string | null;
  sourceLineSpan: readonly [number, number] | null;
  isCycle: boolean;
  isShared: boolean;
  isOptional: boolean;
}

export interface DependencyTreeProps {
  nodes: readonly DependencyTreeNode[];
  totalCount: number;
  truncated?: boolean | undefined;
  lowerBoundNote?: string | null | undefined;
  workspaceLabel?: string | undefined;
  selectedPathId: string | null;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  onSelectNode: (node: DependencyTreeNode) => void;
  onOpenInspector?: ((node: DependencyTreeNode) => void) | undefined;
  onWhyInstalled?: ((node: DependencyTreeNode) => void) | undefined;
  onOpenSourceLocation?: ((locator: string, line?: number) => void) | undefined;
  searchInputRef?: React.RefObject<HTMLInputElement | null> | undefined;
  viewportHeight?: number | undefined;
}

const ROW_HEIGHT = 44;
const OVERSCAN = 6;

export function isSafeRelativeLocator(path: string | null): boolean {
  if (!path || path.includes("\0") || path.includes("\\")) return false;
  if (path.startsWith("/") || /^[a-zA-Z]:/.test(path)) return false;
  return !path.split("/").some((seg) => seg === "..");
}

/**
 * Virtualized, lazily expandable dependency tree with stable path IDs,
 * incremental search with ancestor reveal/restore, and full ARIA tree keyboard navigation.
 */
export function DependencyTree({
  nodes,
  totalCount,
  truncated = false,
  lowerBoundNote,
  workspaceLabel,
  selectedPathId,
  searchQuery,
  onSearchChange,
  onSelectNode,
  onOpenInspector,
  onWhyInstalled,
  onOpenSourceLocation,
  searchInputRef,
  viewportHeight = 440,
}: DependencyTreeProps) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [scrollTop, setScrollTop] = useState(0);

  // Lazy expansion state keyed by stable pathId; root nodes expanded by default.
  const defaultExpanded = useMemo(() => {
    const initial = new Set<string>();
    for (const node of nodes) {
      if (node.depth === 0) initial.add(node.pathId);
    }
    return initial;
  }, [nodes]);

  const [expanded, setExpanded] = useState<Set<string>>(() => defaultExpanded);
  const savedExpansionRef = useRef<Set<string> | null>(null);
  const prevQueryRef = useRef<string>("");

  // Index nodes by pathId and children for fast ancestor expansion and keyboard moves.
  const { nodeByPath, childrenByPath } = useMemo(() => {
    const byPath = new Map<string, DependencyTreeNode>();
    const children = new Map<string, DependencyTreeNode[]>();
    for (const n of nodes) {
      byPath.set(n.pathId, n);
      if (n.parentPathId) {
        const list = children.get(n.parentPathId) ?? [];
        list.push(n);
        children.set(n.parentPathId, list);
      }
    }
    return { nodeByPath: byPath, childrenByPath: children };
  }, [nodes]);

  // Keep root expanded when a new snapshot arrives while preserving user-expanded pathIds.
  useEffect(() => {
    setExpanded((prev) => {
      if (prev.size === 0 && defaultExpanded.size > 0) return new Set(defaultExpanded);
      return prev;
    });
  }, [defaultExpanded]);

  const normalizedQuery = searchQuery.trim().toLowerCase();

  // Save expansion state before searching and restore cleanly when search is cleared.
  useEffect(() => {
    const wasSearching = prevQueryRef.current.length > 0;
    const isSearching = normalizedQuery.length > 0;
    prevQueryRef.current = normalizedQuery;

    if (!wasSearching && isSearching) {
      savedExpansionRef.current = new Set(expanded);
    } else if (wasSearching && !isSearching && savedExpansionRef.current) {
      setExpanded(savedExpansionRef.current);
      savedExpansionRef.current = null;
    }
  }, [normalizedQuery, expanded]);

  // Determine matched nodes + ancestor chains during search.
  const visibleRows = useMemo(() => {
    if (normalizedQuery.length > 0) {
      const matched = new Set<string>();
      const reveal = new Set<string>();
      for (const n of nodes) {
        const hit =
          n.packageName.toLowerCase().includes(normalizedQuery) ||
          n.canonicalName.toLowerCase().includes(normalizedQuery) ||
          n.version.toLowerCase().includes(normalizedQuery) ||
          (n.alias?.toLowerCase().includes(normalizedQuery) ?? false) ||
          n.advisoryIds.some((a) => a.toLowerCase().includes(normalizedQuery));
        if (hit) {
          matched.add(n.pathId);
          let cur: DependencyTreeNode | undefined = n;
          while (cur) {
            reveal.add(cur.pathId);
            cur = cur.parentPathId ? nodeByPath.get(cur.parentPathId) : undefined;
          }
        }
      }
      return nodes.filter((n) => reveal.has(n.pathId) || matched.has(n.pathId));
    }

    // Standard lazy tree traversal based on expanded pathIds.
    const out: DependencyTreeNode[] = [];
    const roots = nodes.filter((n) => n.parentPathId === null || !nodeByPath.has(n.parentPathId));
    const walk = (node: DependencyTreeNode) => {
      out.push(node);
      if (!expanded.has(node.pathId)) return;
      const kids = childrenByPath.get(node.pathId);
      if (kids) {
        for (const kid of kids) walk(kid);
      }
    };
    for (const root of roots) walk(root);
    return out;
  }, [nodes, normalizedQuery, expanded, nodeByPath, childrenByPath]);

  const toggleExpand = (pathId: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(pathId)) next.delete(pathId);
      else next.add(pathId);
      return next;
    });
  };

  const focusRowAt = (idx: number) => {
    const target = visibleRows[idx];
    if (!target) return;
    onSelectNode(target);
    const el = scrollRef.current;
    if (el) {
      const top = idx * ROW_HEIGHT;
      const bottom = top + ROW_HEIGHT;
      if (top < el.scrollTop) el.scrollTop = top;
      else if (bottom > el.scrollTop + viewportHeight) el.scrollTop = bottom - viewportHeight;
    }
    requestAnimationFrame(() => {
      const btn = document.querySelector<HTMLButtonElement>(
        `[data-tree-path="${CSS.escape(target.pathId)}"]`,
      );
      btn?.focus();
    });
  };

  const handleKeyDown = (
    event: React.KeyboardEvent<HTMLButtonElement>,
    node: DependencyTreeNode,
    index: number,
  ) => {
    const hasKids = (childrenByPath.get(node.pathId)?.length ?? 0) > 0;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      focusRowAt(Math.min(visibleRows.length - 1, index + 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      focusRowAt(Math.max(0, index - 1));
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      if (hasKids) {
        if (!expanded.has(node.pathId) && normalizedQuery.length === 0) {
          toggleExpand(node.pathId);
        } else {
          focusRowAt(Math.min(visibleRows.length - 1, index + 1));
        }
      }
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      if (hasKids && expanded.has(node.pathId) && normalizedQuery.length === 0) {
        toggleExpand(node.pathId);
      } else if (node.parentPathId) {
        const parentIdx = visibleRows.findIndex((r) => r.pathId === node.parentPathId);
        if (parentIdx >= 0) focusRowAt(parentIdx);
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      onSelectNode(node);
      onOpenInspector?.(node);
    } else if (event.key === "Escape") {
      if (normalizedQuery.length > 0) {
        event.preventDefault();
        onSearchChange("");
      }
    }
  };

  const totalHeight = visibleRows.length * ROW_HEIGHT;
  const startIndex = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const endIndex = Math.min(
    visibleRows.length,
    Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN,
  );
  const sliced = visibleRows.slice(startIndex, endIndex);

  const selectedNode = useMemo(
    () => (selectedPathId ? nodeByPath.get(selectedPathId) ?? null : null),
    [selectedPathId, nodeByPath],
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
      <div style={{ display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }}>
        {workspaceLabel && (
          <StatusBadge tone="unknown">Workspace: {workspaceLabel}</StatusBadge>
        )}
        <SearchInput
          {...(searchInputRef ? { inputRef: searchInputRef } : {})}
          aria-label="Search package, version, alias or advisory"
          placeholder="Search package, version, alias or advisory"
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape" && normalizedQuery.length > 0) {
              e.preventDefault();
              onSearchChange("");
            }
          }}
        />
        {normalizedQuery.length > 0 && (
          <Button variant="ghost" onClick={() => onSearchChange("")}>
            Clear
          </Button>
        )}
      </div>

      {truncated && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={15} />}
          title="Bounded dependency view"
          description={
            lowerBoundNote ??
            `Showing ${nodes.length} of at least ${totalCount} path nodes. Refine search to inspect specific packages.`
          }
        />
      )}

      <div
        style={{
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          overflow: "hidden",
        }}
      >
        <div
          aria-hidden="true"
          style={{
            display: "grid",
            gridTemplateColumns: "minmax(220px, 1.8fr) 96px 104px 132px",
            gap: "12px",
            padding: "8px 12px",
            background: "var(--radar-surface-subtle)",
            borderBottom: "1px solid var(--radar-border)",
            fontSize: "12px",
            fontWeight: 600,
            color: "var(--radar-subtle)",
          }}
        >
          <span>Package path</span>
          <span>Version</span>
          <span>Scope</span>
          <span>Status</span>
        </div>

        <div
          ref={scrollRef}
          role="tree"
          aria-label="Dependency tree"
          style={{ height: `${viewportHeight}px`, maxHeight: "min(440px, 52vh)", overflowY: "auto", position: "relative" }}
          onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
        >
          {visibleRows.length === 0 ? (
            <div style={{ padding: "24px", textAlign: "center", fontSize: "13px", color: "var(--radar-subtle)" }}>
              No matching packages in this snapshot.
            </div>
          ) : (
            <div style={{ height: `${totalHeight}px`, position: "relative" }}>
              {sliced.map((node, i) => {
                const index = startIndex + i;
                const isSelected = selectedPathId === node.pathId;
                const hasKids = (childrenByPath.get(node.pathId)?.length ?? 0) > 0;
                const isExp = normalizedQuery.length > 0 || expanded.has(node.pathId);
                return (
                  <button
                    key={node.pathId}
                    type="button"
                    role="treeitem"
                    aria-level={node.depth + 1}
                    aria-expanded={hasKids ? isExp : undefined}
                    aria-selected={isSelected}
                    data-tree-path={node.pathId}
                    onClick={() => {
                      onSelectNode(node);
                      if (hasKids && normalizedQuery.length === 0 && isSelected) {
                        toggleExpand(node.pathId);
                      }
                    }}
                    onDoubleClick={() => hasKids && toggleExpand(node.pathId)}
                    onKeyDown={(e) => handleKeyDown(e, node, index)}
                    style={{
                      position: "absolute",
                      top: `${index * ROW_HEIGHT}px`,
                      left: 0,
                      right: 0,
                      height: `${ROW_HEIGHT}px`,
                      display: "grid",
                      gridTemplateColumns: "minmax(220px, 1.8fr) 96px 104px 132px",
                      gap: "12px",
                      alignItems: "center",
                      padding: "0 12px",
                      border: "none",
                      borderBottom: "1px solid var(--radar-border)",
                      background: isSelected ? "var(--radar-selected)" : "transparent",
                      color: "var(--radar-ink)",
                      fontFamily: "inherit",
                      fontSize: "13px",
                      textAlign: "left",
                      cursor: "pointer",
                    }}
                  >
                    <span
                      className="radar-mono"
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "6px",
                        paddingLeft: `${Math.min(node.depth, 8) * 16}px`,
                        minWidth: 0,
                        overflow: "hidden",
                      }}
                    >
                      {hasKids ? (
                        <span
                          aria-hidden="true"
                          onClick={(e) => {
                            e.stopPropagation();
                            toggleExpand(node.pathId);
                          }}
                          style={{ width: "14px", display: "inline-flex", flexShrink: 0, color: "var(--radar-subtle)" }}
                        >
                          {isExp ? "▾" : "▸"}
                        </span>
                      ) : (
                        <span style={{ width: "14px", flexShrink: 0 }} />
                      )}
                      <PackageIcon
                        size={14}
                        style={{
                          flexShrink: 0,
                          color: isSelected ? "var(--radar-primary)" : "var(--radar-subtle)",
                        }}
                      />
                      <span
                        title={node.packageName}
                        style={{
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                          fontWeight: isSelected ? 600 : 400,
                          color: isSelected ? "var(--radar-primary)" : "var(--radar-ink)",
                        }}
                      >
                        {node.packageName}
                      </span>
                      {node.alias && (
                        <span style={{ fontSize: "11px", color: "var(--radar-subtle)" }}>
                          → {node.canonicalName}
                        </span>
                      )}
                      {node.isCycle && <StatusBadge tone="warning">Cycle</StatusBadge>}
                      {node.isShared && <StatusBadge tone="unknown">Shared</StatusBadge>}
                    </span>
                    <span className="radar-mono" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {node.version}
                    </span>
                    <span style={{ fontSize: "12px", color: "var(--radar-subtle)", whiteSpace: "nowrap" }}>
                      {node.scope}
                    </span>
                    <span>
                      {node.status === "affected" ? (
                        <StatusBadge tone="critical">Affected</StatusBadge>
                      ) : node.status === "unverified" ? (
                        <StatusBadge tone="warning">Unverified</StatusBadge>
                      ) : node.status === "patched" ? (
                        <StatusBadge tone="success">Patched</StatusBadge>
                      ) : (
                        <span style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
                          {node.directOrTransitive}
                        </span>
                      )}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>

      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: "12px",
          flexWrap: "wrap",
          fontSize: "12px",
          color: "var(--radar-subtle)",
        }}
      >
        <span>
          {visibleRows.length} visible row(s) · {totalCount} path node(s) total
          {truncated ? " (lower bound)" : ""}
        </span>
        {selectedNode && (
          <div style={{ display: "flex", gap: "8px", alignItems: "center", flexWrap: "wrap" }}>
            {selectedNode.sourceLocator && isSafeRelativeLocator(selectedNode.sourceLocator) && (
              <Button
                variant="ghost"
                onClick={() =>
                  onOpenSourceLocation?.(
                    selectedNode.sourceLocator as string,
                    selectedNode.sourceLineSpan?.[0],
                  )
                }
              >
                {selectedNode.sourceLocator}
                {selectedNode.sourceLineSpan ? `:${selectedNode.sourceLineSpan[0]}` : ""}
              </Button>
            )}
            {onWhyInstalled && (
              <Button variant="secondary" onClick={() => onWhyInstalled(selectedNode)}>
                Why installed?
              </Button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
