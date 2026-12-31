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
  async function run(operation: string) {
    setBusy(true);
    setMessage("");
    try {
      const result = await invoke<Feed[]>("offline_index", { operation, input: path, sha256: rows[0]?.sha256 });
      setRows(result);
      setReview(operation === "preview");
      setMessage(operation === "preview" ? "Check the digest against your trusted source before import." : result.length ? "The last import for each ecosystem is active. Stale feeds cannot verify versions." : "No offline index installed.");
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
    <input id="osv-path" className="radar-input" disabled={busy} value={path} onChange={e => { setPath(e.target.value); setReview(false); setRows([]); setMessage(""); }} />
    <div style={{display:"flex", flexWrap:"wrap", gap:8}}>
      <Button variant="secondary" disabled={busy || !path} onClick={() => void run("preview")}>Review file</Button>
      {review && <Button variant="primary" disabled={busy} onClick={() => void run("import")}>Import reviewed file</Button>}
      <Button variant="secondary" disabled={busy} onClick={() => void run("status")}>Index history</Button>
      {rows.length > 0 && !review && <Button variant="ghost" disabled={busy} onClick={() => { if (window.confirm("Delete all local index generations?")) void run("clear"); }}>Delete index</Button>}
    </div>
    <span role="status">{busy ? "Checking local index…" : message}</span>
    {rows.map((f,i) => <details key={i} open={review}>
      <summary><strong>{f.source} · {f.ecosystem} · {review ? "Preview" : f.active ? "Active" : "Previous"}{(review || f.active) && (f.stale ? " · Stale" : " · Current")} · {f.records} {f.records===1?"record":"records"}</strong> · {f.generated.slice(0,10)}</summary>
      <div>{f.generated} · {f.license}</div>
      <div>{f.bytes} bytes on disk · {f.expanded} expanded · {f.budget} byte budget</div>
      <code>SHA-256 {f.sha256}</code>
    </details>)}
  </section>;
}
