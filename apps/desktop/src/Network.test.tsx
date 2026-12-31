import {act,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {expect,it,vi} from "vitest";
import {DEFAULT_BRAND} from "@philon-radar/contracts";
import {invoke} from "@tauri-apps/api/core";
import {App} from "./App.js";

vi.mock("@tauri-apps/api/core",()=>({
  invoke:vi.fn(),
  Channel:class {constructor(public onmessage:(event:unknown)=>void){}},
}));

const info=async()=>({brand:DEFAULT_BRAND,version:"1.2.0",protocolMajor:1,protocolSchemaVersion:"1.0.0",localOnlyDefault:true});
const click=(name:string)=>fireEvent.click(screen.getByRole("button",{name}));
const evidence={first:1,last:300,receivedAt:270,sentAt:290,sent:10485760,received:4096};
const app={...evidence,id:"42-111",name:"Sync Test",pid:42,highUpload:true,chart:[[1000,20],null,[0,0]],
  peers:[{...evidence,ip:"192.0.2.8",port:443,protocol:"TCP",scope:"Other",new:true,interval:60}]};
function renderApp(){
  const api=vi.mocked(invoke).mockReset().mockResolvedValue(true);
  const view=render(<App bridge={{getAppInfo:info}}/>);
  return {api,...view};
}
async function start(){
  click("Network");
  fireEvent.click(await screen.findByRole("button",{name:"Start monitoring"}));
  click("Allow this session");
  const args=vi.mocked(invoke).mock.calls.find(([name])=>name==="network_start")?.[1] as {
    session:string;approved:boolean;events:{onmessage:(data:unknown)=>void};
  };
  expect(args.approved).toBe(true);
  function send(sequence:number,overrides:Record<string,unknown>={}){
    act(()=>args.events.onmessage({session:args.session,sequence,elapsed:300,seconds:300,sampledAt:1800000000,
      paused:false,warming:false,error:null,view:{apps:[app],skipped:0,gaps:[],from:0},...overrides}));
  }
  return {send,session:args.session};
}

it("keeps the collector off on launch, navigation, cancellation and unsupported hosts",async()=>{
  const {api}=renderApp();
  expect(api).not.toHaveBeenCalled();
  click("Network");
  fireEvent.click(await screen.findByRole("button",{name:"Start monitoring"}));
  expect(screen.getByText(/15 minutes in memory/)).toBeTruthy();
  click("Cancel");
  expect(api.mock.calls.map(([c])=>c)).toEqual(["network_available"]);
  click("Overview");
  api.mockResolvedValue(false);
  click("Network");
  expect(await screen.findByText(/requires macOS/i)).toBeTruthy();
  expect(screen.queryByRole("button",{name:"Start monitoring"})).toBeNull();
});

it("opens process evidence, restores focus and keeps hints local to this session",async()=>{
  renderApp();
  const {send}=await start();
  send(1);
  const search=screen.getByRole("searchbox",{name:"Find app or peer"});
  fireEvent.change(search,{target:{value:"unmatched"}});
  expect(screen.getByText("No matching processes")).toBeTruthy();
  fireEvent.change(search,{target:{value:"192.0.2.8"}});
  fireEvent.click(screen.getByRole("button",{name:/Sync Test/}));
  expect(screen.getByRole("heading",{name:"Sync Test"})).toBeTruthy();
  expect(screen.getByText(/Five upload bursts/)).toBeTruthy();
  expect(screen.getByText("↑ 10 MiB sent")).toBeTruthy();
  expect(screen.getByText("192.0.2.8")).toBeTruthy();
  click("Dismiss Regular activity");
  expect(screen.queryByText(/Five upload bursts/)).toBeNull();
  fireEvent.keyDown(window,{key:"Escape"});
  expect(screen.getByRole("button",{name:/Sync Test/})).toHaveFocus();
  expect(screen.getByRole("searchbox",{name:"Find app or peer"})).toHaveValue("192.0.2.8");
  click("Settings");
  expect(screen.getByRole("button",{name:"Stop and clear"})).toBeEnabled();
  click("Network");
  fireEvent.click(screen.getByRole("button",{name:/Sync Test/}));
  expect(screen.queryByText(/Five upload bursts/)).toBeNull();
  expect(JSON.stringify(localStorage)).not.toContain("192.0.2.8");
});

it("controls the approved session and drops stale, paused and late updates",async()=>{
  const {api}=renderApp();
  const {session,send}=await start();
  send(1,{warming:true});
  expect(screen.getByText(/Establishing a baseline/)).toBeTruthy();
  send(2);
  fireEvent.change(screen.getByLabelText("Time window"),{target:{value:"60"}});
  expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"window",seconds:60}});
  send(3,{seconds:60});
  click("Pause");
  expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"pause"}});
  send(4,{paused:true,seconds:60});
  send(3);
  send(10,{session:"other"});
  click("Resume");
  expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"resume"}});
  send(5,{view:{apps:[app],skipped:4,gaps:[100],from:0}});
  expect(screen.getByText(/4 skipped/)).toBeTruthy();
  click("Stop and clear");
  expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"stop"}});
  send(6);
  expect(screen.queryByText("Sync Test")).toBeNull();
  expect(await screen.findByRole("button",{name:"Start monitoring"})).toBeEnabled();
});

it("clears errors and data on interrupted sessions without disclosing native errors",async()=>{
  const {api}=renderApp();
  const {send}=await start();
  send(1);
  send(2,{error:"Access interrupted.",view:null});
  expect(screen.queryByText("Sync Test")).toBeNull();
  expect(screen.getByRole("alert")).toHaveTextContent("Access interrupted.");
  api.mockRejectedValueOnce(new Error("CANARY_PRIVILEGED_PATH"));
  click("Start monitoring");
  click("Allow this session");
  await waitFor(()=>expect(screen.getByRole("alert")).toHaveTextContent(/Unable to start/));
  expect(screen.queryByText(/CANARY_PRIVILEGED_PATH/)).toBeNull();
});

it("does not turn an unknown measurement into zero and clears stale data if the channel goes silent",async()=>{
  const {api}=renderApp();
  const {session,send}=await start();
  vi.useFakeTimers();
  try{
    send(1,{view:{apps:[{...app,sent:null,received:null,peers:[],highUpload:false}],skipped:0,gaps:[],from:0}});
    expect(screen.queryByText(/0 processes with traffic/)).toBeNull();
    expect(screen.getByText("↑ —")).toBeTruthy();
    await act(async()=>{await vi.advanceTimersByTimeAsync(12500);});
    expect(screen.getByRole("alert")).toHaveTextContent(/updates stopped/);
    expect(screen.queryByText("Sync Test")).toBeNull();
    expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"stop"}});
  }finally{vi.useRealTimers();}
});

it("preserves a prepared project and releases the network session on unmount",async()=>{
  const api=vi.mocked(invoke).mockReset().mockResolvedValue(true);
  const scanPrepared=vi.fn();
  const {unmount}=render(<App bridge={{getAppInfo:info,scanPrepared,prepareProject:async()=>({
    id:"preview",key:"repo",name:"Project 1",github:false,keys:["npm/package@1.0.0"],dependencies:1,
    files:["package-lock.json"],excluded:0,issues:[],
  })}}/>);
  click("Open project");
  fireEvent.change(screen.getByLabelText("Local repository path"),{target:{value:"/synthetic/project"}});
  click("Add folder");
  await screen.findByLabelText("Scan mode");
  const {send,session}=await start();
  send(1);
  click("Overview");
  expect(screen.getByLabelText("Scan mode")).toBeTruthy();
  expect(scanPrepared).not.toHaveBeenCalled();
  expect(screen.queryByText("Sync Test")).toBeNull();
  send(2,{paused:true});
  click("Network · Paused");
  expect(screen.getByRole("button",{name:"Resume"})).toBeEnabled();
  unmount();
  expect(api).toHaveBeenCalledWith("network_control",{session,action:{type:"stop"}});
});
