import type { PreparationProgress } from "../bridge.js";
import type { ProgressEvent, ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { Button } from "@philon-radar/ui";
import { invoke } from "@tauri-apps/api/core";
import { useState, type Ref } from "react";

export function ScanProgress({event}:{event:ProgressEvent|PreparationProgress|null}) {
  const total=event?.total;
  const count=event?.completed ?? 0;
  return <section className="scan-progress" role="status" aria-live="polite">
    <div className="v2-between">
      <strong>{event?.message ?? "Starting repository scan…"}</strong>
      {total ? <span>{count} / {total}</span> : count > 0 && <span>{count.toLocaleString()}</span>}
    </div>
    <progress aria-label="Repository scan progress" value={total ? count : undefined} max={total || 1}/>
  </section>;
}

export function ScanEvidence({envelope, saved, onRescan, disabled, approvalRef}:{
  envelope:ProtocolEnvelope<ScanReport>; saved:boolean; onRescan:()=>void; disabled:boolean;
  approvalRef:Ref<HTMLDivElement>;
}) {
  const {payload,coverage}=envelope;
  const observed=payload.occurrences.filter(o=>o.observation);
  const files=Object.entries(payload.scan.lockfileHashes);
  const pending=coverage.entries.filter(entry=>entry.status==="unresolved").length;
  const [keys,setKeys]=useState<string[]>();
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const duration=Date.parse(payload.scan.endedAt)-Date.parse(payload.scan.startedAt);
  const needsConsent=payload.scan.mode==="authorized_online" && pending>0;
  const outcome=needsConsent ? "Waiting for OSV approval" : coverage.failedCount>0 ? "Advisory check incomplete"
    : coverage.checkedCount===0 ? "Inventory only" : "Advisory check finished";
  const key=payload.scan.projectKey;
  async function review(){
    setBusy(true); setError("");
    try {
      const exact=await invoke<string[]>("review_snapshot_keys",{key,scanId:envelope.scanId});
      setKeys(exact);
    } catch(e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  async function approve(){
    if(!keys?.length)return;
    setBusy(true); setError("");
    try {
      await invoke("portfolio_consent",{key,keys});
      setKeys(undefined);
      onRescan();
    } catch(e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <section className="v2-panel scan-evidence" aria-label="Repository scan results">
    <div className="v2-between">
      <strong>{saved ? "Saved snapshot · " : ""}{outcome}{!coverage.complete && " · Partial coverage"}</strong>
      <small>{Number.isFinite(duration) && duration>=0 ? `${duration.toLocaleString()} ms · ` : ""}{payload.edges.length.toLocaleString()} relationships · {payload.counts.pathCountIsLowerBound && "at least "}{payload.counts.logicalRoutes.toLocaleString()} paths</small>
    </div>
    <div>{payload.occurrences.filter(o=>o.relativeLocator).length} dependencies · {coverage.checkedCount} public versions checked · {coverage.failedCount} failed · {coverage.excludedCount} excluded</div>
    {coverage.sources.filter(s=>s.sourceId==="osv" && s.note && s.updatedAt).map(s=>
      <small key={s.sourceId}>{s.note} Oldest lookup · {new Date(s.updatedAt??"").toLocaleString()} · Rescan to refresh.</small>)}
    <details>
      <summary>{files.length ? `${files.length} dependency file${files.length===1?"":"s"} · View files and checksums` : "No dependency file checksums recorded"}</summary>
      <ul>{files.map(([path,digest])=><li key={path}><span>{path}</span><code>{digest}</code></li>)}</ul>
    </details>
    {observed.length>0 && <details>
      <summary>Installed npm metadata · {observed.filter(o=>o.observation?.status==="different").length} different · {observed.length} locations reviewed</summary>
      <ul>{observed.map(o=><li key={o.id}>
        <span>{o.relativeLocator} · locked {o.version.kind==="exact" ? o.version.value : "unknown"}</span>
        <code>{o.observation?.status?.replaceAll("_"," ")} {o.observation?.observedName} {o.observation?.installedVersion}</code>
      </li>)}</ul>
    </details>}
    {needsConsent && <div className="scan-consent" role="group" aria-label="OSV approval" ref={approvalRef} tabIndex={-1}>
      <strong>OSV approval required</strong>
      <p>{pending} public package versions are awaiting review. {coverage.checkedCount} checked. Your AI key is separate from advisory lookup.</p>
      {!keys ? <Button disabled={disabled||busy} onClick={()=>void review()}>Review public lookups</Button> : <>
        <p>Approve these keys for this project for 30 days. Rescan sends only the listed public package names, ecosystems, versions and returned advisory IDs to https://api.osv.dev. Revoke access in Settings.</p>
        <pre>{keys.join("\n")}</pre>
        <Button variant="primary" disabled={disabled||busy||!keys.length} onClick={()=>void approve()}>Approve and rescan ({keys.length})</Button>
        <Button variant="ghost" disabled={busy} onClick={()=>setKeys(undefined)}>Cancel</Button>
      </>}
      {error && <p role="alert">{error}</p>}
    </div>}
  </section>;
}
