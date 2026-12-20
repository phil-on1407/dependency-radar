import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

type Settings = {
  projectKey:string; watchLockfiles:boolean; dailyAdvisoryRefresh:boolean; muted:boolean; osNotificationsEnabled:boolean;
};
type Probe = { changed:boolean; paused:boolean; due:boolean; next:number; notice?:string|null };

export function ProjectMonitor({projectKey, scanId,online,busy,settings,refresh}:{
  projectKey:string; scanId:string; online:boolean; busy:boolean; settings:boolean; refresh:()=>void;
}) {
  const [config,setConfig]=useState<Settings>();
  const [saving,setSaving]=useState(false);
  const [notice,setNotice]=useState("");
  const [permissionNotice,setPermissionNotice]=useState("");
  const [next,setNext]=useState<number>();
  const lastAttempt=useRef("");
  const callback=useRef(refresh);
  callback.current=refresh;
  useEffect(()=>{
    let active=true;
    void invoke<Settings>("get_monitor_settings",{projectKey}).then(v=>{
      if(active && v.projectKey===projectKey)setConfig(v);
    }).catch(()=>{if(active)setNotice("Could not load monitoring settings.");});
    return ()=>{active=false;};
  },[projectKey]);

  useEffect(()=>{
    if(!config || busy || saving || (!config.watchLockfiles && !(online&&config.dailyAdvisoryRefresh)))return;
    let active=true, pending=false, changed=false;
    async function tick(){
      if(pending||!active)return;
      pending=true;
      try{
        const result=await invoke<Probe>("monitor_probe",{projectKey,scanId,confirmChange:changed});
        if(!active)return;
        setNext(result.next);
        const stable=changed && result.changed;
        changed=result.changed;
        if(online && (result.paused || !navigator.onLine || result.changed)){
          setNotice(result.changed ? "Dependency files changed. Rescan to review public lookups." :
            result.paused ? "Scheduled lookup paused. Review project approval." : "Scheduled lookup paused while offline.");
        }else if((!online && stable) || (online && result.due)){
          if(lastAttempt.current!==scanId) {
            lastAttempt.current=scanId;
            setNotice("Refreshing the open project…");
            callback.current();
          }else setNotice("Automatic retry paused. Rescan manually to resume.");
        }else setNotice(result.notice??"");
      }catch(e){if(active)setNotice(String(e));}
      finally{pending=false;}
    }
    void tick();
    const timer=window.setInterval(()=>void tick(),config.watchLockfiles?10000:60000);
    return ()=>{active=false;window.clearInterval(timer);};
  },[projectKey,scanId,online,config,busy,saving]);

  async function update(patch:Partial<Settings>){
    if(!config)return;
    const updated={...config,...patch};
    setSaving(true);
    try{
      if(patch.osNotificationsEnabled){
        const allowed=await invoke<boolean>("request_notifications").catch(()=>false);
        if(!allowed){
          setPermissionNotice("System notifications unavailable. Monitoring notices will still appear here.");
          return;
        }
      }
      await invoke("update_monitor_settings",{settings:updated});
      setPermissionNotice("");
      setConfig(updated);setNotice("");lastAttempt.current="";
    }catch{setNotice("Could not save monitoring settings.");}
    finally{setSaving(false);}
  }
  if(!settings)return notice && !config?.muted ? <p role="status">{notice}</p> : null;
  return <><strong>Monitor this project while open</strong>
    <label><input type="checkbox" disabled={!config||saving||busy} checked={!!config?.watchLockfiles}
      onChange={e=>void update({watchLockfiles:e.target.checked})}/> Watch dependency files for changes</label>
    <small>Local scans refresh after two checks. Online projects wait for a manual rescan when files change.</small>
    <label><input type="checkbox" disabled={!config||saving||busy||!online} checked={!!config?.dailyAdvisoryRefresh}
      onChange={e=>void update({dailyAdvisoryRefresh:e.target.checked})}/> Refresh approved OSV lookups every 24 hours</label>
    <small>{!online ? "Requires Authorized online mode and project approval." :
      config?.dailyAdvisoryRefresh && next ? "Next check due "+new Date(next*1000).toLocaleString() : "No AI calls or new permissions."}</small>
    <label><input type="checkbox" disabled={!config||saving||busy||config.muted} checked={!!config?.osNotificationsEnabled}
      onChange={e=>void update({osNotificationsEnabled:e.target.checked})}/> Also send system notifications</label>
    <small>Only the update type and counts appear outside the app. Enable file watching or daily refresh to receive notices.</small>
    {permissionNotice && <p role="status">{permissionNotice}</p>}
    <label><input type="checkbox" disabled={!config||saving||busy} checked={!!config?.muted}
      onChange={e=>void update({muted:e.target.checked})}/> Mute all monitoring notices for this project</label>
    {notice && !config?.muted && <p role="status">{notice}</p>}
  </>;
}
