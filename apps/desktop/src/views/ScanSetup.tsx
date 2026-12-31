import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";
import type { PreparedProject, ScanModeKey } from "../bridge.js";
import type { Feed } from "./OfflineIndex.js";

export function ScanSetup({project,mode,onMode,installed,onInstalled,onSettings,onScan,onBack}:{
  project:PreparedProject;
  mode:ScanModeKey;
  onMode:(mode:ScanModeKey)=>void;
  installed:boolean;
  onInstalled:(checked:boolean)=>void;
  onSettings:()=>void;
  onScan:()=>void;
  onBack:()=>void;
}){
  const [feeds,setFeeds]=useState<Feed[]|null>();
  const online=mode==="authorized_online";
  const count=project.keys.length;
  useEffect(()=>{
    if(online || !count)return;
    let active=true;
    void invoke<Feed[]>("offline_index",{operation:"status"}).then(
      rows=>{if(active)setFeeds(rows);},
      ()=>{if(active)setFeeds(null);},
    );
    return ()=>{active=false;};
  },[online,count]);
  const counts=new Map<string,number>();
  if(!online)for(const key of project.keys){
    const ecosystem=key.slice(0,key.indexOf("/"));
    counts.set(ecosystem,(counts.get(ecosystem)??0)+1);
  }
  const rows=[...counts].map(([ecosystem,versions])=>({
    ecosystem,versions,feed:feeds?.find(f=>f.active && f.ecosystem===ecosystem),
  }));
  const current=rows.reduce((sum,r)=>sum+(r.feed && !r.feed.stale?r.versions:0),0);
  return <section className="scan-setup v2-panel" aria-label="Scan setup">
    <h1 className="demo-heading">{project.name}</h1>
    <p role="status">Project added · {project.dependencies} dependencies · No advisory check has run yet.</p>
    <details><summary>{project.files.length} dependency {project.files.length===1?"file":"files"}</summary>
      <ul>{project.files.map(file=><li key={file}><code>{file}</code></li>)}</ul>
    </details>
    <label>Scan mode
      <select autoFocus className="radar-select" value={mode} onChange={e=>{setFeeds(undefined);onMode(e.target.value as ScanModeKey);}}>
        <option value="authorized_online">OSV online</option>
        <option value="offline_index">Offline OSV index</option>
      </select>
    </label>
    {count===0 ? <p role="alert">No exact public versions to check. Open the project root with a supported lockfile and verified package sources. A manifest range alone cannot establish a CVE match.</p>
    : online ? <>
      <p>Scan approves the {count} public package {count===1?"version":"versions"} below for this project for 30 days.
        Only these names, ecosystems, versions and returned advisory IDs go to https://api.osv.dev. Revoke access in Settings.</p>
      <pre tabIndex={0} aria-label="Public versions for OSV">{project.keys.join("\n")}</pre>
    </> : <>
      <div className="v2-between">
        <strong>Offline coverage</strong>
        <Button variant="secondary" onClick={onSettings}>Manage feeds</Button>
      </div>
      {feeds===undefined ? <p role="status">Checking local feeds…</p>
        : feeds===null ? <p role="alert">Index unavailable. Check the local index in Settings.</p>
        : <>
          <p role="status">Current feeds cover {current} of {count} public {count===1?"version":"versions"}. No advisory requests leave this device.</p>
          <div className="v2-table-wrap">
            <table className="v2-table" aria-label="Offline feed coverage">
              <thead><tr><th>Ecosystem</th><th>Versions</th><th>Feed</th><th>Generated</th></tr></thead>
              <tbody>{rows.map(({ecosystem,versions,feed})=><tr key={ecosystem}>
                <td>{ecosystem}</td><td>{versions}</td><td>{!feed?"Missing":feed.stale?"Stale":"Current"}</td>
                <td>{feed?new Date(feed.generated).toLocaleDateString():"—"}</td>
              </tr>)}</tbody>
            </table>
          </div>
          {current<count && <p role="alert">{current?"Partial coverage. ":""}Import feeds from the last seven days in Settings, then return to Overview.</p>}
        </>}
    </>}
    {project.excluded>0 && <small>{project.excluded} excluded · Private, local, unresolved or unverified sources are skipped.</small>}
    {project.issues.length>0 && <details open={!count}><summary>File review</summary>
      <ul>{project.issues.map((issue,i)=><li key={i}>{issue}</li>)}</ul>
    </details>}
    {!project.github && <label><input type="checkbox" checked={installed} onChange={e=>onInstalled(e.target.checked)}/> Check installed npm versions locally</label>}
    <div className="project-actions">
      <Button variant="primary" disabled={!count || (!online && !current)} onClick={onScan}>Scan</Button>
      <Button onClick={onBack}>Back to Project</Button>
    </div>
  </section>;
}
