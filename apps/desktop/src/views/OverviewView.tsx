import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import {
  AlertTriangleIcon,
  Button,
  Callout,
  CheckCircleIcon,
} from "@philon-radar/ui";

export interface OverviewViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
  title: string;
  subtitle: string;
  isSample: boolean;
  rootExists?: boolean | undefined;
  scanning?: boolean | undefined;
  controls?: React.ReactNode;
  walkthrough?: React.ReactNode;
  onRetryLookup?: (() => void) | undefined;
  onCancelScan?: (() => void) | undefined;
  onReviewFindings: () => void;
  onViewDependencies: () => void;
  onDrillDownUnresolved: () => void;
  onDrillDownExcluded: () => void;
}

export function OverviewView({
  envelope,
  title,
  subtitle,
  isSample,
  rootExists = true,
  scanning = false,
  controls,
  walkthrough,
  onRetryLookup,
  onCancelScan,
  onReviewFindings,
  onViewDependencies,
  onDrillDownUnresolved,
  onDrillDownExcluded,
}: OverviewViewProps) {
  const { coverage, payload } = envelope;
  const affectedRouteCount = payload.counts.affectedRoutes;
  const unknownRouteCount = payload.counts.unknownRoutes;
  const zeroChecked = coverage.checkedCount === 0;
  const isIncomplete = !coverage.complete || zeroChecked;
  const freshnessLabels = coverage.sources
    .map((s) => `${s.sourceId}: ${s.freshness}`)
    .join(" · ");

  return (
    <div style={{ maxWidth: "820px" }}>
      <h1 className="demo-heading">{title}</h1>
      <p className="demo-subtitle">{subtitle}</p>

      {controls && <div className="demo-toolbar-controls">{controls}</div>}

      {scanning && onCancelScan && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Scan in progress"
          description="You can switch views while this scan finishes, or cancel it without replacing the last good snapshot."
          action={
            <Button variant="secondary" onClick={onCancelScan}>
              Cancel scan
            </Button>
          }
        />
      )}

      {!rootExists && !isSample && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Project root folder is missing"
          description="Saved snapshot evidence remains readable. Relocate the folder from the project switcher before rescanning."
        />
      )}

      {/* Never present zero findings with 0% coverage as a clean scan. */}
      {zeroChecked && affectedRouteCount === 0 ? (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Advisory data has not been checked"
          description={`0 of ${coverage.denominator} lookup key(s) were checked. Zero matches with 0% coverage is not a clean scan.`}
          action={
            <Button variant="secondary" onClick={onViewDependencies}>
              View coverage
            </Button>
          }
        />
      ) : isIncomplete ? (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title={`${Math.max(1, coverage.failedCount + coverage.unresolvedCount)} lookup(s) could not be checked. Previous findings remain unverified.`}
          description={`${coverage.checkedCount} of ${coverage.denominator} lookup key(s) checked. Unchecked packages cannot clear prior risk.`}
          action={
            onRetryLookup ? (
              <Button variant="secondary" onClick={onRetryLookup}>
                Retry lookup
              </Button>
            ) : (
              <Button variant="secondary" onClick={onViewDependencies}>
                Inspect gaps
              </Button>
            )
          }
        />
      ) : affectedRouteCount > 0 ? (
        <Callout
          tone="critical"
          title={
            isSample
              ? `${affectedRouteCount} of 2 paths still uses an affected version`
              : `${affectedRouteCount} affected path(s) require review`
          }
          description="Inspect the remaining parent path in Findings or Dependencies."
          action={
            <Button variant="primary" onClick={onReviewFindings}>
              Review findings
            </Button>
          }
        />
      ) : (
        <Callout
          tone="success"
          icon={<CheckCircleIcon size={16} />}
          title="No matches in the checked packages"
          description="Resolved in this lockfile. Installed copies have not been checked."
          action={
            <Button variant="secondary" onClick={onViewDependencies}>
              View coverage
            </Button>
          }
        />
      )}

      <div className="demo-overview-grid">
        <div className="demo-stat">
          <div className="demo-stat-label">Advisory groups</div>
          <div className="demo-stat-value">
            {payload.counts.advisoryGroups === null ? "Unknown" : payload.counts.advisoryGroups}
          </div>
        </div>
        <div className="demo-stat">
          <div className="demo-stat-label">Affected paths</div>
          <div className="demo-stat-value">{affectedRouteCount}</div>
        </div>
        <div className="demo-stat">
          <div className="demo-stat-label">Unknown paths</div>
          <div className="demo-stat-value">{unknownRouteCount}</div>
        </div>
        <div className="demo-stat">
          <div className="demo-stat-label">Physical copies</div>
          <div className="demo-stat-value">{payload.counts.physicalOccurrences}</div>
        </div>
      </div>

      <section
        aria-label="Coverage and freshness"
        style={{
          padding: "14px 16px",
          border: "1px solid var(--radar-border)",
          borderRadius: "var(--radar-radius-panel)",
          background: "var(--radar-surface-subtle)",
          display: "flex",
          flexDirection: "column",
          gap: "10px",
        }}
      >
        <div style={{ display: "flex", justifyContent: "space-between", flexWrap: "wrap", gap: "8px", fontSize: "13px" }}>
          <span>
            <strong>Coverage:</strong> {coverage.checkedCount} of {coverage.denominator} checked
          </span>
          <span style={{ color: "var(--radar-subtle)" }}>
            <strong>Last scan:</strong> {payload.scan.endedAt}
          </span>
        </div>
        <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
          <strong>Source freshness:</strong>{" "}
          {freshnessLabels || "No advisory source queried in this scan"}
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <Button variant="secondary" onClick={onDrillDownUnresolved}>
            Unresolved ({coverage.unresolvedCount + coverage.failedCount})
          </Button>
          <Button variant="secondary" onClick={onDrillDownExcluded}>
            Excluded ({coverage.excludedCount})
          </Button>
          <Button variant="ghost" onClick={onReviewFindings}>
            Open findings
          </Button>
        </div>
      </section>

      {walkthrough}
    </div>
  );
}
