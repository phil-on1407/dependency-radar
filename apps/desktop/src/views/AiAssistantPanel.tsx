import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Button, Callout, StatusBadge } from "@philon-radar/ui";

export type AiActionKey =
  | "explain_risk"
  | "assess_project_impact"
  | "suggest_upgrade"
  | "review_breaking_changes"
  | "create_regression_checklist"
  | "draft_coding_prompt"
  | "draft_issue";

export interface GroundedAiDraft {
  action: AiActionKey;
  summary: string;
  conditions?: string[];
  evidenceIds: string[];
  uncertainties: string[];
  suggestedChanges: string[];
  regressionChecks: string[];
  sources: string[];
  missingEvidenceNotes: string[];
  evidenceFingerprint: string;
}

export interface AiAssistantPanelProps {
  initialAction?: AiActionKey;
  currentFingerprint: string;
  previewDestination: string;
  previewPayloadJson: string;
  onRunAction?: ((action: AiActionKey) => Promise<GroundedAiDraft>) | undefined;
  onSelectAction?: (action:AiActionKey)=>void;
  onCancel?: (() => void) | undefined;
}

const ACTION_OPTIONS: readonly { key: AiActionKey; label: string }[] = [
  { key: "explain_risk", label: "Explain risk" },
  { key: "assess_project_impact", label: "Assess project impact" },
  { key: "suggest_upgrade", label: "Suggest upgrade" },
  { key: "review_breaking_changes", label: "Review breaking changes" },
  { key: "create_regression_checklist", label: "Create regression checklist" },
  { key: "draft_coding_prompt", label: "Draft coding prompt" },
  { key: "draft_issue", label: "Draft issue" },
];

export function AiAssistantPanel({
  initialAction="explain_risk", currentFingerprint,
  previewDestination,
  previewPayloadJson,
  onRunAction,
  onSelectAction, onCancel,
}: AiAssistantPanelProps) {
  const [selectedAction, setSelectedAction] = useState<AiActionKey>(initialAction);
  const [previewVisible, setPreviewVisible] = useState(false);
  const [running, setRunning] = useState(false);
  const [draft, setDraft] = useState<GroundedAiDraft | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [copiedNotice, setCopiedNotice] = useState<string | null>(null);

  const generation=useRef(0);
  const isStale = draft !== null && draft.evidenceFingerprint !== currentFingerprint;

  const handleRun = async () => {
    if (!onRunAction) {
      setErrorMsg("Configure and enable an optional AI provider in Settings before sending.");
      return;
    }
    const current=++generation.current;
    setRunning(true);
    setErrorMsg(null);
    setCopiedNotice(null);
    try {
      const result = await onRunAction(selectedAction);
      if(current===generation.current)setDraft(result);
    } catch (err: unknown) {
      if(current===generation.current)setErrorMsg(err instanceof Error ? err.message : typeof err==="string" ? err : "AI provider request failed.");
    } finally {
      if(current===generation.current)setRunning(false);
    }
  };

  const handleCopy = async () => {
    if (!draft) return;
    const text = [
      `Action: ${draft.action}`,
      `Summary: ${draft.summary}`,
      `Evidence IDs: ${draft.evidenceIds.join(", ")}`,
      draft.suggestedChanges.length > 0 ? `Suggested changes:\n- ${draft.suggestedChanges.join("\n- ")}` : "",
      draft.missingEvidenceNotes.length > 0 ? `Missing evidence:\n- ${draft.missingEvidenceNotes.join("\n- ")}` : "",
    ]
      .filter(Boolean)
      .join("\n\n");
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      setCopiedNotice("Clipboard unavailable. Select the draft text to copy it.");
      return;
    }
    setCopiedNotice("Local draft copied. Nothing was sent or published externally.");
  };

  return (
    <section
      aria-label="Optional grounded AI assistant"
      style={{
        padding: "14px",
        border: "1px solid var(--radar-border)",
        borderRadius: "var(--radar-radius-panel)",
        display: "flex",
        flexDirection: "column",
        gap: "10px",
        fontSize: "12px",
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
        <strong>Optional AI assistant (local drafts only)</strong>
        <StatusBadge tone="unknown">Read-only · Hypothesis</StatusBadge>
      </div>
      <div style={{ color: "var(--radar-subtle)" }}>
        Scanner findings remain authoritative. Review the redacted destination and payload before sending.
      </div>
      <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", alignItems: "center" }}>
        <select
          aria-label="AI action"
          className="radar-select"
          value={selectedAction}
          disabled={running}
          onChange={e=>{
            const action=e.target.value as AiActionKey;
            setSelectedAction(action);setDraft(null);setErrorMsg(null);
            if(onSelectAction){setPreviewVisible(false);onSelectAction(action);}
          }}
        >
          {ACTION_OPTIONS.map((opt) => (
            <option key={opt.key} value={opt.key}>
              {opt.label}
            </option>
          ))}
        </select>
        <Button variant="secondary" onClick={() => setPreviewVisible((v) => !v)}>
          {previewVisible ? "Hide preview" : "Preview payload"}
        </Button>
        {!running ? (
          <Button variant="primary" disabled={!previewVisible||!previewPayloadJson||!onRunAction} onClick={() => void handleRun()}>
            Send request
          </Button>
        ) : (
          <Button
            variant="secondary"
            onClick={() => {
              generation.current++;
              onCancel?.();
              setRunning(false);
            }}
          >
            Cancel
          </Button>
        )}
      </div>

      {previewVisible && (
        <div
          style={{
            background: "var(--radar-surface-subtle)",
            border: "1px solid var(--radar-border)",
            borderRadius: "var(--radar-radius-control)",
            padding: "10px",
            fontFamily: "var(--radar-font-mono)",
            fontSize: "11px",
            whiteSpace: "pre-wrap",
            wordBreak: "break-word",
          }}
        >
          <div style={{ marginBottom: "6px", fontFamily: "var(--radar-font-sans)" }}>
            <strong>Destination:</strong> {previewDestination}
          </div>
          {previewPayloadJson}
        </div>
      )}

      {errorMsg && <Callout tone="warning" title="AI request unavailable" description={errorMsg} />}

      {draft && (
        <div
          style={{
            borderTop: "1px solid var(--radar-border)",
            paddingTop: "10px",
            display: "flex",
            flexDirection: "column",
            gap: "6px",
          }}
        >
          {isStale && (
            <Callout
              tone="warning"
              title="Draft may be stale"
              description="Selected evidence changed since this draft was generated. Re-run to ground on the current snapshot."
            />
          )}
          <div>
            <strong>Summary (hypothesis):</strong> {draft.summary}
          </div>
          <div>
            <strong>Evidence IDs:</strong> {draft.evidenceIds.join(", ") || "None"}
          </div>
          {Object.entries({"Conditions":draft.conditions,"Uncertainties":draft.uncertainties,
            "Suggested changes":draft.suggestedChanges,"Regression checks":draft.regressionChecks,
            "Sources":draft.sources}).map(([label,values])=>values?.length ?
              <div key={label}><strong>{label}</strong><ul>{values.map((v,i)=><li key={i}>{v}</li>)}</ul></div> : null)}
          {draft.missingEvidenceNotes.length > 0 && (
            <div style={{ color: "var(--radar-subtle)" }}>
              <strong>Missing evidence:</strong> {draft.missingEvidenceNotes.join(" · ")}
            </div>
          )}
          {copiedNotice && <div style={{ color: "var(--radar-accent)" }}>{copiedNotice}</div>}
          <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
            <Button variant="secondary" onClick={() => void handleCopy()}>
              Copy draft
            </Button>
            <Button variant="secondary" disabled={running||isStale||!previewVisible||!onRunAction} onClick={() => void handleRun()}>
              Retry
            </Button>
            <Button variant="ghost" onClick={() => setDraft(null)}>
              Clear draft
            </Button>
          </div>
        </div>
      )}
    </section>
  );
}

type Provider = {profileId:string;displayName:string;enabled:boolean;modelId:string;costNotice:string};
type Preview = {destinationUrl:string;modelId:string;redactedPayloadJson:string;evidenceFingerprint:string};

export function FindingAssistant({scanId,findingId,versions,initialAction="explain_risk"}:{
  scanId:string;findingId:string;versions:readonly string[];initialAction?:AiActionKey;
}){
  const [profiles,setProfiles]=useState<Provider[]>([]);
  const [profileId,setProfile]=useState("");
  const [version,setVersion]=useState(versions[0]??"");
  const [action,setAction]=useState<AiActionKey>(initialAction);
  const [preview,setPreview]=useState<Preview>();
  const [error,setError]=useState("");
  const job=useRef("");
  function cancel(){
    if(job.current)void invoke("cancel_ai_action",{jobId:job.current}).catch(()=>{});
    job.current="";
  }
  useEffect(()=>()=>cancel(),[]);
  useEffect(()=>{
    if(!profileId || !version)return;
    let active=true;
    setError("");
    void invoke<Preview>("preview_ai_action",{selection:{scanId,findingId,version,action,profileId}})
      .then(p=>{if(active)setPreview(p);}).catch(e=>{if(active)setError(String(e));});
    return ()=>{active=false;};
  },[profileId,scanId,findingId,version,action]);

  async function load(){
    setError("");
    try{
      const items=(await invoke<Provider[]>("list_ai_profiles")).filter(p=>p.enabled&&p.modelId.trim());
      setProfiles(items);
      if(!items.length)setError("Save a provider and model in Settings first.");
    }catch{setError("Provider settings unavailable.");}
  }
  return <section className="v2-panel">
    {!profiles.length ? <Button onClick={()=>void load()}>{initialAction==="suggest_upgrade"?"Explain upgrade with AI":"Optional AI actions"}</Button> : <>
      <select className="radar-select" aria-label="Assistant provider" value={profileId}
        onChange={e=>{cancel();setAction(initialAction);setProfile(e.target.value);setPreview(undefined);setError("");}}>
        <option value="">Choose saved provider</option>
        {profiles.map(p=><option key={p.profileId} value={p.profileId}>{p.displayName} · {p.modelId}</option>)}
      </select>
      {versions.length>1 && <select aria-label="Evidence version" className="radar-select" value={version}
        onChange={e=>{cancel();setAction(initialAction);setVersion(e.target.value);setPreview(undefined);}}>
        {versions.map(v=><option key={v}>{v}</option>)}
      </select>}
      {profileId && <>
        <p>{profiles.find(p=>p.profileId===profileId)?.costNotice} Cancel discards late results. Sent requests may still be billed.</p>
        <AiAssistantPanel initialAction={initialAction} key={profileId+version} currentFingerprint={preview?.evidenceFingerprint??""}
          previewDestination={preview?.destinationUrl??"Preparing preview…"}
          previewPayloadJson={preview?.redactedPayloadJson??""}
          onSelectAction={a=>{setAction(a);setPreview(undefined);}} onCancel={cancel}
          onRunAction={preview?async a=>{
            const jobId=crypto.randomUUID();job.current=jobId;
            try{
              return await invoke<GroundedAiDraft>("run_ai_action",{selection:{scanId,findingId,profileId,version,action:a},reviewed:preview,jobId});
            }finally{if(job.current===jobId)job.current="";}
          }:undefined}/>
      </>}
    </>}
    {error&&<p role="alert">{error}</p>}
  </section>;
}
