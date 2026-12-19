import { Sbom } from "./Sbom.js";
import { useMemo, useState } from "react";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { Button, Callout } from "@philon-radar/ui";

export interface ReportsViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
}

function redactPreview(input: string): string {
  return input
    .split(/\s+/)
    .map((tok) => {
      if (
        tok.startsWith("/Users/") ||
        tok.startsWith("/home/") ||
        tok.startsWith("C:\\") ||
        tok.startsWith("sk-") ||
        tok.startsWith("ghp_") ||
        tok.startsWith("AIza") ||
        tok.startsWith("AKIA")
      ) {
        return "[REDACTED]";
      }
      return tok;
    })
    .join(" ");
}

function escapeMd(input: string): string {
  return redactPreview(input)
    .replace(/[\r\n]+/g, " ")
    .replace(/\|/g, "\\|")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/`/g, "\\`");
}

export function ReportsView({ envelope }: ReportsViewProps) {
  const [format, setFormat] = useState<"markdown" | "json">("markdown");
  const [includeRelPaths, setIncludeRelPaths] = useState(false);
  const [copiedNotice, setCopiedNotice] = useState<string | null>(null);

  const preview = useMemo(() => {
    const omissions = [
      "Raw lockfile contents, absolute host paths, private credentials, and raw advisory payloads are excluded by default.",
      ...(includeRelPaths ? [] : ["Relative file paths inside the repository are omitted (opt-in disabled)."]),
    ];
    const findings = envelope.payload.findings.map((f) => ({
      advisoryId: redactPreview(f.advisoryId),
      packageName: redactPreview(f.canonicalPackage),
      versions: f.affectedVersions.map(redactPreview),
      technicalStatus: f.evidenceState,
      pathCount: f.affectedPaths.length + f.unknownPaths.length,
      directParents: Array.from(new Set([...f.affectedPaths, ...f.unknownPaths].map((p) => redactPreview(p.directParent)))),
    }));

    if (format === "json") {
      return JSON.stringify(
        {
          schemaVersion: envelope.schemaVersion,
          methodology: "Deterministic local-first lockfile analysis. Technical status is separate from severity and review decisions.",
          selectedScope: redactPreview(envelope.coverage.scopeDescription),
          isSample: envelope.payload.scan.isSample,
          coverageComplete: envelope.coverage.complete,
          checkedCount: envelope.coverage.checkedCount,
          denominator: envelope.coverage.denominator,
          findings,
          omissions,
        },
        null,
        2,
      );
    }

    const lines = [
      "# Dependency Radar Report",
      "",
      ...(envelope.payload.scan.isSample
        ? ["> **Sample data notice:** Synthetic fixture output — not a real project scan.", ""]
        : []),
      `- **Schema version:** \`${escapeMd(envelope.schemaVersion)}\``,
      `- **Scope:** ${escapeMd(envelope.coverage.scopeDescription)}`,
      `- **Coverage:** ${envelope.coverage.checkedCount} of ${envelope.coverage.denominator} checked`,
      "",
      "## Findings",
      "",
      ...(findings.length === 0
        ? ["No finding rows in the selected scope."]
        : [
            "| Advisory | Package | Technical status | Paths | Direct parents |",
            "| --- | --- | --- | --- | --- |",
            ...findings.map(
              (f) =>
                `| ${escapeMd(f.advisoryId)} | ${escapeMd(f.packageName)} | ${escapeMd(f.technicalStatus)} | ${f.pathCount} | ${escapeMd(f.directParents.join(", "))} |`,
            ),
          ]),
      "",
      "## Omissions and privacy",
      "",
      ...omissions.map((o) => `- ${escapeMd(o)}`),
    ];
    return lines.join("\n");
  }, [envelope, format, includeRelPaths]);

  return (
    <div style={{ maxWidth: "900px", display: "flex", flexDirection: "column", gap: "14px" }}>
      <div>
        <h1 className="demo-heading">Reports</h1>
        <p className="demo-subtitle" style={{ marginBottom: 0 }}>
          Preview default-redacted portable JSON and Markdown reports before saving outside the scanned project directory.
        </p>
      </div>

      <Sbom key={envelope.scanId} scan={envelope.payload} />
      <Callout
        title="Default-redacted output"
        description="Absolute host paths, API tokens, raw lockfiles, and raw upstream advisory payloads are stripped automatically."
      />

      <div style={{ display: "flex", gap: "12px", alignItems: "center", flexWrap: "wrap" }}>
        <div className="radar-theme-switch" role="group" aria-label="Export format">
          <button
            type="button"
            className="radar-theme-btn"
            style={{ padding: "4px 12px", fontSize: "12px" }}
            aria-pressed={format === "markdown"}
            onClick={() => setFormat("markdown")}
          >
            Markdown
          </button>
          <button
            type="button"
            className="radar-theme-btn"
            style={{ padding: "4px 12px", fontSize: "12px" }}
            aria-pressed={format === "json"}
            onClick={() => setFormat("json")}
          >
            JSON
          </button>
        </div>

        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px", cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={includeRelPaths}
            onChange={(e) => setIncludeRelPaths(e.target.checked)}
          />
          Include relative file paths (opt-in)
        </label>

        <Button
          variant="primary"
          onClick={() => {
            setCopiedNotice(`Preview ready (${format.toUpperCase()}, ${preview.length} bytes). Use CLI \`philon-radar export\` or desktop save dialog to write outside target.`);
          }}
        >
          Prepare export
        </Button>
      </div>

      {copiedNotice && (
        <div role="status" style={{ fontSize: "12px", color: "var(--radar-success)" }}>
          {copiedNotice}
        </div>
      )}

      <pre
        aria-label="Export preview"
        className="radar-mono"
        style={{
          margin: 0,
          padding: "14px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          background: "var(--radar-surface-subtle)",
          fontSize: "12px",
          lineHeight: "18px",
          overflowX: "auto",
          maxHeight: "380px",
          whiteSpace: "pre-wrap",
          wordBreak: "break-word",
        }}
      >
        {preview}
      </pre>
    </div>
  );
}
