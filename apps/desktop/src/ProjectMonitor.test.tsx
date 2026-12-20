import { act,render,fireEvent,screen,waitFor } from "@testing-library/react";
import { expect,it,vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { ProjectMonitor } from "./views/ProjectMonitor.js";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

it("debounces a local change and pauses changed online projects",async()=>{
  vi.useFakeTimers();
  try {
    const refresh=vi.fn();
    vi.mocked(invoke).mockImplementation(async command=>command==="get_monitor_settings"
      ? {projectKey:"project",watchLockfiles:true,dailyAdvisoryRefresh:true}
      : {changed:true,due:false,paused:false,next:1});
    for(const online of [false,true]) {
      const panel=render(<ProjectMonitor projectKey="project" scanId="a" busy={false} online={online} settings={false} refresh={refresh}/>);
      await act(async()=>{await vi.advanceTimersByTimeAsync(1);});
      expect(refresh).not.toHaveBeenCalled();
      await act(async()=>{await vi.advanceTimersByTimeAsync(25000);});
      expect(refresh).toHaveBeenCalledTimes(online?0:1);
      panel.unmount();refresh.mockClear();
    }
  }finally{vi.useRealTimers();}
});

it("requests permission only on opt-in and keeps native preference while muted",async()=>{
  const api=vi.mocked(invoke).mockReset();
  let granted=false;
  const saved:unknown[]=[];
  api.mockImplementation(async (cmd,args)=>{
    if(cmd==="get_monitor_settings")return {projectKey:"p",watchLockfiles:true,muted:false,osNotificationsEnabled:false};
    if(cmd==="request_notifications")return granted;
    if(cmd==="update_monitor_settings"){saved.push(args);return;}
    return {changed:false,due:false,next:0,notice:"Review Findings."};
  });
  render(<ProjectMonitor projectKey="p" scanId="s" online={false} busy={false} settings refresh={vi.fn()}/>);
  expect(await screen.findByText("Review Findings.")).toBeTruthy();
  const os=screen.getByLabelText(/Also send system/);
  expect(os).not.toBeChecked();
  expect(api.mock.calls.some(([cmd])=>cmd==="request_notifications")).toBe(false);
  fireEvent.click(os);
  expect(await screen.findByText(/System notifications unavailable/)).toBeTruthy();
  expect(saved).toHaveLength(0);
  expect(os).not.toBeChecked();
  granted=true;
  fireEvent.click(os);
  await waitFor(()=>expect(os).toBeChecked());
  fireEvent.click(screen.getByLabelText(/Mute all monitoring/));
  await waitFor(()=>expect(os).toBeDisabled());
  expect(saved[1]).toMatchObject({settings:{projectKey:"p",osNotificationsEnabled:true,muted:true}});
  expect(screen.queryByText("Review Findings.")).toBeNull();
});

it("discards a pending probe when the project closes",async()=>{
  const refresh=vi.fn();
  let resolve!:(probe:unknown)=>void;
  const wait=new Promise(r=>{resolve=r;});
  vi.mocked(invoke).mockReset().mockResolvedValueOnce({projectKey:"p",dailyAdvisoryRefresh:true}).mockReturnValueOnce(wait);
  const view=render(<ProjectMonitor projectKey="p" scanId="s" online busy={false} settings={false} refresh={refresh}/>);
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("monitor_probe",expect.objectContaining({projectKey:"p"})));
  view.unmount();
  await act(async()=>resolve({due:true,changed:false,next:1}));
  expect(refresh).not.toHaveBeenCalled();
});
