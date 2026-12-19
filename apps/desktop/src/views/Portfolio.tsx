import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";
import { tauriBridge, type ScanModeKey } from "../bridge.js";

type Alert = { id:string; package:string; versions:string[]; paths:string[]; aliases:string[] };
type Project = { key:string; name:string; status:string; ended:string; mode:ScanModeKey; missing:boolean; partial:boolean; stale:boolean; approved:boolean; candidates:string[]; unchecked:number; kev:number|null; alerts:Alert[]; packages:string[] };

export type EpssCatalog = {date:string;scores:Record<string,number>;stale:boolean};
export type KevCatalog = {date:string; ids:string[]; stale:boolean};
export function Portfolio({onOpen, onProjects, kev, setKev,epss,setEpss}: {
  epss?:EpssCatalog|undefined; setEpss?:(value:EpssCatalog|undefined)=>void;
  kev:KevCatalog|undefined; setKev:(value:KevCatalog|undefined)=>void;
  onOpen:(key:string)=>void; onProjects:()=>void}) {
  const [rows, setRows] = useState<Project[]>([]);
  const [query, setQuery] = useState("");
  const [notice, setNotice] = useState("Loading saved projects…");
  const [pending, setPending] = useState<string[]>([]);
  const [failures, setFailures] = useState<Record<string,string>>({});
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
  const visible = rows.filter(r => [r.name, ...r.packages, ...r.alerts.flatMap(a=>[a.id,...a.aliases])].some(v=>v.toLowerCase().includes(q)));
  const alerts = visible.flatMap(r=>r.alerts);
  const summary = {
    projects:visible.length, affectedProjects:visible.filter(r=>r.alerts.length).length,
    advisories:new Set(alerts.map(a=>a.id)).size,
    paths:alerts.reduce((n,a)=>n+a.paths.length,0),
    unchecked:visible.reduce((n,r)=>n+r.unchecked,0),
    incompleteProjects:visible.filter(r=>r.partial || r.stale || r.missing || failures[r.key]).length,
  };
  const eligible = visible.filter(r=>!r.missing && (r.mode!=="authorized_online" || r.approved)).slice(0,25);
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
    <h1 className="demo-heading">Portfolio</h1>
    <p className="demo-subtitle">Latest local snapshots. Partial and inventory-only scans retain previous alerts for review.</p>
    <div className="portfolio-tools">
      <input type="search" className="radar-input" aria-label="Search portfolio" placeholder="Project, package or advisory" value={query} onChange={e=>setQuery(e.target.value)} />
      {pending.length ? <Button variant="secondary" onClick={cancel}>Cancel refresh ({pending.length})</Button> :
        <Button variant="primary" disabled={!eligible.length} onClick={()=>void refresh()}>Refresh eligible ({eligible.length})</Button>}
      <Button variant="secondary" onClick={onProjects}>Manage projects</Button>
      <Button variant="ghost" disabled={!visible.length} onClick={()=>void navigator.clipboard.writeText(JSON.stringify(summary)).then(()=>setNotice("Copied totals without names or paths."),()=>setNotice("Clipboard unavailable."))}>Copy totals</Button>
    </div>
    <p role="status">{notice || (visible.length ? `${summary.advisories} distinct ${summary.advisories === 1 ? "advisory" : "advisories"} · ${summary.affectedProjects} affected projects · ${summary.paths} advisory paths · ${summary.unchecked} unchecked` : "No matching projects.")}</p>
    <details><summary>Local KEV catalog{kev ? ` · ${kev.date}${kev.stale ? " · Stale" : ""}` : " · Not loaded"}</summary>
      <label>Session only <input type="file" accept=".json" onChange={e=>{const file=e.target.files?.[0]; if(file) void catalog(file);}} /></label>
    </details>
    {setEpss && <details><summary>Local EPSS forecast{epss ? " · "+epss.date+(epss.stale?" · Stale":"") : " · Not loaded"}</summary>
      <label>FIRST EPSS JSON <input type="file" accept=".json" onChange={e=>{const file=e.target.files?.[0];if(file)void forecast(file);}}/></label>
      <p>Session only. Findings shows the highest reported 30-day probability across matching CVE aliases.</p>
    </details>}
    {visible.map(r=><article key={r.key}>
      <div className="portfolio-row">
        <div><strong>{r.name}</strong><br/><small>{r.mode.replaceAll("_"," ")} · {new Date(r.ended).toLocaleString()}</small></div>
        <span>{pending.includes(r.key) ? "Queued" : failures[r.key] ? "Failed" : r.missing ? "Root missing" : r.partial ? "Partial" : r.status}{r.stale ? " · Stale" : ""}</span>
        <span>{new Set(r.alerts.map(a=>a.id)).size} {new Set(r.alerts.map(a=>a.id)).size === 1 ? "alert" : "alerts"} · KEV {kev ? new Set(r.alerts.flatMap(a=>[a.id,...a.aliases]).filter(id=>kev.ids.includes(id))).size + (kev.stale ? " (stale)" : "") : "unknown"}<br/>{r.unchecked} unchecked</span>
        <Button variant="secondary" aria-label={`Open ${r.name}`} onClick={()=>onOpen(r.key)}>Open</Button>
      </div>
      {failures[r.key] && <p role="alert">{failures[r.key]}</p>}
      {r.alerts.length>0 && <details><summary>Versions and parent chains</summary>
        {r.alerts.map((a,i)=><div key={i}><strong>{a.id} · {a.package} {a.versions.join(", ")}</strong>
          {a.paths.length ? a.paths.map((path,j)=><div key={j}>{path}</div>) : <div>Path unknown</div>}</div>)}
      </details>}
      {r.mode==="authorized_online" && <details><summary>{r.approved ? "Manage OSV approval" : "Review public lookups"}</summary>
        <p>Only these public keys and returned advisory IDs can be sent to https://api.osv.dev on refresh. New keys require review. Permission expires after 30 days.</p>
        <pre style={{whiteSpace:"pre-wrap",maxHeight:170,overflow:"auto"}}>{r.candidates.join("\n") || "No public keys."}</pre>
        <Button variant="secondary" disabled={!r.approved && !r.candidates.length} onClick={()=>void consent(r)}>{r.approved ? "Revoke permission" : "Approve for this project"}</Button>
      </details>}
    </article>)}
  </div>;
}
