import type { Finding, ScanReport } from "@philon-radar/contracts";

export const levels = ["Critical", "High", "Medium", "Low", "Unknown"] as const;
export type Level = typeof levels[number];

export function severity(finding?: Finding): Level {
  const s = finding?.severity;
  if (s?.state !== "known") return "Unknown";
  if (typeof s.score === "number") {
    return s.score >= 9 ? "Critical" : s.score >= 7 ? "High" : s.score >= 4 ? "Medium" : "Low";
  }
  return levels.find(l => l.toLowerCase() === s.label?.toLowerCase()) ?? "Unknown";
}

export function fixFor(report: ScanReport, finding: Finding) {
  const advisory = report.advisories.find(a => a.id === finding.advisoryId);
  const fixes = new Set(advisory?.affected
    .filter(a => a.packageName === finding.canonicalPackage && a.ecosystem === finding.ecosystem)
    .flatMap(a => a.ranges.flatMap(r => r.events.flatMap(e => e.fixed ? [e.fixed] : []))));
  return fixes.size === 1 ? [...fixes][0] : undefined;
}
