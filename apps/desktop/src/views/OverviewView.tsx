import { ProjectPatchPrompt } from "./DependencyActions.js";
import { useRef } from "react";
import { lookupCounts } from "./evidence.js";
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
  onManageFeeds: () => void;
  onPick: (finding: Finding)=>void;
  onSeeAll: ()=>void;
  onInspectPackage: (name:string)=>void;
  rootExists?: boolean | undefined;
  scanning?: boolean | undefined;
  onRetryLookup?: (() => void) | undefined;
  onReviewFindings: () => void;
  onViewDependencies: () => void;
  gapFilter: "all" | "unresolved" | "excluded";
  setGapFilter: (filter: "all" | "unresolved" | "excluded") => void;
}

export function OverviewView({
  envelope,
  savedView,
  onRescan,
  onManageFeeds,
  onPick,
  onSeeAll,
  onInspectPackage,
  rootExists = true,
  scanning = false,
  onRetryLookup,
  onReviewFindings,
  onViewDependencies,
  gapFilter,
  setGapFilter,
}: OverviewViewProps) {
  const { coverage, payload } = envelope;
  const affected = payload.findings.some(f=>f.evidenceState==="affected");
  const affectedRouteCount = payload.counts.affectedRoutes;
  const gaps = useRef<HTMLElement>(null);
  const approval = useRef<HTMLDivElement>(null);
  const {pending, total, unresolved} = lookupCounts(coverage);
  const gapItems = gapFilter === "all" ? [] : coverage.entries.filter(e =>
    gapFilter === "excluded" ? e.status === "excluded" : ["unresolved","failed","stale","unsupported","not_requested"].includes(e.status));
  const gapIssues = gapFilter === "unresolved" ? envelope.issues.filter(i=>i.level==="error") : [];
  const inventory = payload.scan.mode==="local_only";
  const offline = payload.scan.mode==="offline_index";
  const unresolvedTotal = coverage.unresolvedCount + coverage.failedCount + coverage.unsupportedCount
    + coverage.entries.filter(e=>e.status==="not_requested").length;
  const feedActions = new Map<string,string>();
  if(offline)for(const entry of gapItems){
    const freshness=coverage.sources.find(s=>s.sourceId==="offline-osv/"+entry.ecosystem || s.sourceId==="offline-osv")?.freshness;
    if(entry.status==="stale" || freshness==="stale")feedActions.set(entry.ecosystem,"Refresh");
    else if(freshness==="unavailable")feedActions.set(entry.ecosystem,"Import");
  }
  const openGaps = () => {
    setGapFilter(unresolvedTotal ? "unresolved" : coverage.excludedCount ? "excluded" : "all");
    gaps.current?.focus();
    gaps.current?.scrollIntoView?.({block:"start"});
  };
  const zeroChecked = coverage.checkedCount === 0;
  const isIncomplete = !coverage.complete || zeroChecked;
  const freshnessLabels = coverage.sources
    .map((s) => s.sourceId.startsWith("offline-osv/") ? `${s.displayName} · ${s.freshness}` : `${s.sourceId}: ${s.freshness}`)
    .join(" · ");

  return (
    <div className="security-overview">
      <div className="v2-between v2-overview-head">
        <h1>Security overview</h1>
        {!scanning && <ProjectPatchPrompt key={envelope.scanId} scan={envelope}/>}
        <small>Last scan · {new Date(payload.scan.endedAt).toLocaleString()}</small>
      </div>

      <ScanEvidence key={`evidence-${envelope.scanId}`} envelope={envelope} saved={savedView} onRescan={onRescan} disabled={scanning||!rootExists} approvalRef={approval}/>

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
      ) : <SecurityOverview key={envelope.scanId} envelope={envelope} onPick={onPick} onSeeAll={onSeeAll} onDependencies={onViewDependencies} onGaps={openGaps} />}
      {/* Never present zero findings with 0% coverage as a clean scan. */}
      {zeroChecked && !affected ? (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Advisory data has not been checked"
          description={total === 0
            ? payload.scan.mode==="local_only"
              ? "This is an inventory snapshot. Choose Rescan to review the project and run a vulnerability check."
              : "No eligible public versions found. Review the lockfile, unresolved versions and excluded package origins."
            : `0 of ${total} lookup key(s) were checked. Unchecked packages may still be affected.`}
          action={
            <Button variant="secondary" onClick={openGaps}>
              View coverage
            </Button>
          }
        />
      ) : isIncomplete ? (
        <Callout
          tone="warning"
          icon={<AlertTriangleIcon size={16} />}
          title="Some dependencies still need review"
          description={`${coverage.checkedCount} of ${total} lookup keys checked · ${coverage.failedCount} failed · ${pending} pending · ${unresolved} inventory gaps · ${coverage.excludedCount} excluded. Unchecked packages cannot clear prior risk.`}
          action={
            onRetryLookup ? (
              <Button variant="secondary" onClick={onRetryLookup}>
                Retry lookup
              </Button>
            ) : (
              <Button variant="secondary" onClick={openGaps}>
                Inspect gaps
              </Button>
            )
          }
        />
      ) : affected || affectedRouteCount > 0 ? (
        <Callout
          tone="critical"
          title={affectedRouteCount ? `${affectedRouteCount} affected path(s) require review` : "Affected packages found without route details"}
          description={affectedRouteCount ? "Inspect the remaining parent path in Findings or Dependencies." : "Review the affected versions in Findings."}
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
            <Button variant="secondary" onClick={openGaps}>
              View coverage
            </Button>
          }
        />
      )}

      <section
        ref={gaps}
        tabIndex={-1}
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
            <strong>Coverage:</strong> {coverage.checkedCount} of {total} checked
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
          <Button variant="secondary" aria-expanded={gapFilter==="unresolved"} onClick={()=>setGapFilter(gapFilter==="unresolved"?"all":"unresolved")}>
            {inventory && coverage.entries.length?"Not checked":"Unresolved"} ({unresolvedTotal})
          </Button>
          <Button variant="secondary" aria-expanded={gapFilter==="excluded"} onClick={()=>setGapFilter(gapFilter==="excluded"?"all":"excluded")}>
            Excluded ({coverage.excludedCount})
          </Button>
          <Button variant="ghost" onClick={onReviewFindings}>
            Open findings
          </Button>
          <Button variant="ghost" onClick={onViewDependencies}>Inspect dependencies</Button>
        </div>
        {gapFilter==="unresolved" && <>
          {feedActions.size>0 && <div className="v2-between">
            <span>{[...feedActions].map(([eco,action])=>`${action} the ${eco} feed.`).join(" ")} Return to Overview and rescan.</span>
            <Button onClick={onManageFeeds}>Manage feeds</Button>
          </div>}
          {pending>0 && payload.scan.mode==="authorized_online" && <div className="v2-between">
            <span>Review the pending versions before approving an OSV request.</span>
            <Button onClick={()=>approval.current?.focus()}>Go to OSV approval</Button>
          </div>}
          {gapItems.some(e=>e.retryable) && <div className="v2-between">
            <span>Retry the scan to check versions with a temporary lookup failure.</span>
            <Button disabled={scanning||!rootExists} onClick={onRescan}>Retry scan</Button>
          </div>}
          {inventory && <Button disabled={scanning||!rootExists} onClick={onRescan}>Choose an advisory source</Button>}
          {(unresolved>0 || coverage.unsupportedCount>0) && <small>Inspect the dependency files and unresolved versions, then rescan after correcting the inputs.</small>}
        </>}
        {gapFilter !== "all" && <div className="coverage-gaps">
          {gapIssues.map((issue,i)=><p key={i}>{issue.location?.file} · {issue.message}</p>)}
          {gapItems.map((entry,i)=><p key={i}><code>{entry.queryKey}</code> · {entry.reason || entry.status}{entry.lastKnownEvidence && " · Previous evidence only: "+entry.lastKnownEvidence}</p>)}
          {!gapItems.length && !gapIssues.length && <p>No additional details in this snapshot.</p>}
        </div>}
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
