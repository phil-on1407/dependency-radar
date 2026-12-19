import { useState } from "react";
import { AlertTriangleIcon, Button, Callout, StatusBadge } from "@philon-radar/ui";
import type { ProjectListItem, ScanModeKey } from "../bridge.js";

export interface ProjectsHomeProps {
  recentProjects: readonly ProjectListItem[];
  scanMode: ScanModeKey;
  scanning: boolean;
  error: string | null;
  onScanModeChange: (mode: ScanModeKey) => void;
  onOpenProject: (rootPath: string) => void;
  onOpenSample: () => void;
  onSelectProject: (projectKey: string) => void;
  onRelocateProject: (projectKey: string, newRootPath: string) => void;
  onRemoveProject: (projectKey: string) => void;
  onCancelScan: () => void;
}

export function ProjectsHome({
  recentProjects,
  scanMode,
  scanning,
  error,
  onScanModeChange,
  onOpenProject,
  onOpenSample,
  onSelectProject,
  onRelocateProject,
  onRemoveProject,
  onCancelScan,
}: ProjectsHomeProps) {
  const [openDialogOpen, setOpenDialogOpen] = useState(false);
  const [folderPath, setFolderPath] = useState("");
  const [relocatingKey, setRelocatingKey] = useState<string | null>(null);
  const [relocatePath, setRelocatePath] = useState("");

  const submitOpen = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = folderPath.trim();
    if (!trimmed) return;
    onOpenProject(trimmed);
    setOpenDialogOpen(false);
    setFolderPath("");
  };

  const submitRelocate = (event: React.FormEvent, projectKey: string) => {
    event.preventDefault();
    const trimmed = relocatePath.trim();
    if (!trimmed) return;
    onRelocateProject(projectKey, trimmed);
    setRelocatingKey(null);
    setRelocatePath("");
  };

  return (
    <div style={{ maxWidth: "740px", display: "flex", flexDirection: "column", gap: "20px" }}>
      <div>
        <h1 className="demo-heading">Dependency Radar</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Follow a transitive finding to the direct parent you control, review the evidence, and
          verify the next snapshot locally. No account or AI key required.
        </p>
      </div>

      {error && (
        <Callout tone="critical" title="Could not complete project action" description={error} />
      )}

      {scanning && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Scan in progress"
          description="You can keep browsing navigation tabs or cancel this scan at any time."
          action={
            <Button variant="secondary" onClick={onCancelScan}>
              Cancel scan
            </Button>
          }
        />
      )}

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
        <div style={{ display: "flex", alignItems: "flex-end", gap: "12px", flexWrap: "wrap" }}>
          <div className="demo-picker-group" style={{ minWidth: "210px" }}>
            <label htmlFor="welcome-scan-mode" className="demo-picker-label">
              Scan mode
            </label>
            <select
              id="welcome-scan-mode"
              className="radar-select"
              value={scanMode}
              onChange={(e) => onScanModeChange(e.target.value as ScanModeKey)}
            >
              <option value="local_only">Local only (zero outbound requests)</option>
              <option value="authorized_online">Authorized online (reviewed public tuples)</option>
            </select>
          </div>
          <Button variant="primary" onClick={() => setOpenDialogOpen((v) => !v)}>
            Open project
          </Button>
          <Button variant="secondary" onClick={onOpenSample}>
            Try sample
          </Button>
        </div>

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
            <Button type="submit" variant="primary" disabled={!folderPath.trim()}>
              Scan locally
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
      </section>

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
                        {proj.scanMode === "authorized_online" ? "Authorized online" : "Local only"}
                      </StatusBadge>
                    </div>
                    <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginTop: "2px" }}>
                      {proj.lastScan
                        ? `Last scan: ${proj.lastScan.status} · ${proj.lastScan.endedAt}`
                        : "No saved scan yet"}
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: "6px", flexWrap: "wrap" }}>
                    <Button
                      variant="secondary"
                      onClick={() => onSelectProject(proj.projectKey)}
                    >
                      Open
                    </Button>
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
                      onClick={() => onRemoveProject(proj.projectKey)}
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
