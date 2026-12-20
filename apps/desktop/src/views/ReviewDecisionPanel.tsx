import { invoke } from "@tauri-apps/api/core";
import type { ScanReport } from "@philon-radar/contracts";
import { useEffect, useState } from "react";
import { Button, Callout, StatusBadge } from "@philon-radar/ui";

export interface LocalReviewDecisionItem {
  decisionId: string;
  workspace: string;
  canonicalPackage: string;
  packageVersion: string;
  advisoryId: string;
  status: "accepted_risk" | "mitigated" | "deferred" | "not_applicable_note";
  reason: string;
  owner: string;
  expiresAt: string;
  revokedAt: string | null;
}

export interface ReviewDecisionPanelProps {
  workspace: string;
  canonicalPackage: string;
  packageVersion: string;
  advisoryId: string;
  decisions: readonly LocalReviewDecisionItem[];
  busy?: boolean;
  onSave: (item: Omit<LocalReviewDecisionItem, "decisionId" | "revokedAt">) => void;
  onRevoke: (decisionId: string) => void;
  onRenew: (decisionId: string, newExpiresAt: string) => void;
}

/**
 * Local-only risk review decision panel.
 * Keeps human policy decisions strictly separate from technical evidence status
 * and displays the exact effective scope BEFORE saving.
 */
export function ReviewDecisionPanel({
  workspace,
  canonicalPackage,
  packageVersion,
  advisoryId,
  decisions,
  busy,
  onSave,
  onRevoke,
  onRenew,
}: ReviewDecisionPanelProps) {
  const [status, setStatus] = useState<LocalReviewDecisionItem["status"]>("accepted_risk");
  const [reason, setReason] = useState("");
  const [owner, setOwner] = useState("");
  const [expiresAt, setExpiresAt] = useState(new Date(Date.now()+30*86400000).toISOString().slice(0,10));
  const [showSuppressed, setShowSuppressed] = useState(true);

  const today = new Date().toISOString().slice(0,10);
  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!reason.trim() || !owner.trim()) return;
    onSave({
      workspace,
      canonicalPackage,
      packageVersion,
      advisoryId,
      status,
      reason: reason.trim(),
      owner: owner.trim(),
      expiresAt,
    });

  };

  const visible = showSuppressed ? decisions : decisions.filter((d) => !d.revokedAt);

  return (
    <section
      aria-label="Local review decisions"
      style={{
        display: "flex",
        flexDirection: "column",
        gap: "12px",
        padding: "14px",
        border: "1px solid var(--radar-border)",
        borderRadius: "var(--radar-radius-panel)",
        background: "var(--radar-surface-subtle)",
        fontSize: "13px",
      }}
    >
      <div>
        <strong>Local risk review decision</strong>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Review status stays separate from technical status. An accepted risk never marks a CVE resolved and is excluded from AI requests.
        </div>
      </div>

      <Callout
        title="Effective scope before save"
        description={`Workspace: ${workspace} · Package: ${canonicalPackage}@${packageVersion} · Advisory: ${advisoryId}. Unrelated workspaces, versions, or advisories are not muted.`}
      />

      <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <select
            aria-label="Decision status"
            className="radar-select"
            value={status}
            onChange={(e) => setStatus(e.target.value as LocalReviewDecisionItem["status"])}
          >
            <option value="accepted_risk">Accepted risk</option>
            <option value="mitigated">Mitigated locally</option>
            <option value="deferred">Deferred</option>
            <option value="not_applicable_note">Not applicable note</option>
          </select>
          <input
            aria-label="Decision owner"
            className="radar-input"
            placeholder="Owner name"
            value={owner}
            onChange={(e) => setOwner(e.target.value)}
            style={{ flex: "1 1 140px" }}
          />
          <input
            aria-label="Expiry date"
            type="date" min={today} required
            className="radar-input"
            value={expiresAt}
            onChange={(e) => setExpiresAt(e.target.value)}
            style={{ flex: "0 0 160px" }}
          />
        </div>
        <input
          aria-label="Decision rationale"
          className="radar-input"
          placeholder="Reason for this scoped decision (local only)"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
        />
        <div>
          <Button type="submit" variant="secondary" disabled={busy || expiresAt<today || !reason.trim() || !owner.trim()}>
            Save local decision
          </Button>
        </div>
      </form>

      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "12px" }}>
        <small>Renew uses the expiry date above (UTC).</small>
        <strong>Saved decisions ({decisions.length})</strong>
        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={showSuppressed}
            onChange={(e) => setShowSuppressed(e.target.checked)}
          />
          Include revoked
        </label>
      </div>

      {visible.length > 0 && (
        <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
          {visible.map((d) => (
            <div
              key={d.decisionId}
              style={{
                padding: "10px",
                border: "1px solid var(--radar-border)",
                borderRadius: "6px",
                background: "var(--radar-surface)",
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                gap: "8px",
                flexWrap: "wrap",
              }}
            >
              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }}>
                  <StatusBadge tone={d.revokedAt ? "unknown" : "warning"}>
                    {d.revokedAt ? "Revoked" : d.expiresAt && d.expiresAt.slice(0,10)<today ? "Expired" : d.status.replace(/_/g, " ")}
                  </StatusBadge>
                  <span className="radar-mono" style={{ fontSize: "12px" }}>
                    {d.canonicalPackage}@{d.packageVersion} ({d.advisoryId})
                  </span>
                </div>
                <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginTop: "3px" }}>
                  {d.owner} · expires {d.expiresAt} · {d.reason}
                </div>
              </div>
              <div style={{ display: "flex", gap: "6px" }}>
                <Button variant="ghost" disabled={busy||expiresAt<today} onClick={() => onRenew(d.decisionId, expiresAt)}>
                  Renew
                </Button>
                {!d.revokedAt && (
                  <Button variant="ghost" disabled={busy} onClick={() => onRevoke(d.decisionId)}>
                    Revoke
                  </Button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

type Scope = Pick<LocalReviewDecisionItem,"workspace"|"canonicalPackage"|"packageVersion"|"advisoryId"> &
  { projectKey:string; ecosystem:string };
type Stored = Omit<LocalReviewDecisionItem,keyof Scope> & {scope:Scope};
type Audit = {action:string; actor:string; timestamp:string; redactedNote:string};

export type ReviewSummary={findingId:string;ecosystem:string;packageName:string;advisoryId:string;workspace:string;packageVersion:string;state:"active"|"expired"|"revoked";status:string;expiresAt:string|null};

export function useReviews(scanId:string|undefined,revision=0){
  const [data,setData]=useState<{id:string;items:ReviewSummary[];failed:boolean}>();
  useEffect(()=>{
    if(!scanId)return;
    const id=scanId;
    let active=true;
    async function load(){
      try{
        const items=await invoke<ReviewSummary[]>("review_summaries",{scanId});
        if(active)setData({id,items:items??[],failed:false});
      }catch{if(active)setData({id,items:[],failed:true});}
    }
    void load();
    const timer=window.setInterval(()=>void load(),60000);
    return ()=>{active=false;window.clearInterval(timer);};
  },[scanId,revision]);
  return data?.id===scanId?data:undefined;
}

export function SavedReview({report,findingId,onChange}:{report:ScanReport;findingId:string;onChange:()=>void}) {
  const [selection,setSelection]=useState(0);
  const f=report.findings.find(item=>item.id===findingId);
  if(!f)return null;
  const occ=new Map(report.occurrences.map(o=>[o.id,o]));
  const choices=new Map<string,Scope>();
  function add(root:string|undefined,id:string|undefined){
    const leaf=occ.get(id??"");
    if(!f || !leaf || leaf.version.kind!=="exact")return;
    const workspace=occ.get(root??"")?.workspace??leaf.workspace;
    const packageVersion=leaf.version.value;
    choices.set(JSON.stringify([workspace,packageVersion]),{workspace,packageVersion,
      projectKey:report.scan.projectKey,ecosystem:f.ecosystem,advisoryId:f.advisoryId,canonicalPackage:f.canonicalPackage});
  }
  for(const path of f.affectedPaths) add(path.occurrenceIds[0],path.occurrenceIds.at(-1));
  if(!choices.size)for(const id of f.affectedOccurrenceIds)add(id,id);
  const scopes=[...choices.values()];
  const scope=scopes[selection];
  if(!scope)return <p>Review requires an exact locked package version.</p>;
  return <>
    {scopes.length>1 && <select className="radar-select" aria-label="Review scope" value={selection}
      onChange={e=>setSelection(Number(e.target.value))}>
      {scopes.map((s,i)=><option key={i} value={i}>{s.workspace} · {s.canonicalPackage}@{s.packageVersion}</option>)}
    </select>}
    <DecisionStore key={selection} scope={scope} onChange={onChange}/>
  </>;
}

function DecisionStore({scope,onChange}:{scope:Scope;onChange:()=>void}) {
  const [items,setItems]=useState<Stored[]>();
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const [audit,setAudit]=useState<Audit[]>([]);
  const {projectKey}=scope;
  useEffect(()=>{
    let active=true;
    void invoke<Stored[]>("list_review_decisions",{projectKey}).then(rows=>{
      if(active)setItems(rows ?? []);
    }).catch(()=>{if(active)setError("Could not load decision history.");});
    return ()=>{active=false;};
  },[projectKey]);
  const rows=(items??[]).filter(d=>Object.entries(scope).every(([k,v])=>d.scope[k as keyof Scope]===v));
  async function write(command:string,args:Record<string,unknown>){
    setBusy(true);setError("");setAudit([]);
    try{
      const updated=await invoke(command,args);
      if(updated===false)throw new Error();
      onChange();
      setItems(await invoke<Stored[]>("list_review_decisions",{projectKey}));
    }catch{setError("Could not confirm the change. Reopen Findings before retrying.");}
    finally{setBusy(false);}
  }
  const actor=(id:string)=>rows.find(d=>d.decisionId===id)?.owner;
  const expiry=(date:string)=>date+"T23:59:59Z";
  return <>
    {error && <p role="alert">{error}</p>}
    {items && <ReviewDecisionPanel {...scope} busy={busy} decisions={rows.map(d=>({...d,...scope}))}
      onSave={({status,reason,owner,expiresAt})=>void write("save_review_decision",{decision:{
        decisionId:crypto.randomUUID(),scope,status,reason,owner,createdAt:new Date().toISOString(),
        expiresAt:expiry(expiresAt),revokedAt:null,
      }})}
      onRenew={(decisionId,date)=>void write("renew_review_decision",{decisionId,actor:actor(decisionId),
        newExpiresAt:expiry(date),nowIso:new Date().toISOString()})}
      onRevoke={decisionId=>void write("revoke_review_decision",{decisionId,actor:actor(decisionId),nowIso:new Date().toISOString()})}
    />}
    {rows.map(d=><Button key={d.decisionId} disabled={busy} onClick={()=>{
      setBusy(true);
      void invoke<Audit[]>("list_decision_audit",{decisionId:d.decisionId}).then(setAudit)
        .catch(()=>setError("Could not load audit entries.")).finally(()=>setBusy(false));
    }}>History · {d.owner} · {d.expiresAt?.slice(0,10)}</Button>)}
    {audit.length>0 && <ul>{audit.map((a,i)=><li key={i}>{a.timestamp} · {a.actor} · {a.action} · {a.redactedNote}</li>)}</ul>}
  </>;
}
