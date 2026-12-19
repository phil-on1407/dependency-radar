import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import type { DependencyTreeNode } from "@philon-radar/ui";

/**
 * Mirrors crates/core/src/tree.rs `build_dependency_tree` for live browser/desktop rendering.
 * Preserves stable path IDs, physical copies, shared nodes, and cycle termination.
 */
export function buildTreeNodesFromScanEnvelope(
  envelope: ProtocolEnvelope<ScanReport>,
  maxNodes = 2500,
): {
  nodes: DependencyTreeNode[];
  totalCount: number;
  truncated: boolean;
  lowerBoundNote: string | null;
} {
  const report = envelope.payload;
  const occById = new Map(report.occurrences.map((o) => [o.id, o]));
  const childrenByParent = new Map<string, Array<(typeof report.edges)[number]>>();
  const inDegree = new Map<string, number>();

  for (const edge of report.edges) {
    if (edge.target.kind !== "occurrence") continue;
    if (!occById.has(edge.target.id)) continue;
    const list = childrenByParent.get(edge.parentId) ?? [];
    list.push(edge);
    childrenByParent.set(edge.parentId, list);
    inDegree.set(edge.target.id, (inDegree.get(edge.target.id) ?? 0) + 1);
  }

  for (const list of childrenByParent.values()) {
    list.sort((a, b) => {
      const aId = a.target.kind === "occurrence" ? a.target.id : "";
      const bId = b.target.kind === "occurrence" ? b.target.id : "";
      return a.requestedName.localeCompare(b.requestedName) || aId.localeCompare(bId);
    });
  }

  const statusByOcc = new Map<string, { status: string; advisories: Set<string> }>();
  for (const f of report.findings) {
    const label =
      f.evidenceState === "affected"
        ? "affected"
        : f.evidenceState === "unverified"
          ? "unverified"
          : f.evidenceState === "clean_verified"
            ? "patched"
            : "unknown";
    for (const oid of f.affectedOccurrenceIds) {
      const cur = statusByOcc.get(oid) ?? { status: label, advisories: new Set<string>() };
      if (label === "affected") cur.status = "affected";
      else if (cur.status !== "affected" && label === "unverified") cur.status = "unverified";
      cur.advisories.add(f.advisoryId);
      for (const alias of f.aliases) cur.advisories.add(alias);
      statusByOcc.set(oid, cur);
    }
    for (const p of f.unknownPaths) {
      const leaf = p.occurrenceIds[p.occurrenceIds.length - 1];
      if (!leaf) continue;
      const cur = statusByOcc.get(leaf) ?? { status: "unverified", advisories: new Set<string>() };
      if (cur.status !== "affected") cur.status = "unverified";
      if (f.advisoryId) cur.advisories.add(f.advisoryId);
      statusByOcc.set(leaf, cur);
    }
  }

  let roots = report.occurrences.filter((o) => !o.relativeLocator || (inDegree.get(o.id) ?? 0) === 0);
  roots.sort((a, b) => a.workspace.localeCompare(b.workspace) || a.id.localeCompare(b.id));
  if (roots.length === 0 && report.occurrences[0]) {
    roots = [report.occurrences[0]];
  }

  const nodes: DependencyTreeNode[] = [];
  let totalCount = 0;
  let truncated = false;

  interface Frame {
    occId: string;
    parentPathId: string | null;
    segments: string[];
    depth: number;
    edgeKind: string | null;
    alias: string | null;
    sourceLocator: string | null;
    sourceLineSpan: readonly [number, number] | null;
    ancestors: Set<string>;
    isCycle: boolean;
  }

  const stack: Frame[] = [];
  for (let i = roots.length - 1; i >= 0; i--) {
    const r = roots[i];
    if (!r) continue;
    const ver = r.version.kind === "exact" ? r.version.value : "unresolved";
    stack.push({
      occId: r.id,
      parentPathId: null,
      segments: [`${r.canonicalName}@${ver}`],
      depth: 0,
      edgeKind: null,
      alias: null,
      sourceLocator: null,
      sourceLineSpan: null,
      ancestors: new Set([r.id]),
      isCycle: false,
    });
  }

  while (stack.length > 0) {
    const frame = stack.pop();
    if (!frame) break;
    totalCount += 1;
    if (nodes.length >= maxNodes) {
      truncated = true;
      continue;
    }
    const occ = occById.get(frame.occId);
    if (!occ) continue;
    const ws = occ.workspace || ".";
    const pathId = `path:${ws}:${frame.segments.join(">")}`;
    const ver = occ.version.kind === "exact" ? occ.version.value : "unresolved";
    const kids = frame.isCycle ? [] : (childrenByParent.get(occ.id) ?? []);
    const st = statusByOcc.get(occ.id);
    const scope =
      occ.isDev || frame.edgeKind === "dev" || frame.edgeKind === "build"
        ? "Dev / CI"
        : frame.edgeKind === "optional"
          ? "Optional"
          : "Runtime";

    nodes.push({
      pathId,
      occurrenceId: occ.id,
      parentPathId: frame.parentPathId,
      workspace: ws,
      packageName: frame.alias ?? occ.originalName,
      canonicalName: occ.canonicalName,
      version: ver,
      alias: frame.alias,
      depth: frame.depth,
      directOrTransitive:
        frame.depth === 0 ? "root" : frame.depth === 1 ? "direct" : "transitive",
      scope,
      status: st?.status ?? "none",
      advisoryIds: st ? Array.from(st.advisories) : [],
      childCount: kids.length,
      sourceLocator: frame.sourceLocator,
      sourceLineSpan: frame.sourceLineSpan,
      isCycle: frame.isCycle,
      isShared: (inDegree.get(occ.id) ?? 0) > 1,
      isOptional: occ.isOptional || frame.edgeKind === "optional",
    });

    for (let i = kids.length - 1; i >= 0; i--) {
      const edge = kids[i];
      if (!edge || edge.target.kind !== "occurrence") continue;
      const child = occById.get(edge.target.id);
      if (!child) continue;
      const childVer = child.version.kind === "exact" ? child.version.value : "unresolved";
      const seg =
        child.originalName !== child.canonicalName || edge.requestedName !== child.canonicalName
          ? `${edge.requestedName}(${child.canonicalName})@${childVer}`
          : `${child.canonicalName}@${childVer}`;
      const nextAnc = new Set(frame.ancestors);
      nextAnc.add(child.id);
      stack.push({
        occId: child.id,
        parentPathId: pathId,
        segments: [...frame.segments, seg],
        depth: frame.depth + 1,
        edgeKind: frame.edgeKind === "dev" || frame.edgeKind === "optional" ? frame.edgeKind : edge.kind,
        alias: edge.requestedName !== child.canonicalName ? edge.requestedName : null,
        sourceLocator: edge.sourceLocation.file,
        sourceLineSpan: edge.sourceLocation.line
          ? [edge.sourceLocation.line, edge.sourceLocation.line]
          : null,
        ancestors: nextAnc,
        isCycle: frame.ancestors.has(child.id),
      });
    }
  }

  return {
    nodes,
    totalCount,
    truncated,
    lowerBoundNote: truncated
      ? `Showing first ${nodes.length} of at least ${totalCount} tree path nodes (bounded view).`
      : null,
  };
}
