import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_BRAND, type AppInfo, type ProtocolEnvelope, type ScanReport } from "@philon-radar/contracts";
import { App } from "./App.js";
import type { DesktopBridge, LoadedProjectSnapshot, ProjectListItem } from "./bridge.js";

const ready=(key:string,name="repo")=>async()=>({
  id:"prepare-1",key,name,github:false,files:["package-lock.json"],keys:["npm/package@1.0.0"],dependencies:1,excluded:0,issues:[],
});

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
  it("renders quiet first launch with Open project, no sample, and zero findings at 0% coverage never looks clean", async () => {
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
      listProjects: async () => recent,
      loadProjectSnapshot: loadSnapshotMock,
      relocateProject: relocateMock,
      removeProject: removeMock,
      saveProjectFilters: vi.fn().mockResolvedValue(undefined),
    };

    render(<App bridge={bridge} />);

    // First launch shows Open project, Try sample, and vanished root badge.
    expect(await screen.findByRole("button", { name: "Open project" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Try sample" })).toBeNull();
    expect(await screen.findByText("Root missing")).toBeTruthy();

    // Relocate root workflow.
    fireEvent.click(screen.getByRole("button", { name: "Relocate root" }));
    const relocateInput = screen.getByLabelText("New root path for alpha-web");
    fireEvent.change(relocateInput, { target: { value: "/moved/alpha-web" } });
    fireEvent.click(screen.getByRole("button", { name: /Validate & save/i }));
    await waitFor(() => expect(relocateMock).toHaveBeenCalledWith("proj-alpha", "/moved/alpha-web"));

    // Open saved project with 0 findings and 0% coverage -> MUST show warning, never clean banner.
    fireEvent.click(screen.getByRole("button", { name: "View saved" }));
    expect(await screen.findByText("Advisory data has not been checked")).toBeTruthy();
    expect(screen.getByText(/0 of 3 lookup key\(s\) were checked/i)).toBeTruthy();
    expect(screen.queryByText(/No matches in the checked packages/i)).toBeNull();
    expect(screen.getByRole("button", { name: "Unresolved (1)" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Excluded (2)" })).toBeTruthy();
  });

  it("shows the actual pnpm lockfile and the location of an unresolved link", async () => {
    const base = makeLocalOnlyZeroCoverageScan("proj-pnpm", "apps");
    const snapshot: ProtocolEnvelope<ScanReport> = {
      ...base,
      payload: {
        ...base.payload,
        scan: { ...base.payload.scan, lockfileHashes: { "web/pnpm-lock.yaml": "sha256:test" } },
        occurrences: [
          {
            id: "app", relativeLocator: "", workspace: "apps/a", ecosystem: "npm",
            originalName: "apps/a", canonicalName: "apps/a", sourceClassification: "local_path",
            version: { kind: "unresolved", reason: "Importer" }, isDev: false, isOptional: false,
          },
          {
            id: "pkg", relativeLocator: "web/pnpm-lock.yaml#@demo/widget@2.0.0(host@1.0.0)",
            workspace: "web", ecosystem: "npm", originalName: "@demo/widget", canonicalName: "@demo/widget",
            sourceClassification: "public_registry", version: { kind: "exact", value: "2.0.0" },
            isDev: false, isOptional: false,
          },
        ],
        edges: [{
          parentId: "app", target: { kind: "occurrence", id: "pkg" }, requestedName: "widget",
          requestedRange: "npm:@demo/widget@^2", kind: "runtime", confidence: "exact",
          sourceLocation: { file: "web/pnpm-lock.yaml", line: 11 },
        }],
      },
      issues: [{
        code: "pnpm_missing_workspace", level: "error", retryable: false,
        message: "Workspace link has no matching importer in this pnpm lockfile.",
        location: { file: "web/pnpm-lock.yaml", line: 15 },
      }],
    };
    render(<App bridge={{
      getAppInfo: async () => mockInfo,
      listProjects: async () => [], prepareProject:ready("proj-pnpm","apps"),scanPrepared: async () => snapshot,
    }} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open project" }));
    fireEvent.change(screen.getByLabelText("Local repository path"), { target: { value: "/tmp/apps" } });
    fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
    expect(await screen.findByText("apps / web/pnpm-lock.yaml")).toBeTruthy();
    expect(screen.getByText(/web\/pnpm-lock.yaml:15.*no matching importer/)).toBeTruthy();
    expect(screen.queryByText(/GHSA-35jh-r3h4-6jhm/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "View coverage" }));
    expect(screen.getByRole("region",{name:"Coverage and freshness"})).toHaveFocus();
    fireEvent.click(screen.getByRole("button",{name:"Inspect dependencies"}));
    fireEvent.click(screen.getByRole("treeitem", { name: /^widget.*@demo\/widget/ }));
    expect(screen.getByText("web/pnpm-lock.yaml#@demo/widget@2.0.0(host@1.0.0)")).toBeTruthy();
  });

  it("supports canceling a running scan and switching away without stale overwrite", async () => {
    let resolveScan!: (v: ProtocolEnvelope<ScanReport>) => void;
    const pendingScan = new Promise<ProtocolEnvelope<ScanReport>>((resolve) => {
      resolveScan = resolve;
    });
    const cancelMock = vi.fn().mockResolvedValue(true);

    const bridge: DesktopBridge = {
      getAppInfo: async () => mockInfo,
      listProjects: async () => [],
      prepareProject:ready("proj-slow"),scanPrepared: () => pendingScan,
      cancelScan: cancelMock,
    };

    render(<App bridge={bridge} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open project" }));
    const input = screen.getByLabelText("Local repository path");
    fireEvent.change(input, { target: { value: "/tmp/slow-repo" } });
    fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));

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

it("renders native file counts while scanning and keeps the selected project evidence visible",async()=>{
  let finish!:(env: ProtocolEnvelope<ScanReport>)=>void;
  const promise=new Promise<ProtocolEnvelope<ScanReport>>(resolve=>{finish=resolve;});
  const bridge:DesktopBridge={getAppInfo:async()=>mockInfo,
    prepareProject:ready("real"),scanPrepared:async(_root,_mode,_check,_job,progress)=>{
      progress?.({schemaVersion:"1.0.0",requestId:"req",scanId:"scan-real",sequence:2,stage:"parsing",completed:2,total:5,message:"Reading dependency files"});
      progress?.({schemaVersion:"1.0.0",requestId:"req",scanId:"scan-real",sequence:1,stage:"discovering",completed:0,message:"Outdated progress"});
      return promise;
    },
  };
  render(<App bridge={bridge}/>);
  expect(screen.queryByText(/Try sample/i)).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/my-project"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  expect(await screen.findByText("Reading dependency files")).toBeTruthy();
  expect(screen.getByRole("progressbar")).toHaveAttribute("value","2");
  expect(screen.queryByText("Outdated progress")).toBeNull();
  const base=makeLocalOnlyZeroCoverageScan("real","my-project");
  finish({...base,scanId:"scan-real",payload:{...base.payload,scan:{...base.payload.scan,lockfileHashes:{"server/Gemfile.lock":"sha256:test"}}}});
  expect(await screen.findByText("server/Gemfile.lock")).toBeTruthy();
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(screen.getByText(/Partial inventory/)).toBeTruthy();
});

it("rejects a sample response or a snapshot from another project",async()=>{
  const snapshot=makeLocalOnlyZeroCoverageScan("other","wrong project");
  const bridge:DesktopBridge={
    getAppInfo:async()=>mockInfo,
    prepareProject:ready("real"),scanPrepared:async()=>({...snapshot,payload:{...snapshot.payload,scan:{...snapshot.payload.scan,isSample:true}}}),
  };
  render(<App bridge={bridge}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/chosen"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  expect(await screen.findByText(/does not match the selected project/)).toBeTruthy();
  expect(screen.queryByText("wrong project")).toBeNull();
});

it("distinguishes an online scan awaiting OSV approval from a checked result", async () => {
  const base=makeLocalOnlyZeroCoverageScan("project","project");
  const snapshot:ProtocolEnvelope<ScanReport>={
    ...base, payload:{...base.payload,scan:{...base.payload.scan,mode:"authorized_online"}},
    coverage:{...base.coverage,entries:[{queryKey:"npm/actual@1.1.1",ecosystem:"npm",packageName:"actual",version:"1.1.1",status:"unresolved",retryable:false}]}
  };
  const refreshProject=vi.fn().mockResolvedValue(snapshot);
  render(<App bridge={{getAppInfo:async()=>mockInfo,listProjects:async()=>[{
    projectKey:"project",displayName:"project",rootExists:true,scanMode:"authorized_online",lastScan:{
      projectKey:"project",scanId:"previous",complete:false,status:"incomplete",mode:"authorized_online",isLatestGood:true,
      startedAt:"2026-12-19T00:00:00Z",endedAt:"2026-12-19T00:00:00Z",
    },updatedAt:"2026-12-19T00:00:00Z",
  }],refreshProject}}/>);
  fireEvent.click(await screen.findByRole("button",{name:"Rescan"}));
  expect(await screen.findByText("OSV approval required")).toBeTruthy();
  expect(screen.queryByText(/Scan finished/)).toBeNull();
  expect(screen.getByRole("button",{name:"Review public lookups"})).toBeEnabled();
  fireEvent.click(screen.getByRole("button",{name:"View coverage"}));
  expect(screen.getByText("npm/actual@1.1.1")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Go to OSV approval"}));
  expect(screen.getByRole("group",{name:"OSV approval"})).toHaveFocus();
  expect(screen.queryByText(/Approve and rescan/)).toBeNull();
  expect(screen.queryByText("No matches in the checked packages")).toBeNull();
  expect(refreshProject).toHaveBeenCalledTimes(1);
  refreshProject.mockReturnValueOnce(new Promise(()=>{}));
  fireEvent.click(screen.getByRole("button",{name:"Rescan"}));
  expect(screen.getByRole("progressbar")).toBeInTheDocument();
  expect(screen.queryByText(/Scan finished/)).toBeNull();
  expect(screen.queryByText("OSV approval required")).toBeNull();
});

it("identifies missing feeds and retries transient errors only on request",async()=>{
  const base=makeLocalOnlyZeroCoverageScan("project","project");
  const failure={...base,coverage:{...base.coverage,failedCount:1,unresolvedCount:0,excludedCount:0,notRequestedCount:0,
    denominator:1,entries:[{queryKey:"npm/widget@1.2.3",ecosystem:"npm",packageName:"widget",status:"failed" as const,retryable:true,reason:"Lookup timed out."}]},
    payload:{...base.payload,scan:{...base.payload.scan,mode:"authorized_online" as const}}};
  const refreshProject=vi.fn().mockResolvedValue(failure);
  const view=render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject:ready("project"),scanPrepared:async()=>failure,refreshProject}}/>);
  async function inspect(){
    fireEvent.click(screen.getByRole("button",{name:"Open project"}));
    fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/project"}});
    fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
    fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
    fireEvent.click(await screen.findByRole("button",{name:"View coverage"}));
  }
  await inspect();
  expect(refreshProject).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button",{name:"Retry scan"}));
  await screen.findByRole("heading",{name:"Security overview"});
  expect(refreshProject).toHaveBeenCalledTimes(1);
  view.unmount();
  const missing={...failure,payload:{...base.payload,scan:{...base.payload.scan,mode:"offline_index" as const}},
    coverage:{...failure.coverage,entries:failure.coverage.entries.map(e=>({...e,retryable:false,reason:"Ecosystem absent from the local index."})),
      sources:[{sourceId:"offline-osv/npm",displayName:"Offline OSV · npm",freshness:"unavailable" as const,isSample:false}]}};
  render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject:ready("project"),scanPrepared:async()=>missing}}/>);
  await inspect();
  expect(screen.getByText(/Import the npm feed/)).toBeTruthy();
  expect(screen.queryByRole("button",{name:"Retry scan"})).toBeNull();
});

it("separates unmatched references from attempted keys and shows why a package was excluded", async()=>{
  const base=makeLocalOnlyZeroCoverageScan("real","repo");
  const snapshot:ProtocolEnvelope<ScanReport>={
    ...base,payload:{...base.payload,scan:{...base.payload.scan,mode:"authorized_online"}},
    coverage:{...base.coverage,denominator:2,checkedCount:1,unresolvedCount:1,excludedCount:1,notRequestedCount:0,entries:[
      {queryKey:"npm/public@2.0.0",ecosystem:"npm",packageName:"public",version:"2.0.0",status:"checked",retryable:false},
      {queryKey:"npm/local@1.0.0",ecosystem:"npm",packageName:"local",version:"1.0.0",status:"excluded",reason:"Private registry excluded.",retryable:false},
    ]},issues:[{level:"error",code:"unresolved_reference",message:"No matching version.",retryable:false}],
  };
  render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject:ready("real"),scanPrepared:async()=>snapshot}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/repo"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  fireEvent.click(await screen.findByRole("button",{name:"Scan"}));
  expect(await screen.findByText("1 of 1 lookup keys checked")).toBeInTheDocument();
  expect(screen.queryByText(/lookup\(s\) could not be checked/)).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Excluded (1)"}));
  expect(screen.getByText(/Private registry excluded/)).toBeInTheDocument();
});

it("checks installed metadata only on explicit opt-in and keeps it for the same project rescan",async()=>{
  const base=makeLocalOnlyZeroCoverageScan("real","repo");
  const snapshot={...base,payload:{...base.payload,scan:{...base.payload.scan,mode:"authorized_online" as const}}};
  const openProject=vi.fn().mockResolvedValue(snapshot);
  const refreshProject=vi.fn().mockResolvedValue(snapshot);
  render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject:ready("real"),scanPrepared:openProject,refreshProject}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/repo"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  const opt=await screen.findByRole("checkbox",{name:/Check installed npm/});
  expect(opt).not.toBeChecked();
  fireEvent.click(opt);
  fireEvent.click(screen.getByRole("button",{name:"Scan"}));
  fireEvent.click(await screen.findByRole("button",{name:"Rescan"}));
  expect(openProject.mock.calls[0]?.[2]).toBe(true);
  expect(refreshProject.mock.calls[0]?.[3]).toBe(true);
  await screen.findByRole("heading",{name:"Security overview"});
});

it("imports only the explicit GitHub URL and never passes it to local discovery",async()=>{
  const base=makeLocalOnlyZeroCoverageScan("github_test","test");
  const prepareProject=vi.fn().mockResolvedValue({...await ready("github_test")(),github:true,name:"owner/repo"});
  const scanPrepared=vi.fn().mockResolvedValue({...base,payload:{...base.payload,scan:{...base.payload.scan,mode:"authorized_online"}}});
  render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject,scanPrepared}}/>);
  fireEvent.click(screen.getByRole("button",{name:"GitHub URL"}));
  const field=screen.getByLabelText("Public GitHub repository");
  fireEvent.change(field,{target:{value:"https://github.com/owner/repo.git"}});
  expect(prepareProject).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button",{name:"Add GitHub project"}));
  const scan=await screen.findByRole("button",{name:"Scan"});
  expect(prepareProject.mock.calls[0]?.[0]).toEqual({github:"https://github.com/owner/repo.git"});
  expect(scanPrepared).not.toHaveBeenCalled();
  expect(screen.queryByRole("checkbox",{name:/installed npm/})).toBeNull();
  fireEvent.click(scan);
  await screen.findByRole("heading",{name:"Security overview"});
  expect(scanPrepared.mock.calls[0]?.[1]).toBe("authorized_online");
  expect(screen.getAllByText(/owner\/repo/).length).toBeGreaterThan(0);
});

it("explains missing lock evidence before a project with no eligible versions can run",async()=>{
  const preview={...await ready("real")(),keys:[],files:["package.json"],excluded:1,issues:["Missing lockfile."]};
  const scanPrepared=vi.fn();
  render(<App bridge={{getAppInfo:async()=>mockInfo,prepareProject:async()=>preview,scanPrepared}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Open project"}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/no-lock"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  expect(await screen.findByText(/No exact public versions/)).toBeTruthy();
  expect(screen.getByRole("button",{name:"Scan"})).toBeDisabled();
  expect(screen.getByText("Missing lockfile.")).toBeTruthy();
  expect(scanPrepared).not.toHaveBeenCalled();
  expect(screen.queryByText(/Scan finished|0 alerts|No matches in the checked packages/)).toBeNull();
});

it("opens and switches saved projects inside Dependencies without starting a scan",async()=>{
  const recent=["local","github_test","pending"].map(projectKey=>({
    projectKey,displayName:projectKey==="github_test"?"owner/repo":projectKey,rootExists:true,
    scanMode:"authorized_online",lastScan:null,updatedAt:"2026-12-19T00:00:00Z",
  }));
  const refreshProject=vi.fn(),prepareProject=vi.fn();
  const loadProjectSnapshot=vi.fn(async (key:string)=>{
    const base=makeLocalOnlyZeroCoverageScan(key,key);
    const snapshot={...base,payload:{...base.payload,occurrences:[{
      id:"item",canonicalName:key+"-lib",originalName:key+"-lib",workspace:".",relativeLocator:"node_modules/lib",
      ecosystem:"npm",sourceClassification:"public_registry" as const,version:{kind:"exact" as const,value:"1.2.3"},
      isDev:false,isOptional:false,
    }]}};
    return {projectKey:key,displayName:key,rootExists:true,scanMode:"authorized_online",filtersJson:"{}",snapshot:key==="pending"?null:snapshot};
  });
  render(<App bridge={{getAppInfo:async()=>mockInfo,listProjects:async()=>recent,loadProjectSnapshot,prepareProject,refreshProject}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Dependencies"}));
  await screen.findByRole("option",{name:/owner\/repo/});
  const choose=(value:string)=>fireEvent.change(screen.getByRole("combobox",{name:"Switch project"}),{target:{value}});
  choose("local");
  expect(await screen.findByRole("button",{name:/local-lib/})).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:/local-lib/}));
  fireEvent.click(screen.getByRole("button",{name:"Tree"}));
  choose("github_test");
  expect(await screen.findByRole("treeitem",{name:/github_test-lib/})).toBeTruthy();
  expect(screen.queryByText("local-lib")).toBeNull();
  expect(screen.getByRole("heading",{name:"Dependencies"})).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Findings"}));
  expect(screen.getByRole("combobox",{name:"Switch project"})).toHaveValue("github_test");
  choose("local");
  expect(await screen.findByText("Opened project local.")).toBeTruthy();
  expect(screen.getByRole("heading",{name:"Findings"})).toBeTruthy();
  expect(screen.getByRole("combobox",{name:"Switch project"})).toHaveValue("local");
  choose("pending");
  expect(await screen.findByText("No saved scan")).toBeTruthy();
  expect(screen.getByRole("heading",{name:"Findings"})).toBeTruthy();
  expect(screen.queryByRole("treeitem")).toBeNull();
  expect(prepareProject).not.toHaveBeenCalled();
  expect(refreshProject).not.toHaveBeenCalled();
});
