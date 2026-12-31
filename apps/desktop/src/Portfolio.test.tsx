import { App } from "./App.js";
import { DEFAULT_BRAND } from "@philon-radar/contracts";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { Portfolio, useProjectTree } from "./views/Portfolio.js";
import { OfflineIndex } from "./views/OfflineIndex.js";
import { ScanSetup } from "./views/ScanSetup.js";

function ProjectList({onOpen=vi.fn()}:{onOpen?:(key:string)=>void}){
  const branch=useProjectTree();
  return <Portfolio branch={branch} kev={undefined} setKev={vi.fn()} onOpen={onOpen} onProjects={vi.fn()}/>;
}

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
it("counts shared advisories once and scopes search and refresh to eligible projects",async()=>{
  const rows=["alpha","beta","gamma"].map((name,i)=>({
    key:name,name,mode:i===1?"offline_index":"authorized_online",approved:i===0,partial:i===2,
    packages:[name+"-pkg"],alerts:[{id:"CVE-2026-1111",aliases:[],versions:["1.0.0"],package:"lib",paths:[name+" → lib"]}],
    candidates:[],unchecked:1,ended:"2026-12-19T00:00:00Z",
  }));
  vi.mocked(invoke).mockResolvedValue(rows);
  const open=vi.fn();
  render(<ProjectList onOpen={open}/>);
  expect(await screen.findByText(/1 distinct advisory · 3 affected projects/)).toBeTruthy();
  fireEvent.click(screen.getByText("Refresh eligible (2)"));
  await waitFor(()=>expect(vi.mocked(invoke).mock.calls.filter(([n])=>n==="refresh_project")).toHaveLength(2));
  expect(invoke).not.toHaveBeenCalledWith("refresh_project",expect.objectContaining({key:"gamma"}));
  fireEvent.change(screen.getByRole("searchbox"),{target:{value:"beta-pkg"}});
  expect(screen.queryByText("alpha")).toBeNull();
  fireEvent.click(screen.getByRole("button", {name:"Open beta"}));expect(open).toHaveBeenCalledWith("beta");
});

it("cancels a pending job and never starts its queued sibling", async()=>{
  vi.mocked(invoke).mockReset();
  const rows=["a","b"].map(key=>({key,name:key,mode:"local_only",packages:[],alerts:[],candidates:[],unchecked:1,ended:"2026-12-18T00:00:00Z"}));
  let release!:()=>void;
  const wait=new Promise<void>(resolve=>{release=resolve;});
  vi.mocked(invoke).mockResolvedValueOnce(rows).mockReturnValueOnce(wait);
  render(<ProjectList/>);
  fireEvent.click(await screen.findByText("Refresh eligible (2)"));
  fireEvent.click(await screen.findByText("Cancel refresh (2)"));
  release();
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("cancel_scan",expect.anything()));
  expect(vi.mocked(invoke).mock.calls.filter(([n])=>n==="refresh_project")).toHaveLength(1);
});

it("groups folders and GitHub projects with real nested dependency paths",async()=>{
  vi.mocked(invoke).mockReset().mockResolvedValue(["local","github"].map((name,i)=>({
    key:name,name,github:!!i,files:["web/package-lock.json","web/package.json","Cargo.lock"],
    mode:"local_only",packages:[],alerts:[],unchecked:1,ended:"2026-12-18T00:00:00Z",
  })));
  render(<ProjectList/>);
  expect(await screen.findByText("Local folders")).toBeTruthy();
  expect(screen.getByText("GitHub repositories")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Expand local"}));
  expect(screen.getByText("web")).toBeTruthy();
  expect(screen.getByText("package-lock.json")).toBeTruthy();
  fireEvent.change(screen.getByRole("searchbox"),{target:{value:"github"}});
  expect(screen.queryByText("local")).toBeNull();
});

it("restores projects, source groups and nested folders after leaving Project",async()=>{
  const rows=["local","remote"].map((key,i)=>({
    key,name:key,github:!!i,files:["web/ui/src/package.json"],mode:"local_only",
    packages:[],alerts:[],unchecked:1,ended:"2026-12-18T00:00:00Z",
  }));
  vi.mocked(invoke).mockReset().mockImplementation(async cmd=>cmd==="portfolio"?rows:[]);
  render(<App bridge={{getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,
    protocolSchemaVersion:"1.0.0",localOnlyDefault:true})}}/>);
  const go=(name:string)=>fireEvent.click(screen.getByRole("button",{name}));
  go("Project");
  fireEvent.click(await screen.findByRole("button",{name:"Expand local"}));
  fireEvent.click(screen.getByText("src"));
  fireEvent.click(screen.getByText("GitHub repositories"));
  expect(screen.getByText("src").closest("details")).toHaveAttribute("open");
  expect(screen.getByText("GitHub repositories").closest("details")).not.toHaveAttribute("open");
  go("Overview");
  go("Project");
  expect(await screen.findByText("local")).toBeTruthy();
  expect(screen.getByRole("button",{name:"Collapse local"})).toHaveAttribute("aria-expanded","true");
  expect(screen.getByText("src").closest("details")).toHaveAttribute("open");
  expect(screen.getByText("GitHub repositories").closest("details")).not.toHaveAttribute("open");
  go("Collapse local");
  go("Expand local");
  expect(screen.getByText("src").closest("details")).toHaveAttribute("open");
});

it("uses singular and plural counts for files and affected projects",async()=>{
  vi.mocked(invoke).mockReset().mockResolvedValue([0,1,2].map(n=>({
    key:String(n),name:"project-"+n,files:Array.from({length:n},(_,i)=>i+"/package.json"),
    mode:"authorized_online",packages:[],alerts:n===1?[{id:"ADV-1",aliases:[],paths:["one"]}]:[],
    unchecked:0,ended:"2026-12-18T00:00:00Z",
  })));
  render(<ProjectList/>);
  expect(await screen.findByText(/^0 files ·/)).toBeTruthy();
  expect(screen.getByText(/^1 file ·/)).toBeTruthy();
  expect(screen.getByText(/^2 files ·/)).toBeTruthy();
  expect(screen.getByText(/1 affected project · 1 advisory path ·/)).toBeTruthy();
});

it("distinguishes unchecked, incomplete and fully checked projects in rows and totals",async()=>{
  const rows=[
    {name:"local",checked:0,partial:true,mode:"local_only"},
    {name:"waiting",checked:0,partial:true,mode:"authorized_online"},
    {name:"partial",checked:1,partial:true,mode:"authorized_online"},
    {name:"verified",checked:2,partial:false,mode:"offline_index"},
  ].map(row=>({...row,key:row.name,files:[],packages:[],alerts:[],unchecked:row.partial?1:0,ended:"2026-12-18T00:00:00Z"}));
  vi.mocked(invoke).mockReset().mockResolvedValue(rows);
  render(<ProjectList/>);
  await screen.findByText("waiting");
  expect(screen.getAllByText(/0 alerts/)).toHaveLength(1);
  expect(screen.getAllByText(/Advisories not checked/)).toHaveLength(2);
  expect(screen.getByText(/No matches in checked versions/)).toBeTruthy();
  expect(screen.queryByText(/0 distinct advisories/)).toBeNull();
  const search=screen.getByRole("searchbox");
  fireEvent.change(search,{target:{value:"waiting"}});
  expect(screen.queryByText(/0 alerts|0 distinct advisories/)).toBeNull();
  fireEvent.change(search,{target:{value:"verified"}});
  expect(screen.getByText(/0 distinct advisories/)).toBeTruthy();
});

const feeds=[
  {ecosystem:"RubyGems",active:true,stale:true,source:"OSV",generated:"2026-12-01T00:00:00Z",records:5},
  {ecosystem:"npm",active:true,stale:false,source:"OSV",generated:"2026-12-28T00:00:00Z",records:7},
  {ecosystem:"RubyGems",active:false,stale:false,source:"OSV",generated:"2026-12-26T00:00:00Z",records:6},
];

it("shows the active feed for each ecosystem separately from previous imports",async()=>{
  vi.mocked(invoke).mockReset().mockResolvedValue(feeds);
  render(<OfflineIndex/>);
  fireEvent.click(screen.getByRole("button",{name:"Index history"}));
  expect(await screen.findByText(/RubyGems · Active · Stale/)).toBeTruthy();
  expect(screen.getByText(/npm · Active · Current/)).toBeTruthy();
  expect(screen.getByText(/RubyGems · Previous/)).toBeTruthy();
  expect(screen.getByRole("button",{name:"Delete index"})).toBeTruthy();
});

it("previews every generation of one feed and removes only the confirmed scope",async()=>{
  const items=feeds.map((f,i)=>({...f,sha256:"digest"+i}));
  const api=vi.mocked(invoke).mockReset().mockResolvedValueOnce(items).mockResolvedValueOnce([items[1]]);
  render(<OfflineIndex/>);
  fireEvent.click(screen.getByRole("button",{name:"Index history"}));
  const remove=await screen.findByRole("button",{name:"Remove RubyGems"});
  fireEvent.click(remove);
  expect(screen.getByRole("group",{name:"Remove RubyGems feeds"})).toHaveTextContent("2 RubyGems generations");
  fireEvent.click(screen.getByRole("button",{name:"Cancel"}));
  expect(api).toHaveBeenCalledTimes(1);
  fireEvent.click(remove);
  fireEvent.click(screen.getByRole("button",{name:"Confirm removal"}));
  expect(await screen.findByText(/Removed RubyGems/)).toBeTruthy();
  expect(api).toHaveBeenLastCalledWith("remove_offline_feeds",{ecosystem:"RubyGems",digests:["digest0","digest2"]});
  expect(screen.queryByText(/RubyGems · Active/)).toBeNull();
  expect(screen.getByText(/npm · Active/)).toBeTruthy();
});

it("keeps empty or inaccessible offline data separate from an online approval",async()=>{
  const scan=vi.fn(),onMode=vi.fn();
  const project={id:"empty",key:"local",name:"web",files:[],github:false,
    keys:["npm/@scope/example@1.0.0"],excluded:0,dependencies:1,issues:[]};
  const api=vi.mocked(invoke).mockReset().mockResolvedValueOnce([]).mockRejectedValueOnce("Unavailable");
  const setup=<ScanSetup project={project} mode="offline_index" onMode={onMode} onScan={scan}
    installed={false} onInstalled={vi.fn()} onSettings={vi.fn()} onBack={vi.fn()}/>;
  const view=render(setup);
  expect(screen.getByText("Checking local feeds…")).toBeTruthy();
  expect(await screen.findByRole("row",{name:/npm 1 Missing/})).toBeTruthy();
  expect(screen.getByRole("button",{name:"Scan"})).toBeDisabled();
  view.unmount();
  render(setup);
  expect(await screen.findByText(/Index unavailable/)).toBeTruthy();
  expect(screen.getByRole("button",{name:"Scan"})).toBeDisabled();
  expect(onMode).not.toHaveBeenCalled();
  expect(scan).not.toHaveBeenCalled();
  expect(api.mock.calls).toEqual([["offline_index",{operation:"status"}],["offline_index",{operation:"status"}]]);
});

it("adds before mode selection, then sends only the scan selection to the prepared project",async()=>{
  const preview={id:"id",key:"repo",name:"web",files:["package-lock.json"],github:false,
    keys:["npm/mini-util@1.2.3","RubyGems/mini-util@1.2.3","PyPI/demo@1.0.0"],excluded:0,dependencies:3,issues:[]};
  const prepareProject=vi.fn().mockResolvedValue(preview);
  const scanPrepared=vi.fn().mockRejectedValue(new Error("Stopped before sending"));
  vi.mocked(invoke).mockReset().mockImplementation(async(cmd)=>cmd==="offline_index"?feeds:[]);
  render(<App bridge={{getAppInfo:async()=>({brand:DEFAULT_BRAND,version:"0.1.0",protocolMajor:1,
    protocolSchemaVersion:"1.0.0",localOnlyDefault:true}),prepareProject,scanPrepared}}/>);
  expect(screen.queryByLabelText("Scan mode")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Project"}));
  fireEvent.click(await screen.findByRole("button",{name:/Add project/}));
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/tmp/repo"}});
  fireEvent.click(screen.getByRole("button",{name:"Add folder"}));
  const mode=await screen.findByLabelText("Scan mode");
  expect(prepareProject.mock.calls[0]?.[0]).toEqual({folder:"/tmp/repo"});
  expect(scanPrepared).not.toHaveBeenCalled();
  expect(screen.queryByRole("option",{name:/local only/i})).toBeNull();
  expect(mode).toHaveValue("authorized_online");
  expect(screen.getByText(/npm\/mini-util@1.2.3/)).toBeTruthy();
  fireEvent.change(mode,{target:{value:"offline_index"}});
  expect(screen.queryByText(/npm\/mini-util@1.2.3/)).toBeNull();
  expect(await screen.findByText(/Current feeds cover 1 of 3 public versions/)).toBeTruthy();
  expect(screen.getByRole("row",{name:/npm 1 Current/})).toBeTruthy();
  expect(screen.getByRole("row",{name:/RubyGems 1 Stale/})).toBeTruthy();
  expect(screen.getByRole("row",{name:/PyPI 1 Missing/})).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("offline_index",{operation:"status"});
  fireEvent.click(screen.getByRole("checkbox",{name:/Check installed npm/}));
  fireEvent.click(screen.getByRole("button",{name:"Manage feeds"}));
  expect(await screen.findByText("Offline advisory index")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Overview"}));
  expect(await screen.findByLabelText("Scan mode")).toHaveValue("offline_index");
  await screen.findByText(/Current feeds cover 1 of 3 public versions/);
  fireEvent.click(screen.getByRole("button",{name:"Scan"}));
  expect(await screen.findByText("Stopped before sending")).toBeTruthy();
  expect(scanPrepared.mock.calls[0]?.[1]).toBe("offline_index");
  expect(scanPrepared.mock.calls[0]?.[2]).toBe(true);
});

it("requires a separate click per public catalog and keeps previous data after failure",async()=>{
  const setKev=vi.fn(),setEpss=vi.fn();
  const api=vi.mocked(invoke).mockReset().mockResolvedValueOnce([]).mockResolvedValueOnce({ids:[],date:"2026-01-01",stale:true}).mockRejectedValueOnce("Timeout");
  function Screen(){return <Portfolio branch={useProjectTree()} kev={undefined} setKev={setKev} setEpss={setEpss} onProjects={vi.fn()} onOpen={vi.fn()}/>;}
  render(<Screen/>);
  fireEvent.click(screen.getByText(/Local KEV catalog/));
  expect(api).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByText("Download KEV once"));
  await waitFor(()=>expect(setKev).toHaveBeenCalledTimes(1));
  expect(api).toHaveBeenLastCalledWith("download_catalog",{source:"kev",approvedOrigin:"https://raw.githubusercontent.com"});
  fireEvent.click(screen.getByText(/Local EPSS forecast/));
  fireEvent.click(screen.getByText("Download EPSS once"));
  expect(await screen.findByText(/Previous catalog unchanged/)).toBeTruthy();
  expect(setEpss).not.toHaveBeenCalled();
});
