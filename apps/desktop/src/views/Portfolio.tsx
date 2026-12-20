import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ProjectSource } from "./ProjectsHome.js";
import { Button, ChevronRightIcon, ChevronDownIcon } from "@philon-radar/ui";
import { tauriBridge, type ProjectSourceInput, type ScanModeKey } from "../bridge.js";

type Alert = { id:string; package:string; versions:string[]; paths:string[]; aliases:string[] };
type Project = { files?:string[]; github?:boolean; key:string; name:string; status:string; ended:string; mode:ScanModeKey; missing:boolean; partial:boolean; stale:boolean; approved:boolean; candidates:string[]; checked:number; unchecked:number; kev:number|null; alerts:Alert[]; packages:string[] };

function verified(row:Project){
  return row.checked>0 && !row.partial && !row.stale && !row.unchecked && !row.missing;
}

function alertLabel(row:Project){
  const count=new Set(row.alerts.map(a=>a.id)).size;
  if(count)return count+(row.checked===0?" previous":"")+(count===1?" alert":" alerts");
  if(row.status==="ready")return "Not scanned";
  if(!row.checked)return "Advisories not checked";
  return verified(row) ? "0 alerts" : "No matches in checked versions";
}

export type EpssCatalog = {date:string;scores:Record<string,number>;stale:boolean};
export type KevCatalog = {date:string; ids:string[]; stale:boolean};
// Keep only expansion choices in the app session. Each visit reloads the actual rows.
export function useProjectTree(){
  const [changed,setChanged]=useState<Set<string>>(()=>new Set());
  function branch(id:string,defaultOpen=false){
    const open=changed.has(id)!==defaultOpen;
    function toggle(){
      setChanged(current=>{
        const next=new Set(current);
        if(next.has(id))next.delete(id);else next.add(id);
        return next;
      });
    }
    return {open,toggle};
  }
  return branch;
}

type TreeBranch=ReturnType<typeof useProjectTree>;

export function Portfolio({branch,onAdd,onOpen, onProjects, kev, setKev,epss,setEpss}: {
  branch:TreeBranch;
  onAdd?:(source:ProjectSourceInput)=>void;
  epss?:EpssCatalog|undefined; setEpss?:(value:EpssCatalog|undefined)=>void;
  kev:KevCatalog|undefined; setKev:(value:KevCatalog|undefined)=>void;
  onOpen:(key:string)=>void; onProjects:()=>void}) {
  const [rows, setRows] = useState<Project[]>([]);
  const [adding,setAdding]=useState(false);
  const [query, setQuery] = useState("");
  const [notice, setNotice] = useState("Loading saved projects…");
  const [pending, setPending] = useState<string[]>([]);
  const [failures, setFailures] = useState<Record<string,string>>({});
  const [downloading,setDownloading]=useState("");
  const downloadId=useRef(0);
  useEffect(()=>()=>{downloadId.current++;},[]);
  async function download(source:"kev"|"epss"){
    const id=++downloadId.current;
    const approvedOrigin=source==="kev"?"https://raw.githubusercontent.com":"https://epss.empiricalsecurity.com";
    setDownloading(source);
    setNotice("Downloading "+source.toUpperCase()+"…");
    try{
      const data=await invoke<KevCatalog|EpssCatalog>("download_catalog",{source,approvedOrigin});
      if(id!==downloadId.current)return;
      if("ids" in data)setKev(data);
      else setEpss?.(data);
      setNotice(source.toUpperCase()+" loaded for this session · "+data.date+(data.stale?" · Stale":""));
    }catch(e){
      if(id===downloadId.current)setNotice("Download failed. Previous catalog unchanged. "+String(e));
    }finally{if(id===downloadId.current)setDownloading("");}
  }
  async function forecast(file: File) {
    try {
      if (file.size>16777216) throw new Error("EPSS file exceeds 16 MiB.");
      setEpss?.(await invoke("epss_catalog", {raw:await file.text()}));
    } catch(e){setEpss?.(undefined);setNotice(String(e));}
  }
  async function catalog(file: File) {
    try {
      if (file.size>16777216) throw new Error("KEV file exceeds 16 MiB.");
      setKev(await invoke("kev_catalog", { raw:await file.text() }));
    } catch (e) { setKev(undefined); setNotice(String(e)); }
  }
  const job = useRef("");
  const load = useCallback(async () => {
    try {
      const result = await invoke<Project[]>("portfolio");
      setRows(result);
      setNotice(result.length ? "" : "Open a project and run a scan to add it here.");
    } catch { setNotice("Could not load project history. Open the desktop app and retry."); }
  }, []);
  function cancel() {
    if (job.current) void invoke("cancel_scan", { jobId: job.current });
    job.current = "";
    setPending([]);
    setNotice("Refresh canceled.");
  }
  useEffect(() => { void load(); return () => { if (job.current) void invoke("cancel_scan", {jobId: job.current}); job.current = ""; }; }, [load]);

  const q = query.trim().toLowerCase();
  const visible = rows.filter(r => [r.name, ...(r.files??[]), ...r.packages, ...r.alerts.flatMap(a=>[a.id,...a.aliases])].some(v=>v.toLowerCase().includes(q)));
  const alerts = visible.flatMap(r=>r.alerts);
  const summary = {
    projects:visible.length, affectedProjects:visible.filter(r=>r.alerts.length).length,
    advisories:new Set(alerts.map(a=>a.id)).size,
    paths:alerts.reduce((n,a)=>n+a.paths.length,0),
    unchecked:visible.reduce((n,r)=>n+r.unchecked,0),
    incompleteProjects:visible.filter(r=>!verified(r) || failures[r.key]).length,
  };
  const noVerifiedTotal = summary.incompleteProjects>0 && !summary.advisories;
  const eligible = visible.filter(r=>r.status!=="ready" && !r.missing && (r.mode!=="authorized_online" || r.approved)).slice(0,25);
  async function refresh() {
    setPending(eligible.map(r=>r.key));
    const errors:Record<string,string> = {};
    for (const r of eligible) {
      const jobId = crypto.randomUUID();
      job.current=jobId;
      try { await tauriBridge.refreshProject?.(r.key,jobId,event=>{
        if(job.current===jobId) setNotice(`${r.name} · ${event.message}${event.total?" · "+event.completed+"/"+event.total:""}`);
      }); }
      catch (e) { errors[r.key]=String(e); }
      if (job.current!==jobId) return;
      setPending(keys=>keys.filter(k=>k!==r.key));
    }
    job.current="";
    setFailures(errors);
    await load();
  }
  async function consent(r:Project) {
    try {
      await invoke("portfolio_consent",{key:r.key,keys:r.approved ? [] : r.candidates});
      await load();
    } catch(e) { setNotice(String(e)); }
  }
  return <div className="portfolio">
    <div className="v2-between">
      <h1 className="demo-heading">Project</h1>
      {onAdd && <Button variant={adding?"secondary":"primary"} disabled={!!pending.length}
        aria-expanded={adding} onClick={()=>setAdding(!adding)}>{adding?"Close form":"+ Add project"}</Button>}
    </div>
    {adding && onAdd && <ProjectSource expanded onAdd={onAdd} scanning={false}/>}
    <p className="demo-subtitle">Open a saved snapshot or expand a project to inspect its dependency files and findings.</p>
    <div className="portfolio-tools">
      <input type="search" className="radar-input" aria-label="Search projects" placeholder="Project, file, package or advisory" value={query} onChange={e=>setQuery(e.target.value)} />
      {pending.length ? <Button variant="secondary" onClick={cancel}>Cancel refresh ({pending.length})</Button> :
        <Button variant="primary" disabled={!eligible.length} onClick={()=>void refresh()}>Refresh eligible ({eligible.length})</Button>}
      <Button variant="secondary" onClick={onProjects}>Manage projects</Button>
      <Button variant="ghost" disabled={!visible.length} onClick={()=>void navigator.clipboard.writeText(JSON.stringify(summary)).then(()=>setNotice("Copied totals without names or paths."),()=>setNotice("Clipboard unavailable."))}>Copy totals</Button>
    </div>
    <p role="status">{notice || (noVerifiedTotal ? "Advisory coverage incomplete · "+summary.unchecked+" unchecked" : visible.length ? `${summary.advisories} distinct ${summary.advisories === 1 ? "advisory" : "advisories"} · ${summary.affectedProjects} affected project${summary.affectedProjects===1?"":"s"} · ${summary.paths} advisory path${summary.paths===1?"":"s"} · ${summary.unchecked} unchecked` : "No matching projects.")}</p>
    {[false,true].map(remote=>{
      const group=visible.filter(r=>!!r.github===remote);
      if(!group.length)return null;
      const source=branch("source:"+remote,true);
      return <details key={String(remote)} className="source-group" open={source.open}>
        <summary onClick={e=>{e.preventDefault();source.toggle();}}><span>{remote?"GitHub repositories":"Local folders"}</span> <small>{group.length}</small></summary>
        <ul className="project-tree">
        {group.map(r=>{
          const {open,toggle}=branch(r.key);
          const files=r.files??[];
          return <li key={r.key}>
      <div className="portfolio-row">
        <button type="button" className="project-branch" aria-expanded={open} aria-label={(open?"Collapse ":"Expand ")+r.name}
          onClick={toggle}>
          {open?<ChevronDownIcon size={16}/>:<ChevronRightIcon size={16}/>}
          <Folder/>
          <span><strong>{r.name}</strong><small>{files.length} {files.length===1?"file":"files"} · {new Date(r.ended).toLocaleDateString()}</small></span>
        </button>
        <span>{pending.includes(r.key) ? "Queued" : failures[r.key] ? "Failed" : r.missing ? "Root missing" : r.status==="ready" ? "Ready to scan" : r.partial ? "Partial" : r.status}{r.stale ? " · Stale" : ""}</span>
        <span>{alertLabel(r)}{r.alerts.length>0 && <> · KEV {kev ? new Set(r.alerts.flatMap(a=>[a.id,...a.aliases]).filter(id=>kev.ids.includes(id))).size + (kev.stale ? " (stale)" : "") : "unknown"}</>}<br/>{r.unchecked} unchecked</span>
        <div className="project-actions">
          {r.status!=="ready" && <Button disabled={!!pending.length} variant="secondary" aria-label={`Open ${r.name}`} onClick={()=>onOpen(r.key)}>Open</Button>}
          {onAdd && !r.missing && <Button disabled={!!pending.length} variant="secondary" aria-label={`Set up scan for ${r.name}`} onClick={()=>onAdd({saved:r.key})}>Scan…</Button>}
        </div>
      </div>
      {failures[r.key] && <p role="alert">{failures[r.key]}</p>}
      {open && <div className="project-contents">
        {remote && <small>https://github.com/{r.name} · Default branch</small>}
        {files.length ? <FileBranches paths={files} prefix={r.key} branch={branch}/> : <small>No input files recorded.</small>}
      {r.alerts.length>0 && <details><summary>Versions and parent chains</summary>
        {r.alerts.map((a,i)=><div key={i}><strong>{a.id} · {a.package} {a.versions.join(", ")}</strong>
          {a.paths.length ? a.paths.map((path,j)=><div key={j}>{path}</div>) : <div>Path unknown</div>}</div>)}
      </details>}
      {r.status!=="ready" && r.mode==="authorized_online" && r.candidates.length>0 && <details><summary>{r.approved ? "Manage OSV approval" : "Review public lookups"}</summary>
        <p>Only these public keys and returned advisory IDs can be sent to https://api.osv.dev on refresh. New keys require review. Permission expires after 30 days.</p>
        <pre style={{whiteSpace:"pre-wrap",maxHeight:170,overflow:"auto"}}>{r.candidates.join("\n") || "No public keys."}</pre>
        <Button variant="secondary" disabled={!r.approved && !r.candidates.length} onClick={()=>void consent(r)}>{r.approved ? "Revoke permission" : "Approve for this project"}</Button>
      </details>}
      </div>}
    </li>})}
        </ul>
      </details>;
    })}
    <div className="project-catalogs">
    <details><summary>Local KEV catalog{kev ? ` · ${kev.date}${kev.stale ? " · Stale" : ""}` : " · Not loaded"}</summary>
      <p>Download the full CISA catalog from raw.githubusercontent.com/cisagov/kev-data. No project data is sent.</p>
      <Button disabled={!!downloading} onClick={()=>void download("kev")}>Download KEV once</Button>
      <label>Session only <input disabled={!!downloading} type="file" accept=".json" onChange={e=>{const file=e.target.files?.[0]; if(file) void catalog(file);}} /></label>
    </details>
    {setEpss && <details><summary>Local EPSS forecast{epss ? " · "+epss.date+(epss.stale?" · Stale":"") : " · Not loaded"}</summary>
      <p>Download the daily CSV from epss.empiricalsecurity.com. No CVE list or project data is sent.</p>
      <Button disabled={!!downloading} onClick={()=>void download("epss")}>Download EPSS once</Button>
      <label>FIRST EPSS JSON <input disabled={!!downloading} type="file" accept=".json" onChange={e=>{const file=e.target.files?.[0];if(file)void forecast(file);}}/></label>
      <p>Session only. Findings shows the highest reported 30-day probability across matching CVE aliases.</p>
    </details>}
    </div>
  </div>;
}

function Folder(){
  return <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true">
    <path strokeLinejoin="round" d="M2 6a2 2 0 0 1 2-2h6l3 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z"/><path d="M2 10h20"/>
  </svg>;
}

function FileBranches({paths,prefix,branch,depth=0}:{paths:string[];prefix:string;branch:TreeBranch;depth?:number}){
  const folders=new Map<string,string[]>();
  const files:string[]=[];
  for(const path of paths){
    const split=path.indexOf("/");
    if(split<0 || depth>=12){files.push(path);continue;}
    const name=path.slice(0,split);
    if(!folders.has(name))folders.set(name,[]);
    folders.get(name)?.push(path.slice(split+1));
  }
  return <ul className="file-branches">
    {[...folders].map(([name,children])=>{
      const path=prefix+"/"+name;
      const {open,toggle}=branch(path,depth<2);
      return <li key={name}><details open={open}>
        <summary onClick={e=>{e.preventDefault();toggle();}}><Folder/> <span>{name}</span></summary>
        <FileBranches paths={children} prefix={path} branch={branch} depth={depth+1}/>
      </details></li>;
    })}
    {files.map(file=><li key={file}><span className="radar-mono">{file}</span></li>)}
  </ul>;
}
