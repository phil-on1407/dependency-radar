import { useEffect, useRef, useState } from "react";
import { Button } from "@philon-radar/ui";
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
    {findings.some(f=>f.evidenceState==="affected") && <PatchPrompt scanId={scan.scanId} occurrenceId={occurrenceId}/>}
  </section>;
}

function PatchPrompt({scanId,occurrenceId}:{scanId:string;occurrenceId:string}){
  const [text,setText]=useState("");
  const [error,setError]=useState("");
  const [status,setStatus]=useState<"idle"|"copying"|"copied"|"manual">("idle");
  const [show,setShow]=useState(false);
  useEffect(()=>{
    let active=true;
    void invoke<string>("dependency_patch_prompt",{scanId,occurrenceId,copy:false}).then(value=>{
      if(active && typeof value==="string")setText(value);
    }).catch(()=>{if(active)setError("A patch prompt requires a confirmed public package and saved advisory evidence.");});
    return ()=>{active=false;};
  },[scanId,occurrenceId]);

  async function copy(){
    setStatus("copying");
    try{
      if(isTauriRuntime() && /Mac/.test(navigator.platform)){
        setText(await invoke<string>("dependency_patch_prompt",{scanId,occurrenceId,copy:true}));
      }else{
        await navigator.clipboard.writeText(text);
      }
      setStatus("copied");
    }catch{
      setShow(true);
      setStatus("manual");
    }
  }

  if(error)return <small role="status">{error}</small>;
  if(!text)return <small role="status">Preparing patch prompt…</small>;
  return <>
    <Button variant="primary" disabled={status==="copying"} onClick={()=>void copy()}>Copy patch prompt</Button>
    <small role="status">{status==="manual"?"Select and copy the prompt below.":status==="copied"?"Prompt copied.":"Generated locally. No AI request sent."}</small>
    <details open={show} onToggle={e=>setShow(e.currentTarget.open)}>
      <summary>Preview AI prompt</summary>
      <textarea aria-label="Patch prompt" readOnly value={text} rows={10} onFocus={e=>e.currentTarget.select()}/>
    </details>
  </>;
}

export function ProjectPatchPrompt({scan}:{scan:ProtocolEnvelope<ScanReport>}){
  const [preview,setPreview]=useState("");
  const [status,setStatus]=useState<"idle"|"busy"|"copied"|"manual"|"error">("idle");
  const dialog=useRef<HTMLDialogElement>(null);
  useEffect(()=>{
    const panel=dialog.current;
    if(!preview || !panel || panel.open)return;
    if(panel.showModal)panel.showModal();
    else panel.open=true;
  },[preview]);
  if(!scan.payload.findings.some(f=>f.evidenceState==="affected"))return null;

  async function prepare(copy:boolean){
    setStatus("busy");
    const args={scanId:scan.scanId,occurrenceId:null};
    const native=copy && isTauriRuntime() && /Mac/.test(navigator.platform);
    const draft=()=>invoke<string>("dependency_patch_prompt",{...args,copy:false});
    try{
      if(native){
        try{
          await invoke("dependency_patch_prompt",{...args,copy:true});
          setStatus("copied");
          return;
        }catch{ /* Show the local draft for manual copy. */ }
      }
      const text=await draft();
      if(copy && !native){
        try{
          await navigator.clipboard.writeText(text);
          setStatus("copied");
          return;
        }catch{ /* Keep the same draft for manual copy. */ }
      }
      setPreview(text);
      setStatus(copy?"manual":"idle");
    }catch{
      setStatus("error");
    }
  }
  return <div className="project-prompt">
    <Button disabled={status==="busy"} onClick={()=>void prepare(true)}>Copy project patch prompt</Button>
    <button type="button" className="v2-link" disabled={status==="busy"} aria-label="Preview project patch prompt"
      onClick={()=>void prepare(false)}>Preview</button>
    <small role="status">{status==="copied"?"Project prompt copied.":status==="busy"?"Preparing…":
      status==="error"?"Open a saved scan with confirmed public advisories to generate a prompt.":""}</small>
    {preview && <dialog ref={dialog} className="dependency-actions project-preview" aria-label="Project prompt preview"
      onClose={()=>setPreview("")}>
      <div className="v2-between"><strong>Project patch prompt</strong>
        <Button onClick={()=>setPreview("")}>Close preview</Button>
      </div>
      <small>All confirmed public findings in this scan, grouped by package. Generated locally. No AI request sent.</small>
      {status==="manual" && <strong role="status">Select and copy the project prompt below.</strong>}
      <textarea aria-label="Project patch prompt" readOnly value={preview} onFocus={e=>e.currentTarget.select()}/>
    </dialog>}
  </div>;
}
