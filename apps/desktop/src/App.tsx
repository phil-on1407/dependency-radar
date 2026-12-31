import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  AppInfo,
  ProgressEvent,
  ProtocolEnvelope,
  ScanReport,
} from "@philon-radar/contracts";
import {
  AppShell,
  Button,
  CompareIcon,
  DependenciesIcon,
  DependencyTree,
  EmptyState,
  FindingsIcon,
  FindingsTable,
  InfoIcon,
  NetworkIcon,
  OverviewIcon,
  PackageIcon,
  ReportsIcon,
  RescanIcon,
  RiskInspector,
  SettingsIcon,
  StatusBadge,
  WhyInstalledGraph,
  type FindingTableRow,
  type NavItem,
  type RiskInspectorDetail,
  type ThemeMode,
} from "@philon-radar/ui";
import {
  tauriBridge,
  type DesktopBridge,
  type PreparedProject, type ProjectSourceInput, type PreparationProgress,
  type ProjectListItem,
  type ScanModeKey,
} from "./bridge.js";
import { ProjectsHome } from "./views/ProjectsHome.js";
import { findingWorkspaces, fixFor, lookupCounts, severity, severityDetail } from "./views/evidence.js";
import { OverviewView } from "./views/OverviewView.js";
import { UpgradePlanView } from "./views/UpgradePlanView.js";
import { FindingAssistant } from "./views/AiAssistantPanel.js";
import { SavedReview, useReviews } from "./views/ReviewDecisionPanel.js";
import { HistoryCompare } from "./views/HistoryCompare.js";
import { Portfolio, useProjectTree, type EpssCatalog, type KevCatalog } from "./views/Portfolio.js";
import { DependencyActions, ProjectPatchPrompt } from "./views/DependencyActions.js";
import { DependencyNetwork, NetworkInspector } from "./views/DependencyNetwork.js";
import { Usage } from "./views/Usage.js";
import { ReportsView } from "./views/ReportsView.js";
import { CreditsView } from "./views/CreditsView.js";
import { ProjectMonitor } from "./views/ProjectMonitor.js";
import { SettingsView, type SavedProfile } from "./views/SettingsView.js";
import { buildTreeNodesFromScanEnvelope } from "./tree-adapter.js";
import { buildWhyInstalledFromEnvelope } from "./graph-adapter.js";
import { ScanSetup } from "./views/ScanSetup.js";
import { ScanProgress } from "./views/ScanProgress.js";
import { useNetworkSession } from "./network.js";
import { NetworkView } from "./views/NetworkView.js";
import "./styles/demo.css";
import "./styles/v2.css";

type NavViewId =
  | "network"
  | "portfolio"
  | "overview"
  | "dependencies"
  | "findings"
  | "upgrade"
  | "compare"
  | "reports"
  | "settings"
  | "credits";

export interface AppProps {
  bridge?: DesktopBridge;
}

function parseInitialDevFlag(name: string): string | null {
  if (!import.meta.env.DEV || typeof window === "undefined") return null;
  return new URLSearchParams(window.location.search).get(name);
}

const readProfiles=()=>invoke<SavedProfile[]>("list_ai_profiles");

export function App({ bridge = tauriBridge }: AppProps) {

  const [info, setInfo] = useState<AppInfo | null>(null);
  const [infoError, setInfoError] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const param = parseInitialDevFlag("theme");
    if (param === "light" || param === "dark" || param === "system") return param;
    const saved = localStorage.getItem("radar.theme");
    return saved === "system" || saved === "light" ? saved : "dark";
  });

  useEffect(()=>{localStorage.setItem("radar.theme",theme);},[theme]);
  const [prepared,setPrepared]=useState<PreparedProject>();
  const [preparing,setPreparing]=useState<PreparationProgress>();
  const [progress,setProgress] = useState<ProgressEvent | null>(null);
  const [savedView,setSavedView] = useState(false);
  const projectBranch=useProjectTree();
  const [recentProjects, setRecentProjects] = useState<ProjectListItem[]>([]);
  const [activeProjectKey, setActiveProjectKey] = useState<string | null>(null);
  const [loadingProject,setLoadingProject]=useState<string|null>(null);
  const [activeProjectName, setActiveProjectName] = useState<string | null>(null);
  const [activeRootExists, setActiveRootExists] = useState<boolean>(true);
  const [epss,setEpss]=useState<EpssCatalog>();
  const [kev, setKev] = useState<KevCatalog>();
  const [scanMode, setScanMode] = useState<ScanModeKey>("authorized_online");
  const [monitorEpoch,setMonitorEpoch]=useState(0);
  const [checkInstalled, setCheckInstalled] = useState(false);
  const [scanning, setScanning] = useState<boolean>(false);
  const [activeJobId, setActiveJobId] = useState<string | null>(null);
  const [projectError, setProjectError] = useState<string | null>(null);
  const [statusFilter, setStatusFilter] = useState<"all" | "unresolved" | "excluded">("all");
  const [selectedTreePathId, setSelectedTreePathId] = useState<string | null>(null);
  const [explorerMode, setExplorerMode] = useState<"tree" | "graph">(
    "tree",
  );
  const [whyTargetOccId, setWhyTargetOccId] = useState<string | null>(
    () => parseInitialDevFlag("why"),
  );
  const [whyMaxPaths, setWhyMaxPaths] = useState<number>(6);
  const [selectedFindingId, setSelectedFindingId] = useState<string | null>(null);
  const requestGenRef = useRef<number>(0);

  const github=activeProjectKey?.startsWith("github_")??false;
  const hasOpenProject = activeProjectKey !== null;
  const [activeNav, setActiveNav] = useState<NavViewId>(() => {
    const view = parseInitialDevFlag("view");
    if (
      view === "overview" ||
      view === "dependencies" ||
      view === "findings" ||
      view === "upgrade" ||
      view === "compare" ||
      view === "reports" ||
      view === "network" ||
      view === "settings" ||
      view === "credits"
    ) {
      return view;
    }
    return "overview";
  });
  const [inspectorOpen, setInspectorOpen] = useState<boolean>(() =>
    typeof window === "undefined" ? true : window.innerWidth >= 960,
  );

  const [scanEnvelope, setScanEnvelope] = useState<ProtocolEnvelope<ScanReport> | null>(null);
  const networkVisible=activeNav==="network";
  const network=useNetworkSession(networkVisible);
  const [announcement, setAnnouncement] = useState<string>("");

  const [searchQuery, setSearchQuery] = useState<string>("");
  const [scopeFilter, setScopeFilter] = useState<"all" | "Runtime" | "Dev / CI">("all");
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

  // Persist filters per real project whenever search/scope/mode changes.
  useEffect(() => {
    if (!activeProjectKey || !bridge.saveProjectFilters) return;
    const filtersJson = JSON.stringify({ searchQuery, scopeFilter, statusFilter });
    void bridge.saveProjectFilters(activeProjectKey, scanMode, filtersJson);
  }, [activeProjectKey, scanMode, searchQuery, scopeFilter, statusFilter, bridge]);

  // Platform Find shortcut (Cmd/Ctrl+F) focuses search inside Dependencies view.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f") {
        if (activeNav === "dependencies" && searchRef.current) {
          event.preventDefault();
          searchRef.current.focus();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeNav]);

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

  const [reviewRevision,setReviewRevision]=useState(0);
  const reviews=useReviews(activeNav==="findings"?scanEnvelope?.scanId:undefined,reviewRevision);
  const findingRows: readonly FindingTableRow[] = useMemo(() => {
    if (!scanEnvelope) return [];
    const occurrences = new Map(scanEnvelope.payload.occurrences.map(o=>[o.id,o]));
    const listed = new Set(kev?.ids);
    const advById = new Map(scanEnvelope.payload.advisories.map((a) => [a.id, a]));
    return scanEnvelope.payload.findings.map((f) => {
      const adv = advById.get(f.advisoryId);
      const sevLabel = severity(f);
      const score = f.severity.state === "known" ? f.severity.score : undefined;
      const sevRank = score ?? { Critical:9, High:7, Medium:4, Low:0.1, None:0, Unknown:-1 }[sevLabel];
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
              : scopes.has("dev") || scopes.has("build") ? "Dev / CI" : scopes.has("peer") ? "Peer" : "Unknown";
      const probabilities = [f.advisoryId,...f.aliases].flatMap(id=>{
        const value=epss?.scores[id];
        return typeof value==="number" ? [value] : [];
      });
      const workspaces = findingWorkspaces(f,occurrences);
      const fixedVersion = fixFor(f) ?? null;
      return {
        id: f.id,
        reviews:reviews?.items.filter(item=>item.findingId===f.id)??[],
        packageName: f.canonicalPackage,
        version: f.affectedVersions.join(", ") || "unknown",
        advisoryId: f.advisoryId,
        aliases: f.aliases,
        workspace: workspaces.join(", "),
        workspaces,
        impact: f.evidenceState,
        severityLabel: sevLabel,
        severityScore: score,
        severityRank: sevRank,
        pathCount: f.affectedPaths.length + f.unknownPaths.length,
        fixedVersion,
        scope,
        forecast:epss ? (probabilities.length ? (Math.max(...probabilities)*100).toFixed(2)+"%" : "Unavailable")+
          " · "+epss.date+(epss.stale?" · stale":"") : null,
        kevListed: kev ? [f.advisoryId, ...f.aliases].some(id=>listed.has(id)) : null,
        kevStale: kev?.stale ?? false,
        coverageComplete: scanEnvelope.coverage.complete,
        directParents: parents,
        summary: adv?.summary ?? "No upstream summary recorded.",
      };
    });
  }, [scanEnvelope, kev, epss,reviews]);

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
      severityLabel: f ? severityDetail(f) : row.severityLabel,
      selectedPath: firstPath ? firstPath.steps.join(" → ") : row.packageName,
      installedVersionLabel:
        f?.localInstallationState === "drift_detected"
          ? "Installed copy differs from lockfile"
          : f?.localInstallationState === "matches_lockfile"
            ? "Matches lockfile"
            : f?.localInstallationState === "missing"
              ? "Not found in the checked locations"
              : f?.localInstallationState === "unknown" ? "Incomplete installation evidence" : "Not checked (lockfile-only evidence)",
      affectedRange: row.fixedVersion ? `Candidate ${row.fixedVersion} · Recheck required` : "Not specified by source",
      conditions: row.summary,
      affectedProcess: row.scope === "Unknown" ? "Dependency scope is unknown" : row.scope + " dependency path",
      remainingUnknowns: [
        ...(f?.unknowns ?? []),
        ...(!scanEnvelope.coverage.complete
          ? [`Incomplete coverage (${scanEnvelope.coverage.checkedCount} of ${lookupCounts(scanEnvelope.coverage).total} checked).`]
          : []),
        "Runtime call-path reachability has not been established.",
      ],
      datedIntelligence: [],
      nextReviewAction:
        row.impact === "unverified"
          ? "Retry the missing lookup before closing this finding."
          : row.fixedVersion
            ? `Review the direct parent path (${row.directParents.join(", ") || "direct dependency"}) before updating.`
            : "No verified fix recorded; inspect the upstream advisory.",
      validatedReferences: adv?.references.map((r) => r.url) ?? [],
      localOnlyEquivalentNote: "Generated locally by deterministic rules with zero AI or outbound calls.",
      severityVsUseNote:
        "Source severity rates theoretical impact only. Lockfile presence or version mismatch does NOT prove runtime reachability, active exploitation, or machine compromise.",
    };
  }, [scanEnvelope, activeNav, findingRows, selectedFindingId]);

  const affectedCount = scanEnvelope?.payload.counts.advisoryGroups;
  const affectedRouteCount = scanEnvelope?.payload.counts.affectedRoutes ?? 0;
  const navBadge = typeof affectedCount === "number" ? affectedCount : undefined;

  const navItems: readonly NavItem[] = useMemo(
    () => [
      { id: "overview", label: "Overview", icon: <OverviewIcon size={16} /> },
      { id: "dependencies", label: "Dependencies", icon: <DependenciesIcon size={16} /> },
      {
        id: "findings",
        label: "Findings",
        icon: <FindingsIcon size={16} />,
        badge: navBadge,
      },
      { id: "compare", label: "Compare", icon: <CompareIcon size={16} /> },
      { id: "portfolio", label: "Project", icon: <PackageIcon size={16} /> },
      { id: "network", label: "Network", icon: <NetworkIcon size={16} /> },
      { id: "reports", label: "Reports", icon: <ReportsIcon size={16} /> },
      { id: "settings", label: "Settings", icon: <SettingsIcon size={16} />, footer: true },
      { id: "credits", label: "About & Credits", icon: <InfoIcon size={16} />, footer: true },
    ],
    [navBadge],
  );

  function assertRealScan(env: ProtocolEnvelope<ScanReport>, key?: string) {
    if (env.payload.scan.isSample || env.payload.scan.mode === "demo_fixture" ||
        env.coverage.sources.some(s => s.isSample) || (key && env.payload.scan.projectKey !== key)) {
      throw new Error("Scan response does not match the selected project. Reopen the folder.");
    }
  }

  async function addProject(source:ProjectSourceInput){
    if(scanning)return;
    const generation=++requestGenRef.current;
    const id=crypto.randomUUID();
    setScanning(true);
    setProgress(null);
    setPreparing({message:"Preparing project…",completed:0,total:null});
    setActiveJobId(id);
    setProjectError(null);
    try{
      const preview=await bridge.prepareProject?.(source,id,event=>{
        if(generation===requestGenRef.current)setPreparing(event);
      });
      if(generation!==requestGenRef.current)return;
      if(!preview)throw new Error("Open the desktop app to add a project.");
      setActiveProjectKey(null);
      setActiveProjectName(null);
      setScanEnvelope(null);
      setCheckInstalled(false);
      setPrepared(preview);
      if(preview.key!==activeProjectKey)setScanMode("authorized_online");
      setActiveNav("overview");
      setAnnouncement("Project ready. Choose a scan mode.");
      void refreshProjects();
    }catch(e){
      if(generation===requestGenRef.current)setProjectError(e instanceof Error?e.message:String(e));
    }finally{
      if(generation===requestGenRef.current){setScanning(false);setPreparing(undefined);setActiveJobId(null);}
    }
  }

  async function runScan(target:{key:string;name:string;setup?:PreparedProject}, scheduledScan?:string) {
    if (scanning) return;
    const gen = ++requestGenRef.current;
    const jobId = crypto.randomUUID();
    let sequence = 0;
    let scanId: string | undefined;
    const onProgress = (event: ProgressEvent) => {
      if (gen !== requestGenRef.current || event.sequence <= sequence ||
          !event.schemaVersion.startsWith("1.") || (scanId && event.scanId !== scanId)) return;
      sequence = event.sequence;
      scanId = event.scanId;
      setProgress(event);
    };
    setProgress(null);
    setScanning(true);
    setActiveJobId(jobId);
    setProjectError(null);
    setAnnouncement("Starting repository scan.");
    try {
      const env = target.setup
        ? await bridge.scanPrepared?.(target.setup,scanMode,checkInstalled,jobId,onProgress)
        : await bridge.refreshProject?.(target.key,jobId,onProgress,checkInstalled,scheduledScan);
      if (gen !== requestGenRef.current) return;
      if (!env) throw new Error("Open the native desktop app to scan a local folder.");
      if (env.status === "canceled") return;
      if (env.status === "failed" || (scanId && env.scanId !== scanId)) throw new Error("Scan failed. Reopen the selected folder.");
      assertRealScan(env,target.key);
      setPrepared(undefined);
      const scan = env.payload.scan;
      setActiveProjectName(target.name || scan.projectName);
      setActiveProjectKey(scan.projectKey);
      setScanMode(scan.mode === "offline_index" ? "offline_index" : "authorized_online");
      setActiveRootExists(true);
      setScanEnvelope(env);
      setSavedView(false);
      if (scheduledScan) { setAnnouncement("Scheduled scan finished."); void refreshProjects(); return; }
      setSelectedTreePathId(null);
      setWhyTargetOccId(null);
      setSelectedFindingId(null);
      setSearchQuery("");
      setScopeFilter("all");
      setStatusFilter("all");
      setActiveNav("overview");
      setAnnouncement(`${env.payload.occurrences.length} nodes and ${env.payload.edges.length} dependency relationships. ${env.coverage.checkedCount} versions checked for advisories.`);
      void refreshProjects();
    } catch (err) {
      if (gen === requestGenRef.current) setProjectError(err instanceof Error ? err.message : String(err));
    } finally {
      if (gen === requestGenRef.current) {
        setScanning(false);
        setProgress(null);
        setActiveJobId(null);
      }
    }
  }

  const rescan = () => {
    if(!activeProjectKey)return;
    if(scanEnvelope?.payload.scan.mode==="local_only")void addProject({saved:activeProjectKey});
    else void runScan({key:activeProjectKey, name:activeProjectName ?? ""});
  };

  const handleSelectRealProject = async (projectKey: string, keepView=false) => {
    if (scanning || !bridge.loadProjectSnapshot) return;
    const gen = ++requestGenRef.current;
    setLoadingProject(keepView ? projectKey : null);
    setScanning(false);
    setActiveJobId(null);
    setProjectError(null);
    try {
      const loaded = await bridge.loadProjectSnapshot(projectKey);
      if (gen !== requestGenRef.current) return;
      if (loaded.projectKey !== projectKey) throw new Error("Saved project identity does not match.");
      if (loaded.snapshot) assertRealScan(loaded.snapshot, projectKey);
      setCheckInstalled(false);
      setPrepared(undefined);
      setSavedView(true);
      setActiveProjectKey(loaded.projectKey);
      setSelectedFindingId(null);
      setInspectorOpen(keepView && activeNav==="findings" && window.innerWidth>=960);
      setWhyTargetOccId(null);
      setSelectedTreePathId(null);
      setActiveProjectName(loaded.displayName);
      setActiveRootExists(loaded.rootExists);
      setScanMode(
        loaded.scanMode === "offline_index" ? "offline_index" : "authorized_online",
      );
      setScanEnvelope(loaded.snapshot);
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
      if(!keepView)setActiveNav("overview");
      else if(activeNav==="upgrade")setActiveNav("findings");
      setAnnouncement(`Opened project ${loaded.displayName}.`);
    } catch (err: unknown) {
      if (gen !== requestGenRef.current) return;
      setProjectError(err instanceof Error ? err.message : "Failed to load project snapshot.");
    } finally {
      setLoadingProject(current=>current===projectKey?null:current);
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
        setCheckInstalled(false);
        setActiveProjectKey(null);
        setActiveProjectName(null);
        setScanEnvelope(null);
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
    setPreparing(undefined);
    setAnnouncement("Scan canceled. Previous snapshot was preserved.");
    setProgress(null);
  };

  const graphMode=activeNav==="dependencies" && explorerMode==="graph" && !whyGraphData;
  const selectedNode=liveTreeSlice?.nodes.find(n=>n.pathId===selectedTreePathId);
  const showInspector=!!scanEnvelope && !loadingProject && hasOpenProject && (activeNav==="findings" || activeNav==="dependencies");
  function openGraph(query="",pathId:string|null=null) {
    setSearchQuery(query);
    setSelectedTreePathId(pathId);
    setWhyTargetOccId(null);
    setExplorerMode("graph");
    setInspectorOpen(Boolean(pathId));
    setActiveNav("dependencies");
  }

  // Inspector follows docs/design/UI.md ordering strictly.
  const inspectorContent = (() => {
    if (!hasOpenProject) return null;
    if (graphMode && liveTreeSlice && scanEnvelope) {
      if (!selectedNode) return <p>Select a package in the network to inspect its paths.</p>;
      const occ=scanEnvelope.payload.occurrences.find(o=>o.id===selectedNode.occurrenceId);
      return <NetworkInspector scan={scanEnvelope} node={selectedNode} nodes={liveTreeSlice.nodes}
        selectedFindingId={selectedFindingId} onFinding={setSelectedFindingId}
        onUpgrade={id=>{setSelectedFindingId(id);setActiveNav("upgrade");}} onSettings={()=>setActiveNav("settings")}>
        {activeProjectKey && !github && occ?.ecosystem==="npm" && occ.relativeLocator &&
          <Usage key={selectedNode.pathId} projectKey={activeProjectKey} name={selectedNode.alias??selectedNode.canonicalName}/>}
      </NetworkInspector>;
    }
    if (activeNav === "dependencies" && liveTreeSlice) {
      const node = liveTreeSlice.nodes.find((item) => item.pathId === selectedTreePathId) ?? liveTreeSlice.nodes[0];
      if (!node) return <p>No dependency selected.</p>;
      const occurrence = scanEnvelope?.payload.occurrences.find((item) => item.id === node.occurrenceId);
      return (
        <><dl className="demo-inspector-dl" style={{ overflowWrap: "anywhere" }}>
          <dt>Package</dt><dd>{node.canonicalName} · {node.version}</dd>
          {node.alias && <><dt>Alias</dt><dd>{node.alias}</dd></>}
          <dt>Scope</dt><dd>{node.scope}</dd>
          <dt>Workspace</dt><dd>{node.workspace}</dd>
          {node.sourceLocator && <><dt>Source</dt><dd>{node.sourceLocator}{node.sourceLineSpan && `:${node.sourceLineSpan[0]}`}</dd></>}
          {occurrence?.relativeLocator && <><dt>Locator</dt><dd>{occurrence.relativeLocator}</dd></>}
          {!node.advisoryIds.length && <><dt>Advisories</dt><dd>No verified advisory evidence</dd></>}
        </dl>
        {scanEnvelope && <DependencyActions key={scanEnvelope.scanId+node.occurrenceId} scan={scanEnvelope} occurrenceId={node.occurrenceId}/>}
        {activeProjectKey && !github && occurrence?.ecosystem === "npm" && occurrence.relativeLocator &&
          <Usage key={`${scanEnvelope?.scanId}:${node.pathId}`} projectKey={activeProjectKey} name={node.alias ?? node.canonicalName} />}
        </>
      );
    }

    if (activeFindingDetail) {
      return <RiskInspector detail={activeFindingDetail} />;
    }

    return <p>Select a dependency or finding to inspect its evidence.</p>;
  })();

  const toolbarPrimary = scanning ? (
    <Button variant="secondary" onClick={handleCancelScan}>Cancel scan</Button>
  ) : hasOpenProject && !loadingProject && !prepared && !!scanEnvelope && activeNav !== "portfolio" ? (
    <Button variant="primary" onClick={rescan} disabled={!activeRootExists}>
      <RescanIcon size={17}/> {github ? "Refresh GitHub" : "Rescan"}
    </Button>
  ) : undefined;

  const inputs = Object.keys(scanEnvelope?.payload.scan.lockfileHashes ?? {});
  const lockfiles = inputs.filter(path => !/(^|\/)package\.json$/.test(path));
  const statusLeft = !hasOpenProject ? (
    <span>OSV checks require project approval</span>
  ) : scanEnvelope?.payload.scan.mode === "local_only" ? (
    <span>{scanEnvelope.coverage.complete ? "Local inventory" : "Partial inventory"} · Advisory data has not been checked</span>
  ) : !scanEnvelope?.coverage.complete ? (
    <>
      <span style={{ display: "inline-flex", alignItems: "center", gap: "6px", color: "var(--radar-warning)", fontWeight: 600 }}>
        <span className="demo-status-dot" style={{ background: "var(--radar-warning)" }} />
        Partial coverage
      </span>
      <span>
        {scanEnvelope?.coverage.checkedCount ?? 0} of {scanEnvelope ? lookupCounts(scanEnvelope.coverage).total : 0} lookup keys checked
      </span>
    </>
  ) : (
    <>
      <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
        <span className="demo-status-dot" style={{ background: "var(--radar-success)" }} />
        Scan complete
      </span>
      <span>
        {affectedRouteCount === 0
          ? scanEnvelope.payload.findings.some(f=>f.evidenceState==="affected")
            ? "Affected packages · route details unavailable"
            : "No remaining affected paths in this lockfile"
          : `${affectedRouteCount} affected path(s) in scope`}
      </span>
    </>
  );

  const monitor = !prepared && activeProjectKey && scanEnvelope && activeRootExists && !github && bridge===tauriBridge ?
    <ProjectMonitor key={activeProjectKey+monitorEpoch} projectKey={activeProjectKey} scanId={scanEnvelope.scanId}
      online={scanMode==="authorized_online"} busy={scanning || !!loadingProject} settings={activeNav==="settings"}
      refresh={()=>void runScan({key:activeProjectKey,name:activeProjectName??""},scanEnvelope.scanId)}/> : undefined;
  const browsing=activeNav==="dependencies" || activeNav==="findings";
  const projectPicker=(hasOpenProject || browsing || prepared) && (
      <select title="Switch project" aria-label="Switch project" value={loadingProject??activeProjectKey??""}
        disabled={scanning || !bridge.loadProjectSnapshot || !recentProjects.length}
        onChange={e=>void handleSelectRealProject(e.target.value,activeNav!=="portfolio")}>
        <option value="" disabled>Choose a project</option>
        {activeProjectKey && !recentProjects.some(p=>p.projectKey===activeProjectKey) &&
          <option value={activeProjectKey}>{activeProjectName}</option>}
        {recentProjects.map(p=><option key={p.projectKey} value={p.projectKey}>
          {p.displayName}{p.projectKey.startsWith("github_")?" · GitHub":" · Local"}
          {!p.rootExists?" · Root missing":!p.lastScan?" · Not scanned":""}
        </option>)}
      </select>
  );
  const projectPrompt=scanEnvelope && !scanning && !loadingProject &&
    <ProjectPatchPrompt key={scanEnvelope.scanId} scan={scanEnvelope}/>;
  const renderMainContent = () => {
    if(networkVisible)return <NetworkView monitor={network}/>;
    if (scanning && (activeNav === "overview" || activeNav === "portfolio")) return null;

    if(loadingProject)return <p role="status">Loading saved scan…</p>;
    if(browsing && !scanEnvelope){
      return <div className="v2-tree">
        <div className="net-heading"><h1>{activeNav==="findings"?"Findings":"Dependencies"}</h1></div>
        {activeProjectKey ?
          <EmptyState title="No saved scan" description="Select a scan mode to check this project."
            action={<Button disabled={scanning||!activeRootExists} onClick={()=>void addProject({saved:activeProjectKey})}>Set up scan</Button>}/> :
          <EmptyState title={recentProjects.length?"Choose a project":"No projects yet"}
            description="Select a project above to browse its last saved scan, or add a project."
            action={<Button onClick={()=>setActiveNav("portfolio")}>Manage projects</Button>}/>}
      </div>;
    }
    if(prepared && !["portfolio","settings","credits"].includes(activeNav)) {
      return <ScanSetup key={prepared.id} project={prepared} mode={scanMode} onMode={setScanMode}
        installed={checkInstalled} onInstalled={setCheckInstalled}
        onSettings={()=>setActiveNav("settings")}
        onScan={()=>void runScan({key:prepared.key,name:prepared.name,setup:prepared})}
        onBack={()=>{setPrepared(undefined);setProjectError(null);setActiveNav("portfolio");}}/>;
    }

    if (activeNav === "portfolio") {
      return <Portfolio branch={projectBranch} onAdd={source=>void addProject(source)} epss={epss} setEpss={setEpss} kev={kev} setKev={setKev} onOpen={key => void handleSelectRealProject(key)} onProjects={()=>{
        ++requestGenRef.current;
        setPrepared(undefined);
        setCheckInstalled(false);
        setScanMode("authorized_online");
        setActiveProjectKey(null);
        setActiveProjectName(null);
        setScanEnvelope(null);
        setWhyTargetOccId(null);
        setActiveNav("overview");
        void refreshProjects();
      }} />;
    }

    if (activeNav === "credits") {
      return <CreditsView info={info} />;
    }

    if (activeNav === "settings") {
      return (
        <SettingsView monitoring={github ? "GitHub imports refresh only when you request it." : monitor} readProfiles={bridge===tauriBridge?readProfiles:undefined}
          theme={theme}
          onThemeChange={setTheme}
          activeProjectName={activeProjectName}
          onClearCache={async () => { await invoke("clear_advisory_cache"); }}
          onResetSettings={async () => {
            await invoke("reset_app_settings");
            setMonitorEpoch(v=>v+1);
            if (activeProjectKey) await invoke("portfolio_consent", {key:activeProjectKey, keys:[]});
            setScanMode("authorized_online");
          }}
          onRevokeConsent={activeProjectKey ? async () => {
            await invoke("portfolio_consent", {key:activeProjectKey, keys:[]});
            setScanMode("authorized_online");
          } : undefined}
          onApplyRetention={activeProjectKey ? async keepLatest => {
            await invoke("apply_scan_retention",{projectKey:activeProjectKey,keepLatest});
          } : undefined}
          onVault={async(profileId,baseUrl,operation)=>{await invoke("provider_vault",{profileId,baseUrl,operation});}}
          onSaveAiKey={async (profileId,baseUrl,modelId,rawSecret)=>{
            await invoke("configure_session_provider",{profileId,baseUrl,modelId,rawSecret});
          }}
          onDeleteAiKey={async profileId=>{await invoke("delete_ai_secret",{profileId});}}
          onTestAiConnection={async (profileId,baseUrl)=>{
            await invoke("test_saved_origin",{profileId,baseUrl});
          }}
          onRemoveActiveProject={
            activeProjectKey ? () => void handleRemoveProject(activeProjectKey) : undefined
          }
        />
      );
    }

    if (!hasOpenProject) {
      return (
        <ProjectsHome
          recentProjects={recentProjects}
          scanning={scanning}
          error={projectError}
          onAdd={source=>void addProject(source)}
          onRescan={project => project.scanMode==="local_only" ? void addProject({saved:project.projectKey}) : void runScan({key:project.projectKey,name:project.displayName})}
          onSelectProject={(key) => void handleSelectRealProject(key)}
          onRelocateProject={(key, newPath) => void handleRelocateProject(key, newPath)}
          onRemoveProject={(key) => void handleRemoveProject(key)}
        />
      );
    }

    if (!scanEnvelope) {
      return <EmptyState title="No saved scan" description="Rescan this project to read its dependency files." />;
    }

    if (activeNav === "overview") {
      return (
        <OverviewView
          envelope={scanEnvelope}
          onManageFeeds={()=>setActiveNav("settings")}
          savedView={savedView}
          onRescan={rescan}
          scanning={scanning}
          onPick={finding=>{
            setSelectedFindingId(finding.id);
            const node=liveTreeSlice?.nodes.find(n=>finding.affectedOccurrenceIds.includes(n.occurrenceId));
            if(node) openGraph(finding.canonicalPackage,node.pathId);
            else {setActiveNav("findings");setInspectorOpen(true);}
          }}
          onInspectPackage={name=>openGraph(name)}
          onSeeAll={()=>{setActiveNav("findings");setInspectorOpen(true);}}
          rootExists={activeRootExists}
          onReviewFindings={() => {
            setActiveNav("findings");
            setInspectorOpen(true);
          }}
          onViewDependencies={() => {
            setStatusFilter("all");
            setWhyTargetOccId(null);
            setExplorerMode("tree");
            setInspectorOpen(window.innerWidth>=960);
            setActiveNav("dependencies");
          }}
          gapFilter={statusFilter}
          setGapFilter={setStatusFilter}
        />
      );
    }

    if (activeNav === "dependencies" || activeNav === "findings") {
      if (activeNav === "dependencies" && whyGraphData) {
        return (
          <div style={{ maxWidth: "960px" }}>
            <div className="net-heading"><h1 className="demo-heading">Why installed?</h1>{projectPrompt}</div>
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
              <div className="net-heading"><h1 className="demo-heading">Findings</h1>{projectPrompt}</div>
              <p className="demo-subtitle" style={{ marginBottom: 0 }}>
                Sortable advisory matches and unverified lookups. Severity is kept separate from evidence of actual use.
              </p>
            </div>
            {activeRow?.impact === "affected" && (
              <div><Button variant="secondary" onClick={()=>{setSelectedFindingId(activeRow.id);setActiveNav("upgrade");}}>Review fixes</Button></div>
            )}
            {reviews?.failed && <p role="alert">Review status unavailable. Reopen Findings to retry.</p>}
            <FindingsTable key={scanEnvelope.scanId}
              rows={findingRows}
              selectedId={activeRow?.id ?? null}
              onSelect={(row) => {
                setSelectedFindingId(row.id);
                setInspectorOpen(true);
              }}
            />
            {activeRow?.impact==="affected" && <FindingAssistant key={"ai:"+scanEnvelope.scanId+activeRow.id}
              scanId={scanEnvelope.scanId} findingId={activeRow.id}
              versions={scanEnvelope.payload.findings.find(f=>f.id===activeRow.id)?.affectedVersions??[]}/>}
            {activeRow && <SavedReview key={scanEnvelope.scanId + activeRow.id}
              report={scanEnvelope.payload} findingId={activeRow.id} onChange={()=>setReviewRevision(n=>n+1)}/>}
          </div>
        );
      }

      const explorerTabs=(
        <div className="v2-tabs" role="group" aria-label="Dependency view mode">
          <button aria-pressed={explorerMode==="tree"} onClick={()=>{setExplorerMode("tree");setInspectorOpen(window.innerWidth>=960);}}>Tree</button>
          <button aria-pressed={explorerMode==="graph"} onClick={()=>openGraph(searchQuery)}><DependenciesIcon size={15}/> Graph</button>
        </div>
      );
      if(graphMode && liveTreeSlice && scanEnvelope){
        return <div className="net-page">
          <div className="net-heading"><h1>Dependencies</h1>{projectPrompt}{explorerTabs}</div>
          <DependencyNetwork key={scanEnvelope.scanId} nodes={liveTreeSlice.nodes} envelope={scanEnvelope}
            selected={inspectorOpen?selectedNode:undefined} query={searchQuery} onQuery={setSearchQuery}
            searchRef={searchRef} truncated={liveTreeSlice.truncated}
            onPick={node=>{setSelectedTreePathId(node.pathId);setInspectorOpen(true);}} />
        </div>;
      }
      if (activeNav === "dependencies" && liveTreeSlice) {
        return (
          <div className="v2-tree">
            <div className="net-heading"><h1>Dependencies</h1>{projectPrompt}{explorerTabs}</div>
            <DependencyTree key={scanEnvelope.scanId}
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

    }

    if (activeNav === "compare" && activeProjectKey) {
      return <HistoryCompare key={scanEnvelope.scanId} projectKey={activeProjectKey} target={scanEnvelope.scanId} files={inputs} />;
    }
    if (activeNav === "upgrade" && scanEnvelope) {
      return (
        <UpgradePlanView
          envelope={scanEnvelope}
          findingId={selectedFindingId}
          onOpenCompare={() => setActiveNav("compare")}
        />
      );
    }

    if (activeNav === "reports" && scanEnvelope) {
      return <ReportsView key={scanEnvelope.scanId} envelope={scanEnvelope} />;
    }

    return (
      <EmptyState
        title={activeNav === "upgrade" ? "Review fixes" : "Reports"}
        description={
          activeNav === "upgrade"
            ? "Open a project to review fixes by direct dependency."
            : "Open a project to preview and export default-redacted JSON or Markdown reports."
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
      projectName={networkVisible?"This device":prepared?.name ?? activeProjectName ?? undefined}
      navItems={navItems}
      activeNavId={activeNav==="upgrade" ? "findings" : activeNav}
      compactRail={graphMode && hasOpenProject}
      projectPicker={!networkVisible && projectPicker}
      onFind={hasOpenProject && !networkVisible ? value=>openGraph(value) : undefined}
      onSelectNav={id=>{
        if(id==="dependencies" || id==="findings")void refreshProjects();
        if(id==="dependencies")openGraph();
        else {setActiveNav(id as NavViewId);if(id==="findings")setInspectorOpen(window.innerWidth>=960);}
      }}
      toolbarTitle={networkVisible?"This device":loadingProject ? "Loading…" : prepared?.name ?? (activeProjectName
        ? [activeProjectName, lockfiles.length > 1 ? `${lockfiles.length} files` : lockfiles[0]].filter(Boolean).join(" / ")
        : "Choose a project")}
      toolbarMeta={
        networkVisible ? <StatusBadge tone="unknown">Local only</StatusBadge> : prepared ? <StatusBadge tone="unknown">Ready to scan</StatusBadge> : activeProjectKey ? (
          <StatusBadge tone={activeRootExists ? "unknown" : "warning"}>
            {activeRootExists
              ? github ? "GitHub" : scanMode === "offline_index" ? "Offline index" : "OSV online"
              : "Root missing"}
          </StatusBadge>
        ) : (
          <StatusBadge tone="unknown">{scanMode==="offline_index"?"Offline index":"OSV"}</StatusBadge>
        )
      }
      primaryAction={networkVisible && !scanning ? undefined : toolbarPrimary}
      inspectorTitle="Risk inspector"
      inspectorContent={showInspector?inspectorContent:undefined}
      inspectorOpen={inspectorOpen && showInspector}
      onInspectorOpenChange={setInspectorOpen}
      statusLeft={<>
        {network.session && !networkVisible && <div className="traffic-indicator">
          <button onClick={()=>setActiveNav("network")}>Network · {network.paused?"Paused":"Monitoring"}</button>
          <button onClick={network.stop}>Stop and clear</button>
        </div>}
        {networkVisible ? "Network preview · On this device only" :
          preparing ? "Preparing project" : scanning ? "Scan in progress" : prepared ? "Select a scan mode" : statusLeft}
      </>}
      statusRight={
        <span>
          {info ? <span data-testid="app-version">v{info.version}</span> : "Dependency Radar"}
        </span>
      }
      theme={theme}
      onThemeChange={setTheme}
    >
      <div className="sr-only" aria-live="polite" style={{ position: "absolute", width: "1px", height: "1px", overflow: "hidden", clip: "rect(0 0 0 0)" }}>
        {announcement}
      </div>
      {infoError && <p role="alert">{infoError}</p>}
      {(hasOpenProject || !!prepared || activeNav==="portfolio" || browsing) && projectError && <p role="alert">{projectError}</p>}
      {activeNav!=="settings" && monitor}
      {scanning && <ScanProgress event={preparing??progress}/>}
      {renderMainContent()}
    </AppShell>
  );
}
