import type { StoredScanSummaryDto } from "../bridge.js";
import { Sbom } from "./Sbom.js";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { Button, Callout } from "@philon-radar/ui";

export interface ReportsViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
}

export function ReportsView({ envelope }: ReportsViewProps) {
  const [format, setFormat] = useState<"markdown" | "json">("markdown");
  const [includeRelPaths, setIncludeRelPaths] = useState(false);
  const [history,setHistory]=useState<StoredScanSummaryDto[]>([]);
  const [baseline,setBaseline]=useState("");
  const [decisions,setDecisions]=useState(false);
  const [preview,setPreview]=useState("");
  const [notice,setNotice]=useState("");
  const [saving,setSaving]=useState(false);
  const scanId=envelope.scanId;
  const projectKey=envelope.payload.scan.projectKey;
  useEffect(()=>{
    let active=true;
    void invoke<StoredScanSummaryDto[]>("project_history",{projectKey}).then(items=>{
      if(active)setHistory(items.filter(s=>s.scanId!==scanId && ["completed","incomplete"].includes(s.status)));
    }).catch(()=>{if(active)setNotice("Cannot load comparison history.");});
    return ()=>{active=false;};
  },[projectKey,scanId]);
  useEffect(()=>{
    let active=true;
    setPreview("");
    setNotice("Preparing preview…");
    void invoke<string>("preview_report_export",{scanId,format,decisions,baseline:baseline||null,paths:includeRelPaths}).then(text=>{
      if(active){setPreview(text);setNotice("");}
    }).catch(()=>{if(active)setNotice("Cannot load the report. Reopen the saved scan.");});
    return ()=>{active=false;};
  },[scanId,format,includeRelPaths,decisions,baseline]);

  async function save(){
    setSaving(true);
    try{
      const saved=await invoke<boolean>("write_report_export",{scanId,format,decisions,baseline:baseline||null,paths:includeRelPaths,preview});
      setNotice(saved?"Report saved.":"Save canceled.");
    }catch(e){setNotice("Save failed. "+String(e));}
    finally{setSaving(false);}
  }

  return (
    <div style={{ maxWidth: "900px", display: "flex", flexDirection: "column", gap: "14px" }}>
      <div>
        <h1 className="demo-heading">Reports</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Preview default-redacted portable JSON and Markdown reports before saving outside the scanned project directory.
        </p>
      </div>

      <Sbom key={envelope.scanId} scan={envelope.payload} />
      <Callout
        title="Default-redacted output"
        description="Absolute host paths, API tokens, raw lockfiles, and raw upstream advisory payloads are stripped automatically."
      />

      <div style={{ display: "flex", gap: "12px", alignItems: "center", flexWrap: "wrap" }}>
        <div className="radar-theme-switch" role="group" aria-label="Export format">
          <button
            type="button" disabled={saving}
            className="radar-theme-btn"
            style={{ padding: "4px 12px", fontSize: "12px" }}
            aria-pressed={format === "markdown"}
            onClick={() => setFormat("markdown")}
          >
            Markdown
          </button>
          <button
            type="button" disabled={saving}
            className="radar-theme-btn"
            style={{ padding: "4px 12px", fontSize: "12px" }}
            aria-pressed={format === "json"}
            onClick={() => setFormat("json")}
          >
            JSON
          </button>
        </div>

        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px", cursor: "pointer" }}>
          <input
            type="checkbox" disabled={saving}
            checked={includeRelPaths}
            onChange={(e) => setIncludeRelPaths(e.target.checked)}
          />
          Include relative file paths (opt-in)
        </label>

        <label><input type="checkbox" disabled={saving} checked={decisions} onChange={e=>setDecisions(e.target.checked)}/> Include review status, workspace and expiry (no notes)</label>
        {history.length>0 && <label>Comparison <select className="radar-select" value={baseline} disabled={saving} onChange={e=>setBaseline(e.target.value)}>
          <option value="">Omit comparison</option>
          {history.map(s=><option key={s.scanId} value={s.scanId}>{new Date(s.endedAt).toLocaleString()} · {s.status}</option>)}
        </select></label>}
        <Button variant="primary" disabled={!preview || saving} onClick={()=>void save()}>Save report…</Button>
      </div>
      {notice && <div role="status">{notice}</div>}

      <pre
        aria-label="Export preview"
        className="radar-mono"
        style={{
          margin: 0,
          padding: "14px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          background: "var(--radar-surface-subtle)",
          fontSize: "12px",
          lineHeight: "18px",
          overflowX: "auto",
          maxHeight: "380px",
          whiteSpace: "pre-wrap",
          wordBreak: "break-word",
        }}
      >
        {preview}
      </pre>
    </div>
  );
}
