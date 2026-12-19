import { useState } from "react";
import {
  ADVISORY_SOURCES,
  DEFAULT_BRAND,
  OPEN_SOURCE_LICENSES,
  type AppInfo,
} from "@philon-radar/contracts";
import { Button, Callout } from "@philon-radar/ui";

export interface CreditsViewProps {
  info: AppInfo | null;
  onOpenExternalUrl?: ((url: string) => void | Promise<void>) | undefined;
}

export function isAllowedExternalUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed.startsWith("https://")) return false;
  if (/[\r\n\0]/.test(trimmed)) return false;
  const authority = trimmed.slice("https://".length).split("/")[0] ?? "";
  if (!authority || authority.includes("@") || authority.includes(" ")) return false;
  return !/(utm_|fbclid=|gclid=)/i.test(trimmed);
}

/**
 * About & Credits view — always accessible with zero projects open and no AI key configured.
 * Links open ONLY on deliberate user action after strict https:// validation.
 */
export function CreditsView({ info, onOpenExternalUrl }: CreditsViewProps) {
  const brand = info?.brand ?? DEFAULT_BRAND;
  const [linkStatus, setLinkStatus] = useState<string | null>(null);

  const handleOpen = (url: string) => {
    if (!isAllowedExternalUrl(url)) {
      setLinkStatus(`Blocked unsafe link scheme: ${url}`);
      return;
    }
    if (onOpenExternalUrl) {
      void onOpenExternalUrl(url);
      setLinkStatus(`Opened ${url}`);
    } else if (typeof window !== "undefined") {
      window.open(url, "_blank", "noopener,noreferrer");
      setLinkStatus(`Opened ${url}`);
    }
  };

  return (
    <div style={{ maxWidth: "700px", display: "flex", flexDirection: "column", gap: "16px" }}>
      <div>
        <h1 className="demo-heading">About &amp; Credits</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Free, open-source, local-first dependency scanner. No account, paid service, or AI key is required.
        </p>
      </div>

      <section
        style={{
          padding: "16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          background: "var(--radar-surface-subtle)",
          display: "flex",
          flexDirection: "column",
          gap: "8px",
        }}
      >
        <div className="radar-mono" style={{ fontSize: "13px" }}>
          <strong>{brand.displayName}</strong> v{info?.version ?? "0.1.0"} · {brand.license} (provisional) · Protocol v{info?.protocolSchemaVersion ?? "1.0.0"}
        </div>
        <div style={{ fontSize: "14px" }}>
          Created by{" "}
          <a
            href={brand.creatorUrl}
            target="_blank"
            rel="noopener noreferrer"
            onClick={(e) => {
              if (onOpenExternalUrl) {
                e.preventDefault();
                handleOpen(brand.creatorUrl);
              }
            }}
            style={{ color: "var(--radar-primary)" }}
          >
            {brand.creator}
          </a>{" "}
          (<span className="radar-mono" style={{ fontSize: "12px" }}>{brand.creatorUrl}</span>)
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", alignItems: "center", marginTop: "4px" }}>
          <a
            href={brand.supportUrl}
            target="_blank"
            rel="noopener noreferrer"
            className="radar-btn radar-btn-primary"
            onClick={(e) => {
              if (onOpenExternalUrl) {
                e.preventDefault();
                handleOpen(brand.supportUrl);
              }
            }}
            style={{ textDecoration: "none" }}
          >
            Support on Ko-fi
          </a>
          <Button variant="secondary" onClick={() => handleOpen(brand.creatorUrl)}>
            Visit philon.net
          </Button>
        </div>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Support is completely voluntary. Every scanner feature works offline with zero trackers or embedded ads.
        </div>
      </section>

      {linkStatus && <Callout title="External link" description={linkStatus} />}

      <section aria-label="Advisory data sources">
        <h2 style={{ margin: "0 0 8px", fontSize: "15px", fontWeight: 600 }}>Advisory data sources</h2>
        <ul style={{ margin: 0, paddingLeft: "18px", fontSize: "13px", color: "var(--radar-subtle)", display: "flex", flexDirection: "column", gap: "6px" }}>
          {ADVISORY_SOURCES.map((src) => (
            <li key={src.id}>
              <strong style={{ color: "var(--radar-ink)" }}>{src.name}</strong> — {src.description}{" "}
              <button
                type="button"
                onClick={() => handleOpen(src.url)}
                style={{
                  background: "none",
                  border: "none",
                  padding: 0,
                  color: "var(--radar-primary)",
                  textDecoration: "underline",
                  cursor: "pointer",
                  font: "inherit",
                  fontSize: "12px",
                }}
              >
                {src.url}
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section aria-label="Open-source components">
        <h2 style={{ margin: "0 0 8px", fontSize: "15px", fontWeight: 600 }}>Open-source licenses &amp; contributors</h2>
        <ul style={{ margin: 0, paddingLeft: "18px", fontSize: "13px", color: "var(--radar-subtle)" }}>
          {OPEN_SOURCE_LICENSES.map((lic) => (
            <li key={lic}>{lic}</li>
          ))}
        </ul>
        <p style={{ margin: "8px 0 0", fontSize: "12px", color: "var(--radar-subtle)" }}>
          Product name ({brand.displayName}) and namespace ({brand.namespace}) remain provisional pending trademark clearance prior to public release.
        </p>
      </section>
    </div>
  );
}
