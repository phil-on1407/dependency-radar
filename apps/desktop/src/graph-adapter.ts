import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import type {
  LayoutGraphEdge,
  LayoutGraphNode,
  WhyInstalledGraphData,
  WhyInstalledPathItem,
} from "@philon-radar/ui";

/**
 * Mirrors crates/core/src/graph.rs `build_why_installed_graph` for browser/desktop rendering.
 * Traverses reverse edges from `selectedOccurrenceId`, shortest path first, preserving pathId parity.
 */
export function buildWhyInstalledFromEnvelope(
  envelope: ProtocolEnvelope<ScanReport>,
  selectedOccurrenceId: string,
  maxPaths = 6,
  maxNodes = 40,
): WhyInstalledGraphData {
  const report = envelope.payload;
  const occById = new Map(report.occurrences.map((o) => [o.id, o]));
  const incoming = new Map<string, Array<(typeof report.edges)[number]>>();
  const inDegree = new Map<string, number>();

  for (const e of report.edges) {
    if (e.target.kind !== "occurrence") continue;
    if (!occById.has(e.target.id) || !occById.has(e.parentId)) continue;
    const list = incoming.get(e.target.id) ?? [];
    list.push(e);
    incoming.set(e.target.id, list);
    inDegree.set(e.target.id, (inDegree.get(e.target.id) ?? 0) + 1);
  }

  for (const list of incoming.values()) {
    list.sort(
      (a, b) =>
        a.parentId.localeCompare(b.parentId) || a.requestedName.localeCompare(b.requestedName),
    );
  }

  const target = occById.get(selectedOccurrenceId);
  if (!target) {
    return {
      targetOccurrenceId: selectedOccurrenceId,
      nodes: [],
      edges: [],
      paths: [],
      nearestDirectParents: [],
      totalPathsFound: 0,
      returnedPaths: 0,
      omittedPaths: 0,
      truncatedNodes: 0,
      notice: "Selected occurrence was not found in this snapshot.",
    };
  }

  interface RevState {
    chain: string[];
    hasCycle: boolean;
    hasOptional: boolean;
    segEdges: Array<(typeof report.edges)[number] | null>;
  }

  const allPaths: WhyInstalledPathItem[] = [];
  const queue: RevState[] = [
    {
      chain: [target.id],
      hasCycle: false,
      hasOptional: target.isOptional,
      segEdges: [],
    },
  ];
  const hardCap = Math.max(100, maxPaths * 20);
  let expansions = 0;

  while (queue.length > 0) {
    const st = queue.shift();
    if (!st) break;
    expansions += 1;
    if (expansions > 2000 || allPaths.length >= hardCap) break;
    const current = st.chain[st.chain.length - 1];
    if (!current) continue;
    const parents = incoming.get(current) ?? [];
    const isRoot = parents.length === 0;

    const stop = isRoot || st.hasCycle || st.chain.length >= 16;
    if (stop || occById.get(current)?.relativeLocator === "") {
      const forwardIds = [...st.chain].reverse();
      const forwardEdges: Array<(typeof report.edges)[number] | null> = [
        null,
        ...[...st.segEdges].reverse(),
      ];
      const labels: string[] = [];
      const segments: string[] = [];
      for (let i = 0; i < forwardIds.length; i++) {
        const oid = forwardIds[i];
        if (!oid) continue;
        const occ = occById.get(oid);
        if (!occ) continue;
        const ver = occ.version.kind === "exact" ? occ.version.value : "unresolved";
        labels.push(`${occ.originalName}@${ver}`);
        const edge = forwardEdges[i];
        if (edge && (occ.originalName !== occ.canonicalName || edge.requestedName !== occ.canonicalName)) {
          segments.push(`${edge.requestedName}(${occ.canonicalName})@${ver}`);
        } else {
          segments.push(`${occ.canonicalName}@${ver}`);
        }
      }
      const ws = target.workspace || ".";
      const pathId = `path:${ws}:${segments.join(">")}`;
      const firstOcc = forwardIds[0] ? occById.get(forwardIds[0]) : undefined;
      const unknownOrigin = st.chain.length === 1 && Boolean(firstOcc?.relativeLocator) && isRoot;
      const directParent =
        forwardIds.length >= 2 && forwardIds[1]
          ? (occById.get(forwardIds[1])?.canonicalName ?? null)
          : null;

      if (!allPaths.some((p) => p.pathId === pathId)) {
        allPaths.push({
          pathId,
          occurrenceIds: forwardIds,
          labels,
          directParent,
          length: Math.max(0, forwardIds.length - 1),
          isShortest: false,
          hasCycle: st.hasCycle,
          hasOptional: st.hasOptional,
          unknownOrigin,
        });
      }
      if (stop) continue;
    }

    for (const edge of parents) {
      const cycle = st.chain.includes(edge.parentId);
      queue.push({
        chain: [...st.chain, edge.parentId],
        hasCycle: cycle,
        hasOptional: st.hasOptional || edge.kind === "optional",
        segEdges: [...st.segEdges, edge],
      });
    }
  }

  allPaths.sort((a, b) => a.length - b.length || a.pathId.localeCompare(b.pathId));
  const shortestLen = allPaths[0]?.length;
  const markedPaths = allPaths.map((p) => ({
    ...p,
    isShortest: shortestLen !== undefined && p.length === shortestLen,
  }));

  const totalPathsFound = markedPaths.length;
  const keptPaths = markedPaths.slice(0, Math.max(1, maxPaths));
  const omittedPaths = Math.max(0, totalPathsFound - keptPaths.length);

  const nodeIds = new Set<string>();
  const rankById = new Map<string, number>();
  const nearestParents = new Set<string>();
  for (const p of keptPaths) {
    if (p.directParent) nearestParents.add(p.directParent);
    p.occurrenceIds.forEach((oid, idx) => {
      nodeIds.add(oid);
      const prev = rankById.get(oid);
      rankById.set(oid, prev === undefined ? idx : Math.min(prev, idx));
    });
  }

  const allNodeIds = Array.from(nodeIds);
  const keptNodeIds = new Set(allNodeIds.slice(0, Math.max(1, maxNodes)));
  const truncatedNodes = Math.max(0, allNodeIds.length - keptNodeIds.size);

  const nodes: LayoutGraphNode[] = [];
  for (const oid of keptNodeIds) {
    const occ = occById.get(oid);
    if (!occ) continue;
    const deg = inDegree.get(oid) ?? 0;
    const ver = occ.version.kind === "exact" ? occ.version.value : "unresolved";
    nodes.push({
      id: occ.id,
      label: `${occ.originalName}@${ver}`,
      rank: rankById.get(oid) ?? 0,
      isTarget: occ.id === selectedOccurrenceId,
      isRoot: !occ.relativeLocator,
      isDirectParent: nearestParents.has(occ.canonicalName),
      isShared: deg > 1,
      isOptional: occ.isOptional,
      isUnknownOrigin: deg === 0 && Boolean(occ.relativeLocator),
    });
  }

  const edges: LayoutGraphEdge[] = [];
  const edgeSeen = new Set<string>();
  for (const e of report.edges) {
    if (e.target.kind !== "occurrence") continue;
    const key = `${e.parentId}->${e.target.id}`;
    if (!keptNodeIds.has(e.parentId) || !keptNodeIds.has(e.target.id) || edgeSeen.has(key)) continue;
    edgeSeen.add(key);
    const pr = rankById.get(e.parentId) ?? 0;
    const cr = rankById.get(e.target.id) ?? 0;
    const shared = (inDegree.get(e.target.id) ?? 0) > 1;
    edges.push({
      from: e.parentId,
      to: e.target.id,
      kind:
        cr <= pr
          ? "cycle"
          : e.kind === "optional"
            ? "optional"
            : shared
              ? "shared"
              : "normal",
      requestedRange: e.requestedRange,
    });
  }

  const notice =
    omittedPaths > 0 || truncatedNodes > 0
      ? `Showing ${keptPaths.length} of ${totalPathsFound} path(s) (${omittedPaths} omitted, ${truncatedNodes} node(s) bounded).`
      : keptPaths.some((p) => p.unknownOrigin)
        ? "Origin could not be traced back to the root manifest (disconnected occurrence)."
        : null;

  return {
    targetOccurrenceId: selectedOccurrenceId,
    nodes,
    edges,
    paths: keptPaths,
    nearestDirectParents: Array.from(nearestParents).sort(),
    totalPathsFound,
    returnedPaths: keptPaths.length,
    omittedPaths,
    truncatedNodes,
    notice,
  };
}
