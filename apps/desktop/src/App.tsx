import { useMemo, useState } from "react";
import type { AppInfo } from "@philon-radar/contracts";
import {
  AppShell,
  Button,
  CompareIcon,
  ComponentGallery,
  DependenciesIcon,
  EmptyState,
  FindingsIcon,
  InfoIcon,
  OverviewIcon,
  ReportsIcon,
  SettingsIcon,
  StatusBadge,
  UpgradeIcon,
  type NavItem,
  type ThemeMode,
} from "@philon-radar/ui";
import { tauriBridge, type DesktopBridge } from "./bridge.js";
import { useEffect } from "react";

export interface AppProps {
  bridge?: DesktopBridge;
}

export function App({ bridge = tauriBridge }: AppProps) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [activeNav, setActiveNav] = useState<string>("overview");
  const [inspectorOpen, setInspectorOpen] = useState<boolean>(true);
  const [theme, setTheme] = useState<ThemeMode>(() => {
    if (import.meta.env.DEV && typeof window !== "undefined") {
      const param = new URLSearchParams(window.location.search).get("theme");
      if (param === "light" || param === "dark" || param === "system") return param;
    }
    return "system";
  });

  const showGallery =
    import.meta.env.DEV &&
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("gallery") === "1";

  useEffect(() => {
    let active = true;
    bridge
      .getAppInfo()
      .then((result) => {
        if (active) {
          setInfo(result);
          setError(null);
        }
      })
      .catch((err: unknown) => {
        if (active) {
          setError(
            err instanceof Error
              ? err.message
              : "Failed to read application version from Rust backend.",
          );
        }
      });
    return () => {
      active = false;
    };
  }, [bridge]);

  const navItems: readonly NavItem[] = useMemo(
    () => [
      { id: "overview", label: "Overview", icon: <OverviewIcon size={16} /> },
      { id: "dependencies", label: "Dependencies", icon: <DependenciesIcon size={16} /> },
      { id: "findings", label: "Findings", icon: <FindingsIcon size={16} /> },
      { id: "upgrade", label: "Upgrade plan", icon: <UpgradeIcon size={16} /> },
      { id: "compare", label: "Compare", icon: <CompareIcon size={16} /> },
      { id: "reports", label: "Reports", icon: <ReportsIcon size={16} /> },
      { id: "settings", label: "Settings", icon: <SettingsIcon size={16} />, footer: true },
      { id: "credits", label: "About & Credits", icon: <InfoIcon size={16} />, footer: true },
    ],
    [],
  );

  const inspectorContent = (
    <div style={{ display: "flex", flexDirection: "column", gap: "12px" }}>
      <p style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
        Select a package or finding to inspect its parent path, advisory evidence, and next step.
      </p>
      {info && (
        <dl
          className="radar-mono"
          style={{
            margin: 0,
            display: "grid",
            gridTemplateColumns: "auto 1fr",
            gap: "6px 12px",
            fontSize: "12px",
          }}
        >
          <dt style={{ color: "var(--radar-subtle)" }}>Version</dt>
          <dd data-testid="app-version" style={{ margin: 0 }}>
            {info.version}
          </dd>
          <dt style={{ color: "var(--radar-subtle)" }}>Namespace</dt>
          <dd style={{ margin: 0 }}>{info.brand.namespace}</dd>
          <dt style={{ color: "var(--radar-subtle)" }}>Protocol</dt>
          <dd style={{ margin: 0 }}>v{info.protocolSchemaVersion}</dd>
          <dt style={{ color: "var(--radar-subtle)" }}>Mode</dt>
          <dd style={{ margin: 0 }}>{info.localOnlyDefault ? "Local-only" : "Custom"}</dd>
        </dl>
      )}
      {error && (
        <p role="alert" style={{ margin: 0, fontSize: "13px", color: "var(--radar-critical)" }}>
          {error}
        </p>
      )}
    </div>
  );

  return (
    <AppShell
      brandName={info ? info.brand.displayName : "Dependency Radar"}
      navItems={navItems}
      activeNavId={activeNav}
      onSelectNav={setActiveNav}
      toolbarTitle={showGallery ? "Component gallery (dev only)" : "Dependency Radar"}
      toolbarMeta={<StatusBadge tone="unknown">Local-only shell</StatusBadge>}
      primaryAction={
        <Button variant="primary" onClick={() => setInspectorOpen(true)}>
          Show details
        </Button>
      }
      inspectorTitle="Details"
      inspectorContent={inspectorContent}
      inspectorOpen={inspectorOpen}
      onInspectorOpenChange={setInspectorOpen}
      statusLeft={<span>Local-only mode · No outbound requests</span>}
      statusRight={
        <span>
          {info ? `v${info.version}` : "Shell"}
        </span>
      }
      theme={theme}
      onThemeChange={setTheme}
    >
      {showGallery ? (
        <ComponentGallery />
      ) : activeNav === "credits" ? (
        <div style={{ maxWidth: "620px", display: "flex", flexDirection: "column", gap: "12px" }}>
          <h1 style={{ margin: 0, fontSize: "22px", lineHeight: "30px" }}>About &amp; Credits</h1>
          <p style={{ margin: 0, fontSize: "14px", color: "var(--radar-subtle)" }}>
            Local-first dependency scanner. No account, paid service, or AI key is required.
          </p>
          <p style={{ margin: 0, fontSize: "14px" }}>
            Created by <a href="https://philon.net">Phil On</a> ·{" "}
            <a href="https://ko-fi.com/philon1988">Support on Ko-fi</a>
          </p>
        </div>
      ) : (
        <EmptyState
          title={info ? info.brand.displayName : "Dependency Radar"}
          description="Local-first dependency scanner shell is ready. The interactive offline demo (A, B, C, D) is wired in step 07."
          action={
            <Button variant="primary" onClick={() => setInspectorOpen(true)}>
              Inspect version info
            </Button>
          }
        />
      )}
    </AppShell>
  );
}
