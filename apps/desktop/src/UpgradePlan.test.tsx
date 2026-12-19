import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { invoke } from "@tauri-apps/api/core";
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
        mode: "authorized_online",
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

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

function response(status="allowed",checked=false) {
  const now=Math.floor(Date.now()/1000);
  return {
    plan:{ecosystem:"npm",package:"lodash",advisoryIds:["GHSA-35jh-r3h4-6jhm","SECOND"],cves:["CVE-2021-23337","CVE-2026-0001"],
      releases:[{current:"4.17.20",target:"4.17.21",advisoryIds:["GHSA-35jh-r3h4-6jhm","SECOND"],
        public:true,compatibility:status,major:false,parents:[{parent:"report-builder",range:status==="blocked"?"=4.17.20":status==="unknown"?"workspace:*":"^4.17.20",kind:"dev",file:"package-lock.json",workspace:".",status}]}]},
    keys:["npm/lodash@4.17.21"],checks:checked?{"4.17.21":{state:"clean_verified"}}:{},
    recommended:checked && status==="allowed"?["4.17.20"]:[],checkedAt:checked?now:null,expiresAt:checked?now+900:null,
  };
}

it("groups all CVEs without an outbound call and requires review before recommending",async()=>{
  vi.mocked(invoke).mockReset().mockResolvedValueOnce(response()).mockResolvedValueOnce(response("allowed",true));
  render(<UpgradePlanView envelope={makeScanWithFinding()} onOpenCompare={vi.fn()}/>);
  expect(await screen.findByText(/CVE-2026-0001/)).toBeTruthy();
  expect(screen.getByText(/CVE-2021-23337/)).toBeTruthy();
  expect(screen.getByText("npm/lodash@4.17.21")).toBeTruthy();
  expect(vi.mocked(invoke).mock.calls[0]?.[1]).toMatchObject({approved:null});
  expect(screen.queryByText("Recommended target")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Check targets with OSV"}));
  expect(await screen.findByText("Recommended target")).toBeTruthy();
  expect(vi.mocked(invoke).mock.calls[1]?.[1]).toMatchObject({approved:["npm/lodash@4.17.21"]});
});

it.each(["blocked","unknown"])("does not recommend a target with %s constraints even after a clean check",async(status)=>{
  vi.mocked(invoke).mockReset().mockResolvedValue(response(status,true));
  render(<UpgradePlanView envelope={makeScanWithFinding()} onOpenCompare={vi.fn()}/>);
  expect(await screen.findByText("report-builder")).toBeTruthy();
  expect(screen.getByText("shop → report-builder → lodash")).toBeTruthy();
  expect(screen.getByText(status==="blocked"?"=4.17.20":"workspace:*")).toBeTruthy();
  expect(screen.queryByText("Recommended target")).toBeNull();
  expect(screen.getByText(status==="blocked"?"Blocked by parent range":"Constraint review required")).toBeTruthy();
});

it("surfaces target advisories and does not call a failed retry safe",async()=>{
  const result={...response(),checks:{"4.17.21":{state:"has_other_advisories",advisory_ids:["GHSA-new-alert"]}}};
  vi.mocked(invoke).mockReset().mockResolvedValueOnce(result).mockRejectedValueOnce("Offline");
  render(<UpgradePlanView envelope={makeScanWithFinding()} onOpenCompare={vi.fn()}/>);
  expect(await screen.findByText(/GHSA-new-alert/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Check targets with OSV"}));
  expect(await screen.findByRole("alert")).toHaveTextContent("Offline");
  expect(screen.queryByText("Recommended target")).toBeNull();
});

it("rechecks offline without an online action and expires the recommendation",async()=>{
  const env=makeScanWithFinding();
  const checked={...response("allowed",true),expiresAt:(Date.now()+300)/1000};
  vi.mocked(invoke).mockReset().mockResolvedValueOnce(response()).mockResolvedValueOnce(checked);
  render(<UpgradePlanView envelope={{...env,payload:{...env.payload,scan:{...env.payload.scan,mode:"offline_index"}}}} onOpenCompare={vi.fn()}/>);
  fireEvent.click(await screen.findByRole("button",{name:"Check offline index"}));
  expect(screen.queryByRole("button",{name:"Check targets with OSV"})).toBeNull();
  expect(await screen.findByText("Recommended target")).toBeTruthy();
  expect(await screen.findByText(/Check expired/)).toBeTruthy();
  expect(screen.queryByText("Recommended target")).toBeNull();
});

it("uses the selected checked release in an opt-in AI preview with no automatic send",async()=>{
  vi.mocked(invoke).mockReset().mockImplementation(async command=>{
    if(command==="review_upgrade")return response("allowed",true);
    if(command==="list_ai_profiles")return [{profileId:"deepseek",displayName:"DeepSeek",enabled:true,modelId:"test-model",costNotice:"Test only"}];
    if(command==="preview_ai_action")return {destinationUrl:"https://provider.invalid",modelId:"test-model",
      redactedPayloadJson:'{"patchCandidates":["4.17.21"]}',evidenceFingerprint:"checked"};
    throw new Error("Unexpected send");
  });
  render(<UpgradePlanView envelope={makeScanWithFinding()} onOpenCompare={vi.fn()}/>);
  fireEvent.click(await screen.findByRole("button",{name:"Explain upgrade with AI"}));
  fireEvent.change(await screen.findByLabelText("Assistant provider"),{target:{value:"deepseek"}});
  expect(await screen.findByLabelText("AI action")).toHaveValue("suggest_upgrade");
  expect(screen.getByText("Send request")).toBeDisabled();
  fireEvent.click(screen.getByText("Preview payload"));
  expect(await screen.findByText(/patchCandidates/)).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("preview_ai_action",{selection:{action:"suggest_upgrade",version:"4.17.20",scanId:"scan",findingId:"f1",profileId:"deepseek"}});
  expect(vi.mocked(invoke).mock.calls.every(([cmd])=>cmd!=="run_ai_action")).toBe(true);
});
