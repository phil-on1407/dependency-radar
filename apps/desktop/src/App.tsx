import { useEffect, useState } from "react";
import type { AppInfo } from "@philon-radar/contracts";
import { tauriBridge, type DesktopBridge } from "./bridge.js";

export interface AppProps {
  bridge?: DesktopBridge;
}

export function App({ bridge = tauriBridge }: AppProps) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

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

  return (
    <main style={{ fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif", padding: "32px", maxWidth: "680px" }}>
      <h1 style={{ fontSize: "22px", lineHeight: "30px", margin: "0 0 8px" }}>
        {info ? info.brand.displayName : "Dependency Radar"}
      </h1>
      <p style={{ fontSize: "14px", lineHeight: "21px", margin: "0 0 16px" }}>
        Local-first dependency scanner. No account, paid service, or AI key is required.
      </p>
      {info && (
        <dl style={{ fontSize: "13px", lineHeight: "20px", fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace" }}>
          <dt>Version</dt>
          <dd data-testid="app-version">{info.version}</dd>
          <dt>Namespace</dt>
          <dd>{info.brand.namespace}</dd>
          <dt>Protocol</dt>
          <dd>v{info.protocolSchemaVersion} (major {info.protocolMajor})</dd>
          <dt>Mode</dt>
          <dd>{info.localOnlyDefault ? "Local-only default" : "Custom"}</dd>
        </dl>
      )}
      {error && (
        <p role="alert" style={{ fontSize: "13px", lineHeight: "20px" }}>
          {error}
        </p>
      )}
      <footer style={{ marginTop: "24px", fontSize: "12px", lineHeight: "18px" }}>
        Created by <a href="https://philon.net">Phil On</a> ·{" "}
        <a href="https://ko-fi.com/philon1988">Support on Ko-fi</a>
      </footer>
    </main>
  );
}
