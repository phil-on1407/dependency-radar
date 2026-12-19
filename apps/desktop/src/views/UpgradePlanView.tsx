import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { Button, filterSafeHttpsUrl } from "@philon-radar/ui";
import { FindingAssistant } from "./AiAssistantPanel.js";
import { severityDetail } from "./evidence.js";

type Compatibility = "allowed" | "blocked" | "unknown";
type Parent = {parent:string;range:string;kind:string;file:string;workspace:string;status:Compatibility};
type Release = {current:string;target:string|null;major:boolean;public:boolean;advisoryIds:string[];compatibility:Compatibility;parents:Parent[]};
type Check = {state:"clean_verified"} | {state:"has_other_advisories";advisory_ids:string[]} | {state:"unavailable";reason:string};
type Review = {
  plan:{ecosystem:string;package:string;cves:string[];advisoryIds:string[];releases:Release[]};
  keys:string[];checks:Record<string,Check>;recommended:string[];
  checkedAt:number|null;expiresAt:number|null;
};

export interface UpgradePlanViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
  findingId?: string | null;
  onOpenCompare: () => void;
}

function ReleasePlan({release,review}:{release:Release;review:Review}){
  const {current,target,major,parents,compatibility}=release;
  const result=target && release.public ? review.checks[target] : undefined;
  const recommended=result?.state==="clean_verified" && compatibility==="allowed" && review.recommended.includes(current);
  const blocked=parents.filter(p=>p.status==="blocked");
  const title=!target ? "No single verified target" : result?.state==="has_other_advisories" ? "Target still affected"
    : compatibility==="blocked" ? "Blocked by parent range" : compatibility==="unknown" ? "Constraint review required"
    : recommended ? "Recommended target" : "Candidate only";
  return <section className="v2-panel upgrade-release">
    <div className="v2-between">
      <h2 className="radar-mono">{current}{target && " → "+target}</h2>
      <strong style={{color:recommended?"var(--radar-success)":"var(--radar-warning)"}}>{title}</strong>
    </div>
    <small>{release.advisoryIds.length} {release.advisoryIds.length===1?"advisory":"advisories"} on this version{major && " · Major upgrade"}</small>
    <p>{!target ? "No supported fixed event clears all recorded ranges for this release line. Check upstream guidance or consider replacing the dependency."
      : !result ? "Recheck this exact version against the advisory source before relying on it."
      : result.state==="has_other_advisories" ? "Do not use this target as a complete fix. Matches: "+result.advisory_ids.join(", ")
      : result.state==="unavailable" ? "Unverified · "+result.reason : "No matching advisory returned for this target."}</p>
    {parents.length>0 && <div className="v2-table-wrap">
      <table className="v2-table"><thead><tr><th>Immediate parent</th><th>Requires</th><th>Constraint</th><th>Source</th></tr></thead>
        <tbody>{parents.map((p,i)=><tr key={i}>
          <td>{p.parent}{p.workspace!=="." && <small> · {p.workspace}</small>}</td><td className="radar-mono">{p.range}</td>
          <td style={{color:p.status==="blocked"?"var(--radar-critical)":undefined}}>{p.status}</td>
          <td>{p.kind} · {p.file}</td>
        </tr>)}</tbody>
      </table>
    </div>}
    {!!blocked.length && <p>Review {Array.from(new Set(blocked.map(p=>p.parent))).join(", ")}. Check for a compatible parent release before changing the lockfile. Do not force an override.</p>}
    {target && compatibility==="unknown" && <p>Some parent paths or ranges could not be verified. Check the constraints with your package manager.</p>}
    {recommended && <p>Confirm the release is available and compatible{major?" with the new major version":""}. Update the dependency, regenerate the lockfile, run affected tests, then rescan and compare.</p>}
  </section>;
}

export function UpgradePlanView({envelope,findingId,onOpenCompare}:UpgradePlanViewProps){
  const {payload,scanId}=envelope;
  const selected=payload.findings.find(f=>f.id===findingId)??payload.findings[0];
  const id=selected?.id;
  const online=payload.scan.mode==="authorized_online";
  const [review,setReview]=useState<Review>();
  const [error,setError]=useState("");
  const [busy,setBusy]=useState(false);
  const job=useRef("");

  function cancel(){
    if(job.current) void invoke("cancel_scan",{jobId:job.current}).catch(()=>{});
    job.current="";
  }

  useEffect(()=>{
    if(!id)return;
    let active=true;
    setReview(undefined);setError("");setBusy(false);
    void invoke<Review>("review_upgrade",{scanId,findingId:id,approved:null,jobId:crypto.randomUUID()})
      .then(r=>{if(active && r?.plan)setReview(r);})
      .catch(()=>{if(active)setError("Cannot load this package. Reopen its saved scan.");});
    return ()=>{active=false;cancel();};
  },[scanId,id]);

  useEffect(()=>{
    if(!review?.expiresAt)return;
    const timer=window.setTimeout(()=>{
      setReview({...review,checks:{},recommended:[],checkedAt:null,expiresAt:null});
      setError("Check expired. Recheck the targets to refresh the evidence.");
    },Math.max(0,review.expiresAt*1000-Date.now()));
    return ()=>window.clearTimeout(timer);
  },[review]);

  async function check(){
    if(!review || busy)return;
    const jobId=crypto.randomUUID();job.current=jobId;
    setBusy(true);setError("");
    setReview({...review,checks:{},recommended:[],checkedAt:null,expiresAt:null});
    try{
      const r=await invoke<Review>("review_upgrade",{scanId,findingId:id,approved:review.keys,jobId});
      if(job.current===jobId)setReview(r);
    }catch(e){if(job.current===jobId)setError(typeof e==="string"?e:"Check failed. Retry before upgrading.");}
    finally{if(job.current===jobId){job.current="";setBusy(false);}}
  }

  const occurrences=new Map(payload.occurrences.map(o=>[o.id,o]));
  const findings=payload.findings.filter(f=>f.ecosystem===selected?.ecosystem && f.canonicalPackage===selected.canonicalPackage);
  const links=new Set(payload.advisories.filter(a=>findings.some(f=>f.advisoryId===a.id))
    .flatMap(a=>a.references.map(r=>filterSafeHttpsUrl(r.url))).filter((s):s is string=>!!s));
  return <div className="upgrade-review">
    <div className="v2-between"><h1 className="demo-heading">Review fixes</h1>
      <Button onClick={onOpenCompare}>Open Compare</Button></div>
    {selected && <p><strong>{selected.ecosystem} / {selected.canonicalPackage}</strong> · Selected <code>{selected.advisoryId}</code></p>}
    {error && <p role="alert">{error}</p>}
    {!review && !error && <p role="status">Checking saved ranges and parent constraints…</p>}
    {review && <>
      <section className="v2-panel">
        <h2>{review.plan.cves.length} {review.plan.cves.length===1?"CVE":"CVEs"} · {review.plan.advisoryIds.length} {review.plan.advisoryIds.length===1?"advisory":"advisories"}</h2>
        <p>{review.plan.cves.join(", ") || "No CVE aliases supplied."}</p>
        {!envelope.coverage.complete && <small>Partial coverage · This plan covers the recorded evidence only.</small>}
        <details><summary>Advisories and severity</summary>
          {findings.map(f=><p key={f.id}>{f.advisoryId} · {f.affectedVersions.join(", ")} · {severityDetail(f)}</p>)}
          {[...links].map(link=><div key={link}><a href={link} target="_blank" rel="noreferrer">{link}</a></div>)}
        </details>
      </section>
      {review.keys.length>0 && <section className="v2-panel">
        <h2>Verify candidate versions</h2>
        <p>{online ? "Check once with api.osv.dev. Only the public package versions below will be sent. This does not extend project permissions." :
          "Check the versions below against the current offline OSV index. No network access."}</p>
        <pre>{review.keys.join("\n")}</pre>
        {busy ? <Button onClick={()=>{cancel();setBusy(false);setError("Check canceled.");}}>Cancel check</Button> :
          <Button variant="primary" onClick={()=>void check()}>{online?"Check targets with OSV":"Check offline index"}</Button>}
        <p role="status">{busy?"Checking exact targets…":review.checkedAt?
          "Checked "+new Date(review.checkedAt*1000).toLocaleString()+" · Valid for 15 minutes":"No current verification"}</p>
      </section>}
      {review.plan.releases.map(r=>{
        const match=findings.find(f=>r.advisoryIds.includes(f.advisoryId) && f.affectedVersions.includes(r.current) && f.evidenceState==="affected");
        const checked=r.target && review.checks[r.target];
        const paths=new Set(findings.flatMap(f=>f.affectedPaths.filter(path=>{
          const leaf=occurrences.get(path.occurrenceIds.at(-1)??"");
          return leaf?.version.kind==="exact" && leaf.version.value===r.current;
        }).map(path=>path.steps.join(" → "))));
        return <div key={r.current}>
          <ReleasePlan release={r} review={review}/>
          {paths.size>0 && <details className="v2-panel">
            <summary>Dependency paths for {r.current} ({paths.size})</summary>
            <ul>{[...paths].map(path=><li key={path}>{path}</li>)}</ul>
          </details>}
          {match && r.public && checked && checked.state!=="unavailable" &&
            <FindingAssistant key={review.checkedAt} initialAction="suggest_upgrade"
              scanId={scanId} findingId={match.id} versions={[r.current]}/>}
        </div>;
      })}
      <small>Read-only estimates. No parent release version is invented. A clear advisory check does not establish registry availability, runtime compatibility or a resolved finding.</small>
    </>}
  </div>;
}
