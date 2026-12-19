import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  AppInfo,
  ComparisonReport,
  ProtocolEnvelope,
  ScanReport,
} from "@philon-radar/contracts";
import {
  AlertTriangleIcon,
  AppShell,
  Button,
  Callout,
  CheckCircleIcon,
  CompareIcon,
  ComponentGallery,
  DependenciesIcon,
  DependencyTree,
  EmptyState,
  FindingsIcon,
  FindingsTable,
  InfoIcon,
  OverviewIcon,
  PackageIcon,
  ReportsIcon,
  RiskInspector,
  SearchInput,
  SettingsIcon,
  StatusBadge,
  UpgradeIcon,
  WhyInstalledGraph,
  type FindingTableRow,
  type NavItem,
  type RiskInspectorDetail,
  type ThemeMode,
} from "@philon-radar/ui";
import {
  tauriBridge,
  type DemoCaseId,
  type DesktopBridge,
  type ProjectListItem,
  type ScanModeKey,
} from "./bridge.js";
import { ProjectsHome } from "./views/ProjectsHome.js";
import { OverviewView } from "./views/OverviewView.js";
import { UpgradePlanView } from "./views/UpgradePlanView.js";
import {
  ReviewDecisionPanel,
  type LocalReviewDecisionItem,
} from "./views/ReviewDecisionPanel.js";
import { ReportsView } from "./views/ReportsView.js";
import { buildTreeNodesFromScanEnvelope } from "./tree-adapter.js";
import { buildWhyInstalledFromEnvelope } from "./graph-adapter.js";
import {
  buildDemoTreeRows,
  CASE_LABELS,
  findPrimaryAdvisoryLabel,
  findRetryableLookupKey,
  type DemoTreeRow,
} from "./demo-model.js";
import "./styles/demo.css";

type NavViewId =
  | "overview"
  | "dependencies"
  | "findings"
  | "upgrade"
  | "compare"
  | "reports"
  | "settings"
  | "credits";

const DEMO_CASES: readonly DemoCaseId[] = ["A", "B", "C", "D"];

export interface AppProps {
  bridge?: DesktopBridge;
}

function parseInitialDevFlag(name: string): string | null {
  if (!import.meta.env.DEV || typeof window === "undefined") return null;
  return new URLSearchParams(window.location.search).get(name);
}

function parseCaseParam(value: string | null, fallback: DemoCaseId): DemoCaseId {
  if (value === "A" || value === "B" || value === "C" || value === "D") return value;
  return fallback;
}

export function App({ bridge = tauriBridge }: AppProps) {
  const showGallery = parseInitialDevFlag("gallery") === "1";

  const [info, setInfo] = useState<AppInfo | null>(null);
  const [infoError, setInfoError] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const param = parseInitialDevFlag("theme");
    if (param === "light" || param === "dark" || param === "system") return param;
    return "system";
  });

  const [sampleOpen, setSampleOpen] = useState<boolean>(
    () => parseInitialDevFlag("sample") === "1",
  );
  const [recentProjects, setRecentProjects] = useState<ProjectListItem[]>([]);
  const [activeProjectKey, setActiveProjectKey] = useState<string | null>(null);
  const [activeProjectName, setActiveProjectName] = useState<string | null>(null);
  const [activeRootExists, setActiveRootExists] = useState<boolean>(true);
  const [scanMode, setScanMode] = useState<ScanModeKey>("local_only");
  const [scanning, setScanning] = useState<boolean>(false);
  const [activeJobId, setActiveJobId] = useState<string | null>(null);
  const [projectError, setProjectError] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<"all" | "unresolved" | "excluded">("all");
  const [selectedTreePathId, setSelectedTreePathId] = useState<string | null>(null);
  const [explorerMode, setExplorerMode] = useState<"list" | "tree">(
    () => (parseInitialDevFlag("mode") === "tree" ? "tree" : "list"),
  );
  const [whyTargetOccId, setWhyTargetOccId] = useState<string | null>(
    () => parseInitialDevFlag("why"),
  );
  const [whyMaxPaths, setWhyMaxPaths] = useState<number>(6);
  const [selectedFindingId, setSelectedFindingId] = useState<string | null>(null);
  const [localDecisions, setLocalDecisions] = useState<LocalReviewDecisionItem[]>([]);
  const requestGenRef = useRef<number>(0);

  const hasOpenProject = sampleOpen || activeProjectKey !== null;
  const [activeNav, setActiveNav] = useState<NavViewId>(() => {
    const view = parseInitialDevFlag("view");
    if (
      view === "overview" ||
      view === "dependencies" ||
      view === "findings" ||
      view === "upgrade" ||
      view === "compare" ||
      view === "reports" ||
      view === "settings" ||
      view === "credits"
    ) {
      return view;
    }
    return "overview";
  });
  const [inspectorOpen, setInspectorOpen] = useState<boolean>(true);

  const [activeCase, setActiveCase] = useState<DemoCaseId>(() =>
    parseCaseParam(parseInitialDevFlag("case"), "B"),
  );
  const [compareFrom, setCompareFrom] = useState<DemoCaseId>(() =>
    parseCaseParam(parseInitialDevFlag("from"), "A"),
  );
  const [compareTo, setCompareTo] = useState<DemoCaseId>(() =>
    parseCaseParam(parseInitialDevFlag("to"), "B"),
  );

  const [scanEnvelope, setScanEnvelope] = useState<ProtocolEnvelope<ScanReport> | null>(null);
  const [baselineEnvelope, setBaselineEnvelope] = useState<ProtocolEnvelope<ScanReport> | null>(
    null,
  );
  const [compareEnvelope, setCompareEnvelope] = useState<ProtocolEnvelope<ComparisonReport> | null>(
    null,
  );
  const [loadError, setLoadError] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [announcement, setAnnouncement] = useState<string>("");

  const [searchQuery, setSearchQuery] = useState<string>("");
  const [scopeFilter, setScopeFilter] = useState<"all" | "Runtime" | "Dev / CI">("all");
  // Retain selection by stable route identity across A/B/C/D and view switches.
  const [selectedRowKey, setSelectedRowKey] = useState<string>("path:report-builder:lodash");
  const [walkthroughOpen, setWalkthroughOpen] = useState<boolean>(true);

  const searchRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    let mounted = true;
    bridge
      .getAppInfo()
      .then((res) => {
        if (mounted) {
          setInfo(res);
          setInfoError(null);
        }
      })
      .catch((err: unknown) => {
        if (mounted) {
          setInfoError(
            err instanceof Error
              ? err.message
              : "Failed to read application version from Rust backend.",
          );
        }
      });
    return () => {
      mounted = false;
    };
  }, [bridge]);

  const loadSampleData = useCallback(
    async (
      targetCase: DemoCaseId,
      fromCase: DemoCaseId,
      toCase: DemoCaseId,
      retryKey?: string,
    ) => {
      setLoading(true);
      setLoadError(null);
      try {
        const [scanRes, baseRes, cmpRes] = await Promise.all([
          bridge.demoScan(targetCase, retryKey),
          bridge.demoScan(fromCase),
          bridge.demoCompare(fromCase, toCase),
        ]);
        setScanEnvelope(scanRes);
        setBaselineEnvelope(baseRes);
        setCompareEnvelope(cmpRes);
        if (retryKey) {
          const stillFailed = findRetryableLookupKey(scanRes);
          setAnnouncement(
            stillFailed
              ? `Retried ${retryKey}. Lookup still timed out; finding remains unverified.`
              : `Retried ${retryKey}. Lookup completed.`,
          );
        } else {
          setAnnouncement(
            `Loaded sample snapshot ${targetCase}. ${
              scanRes.coverage.complete
                ? "Coverage complete."
                : "Coverage incomplete; previous finding remains unverified."
            }`,
          );
        }
      } catch (err: unknown) {
        setLoadError(err instanceof Error ? err.message : "Failed to load offline sample data.");
      } finally {
        setLoading(false);
      }
    },
    [bridge],
  );

  const refreshProjects = useCallback(async () => {
    if (!bridge.listProjects) return;
    try {
      const items = await bridge.listProjects();
      setRecentProjects(items);
    } catch {
      // Keep UI usable offline if project history cannot be queried yet.
    }
  }, [bridge]);

  useEffect(() => {
    void refreshProjects();
  }, [refreshProjects]);

  useEffect(() => {
    if (!sampleOpen || showGallery) return;
    void loadSampleData(activeCase, compareFrom, compareTo);
  }, [sampleOpen, showGallery, activeCase, compareFrom, compareTo, loadSampleData]);

  // Persist filters per real project whenever search/scope/mode changes.
  useEffect(() => {
    if (!activeProjectKey || sampleOpen || !bridge.saveProjectFilters) return;
    const filtersJson = JSON.stringify({ searchQuery, scopeFilter, statusFilter });
    void bridge.saveProjectFilters(activeProjectKey, scanMode, filtersJson);
  }, [activeProjectKey, sampleOpen, scanMode, searchQuery, scopeFilter, statusFilter, bridge]);

  // Platform Find shortcut (Cmd/Ctrl+F) focuses search inside Dependencies view.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f") {
        if (sampleOpen && activeNav === "dependencies" && searchRef.current) {
          event.preventDefault();
          searchRef.current.focus();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [sampleOpen, activeNav]);

  const treeRows = useMemo(
    () => (scanEnvelope ? buildDemoTreeRows(scanEnvelope) : []),
    [scanEnvelope],
  );

  const baselineRows = useMemo(
    () => (baselineEnvelope ? buildDemoTreeRows(baselineEnvelope) : []),
    [baselineEnvelope],
  );

  const liveTreeSlice = useMemo(
    () => (scanEnvelope ? buildTreeNodesFromScanEnvelope(scanEnvelope) : null),
    [scanEnvelope],
  );

  const whyGraphData = useMemo(
    () =>
      scanEnvelope && whyTargetOccId
        ? buildWhyInstalledFromEnvelope(scanEnvelope, whyTargetOccId, whyMaxPaths, 40)
        : null,
    [scanEnvelope, whyTargetOccId, whyMaxPaths],
  );

  const findingRows: readonly FindingTableRow[] = useMemo(() => {
    if (!scanEnvelope) return [];
    const advById = new Map(scanEnvelope.payload.advisories.map((a) => [a.id, a]));
    return scanEnvelope.payload.findings.map((f) => {
      const adv = advById.get(f.advisoryId);
      const sevLabel =
        f.severity.state === "known"
          ? (f.severity.label ?? `${f.severity.scheme} ${f.severity.score ?? ""}`.trim())
          : "Unavailable";
      const sevRank =
        f.severity.state === "known"
          ? (f.severity.score ?? (sevLabel.toLowerCase() === "critical" ? 9 : sevLabel.toLowerCase() === "high" ? 7 : 5))
          : -1;
      const parents = Array.from(
        new Set([...f.affectedPaths, ...f.unknownPaths].map((p) => p.directParent)),
      );
      const scopes = new Set(
        [...f.affectedPaths, ...f.unknownPaths].map((p) => p.effectiveScope),
      );
      const scope: FindingTableRow["scope"] =
        scopes.has("runtime") && scopes.has("dev")
          ? "Mixed"
          : scopes.has("runtime")
            ? "Runtime"
            : scopes.has("optional")
              ? "Optional"
              : "Dev / CI";
      const fixedVersion =
        adv?.affected
          .flatMap((a) => a.ranges)
          .flatMap((r) => r.events)
          .map((e) => e.fixed)
          .find((v): v is string => Boolean(v)) ?? null;
      return {
        id: f.id,
        packageName: f.canonicalPackage,
        version: f.affectedVersions[0] ?? "unknown",
        advisoryId: f.advisoryId,
        aliases: f.aliases,
        workspace: ".",
        impact: f.evidenceState,
        severityLabel: sevLabel,
        severityRank: sevRank,
        pathCount: f.affectedPaths.length + f.unknownPaths.length,
        fixedVersion,
        scope,
        kevListed: false,
        coverageComplete: scanEnvelope.coverage.complete,
        directParents: parents,
        summary: adv?.summary ?? "No upstream summary recorded.",
      };
    });
  }, [scanEnvelope]);

  const activeFindingDetail: RiskInspectorDetail | null = useMemo(() => {
    if (!scanEnvelope || activeNav !== "findings" || findingRows.length === 0) return null;
    const row = findingRows.find((r) => r.id === selectedFindingId) ?? findingRows[0];
    if (!row) return null;
    const f = scanEnvelope.payload.findings.find((item) => item.id === row.id);
    const adv = f ? scanEnvelope.payload.advisories.find((a) => a.id === f.advisoryId) : undefined;
    const hasCve =
      row.advisoryId.toUpperCase().startsWith("CVE-") ||
      row.aliases.some((a) => a.toUpperCase().startsWith("CVE-"));
    const firstPath = f?.affectedPaths[0] ?? f?.unknownPaths[0];
    return {
      packageName: row.packageName,
      version: row.version,
      primaryId: row.advisoryId,
      isNonCve: !hasCve,
      status: row.impact,
      severityLabel: row.severityLabel,
      selectedPath: firstPath ? firstPath.steps.join(" → ") : row.packageName,
      installedVersionLabel:
        f?.localInstallationState === "drift_detected"
          ? "Installed copy differs from lockfile"
          : f?.localInstallationState === "matches_lockfile"
            ? "Matches lockfile"
            : "Not checked (lockfile-only evidence)",
      affectedRange: row.fixedVersion ? `Fixed in ${row.fixedVersion}` : "Not specified by source",
      conditions: row.summary,
      affectedProcess: row.scope === "Runtime" || row.scope === "Mixed" ? "Runtime dependency path" : "Dev / CI path only in this lockfile",
      remainingUnknowns: [
        ...(f?.unknowns ?? []),
        ...(!scanEnvelope.coverage.complete
          ? [`Incomplete coverage (${scanEnvelope.coverage.checkedCount} of ${scanEnvelope.coverage.denominator} checked).`]
          : []),
        "Runtime call-path reachability has not been established.",
      ],
      datedIntelligence: [],
      nextReviewAction:
        row.impact === "unverified"
          ? "Retry the missing lookup before closing this finding."
          : row.fixedVersion
            ? `Review the direct parent path (${row.directParents.join(", ") || "direct dependency"}) in Upgrade plan.`
            : "No verified fix recorded; inspect the upstream advisory.",
      validatedReferences: adv?.references.map((r) => r.url) ?? [],
      localOnlyEquivalentNote: "Generated locally by deterministic rules with zero AI or outbound calls.",
      severityVsUseNote:
        "Source severity rates theoretical impact only. Lockfile presence or version mismatch does NOT prove runtime reachability, active exploitation, or machine compromise.",
    };
  }, [scanEnvelope, activeNav, findingRows, selectedFindingId]);

  const filteredTreeRows = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return treeRows.filter((row) => {
      if (row.depth === 0 && q.length === 0 && scopeFilter === "all") return true;
      if (scopeFilter !== "all" && row.scope !== scopeFilter) return false;
      if (!q) return true;
      return (
        row.packageName.toLowerCase().includes(q) ||
        row.version.toLowerCase().includes(q) ||
        (row.directParent?.toLowerCase().includes(q) ?? false) ||
        (row.advisoryId?.toLowerCase().includes(q) ?? false) ||
        row.advisoryAliases.some((a) => a.toLowerCase().includes(q))
      );
    });
  }, [treeRows, searchQuery, scopeFilter]);

  const selectedRow: DemoTreeRow | null = useMemo(() => {
    return (
      treeRows.find((r) => r.key === selectedRowKey) ??
      treeRows.find((r) => r.status === "affected") ??
      treeRows.find((r) => r.status === "unverified") ??
      treeRows.find((r) => r.depth === 2) ??
      treeRows[0] ??
      null
    );
  }, [treeRows, selectedRowKey]);

  const retryableKey = scanEnvelope ? findRetryableLookupKey(scanEnvelope) : null;
  const compareRetryableKey =
    compareEnvelope ? findRetryableLookupKey(compareEnvelope as unknown as ProtocolEnvelope<ScanReport>) : null;
  const activeRetryKey =
    activeNav === "compare" ? (compareRetryableKey ?? retryableKey) : retryableKey;

  const affectedCount = scanEnvelope?.payload.counts.advisoryGroups;
  const affectedRouteCount = scanEnvelope?.payload.counts.affectedRoutes ?? 0;
  const unknownRouteCount = scanEnvelope?.payload.counts.unknownRoutes ?? 0;
  const navBadge = typeof affectedCount === "number" ? affectedCount : undefined;

  const navItems: readonly NavItem[] = useMemo(
    () => [
      { id: "overview", label: "Overview", icon: <OverviewIcon size={16} /> },
      { id: "dependencies", label: "Dependencies", icon: <DependenciesIcon size={16} /> },
      {
        id: "findings",
        label: "Findings",
        icon: <FindingsIcon size={16} />,
        badge: sampleOpen ? navBadge : undefined,
      },
      { id: "upgrade", label: "Upgrade plan", icon: <UpgradeIcon size={16} /> },
      { id: "compare", label: "Compare", icon: <CompareIcon size={16} /> },
      { id: "reports", label: "Reports", icon: <ReportsIcon size={16} /> },
      { id: "settings", label: "Settings", icon: <SettingsIcon size={16} />, footer: true },
      { id: "credits", label: "About & Credits", icon: <InfoIcon size={16} />, footer: true },
    ],
    [sampleOpen, navBadge],
  );

  const handleOpenSample = () => {
    requestGenRef.current += 1;
    setActiveProjectKey(null);
    setActiveProjectName(null);
    setActiveRootExists(true);
    setProjectError(null);
    setSampleOpen(true);
    setActiveCase("B");
    setCompareFrom("A");
    setCompareTo("B");
    setSearchQuery("");
    setScopeFilter("all");
    setStatusFilter("all");
    setSelectedRowKey("path:report-builder:lodash");
    setActiveNav("overview");
    setInspectorOpen(true);
  };

  const handleOpenRealProject = async (rootPath: string) => {
    if (!bridge.openProject) return;
    const gen = ++requestGenRef.current;
    const jobId = `job-${Date.now()}-${gen}`;
    setScanning(true);
    setActiveJobId(jobId);
    setProjectError(null);
    setAnnouncement("Scanning project locally…");
    try {
      const env = await bridge.openProject(rootPath, scanMode, false, jobId);
      if (gen !== requestGenRef.current) return; // Stale response after project switch or cancel.
      setSampleOpen(false);
      setActiveProjectKey(env.payload.scan.projectKey);
      setActiveProjectName(env.payload.scan.projectName);
      setActiveRootExists(true);
      setScanEnvelope(env);
      setBaselineEnvelope(null);
      setCompareEnvelope(null);
      setSearchQuery("");
      setScopeFilter("all");
      setStatusFilter("all");
      setSelectedRowKey("");
      setActiveNav("overview");
      setAnnouncement(
        env.coverage.complete
          ? `Scanned ${env.payload.scan.projectName}.`
          : `Scanned ${env.payload.scan.projectName}. Advisory data has not been fully checked.`,
      );
      void refreshProjects();
    } catch (err: unknown) {
      if (gen !== requestGenRef.current) return;
      setProjectError(err instanceof Error ? err.message : "Failed to open project.");
    } finally {
      if (gen === requestGenRef.current) {
        setScanning(false);
        setActiveJobId(null);
      }
    }
  };

  const handleSelectRealProject = async (projectKey: string) => {
    if (!bridge.loadProjectSnapshot) return;
    const gen = ++requestGenRef.current;
    setScanning(false);
    setActiveJobId(null);
    setProjectError(null);
    setSelectedRowKey("");
    try {
      const loaded = await bridge.loadProjectSnapshot(projectKey);
      if (gen !== requestGenRef.current) return;
      setSampleOpen(false);
      setActiveProjectKey(loaded.projectKey);
      setActiveProjectName(loaded.displayName);
      setActiveRootExists(loaded.rootExists);
      setScanMode(
        loaded.scanMode === "authorized_online" ? "authorized_online" : "local_only",
      );
      setScanEnvelope(loaded.snapshot);
      setBaselineEnvelope(null);
      setCompareEnvelope(null);
      try {
        const parsed = JSON.parse(loaded.filtersJson) as {
          searchQuery?: string;
          scopeFilter?: "all" | "Runtime" | "Dev / CI";
          statusFilter?: "all" | "unresolved" | "excluded";
        };
        setSearchQuery(typeof parsed.searchQuery === "string" ? parsed.searchQuery : "");
        setScopeFilter(
          parsed.scopeFilter === "Runtime" || parsed.scopeFilter === "Dev / CI"
            ? parsed.scopeFilter
            : "all",
        );
        setStatusFilter(
          parsed.statusFilter === "unresolved" || parsed.statusFilter === "excluded"
            ? parsed.statusFilter
            : "all",
        );
      } catch {
        setSearchQuery("");
        setScopeFilter("all");
        setStatusFilter("all");
      }
      setActiveNav("overview");
      setAnnouncement(`Opened project ${loaded.displayName}.`);
    } catch (err: unknown) {
      if (gen !== requestGenRef.current) return;
      setProjectError(err instanceof Error ? err.message : "Failed to load project snapshot.");
    }
  };

  const handleRelocateProject = async (projectKey: string, newRootPath: string) => {
    if (!bridge.relocateProject) return;
    setProjectError(null);
    try {
      await bridge.relocateProject(projectKey, newRootPath);
      if (activeProjectKey === projectKey) {
        setActiveRootExists(true);
      }
      setAnnouncement("Project root relocated and validated.");
      void refreshProjects();
    } catch (err: unknown) {
      setProjectError(err instanceof Error ? err.message : "Failed to relocate project root.");
    }
  };

  const handleRemoveProject = async (projectKey: string) => {
    if (!bridge.removeProject) return;
    setProjectError(null);
    try {
      await bridge.removeProject(projectKey);
      if (activeProjectKey === projectKey) {
        requestGenRef.current += 1;
        setActiveProjectKey(null);
        setActiveProjectName(null);
        setScanEnvelope(null);
        setSelectedRowKey("");
      }
      setAnnouncement("Project removed from local history. Target files were not touched.");
      void refreshProjects();
    } catch (err: unknown) {
      setProjectError(err instanceof Error ? err.message : "Failed to remove project.");
    }
  };

  const handleCancelScan = () => {
    requestGenRef.current += 1;
    if (activeJobId && bridge.cancelScan) {
      void bridge.cancelScan(activeJobId);
    }
    setScanning(false);
    setActiveJobId(null);
    setAnnouncement("Scan canceled. Previous snapshot was preserved.");
  };

  const handleRetryLookup = () => {
    const target = activeRetryKey ?? "npm/lodash@4.17.21";
    const targetCase: DemoCaseId = activeNav === "compare" ? compareTo : activeCase;
    void loadSampleData(targetCase, compareFrom, compareTo, target);
  };

  const handleRowKeyDown = (
    event: React.KeyboardEvent<HTMLButtonElement>,
    rows: readonly DemoTreeRow[],
    index: number,
  ) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = rows[Math.min(rows.length - 1, index + 1)];
      if (next) {
        setSelectedRowKey(next.key);
        const btn = document.querySelector<HTMLButtonElement>(`[data-row-key="${next.key}"]`);
        btn?.focus();
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = rows[Math.max(0, index - 1)];
      if (prev) {
        setSelectedRowKey(prev.key);
        const btn = document.querySelector<HTMLButtonElement>(`[data-row-key="${prev.key}"]`);
        btn?.focus();
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      const current = rows[index];
      if (current) {
        setSelectedRowKey(current.key);
        setInspectorOpen(true);
      }
    }
  };

  // Inspector follows docs/design/UI.md ordering strictly.
  const inspectorContent = (() => {
    if (!hasOpenProject) {
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: "12px" }}>
          <p style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
            Open a local project or launch the isolated offline sample to inspect dependency paths,
            advisory evidence, and snapshot comparisons.
          </p>
          {info && (
            <dl className="demo-inspector-dl radar-mono" style={{ fontSize: "12px" }}>
              <dt>Version</dt>
              <dd data-testid="app-version">{info.version}</dd>
              <dt>Namespace</dt>
              <dd>{info.brand.namespace}</dd>
              <dt>Protocol</dt>
              <dd>v{info.protocolSchemaVersion}</dd>
              <dt>Mode</dt>
              <dd>{info.localOnlyDefault ? "Local-only" : "Custom"}</dd>
            </dl>
          )}
          {infoError && (
            <p role="alert" style={{ margin: 0, fontSize: "13px", color: "var(--radar-critical)" }}>
              {infoError}
            </p>
          )}
        </div>
      );
    }

    if (!scanEnvelope || !selectedRow) {
      return (
        <p style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
          {loading ? "Loading sample snapshot…" : "Select a dependency path to inspect evidence."}
        </p>
      );
    }

    if (activeFindingDetail) {
      return <RiskInspector detail={activeFindingDetail} />;
    }

    const isUnverifiedView =
      (activeNav === "compare" && compareEnvelope && !compareEnvelope.coverage.complete) ||
      selectedRow.status === "unverified";

    const advisoryDisplay = selectedRow.advisoryAliases[0] ?? selectedRow.advisoryId ?? findPrimaryAdvisoryLabel(scanEnvelope);

    return (
      <div style={{ display: "flex", flexDirection: "column", gap: "14px" }}>
        <div>
          <div
            className="radar-mono"
            style={{ fontSize: "18px", lineHeight: "24px", fontWeight: 600 }}
          >
            {selectedRow.packageName}@{selectedRow.version}
          </div>
          <div style={{ marginTop: "8px", display: "flex", gap: "6px", flexWrap: "wrap" }}>
            {isUnverifiedView ? (
              <StatusBadge tone="warning" icon={<AlertTriangleIcon size={13} />}>
                Unverified
              </StatusBadge>
            ) : selectedRow.status === "affected" ? (
              <StatusBadge tone="critical">Affected</StatusBadge>
            ) : selectedRow.status === "patched" ? (
              <StatusBadge tone="success" icon={<CheckCircleIcon size={13} />}>
                Patched
              </StatusBadge>
            ) : (
              <StatusBadge tone="unknown">No direct match</StatusBadge>
            )}
          </div>
        </div>

        <div>
          <div className="radar-mono" style={{ color: "var(--radar-primary)", fontWeight: 600, fontSize: "13px" }}>
            {advisoryDisplay}
          </div>
          <p style={{ margin: "6px 0 0", fontSize: "13px", color: "var(--radar-subtle)" }}>
            {isUnverifiedView
              ? "The previous result stays visible until every affected path has been checked."
              : "Synthetic training record for the npm lodash template advisory (GHSA-35jh-r3h4-6jhm)."}
          </p>
        </div>

        <dl className="demo-inspector-dl">
          <dt>Parent</dt>
          <dd className="radar-mono">{selectedRow.directParent ?? selectedRow.packageName}</dd>
          <dt>Scope</dt>
          <dd>{selectedRow.scope}</dd>
          {isUnverifiedView ? (
            <>
              <dt>Lookup</dt>
              <dd style={{ color: "var(--radar-warning)" }}>Timed out</dd>
              <dt>Missing key</dt>
              <dd className="radar-mono" style={{ fontSize: "12px" }}>
                {activeRetryKey ?? selectedRow.queryKey ?? "npm/lodash@4.17.21"}
              </dd>
              <dt>Affected paths</dt>
              <dd>Unknown</dd>
            </>
          ) : (
            <>
              <dt>Lockfile version</dt>
              <dd className="radar-mono">{selectedRow.version}</dd>
              <dt>Installed locally</dt>
              <dd>{selectedRow.observationLabel}</dd>
              <dt>Patched for CVE</dt>
              <dd className="radar-mono">{selectedRow.fixedVersion ?? "4.17.21"}</dd>
            </>
          )}
        </dl>

        <div>
          <div style={{ fontSize: "13px", fontWeight: 600, marginBottom: "4px" }}>
            {isUnverifiedView ? "Why this is unverified" : "What to check"}
          </div>
          <p style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
            {isUnverifiedView
              ? "Both paths share one lookup key. A timeout leaves both results unknown, even when the lockfile changed."
              : "Check whether this dependency processes untrusted input. Lockfile presence alone does not prove runtime exposure."}
          </p>
        </div>

        <div>
          <div style={{ fontSize: "13px", fontWeight: 600, marginBottom: "4px" }}>
            {isUnverifiedView ? "Next step" : "Suggested action"}
          </div>
          <p style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
            {isUnverifiedView
              ? "Retry the missing lookup before closing the finding."
              : selectedRow.status === "affected"
                ? "Compare with snapshot C after updating the remaining parent path."
                : "Verify installed copies separately after confirming the lockfile."}
          </p>
        </div>

        {selectedRow.referenceUrl && (
          <div style={{ fontSize: "12px", color: "var(--radar-subtle)" }}>
            Source:{" "}
            <a
              href={selectedRow.referenceUrl}
              target="_blank"
              rel="noreferrer"
              style={{ color: "var(--radar-primary)" }}
            >
              {selectedRow.referenceUrl}
            </a>
          </div>
        )}

        <div style={{ marginTop: "auto", paddingTop: "8px" }}>
          {isUnverifiedView ? (
            <Button
              variant="primary"
              style={{ width: "100%" }}
              onClick={handleRetryLookup}
              disabled={loading}
            >
              Retry lookup
            </Button>
          ) : (
            <Button
              variant="secondary"
              style={{ width: "100%" }}
              onClick={() => {
                setCompareFrom("B");
                setCompareTo("C");
                setActiveNav("compare");
              }}
            >
              Compare B with C
            </Button>
          )}
        </div>
      </div>
    );
  })();

  const toolbarPrimary = showGallery ? undefined : scanning ? (
    <Button variant="secondary" onClick={handleCancelScan}>
      Cancel scan
    </Button>
  ) : !hasOpenProject ? (
    <Button variant="primary" onClick={handleOpenSample}>
      Open sample
    </Button>
  ) : activeRetryKey && (activeNav === "compare" || activeCase === "D") ? (
    <Button variant="primary" onClick={handleRetryLookup} disabled={loading}>
      Retry lookup
    </Button>
  ) : (
    <Button
      variant="primary"
      onClick={() => {
        if (sampleOpen) {
          void loadSampleData(activeCase, compareFrom, compareTo);
        } else {
          setAnnouncement("Rescan requires an active local repository root.");
        }
      }}
      disabled={loading}
    >
      Rescan
    </Button>
  );

  const statusLeft = !hasOpenProject ? (
    <span>Local-only mode · No outbound requests</span>
  ) : !scanEnvelope?.coverage.complete ||
    (activeNav === "compare" && compareEnvelope && !compareEnvelope.coverage.complete) ? (
    <>
      <span style={{ display: "inline-flex", alignItems: "center", gap: "6px", color: "var(--radar-warning)", fontWeight: 600 }}>
        <span className="demo-status-dot" style={{ background: "var(--radar-warning)" }} />
        Partial coverage
      </span>
      <span>
        {scanEnvelope?.coverage.checkedCount ?? 0} of {scanEnvelope?.coverage.denominator ?? 1} lookup keys checked
      </span>
    </>
  ) : (
    <>
      <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
        <span className="demo-status-dot" style={{ background: "var(--radar-success)" }} />
        Sample mode
      </span>
      <span>
        {affectedRouteCount === 0
          ? "No remaining affected paths in this lockfile"
          : `${affectedRouteCount} affected path(s) in scope`}
      </span>
    </>
  );

  const renderMainContent = () => {
    if (showGallery) return <ComponentGallery />;

    if (activeNav === "credits") {
      return (
        <div style={{ maxWidth: "620px", display: "flex", flexDirection: "column", gap: "12px" }}>
          <h1 className="demo-heading">About &amp; Credits</h1>
          <p className="demo-subtitle" style={{ marginBottom: 0 }}>
            Local-first dependency scanner. No account, paid service, or AI key is required.
          </p>
          {info && (
            <p className="radar-mono" style={{ margin: 0, fontSize: "13px", color: "var(--radar-subtle)" }}>
              {info.brand.displayName} v{info.version} · {info.brand.license} · Protocol v
              {info.protocolSchemaVersion}
            </p>
          )}
          <p style={{ margin: 0, fontSize: "14px" }}>
            Created by <a href="https://philon.net">Phil On</a> ·{" "}
            <a href="https://ko-fi.com/philon1988">Support on Ko-fi</a>
          </p>
        </div>
      );
    }

    if (activeNav === "settings") {
      return (
        <div style={{ maxWidth: "660px", display: "flex", flexDirection: "column", gap: "14px" }}>
          <h1 className="demo-heading">Settings &amp; Privacy</h1>
          <p className="demo-subtitle" style={{ marginBottom: 0 }}>
            Local-only mode is active by default. No advisory requests or AI calls are sent without
            per-project review and explicit approval.
          </p>
          <Callout
            title="Default scan mode: Local only"
            description="Discovery and lockfile parsing read approved data files only. Advisory data is marked Not checked until an offline index or reviewed online destination is approved."
          />
          <Callout
            title="Approved advisory destination allowlist"
            description="Only https://api.osv.dev is eligible for future online lookups (scheduled for step 13). Private, local, git, unknown, and unseen public packages are blocked in the Rust backend."
          />
          <Callout
            title="Offline sample isolation"
            description="Sample scenarios A, B, C, and D use synthetic fixture data and are rejected from real SQLite project history."
          />
        </div>
      );
    }

    if (!hasOpenProject) {
      return (
        <ProjectsHome
          recentProjects={recentProjects}
          scanMode={scanMode}
          scanning={scanning}
          error={projectError}
          onScanModeChange={setScanMode}
          onOpenProject={(path) => void handleOpenRealProject(path)}
          onOpenSample={handleOpenSample}
          onSelectProject={(key) => void handleSelectRealProject(key)}
          onRelocateProject={(key, newPath) => void handleRelocateProject(key, newPath)}
          onRemoveProject={(key) => void handleRemoveProject(key)}
          onCancelScan={handleCancelScan}
        />
      );
    }

    if (loadError) {
      return (
        <Callout
          tone="critical"
          title="Unable to load sample data"
          description={loadError}
          action={
            <Button
              variant="secondary"
              onClick={() => void loadSampleData(activeCase, compareFrom, compareTo)}
            >
              Retry
            </Button>
          }
        />
      );
    }

    const walkthrough = walkthroughOpen ? (
      <div className="demo-walkthrough">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <strong>Offline walkthrough</strong>
          <Button
            variant="ghost"
            style={{ fontSize: "12px", minHeight: "24px", padding: "0 8px" }}
            onClick={() => setWalkthroughOpen(false)}
          >
            Dismiss
          </Button>
        </div>
        <ol>
          <li>Start in snapshot B and inspect <code>report-builder</code> (the remaining affected path).</li>
          <li>Open Compare and select B → C to verify lockfile-only resolution.</li>
          <li>Switch to B → D (or snapshot D) to confirm a timeout stays <strong>Unverified</strong>.</li>
        </ol>
      </div>
    ) : null;

    const snapshotPicker = (
      <div className="demo-picker-group" style={{ maxWidth: "240px" }}>
        <label htmlFor="sample-snapshot-select" className="demo-picker-label">
          Active snapshot
        </label>
        <select
          id="sample-snapshot-select"
          className="radar-select"
          value={activeCase}
          onChange={(e) => setActiveCase(e.target.value as DemoCaseId)}
        >
          {DEMO_CASES.map((c) => (
            <option key={c} value={c}>
              {CASE_LABELS[c]}
            </option>
          ))}
        </select>
      </div>
    );

    if (activeNav === "overview") {
      if (!scanEnvelope) {
        return (
          <EmptyState
            title="No snapshot loaded"
            description="Run a scan or select another project to inspect coverage and findings."
            action={
              <Button variant="secondary" onClick={handleOpenSample}>
                Open sample
              </Button>
            }
          />
        );
      }
      return (
        <OverviewView
          envelope={scanEnvelope}
          title="Overview"
          subtitle={
            sampleOpen
              ? `Synthetic offline sample for shop-demo · Snapshot ${CASE_LABELS[activeCase]}.`
              : `${activeProjectName ?? scanEnvelope.payload.scan.projectName} · ${scanEnvelope.payload.scan.mode === "authorized_online" ? "Authorized online" : "Local only"}.`
          }
          isSample={sampleOpen}
          rootExists={activeRootExists}
          scanning={scanning}
          controls={sampleOpen ? snapshotPicker : undefined}
          walkthrough={sampleOpen ? walkthrough : undefined}
          onRetryLookup={activeRetryKey ? handleRetryLookup : undefined}
          onCancelScan={handleCancelScan}
          onReviewFindings={() => {
            if (sampleOpen) setSelectedRowKey("path:report-builder:lodash");
            setStatusFilter("all");
            setActiveNav(sampleOpen ? "dependencies" : "findings");
            setInspectorOpen(true);
          }}
          onViewDependencies={() => {
            setStatusFilter("all");
            setActiveNav("dependencies");
          }}
          onDrillDownUnresolved={() => {
            setStatusFilter("unresolved");
            setActiveNav("dependencies");
          }}
          onDrillDownExcluded={() => {
            setStatusFilter("excluded");
            setActiveNav("dependencies");
          }}
        />
      );
    }

    if (activeNav === "dependencies" || activeNav === "findings") {
      if (activeNav === "dependencies" && whyGraphData) {
        return (
          <div style={{ maxWidth: "960px" }}>
            <h1 className="demo-heading">Why installed?</h1>
            <p className="demo-subtitle">
              Reverse dependency routes leading to the selected occurrence (shortest path first).
            </p>
            <WhyInstalledGraph
              graph={whyGraphData}
              selectedPathId={selectedTreePathId}
              onSelectPath={(p) => setSelectedTreePathId(p.pathId)}
              onReturnToTree={() => setWhyTargetOccId(null)}
              onExpandMorePaths={() => setWhyMaxPaths((n) => n + 10)}
            />
          </div>
        );
      }

      if (activeNav === "findings" && scanEnvelope) {
        const activeRow =
          findingRows.find((r) => r.id === selectedFindingId) ?? findingRows[0] ?? null;
        return (
          <div style={{ maxWidth: "960px", display: "flex", flexDirection: "column", gap: "16px" }}>
            <div>
              <h1 className="demo-heading">Findings</h1>
              <p className="demo-subtitle" style={{ marginBottom: 0 }}>
                Sortable advisory matches and unverified lookups. Severity is kept separate from evidence of actual use.
              </p>
            </div>
            <FindingsTable
              rows={findingRows}
              selectedId={activeRow?.id ?? null}
              onSelect={(row) => {
                setSelectedFindingId(row.id);
                setInspectorOpen(true);
              }}
            />
            {activeRow && (
              <ReviewDecisionPanel
                workspace={activeRow.workspace}
                canonicalPackage={activeRow.packageName}
                packageVersion={activeRow.version}
                advisoryId={activeRow.advisoryId}
                decisions={localDecisions}
                onSave={(d) =>
                  setLocalDecisions((prev) => [
                    ...prev,
                    { ...d, decisionId: `dec_${Date.now()}_${prev.length}`, revokedAt: null },
                  ])
                }
                onRevoke={(id) =>
                  setLocalDecisions((prev) =>
                    prev.map((d) =>
                      d.decisionId === id ? { ...d, revokedAt: new Date().toISOString() } : d,
                    ),
                  )
                }
                onRenew={(id, newExp) =>
                  setLocalDecisions((prev) =>
                    prev.map((d) =>
                      d.decisionId === id ? { ...d, expiresAt: newExp, revokedAt: null } : d,
                    ),
                  )
                }
              />
            )}
          </div>
        );
      }

      if (activeNav === "dependencies" && liveTreeSlice && (!sampleOpen || explorerMode === "tree")) {
        return (
          <div style={{ maxWidth: "920px" }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: "12px", flexWrap: "wrap" }}>
              <div>
                <h1 className="demo-heading">Dependencies</h1>
                <p className="demo-subtitle">
                  Follow a dependency from the project root to the exact physical copy in use.
                </p>
              </div>
              {sampleOpen && (
                <div className="radar-theme-switch" role="group" aria-label="Dependency view mode">
                  <button
                    type="button"
                    className="radar-theme-btn"
                    style={{ padding: "4px 10px", fontSize: "12px" }}
                    aria-pressed={explorerMode === "list"}
                    onClick={() => setExplorerMode("list")}
                  >
                    Flat list
                  </button>
                  <button
                    type="button"
                    className="radar-theme-btn"
                    style={{ padding: "4px 10px", fontSize: "12px" }}
                    aria-pressed={explorerMode === "tree"}
                    onClick={() => setExplorerMode("tree")}
                  >
                    Tree explorer
                  </button>
                </div>
              )}
            </div>
            <DependencyTree
              nodes={liveTreeSlice.nodes}
              totalCount={liveTreeSlice.totalCount}
              truncated={liveTreeSlice.truncated}
              lowerBoundNote={liveTreeSlice.lowerBoundNote}
              workspaceLabel="."
              selectedPathId={selectedTreePathId ?? liveTreeSlice.nodes[0]?.pathId ?? null}
              searchQuery={searchQuery}
              onSearchChange={setSearchQuery}
              onSelectNode={(node) => setSelectedTreePathId(node.pathId)}
              onOpenInspector={(node) => {
                setSelectedTreePathId(node.pathId);
                setInspectorOpen(true);
              }}
              onWhyInstalled={(node) => {
                setSelectedTreePathId(node.pathId);
                setWhyMaxPaths(6);
                setWhyTargetOccId(node.occurrenceId);
              }}
              onOpenSourceLocation={(locator, line) => {
                setAnnouncement(`Validated relative source location: ${locator}${line ? `:${line}` : ""}`);
              }}
              searchInputRef={searchRef}
            />
          </div>
        );
      }

      const visibleRows =
        activeNav === "findings"
          ? filteredTreeRows.filter((r) => r.status === "affected" || r.status === "unverified")
          : filteredTreeRows;

      return (
        <div style={{ maxWidth: "860px" }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: "12px", flexWrap: "wrap" }}>
            <div>
              <h1 className="demo-heading">
                {activeNav === "findings" ? "Findings" : "Dependencies"}
              </h1>
              <p className="demo-subtitle">
                {activeNav === "findings"
                  ? "Prioritized advisory matches and unverified lookups for the selected snapshot."
                  : "Follow a dependency from the project root to the version in use."}
              </p>
            </div>
            {activeNav === "dependencies" && sampleOpen && (
              <div className="radar-theme-switch" role="group" aria-label="Dependency view mode">
                <button
                  type="button"
                  className="radar-theme-btn"
                  style={{ padding: "4px 10px", fontSize: "12px" }}
                  aria-pressed={explorerMode === "list"}
                  onClick={() => setExplorerMode("list")}
                >
                  Flat list
                </button>
                <button
                  type="button"
                  className="radar-theme-btn"
                  style={{ padding: "4px 10px", fontSize: "12px" }}
                  aria-pressed={explorerMode === "tree"}
                  onClick={() => setExplorerMode("tree")}
                >
                  Tree explorer
                </button>
              </div>
            )}
          </div>

          <div className="demo-toolbar-controls">
            <SearchInput
              inputRef={searchRef}
              aria-label="Find a package, version or advisory"
              placeholder="Find a package, version or advisory"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
            <select
              aria-label="Filter by scope"
              className="radar-select"
              value={scopeFilter}
              onChange={(e) => setScopeFilter(e.target.value as "all" | "Runtime" | "Dev / CI")}
            >
              <option value="all">All scopes</option>
              <option value="Runtime">Runtime</option>
              <option value="Dev / CI">Dev / CI</option>
            </select>
            <select
              aria-label="Active snapshot"
              className="radar-select"
              value={activeCase}
              onChange={(e) => setActiveCase(e.target.value as DemoCaseId)}
            >
              {DEMO_CASES.map((c) => (
                <option key={c} value={c}>
                  {CASE_LABELS[c]}
                </option>
              ))}
            </select>
          </div>

          {scanEnvelope && !scanEnvelope.coverage.complete && (
            <div style={{ marginBottom: "14px" }}>
              <Callout
                tone="warning"
                icon={<AlertTriangleIcon size={16} />}
                title="1 version could not be checked. The previous finding remains unverified."
                description={`Failed lookup key: ${retryableKey ?? "npm/lodash@4.17.21"} (timeout).`}
                action={
                  <Button variant="secondary" onClick={handleRetryLookup}>
                    Retry lookup
                  </Button>
                }
              />
            </div>
          )}

          {visibleRows.length === 0 ? (
            <EmptyState
              title="No matching results"
              description={
                activeNav === "findings" && scanEnvelope?.coverage.complete
                  ? "No matches in the checked packages."
                  : "Adjust the search query or scope filter to inspect other paths."
              }
              action={
                <Button
                  variant="secondary"
                  onClick={() => {
                    setSearchQuery("");
                    setScopeFilter("all");
                  }}
                >
                  Clear filters
                </Button>
              }
            />
          ) : (
            <div className="demo-table" role="listbox" aria-label="Dependency paths">
              <div className="demo-table-header" aria-hidden="true">
                <span>Package</span>
                <span>Version</span>
                <span>Scope</span>
                <span>This advisory</span>
              </div>
              {visibleRows.map((row, idx) => {
                const isSelected = selectedRow?.key === row.key;
                return (
                  <button
                    key={row.key}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    data-row-key={row.key}
                    className="demo-tree-row"
                    onClick={() => {
                      setSelectedRowKey(row.key);
                      setInspectorOpen(true);
                    }}
                    onKeyDown={(e) => handleRowKeyDown(e, visibleRows, idx)}
                  >
                    <span
                      className="demo-tree-cell-name radar-mono"
                      style={{ paddingLeft: `${row.depth * 20}px` }}
                    >
                      <PackageIcon size={15} style={{ flexShrink: 0, color: isSelected ? "var(--radar-primary)" : "var(--radar-subtle)" }} />
                      <span style={{ color: isSelected ? "var(--radar-primary)" : "var(--radar-ink)", fontWeight: isSelected ? 600 : 400 }}>
                        {row.packageName}
                      </span>
                    </span>
                    <span className="radar-mono">{row.version}</span>
                    <span style={{ color: "var(--radar-subtle)" }}>{row.scope}</span>
                    <span>
                      {row.status === "affected" ? (
                        <StatusBadge tone="critical">Affected</StatusBadge>
                      ) : row.status === "patched" ? (
                        <StatusBadge tone="success">Patched</StatusBadge>
                      ) : row.status === "unverified" ? (
                        <StatusBadge tone="warning">Unverified</StatusBadge>
                      ) : (
                        <span style={{ color: "var(--radar-subtle)" }}>—</span>
                      )}
                    </span>
                  </button>
                );
              })}
            </div>
          )}

          <div className="demo-summary-line">
            <strong>2 paths to lodash</strong>
            {scanEnvelope && !scanEnvelope.coverage.complete ? (
              <span style={{ color: "var(--radar-warning)" }}>
                {unknownRouteCount} path(s) unverified
              </span>
            ) : affectedRouteCount > 0 ? (
              <span style={{ color: "var(--radar-critical)" }}>
                {affectedRouteCount} path(s) still affected
              </span>
            ) : (
              <span style={{ color: "var(--radar-success)" }}>
                0 paths affected in this lockfile
              </span>
            )}
          </div>

          {walkthrough}
        </div>
      );
    }

    if (activeNav === "compare") {
      const outcome = compareEnvelope?.payload.overallOutcome ?? "unverified";
      const isUnverified = outcome === "unverified" || !compareEnvelope?.coverage.complete;
      const isResolved = !isUnverified && outcome === "resolved_in_lockfile";

      const baseLodashRows = baselineRows.filter((r) => r.depth === 2);
      const targetLodashRows = treeRows.filter((r) => r.depth === 2);
      const compareRows = targetLodashRows.map((target) => {
        const before = baseLodashRows.find((b) => b.key === target.key);
        return {
          key: target.key,
          label: `${target.directParent ?? ""} / ${target.packageName}`,
          beforeVersion: before?.version ?? "—",
          afterVersion: target.version,
          status: isUnverified
            ? ("unverified" as const)
            : target.status === "affected"
              ? ("still_affected" as const)
              : ("patched" as const),
        };
      });

      const calloutTone = isUnverified ? "warning" : isResolved ? "success" : "neutral";
      const calloutTitle = isUnverified
        ? "One version could not be checked"
        : isResolved
          ? "Resolved in this lockfile"
          : `${compareEnvelope?.payload.groups[0]?.targetAffectedRoutes.length ?? 1} of 2 paths still uses the affected version`;
      const calloutDesc = isUnverified
        ? "1 version could not be checked. Both paths share one lookup key; the previous finding remains unverified."
        : isResolved
          ? "No remaining affected path for this advisory in this lockfile. Installed copies have not been checked."
          : "The runtime path changed. The development tool still uses lodash 4.17.20.";

      return (
        <div style={{ maxWidth: "860px" }}>
          <h1 className="demo-heading">Compare scans</h1>
          <p className="demo-subtitle">
            Compare the same project and advisory across two snapshots.
          </p>

          <div className="demo-compare-pickers">
            <div className="demo-picker-group">
              <label htmlFor="compare-from-select" className="demo-picker-label">
                Baseline
              </label>
              <select
                id="compare-from-select"
                className="radar-select"
                value={compareFrom}
                onChange={(e) => setCompareFrom(e.target.value as DemoCaseId)}
              >
                {DEMO_CASES.map((c) => (
                  <option key={c} value={c}>
                    {CASE_LABELS[c]}
                  </option>
                ))}
              </select>
            </div>
            <Button
              variant="icon"
              aria-label="Swap comparison snapshots"
              title="Swap baseline and target"
              onClick={() => {
                const prevFrom = compareFrom;
                setCompareFrom(compareTo);
                setCompareTo(prevFrom);
                setActiveCase(prevFrom);
              }}
            >
              <CompareIcon size={16} />
            </Button>
            <div className="demo-picker-group">
              <label htmlFor="compare-to-select" className="demo-picker-label">
                Compared with
              </label>
              <select
                id="compare-to-select"
                className="radar-select"
                value={compareTo}
                onChange={(e) => {
                  const next = e.target.value as DemoCaseId;
                  setCompareTo(next);
                  setActiveCase(next);
                }}
              >
                {DEMO_CASES.map((c) => (
                  <option key={c} value={c}>
                    {CASE_LABELS[c]}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <Callout
            tone={calloutTone}
            icon={
              isUnverified ? (
                <AlertTriangleIcon size={16} />
              ) : isResolved ? (
                <CheckCircleIcon size={16} />
              ) : (
                <CompareIcon size={16} />
              )
            }
            title={calloutTitle}
            description={calloutDesc}
          />

          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: "10px",
              margin: "20px 0 12px",
            }}
          >
            <h2 className="radar-mono" style={{ margin: 0, fontSize: "16px", fontWeight: 600 }}>
              CVE-2021-23337
            </h2>
            {isUnverified ? (
              <StatusBadge tone="warning">Unverified</StatusBadge>
            ) : isResolved ? (
              <StatusBadge tone="success">Resolved in lockfile</StatusBadge>
            ) : (
              <StatusBadge tone="critical">Remaining</StatusBadge>
            )}
          </div>

          <div className="demo-table" role="listbox" aria-label="Compared dependency paths">
            <div
              className="demo-table-header"
              style={{ gridTemplateColumns: "minmax(200px, 1.8fr) 128px 132px" }}
              aria-hidden="true"
            >
              <span>Dependency path</span>
              <span>Before → After</span>
              <span>Result</span>
            </div>
            {compareRows.map((row) => {
              const selected = selectedRow?.key === row.key;
              return (
                <button
                  key={row.key}
                  type="button"
                  role="option"
                  aria-selected={selected}
                  className="demo-compare-row"
                  onClick={() => {
                    setSelectedRowKey(row.key);
                    setInspectorOpen(true);
                  }}
                >
                  <span className="demo-tree-cell-name radar-mono">
                    <PackageIcon size={15} style={{ flexShrink: 0, color: selected ? "var(--radar-primary)" : "var(--radar-subtle)" }} />
                    <span style={{ color: selected ? "var(--radar-primary)" : "var(--radar-ink)", fontWeight: selected ? 600 : 400 }}>
                      {row.label}
                    </span>
                  </span>
                  <span className="radar-mono" style={{ fontSize: "12px" }}>
                    <span style={{ color: "var(--radar-subtle)" }}>{row.beforeVersion}</span>
                    {" → "}
                    <strong>{row.afterVersion}</strong>
                  </span>
                  <span>
                    {row.status === "unverified" ? (
                      <StatusBadge tone="warning">Unverified</StatusBadge>
                    ) : row.status === "still_affected" ? (
                      <StatusBadge tone="critical">Still affected</StatusBadge>
                    ) : (
                      <StatusBadge tone="success">Patched</StatusBadge>
                    )}
                  </span>
                </button>
              );
            })}
          </div>

          <p style={{ marginTop: "14px", fontSize: "12px", color: "var(--radar-subtle)" }}>
            {isUnverified
              ? "Resolution is on hold until the lookup completes."
              : "This comparison covers the lockfile. Installed copies are checked separately."}
          </p>

          {compareEnvelope && (compareEnvelope.payload.localDriftNotes.length > 0 || compareEnvelope.payload.sourceChanges.length > 0) && (
            <section
              aria-label="Comparison verification notes"
              style={{
                marginTop: "14px",
                padding: "12px 14px",
                border: "1px solid var(--radar-border)",
                borderRadius: "var(--radar-radius-panel)",
                background: "var(--radar-surface-subtle)",
                fontSize: "12px",
                color: "var(--radar-subtle)",
              }}
            >
              {compareEnvelope.payload.sourceChanges.length > 0 && (
                <div style={{ marginBottom: "6px" }}>
                  <strong>Source changes:</strong> {compareEnvelope.payload.sourceChanges.join(" · ")}
                </div>
              )}
              {compareEnvelope.payload.localDriftNotes.length > 0 && (
                <div>
                  <strong>Installed drift checks:</strong>{" "}
                  {compareEnvelope.payload.localDriftNotes.join(" · ")}
                </div>
              )}
            </section>
          )}
        </div>
      );
    }

    if (activeNav === "upgrade" && scanEnvelope) {
      return (
        <UpgradePlanView
          envelope={scanEnvelope}
          onOpenCompare={() => setActiveNav("compare")}
        />
      );
    }

    if (activeNav === "reports" && scanEnvelope) {
      return <ReportsView envelope={scanEnvelope} />;
    }

    return (
      <EmptyState
        title={activeNav === "upgrade" ? "Upgrade plan" : "Reports"}
        description={
          activeNav === "upgrade"
            ? "Candidate parent upgrade planning is scheduled for step 22. Use Compare to inspect snapshot changes in the offline sample."
            : "Portable JSON and Markdown export is scheduled for step 25. Use the CLI `demo scan --format json` command for machine-readable output today."
        }
        action={
          <Button variant="secondary" onClick={() => setActiveNav("compare")}>
            Open Compare
          </Button>
        }
      />
    );
  };

  return (
    <AppShell
      brandName={info ? info.brand.displayName : "Dependency Radar"}
      projectName={sampleOpen ? "shop-demo" : (activeProjectName ?? undefined)}
      navItems={navItems}
      activeNavId={activeNav}
      onSelectNav={(id) => setActiveNav(id as NavViewId)}
      toolbarTitle={
        showGallery
          ? "Component gallery (dev only)"
          : sampleOpen
            ? "shop-demo / package-lock.json"
            : activeProjectName
              ? `${activeProjectName} / package-lock.json`
              : "Dependency Radar"
      }
      toolbarMeta={
        sampleOpen ? (
          <StatusBadge tone="sample">Sample project</StatusBadge>
        ) : activeProjectKey ? (
          <StatusBadge tone={activeRootExists ? "unknown" : "warning"}>
            {activeRootExists
              ? scanMode === "authorized_online"
                ? "Authorized online"
                : "Local only"
              : "Root missing"}
          </StatusBadge>
        ) : (
          <StatusBadge tone="unknown">Local-only</StatusBadge>
        )
      }
      primaryAction={toolbarPrimary}
      inspectorTitle={
        sampleOpen && (activeNav === "compare" && compareEnvelope && !compareEnvelope.coverage.complete)
          ? "Coverage details"
          : "Risk inspector"
      }
      inspectorContent={inspectorContent}
      inspectorOpen={inspectorOpen}
      onInspectorOpenChange={setInspectorOpen}
      statusLeft={statusLeft}
      statusRight={
        <span>
          {sampleOpen ? "npm / Lockfile v3" : info ? `v${info.version}` : "Local-only"}
        </span>
      }
      theme={theme}
      onThemeChange={setTheme}
    >
      <div className="sr-only" aria-live="polite" style={{ position: "absolute", width: "1px", height: "1px", overflow: "hidden", clip: "rect(0 0 0 0)" }}>
        {announcement}
      </div>
      {renderMainContent()}
    </AppShell>
  );
}
