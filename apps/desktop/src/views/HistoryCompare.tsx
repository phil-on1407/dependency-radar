import { useReviews } from "./ReviewDecisionPanel.js";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";
import type { ComparisonReport } from "@philon-radar/contracts";
import type { StoredScanSummaryDto } from "../bridge.js";

export function HistoryCompare({projectKey, target}: {projectKey:string;target:string}) {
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
    setStatus("Comparing…");
    try {
      setReport(await invoke<ComparisonReport>("compare_snapshots",{baselineScanId:baseline,targetScanId:target,baselineLabel:"Baseline",targetLabel:"Current scan"}));
      setStatus("");
    }catch(e){setStatus(String(e));}
  }
  return <section style={{overflowWrap:"anywhere"}}>
    <h1 className="demo-heading">Compare scans</h1>
    <p>Compare the current snapshot with a saved baseline from this project. Inventory alone cannot confirm a fix.</p>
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
        <p>{g.reason}</p><p>Remaining parents · {g.targetAffectedRoutes.join(", ") || "None recorded"}</p>
        {reviews?.items.filter(d=>d.ecosystem===g.ecosystem && d.packageName===g.canonicalPackage && d.advisoryId===g.advisoryId)
          .map((d,j)=><p key={j}>Current review · {d.workspace} · {d.packageVersion} · {d.status} · {d.state} {d.expiresAt && "· expires "+d.expiresAt.slice(0,10)}</p>)}
        </article>)}
      {[...report.sourceChanges,...report.localDriftNotes].map((note,i)=><p key={i}>{note}</p>)}</>}
  </section>;
}
