import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { Sbom } from "./views/Sbom.js";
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

import {invoke} from "@tauri-apps/api/core";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

describe("ReportsView",()=>{
  it("distinguishes 1.6 export from local 1.7 comparison", async () => {
    const api = vi.mocked(invoke);
    const document = { bomFormat: "CycloneDX", specVersion: "1.7" };
    api.mockResolvedValueOnce({ graphComplete: false }).mockResolvedValueOnce({ specVersion: "1.6" });
    render(<Sbom scan={mockScan.payload} />);
    fireEvent.click(screen.getByText(/^CycloneDX/));
    expect(screen.getByText(/Compare a CycloneDX 1.6 or 1.7/)).toBeVisible();
    const input = screen.getByLabelText(/Compare build JSON/);
    expect(input).toBeDisabled();
    fireEvent.change(screen.getByLabelText("Artifact name"), { target: { value: "demo" } });
    const file = { size: 100, text: async () => JSON.stringify(document) };
    fireEvent.change(input, { target: { files: [file] } });
    const output = await screen.findByLabelText("SBOM result");
    expect(api).toHaveBeenLastCalledWith("sbom", { scan: mockScan.payload, artifact: "demo", document });
    expect(output).toHaveValue(JSON.stringify({ graphComplete: false }, null, 2));
    fireEvent.click(screen.getByRole("button", { name: "Generate SBOM" }));
    await waitFor(() => expect(output).toHaveValue(JSON.stringify({ specVersion: "1.6" }, null, 2)));
    expect(api).toHaveBeenLastCalledWith("sbom", { scan: mockScan.payload, artifact: "demo", document: null });
  });

  it("saves exactly the reviewed Rust preview, handles cancellation and denied writes",async()=>{
    const api=vi.mocked(invoke).mockReset();
    api.mockResolvedValueOnce([]).mockResolvedValueOnce("# Report").mockResolvedValueOnce('{"findings":[]}')
      .mockResolvedValueOnce('{"paths":["src/lib"]}').mockResolvedValueOnce(false)
      .mockRejectedValueOnce("Permission denied").mockResolvedValueOnce(true);
    render(<ReportsView envelope={mockScan}/>);
    const output=screen.getByLabelText("Export preview");
    await waitFor(()=>expect(output).toHaveTextContent("# Report"));
    fireEvent.click(screen.getByRole("button",{name:"JSON"}));
    await waitFor(()=>expect(output).toHaveTextContent("findings"));
    fireEvent.click(screen.getByLabelText(/Include relative/));
    await waitFor(()=>expect(output).toHaveTextContent("src/lib"));
    const save=screen.getByRole("button",{name:/Save report/});
    fireEvent.click(save);
    expect(await screen.findByText("Save canceled.")).toBeTruthy();
    expect(api).toHaveBeenLastCalledWith("write_report_export",{scanId:"s",format:"json",paths:true,decisions:false,baseline:null,preview:output.textContent});
    fireEvent.click(save);
    expect(await screen.findByText(/Permission denied/)).toBeTruthy();
    fireEvent.click(save);
    expect(await screen.findByText("Report saved.")).toBeTruthy();
  });
});
