import { ScanEvidence } from "./ScanProgress.js";
import { SecurityOverview } from "./SecurityOverview.js";
import type { Finding, ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import {
  AlertTriangleIcon,
  Button,
  Callout,
  CheckCircleIcon,
} from "@philon-radar/ui";

export interface OverviewViewProps {
  envelope: ProtocolEnvelope<ScanReport>;
  savedView: boolean;
  onRescan: () => void;
  onPick: (finding: Finding)=>void;
  onSeeAll: ()=>void;
  onInspectPackage: (name:string)=>void;
  rootExists?: boolean | undefined;
  scanning?: boolean | undefined;
  onRetryLookup?: (() => void) | undefined;
  onReviewFindings: () => void;
  onViewDependencies: () => void;
  onDrillDownUnresolved: () => void;
  onDrillDownExcluded: () => void;
}

export function OverviewView({
  envelope,
  savedView,
  onRescan,
  onPick,
  onSeeAll,
  onInspectPackage,
  rootExists = true,
  scanning = false,
  onRetryLookup,
  onReviewFindings,
  onViewDependencies,
  onDrillDownUnresolved,
  onDrillDownExcluded,
}: OverviewViewProps) {
  const { coverage, payload } = envelope;
  const affectedRouteCount = payload.counts.affectedRoutes;
  const zeroChecked = coverage.checkedCount === 0;
  const isIncomplete = !coverage.complete || zeroChecked;
  const freshnessLabels = coverage.sources
    .map((s) => `${s.sourceId}: ${s.freshness}`)
    .join(" · ");

  return (
    <div className="security-overview">
      <div className="v2-between v2-overview-head">
        <h1>Security overview</h1>
        <small>Last scan · {new Date(payload.scan.endedAt).toLocaleString()}</small>
      </div>

      <ScanEvidence key={`evidence-${envelope.scanId}`} envelope={envelope} saved={savedView} onRescan={onRescan} disabled={scanning||!rootExists} />

      {!rootExists && (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Project root folder is missing"
          description="Saved snapshot evidence remains readable. Relocate the folder from the project switcher before rescanning."
        />
      )}

      {envelope.issues.length > 0 && (
        <details open={envelope.issues.length <= 3}>
          <summary>Scan issues ({envelope.issues.length})</summary>
          <ul style={{ overflowWrap: "anywhere" }}>
            {envelope.issues.slice(0, 20).map((issue, index) => (
              <li key={index}>
                {issue.location && `${issue.location.file}${issue.location.line ? `:${issue.location.line}` : ""} · `}
                {issue.message}
              </li>
            ))}
          </ul>
          {envelope.issues.length > 20 && <p>Showing the first 20 issues.</p>}
        </details>
      )}

      {zeroChecked && payload.findings.length===0 && payload.occurrences.length>0 ? (
        <InventoryOverview report={payload} onInspect={onInspectPackage} onView={onViewDependencies}/>
      ) : <SecurityOverview key={envelope.scanId} envelope={envelope} onPick={onPick} onSeeAll={onSeeAll} onDependencies={onViewDependencies} />}
      {/* Never present zero findings with 0% coverage as a clean scan. */}
      {zeroChecked && affectedRouteCount === 0 ? (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Advisory data has not been checked"
          description={coverage.denominator === 0
            ? "Local inventory shows locked dependencies. Advisory lookup was not requested."
            : `0 of ${coverage.denominator} lookup key(s) were checked. Unchecked packages may still be affected.`}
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
          title={`${affectedRouteCount} affected path(s) require review`}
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
          description="This result covers only the versions checked against the selected advisory source."
          action={
            <Button variant="secondary" onClick={onViewDependencies}>
              View coverage
            </Button>
          }
        />
      )}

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


    </div>
  );
}


function InventoryOverview({report,onInspect,onView}:{
  report:ScanReport;onInspect:(name:string)=>void;onView:()=>void;
}) {
  const packages=report.occurrences.filter(o=>o.relativeLocator);
  const roots=new Set(report.occurrences.filter(o=>!o.relativeLocator).map(o=>o.id));
  const direct=new Set(report.edges.flatMap(e=>roots.has(e.parentId) && e.target.kind==="occurrence" ? [e.target.id] : []));
  const names=new Set(packages.map(o=>o.ecosystem+"/"+o.canonicalName));
  const versions=new Set(packages.flatMap(o=>o.version.kind==="exact" ? [o.ecosystem+"/"+o.canonicalName+"@"+o.version.value] : []));
  const preview=[...packages].sort((a,b)=>Number(direct.has(b.id))-Number(direct.has(a.id)) || a.canonicalName.localeCompare(b.canonicalName));
  return <>
    <div className="v2-panel metrics">
      <button onClick={onView}>Dependencies<strong>{packages.length}</strong></button>
      <div>Unique packages<strong>{names.size}</strong></div>
      <div>Exact versions<strong>{versions.size}</strong></div>
      <div>Direct dependencies<strong>{direct.size}</strong></div>
    </div>
    <section className="v2-panel">
      <div className="v2-between">
        <h2>Project inventory</h2>
        <button className="v2-link" onClick={onView}>View dependencies →</button>
      </div>
      <div className="v2-table-wrap">
        <table className="v2-table">
          <thead><tr><th>Package</th><th>Version</th><th>Ecosystem</th><th>Source</th></tr></thead>
          <tbody>{preview.slice(0,8).map(o=><tr key={o.id}>
            <td><button className="v2-link" onClick={()=>onInspect(o.canonicalName)}>{o.canonicalName}</button></td>
            <td>{o.version.kind==="exact"?o.version.value:"Unresolved"}</td>
            <td>{o.ecosystem}</td><td>{o.sourceClassification.replaceAll("_"," ")}</td>
          </tr>)}</tbody>
        </table>
      </div>
    </section>
  </>;
}
