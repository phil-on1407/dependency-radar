import { useState } from "react";
import { Button, Callout, type ThemeMode } from "@philon-radar/ui";

export interface SettingsViewProps {
  theme: ThemeMode;
  onThemeChange: (theme: ThemeMode) => void;
  activeProjectName?: string | null | undefined;
  onClearCache?: (() => void | Promise<void>) | undefined;
  onResetSettings?: (() => void | Promise<void>) | undefined;
  onRemoveActiveProject?: (() => void | Promise<void>) | undefined;
  onRevokeConsent?: (() => void | Promise<void>) | undefined;
}

export function SettingsView({
  theme,
  onThemeChange,
  activeProjectName,
  onClearCache,
  onResetSettings,
  onRemoveActiveProject,
  onRevokeConsent,
}: SettingsViewProps) {
  const [watchLockfiles, setWatchLockfiles] = useState(false);
  const [dailyRefresh, setDailyRefresh] = useState(false);
  const [keepLatest, setKeepLatest] = useState(10);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  return (
    <div style={{ maxWidth: "700px", display: "flex", flexDirection: "column", gap: "16px" }}>
      <div>
        <h1 className="demo-heading">Settings &amp; Privacy</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Local-only mode is active by default. No advisory requests or AI calls leave your device without per-project review and explicit approval.
        </p>
      </div>

      {statusMessage && <Callout title="Settings updated" description={statusMessage} />}

      <section
        aria-label="Appearance"
        style={{
          padding: "16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: "12px",
          flexWrap: "wrap",
        }}
      >
        <div>
          <strong>Theme</strong>
          <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
            Match operating system appearance or choose light/dark explicitly.
          </div>
        </div>
        <select
          aria-label="Appearance theme"
          className="radar-select"
          value={theme}
          onChange={(e) => onThemeChange(e.target.value as ThemeMode)}
        >
          <option value="system">System default</option>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
        </select>
      </section>

      <section
        aria-label="Monitoring and schedule"
        style={{
          padding: "16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          display: "flex",
          flexDirection: "column",
          gap: "10px",
          fontSize: "13px",
        }}
      >
        <strong>Update schedule &amp; monitoring (opt-in)</strong>
        <label style={{ display: "flex", alignItems: "center", gap: "8px", cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={watchLockfiles}
            onChange={(e) => setWatchLockfiles(e.target.checked)}
          />
          Watch identified lockfiles for local changes (debounced, read-only)
        </label>
        <label style={{ display: "flex", alignItems: "center", gap: "8px", cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={dailyRefresh}
            onChange={(e) => setDailyRefresh(e.target.checked)}
          />
          Refresh approved public advisories daily while app is running (paused offline &amp; in local-only mode)
        </label>
      </section>

      <section
        aria-label="Source permissions and privacy"
        style={{
          padding: "16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          display: "flex",
          flexDirection: "column",
          gap: "10px",
          fontSize: "13px",
        }}
      >
        <strong>Per-source permissions</strong>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Allowlisted destinations: <code>https://api.osv.dev</code>, CISA KEV catalog, and FIRST EPSS feed. Private, local, git, unknown, and unseen public packages are blocked in Rust.
        </div>
        <div>
          <Button
            variant="secondary"
            onClick={() => {
              void onRevokeConsent?.();
              setStatusMessage("Outbound consent revoked for the active project. Zero requests will be sent.");
            }}
          >
            Revoke project outbound consent
          </Button>
        </div>
      </section>

      <section
        aria-label="Storage, retention and reset"
        style={{
          padding: "16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          display: "flex",
          flexDirection: "column",
          gap: "12px",
          fontSize: "13px",
        }}
      >
        <strong>Storage &amp; retention</strong>
        <div style={{ display: "flex", gap: "10px", alignItems: "center", flexWrap: "wrap" }}>
          <label htmlFor="retention-keep" style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
            Retain latest scans per project:
          </label>
          <input
            id="retention-keep"
            type="number"
            min={1}
            max={100}
            className="radar-input"
            value={keepLatest}
            onChange={(e) => setKeepLatest(Math.max(1, Number(e.target.value) || 1))}
            style={{ width: "80px" }}
          />
        </div>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Clearing the advisory cache removes cached responses only — saved scan snapshots remain untouched. Resetting settings restores defaults without deleting projects or repository files.
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <Button
            variant="secondary"
            onClick={() => {
              void onClearCache?.();
              setStatusMessage("Advisory cache cleared. Saved project scan snapshots were kept intact.");
            }}
          >
            Clear advisory cache
          </Button>
          <Button
            variant="secondary"
            onClick={() => {
              void onResetSettings?.();
              setWatchLockfiles(false);
              setDailyRefresh(false);
              setKeepLatest(10);
              onThemeChange("system");
              setStatusMessage("Settings reset to local-only defaults. Projects and snapshots were preserved.");
            }}
          >
            Reset settings
          </Button>
          {activeProjectName && onRemoveActiveProject && (
            <Button
              variant="ghost"
              onClick={() => {
                void onRemoveActiveProject();
                setStatusMessage(`Removed '${activeProjectName}' from local history only. Target files were not modified.`);
              }}
            >
              Remove project
            </Button>
          )}
        </div>
      </section>
    </div>
  );
}
