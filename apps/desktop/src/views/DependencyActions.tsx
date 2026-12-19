import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Finding, ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { isTauriRuntime } from "../bridge.js";

export function detailLinks(findings:readonly Finding[]){
  const links=new Map<string,string>();
  for(const finding of findings){
    const ids=[finding.advisoryId,...finding.aliases];
    const cves=ids.filter(id=>id.length<=128 && /^CVE-\d{4}-\d{4,}$/.test(id));
    for(const id of cves)links.set(id,"https://nvd.nist.gov/vuln/detail/"+id);
    const id=finding.advisoryId;
    if(!cves.length && !id.startsWith("CVE-") && !id.includes("..") && /^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/.test(id)){
      links.set(id,"https://osv.dev/vulnerability/"+id);
    }
  }
  return links;
}

export function DependencyActions({scan,occurrenceId}:{
  scan:ProtocolEnvelope<ScanReport>;occurrenceId:string;
}){
  const [failed,setFailed]=useState("");
  const findings=scan.payload.findings.filter(f=>f.affectedOccurrenceIds.includes(occurrenceId));
  if(!findings.length)return null;
  const links=detailLinks(findings);
  return <section className="dependency-actions" aria-label="Advisory details">
    <strong>Advisory details</strong>
    <div className="advisory-links">
      {[...links].map(([id,url])=><a key={id} href={url} target="_blank" rel="noopener noreferrer"
        onClick={e=>{
          if(!isTauriRuntime())return;
          e.preventDefault();
          setFailed("");
          void invoke("open_advisory_detail",{id}).catch(()=>setFailed(url));
        }}>{id} <span aria-hidden="true">↗</span></a>)}
    </div>
    {!links.size && <small>No validated public link available.</small>}
    {failed && <small role="alert">Browser unavailable. Copy this address to open it manually. {failed}</small>}
  </section>;
}
