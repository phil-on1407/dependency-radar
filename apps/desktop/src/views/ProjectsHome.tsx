import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { AlertTriangleIcon, PackageIcon, Button, Callout, StatusBadge } from "@philon-radar/ui";
import type { ProjectListItem, ScanModeKey } from "../bridge.js";

export interface ProjectsHomeProps {
  recentProjects: readonly ProjectListItem[];
  checkInstalled: boolean;
  onCheckInstalledChange: (checked:boolean)=>void;
  scanMode: ScanModeKey;
  scanning: boolean;
  error: string | null;
  onScanModeChange: (mode: ScanModeKey) => void;
  onGithub:(url:string)=>void;
  onOpenProject: (rootPath: string) => void;
  onRescan: (project:ProjectListItem) => void;
  onSelectProject: (projectKey: string) => void;
  onRelocateProject: (projectKey: string, newRootPath: string) => void;
  onRemoveProject: (projectKey: string) => void;
}

export function ProjectsHome({
  checkInstalled,
  onCheckInstalledChange,
  recentProjects,
  scanMode,
  scanning,
  error,
  onScanModeChange,
  onOpenProject,onGithub,
  onRescan,
  onSelectProject,
  onRelocateProject,
  onRemoveProject,
}: ProjectsHomeProps) {
  const [relocatingKey, setRelocatingKey] = useState<string | null>(null);
  const [relocatePath, setRelocatePath] = useState("");

  const submitRelocate = (event: React.FormEvent, projectKey: string) => {
    event.preventDefault();
    const trimmed = relocatePath.trim();
    if (!trimmed) return;
    onRelocateProject(projectKey, trimmed);
    setRelocatingKey(null);
    setRelocatePath("");
  };

  return (
    <div className="projects-start">
      <div className="start-card">
      <div className="start-heading">
        <div className="start-mark" aria-hidden="true">
          <svg viewBox="0 0 350 246" fill="none">
            {[36,64,96,130].map(r=><circle key={r} cx="175" cy="123" r={r} stroke="currentColor" opacity={1-r/168}/>)}
            <path d="M175 123L292 65A130 130 0 0 0 215 0Z" fill="url(#sweep)"/>
            <defs><linearGradient id="sweep" x1="1" x2="0" y1="1" y2="0"><stop stopColor="currentColor" stopOpacity=".42"/><stop offset="1" stopColor="currentColor" stopOpacity="0"/></linearGradient></defs>
            <path d="M175 123L292 65M175 123L96 69M175 123L123 161M175 123L253 178" stroke="currentColor" opacity=".7"/>
            {[[96,69],[123,161],[253,178],[232,95]].map(([x,y])=><g key={x}><circle cx={x} cy={y} r="10" fill="var(--radar-surface-subtle)" stroke="currentColor"/><circle cx={x} cy={y} r="4" fill="currentColor"/></g>)}
          </svg>
          <PackageIcon size={36}/>
        </div>
        <h1>Scan a project</h1>
        <p>Explore your dependency graph, trace affected packages and review fixes. Start locally without an account or API key.</p>
      </div>

      {error && (
        <Callout tone="critical" title="Could not complete project action" description={error} />
      )}

      <ProjectSource {...{checkInstalled,onCheckInstalledChange,scanMode,scanning,onScanModeChange,onOpenProject,onGithub}}/>

      </div>
      {recentProjects.length > 0 && (
        <section aria-label="Recent projects">
          <h2 style={{ margin: "0 0 10px", fontSize: "15px", fontWeight: 600 }}>
            Recent projects
          </h2>
          <div className="demo-table" role="list">
            {recentProjects.map((proj) => (
              <div
                key={proj.projectKey}
                role="listitem"
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: "8px",
                  padding: "12px",
                  borderBottom: "1px solid var(--radar-border)",
                }}
              >
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: "12px",
                    flexWrap: "wrap",
                  }}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ display: "flex", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
                      <strong className="radar-mono">{proj.displayName}</strong>
                      {!proj.rootExists && (
                        <StatusBadge tone="warning" icon={<AlertTriangleIcon size={12} />}>
                          Root missing
                        </StatusBadge>
                      )}
                      <StatusBadge tone="unknown">
                        {proj.projectKey.startsWith("github_") ? "GitHub" : proj.scanMode === "offline_index" ? "Offline index" : proj.scanMode === "authorized_online" ? "Authorized online" : "Local only"}
                      </StatusBadge>
                    </div>
                    <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginTop: "2px" }}>
                      {proj.lastScan
                        ? `Last scan: ${proj.lastScan.status} · ${new Date(proj.lastScan.endedAt).toLocaleString()}`
                        : "No saved scan yet"}
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: "6px", flexWrap: "wrap" }}>
                    <Button
                      variant="secondary"
                      disabled={scanning}
                      onClick={() => onSelectProject(proj.projectKey)}
                    >
                      View saved
                    </Button>
                    {proj.rootExists && <Button variant="secondary" disabled={scanning} onClick={()=>onRescan(proj)}>
                      {proj.projectKey.startsWith("github_") ? "Refresh GitHub" : "Rescan"}
                    </Button>}
                    {!proj.rootExists && (
                      <Button
                        variant="secondary"
                        onClick={() => {
                          setRelocatingKey(proj.projectKey);
                          setRelocatePath("");
                        }}
                      >
                        Relocate root
                      </Button>
                    )}
                    <Button
                      variant="ghost"
                      disabled={scanning} onClick={() => onRemoveProject(proj.projectKey)}
                    >
                      Remove
                    </Button>
                  </div>
                </div>

                {relocatingKey === proj.projectKey && (
                  <form
                    onSubmit={(e) => submitRelocate(e, proj.projectKey)}
                    style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}
                  >
                    <label htmlFor={`relocate-${proj.projectKey}`} className="sr-only">
                      New root path for {proj.displayName}
                    </label>
                    <input
                      id={`relocate-${proj.projectKey}`}
                      type="text"
                      className="radar-input"
                      placeholder="/new/path/to/repository"
                      value={relocatePath}
                      onChange={(e) => setRelocatePath(e.target.value)}
                      style={{ flex: "1 1 260px" }}
                      autoFocus
                    />
                    <Button type="submit" variant="primary" disabled={!relocatePath.trim()}>
                      Validate &amp; save
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      onClick={() => setRelocatingKey(null)}
                    >
                      Cancel
                    </Button>
                  </form>
                )}
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

export function ProjectSource({checkInstalled,onCheckInstalledChange,scanMode,scanning,onScanModeChange,onOpenProject,onGithub,expanded=false}:
  Pick<ProjectsHomeProps,"checkInstalled"|"onCheckInstalledChange"|"scanMode"|"scanning"|"onScanModeChange"|"onOpenProject"|"onGithub"> & {expanded?:boolean}){
  const [github,setGithub]=useState(false);
  const [url,setUrl]=useState("");
  const [openDialogOpen, setOpenDialogOpen] = useState(expanded);
  const [folderPath, setFolderPath] = useState("");
  const submitOpen = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = folderPath.trim();
    if (!trimmed) return;
    onOpenProject(trimmed);
    setOpenDialogOpen(false);
    setFolderPath("");
  };

  return (
      <section
        aria-label="Open project"
        style={{
          padding: "20px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          background: "var(--radar-surface-subtle)",
          display: "flex",
          flexDirection: "column",
          gap: "14px",
        }}
      >
        <div className="v2-tabs source-tabs" role="group" aria-label="Project source">
          <button aria-pressed={!github} onClick={()=>setGithub(false)}>Local folder</button>
          <button aria-pressed={github} onClick={()=>setGithub(true)}>GitHub URL</button>
        </div>
        {github ? <form className="github-source" onSubmit={e=>{e.preventDefault();if(url.trim())onGithub(url.trim());}}>
          <label htmlFor="github-url">Public GitHub repository</label>
          <div className="portfolio-tools">
            <input type="url" className="radar-input" id="github-url" value={url} autoFocus required
              placeholder="https://github.com/owner/repository" onChange={e=>setUrl(e.target.value)}/>
            <Button type="submit" variant="primary" disabled={scanning||!url.trim()}>Import from GitHub</Button>
          </div>
          <small>Reads the default branch from api.github.com without a token. Only supported dependency files are downloaded. OSV lookups require separate approval.</small>
        </form> : <>
        <div style={{ display: "flex", alignItems: "flex-end", gap: "12px", flexWrap: "wrap" }}>
          <div className="demo-picker-group" style={{ minWidth: "210px" }}>
            <label htmlFor="welcome-scan-mode" className="demo-picker-label">
              Scan mode
            </label>
            <select
              disabled={scanning}
              id="welcome-scan-mode"
              className="radar-select"
              value={scanMode}
              onChange={(e) => onScanModeChange(e.target.value as ScanModeKey)}
            >
              <option value="local_only">Local only (zero outbound requests)</option>
              <option value="offline_index">Offline OSV index</option>
              <option value="authorized_online">Authorized online (reviewed public tuples)</option>
            </select>
          </div>
          {/Mac/.test(navigator.platform) && <Button variant="secondary" disabled={scanning} onClick={async()=>{
            try{
              const path=await invoke<string|null>("choose_folder");
              if(path){setFolderPath(path);setOpenDialogOpen(true);}
            }catch{setOpenDialogOpen(true);}
          }}>Browse…</Button>}
          {!openDialogOpen && <Button variant="primary" disabled={scanning} onClick={() => setOpenDialogOpen(true)}>
            Open project
          </Button>}
        </div>

        <label>
          <input type="checkbox" checked={checkInstalled} disabled={scanning}
            onChange={e=>onCheckInstalledChange(e.target.checked)}/>
          {" "}Check installed npm versions locally (package.json metadata only)
        </label>
        <small>{scanMode==="authorized_online"
          ? "The first scan reads local files. Review public package versions to enable OSV lookup. No AI key is needed."
          : scanMode==="offline_index" ? "Import an OSV index in Settings first." : "Local inventory only. No advisory requests or AI calls."}</small>
        {openDialogOpen && (
          <form onSubmit={submitOpen} style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
            <label htmlFor="open-project-path" className="sr-only">
              Local repository path
            </label>
            <input
              id="open-project-path"
              type="text"
              className="radar-input"
              placeholder="/path/to/local/repository"
              value={folderPath}
              onChange={(e) => setFolderPath(e.target.value)}
              style={{ flex: "1 1 280px" }}
              autoFocus
            />
            <Button type="submit" variant="primary" disabled={scanning || !folderPath.trim()}>
              {scanMode==="local_only" ? "Scan locally" : "Start scan"}
            </Button>
            <Button
              type="button"
              variant="ghost"
              onClick={() => {
                setOpenDialogOpen(false);
                setFolderPath("");
              }}
            >
              Cancel
            </Button>
          </form>
        )}
        </>}
      </section>
  );
}
