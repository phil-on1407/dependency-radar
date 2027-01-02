import { useReviews } from "./ReviewDecisionPanel.js";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";
import type { ComparisonReport } from "@philon-radar/contracts";
import type { StoredScanSummaryDto } from "../bridge.js";

type Changes={added:string[];removed:string[];issues:string[]};

function Replacement({files,scanId}:{files:string[];scanId:string}){
  const [file,setFile]=useState(files[0]??"");
  const [changes,setChanges]=useState<Changes>();
  const [busy,setBusy]=useState(false);
  const [notice,setNotice]=useState("");
  async function preview(){
    setBusy(true);setNotice("");setChanges(undefined);
    try{
      const result=await invoke<Changes|null>("compare_replacement",{scanId,relative:file});
      if(result)setChanges(result);
      else setNotice("Selection canceled.");
    }catch(e){setNotice(String(e));}
    finally{setBusy(false);}
  }
  if(!files.length)return null;
  return <details className="v2-panel">
    <summary>Preview a replacement lockfile</summary>
    <p>Choose a file with the same name from another folder. Compare package versions and parent edges with the current snapshot in memory. No files are changed or sent. Rescan after applying changes to verify CVEs.</p>
    <div className="v2-between">
      <select aria-label="Lockfile to replace" className="radar-select" value={file} disabled={busy} onChange={e=>{setFile(e.target.value);setChanges(undefined);setNotice("");}}>
        {files.map(f=><option key={f}>{f}</option>)}
      </select>
      <Button disabled={busy} onClick={()=>void preview()}>Choose replacement…</Button>
    </div>
    <p role="status">{busy?"Reading replacement…":notice}</p>
    {changes && <>
      <strong>Inventory only · CVEs unverified</strong>
      {changes.issues.length>0 && <p>Partial input · {changes.issues.join(", ")}</p>}
      {(["removed","added"] as const).map(kind=><details open={changes[kind].length<20} key={kind}>
        <summary>{kind==="added"?"Added":"Removed"} ({changes[kind].length})</summary>
        <ul>{changes[kind].map(line=><li key={line}>{line}</li>)}</ul>
      </details>)}
    </>}
  </details>;
}

export function HistoryCompare({projectKey,target,files}: {projectKey:string;target:string;files:string[]}) {
  const reviews=useReviews(target);
  const [list,setList]=useState<StoredScanSummaryDto[]>([]);
  const [baseline,setBaseline]=useState("");
  const [report,setReport]=useState<ComparisonReport>();
  const [status,setStatus]=useState("Loading project history…");
  useEffect(()=>{
    let active=true;
    void invoke<StoredScanSummaryDto[]>("project_history",{projectKey}).then(scans=>{
      if(!active)return;
      const options=scans.filter(s=>s.scanId!==target && ["completed","incomplete"].includes(s.status));
      setList(options);
      setBaseline(options[0]?.scanId ?? "");
      setStatus(options.length ? "" : "Rescan this project to compare two saved snapshots.");
    }).catch(()=>{if(active)setStatus("Project history is unavailable.");});
    return ()=>{active=false;};
  },[projectKey,target]);
  async function compare(){
    setReport(undefined);setStatus("Comparing…");
    try {
      setReport(await invoke<ComparisonReport>("compare_snapshots",{baselineScanId:baseline,targetScanId:target,baselineLabel:"Baseline",targetLabel:"Current scan"}));
      setStatus("");
    }catch(e){setStatus(String(e));}
  }
  return <section style={{overflowWrap:"anywhere"}}>
    <h1 className="demo-heading">Compare scans</h1>
    <p>Compare the current snapshot with a saved baseline from this project. Inventory alone cannot confirm a fix.</p>
    {!projectKey.startsWith("github_") && <Replacement scanId={target} files={files.filter(f=>/(^|\/)(package-lock\.json|Gemfile\.lock|pnpm-lock\.yaml|yarn\.lock|composer\.lock|uv\.lock|pylock(?:\.[A-Za-z0-9_-]+)?\.toml|poetry\.lock|Cargo\.lock|gradle\.lockfile|packages\.lock\.json|pubspec\.lock)$/.test(f))}/>}
    {list.length>0 && <div style={{display:"flex",gap:12,flexWrap:"wrap"}}>
      <select className="radar-select" aria-label="Baseline scan" value={baseline} disabled={status==="Comparing…"} onChange={e=>{setBaseline(e.target.value);setReport(undefined);}}>
        {list.map(s=><option key={s.scanId} value={s.scanId}>{new Date(s.endedAt).toLocaleString()} · {s.mode} · {s.status}</option>)}
      </select>
      <Button variant="primary" disabled={!baseline||status==="Comparing…"} onClick={()=>void compare()}>Compare with current</Button>
    </div>}
    <p role="status">{status}</p>
    {reviews?.failed && <p role="alert">Review status unavailable.</p>}
    {report && <><h2>{report.overallOutcome.replaceAll("_"," ")}</h2>
      {report.groups.map((g,i)=><article key={i}><strong>{g.canonicalPackage} · {g.advisoryId}</strong>
        <p>{g.outcome.replaceAll("_"," ")} · {g.reason}</p>
        {(["Before","After"] as const).map(side=>{
          const paths=side==="Before"?g.baselinePaths:g.targetPaths;
          const parents=side==="Before"?g.baselineAffectedRoutes:g.targetAffectedRoutes;
          return <details key={side} open={(paths?.length??0)<=3}>
            <summary>{side} · {parents.join(", ") || "No affected parent recorded"}</summary>
            {paths?.length?<ul>{paths.map(p=><li key={p.routeId}>{p.steps.join(" → ")} · {p.effectiveScope}{p.truncated?" · Partial":""}</li>)}</ul>:<p>No full path recorded.</p>}
          </details>;
        })}
        {g.targetUnknownRoutes.length>0 && <p>Unverified parents · {g.targetUnknownRoutes.join(", ")}</p>}
        {reviews?.items.filter(d=>d.ecosystem===g.ecosystem && d.packageName===g.canonicalPackage && (d.advisoryId===g.advisoryId || g.aliases.includes(d.advisoryId)))
          .map((d,j)=><p key={j}>Current review · {d.workspace} · {d.packageVersion} · {d.status} · {d.state} {d.expiresAt && "· expires "+d.expiresAt.slice(0,10)}</p>)}
        </article>)}
      {[...report.sourceChanges,...report.localDriftNotes].map((note,i)=><p key={i}>{note}</p>)}</>}
  </section>;
}
