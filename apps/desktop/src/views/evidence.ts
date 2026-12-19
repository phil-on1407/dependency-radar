import type { CoverageSummary, Finding } from "@philon-radar/contracts";

export const levels = ["Critical", "High", "Medium", "Low", "Unknown", "None"] as const;
export type Level = typeof levels[number];

export function severity(finding?: Finding): Level {
  const s = finding?.severity;
  if (s?.state !== "known") return "Unknown";
  if (typeof s.score === "number") {
    if (!Number.isFinite(s.score) || s.score < 0 || s.score > 10) return "Unknown";
    if (s.score === 0) return "None";
    return s.score >= 9 ? "Critical" : s.score >= 7 ? "High" : s.score >= 4 ? "Medium" : "Low";
  }
  return levels.find(l => l.toLowerCase() === s.label?.toLowerCase()) ?? "Unknown";
}

export function severityDetail(f: Finding) {
  const s = f.severity;
  if (s.state !== "known") return "Unknown · " + s.reason;
  const band = severity(f);
  if (band === "Unknown") return "Unknown · No supported score or severity label";
  if (s.score === undefined) return band;
  const scheme = s.label?.startsWith("CVSS:") ? s.label.split("/")[0]?.replace(":", " ") : s.scheme;
  return `${band} · ${scheme} · ${s.score.toFixed(1)}`;
}

export function fixFor(finding: Finding) {
  const fixes = new Set(finding.patchCandidates
    .filter(c => c.packageName === finding.canonicalPackage)
    .map(c => c.targetVersion));
  return fixes.size === 1 ? [...fixes][0] : undefined;
}

// Older snapshots included parser errors in the query denominator.
export function lookupCounts(coverage: CoverageSummary) {
  const pending = coverage.entries.filter(e => e.status === "unresolved").length;
  const total = coverage.entries.length
    ? coverage.checkedCount + coverage.failedCount + pending
    : coverage.denominator;
  const unresolved = Math.max(0, coverage.unresolvedCount - pending);
  return {pending, total, unresolved};
}

export function findingWorkspaces(f: Finding, occurrences: ReadonlyMap<string,{workspace:string}>) {
  const names = new Set<string>();
  for (const path of [...f.affectedPaths, ...f.unknownPaths]) {
    const root = occurrences.get(path.occurrenceIds[0] ?? "");
    if (root) names.add(root.workspace || ".");
  }
  if (!names.size) {
    for (const id of f.affectedOccurrenceIds) names.add(occurrences.get(id)?.workspace || ".");
  }
  return names.size ? [...names].sort() : ["."];
}
