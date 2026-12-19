import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { UpgradePlanView } from "./views/UpgradePlanView.js";

function makeScanWithFinding(): ProtocolEnvelope<ScanReport> {
  return {
    schemaVersion: "1.0.0",
    requestId: "req",
    scanId: "scan",
    status: "completed",
    coverage: {
      scopeDescription: "npm",
      denominator: 1,
      checkedCount: 1,
      failedCount: 0,
      unresolvedCount: 0,
      unsupportedCount: 0,
      excludedCount: 0,
      staleCount: 0,
      notRequestedCount: 0,
      complete: true,
      entries: [],
      sources: [],
    },
    payload: {
      scan: {
        projectKey: "p",
        projectName: "shop-demo",
        scopeDescription: "npm",
        lockfileHashes: {},
        parserVersion: "npm-v3",
        startedAt: "2026-12-19T00:00:00Z",
        endedAt: "2026-12-19T00:00:00Z",
        mode: "demo_fixture",
        isSample: true,
        canceled: false,
      },
      counts: {
        advisoryGroups: 1,
        distinctAffectedVersions: 1,
        physicalOccurrences: 3,
        logicalRoutes: 2,
        affectedOccurrences: 1,
        affectedRoutes: 1,
        unknownRoutes: 0,
        pathCountIsLowerBound: false,
      },
      occurrences: [
        { id: "r", relativeLocator: "", workspace: ".", ecosystem: "npm", originalName: "shop", canonicalName: "shop", version: { kind: "exact", value: "1.0.0" }, sourceClassification: "local_path", isDev: false, isOptional: false },
        { id: "p", relativeLocator: "node_modules/report-builder", workspace: ".", ecosystem: "npm", originalName: "report-builder", canonicalName: "report-builder", version: { kind: "exact", value: "1.0.0" }, sourceClassification: "private_or_internal", isDev: true, isOptional: false },
        { id: "l", relativeLocator: "node_modules/report-builder/node_modules/lodash", workspace: ".", ecosystem: "npm", originalName: "lodash", canonicalName: "lodash", version: { kind: "exact", value: "4.17.20" }, sourceClassification: "public_registry", isDev: true, isOptional: false },
      ],
      edges: [
        { parentId: "p", target: { kind: "occurrence", id: "l" }, requestedName: "lodash", requestedRange: "=4.17.20", kind: "dev", sourceLocation: { file: "package-lock.json" }, confidence: "exact" },
      ],
      advisories: [
        {
          id: "GHSA-35jh-r3h4-6jhm",
          source: "fixture",
          aliases: ["CVE-2021-23337"],
          summary: "Synthetic test",
          affected: [{ ecosystem: "npm", packageName: "lodash", ranges: [{ type: "SEMVER", events: [{ introduced: "0" }, { fixed: "4.17.21" }] }] }],
          severities: [],
          references: [{ type: "ADVISORY", url: "https://github.com/advisories/GHSA-35jh-r3h4-6jhm" }],
          provenance: { sourceId: "fixture", revision: "1", isSample: true, freshness: "synthetic_fixture" },
        },
      ],
      findings: [
        {
          id: "f1",
          projectKey: "p",
          ecosystem: "npm",
          canonicalPackage: "lodash",
          advisoryId: "GHSA-35jh-r3h4-6jhm",
          aliases: ["CVE-2021-23337"],
          affectedVersions: ["4.17.20"],
          affectedOccurrenceIds: ["l"],
          affectedPaths: [{ routeId: "rt", directParent: "report-builder", effectiveScope: "dev", steps: ["shop", "report-builder", "lodash"], occurrenceIds: ["r", "p", "l"], truncated: false }],
          unknownPaths: [],
          pathCountIsLowerBound: false,
          evidenceState: "affected",
          severity: { state: "unavailable", reason: "test" },
          patchCandidates: [{directParent:"report-builder",packageName:"lodash",targetVersion:"4.17.21",isEstimate:true}],
          unknowns: [],
          reviewStatus: "open",
          localInstallationState: "not_checked",
        },
      ],
    },
    issues: [],
  };
}

describe("UpgradePlanView (Step 22)", () => {
  it("groups read-only remediation by direct parent and flags blocking pinned range without inventing releases", () => {
    render(<UpgradePlanView envelope={makeScanWithFinding()} onOpenCompare={vi.fn()} />);
    expect(screen.getByText(/report-builder → lodash/)).toBeInTheDocument();
    expect(screen.getByText("Blocked by parent range")).toBeInTheDocument();
    expect(screen.getByText(/CVE-2021-23337/)).toBeInTheDocument();
    expect(screen.getByText(/Update report-builder to a release that allows lodash 4.17.21/)).toBeTruthy();
    expect(screen.getByText(/Pinned range '=4.17.20' excludes 4.17.21/)).toBeInTheDocument();
    expect(screen.getByText(/no parent release version is invented/i)).toBeInTheDocument();
  });
});

it("shows only the immediate constraint on the chosen route and avoids guessing an unsupported range",()=>{
  const scan=makeScanWithFinding();
  const edge=scan.payload.edges[0];
  if(!edge) throw new Error("Missing edge");
  const envelope={...scan,payload:{...scan.payload,edges:[edge,{...edge,parentId:"r",requestedRange:"=4.0.0"}].map((e,i)=>i?e:{...e,requestedRange:"workspace:*"})}};
  render(<UpgradePlanView envelope={envelope} onOpenCompare={vi.fn()}/>);
  expect(screen.getByText(/report-builder requests lodash workspace:/)).toBeTruthy();
  expect(screen.queryByText(/4\.0\.0|Lockfile-only estimate|Blocked by parent range/)).toBeNull();
});
