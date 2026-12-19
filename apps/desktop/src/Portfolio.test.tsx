import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { Portfolio } from "./views/Portfolio.js";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
it("counts shared advisories once and scopes search and refresh to eligible projects",async()=>{
  const rows=["alpha","beta","gamma"].map((name,i)=>({
    key:name,name,mode:i===1?"offline_index":"authorized_online",approved:i===0,partial:i===2,
    packages:[name+"-pkg"],alerts:[{id:"CVE-2026-1111",aliases:[],versions:["1.0.0"],package:"lib",paths:[name+" → lib"]}],
    candidates:[],unchecked:1,ended:"2026-12-19T00:00:00Z",
  }));
  vi.mocked(invoke).mockResolvedValue(rows);
  const open=vi.fn();
  render(<Portfolio kev={undefined} setKev={vi.fn()} onOpen={open} onProjects={vi.fn()}/>);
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
  render(<Portfolio kev={undefined} setKev={vi.fn()} onOpen={vi.fn()} onProjects={vi.fn()}/>);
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
  render(<Portfolio kev={undefined} setKev={vi.fn()} onOpen={vi.fn()} onProjects={vi.fn()}/>);
  expect(await screen.findByText("Local folders")).toBeTruthy();
  expect(screen.getByText("GitHub repositories")).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Expand local"}));
  expect(screen.getByText("web")).toBeTruthy();
  expect(screen.getByText("package-lock.json")).toBeTruthy();
  fireEvent.change(screen.getByRole("searchbox"),{target:{value:"github"}});
  expect(screen.queryByText("local")).toBeNull();
});
