import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@philon-radar/ui";

type Review = { files: number; skipped: number; references: {file:string; line:number; kind:string; testOnly:boolean}[] };

export function Usage({projectKey, name}: {projectKey:string; name:string}) {
  const [review, setReview] = useState<Review>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [confirmed, setConfirmed] = useState(false);
  async function inspect() {
    setBusy(true); setError("");
    try { setReview(await invoke<Review>("usage", { projectKey, package:name })); }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <section style={{overflowWrap:"anywhere",fontSize:13}} aria-label="Possible use">
    <p>Optional source review reads local JS and TS. Static references cannot prove execution or build inclusion.</p>
    {error && <p role="alert">{error}</p>}
    {!review ? <Button variant="secondary" disabled={busy} onClick={()=>void inspect()}>{busy ? "Reviewing…" : "Review local usage"}</Button> :
    <>
      <p role="status">{review.files} files · {review.skipped} skipped · {review.references.length ? "Possible references" : "Usage unknown"}</p>
      <ul>{review.references.map((r,i)=><li key={i}>{r.file}:{r.line} · {r.kind === "dynamic" ? "Unresolved dynamic import" : r.kind}{r.testOnly ? " · test only" : ""}</li>)}</ul>
      <label><input type="checkbox" checked={confirmed} onChange={e=>setConfirmed(e.target.checked)}/> I confirmed the advisory precondition separately (session only)</label>
      <Button variant="ghost" onClick={()=>{setReview(undefined);setConfirmed(false);}}>Clear evidence</Button>
    </>}
  </section>;
}
