import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";

export type Feed = { ecosystem: string; generated: string; source: string; license: string; bytes: number; expanded: number; budget: number; records: number; stale: boolean; active: boolean; sha256: string };

export function OfflineIndex() {
  const [path, setPath] = useState("");
  const [rows, setRows] = useState<Feed[]>([]);
  const [review, setReview] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [removal,setRemoval]=useState("");
  const selected=rows.filter(f=>f.ecosystem===removal);
  async function run(operation: string) {
    setBusy(true);
    setMessage("");
    setRemoval("");
    try {
      const result = operation==="remove"
        ? await invoke<Feed[]>("remove_offline_feeds",{ecosystem:removal,digests:selected.map(f=>f.sha256)})
        : await invoke<Feed[]>("offline_index", { operation, input: path, sha256: rows[0]?.sha256 });
      setRows(result);
      setReview(operation === "preview");
      setMessage(operation==="remove" ? `Removed ${removal} from the offline index. Saved scans are unchanged.`
        : operation === "preview" ? "Check the digest against your trusted source before import." : result.length ? "The last import for each ecosystem is active. Stale feeds cannot verify versions." : "No offline index installed.");
    } catch (error) {
      setRows([]);
      setReview(false);
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }
  return <section aria-label="Offline advisory index" style={{display:"grid", gap:10, padding:16, border:"1px solid var(--radar-border)", borderRadius:8, overflowWrap:"anywhere"}}>
    <strong>Offline advisory index</strong>
    <label htmlFor="osv-path">Local OSV feed (.json or .json.gz)</label>
    <input id="osv-path" className="radar-input" disabled={busy || !!removal} value={path} onChange={e => { setPath(e.target.value); setReview(false); setRows([]); setMessage(""); }} />
    <div style={{display:"flex", flexWrap:"wrap", gap:8}}>
      <Button variant="secondary" disabled={busy || !!removal || !path} onClick={() => void run("preview")}>Review file</Button>
      {review && <Button variant="primary" disabled={busy} onClick={() => void run("import")}>Import reviewed file</Button>}
      <Button variant="secondary" disabled={busy} onClick={() => void run("status")}>Index history</Button>
      {rows.length > 0 && !review && <Button variant="ghost" disabled={busy || !!removal} onClick={() => { if (window.confirm("Delete all local index generations?")) void run("clear"); }}>Delete index</Button>}
    </div>
    <span role="status">{busy ? "Checking local index…" : message}</span>
    {rows.map((f,i) => <div key={i}>
      <div className="v2-between">
      <details open={review} style={{minWidth:0}}>
      <summary><strong>{f.source} · {f.ecosystem} · {review ? "Preview" : f.active ? "Active" : "Previous"}{(review || f.active) && (f.stale ? " · Stale" : " · Current")} · {f.records} {f.records===1?"record":"records"}</strong> · {f.generated.slice(0,10)}</summary>
      <div>{f.generated} · {f.license}</div>
      <div>{f.bytes} bytes on disk · {f.expanded} expanded · {f.budget} byte budget</div>
      <code>SHA-256 {f.sha256}</code>
      </details>
      {!review && f.active && <Button variant="ghost" disabled={busy || !!removal} onClick={()=>setRemoval(f.ecosystem)}>Remove {f.ecosystem}</Button>}
      </div>
      {f.active && removal===f.ecosystem && <section className="v2-panel" role="group" aria-label={`Remove ${removal} feeds`}>
        <strong>Remove {selected.length} {removal} {selected.length===1?"generation":"generations"}?</strong>
        <ul>{selected.map((row,n)=><li key={n}>{row.generated} · {row.active?"Active":"Previous"} · {row.sha256.slice(0,12)}</li>)}</ul>
        <p>Offline checks for {removal} will need a new import. Other feeds and saved scans will stay on this device.</p>
        <div className="project-actions">
          <Button autoFocus onClick={()=>setRemoval("")}>Cancel</Button>
          <Button onClick={()=>void run("remove")}>Confirm removal</Button>
        </div>
      </section>}
    </div>)}
  </section>;
}
