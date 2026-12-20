import { useMemo, useState } from "react";
import { AlertTriangleIcon, CheckCircleIcon } from "../icons/Icons.js";
import { Button, EmptyState, SearchInput, StatusBadge } from "../components/Primitives.js";

export interface FindingTableRow {
  id: string;
  packageName: string;
  version: string;
  advisoryId: string;
  aliases: readonly string[];
  workspace: string;
  workspaces?: readonly string[];
  reviews?: readonly {workspace:string;packageVersion:string;status:string;state:string}[];
  impact: "affected" | "unverified" | "clean_verified" | "not_requested" | "unknown";
  severityLabel: string;
  severityScore?: number | undefined;
  severityRank: number; // higher = more severe; -1 when unavailable
  pathCount: number;
  fixedVersion: string | null;
  scope: "Runtime" | "Dev / CI" | "Mixed" | "Optional" | "Peer" | "Unknown";
  forecast?: string|null;
  kevListed: boolean | null;
  kevStale?: boolean;
  coverageComplete: boolean;
  directParents: readonly string[];
  summary: string;
}

export interface FindingsTableProps {
  rows: readonly FindingTableRow[];
  selectedId: string | null;
  onSelect: (row: FindingTableRow) => void;
  onClearFilters?: (() => void) | undefined;
}

type SortKey = "package" | "impact" | "severity" | "paths" | "fix";

export function FindingsTable({
  rows,
  selectedId,
  onSelect,
}: FindingsTableProps) {
  const [query, setQuery] = useState("");
  const [workspaceFilter, setWorkspaceFilter] = useState("all");
  const [reviewFilter,setReviewFilter]=useState("all");
  const [envFilter, setEnvFilter] = useState<"all" | "Runtime" | "Dev / CI">("all");
  const [sevFilter, setSevFilter] = useState("all");
  const [fixFilter, setFixFilter] = useState<"all" | "fix_available" | "no_fix">("all");
  const [kevOnly, setKevOnly] = useState(false);
  const [coverageFilter, setCoverageFilter] = useState<"all" | "complete" | "unverified">("all");
  const [sortKey, setSortKey] = useState<SortKey>("severity");
  const [sortDesc, setSortDesc] = useState(true);

  const workspaces = useMemo(
    () => Array.from(new Set(rows.flatMap((r) => r.workspaces ?? [r.workspace]))).sort(),
    [rows],
  );

  const hasKev = rows.some(r=>r.kevListed != null);
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const out = rows.filter((r) => {
      if (workspaceFilter !== "all" && !(r.workspaces ?? [r.workspace]).includes(workspaceFilter)) return false;
      if (reviewFilter!=="all" && !r.reviews?.some(d=> (workspaceFilter==="all" || d.workspace===workspaceFilter) &&
        (d.state===reviewFilter || (d.state==="active" && d.status===reviewFilter)))) return false;
      if (envFilter !== "all" && r.scope !== envFilter && r.scope !== "Mixed") return false;
      if (sevFilter !== "all" && (r.severityLabel === "Unavailable" ? "unknown" : r.severityLabel.toLowerCase()) !== sevFilter) return false;
      if (fixFilter === "fix_available" && !r.fixedVersion) return false;
      if (fixFilter === "no_fix" && r.fixedVersion) return false;
      if (hasKev && kevOnly && !r.kevListed) return false;
      if (coverageFilter === "complete" && !r.coverageComplete) return false;
      if (coverageFilter === "unverified" && r.coverageComplete) return false;
      if (!q) return true;
      return (
        r.packageName.toLowerCase().includes(q) ||
        r.advisoryId.toLowerCase().includes(q) ||
        r.aliases.some((a) => a.toLowerCase().includes(q)) ||
        r.directParents.some((p) => p.toLowerCase().includes(q))
      );
    });

    const impactWeight = (i: FindingTableRow["impact"]) =>
      i === "affected" ? 3 : i === "unverified" ? 2 : i === "not_requested" ? 1 : 0;

    out.sort((a, b) => {
      let cmp = 0;
      if (sortKey === "package") cmp = a.packageName.localeCompare(b.packageName);
      else if (sortKey === "impact") cmp = impactWeight(a.impact) - impactWeight(b.impact);
      else if (sortKey === "severity") cmp = a.severityRank - b.severityRank;
      else if (sortKey === "paths") cmp = a.pathCount - b.pathCount;
      else if (sortKey === "fix") cmp = (a.fixedVersion ?? "").localeCompare(b.fixedVersion ?? "");
      return sortDesc ? -cmp : cmp;
    });
    return out;
  }, [rows, query, workspaceFilter, reviewFilter, envFilter, sevFilter, fixFilter, kevOnly, hasKev, coverageFilter, sortKey, sortDesc]);

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) setSortDesc((d) => !d);
    else {
      setSortKey(key);
      setSortDesc(key !== "package");
    }
  };

  const resetAll = () => {
    setQuery("");
    setWorkspaceFilter("all");
    setReviewFilter("all");
    setEnvFilter("all");
    setSevFilter("all");
    setFixFilter("all");
    setKevOnly(false);
    setCoverageFilter("all");
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "12px" }}>
      <div style={{ display: "flex", gap: "8px", flexWrap: "wrap", alignItems: "center" }}>
        <SearchInput
          aria-label="Filter findings by package, advisory or parent"
          placeholder="Filter package, advisory or parent"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <select
          aria-label="Filter by workspace"
          className="radar-select"
          value={workspaceFilter}
          onChange={(e) => setWorkspaceFilter(e.target.value)}
        >
          <option value="all">All workspaces</option>
          {workspaces.map((ws) => (
            <option key={ws} value={ws}>
              {ws}
            </option>
          ))}
        </select>
        <select
          aria-label="Filter by environment"
          className="radar-select"
          value={envFilter}
          onChange={(e) => setEnvFilter(e.target.value as "all" | "Runtime" | "Dev / CI")}
        >
          <option value="all">All environments</option>
          <option value="Runtime">Runtime</option>
          <option value="Dev / CI">Dev / CI</option>
        </select>
        <select
          aria-label="Filter by severity"
          className="radar-select"
          value={sevFilter}
          onChange={(e) => setSevFilter(e.target.value)}
        >
          <option value="all">All severities</option>
          <option value="critical">Critical</option>
          <option value="high">High</option>
          <option value="medium">Medium</option>
          <option value="low">Low</option>
          <option value="none">None</option>
          <option value="unknown">Unknown</option>
        </select>
        <select
          aria-label="Filter by fix status"
          className="radar-select"
          value={fixFilter}
          onChange={(e) => setFixFilter(e.target.value as "all" | "fix_available" | "no_fix")}
        >
          <option value="all">Any fix status</option>
          <option value="fix_available">Candidate available</option>
          <option value="no_fix">No single candidate</option>
        </select>
        <select className="radar-select" aria-label="Filter by review" value={reviewFilter} onChange={e=>setReviewFilter(e.target.value)}>
          <option value="all">All reviews</option>
          <option value="active">Active decisions</option>
          <option value="AcceptedRisk">Accepted risk</option>
          <option value="Mitigated">Mitigated</option>
          <option value="Deferred">Deferred</option>
          <option value="NotApplicableNote">Not applicable</option>
          <option value="expired">Expired</option>
          <option value="revoked">Revoked</option>
        </select>
        <select
          aria-label="Filter by coverage"
          className="radar-select"
          value={coverageFilter}
          onChange={(e) => setCoverageFilter(e.target.value as "all" | "complete" | "unverified")}
        >
          <option value="all">All coverage</option>
          <option value="complete">Complete</option>
          <option value="unverified">Unverified</option>
        </select>
        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px", cursor: "pointer" }}>
          <input
            type="checkbox"
            disabled={!hasKev}
            checked={hasKev && kevOnly}
            onChange={(e) => setKevOnly(e.target.checked)}
          />
          KEV only{!hasKev && " (load catalog in Project)"}
        </label>
      </div>

      {filtered.length === 0 ? (
        <EmptyState
          title="No matching findings"
          description="Adjust filters or verify coverage in Dependencies."
          action={
            <Button variant="secondary" onClick={resetAll}>
              Clear filters
            </Button>
          }
        />
      ) : (
        <div
          style={{
            border: "1px solid var(--radar-border)",
            borderRadius: "var(--radar-radius-panel)",
            overflowX: "auto",
          }}
        >
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: "13px" }}>
            <thead>
              <tr style={{ background: "var(--radar-surface-subtle)", borderBottom: "1px solid var(--radar-border)", textAlign: "left" }}>
                <th style={{ padding: "8px 10px" }}>
                  <button type="button" className="radar-btn radar-btn-ghost" style={{ minHeight: "26px", padding: "0 4px", fontWeight: 600 }} onClick={() => toggleSort("package")}>
                    Package {sortKey === "package" ? (sortDesc ? "▾" : "▴") : ""}
                  </button>
                </th>
                <th style={{ padding: "8px 10px" }}>
                  <button type="button" className="radar-btn radar-btn-ghost" style={{ minHeight: "26px", padding: "0 4px", fontWeight: 600 }} onClick={() => toggleSort("impact")}>
                    Impact {sortKey === "impact" ? (sortDesc ? "▾" : "▴") : ""}
                  </button>
                </th>
                <th style={{ padding: "8px 10px" }}>
                  <button type="button" className="radar-btn radar-btn-ghost" style={{ minHeight: "26px", padding: "0 4px", fontWeight: 600 }} onClick={() => toggleSort("severity")}>
                    Severity {sortKey === "severity" ? (sortDesc ? "▾" : "▴") : ""}
                  </button>
                </th>
                <th style={{ padding: "8px 10px" }}>
                  <button type="button" className="radar-btn radar-btn-ghost" style={{ minHeight: "26px", padding: "0 4px", fontWeight: 600 }} onClick={() => toggleSort("paths")}>
                    Paths {sortKey === "paths" ? (sortDesc ? "▾" : "▴") : ""}
                  </button>
                </th>
                <th style={{ padding: "8px 10px" }}>
                  <button type="button" className="radar-btn radar-btn-ghost" style={{ minHeight: "26px", padding: "0 4px", fontWeight: 600 }} onClick={() => toggleSort("fix")}>
                    Candidate {sortKey === "fix" ? (sortDesc ? "▾" : "▴") : ""}
                  </button>
                </th>
                <th style={{ padding: "8px 10px", fontSize: "12px", color: "var(--radar-subtle)" }}>Scope</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((row) => {
                const selected = selectedId === row.id;
                return (
                  <tr
                    key={row.id}
                    aria-selected={selected}
                    onClick={() => onSelect(row)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        onSelect(row);
                      }
                    }}
                    tabIndex={0}
                    style={{
                      cursor: "pointer",
                      background: selected ? "var(--radar-selected)" : "transparent",
                      borderBottom: "1px solid var(--radar-border)",
                    }}
                  >
                    <td style={{ padding: "9px 10px" }}>
                      <div className="radar-mono" style={{ fontWeight: selected ? 600 : 500 }}>
                        {row.packageName}@{row.version}
                      </div>
                      <div className="radar-mono" style={{ fontSize: "11px", color: "var(--radar-subtle)" }}>
                        {[...new Set([row.advisoryId,...row.aliases.filter(id=>id.startsWith("CVE-"))])].join(" · ")}
                        {row.directParents.length > 0 ? ` · via ${row.directParents.join(", ")}` : ""}
                      </div>
                      {row.reviews?.filter(d=>workspaceFilter==="all" || d.workspace===workspaceFilter).map((d,i)=>
                        <div key={i}><small>{d.workspace} · {d.packageVersion} · {d.status.replace(/([a-z])([A-Z])/g,"$1 $2")} · {d.state}</small></div>)}
                    </td>
                    <td style={{ padding: "9px 10px", whiteSpace: "nowrap" }}>
                      {row.impact === "affected" ? (
                        <StatusBadge tone="critical">Affected</StatusBadge>
                      ) : row.impact === "unverified" ? (
                        <StatusBadge tone="warning" icon={<AlertTriangleIcon size={12} />}>
                          Unverified
                        </StatusBadge>
                      ) : row.impact === "clean_verified" ? (
                        <StatusBadge tone="success" icon={<CheckCircleIcon size={12} />}>
                          No match
                        </StatusBadge>
                      ) : (
                        <StatusBadge tone="unknown">Not checked</StatusBadge>
                      )}
                    </td>
                    <td style={{ padding: "9px 10px", whiteSpace: "nowrap" }}>
                      <span>{row.severityLabel}{row.severityScore !== undefined && ` · ${row.severityScore.toFixed(1)}`}</span>
                      {row.forecast && <div><small>EPSS · {row.forecast}</small></div>}
                      {row.kevListed && (
                        <span style={{ marginLeft: "6px" }}>
                          <StatusBadge tone="critical">KEV{row.kevStale && " (stale)"}</StatusBadge>
                        </span>
                      )}
                    </td>
                    <td className="radar-mono" style={{ padding: "9px 10px" }}>
                      {row.pathCount}
                    </td>
                    <td className="radar-mono" style={{ padding: "9px 10px", whiteSpace: "nowrap" }}>
                      {row.fixedVersion ?? "Unverified"}
                    </td>
                    <td style={{ padding: "9px 10px", whiteSpace: "nowrap", color: "var(--radar-subtle)" }}>
                      {row.scope}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
