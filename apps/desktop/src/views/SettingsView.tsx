import { OfflineIndex } from "./OfflineIndex.js";
import { useState, useEffect } from "react";
import { Button, type ThemeMode } from "@philon-radar/ui";

export interface AiProviderPreset {
  id: string;
  label: string;
  defaultBaseUrl: string;
  requiresKey: boolean;
  isLocal?: boolean;
  capabilities: string;
  costNotice: string;
}

const DEFAULT_AI_PRESET: AiProviderPreset = {
  id: "openai",
  label: "OpenAI Responses",
  defaultBaseUrl: "https://api.openai.com/v1",
  requiresKey: true,
  capabilities: "Structured JSON output, usage accounting, manual model entry",
  costNotice: "Your OpenAI account is billed directly. Exact cost is unknown unless reported by the provider.",
};

const AI_PRESETS: readonly AiProviderPreset[] = [
  DEFAULT_AI_PRESET,
  {
    id: "anthropic",
    label: "Anthropic Messages",
    defaultBaseUrl: "https://api.anthropic.com",
    requiresKey: true,
    capabilities: "Structured output, usage accounting, manual model entry",
    costNotice: "Your Anthropic account is billed directly. Exact cost is unknown unless reported by the provider.",
  },
  {
    id: "deepseek",
    label: "DeepSeek (Chat Completions)",
    defaultBaseUrl: "https://api.deepseek.com",
    requiresKey: true,
    capabilities: "Chat completions, usage accounting, no structured output flag",
    costNotice: "Your DeepSeek account is billed directly. Cost remains Unknown unless returned by the provider.",
  },
  {
    id: "openrouter",
    label: "OpenRouter (Chat Completions)",
    defaultBaseUrl: "https://openrouter.ai/api/v1",
    requiresKey: true,
    capabilities: "Chat completions, structured JSON output, usage accounting",
    costNotice: "Your OpenRouter account is billed directly. Cost remains Unknown unless returned by the provider.",
  },
  {
    id: "openai_compatible",
    label: "OpenAI-Compatible (Custom HTTPS)",
    defaultBaseUrl: "https://api.example.com/v1",
    requiresKey: true,
    capabilities: "Explicit HTTPS endpoint only, redirects blocked, manual model entry",
    costNotice: "Cost and capabilities depend on your configured endpoint.",
  },
  {
    id: "gemini",
    label: "Google Gemini",
    defaultBaseUrl: "https://generativelanguage.googleapis.com",
    requiresKey: true,
    capabilities: "Structured JSON output, header API key auth (never in URL), usage accounting",
    costNotice: "Your Google Gemini account is billed directly. Exact cost is unknown unless reported by the provider.",
  },
  {
    id: "ollama",
    label: "Ollama (Local Loopback)",
    defaultBaseUrl: "http://127.0.0.1:11434/v1",
    requiresKey: false,
    isLocal: true,
    capabilities: "Loopback HTTP only, zero cloud key sent, zero auto-discovery, no hosted fallback",
    costNotice: "Explicitly initiated local inference only (distinct from strictly offline deterministic scans).",
  },
  {
    id: "lm_studio",
    label: "LM Studio (Local Loopback)",
    defaultBaseUrl: "http://127.0.0.1:1234/v1",
    requiresKey: false,
    isLocal: true,
    capabilities: "Loopback HTTP only, zero cloud key sent, zero auto-discovery, no hosted fallback",
    costNotice: "Explicitly initiated local inference only (distinct from strictly offline deterministic scans).",
  },
];

export interface SavedProfile {profileId:string;modelId:string;baseUrl:string;enabled:boolean;secretOriginBound:boolean}
export interface SettingsViewProps {
  readProfiles?:(()=>Promise<SavedProfile[]>)|undefined;
  theme: ThemeMode;
  onThemeChange: (theme: ThemeMode) => void;
  monitoring?: React.ReactNode;
  activeProjectName?: string | null | undefined;
  onClearCache?: (() => void | Promise<void>) | undefined;
  onResetSettings?: (() => void | Promise<void>) | undefined;
  onRemoveActiveProject?: (() => void | Promise<void>) | undefined;
  onRevokeConsent?: (() => void | Promise<void>) | undefined;
  onVault?: (id:string, origin:string, operation:"save"|"load"|"delete")=>Promise<void>;
  onSaveAiKey?: ((profileId: string, baseUrl: string, modelId: string, key: string) => void | Promise<void>) | undefined;
  onDeleteAiKey?: ((profileId: string) => void | Promise<void>) | undefined;
  onApplyRetention?: ((count:number)=>Promise<void>) | undefined;
  onTestAiConnection?: ((profileId: string, baseUrl?:string) => void | Promise<void>) | undefined;
}

export function SettingsView({
  theme,
  onThemeChange,
  activeProjectName, monitoring,
  onClearCache,
  onResetSettings,
  onRemoveActiveProject,
  onRevokeConsent,
  onSaveAiKey, onVault, readProfiles,
  onDeleteAiKey,
  onTestAiConnection,
  onApplyRetention,
}: SettingsViewProps) {
  const [keepLatest, setKeepLatest] = useState(10);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [selectedAiId, setSelectedAiId] = useState<string>(DEFAULT_AI_PRESET.id);
  const [aiBaseUrl, setAiBaseUrl] = useState<string>(DEFAULT_AI_PRESET.defaultBaseUrl);
  const [aiModelId, setAiModelId] = useState<string>("");
  const [aiKeyInput, setAiKeyInput] = useState<string>("");
  const [vaultBusy,setVaultBusy]=useState(false);
  const [storedAiKeys, setStoredAiKeys] = useState<Record<string, boolean>>({});
  const [saved,setSaved]=useState<Record<string,{modelId:string;baseUrl:string}>>({});
  useEffect(()=>{
    if(!readProfiles)return;
    let active=true;
    void readProfiles().then(items=>{
      if(!active)return;
      const enabled=items.filter(p=>p.enabled);
      setStoredAiKeys(Object.fromEntries(enabled.map(p=>[p.profileId,p.secretOriginBound])));
      setSaved(Object.fromEntries(enabled.map(p=>[p.profileId,p])));
      const first=enabled[0];
      if(first){setSelectedAiId(first.profileId);setAiBaseUrl(first.baseUrl);setAiModelId(first.modelId);}
    }).catch(()=>{if(active)setStatusMessage("Session profiles unavailable.");});
    return ()=>{active=false;};
  },[readProfiles]);
  function perform(action:()=>void|Promise<void>, success:string, done?:()=>void) {
    const finish=()=>{done?.();setStatusMessage(success);};
    try {
      const result=action();
      if(result) {
        setStatusMessage("Working…");
        void result.then(finish).catch(()=>setStatusMessage("Action failed. Check the saved profile or local settings and retry."));
      } else finish();
    } catch { setStatusMessage("Action unavailable."); }
  }
  const activePreset = AI_PRESETS.find((p) => p.id === selectedAiId) ?? DEFAULT_AI_PRESET;

  async function vault(operation:"save"|"load"|"delete"){
    if(!onVault)return;
    setVaultBusy(true);
    try{
      await onVault(activePreset.id,aiBaseUrl,operation);
      setStoredAiKeys(prev=>({...prev,[activePreset.id]:operation!=="delete"}));
      setAiKeyInput("");
      setStatusMessage({save:"Provider key saved to the OS vault.",load:"Key loaded for this session.",delete:"Vault and session keys deleted."}[operation]);
    }catch(e){setStatusMessage(typeof e==="string"?e:"Vault unavailable. Use session storage.");}
    finally{setVaultBusy(false);}
  }

  return (
    <div style={{ maxWidth: "700px", display: "flex", flexDirection: "column", gap: "16px" }}>
      <div>
        <h1 className="demo-heading">Settings &amp; Privacy</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Local-only mode is active by default. No advisory requests or AI calls leave your device without per-project review and explicit approval.
        </p>
      </div>



      {statusMessage && <div className="settings-status" role="status">{statusMessage}</div>}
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

      <OfflineIndex />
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
        {monitoring ?? "Open a project to configure monitoring."}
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
            disabled={!onRevokeConsent}
            onClick={()=>onRevokeConsent && perform(onRevokeConsent,"Project approval revoked.")}
          >
            Revoke project outbound consent
          </Button>
        </div>
      </section>

      <section
        aria-label="Optional AI providers"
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
        <strong>Optional AI providers (bring your own key)</strong>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Saving a key does not start a scan or enable OSV. Scan a local folder from Overview. For vulnerability checks, select Authorized online and review the public package keys after scanning.
        </div>
        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "12px" }}>
            Provider
            <select
              aria-label="AI provider preset"
              className="radar-select"
              value={selectedAiId}
              onChange={(e) => {
                const next = AI_PRESETS.find((p) => p.id === e.target.value) ?? DEFAULT_AI_PRESET;
                setSelectedAiId(next.id);
                setAiBaseUrl(saved[next.id]?.baseUrl??next.defaultBaseUrl);
                setAiModelId(saved[next.id]?.modelId??"");
                setAiKeyInput("");
              }}
            >
              {AI_PRESETS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "12px" }}>
            Model ID
            <input
              type="text"
              className="radar-input"
              placeholder="Enter model ID manually"
              value={aiModelId}
              onChange={(e) => setAiModelId(e.target.value)}
            />
          </label>
        </div>
        <label style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "12px" }}>
          Endpoint URL (origin-bound)
          <input
            type="url"
            className="radar-input"
            value={aiBaseUrl}
            onChange={(e) => setAiBaseUrl(e.target.value)}
          />
        </label>
        {activePreset.requiresKey && (
          <label style={{ display: "flex", flexDirection: "column", gap: "4px", fontSize: "12px" }}>
            API key (masked, session memory by default)
            <input
              type="password"
              autoComplete="off"
              className="radar-input"
              placeholder={storedAiKeys[activePreset.id] ? "Stored (enter new key to replace)" : "Paste key"}
              value={aiKeyInput}
              onChange={(e) => setAiKeyInput(e.target.value)}
            />
          </label>
        )}
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          <strong>Capabilities:</strong> {activePreset.capabilities}. {activePreset.costNotice}
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <Button
            variant="secondary"
            disabled={vaultBusy||!onSaveAiKey}
            onClick={()=>{
              if(!onSaveAiKey) return;
              const key=aiKeyInput;
              setAiKeyInput("");
              perform(()=>onSaveAiKey(activePreset.id,aiBaseUrl,aiModelId,key),"Profile saved for this session.",()=>{
                setSaved(prev=>({...prev,[activePreset.id]:{modelId:aiModelId,baseUrl:aiBaseUrl}}));
                setStoredAiKeys(prev=>({...prev,[activePreset.id]:!!key || (prev[activePreset.id]===true && saved[activePreset.id]?.baseUrl===aiBaseUrl)}));
              });
            }}
          >
            Save AI profile
          </Button>
          <Button
            variant="secondary"
            disabled={!onTestAiConnection}
            onClick={async()=>{
              if(!onTestAiConnection)return;
              setStatusMessage("Checking saved endpoint…");
              try{await onTestAiConnection(activePreset.id,aiBaseUrl);setStatusMessage("Connection verified.");}
              catch(e){setStatusMessage(typeof e==="string"?e:"Could not verify the connection.");}
            }}
          >
            Test connection
          </Button>
          <Button
            variant="ghost"
            disabled={vaultBusy||!onDeleteAiKey}
            onClick={()=>onDeleteAiKey && perform(()=>onDeleteAiKey(activePreset.id),"Session key deleted.",()=>{
              setStoredAiKeys(prev=>({...prev,[activePreset.id]:false}));setAiKeyInput("");
            })}
          >
            Delete AI key
          </Button>
        </div>
        {activePreset.requiresKey && onVault && <details>
          <summary>Optional OS credential vault</summary>
          <p>Save the profile first. Saving to the vault replaces the key for this provider.
          After restart, save the same endpoint and model with a blank key, then load the vault key.
          Delete AI key above clears the session only.</p>
          <div style={{display:"flex",gap:8,flexWrap:"wrap"}}>
            <Button disabled={vaultBusy||!!aiKeyInput} onClick={()=>void vault("save")}>Save session key to vault</Button>
            <Button disabled={vaultBusy||!!aiKeyInput} onClick={()=>void vault("load")}>Load from vault</Button>
            <Button disabled={vaultBusy} onClick={()=>void vault("delete")}>Delete vault and session keys</Button>
          </div>
        </details>}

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
            disabled={!onApplyRetention}
            value={keepLatest}
            onChange={(e) => setKeepLatest(Math.max(1, Number(e.target.value) || 1))}
            style={{ width: "80px" }}
          />
          {onApplyRetention && <Button variant="secondary" onClick={()=>{
            if(window.confirm("Remove older snapshots from this project?")) perform(()=>onApplyRetention(keepLatest),"Retention applied.");
          }}>Apply retention</Button>}
        </div>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Clearing the advisory cache removes cached responses only — saved scan snapshots remain untouched. Resetting settings restores defaults without deleting projects or repository files.
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <Button
            variant="secondary"
            disabled={!onClearCache}
            onClick={()=>onClearCache && perform(onClearCache,"Advisory cache cleared. Saved project scan snapshots were kept intact.")}
          >
            Clear advisory cache
          </Button>
          <Button
            variant="secondary"
            disabled={!onResetSettings}
            onClick={()=>onResetSettings && perform(onResetSettings,"Local settings reset.",()=>{
              setKeepLatest(10);onThemeChange("system");
            })}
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
