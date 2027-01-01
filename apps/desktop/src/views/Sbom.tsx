import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ScanReport } from "@philon-radar/contracts";
import { Button } from "@philon-radar/ui";

export function Sbom({ scan }: { scan: ScanReport }) {
  const [artifact, setArtifact] = useState("");
  const [result, setResult] = useState("");
  async function run(file?: File) {
    try {
      if (file && file.size > 16777216) throw new Error("Build document exceeds 16 MiB.");
      const document = file ? JSON.parse(await file.text()) : null;
      const output = await invoke("sbom", { scan, artifact, document });
      setResult(JSON.stringify(output, null, 2));
    } catch (e) { setResult(e instanceof SyntaxError ? "Invalid build JSON." : String(e)); }
  }
  return <details>
    <summary>CycloneDX · lockfile and build evidence</summary>
    <p>Compare a CycloneDX 1.6 or 1.7 JSON file for the same artifact. Export public locked packages in 1.6. A listed package may never run.</p>
    <div style={{display:"flex",gap:10,flexWrap:"wrap"}}>
      <input className="radar-input" aria-label="Artifact name" placeholder="Artifact name" value={artifact} onChange={e=>{setArtifact(e.target.value);setResult("");}} />
      <Button variant="secondary" disabled={!artifact} onClick={()=>void run()}>Generate SBOM</Button>
      <label>Compare build JSON <input type="file" accept=".json" disabled={!artifact} onChange={e=>{const file=e.target.files?.[0]; if(file) void run(file);}} /></label>
    </div>
    {result && <textarea aria-label="SBOM result" readOnly value={result} rows={12} style={{width:"100%"}} />}
  </details>;
}
