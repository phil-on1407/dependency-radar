import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { ReportsView } from "./views/ReportsView.js";

const mockScan: ProtocolEnvelope<ScanReport> = {
  schemaVersion: "1.0.0",
  requestId: "r",
  scanId: "s",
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
      projectName: "demo",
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
      physicalOccurrences: 1,
      logicalRoutes: 1,
      affectedOccurrences: 1,
      affectedRoutes: 1,
      unknownRoutes: 0,
      pathCountIsLowerBound: false,
    },
    occurrences: [],
    edges: [],
    advisories: [],
    findings: [
      {
        id: "f1",
        projectKey: "p",
        ecosystem: "npm",
        canonicalPackage: "evil|pkg <script> /Users/CANARY_PATH sk-SECRET123",
        advisoryId: "GHSA-test",
        aliases: [],
        affectedVersions: ["1.0.0"],
        affectedOccurrenceIds: [],
        affectedPaths: [],
        unknownPaths: [],
        pathCountIsLowerBound: false,
        evidenceState: "affected",
        severity: { state: "unavailable", reason: "test" },
        patchCandidates: [],
        unknowns: [],
        reviewStatus: "open",
        localInstallationState: "not_checked",
      },
    ],
  },
  issues: [],
};

describe("ReportsView (Step 25)", () => {
  it("redacts paths and tokens, escapes Markdown markup and pipes, and toggles JSON round-trip", () => {
    render(<ReportsView envelope={mockScan} />);
    const preview = screen.getByLabelText("Export preview");
    expect(preview.textContent).not.toContain("CANARY_PATH");
    expect(preview.textContent).not.toContain("sk-SECRET123");
    expect(preview.textContent).toContain("\\|pkg");
    expect(preview.textContent).toContain("&lt;script&gt;");

    fireEvent.click(screen.getByRole("button", { name: "JSON" }));
    const parsed = JSON.parse(preview.textContent ?? "{}");
    expect(parsed.schemaVersion).toBe("1.0.0");
    expect(parsed.omissions.length).toBeGreaterThanOrEqual(2);
  });
});
