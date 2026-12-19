import { useState } from "react";
import { Button, Callout, StatusBadge } from "@philon-radar/ui";

export interface LocalReviewDecisionItem {
  decisionId: string;
  workspace: string;
  canonicalPackage: string;
  packageVersion: string;
  advisoryId: string;
  status: "accepted_risk" | "mitigated" | "deferred" | "not_applicable_note";
  reason: string;
  owner: string;
  expiresAt: string;
  revokedAt: string | null;
}

export interface ReviewDecisionPanelProps {
  workspace: string;
  canonicalPackage: string;
  packageVersion: string;
  advisoryId: string;
  decisions: readonly LocalReviewDecisionItem[];
  onSave: (item: Omit<LocalReviewDecisionItem, "decisionId" | "revokedAt">) => void;
  onRevoke: (decisionId: string) => void;
  onRenew: (decisionId: string, newExpiresAt: string) => void;
}

/**
 * Local-only risk review decision panel.
 * Keeps human policy decisions strictly separate from technical evidence status
 * and displays the exact effective scope BEFORE saving.
 */
export function ReviewDecisionPanel({
  workspace,
  canonicalPackage,
  packageVersion,
  advisoryId,
  decisions,
  onSave,
  onRevoke,
  onRenew,
}: ReviewDecisionPanelProps) {
  const [status, setStatus] = useState<LocalReviewDecisionItem["status"]>("accepted_risk");
  const [reason, setReason] = useState("");
  const [owner, setOwner] = useState("");
  const [expiresAt, setExpiresAt] = useState("2027-01-31");
  const [showSuppressed, setShowSuppressed] = useState(true);

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!reason.trim() || !owner.trim()) return;
    onSave({
      workspace,
      canonicalPackage,
      packageVersion,
      advisoryId,
      status,
      reason: reason.trim(),
      owner: owner.trim(),
      expiresAt,
    });
    setReason("");
  };

  const visible = showSuppressed ? decisions : decisions.filter((d) => !d.revokedAt);

  return (
    <section
      aria-label="Local review decisions"
      style={{
        display: "flex",
        flexDirection: "column",
        gap: "12px",
        padding: "14px",
        border: "1px solid var(--radar-border)",
        borderRadius: "var(--radar-radius-panel)",
        background: "var(--radar-surface-subtle)",
        fontSize: "13px",
      }}
    >
      <div>
        <strong>Local risk review decision</strong>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          Review status stays separate from technical status. An accepted risk never marks a CVE resolved and is excluded from AI requests.
        </div>
      </div>

      <Callout
        title="Effective scope before save"
        description={`Workspace: ${workspace} · Package: ${canonicalPackage}@${packageVersion} · Advisory: ${advisoryId}. Unrelated workspaces, versions, or advisories are not muted.`}
      />

      <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <select
            aria-label="Decision status"
            className="radar-select"
            value={status}
            onChange={(e) => setStatus(e.target.value as LocalReviewDecisionItem["status"])}
          >
            <option value="accepted_risk">Accepted risk</option>
            <option value="mitigated">Mitigated locally</option>
            <option value="deferred">Deferred</option>
            <option value="not_applicable_note">Not applicable note</option>
          </select>
          <input
            aria-label="Decision owner"
            className="radar-input"
            placeholder="Owner name"
            value={owner}
            onChange={(e) => setOwner(e.target.value)}
            style={{ flex: "1 1 140px" }}
          />
          <input
            aria-label="Expiry date"
            type="date"
            className="radar-input"
            value={expiresAt}
            onChange={(e) => setExpiresAt(e.target.value)}
            style={{ flex: "0 0 160px" }}
          />
        </div>
        <input
          aria-label="Decision rationale"
          className="radar-input"
          placeholder="Reason for this scoped decision (local only)"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
        />
        <div>
          <Button type="submit" variant="secondary" disabled={!reason.trim() || !owner.trim()}>
            Save local decision
          </Button>
        </div>
      </form>

      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: "12px" }}>
        <strong>Saved decisions ({decisions.length})</strong>
        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={showSuppressed}
            onChange={(e) => setShowSuppressed(e.target.checked)}
          />
          Include revoked
        </label>
      </div>

      {visible.length > 0 && (
        <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
          {visible.map((d) => (
            <div
              key={d.decisionId}
              style={{
                padding: "10px",
                border: "1px solid var(--radar-border)",
                borderRadius: "6px",
                background: "var(--radar-surface)",
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                gap: "8px",
                flexWrap: "wrap",
              }}
            >
              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", gap: "6px", alignItems: "center", flexWrap: "wrap" }}>
                  <StatusBadge tone={d.revokedAt ? "unknown" : "warning"}>
                    {d.revokedAt ? "Revoked" : d.status.replace(/_/g, " ")}
                  </StatusBadge>
                  <span className="radar-mono" style={{ fontSize: "12px" }}>
                    {d.canonicalPackage}@{d.packageVersion} ({d.advisoryId})
                  </span>
                </div>
                <div style={{ fontSize: "12px", color: "var(--radar-subtle)", marginTop: "3px" }}>
                  {d.owner} · expires {d.expiresAt} · {d.reason}
                </div>
              </div>
              <div style={{ display: "flex", gap: "6px" }}>
                <Button variant="ghost" onClick={() => onRenew(d.decisionId, "2027-06-30")}>
                  Renew
                </Button>
                {!d.revokedAt && (
                  <Button variant="ghost" onClick={() => onRevoke(d.decisionId)}>
                    Revoke
                  </Button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
