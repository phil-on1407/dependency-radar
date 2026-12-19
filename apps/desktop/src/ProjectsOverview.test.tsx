import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_BRAND, type AppInfo, type ProtocolEnvelope, type ScanReport } from "@philon-radar/contracts";
import { App } from "./App.js";
import type { DesktopBridge, LoadedProjectSnapshot, ProjectListItem } from "./bridge.js";

const mockInfo: AppInfo = {
  version: "0.1.0",
  protocolMajor: 1,
  protocolSchemaVersion: "1.0.0",
  localOnlyDefault: true,
  brand: DEFAULT_BRAND,
};

function makeLocalOnlyZeroCoverageScan(projectKey: string, name: string): ProtocolEnvelope<ScanReport> {
  return {
    schemaVersion: "1.0",
    requestId: `req-${projectKey}`,
    scanId: `scan-${projectKey}`,
    status: "incomplete",
    coverage: {
      scopeDescription: "npm",
      denominator: 3,
      checkedCount: 0,
      failedCount: 0,
      unresolvedCount: 1,
      unsupportedCount: 0,
      excludedCount: 2,
      staleCount: 0,
      notRequestedCount: 2,
      complete: false,
      entries: [],
      sources: [],
    },
    payload: {
      scan: {
        projectKey,
        projectName: name,
        scopeDescription: "npm",
        lockfileHashes: {},
        parserVersion: "npm-v2-v3/0.2.0",
        startedAt: "2026-12-19T00:00:00Z",
        endedAt: "2026-12-19T00:00:02Z",
        mode: "local_only",
        isSample: false,
        canceled: false,
      },
      counts: {
        advisoryGroups: null,
        distinctAffectedVersions: null,
        physicalOccurrences: 3,
        logicalRoutes: 3,
        affectedOccurrences: 0,
        affectedRoutes: 0,
        unknownRoutes: 3,
        pathCountIsLowerBound: false,
      },
      occurrences: [],
      edges: [],
      advisories: [],
      findings: [],
    },
    issues: [],
  };
}

describe("Projects and Overview workflow (Step 18)", () => {
  it("renders quiet first launch with Open project, Try sample, and zero findings at 0% coverage never looks clean", async () => {
    const recent: ProjectListItem[] = [
      {
        projectKey: "proj-alpha",
        displayName: "alpha-web",
        rootExists: false,
        scanMode: "local_only",
        lastScan: {
          scanId: "scan-alpha",
          projectKey: "proj-alpha",
          status: "incomplete",
          mode: "local_only",
          complete: false,
          isLatestGood: true,
          startedAt: "2026-12-19T00:00:00Z",
          endedAt: "2026-12-19T00:00:02Z",
        },
        updatedAt: "2026-12-19T00:00:02Z",
      },
    ];

    const relocateMock = vi.fn().mockResolvedValue({});
    const removeMock = vi.fn().mockResolvedValue(true);
    const loadSnapshotMock = vi.fn().mockResolvedValue({
      projectKey: "proj-alpha",
      displayName: "alpha-web",
      rootExists: false,
      scanMode: "local_only",
      filtersJson: JSON.stringify({ scopeFilter: "Runtime" }),
      snapshot: makeLocalOnlyZeroCoverageScan("proj-alpha", "alpha-web"),
    } satisfies LoadedProjectSnapshot);

    const bridge: DesktopBridge = {
      getAppInfo: async () => mockInfo,
      demoScan: vi.fn(),
      demoCompare: vi.fn(),
      listProjects: async () => recent,
      loadProjectSnapshot: loadSnapshotMock,
      relocateProject: relocateMock,
      removeProject: removeMock,
      saveProjectFilters: vi.fn().mockResolvedValue(undefined),
    };

    render(<App bridge={bridge} />);

    // First launch shows Open project, Try sample, and vanished root badge.
    expect(await screen.findByRole("button", { name: "Open project" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Try sample" })).toBeTruthy();
    expect(screen.getByText("Root missing")).toBeTruthy();

    // Relocate root workflow.
    fireEvent.click(screen.getByRole("button", { name: "Relocate root" }));
    const relocateInput = screen.getByLabelText("New root path for alpha-web");
    fireEvent.change(relocateInput, { target: { value: "/moved/alpha-web" } });
    fireEvent.click(screen.getByRole("button", { name: /Validate & save/i }));
    await waitFor(() => expect(relocateMock).toHaveBeenCalledWith("proj-alpha", "/moved/alpha-web"));

    // Open saved project with 0 findings and 0% coverage -> MUST show warning, never clean banner.
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(await screen.findByText("Advisory data has not been checked")).toBeTruthy();
    expect(screen.getByText(/0 of 3 lookup key\(s\) were checked/i)).toBeTruthy();
    expect(screen.queryByText(/No matches in the checked packages/i)).toBeNull();
    expect(screen.getByRole("button", { name: "Unresolved (1)" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Excluded (2)" })).toBeTruthy();
  });

  it("supports canceling a running scan and switching away without stale overwrite", async () => {
    let resolveScan!: (v: ProtocolEnvelope<ScanReport>) => void;
    const pendingScan = new Promise<ProtocolEnvelope<ScanReport>>((resolve) => {
      resolveScan = resolve;
    });
    const cancelMock = vi.fn().mockResolvedValue(true);

    const bridge: DesktopBridge = {
      getAppInfo: async () => mockInfo,
      demoScan: vi.fn(),
      demoCompare: vi.fn(),
      listProjects: async () => [],
      openProject: () => pendingScan,
      cancelScan: cancelMock,
    };

    render(<App bridge={bridge} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open project" }));
    const input = screen.getByLabelText("Local repository path");
    fireEvent.change(input, { target: { value: "/tmp/slow-repo" } });
    fireEvent.click(screen.getByRole("button", { name: "Scan locally" }));

    expect((await screen.findAllByRole("button", { name: "Cancel scan" })).length).toBeGreaterThan(0);

    // Navigation remains interactive while scanning.
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByRole("heading", { name: "Settings & Privacy" })).toBeTruthy();

    // Cancel scan and resolve late promise -> must NOT switch view or overwrite state.
    fireEvent.click(screen.getByRole("button", { name: "Cancel scan" }));
    await waitFor(() => expect(cancelMock).toHaveBeenCalledTimes(1));

    resolveScan(makeLocalOnlyZeroCoverageScan("proj-slow", "slow-repo"));
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.getByRole("heading", { name: "Settings & Privacy" })).toBeTruthy();
    expect(screen.queryByText("slow-repo")).toBeNull();
  });
});
