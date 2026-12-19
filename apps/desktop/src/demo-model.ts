import type {
  EdgeKind,
  ProtocolEnvelope,
  ScanReport,
} from "@philon-radar/contracts";
import type { DemoCaseId } from "./bridge.js";

export const CASE_LABELS: Record<DemoCaseId, string> = {
  A: "A · Original lockfile",
  B: "B · Runtime updated",
  C: "C · Both updated",
  D: "D · Lookup interrupted",
};

export interface DemoTreeRow {
  readonly key: string;
  readonly depth: number;
  readonly packageName: string;
  readonly version: string;
  readonly scope: "Project" | "Runtime" | "Dev / CI";
  readonly directParent: string | null;
  readonly ecosystem: string;
  readonly status: "none" | "affected" | "patched" | "unverified";
  readonly advisoryId: string | null;
  readonly advisoryAliases: readonly string[];
  readonly referenceUrl: string | null;
  readonly locator: string;
  readonly fixedVersion: string | null;
  readonly queryKey: string | null;
  readonly observedVersion: string | null;
  readonly observationLabel: string;
}

function scopeLabel(kind: EdgeKind | null, isDev: boolean): "Project" | "Runtime" | "Dev / CI" {
  if (kind === null) return "Project";
  if (kind === "dev" || isDev) return "Dev / CI";
  return "Runtime";
}

function fixedVersionFor(report: ScanReport, advisoryId: string | null): string | null {
  if (!advisoryId) return null;
  const adv = report.advisories.find((a) => a.id === advisoryId);
  if (!adv) return null;
  for (const aff of adv.affected) {
    for (const r of aff.ranges) {
      for (const ev of r.events) {
        if (ev.fixed) return ev.fixed;
      }
    }
  }
  return null;
}

/** Projects a real Rust ScanReport envelope into flat indented rows for the Dependencies explorer. */
export function buildDemoTreeRows(envelope: ProtocolEnvelope<ScanReport>): DemoTreeRow[] {
  const report = envelope.payload;
  const occById = new Map(report.occurrences.map((o) => [o.id, o]));
  const root = report.occurrences.find((o) => o.relativeLocator === "");
  if (!root) return [];

  const rows: DemoTreeRow[] = [
    {
      key: `root:${root.canonicalName}`,
      depth: 0,
      packageName: root.canonicalName,
      version: root.version.kind === "exact" ? root.version.value : "unresolved",
      scope: "Project",
      directParent: null,
      ecosystem: root.ecosystem,
      status: "none",
      advisoryId: null,
      advisoryAliases: [],
      referenceUrl: null,
      locator: root.relativeLocator || "package-lock.json",
      fixedVersion: null,
      queryKey: null,
      observedVersion: null,
      observationLabel: "Not checked",
    },
  ];

  // Index affected and unknown occurrence IDs from real findings.
  const affectedByOcc = new Map<string, { advisoryId: string; aliases: readonly string[]; refUrl: string | null }>();
  const unverifiedOccs = new Set<string>();

  for (const f of report.findings) {
    const adv = report.advisories.find((a) => a.id === f.advisoryId);
    const refUrl = adv?.references[0]?.url ?? null;
    if (f.evidenceState === "affected") {
      for (const id of f.affectedOccurrenceIds) {
        affectedByOcc.set(id, {
          advisoryId: f.advisoryId,
          aliases: f.aliases,
          refUrl,
        });
      }
    }
    if (f.evidenceState === "unverified") {
      for (const p of f.unknownPaths) {
        const last = p.occurrenceIds[p.occurrenceIds.length - 1];
        if (last) unverifiedOccs.add(last);
      }
    }
  }

  const rootEdges = report.edges
    .filter((e) => e.parentId === root.id && e.target.kind === "occurrence")
    .sort((a, b) => a.requestedName.localeCompare(b.requestedName));

  for (const topEdge of rootEdges) {
    if (topEdge.target.kind !== "occurrence") continue;
    const parentOcc = occById.get(topEdge.target.id);
    if (!parentOcc) continue;

    rows.push({
      key: `parent:${parentOcc.canonicalName}`,
      depth: 1,
      packageName: parentOcc.canonicalName,
      version: parentOcc.version.kind === "exact" ? parentOcc.version.value : "unresolved",
      scope: scopeLabel(topEdge.kind, parentOcc.isDev),
      directParent: parentOcc.canonicalName,
      ecosystem: parentOcc.ecosystem,
      status: "none",
      advisoryId: null,
      advisoryAliases: [],
      referenceUrl: null,
      locator: parentOcc.relativeLocator,
      fixedVersion: null,
      queryKey: null,
      observedVersion: null,
      observationLabel: "Not checked",
    });

    const childEdges = report.edges
      .filter((e) => e.parentId === parentOcc.id && e.target.kind === "occurrence")
      .sort((a, b) => a.requestedName.localeCompare(b.requestedName));

    for (const childEdge of childEdges) {
      if (childEdge.target.kind !== "occurrence") continue;
      const childOcc = occById.get(childEdge.target.id);
      if (!childOcc) continue;

      const version = childOcc.version.kind === "exact" ? childOcc.version.value : "unresolved";
      const qk = `${childOcc.ecosystem}/${childOcc.canonicalName}@${version}`;
      const covEntry = envelope.coverage.entries.find((e) => e.queryKey === qk);
      const hit = affectedByOcc.get(childOcc.id);
      const isUnverified = unverifiedOccs.has(childOcc.id) || covEntry?.status === "failed";

      let status: DemoTreeRow["status"] = "none";
      if (isUnverified) {
        status = "unverified";
      } else if (hit) {
        status = "affected";
      } else if (covEntry?.status === "checked") {
        status = "patched";
      }

      // If this row is patched or unverified, preserve advisory context from the scan's known advisory when available.
      const advObj = report.advisories[0] ?? null;
      const advisoryId = hit?.advisoryId ?? (status !== "none" ? advObj?.id ?? null : null);
      const aliases = hit?.aliases ?? (status !== "none" ? advObj?.aliases ?? [] : []);
      const refUrl = hit?.refUrl ?? (status !== "none" ? advObj?.references[0]?.url ?? null : null);

      rows.push({
        key: `path:${parentOcc.canonicalName}:${childOcc.canonicalName}`,
        depth: 2,
        packageName: childOcc.canonicalName,
        version,
        scope: scopeLabel(topEdge.kind, parentOcc.isDev || childOcc.isDev),
        directParent: parentOcc.canonicalName,
        ecosystem: childOcc.ecosystem,
        status,
        advisoryId,
        advisoryAliases: aliases,
        referenceUrl: refUrl,
        locator: childOcc.relativeLocator,
        fixedVersion: fixedVersionFor(report, advisoryId),
        queryKey: qk,
        observedVersion: childOcc.observation?.installedVersion ?? null,
        observationLabel: childOcc.observation?.status === "matched"
          ? "Matches lockfile"
          : childOcc.observation?.status === "different"
            ? `Drift (${childOcc.observation.installedVersion ?? "unknown"})`
            : childOcc.observation?.status === "not_found_in_scope"
              ? "Not found in scope"
              : childOcc.observation?.status === "unreadable"
                ? "Unreadable"
                : "Not checked",
      });
    }
  }

  return rows;
}

export function findRetryableLookupKey(envelope: ProtocolEnvelope<ScanReport>): string | null {
  const entry = envelope.coverage.entries.find((e) => e.status === "failed" && e.retryable);
  return entry?.queryKey ?? null;
}

export function findPrimaryAdvisoryLabel(envelope: ProtocolEnvelope<ScanReport>): string {
  const adv = envelope.payload.advisories[0];
  if (adv) {
    return adv.aliases[0] ?? adv.id;
  }
  return "GHSA-35jh-r3h4-6jhm";
}
