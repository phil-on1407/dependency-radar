import { AlertTriangleIcon, CheckCircleIcon } from "../icons/Icons.js";
import { StatusBadge } from "../components/Primitives.js";

export interface RiskInspectorDetail {
  packageName: string;
  version: string;
  primaryId: string;
  isNonCve: boolean;
  status: "affected" | "unverified" | "clean_verified" | "not_requested" | "unknown";
  severityLabel: string;
  selectedPath: string;
  installedVersionLabel: string;
  affectedRange: string;
  conditions: string;
  affectedProcess: string;
  remainingUnknowns: readonly string[];
  datedIntelligence: readonly string[];
  nextReviewAction: string;
  validatedReferences: readonly string[];
  localOnlyEquivalentNote: string;
  severityVsUseNote: string;
}

export function filterSafeHttpsUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed.startsWith("https://")) return null;
  if (/[\r\n\0]/.test(trimmed)) return null;
  const authority = trimmed.slice("https://".length).split("/")[0] ?? "";
  if (!authority || authority.includes("@") || authority.includes(" ")) return null;
  return trimmed;
}

/**
 * Evidence-first Risk Inspector rendering all untrusted advisory text strictly as inert text nodes.
 */
export function RiskInspector({ detail }: { detail: RiskInspectorDetail }) {
  const safeUrls = detail.validatedReferences
    .map(filterSafeHttpsUrl)
    .filter((u): u is string => u !== null);

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "12px", fontSize: "13px" }}>
      <div>
        <div className="radar-mono radar-wrap-anywhere" style={{ fontSize: "17px", fontWeight: 600 }}>
          {detail.packageName}@{detail.version}
        </div>
        <div style={{ marginTop: "6px", display: "flex", gap: "6px", flexWrap: "wrap" }}>
          {detail.status === "affected" ? (
            <StatusBadge tone="critical">Affected</StatusBadge>
          ) : detail.status === "unverified" ? (
            <StatusBadge tone="warning" icon={<AlertTriangleIcon size={12} />}>
              Unverified
            </StatusBadge>
          ) : detail.status === "clean_verified" ? (
            <StatusBadge tone="success" icon={<CheckCircleIcon size={12} />}>
              No match
            </StatusBadge>
          ) : (
            <StatusBadge tone="unknown">Not checked</StatusBadge>
          )}
          {detail.isNonCve && <StatusBadge tone="unknown">Non-CVE ID</StatusBadge>}
        </div>
      </div>

      <div>
        <div className="radar-mono" style={{ fontWeight: 600, color: "var(--radar-primary)" }}>
          {detail.primaryId}
        </div>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginTop: "2px" }}>
          Source severity: {detail.severityLabel}
        </div>
      </div>

      <p style={{ margin: 0, fontSize: "12px", color: "var(--radar-subtle)", padding: "8px 10px", borderRadius: "6px", background: "var(--radar-surface-subtle)", border: "1px solid var(--radar-border)" }}>
        {detail.severityVsUseNote}
      </p>

      <dl style={{ display: "grid", gridTemplateColumns: "110px 1fr", gap: "6px 10px", margin: 0, padding: "10px 0", borderTop: "1px solid var(--radar-border)", borderBottom: "1px solid var(--radar-border)" }}>
        <dt style={{ color: "var(--radar-subtle)" }}>Path</dt>
        <dd className="radar-mono radar-wrap-anywhere" style={{ margin: 0 }}>{detail.selectedPath}</dd>
        <dt style={{ color: "var(--radar-subtle)" }}>Installed</dt>
        <dd style={{ margin: 0 }}>{detail.installedVersionLabel}</dd>
        <dt style={{ color: "var(--radar-subtle)" }}>Affected range</dt>
        <dd className="radar-mono radar-wrap-anywhere" style={{ margin: 0, fontSize: "12px" }}>{detail.affectedRange}</dd>
        <dt style={{ color: "var(--radar-subtle)" }}>Process</dt>
        <dd style={{ margin: 0 }}>{detail.affectedProcess}</dd>
      </dl>

      <div>
        <strong>Conditions</strong>
        <p style={{ margin: "3px 0 0", color: "var(--radar-subtle)" }}>{detail.conditions}</p>
      </div>

      {detail.datedIntelligence.length > 0 && (
        <div>
          <strong>Dated intelligence</strong>
          <ul style={{ margin: "4px 0 0", paddingLeft: "18px", color: "var(--radar-subtle)" }}>
            {detail.datedIntelligence.map((line, i) => (
              <li key={i}>{line}</li>
            ))}
          </ul>
        </div>
      )}

      {detail.remainingUnknowns.length > 0 && (
        <div>
          <strong>Remaining unknowns</strong>
          <ul style={{ margin: "4px 0 0", paddingLeft: "18px", color: "var(--radar-subtle)" }}>
            {detail.remainingUnknowns.map((u, i) => (
              <li key={i}>{u}</li>
            ))}
          </ul>
        </div>
      )}

      <div>
        <strong>Next review action</strong>
        <p style={{ margin: "3px 0 0", color: "var(--radar-subtle)" }}>{detail.nextReviewAction}</p>
      </div>

      {safeUrls.length > 0 && (
        <div>
          <strong>Upstream references</strong>
          <ul style={{ margin: "4px 0 0", paddingLeft: "18px", fontSize: "12px" }}>
            {safeUrls.map((url) => (
              <li key={url} className="radar-wrap-anywhere">
                <a href={url} target="_blank" rel="noreferrer" style={{ color: "var(--radar-primary)" }}>
                  {url}
                </a>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div style={{ fontSize: "11px", color: "var(--radar-subtle)" }}>
        {detail.localOnlyEquivalentNote}
      </div>
    </div>
  );
}
