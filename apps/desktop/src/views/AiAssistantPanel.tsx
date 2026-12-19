import { useState } from "react";
import { Button, Callout, StatusBadge } from "@philon-radar/ui";

export type AiActionKey =
  | "explain_risk"
  | "assess_project_impact"
  | "suggest_upgrade"
  | "review_breaking_changes"
  | "create_regression_checklist"
  | "draft_coding_prompt"
  | "draft_issue";

export interface GroundedAiDraft {
  action: AiActionKey;
  summary: string;
  evidenceIds: string[];
  uncertainties: string[];
  suggestedChanges: string[];
  regressionChecks: string[];
  sources: string[];
  missingEvidenceNotes: string[];
  evidenceFingerprint: string;
}

export interface AiAssistantPanelProps {
  currentFingerprint: string;
  previewDestination: string;
  previewPayloadJson: string;
  onRunAction?: ((action: AiActionKey) => Promise<GroundedAiDraft>) | undefined;
  onCancel?: (() => void) | undefined;
}

const ACTION_OPTIONS: readonly { key: AiActionKey; label: string }[] = [
  { key: "explain_risk", label: "Explain risk" },
  { key: "assess_project_impact", label: "Assess project impact" },
  { key: "suggest_upgrade", label: "Suggest upgrade" },
  { key: "review_breaking_changes", label: "Review breaking changes" },
  { key: "create_regression_checklist", label: "Create regression checklist" },
  { key: "draft_coding_prompt", label: "Draft coding prompt" },
  { key: "draft_issue", label: "Draft issue" },
];

export function AiAssistantPanel({
  currentFingerprint,
  previewDestination,
  previewPayloadJson,
  onRunAction,
  onCancel,
}: AiAssistantPanelProps) {
  const [selectedAction, setSelectedAction] = useState<AiActionKey>("explain_risk");
  const [previewVisible, setPreviewVisible] = useState(false);
  const [running, setRunning] = useState(false);
  const [draft, setDraft] = useState<GroundedAiDraft | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [copiedNotice, setCopiedNotice] = useState<string | null>(null);

  const isStale = draft !== null && draft.evidenceFingerprint !== currentFingerprint;

  const handleRun = async () => {
    if (!onRunAction) {
      setErrorMsg("Configure and enable an optional AI provider in Settings before sending.");
      return;
    }
    setRunning(true);
    setErrorMsg(null);
    setCopiedNotice(null);
    try {
      const result = await onRunAction(selectedAction);
      setDraft(result);
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : "AI provider request failed.");
    } finally {
      setRunning(false);
    }
  };

  const handleCopy = async () => {
    if (!draft) return;
    const text = [
      `Action: ${draft.action}`,
      `Summary: ${draft.summary}`,
      `Evidence IDs: ${draft.evidenceIds.join(", ")}`,
      draft.suggestedChanges.length > 0 ? `Suggested changes:\n- ${draft.suggestedChanges.join("\n- ")}` : "",
      draft.missingEvidenceNotes.length > 0 ? `Missing evidence:\n- ${draft.missingEvidenceNotes.join("\n- ")}` : "",
    ]
      .filter(Boolean)
      .join("\n\n");
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Clipboard may be unavailable in headless tests.
    }
    setCopiedNotice("Local draft copied. Nothing was sent or published externally.");
  };

  return (
    <section
      aria-label="Optional grounded AI assistant"
      style={{
        padding: "14px",
        border: "1px solid var(--radar-border)",
        borderRadius: "var(--radar-radius-panel)",
        display: "flex",
        flexDirection: "column",
        gap: "10px",
        fontSize: "12px",
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
        <strong>Optional AI assistant (local drafts only)</strong>
        <StatusBadge tone="unknown">Read-only · Hypothesis</StatusBadge>
      </div>
      <div style={{ color: "var(--radar-subtle)" }}>
        Scanner findings remain authoritative. Review the redacted destination and payload before sending.
      </div>
      <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", alignItems: "center" }}>
        <select
          aria-label="AI action"
          className="radar-select"
          value={selectedAction}
          onChange={(e) => setSelectedAction(e.target.value as AiActionKey)}
        >
          {ACTION_OPTIONS.map((opt) => (
            <option key={opt.key} value={opt.key}>
              {opt.label}
            </option>
          ))}
        </select>
        <Button variant="secondary" onClick={() => setPreviewVisible((v) => !v)}>
          {previewVisible ? "Hide preview" : "Preview payload"}
        </Button>
        {!running ? (
          <Button variant="primary" onClick={() => void handleRun()}>
            Send request
          </Button>
        ) : (
          <Button
            variant="secondary"
            onClick={() => {
              onCancel?.();
              setRunning(false);
            }}
          >
            Cancel
          </Button>
        )}
      </div>

      {previewVisible && (
        <div
          style={{
            background: "var(--radar-surface-subtle)",
            border: "1px solid var(--radar-border)",
            borderRadius: "var(--radar-radius-control)",
            padding: "10px",
            fontFamily: "var(--radar-font-mono)",
            fontSize: "11px",
            whiteSpace: "pre-wrap",
            wordBreak: "break-word",
          }}
        >
          <div style={{ marginBottom: "6px", fontFamily: "var(--radar-font-sans)" }}>
            <strong>Destination:</strong> {previewDestination}
          </div>
          {previewPayloadJson}
        </div>
      )}

      {errorMsg && <Callout tone="warning" title="AI request unavailable" description={errorMsg} />}

      {draft && (
        <div
          style={{
            borderTop: "1px solid var(--radar-border)",
            paddingTop: "10px",
            display: "flex",
            flexDirection: "column",
            gap: "6px",
          }}
        >
          {isStale && (
            <Callout
              tone="warning"
              title="Draft may be stale"
              description="Selected evidence changed since this draft was generated. Re-run to ground on the current snapshot."
            />
          )}
          <div>
            <strong>Summary (hypothesis):</strong> {draft.summary}
          </div>
          <div>
            <strong>Evidence IDs:</strong> {draft.evidenceIds.join(", ") || "None"}
          </div>
          {draft.missingEvidenceNotes.length > 0 && (
            <div style={{ color: "var(--radar-subtle)" }}>
              <strong>Missing evidence:</strong> {draft.missingEvidenceNotes.join(" · ")}
            </div>
          )}
          {copiedNotice && <div style={{ color: "var(--radar-accent)" }}>{copiedNotice}</div>}
          <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
            <Button variant="secondary" onClick={() => void handleCopy()}>
              Copy draft
            </Button>
            <Button variant="secondary" onClick={() => void handleRun()}>
              Retry
            </Button>
            <Button variant="ghost" onClick={() => setDraft(null)}>
              Clear draft
            </Button>
          </div>
        </div>
      )}
    </section>
  );
}
