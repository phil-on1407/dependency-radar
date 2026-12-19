import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  DEFAULT_BRAND,
  type ComparisonReport,
  type ProtocolEnvelope,
  type ScanReport,
} from "@philon-radar/contracts";
import { App } from "./App.js";
import type { DemoCaseId, DesktopBridge } from "./bridge.js";

function makeScanEnvelope(caseId: DemoCaseId): ProtocolEnvelope<ScanReport> {
  const isD = caseId === "D";
  const orderVer = caseId === "A" ? "4.17.20" : "4.17.21";
  const reportVer = caseId === "A" || caseId === "B" ? "4.17.20" : "4.17.21";
  const affectedRoutes = [
    ...(orderVer === "4.17.20" ? ["order-api"] : []),
    ...(reportVer === "4.17.20" ? ["report-builder"] : []),
  ];

  return {
    schemaVersion: "1.0.0",
    requestId: `req_demo_${caseId}`,
    scanId: `scan_demo_${caseId}`,
    status: isD ? "incomplete" : "completed",
    coverage: {
      scopeDescription: "npm/lodash",
      denominator: caseId === "B" ? 2 : 1,
      checkedCount: isD ? 0 : caseId === "B" ? 2 : 1,
      failedCount: isD ? 1 : 0,
      unresolvedCount: 0,
      unsupportedCount: 0,
      excludedCount: 2,
      staleCount: 0,
      notRequestedCount: 0,
      complete: !isD,
      entries: isD
        ? [
            {
              queryKey: "npm/lodash@4.17.21",
              ecosystem: "npm",
              packageName: "lodash",
              version: "4.17.21",
              status: "failed",
              reason: "Fixture lookup timeout for npm/lodash@4.17.21",
              retryable: true,
            },
          ]
        : [
            ...(orderVer === "4.17.20" || reportVer === "4.17.20"
              ? [
                  {
                    queryKey: "npm/lodash@4.17.20",
                    ecosystem: "npm",
                    packageName: "lodash",
                    version: "4.17.20",
                    status: "checked" as const,
                    retryable: false,
                  },
                ]
              : []),
            ...(orderVer === "4.17.21" || reportVer === "4.17.21"
              ? [
                  {
                    queryKey: "npm/lodash@4.17.21",
                    ecosystem: "npm",
                    packageName: "lodash",
                    version: "4.17.21",
                    status: "checked" as const,
                    retryable: false,
                  },
                ]
              : []),
          ],
      sources: [
        {
          sourceId: "fixture-scan-cases",
          displayName: "Synthetic Offline Fixture",
          revision: "sample-1",
          freshness: "synthetic_fixture",
          isSample: true,
        },
      ],
    },
    payload: {
      scan: {
        projectKey: `sample_${caseId}`,
        projectName: "shop-demo",
        scopeDescription: "npm/lodash",
        lockfileHashes: { "package-lock.json": "sha256:test" },
        parserVersion: "npm-v3/0.1.0",
        startedAt: "2025-08-12T00:00:00Z",
        endedAt: "2025-08-12T00:00:00Z",
        mode: "demo_fixture",
        isSample: true,
        canceled: false,
      },
      counts: {
        advisoryGroups: isD ? null : affectedRoutes.length > 0 ? 1 : 0,
        distinctAffectedVersions: isD ? null : affectedRoutes.length > 0 ? 1 : 0,
        physicalOccurrences: 5,
        logicalRoutes: 4,
        affectedOccurrences: isD ? 0 : affectedRoutes.length,
        affectedRoutes: isD ? 0 : affectedRoutes.length,
        unknownRoutes: isD ? 2 : 0,
        pathCountIsLowerBound: false,
      },
      occurrences: [
        {
          id: "occ_root",
          relativeLocator: "",
          workspace: ".",
          ecosystem: "npm",
          originalName: "shop-demo",
          canonicalName: "shop-demo",
          version: { kind: "exact", value: "0.1.0" },
          sourceClassification: "local_path",
          isDev: false,
          isOptional: false,
        },
        {
          id: "occ_order",
          relativeLocator: "node_modules/order-api",
          workspace: ".",
          ecosystem: "npm",
          originalName: "order-api",
          canonicalName: "order-api",
          version: { kind: "exact", value: "1.0.0" },
          sourceClassification: "private_or_internal",
          isDev: false,
          isOptional: false,
        },
        {
          id: "occ_order_lodash",
          relativeLocator: "node_modules/order-api/node_modules/lodash",
          workspace: ".",
          ecosystem: "npm",
          originalName: "lodash",
          canonicalName: "lodash",
          version: { kind: "exact", value: orderVer },
          sourceClassification: "public_registry",
          isDev: false,
          isOptional: false,
        },
        {
          id: "occ_report",
          relativeLocator: "node_modules/report-builder",
          workspace: ".",
          ecosystem: "npm",
          originalName: "report-builder",
          canonicalName: "report-builder",
          version: { kind: "exact", value: "1.0.0" },
          sourceClassification: "private_or_internal",
          isDev: true,
          isOptional: false,
        },
        {
          id: "occ_report_lodash",
          relativeLocator: "node_modules/report-builder/node_modules/lodash",
          workspace: ".",
          ecosystem: "npm",
          originalName: "lodash",
          canonicalName: "lodash",
          version: { kind: "exact", value: reportVer },
          sourceClassification: "public_registry",
          isDev: true,
          isOptional: false,
        },
      ],
      edges: [
        {
          parentId: "occ_root",
          target: { kind: "occurrence", id: "occ_order" },
          requestedName: "order-api",
          requestedRange: "1.0.0",
          kind: "runtime",
          sourceLocation: { file: "package-lock.json" },
          confidence: "exact",
        },
        {
          parentId: "occ_order",
          target: { kind: "occurrence", id: "occ_order_lodash" },
          requestedName: "lodash",
          requestedRange: "^4.17.20",
          kind: "runtime",
          sourceLocation: { file: "package-lock.json" },
          confidence: "exact",
        },
        {
          parentId: "occ_root",
          target: { kind: "occurrence", id: "occ_report" },
          requestedName: "report-builder",
          requestedRange: "1.0.0",
          kind: "dev",
          sourceLocation: { file: "package-lock.json" },
          confidence: "exact",
        },
        {
          parentId: "occ_report",
          target: { kind: "occurrence", id: "occ_report_lodash" },
          requestedName: "lodash",
          requestedRange: "^4.17.20",
          kind: "dev",
          sourceLocation: { file: "package-lock.json" },
          confidence: "exact",
        },
      ],
      advisories:
        affectedRoutes.length > 0 && !isD
          ? [
              {
                id: "GHSA-35jh-r3h4-6jhm",
                source: "fixture",
                aliases: ["CVE-2021-23337"],
                summary: "Synthetic fixture record",
                affected: [
                  {
                    ecosystem: "npm",
                    packageName: "lodash",
                    ranges: [{ type: "SEMVER", events: [{ introduced: "0" }, { fixed: "4.17.21" }] }],
                  },
                ],
                severities: [{ state: "unavailable", reason: "synthetic" }],
                references: [
                  {
                    type: "ADVISORY",
                    url: "https://github.com/advisories/GHSA-35jh-r3h4-6jhm",
                  },
                ],
                provenance: {
                  sourceId: "fixture-scan-cases",
                  revision: "sample-1",
                  isSample: true,
                  freshness: "synthetic_fixture",
                },
              },
            ]
          : [],
      findings: isD
        ? [
            {
              id: "fnd_unverified",
              projectKey: "sample_D",
              ecosystem: "npm",
              canonicalPackage: "lodash",
              advisoryId: "unverified-lookup",
              aliases: [],
              affectedVersions: [],
              affectedOccurrenceIds: [],
              affectedPaths: [],
              unknownPaths: [
                {
                  routeId: "r_order",
                  directParent: "order-api",
                  effectiveScope: "runtime",
                  steps: ["shop-demo", "order-api", "lodash"],
                  occurrenceIds: ["occ_root", "occ_order", "occ_order_lodash"],
                  truncated: false,
                },
                {
                  routeId: "r_report",
                  directParent: "report-builder",
                  effectiveScope: "dev",
                  steps: ["shop-demo", "report-builder", "lodash"],
                  occurrenceIds: ["occ_root", "occ_report", "occ_report_lodash"],
                  truncated: false,
                },
              ],
              pathCountIsLowerBound: false,
              evidenceState: "unverified",
              severity: { state: "unavailable", reason: "timeout" },
              patchCandidates: [],
              unknowns: ["timeout"],
              reviewStatus: "open",
              localInstallationState: "not_checked",
            },
          ]
        : affectedRoutes.length > 0
          ? [
              {
                id: "fnd_lodash",
                projectKey: `sample_${caseId}`,
                ecosystem: "npm",
                canonicalPackage: "lodash",
                advisoryId: "GHSA-35jh-r3h4-6jhm",
                aliases: ["CVE-2021-23337"],
                affectedVersions: ["4.17.20"],
                affectedOccurrenceIds: [
                  ...(orderVer === "4.17.20" ? ["occ_order_lodash"] : []),
                  ...(reportVer === "4.17.20" ? ["occ_report_lodash"] : []),
                ],
                affectedPaths: affectedRoutes.map((parent) => ({
                  routeId: `r_${parent}`,
                  directParent: parent,
                  effectiveScope: parent === "order-api" ? "runtime" : "dev",
                  steps: ["shop-demo", parent, "lodash"],
                  occurrenceIds: [
                    "occ_root",
                    parent === "order-api" ? "occ_order" : "occ_report",
                    parent === "order-api" ? "occ_order_lodash" : "occ_report_lodash",
                  ],
                  truncated: false,
                })),
                unknownPaths: [],
                pathCountIsLowerBound: false,
                evidenceState: "affected",
                severity: { state: "unavailable", reason: "synthetic" },
                patchCandidates: [],
                unknowns: [],
                reviewStatus: "open",
                localInstallationState: "not_checked",
              },
            ]
          : [],
    },
    issues: [],
  };
}

function makeCompareEnvelope(
  from: DemoCaseId,
  to: DemoCaseId,
): ProtocolEnvelope<ComparisonReport> {
  const target = makeScanEnvelope(to);
  const outcome =
    to === "D"
      ? "unverified"
      : to === "C"
        ? "resolved_in_lockfile"
        : "remaining";

  return {
    schemaVersion: "1.0.0",
    requestId: `cmp_${from}_${to}`,
    scanId: target.scanId,
    status: target.status,
    coverage: target.coverage,
    payload: {
      baselineScanId: `scan_demo_${from}`,
      targetScanId: target.scanId,
      baselineLabel: from,
      targetLabel: to,
      equivalentScope: true,
      sourceRevisions: { "baseline:fixture": "sample-1", "target:fixture": "sample-1" },
      overallOutcome: outcome,
      groups: [
        {
          ecosystem: "npm",
          canonicalPackage: "lodash",
          advisoryId: "GHSA-35jh-r3h4-6jhm",
          aliases: ["CVE-2021-23337"],
          outcome,
          baselineAffectedRoutes: ["order-api", "report-builder"],
          targetAffectedRoutes: outcome === "remaining" ? ["report-builder"] : [],
          resolvedRoutes: outcome === "resolved_in_lockfile" ? ["report-builder"] : ["order-api"],
          introducedRoutes: [],
          targetUnknownRoutes: outcome === "unverified" ? ["order-api", "report-builder"] : [],
          reason: outcome,
        },
      ],
      sourceChanges: [],
      localDriftNotes: [],
    },
    issues: [],
  };
}

describe("Offline desktop demo journey (B -> report-builder -> C -> D)", () => {
  it("walks from B to report-builder, compares C as resolved, and keeps D unverified with retry", async () => {
    const demoScan = vi.fn(async (caseId: DemoCaseId, _retryKey?: string) =>
      makeScanEnvelope(caseId),
    );
    const demoCompare = vi.fn(async (from: DemoCaseId, to: DemoCaseId) =>
      makeCompareEnvelope(from, to),
    );
    const bridge: DesktopBridge = {
      async getAppInfo() {
        return {
          brand: DEFAULT_BRAND,
          version: "0.1.0",
          protocolMajor: 1,
          protocolSchemaVersion: "1.0.0",
          localOnlyDefault: true,
        };
      },
      demoScan,
      demoCompare,
    };

    render(<App bridge={bridge} />);

    // 1. Open sample explicitly (starts at B with persistent sample label).
    fireEvent.click(screen.getAllByRole("button", { name: "Open sample" })[0] as HTMLElement);
    expect(await screen.findByText("Sample project")).toBeInTheDocument();
    expect(await screen.findByText("1 of 2 paths still uses an affected version")).toBeInTheDocument();

    // 2. Navigate to Dependencies and confirm report-builder is selected in inspector.
    fireEvent.click(screen.getByRole("button", { name: "Review findings" }));
    expect(await screen.findByText("lodash@4.17.20")).toBeInTheDocument();
    expect(screen.getByText("1 path(s) still affected")).toBeInTheDocument();

    // Keyboard arrow navigation works inside the listbox.
    const reportRow = document.querySelector<HTMLButtonElement>(
      '[data-row-key="path:report-builder:lodash"]',
    );
    expect(reportRow).not.toBeNull();
    fireEvent.keyDown(reportRow as HTMLButtonElement, { key: "Enter" });
    expect(screen.getByRole("complementary", { name: "Risk inspector" })).toHaveTextContent(
      "report-builder",
    );

    // 3. Compare B with C -> Resolved in lockfile.
    fireEvent.click(screen.getByRole("button", { name: "Compare B with C" }));
    expect(await screen.findByText("Resolved in lockfile")).toBeInTheDocument();
    expect(screen.queryByText("Unverified")).not.toBeInTheDocument();

    // 4. Switch Compared with to D -> Unverified (zero Resolved labels) + Retry lookup works.
    fireEvent.change(screen.getByLabelText("Compared with"), { target: { value: "D" } });
    expect(await screen.findByText("One version could not be checked")).toBeInTheDocument();
    expect(screen.queryByText("Resolved in lockfile")).not.toBeInTheDocument();
    expect(screen.getAllByText("Unverified").length).toBeGreaterThanOrEqual(2);

    fireEvent.click(screen.getAllByRole("button", { name: "Retry lookup" })[0] as HTMLElement);
    await waitFor(() => {
      expect(demoScan).toHaveBeenCalledWith("D", "npm/lodash@4.17.21");
    });
  });
});
