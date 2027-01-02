import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  DEFAULT_BRAND,
  type ComparisonReport,
  type ProtocolEnvelope,
  type ScanReport,
} from "@philon-radar/contracts";
import { App } from "./App.js";
import { invoke } from "@tauri-apps/api/core";
import type { DesktopBridge } from "./bridge.js";
const ready=(key:string)=>async()=>({
  id:"prepare-1",key,name:"repo",github:false,files:["package-lock.json"],keys:["npm/package@1.0.0"],dependencies:1,excluded:0,issues:[],
});

type DemoCaseId = "A" | "B" | "C" | "D";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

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
                patchCandidates: [{directParent:"report-builder",packageName:"lodash",targetVersion:"4.17.21",isEstimate:true}],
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
          baselinePaths:[{routeId:"baseline",steps:["app","report-builder","lodash"],effectiveScope:"dev",occurrenceIds:[],directParent:"report-builder",truncated:false}],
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

// Synthetic responses stay in the test harness. The application only calls
// prepare_project, scan_prepared, refresh_project and the selected project's stored history.
function testScan(id:DemoCaseId):ProtocolEnvelope<ScanReport>{
  const e=makeScanEnvelope(id);
  return {...e,coverage:{...e.coverage,sources:[]},payload:{...e.payload,scan:{...e.payload.scan,
    projectKey:"test-project", mode:"offline_index", isSample:false,
  }}};
}

it("counts a stale lookup once and shows its offline source in coverage", async()=>{
  vi.mocked(invoke).mockResolvedValue([]);
  const env=testScan("B");
  const scan={...env,status:"incomplete" as const,coverage:{...env.coverage,
    complete:false,checkedCount:1,failedCount:1,staleCount:1,excludedCount:0,
    entries:[...env.coverage.entries.slice(0,1),{queryKey:"RubyGems/mini-util@1.2.3",ecosystem:"RubyGems",packageName:"mini-util",
      status:"stale" as const,reason:"Offline index is older than seven days.",retryable:false}],
    sources:[{sourceId:"offline-osv/RubyGems",displayName:"Offline OSV · RubyGems",freshness:"stale" as const,isSample:false}],
  }};
  render(<App bridge={{
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"1.0.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>scan,
  }}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/mixed"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  fireEvent.click(await screen.findByRole("button",{name:"Unchecked 1"}));
  expect(screen.getByRole("button",{name:"Unresolved (1)"})).toHaveAttribute("aria-expanded","true");
  expect(screen.getByText(/Offline OSV · RubyGems · stale/)).toBeTruthy();
  expect(screen.getByText(/older than seven days/)).toBeTruthy();
  expect(screen.getByText(/Refresh the RubyGems feed/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Manage feeds"}));
  expect(await screen.findByText("Offline advisory index")).toBeTruthy();
});

async function openTestProject(refreshProject?: DesktopBridge["refreshProject"]){
  const bridge:DesktopBridge={
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>testScan("B"),
    ...(refreshProject ? {refreshProject} : {}),
  };
  render(<App bridge={bridge}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/shop-demo"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  await screen.findByRole("heading",{name:"Security overview"});
}

describe("Project comparison",()=>{
  it("shows the affected parent and rechecks saved B against C and D without fixture commands",async()=>{
    vi.mocked(invoke).mockImplementation(async (cmd, args)=>{
      if(cmd==="project_history")return [{scanId:"scan_demo_B",status:"completed",mode:"offline_index",endedAt:"2026-12-19T00:00:00Z"}];
      if(cmd==="compare_snapshots")return makeCompareEnvelope("B",(args as {targetScanId:string}).targetScanId==="scan_demo_C"?"C":"D").payload;
      return [];
    });
    const refresh=vi.fn().mockResolvedValueOnce(testScan("C")).mockResolvedValueOnce(testScan("D"));
    await openTestProject(refresh);
    fireEvent.click(screen.getByRole("button",{name:/Review target 4.17.21/}));
    expect(screen.getByRole("complementary",{name:"Risk inspector"})).toHaveTextContent("report-builder");
    for(const outcome of ["resolved in lockfile","unverified"]){
      fireEvent.click(screen.getByRole("button",{name:"Rescan"}));
      await screen.findByRole("heading",{name:"Security overview"});
      fireEvent.click(screen.getByRole("button",{name:"Compare"}));
      fireEvent.click(await screen.findByRole("button",{name:"Compare with current"}));
      expect(await screen.findByRole("heading",{name:outcome})).toBeTruthy();
      expect(screen.getByText(/app → report-builder → lodash/)).toBeTruthy();
      expect(screen.getByText(/After ·/)).toBeTruthy();
    }
    expect(refresh).toHaveBeenCalledTimes(2);
    expect(vi.mocked(invoke).mock.calls.every(([cmd])=>!cmd.startsWith("demo"))).toBe(true);
  });
});

it("opens the network, filters affected routes and selects a physical copy", async () => {
  await openTestProject();
  expect(await screen.findByRole("heading",{name:"Security overview"})).toBeTruthy();
  expect(screen.getByRole("heading",{name:"Findings by severity"})).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Dependencies"}));
  fireEvent.click(screen.getByRole("button",{name:"Graph"}));
  expect(screen.getByRole("button",{name:/lodash 4.17.21/})).toBeTruthy();
  fireEvent.click(screen.getByRole("checkbox",{name:"Affected paths only"}));
  expect(screen.queryByRole("button",{name:/lodash 4.17.21/})).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:/lodash 4.17.20/}));
  expect(screen.getByRole("complementary",{name:"Risk inspector"})).toHaveTextContent("report-builder");
  expect(screen.getByRole("heading",{name:"Dependency paths"})).toBeTruthy();
  expect(screen.queryByRole("button",{name:/upgrade plan/i})).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Review fix"}));
  expect(screen.getByRole("heading",{name:"Review fixes"})).toBeTruthy();
});

it("filters the workspace heatmap by an unknown score and opens both evidence paths", async () => {
  await openTestProject();
  const cell=await screen.findByRole("button",{name:/Unknown, 1 known findings/});
  fireEvent.click(cell);
  expect(cell).toHaveAttribute("aria-pressed","true");
  fireEvent.click(screen.getByRole("button",{name:/Review target 4.17.21/}));
  expect(screen.getByText("shop-demo → order-api → lodash")).toBeTruthy();
  expect(screen.getByText("shop-demo → report-builder → lodash")).toBeTruthy();
  expect(screen.getByRole("complementary",{name:"Risk inspector"})).toHaveTextContent("Unknown");
  fireEvent.keyDown(window,{key:"k",metaKey:true});
  expect(screen.getByLabelText("Search dependencies")).toHaveFocus();
});

it("uses the same CVSS band in overview, the findings filter and the inspector", async () => {
  const scan = testScan("B");
  const scored = { ...scan, payload: { ...scan.payload, findings: scan.payload.findings.map(f => ({
    ...f, severity: { state:"known" as const, scheme:"CVSS_V3", score:7.5, label:"CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H" },
  })) }};
  render(<App bridge={{
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>scored,
  }}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/scan"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  expect(await screen.findByRole("button",{name:/High, 1 known findings/})).toBeEnabled();
  expect(screen.getByText("High · CVSS 3.1 · 7.5")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  fireEvent.change(screen.getByLabelText("Filter by severity"),{target:{value:"high"}});
  expect(screen.getByRole("table")).toHaveTextContent("lodash@4.17.20");
  expect(screen.getByRole("table")).toHaveTextContent("CVE-2021-23337");
  await screen.findByText("Saved decisions (0)");
  expect(screen.getByRole("complementary")).toHaveTextContent("High · CVSS 3.1 · 7.5");
});

it("keeps the selected advisory when several findings share one package version", async () => {
  const base=testScan("B");
  const first=base.payload.findings[0];
  if (!first) throw new Error("Expected a baseline finding.");
  const second={...first,id:"second",advisoryId:"GHSA-0000-0000-0002",aliases:["CVE-2026-0002"]};
  const scan={...base,payload:{...base.payload,findings:[first,second]}};
  render(<App bridge={{
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>scan,
  }}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/scan"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  fireEvent.click(await screen.findByText("CVE-2026-0002"));
  expect(screen.getByRole("complementary")).toHaveTextContent("CVE-2026-0002");
  const select=screen.getByLabelText("Advisory for this version");
  expect(select).toHaveValue("second");
  fireEvent.change(select,{target:{value:first.id}});
  expect(select).toHaveValue(first.id);
  fireEvent.click(screen.getByRole("button",{name:"Review fix"}));
  expect(screen.getByText(first.advisoryId)).toBeTruthy();
  expect(screen.queryByText(second.advisoryId)).toBeNull();
});

it("filters on the actual workspace and a session KEV catalog imported in Portfolio", async()=>{
  const scan=testScan("B");
  const project={...scan,payload:{...scan.payload,occurrences:scan.payload.occurrences.map(o=>
    o.id==="occ_root" ? {...o,workspace:"apps/worker"} : o)}};
  vi.mocked(invoke).mockImplementation(async cmd=>cmd==="kev_catalog"
    ? {date:"2026-12-18",ids:["CVE-2021-23337"],stale:true}
    : cmd==="epss_catalog" ? {date:"2025-01-01",scores:{"CVE-2021-23337":0},stale:true} : []);
  render(<App bridge={{
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>project,
  }}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/scan"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  await screen.findByRole("heading",{name:"Security overview"});
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  expect(screen.getByRole("option",{name:"apps/worker"})).toBeTruthy();
  expect(screen.getByLabelText(/KEV only/)).toBeDisabled();
  fireEvent.click(screen.getByRole("button",{name:"Project"}));
  fireEvent.change(screen.getByLabelText(/Session only/),{target:{files:[{size:2,text:async()=>"{}"}]}});
  await screen.findByText(/Local KEV catalog · 2026-12-18/);
  fireEvent.change(screen.getByLabelText(/FIRST EPSS JSON/),{target:{files:[{size:2,text:async()=>"{}"}]}});
  await screen.findByText(/Local EPSS forecast · 2025-01-01/);
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  fireEvent.change(screen.getByLabelText("Filter by workspace"),{target:{value:"apps/worker"}});
  fireEvent.click(screen.getByLabelText(/KEV only/));
  await screen.findByText("Saved decisions (0)");
  expect(screen.getByRole("table")).toHaveTextContent("KEV (stale)");
  expect(screen.getByRole("table")).toHaveTextContent("EPSS · 0.00% · 2025-01-01 · stale");
});

it("keeps a zero-score advisory visible even without graph paths", async()=>{
  const scan=testScan("B");
  const flat={...scan,payload:{...scan.payload,counts:{...scan.payload.counts,affectedRoutes:0},
    findings:scan.payload.findings.map(f=>({...f,affectedPaths:[],severity:{state:"known" as const,scheme:"CVSS_V3",score:0}}))}};
  render(<App bridge={{
    getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
    prepareProject:ready("test-project"),scanPrepared:async()=>flat,
  }}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/test/scan"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  await screen.findByRole("heading",{name:"Security overview"});
  expect(screen.queryByText(/No matches in the checked packages|No remaining affected paths/)).toBeNull();
  expect(screen.getByRole("button",{name:/None, 1 known findings/})).toBeEnabled();
});

it("saves a scoped decision and reloads it after reopening Findings", async()=>{
  const decisions:unknown[]=[];
  vi.mocked(invoke).mockImplementation(async(cmd,args)=>{
    if(cmd==="save_review_decision") decisions.push((args as {decision:unknown}).decision);
    if(cmd==="list_review_decisions") return decisions;
    return [];
  });
  await openTestProject();
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  await screen.findByText("Saved decisions (0)");
  fireEvent.change(screen.getByLabelText("Decision owner"),{target:{value:"QA"}});
  fireEvent.change(screen.getByLabelText("Decision rationale"),{target:{value:"Reviewed offline"}});
  fireEvent.click(screen.getByRole("button",{name:"Save local decision"}));
  expect(decisions).toMatchObject([{scope:{projectKey:"test-project",workspace:".",ecosystem:"npm",packageVersion:"4.17.20"}}]);
  fireEvent.click(screen.getByRole("button",{name:"Overview"}));
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  expect(await screen.findByText(/Reviewed offline/)).toBeTruthy();
});

it("links each CVE for the affected occurrence in Graph and Tree only",async()=>{
  await openTestProject();
  fireEvent.click(screen.getByRole("button",{name:"Dependencies"}));
  fireEvent.click(screen.getByRole("button",{name:/lodash 4.17.20/}));
  const cve=()=>screen.getByRole("link",{name:/CVE-2021-23337/});
  expect(cve()).toHaveAttribute("href","https://nvd.nist.gov/vuln/detail/CVE-2021-23337");
  fireEvent.click(screen.getByRole("button",{name:"Tree"}));
  expect(cve()).toHaveAttribute("rel","noopener noreferrer");
  fireEvent.click(screen.getByRole("button",{name:"Graph"}));
  fireEvent.click(screen.getByRole("button",{name:/lodash 4.17.21/}));
  expect(screen.queryByRole("link",{name:/CVE-2021-23337/})).toBeNull();
});

it("deduplicates CVE details, falls back to OSV and ignores unsafe IDs",async()=>{
  const {detailLinks}=await import("./views/DependencyActions.js");
  const f=testScan("B").payload.findings[0];
  if(!f)throw new Error("Expected a test finding");
  const links=detailLinks([
    {...f,advisoryId:"CVE-2021-23337",aliases:["CVE-2021-23337","CVE-2026-12345"]},
    {...f,aliases:[]},
    {...f,advisoryId:"../unsafe",aliases:["CVE-2026-12345?redirect=bad"]},
  ]);
  expect([...links.keys()]).toEqual(["CVE-2021-23337","CVE-2026-12345",f.advisoryId]);
  expect(links.get(f.advisoryId)).toBe("https://osv.dev/vulnerability/"+f.advisoryId);
});

it("prepares a local prompt on selection and only copies after the user asks",async()=>{
  const draft="Check lodash 4.17.20 and CVE-2021-23337";
  vi.mocked(invoke).mockReset().mockImplementation(async cmd=>cmd==="dependency_patch_prompt"?draft:[]);
  const writeText=vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error("denied"));
  const original=Object.getOwnPropertyDescriptor(navigator,"clipboard");
  Object.defineProperty(navigator,"clipboard",{configurable:true,value:{writeText}});
  try{
    await openTestProject();
    fireEvent.click(screen.getByRole("button",{name:"Dependencies"}));
    fireEvent.click(screen.getByRole("button",{name:/lodash 4.17.20/}));
    const copy=await screen.findByRole("button",{name:"Copy patch prompt"});
    expect(invoke).toHaveBeenCalledWith("dependency_patch_prompt",{
      scanId:"scan_demo_B",occurrenceId:"occ_report_lodash",copy:false,
    });
    expect(writeText).not.toHaveBeenCalled();
    fireEvent.click(copy);
    expect(await screen.findByText("Prompt copied.")).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith(draft);
    fireEvent.click(copy);
    expect(await screen.findByText(/Select and copy the prompt below/)).toBeTruthy();
    expect(screen.getByLabelText("Patch prompt")).toHaveValue(draft);
    expect(screen.queryByText("Prompt copied.")).toBeNull();
    fireEvent.click(screen.getByRole("button",{name:/lodash 4.17.21/}));
    expect(screen.queryByLabelText("Patch prompt")).toBeNull();
    expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="run_ai_action")).toBe(false);
  } finally {
    if(original)Object.defineProperty(navigator,"clipboard",original);
    else Reflect.deleteProperty(navigator,"clipboard");
  }
});

it("copies the whole active project and discards the previous prompt on a toolbar switch",async()=>{
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd,args)=>cmd==="dependency_patch_prompt"
    ? "Draft for "+(args as {scanId:string}).scanId : []);
  const writeText=vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error("denied"));
  const original=Object.getOwnPropertyDescriptor(navigator,"clipboard");
  Object.defineProperty(navigator,"clipboard",{configurable:true,value:{writeText}});
  try{
    render(<App bridge={{
      getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),
      listProjects:async()=>["A","B","C"].map(projectKey=>({projectKey,displayName:projectKey,rootExists:true,
        scanMode:"offline_index",lastScan:null,updatedAt:"2026-12-19T00:00:00Z"})),
      loadProjectSnapshot:async projectKey=>{
        const scan=testScan(projectKey as DemoCaseId);
        return {projectKey,displayName:projectKey,rootExists:true,scanMode:"offline_index",filtersJson:"{}",
          snapshot:{...scan,payload:{...scan.payload,scan:{...scan.payload.scan,projectKey}}}};
      },
    }}/>);
    fireEvent.click(screen.getByRole("button",{name:"Findings"}));
    await screen.findByRole("option",{name:/A · Local/});
    const choose=(value:string)=>fireEvent.change(screen.getByLabelText("Switch project"),{target:{value}});
    const copy=()=>screen.findByRole("button",{name:"Copy project patch prompt"});
    choose("A");
    fireEvent.click(await copy());
    expect(await screen.findByText("Project prompt copied.")).toBeTruthy();
    expect(writeText).toHaveBeenCalledExactlyOnceWith("Draft for scan_demo_A");
    expect(invoke).toHaveBeenCalledWith("dependency_patch_prompt",{scanId:"scan_demo_A",occurrenceId:null,copy:false});
    choose("B");
    await screen.findByText("Opened project B.");
    expect(screen.queryByText("Project prompt copied.")).toBeNull();
    fireEvent.click(screen.getByRole("button",{name:"Dependencies"}));
    fireEvent.click(await copy());
    expect(await screen.findByLabelText("Project patch prompt")).toHaveValue("Draft for scan_demo_B");
    expect(screen.getByText(/Select and copy the project prompt/)).toBeTruthy();
    expect(writeText).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getByRole("button",{name:"Close preview"}));
    fireEvent.click(screen.getByRole("button",{name:"Overview"}));
    fireEvent.click(await screen.findByRole("button",{name:"Preview project patch prompt"}));
    expect(await screen.findByLabelText("Project patch prompt")).toHaveValue("Draft for scan_demo_B");
    expect(writeText).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getByRole("button",{name:"Close preview"}));
    choose("C");
    await screen.findByText("Opened project C.");
    expect(screen.queryByRole("button",{name:"Copy project patch prompt"})).toBeNull();
    expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="run_ai_action")).toBe(false);
  } finally {
    if(original)Object.defineProperty(navigator,"clipboard",original);
    else Reflect.deleteProperty(navigator,"clipboard");
  }
});

it("previews a selected replacement without starting an advisory lookup",async()=>{
  const {HistoryCompare}=await import("./views/HistoryCompare.js");
  vi.mocked(invoke).mockReset().mockImplementation(async cmd=>cmd==="compare_replacement"?{added:["lib@2"],removed:["lib@1"],issues:[]}:[]);
  render(<HistoryCompare projectKey="repo" target="real-scan" files={["package.json","web/package-lock.json"]}/>);
  fireEvent.click(screen.getByText("Preview a replacement lockfile"));
  fireEvent.click(screen.getByText("Choose replacement…"));
  expect(await screen.findByText("Inventory only · CVEs unverified")).toBeTruthy();
  expect(screen.getByText("lib@2")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("compare_replacement",{scanId:"real-scan",relative:"web/package-lock.json"});
});

it("offers only recognized pylock files for local replacement",async()=>{
  const {HistoryCompare}=await import("./views/HistoryCompare.js");
  vi.mocked(invoke).mockReset().mockImplementation(async cmd=>cmd==="compare_replacement"?null:[]);
  render(<HistoryCompare projectKey="repo" target="scan" files={["pylock.toml","sub/pylock.ci-1.toml","pylock.a.b.toml","pyproject.toml"]}/>);
  fireEvent.click(screen.getByText("Preview a replacement lockfile"));
  const select=screen.getByLabelText("Lockfile to replace");
  expect(screen.getAllByRole("option").map(o=>o.textContent)).toEqual(["pylock.toml","sub/pylock.ci-1.toml"]);
  fireEvent.change(select,{target:{value:"sub/pylock.ci-1.toml"}});
  fireEvent.click(screen.getByText("Choose replacement…"));
  expect(await screen.findByText("Selection canceled.")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("compare_replacement",{scanId:"scan",relative:"sub/pylock.ci-1.toml"});
});
