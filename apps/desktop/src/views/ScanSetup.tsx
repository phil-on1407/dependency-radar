import { useState } from "react";
import { Button } from "@philon-radar/ui";
import type { PreparedProject, ScanModeKey } from "../bridge.js";

export function ScanSetup({project,onScan,onBack}:{
  project:PreparedProject;
  onScan:(mode:ScanModeKey,installed:boolean)=>void;
  onBack:()=>void;
}){
  const [mode,setMode]=useState<ScanModeKey>("authorized_online");
  const [installed,setInstalled]=useState(false);
  const online=mode==="authorized_online";
  const count=project.keys.length;
  return <section className="scan-setup v2-panel" aria-label="Scan setup">
    <h1 className="demo-heading">{project.name}</h1>
    <p role="status">Project added · {project.dependencies} dependencies · No advisory check has run yet.</p>
    <details><summary>{project.files.length} dependency {project.files.length===1?"file":"files"}</summary>
      <ul>{project.files.map(file=><li key={file}><code>{file}</code></li>)}</ul>
    </details>
    <label>Scan mode
      <select autoFocus className="radar-select" value={mode} onChange={e=>setMode(e.target.value as ScanModeKey)}>
        <option value="authorized_online">OSV online</option>
        <option value="offline_index">Offline OSV index</option>
      </select>
    </label>
    {count===0 ? <p role="alert">No exact public versions to check. Open the project root with a supported lockfile and verified package sources. A manifest range alone cannot establish a CVE match.</p>
    : online ? <>
      <p>Scan approves the {count} public package {count===1?"version":"versions"} below for this project for 30 days.
        Only these names, ecosystems, versions and returned advisory IDs go to https://api.osv.dev. Revoke access in Settings.</p>
      <pre tabIndex={0} aria-label="Public versions for OSV">{project.keys.join("\n")}</pre>
    </> : <p>Check {count} public versions using the index imported in Settings. No advisory requests will leave this device.</p>}
    {project.excluded>0 && <small>{project.excluded} excluded · Private, local, unresolved or unverified sources are skipped.</small>}
    {project.issues.length>0 && <details open={!count}><summary>File review</summary>
      <ul>{project.issues.map((issue,i)=><li key={i}>{issue}</li>)}</ul>
    </details>}
    {!project.github && <label><input type="checkbox" checked={installed} onChange={e=>setInstalled(e.target.checked)}/> Check installed npm versions locally</label>}
    <div className="project-actions">
      <Button variant="primary" disabled={!count} onClick={()=>onScan(mode,installed)}>Scan</Button>
      <Button onClick={onBack}>Back to Project</Button>
    </div>
  </section>;
}
