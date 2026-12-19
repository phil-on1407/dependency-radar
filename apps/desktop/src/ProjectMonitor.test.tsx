import { act,render } from "@testing-library/react";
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
