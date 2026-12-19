import { fixFor, severityDetail } from "./evidence.js";
import { useMemo } from "react";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { AlertTriangleIcon, Button, Callout, EmptyState, StatusBadge, filterSafeHttpsUrl } from "@philon-radar/ui";

export interface UpgradePlanGroupItem {
  directParent: string;
  targetPackage: string;
  currentVersions: string[];
  advisoryIds: string[];
  fixedVersion: string | null;
  severity: string;
  cves: string[];
  indirect: boolean;
  changeKind: "review_range" | "manifest_minor_or_patch" | "manifest_major" | "parent_blocked" | "upstream_no_fix";
  constraints: string[];
  blockers: string[];
  recheckNote: string;
  regressionAreas: string[];
  upstreamLinks: string[];
  touchedWorkspaces: string[];
}

export function buildPlanPreviewFromEnvelope(envelope: ProtocolEnvelope<ScanReport>): UpgradePlanGroupItem[] {
  const report = envelope.payload;
  const advById = new Map(report.advisories.map((a) => [a.id, a]));
  const occById = new Map(report.occurrences.map((o) => [o.id, o]));
  const grouped = new Map<string, UpgradePlanGroupItem>();

  for (const f of report.findings) {
    if (f.evidenceState !== "affected") continue;
    const adv = advById.get(f.advisoryId);
    const fixedVersion = fixFor(f) ?? null;
    const links = (adv?.references.map((r) => filterSafeHttpsUrl(r.url)) ?? []).filter(
      (u): u is string => u !== null,
    );

    const paths = f.affectedPaths.length > 0 ? f.affectedPaths : [];
    const parents = paths.length > 0 ? Array.from(new Set(paths.map((p) => p.directParent || f.canonicalPackage))) : [f.canonicalPackage];

    for (const parent of parents) {
      const key = `${parent}:${f.ecosystem}:${f.canonicalPackage}:${f.advisoryId}`;
      const existing = grouped.get(key) ?? {
        directParent: parent,
        targetPackage: f.canonicalPackage,
        currentVersions: [],
        advisoryIds: [],
        fixedVersion,
        severity:severityDetail(f),
        cves:f.aliases.filter(id=>id.startsWith("CVE-") && id!==f.advisoryId),
        indirect:paths.some(path=>path.directParent===parent && path.occurrenceIds.length>2),
        changeKind: fixedVersion ? "review_range" : "upstream_no_fix",
        constraints: [],
        blockers: [],
        recheckNote: "Estimate only. Check parent constraints and rescan after updating. The candidate has not been checked for other advisories.",
        regressionAreas: [],
        upstreamLinks: links,
        touchedWorkspaces: [],
      };
      for (const v of f.affectedVersions) {
        if (!existing.currentVersions.includes(v)) existing.currentVersions.push(v);
      }
      if (!existing.advisoryIds.includes(f.advisoryId)) existing.advisoryIds.push(f.advisoryId);

      // Check simple semver major change & parent edge ranges.
      const curVer = f.affectedVersions[0];
      const curMajor = curVer?.split(".")[0];
      const fixMajor = fixedVersion?.split(".")[0];
      if (fixedVersion && curMajor && fixMajor && curMajor !== fixMajor) {
        existing.changeKind = "manifest_major";
      }

      for (const p of paths.filter((item) => item.directParent === parent)) {
        const leafId = p.occurrenceIds[p.occurrenceIds.length - 1];
        const parentId = p.occurrenceIds.at(-2);
        const ws = occById.get(p.occurrenceIds[0] ?? "")?.workspace ?? ".";
        if (!existing.touchedWorkspaces.includes(ws)) existing.touchedWorkspaces.push(ws);
        const area = p.effectiveScope === "dev" || p.effectiveScope === "build"
          ? `CI / build tooling via '${parent}'`
          : `Runtime behavior via '${parent}'`;
        if (!existing.regressionAreas.includes(area)) existing.regressionAreas.push(area);
        for (const edge of report.edges) {
          if (edge.target.kind === "occurrence" && edge.target.id === leafId && edge.parentId === parentId) {
            const issuer = occById.get(edge.parentId)?.canonicalName ?? parent;
            const constraint = `${issuer} requests ${edge.requestedName} ${edge.requestedRange} (${edge.kind}, ${edge.sourceLocation.file})`;
            if (!existing.constraints.includes(constraint)) existing.constraints.push(constraint);
            const pin = f.ecosystem === "npm" && edge.requestedRange.match(/^=?(\d+\.\d+\.\d+)$/)?.[1];
            if (fixedVersion && pin && pin !== fixedVersion) {
              existing.changeKind = "parent_blocked";
              const msg = `Pinned range '${edge.requestedRange}' excludes ${fixedVersion}.`;
              if (!existing.blockers.includes(msg)) existing.blockers.push(msg);
            }
          }
        }
      }
      if (existing.touchedWorkspaces.length === 0) existing.touchedWorkspaces.push(".");
      grouped.set(key, existing);
    }
  }
  return Array.from(grouped.values());
}

export interface UpgradePlanViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
  findingId?: string | null;
  onOpenCompare: () => void;
}

export function UpgradePlanView({ envelope, findingId, onOpenCompare }: UpgradePlanViewProps) {
  const groups = useMemo(() => {
    const selected = envelope.payload.findings.find(f=>f.id===findingId);
    return buildPlanPreviewFromEnvelope(selected
      ? {...envelope, payload:{...envelope.payload, findings:[selected]}}
      : envelope);
  }, [envelope,findingId]);

  return (
    <div style={{ maxWidth: "900px", display: "flex", flexDirection: "column", gap: "16px" }}>
      <div>
        <h1 className="demo-heading">Review fixes</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Read-only estimated remediation grouped by direct parent. No project files or dependencies are modified, and no parent release version is invented.
        </p>
      </div>

      <Callout
        tone="warning"
        icon={<AlertTriangleIcon size={16} />}
        title="Estimates only — verify after upgrading"
        description="Proposed candidates are derived strictly from observed advisory fixed versions. Candidate recheck requires an approved advisory source or offline dataset."
        action={
          <Button variant="secondary" onClick={onOpenCompare}>
            Open Compare
          </Button>
        }
      />

      {groups.length === 0 ? (
        <EmptyState
          title="No affected findings to plan"
          description={
            envelope.coverage.complete
              ? "No affected findings are active in this snapshot."
              : "Coverage is incomplete; retry failed lookups before assuming no upgrades are needed."
          }
          action={
            <Button variant="secondary" onClick={onOpenCompare}>
              Compare snapshots
            </Button>
          }
        />
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: "12px" }}>
          {groups.map((g) => (
            <section
              key={`${g.directParent}:${g.targetPackage}:${g.advisoryIds.join(",")}`}
              style={{
                padding: "16px",
                border: "1px solid var(--radar-border)",
                borderRadius: "var(--radar-radius-panel)",
                background: "var(--radar-surface-subtle)",
                display: "flex",
                flexDirection: "column",
                gap: "8px",
              }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
                <div className="radar-mono" style={{ fontWeight: 600 }}>
                  {g.directParent} → {g.targetPackage} ({g.currentVersions.join(", ")})
                </div>
                <StatusBadge
                  tone={
                    g.changeKind === "review_range"
                      ? "unknown"
                      : g.changeKind === "upstream_no_fix" || g.changeKind === "parent_blocked"
                        ? "warning"
                        : "sample"
                  }
                >
                  {g.changeKind === "review_range"
                    ? "Review parent constraints"
                    : g.changeKind === "manifest_major"
                      ? "Major change required"
                      : g.changeKind === "parent_blocked"
                        ? "Blocked by parent range"
                        : g.changeKind === "upstream_no_fix"
                          ? "No single verified target"
                          : "Manifest change"}
                </StatusBadge>
              </div>
              <div style={{ fontSize: "13px" }}>
                <strong>Candidate target:</strong>{" "}
                <span className="radar-mono">{g.fixedVersion ?? "No verified fix established"}</span> ·{" "}
                <strong>Advisory:</strong>{" "}
                <span className="radar-mono">{g.advisoryIds.join(", ")}</span>
                {g.cves.length>0 && <span> · {g.cves.join(", ")}</span>} · {g.severity}
              </div>
              {g.fixedVersion ? <ol>
                <li>{g.indirect
                  ? g.blockers.length
                    ? `Update ${g.directParent} to a release that allows ${g.targetPackage} ${g.fixedVersion}. Verify that release with its maintainer.`
                    : `Check whether ${g.directParent} allows ${g.targetPackage} ${g.fixedVersion}. If blocked, review a compatible parent update.`
                  : `Check the manifest constraint for ${g.targetPackage} and allow the fixed version ${g.fixedVersion} if compatible.`}</li>
                <li>Regenerate the lockfile with your package manager. Check every affected path and run the relevant tests.</li>
                <li>Rescan and compare against this snapshot before closing the finding.</li>
              </ol> : <p>No unambiguous patch was reported for all these versions. Check the upstream advisory for a fix on each affected branch.</p>}
              {g.constraints.map(c=><div key={c} style={{overflowWrap:"anywhere"}}>{c}</div>)}
              {g.blockers.length > 0 && (
                <ul style={{ margin: "2px 0", paddingLeft: "18px", fontSize: "12px", color: "var(--radar-warning)" }}>
                  {g.blockers.map((b, i) => (
                    <li key={i}>{b}</li>
                  ))}
                </ul>
              )}
              <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
                <strong>Workspaces:</strong> {g.touchedWorkspaces.join(", ")} ·{" "}
                <strong>Regression areas:</strong> {g.regressionAreas.join("; ") || "Inspect affected package usage"}
              </div>
              <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>{g.recheckNote}</div>
              {g.upstreamLinks.length > 0 && (
                <div style={{ fontSize: "12px" }}>
                  <strong>Upstream:</strong>{" "}
                  {g.upstreamLinks.map((url) => (
                    <a key={url} href={url} target="_blank" rel="noreferrer" style={{ color: "var(--radar-primary)", marginRight: "10px" }}>
                      {url}
                    </a>
                  ))}
                </div>
              )}
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
