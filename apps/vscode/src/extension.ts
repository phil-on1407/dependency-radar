import { configureEditorKey,explainFinding } from "./editor-assistant.js";
import { CliBridge, resolveBundledCliPath } from "./cli-bridge.js";
import {
  CREATOR_NAME,
  CREATOR_URL,
  FindingsTreeProvider,
  SUPPORT_URL,
  buildDiagnosticsByFile,
  renderInspectorHtml,
  type ScanPayloadLike,
} from "./views.js";
import type { EditorHostApi, ExtensionContextLike } from "./vscode-api.js";

export interface ActivatedExtension {
  treeProvider: FindingsTreeProvider;
  dispose(): void;
}

export function activateWithHost(
  context: ExtensionContextLike,
  host: EditorHostApi,
  bridgeOverride?: CliBridge,
): ActivatedExtension {
  const treeProvider = new FindingsTreeProvider();
  treeProvider.setEmpty("Local-only · Run Scan Workspace to inspect dependencies.");

  const diagnostics = host.createDiagnosticCollection("philon-radar");
  let activeAbort: AbortController | null = null;
  let complete=false;
  let previous:ScanPayloadLike|undefined;
  let current:ScanPayloadLike|undefined;
  let lastRoot: string | undefined = host.workspaceRoot;

  const ensureBridge = (): CliBridge => {
    if (bridgeOverride) return bridgeOverride;
    const binPath = resolveBundledCliPath(context.extensionPath);
    return new CliBridge(binPath);
  };

  const clearAllDiagnostics = () => {
    diagnostics.clear();
  };

  const scanWorkspace = async (demoCase?: "A" | "B" | "C" | "D", cwdOverride?: string,mode:"local_only"|"authorized_online"|"offline_index"="local_only") => {
    const root = host.workspaceRoot;
    // Root switch clears stale diagnostics before running.
    if (host.workspaceRoot !== lastRoot) {
      clearAllDiagnostics();
      previous=current=undefined;
      treeProvider.setEmpty("Choose a scan for this folder.");
      lastRoot = host.workspaceRoot;
    }
    if (!demoCase && !host.isWorkspaceTrusted) {
      host.showWarningMessage(
        "Workspace is not trusted. Grant Workspace Trust before scanning local project files.",
      );
      treeProvider.setEmpty("Blocked: grant Workspace Trust to scan this repository.");
      return;
    }
    if (!demoCase && !host.workspaceRoot) {
      host.showWarningMessage("Open a workspace folder before running Scan Workspace.");
      return;
    }

    activeAbort?.abort();
    const controller = new AbortController();
    activeAbort = controller;

    try {
      const bridge = ensureBridge();
      let stdin:string|undefined;
      let selection=["local-only"];
      if(mode==="offline_index"){
        const path=await host.chooseOfflineIndex?.();
        if(!path || controller.signal.aborted || root!==host.workspaceRoot || !host.isWorkspaceTrusted)return;
        selection=["offline-index","--index",path];
      }
      if(mode==="authorized_online" && root){
        const preview=await bridge.runRaw(["consent-preview","--path",root],{
          requiresTrust:true,workspaceTrusted:host.isWorkspaceTrusted,signal:controller.signal,
        });
        if(preview.exitCode!==0)throw new Error("Cannot prepare an OSV preview.");
        const policy=JSON.parse(preview.stdout) as {projectKey:string;approvedKeys:string[];destination:string;revoked:boolean};
        if(policy.destination!=="https://api.osv.dev" || !policy.revoked || !policy.projectKey ||
          !Array.isArray(policy.approvedKeys) || policy.approvedKeys.some(k=>typeof k!=="string" || /[\r\n]/.test(k)))throw new Error("Invalid OSV preview.");
        if(controller.signal.aborted || root!==host.workspaceRoot || !host.isWorkspaceTrusted)return;
        if(!policy.approvedKeys.length){host.showInformationMessage("No exact public registry versions to check.");return;}
        const keys=await host.reviewKeys?.(policy.approvedKeys);
        if(!keys?.length || controller.signal.aborted || root!==host.workspaceRoot || !host.isWorkspaceTrusted)return;
        const allowed=new Set(policy.approvedKeys);
        if(keys.some(k=>!allowed.has(k)))throw new Error("Public versions changed. Review again.");
        stdin=JSON.stringify({...policy,approvedKeys:keys,revoked:false});
        selection=["online","--consent-file","-"];
      }
      const args = demoCase
        ? ["demo", "scan", "--case", demoCase, "--format", "json"]
        : ["scan", "--path", root ?? ".", "--mode", ...selection, "--format", "json"];
      const envelope = await bridge.runEnvelope<ScanPayloadLike>(args, {
        ...(stdin!==undefined?{stdin,timeoutMs:180000}:{}),
        ...(cwdOverride !== undefined ? { cwd: cwdOverride } : {}),
        signal: controller.signal,
        requiresTrust: !demoCase,
        workspaceTrusted: host.isWorkspaceTrusted,
      });

      if (controller.signal.aborted || root !== host.workspaceRoot || (!demoCase && !host.isWorkspaceTrusted)) return;
      if (!envelope.scanId) throw new Error("Scan response is missing its identifier.");
      clearAllDiagnostics();
      if (!demoCase) {
        if (envelope.payload.scan?.isSample || envelope.payload.scan?.mode!==mode) {
          throw new Error("Scan mode did not match the request.");
        }
        previous=current;
        current=envelope.payload;
        complete=envelope.coverage.complete;
      }
      treeProvider.setEnvelope(envelope);
      if (host.workspaceRoot) {
        const byFile = buildDiagnosticsByFile(host.workspaceRoot, envelope);
        for (const [filePath, items] of byFile.entries()) {
          diagnostics.set(filePath, items);
        }
      }
      host.showInformationMessage(
        envelope.coverage.complete
          ? "Dependency Radar scan completed."
          : "Dependency Radar scan completed with partial coverage (findings remain unverified).",
      );
    } catch (err: unknown) {
      if (controller.signal.aborted || root !== host.workspaceRoot) return;
      const msg = mode==="offline_index" ? "Offline scan failed. Choose a reviewed OSV SQLite index outside the workspace and check file access."
        : err instanceof Error ? err.message : "Dependency Radar scan failed.";
      clearAllDiagnostics();
      previous=current=undefined;
      host.showErrorMessage(msg);
      treeProvider.setEmpty(msg);
    } finally {
      if (activeAbort === controller) {
        activeAbort = null;
      }
    }
  };

  const openInspector = (title: string, subtitle: string, statusLabel: string, coverageNote: string, details: string[], unknowns: string[], isCredits = false) => {
    const panel = host.createWebviewPanel("philonRadar.inspector", title);
    panel.html = renderInspectorHtml({ title, subtitle, statusLabel, coverageNote, details, unknowns, isCredits });
    return panel;
  };

  const subs = [
    diagnostics,
    host.registerTreeDataProvider("philonRadar.findingsView", treeProvider),
    host.registerCommand("philonRadar.configureEditorKey",async()=>{
      if(!host.isWorkspaceTrusted)return host.showWarningMessage("A trusted workspace is required.");
      try{await configureEditorKey(host,context.secrets);}
      catch{host.showErrorMessage("Editor credential storage is unavailable.");}
    }),
    host.registerCommand("philonRadar.explainRisk",async()=>{
      const report=current,root=lastRoot;
      if(!root || !host.isWorkspaceTrusted || root!==host.workspaceRoot || report?.scan?.mode!=="authorized_online"){
        host.showInformationMessage("Run Review and Scan with OSV in a trusted local folder first.");return;
      }
      if(activeAbort){host.showInformationMessage("Wait for the current request or cancel it.");return;}
      const controller=new AbortController();
      activeAbort=controller;
      const valid=()=>!controller.signal.aborted && root===host.workspaceRoot && report===current && host.isWorkspaceTrusted;
      try{
        const answer=await explainFinding(host,context.secrets,ensureBridge(),report,complete,controller.signal,valid);
        if(valid() && answer)openInspector("AI risk explanation",answer.summary,"AI draft · Verify independently",
          "This explanation cannot change the scan outcome.",answer.details,answer.unknowns);
      }catch{if(valid())host.showErrorMessage("Unable to verify an explanation. Check the editor key, model and finding.");}
      finally{if(activeAbort===controller)activeAbort=null;}
    }),
    host.registerCommand("philonRadar.scanOnline",()=>scanWorkspace(undefined,undefined,"authorized_online")),
    host.registerCommand("philonRadar.scanOffline",()=>scanWorkspace(undefined,undefined,"offline_index")),
    host.registerCommand("philonRadar.scanWorkspace", (demoCase?: unknown, cwdOverride?: unknown) =>
      scanWorkspace(
        demoCase === "A" || demoCase === "B" || demoCase === "C" || demoCase === "D" ? demoCase : undefined,
        typeof cwdOverride === "string" ? cwdOverride : undefined,
      ),
    ),
    host.registerCommand("philonRadar.whyInstalled", (pkg?: unknown, pathSummary?: unknown, id?:unknown) => {
      const target = typeof pkg === "string" ? pkg : "Selected dependency";
      const pathText = typeof pathSummary === "string" ? pathSummary : "No logical path selected.";
      const details=[pathText];
      if (current && host.isWorkspaceTrusted && host.workspaceRoot===lastRoot && typeof id==="string"){
        const names=new Map(current.occurrences?.map(o=>[o.id,o.canonicalName]));
        for(const edge of current.edges??[]){
          if(edge.target.kind==="occurrence" && edge.target.id===id) {
            details.push("Requested by "+(names.get(edge.parentId)??"unknown")+" · "+edge.kind+" · "+edge.requestedRange);
          }
          if(details.length>50){details.push("Additional incoming edges omitted.");break;}
        }
        if(details.length===1)details.push("Parent information is unavailable in this inventory.");
      }
      return openInspector(
        `Why installed: ${target}`,
        "Deterministic dependency path",
        "Local-only evidence",
        "Path membership comes strictly from lockfile graph data.",
        details,
        ["Static dependency presence does not prove runtime reachability."],
      );
    }),
    host.registerCommand("philonRadar.openFinding", (pkg?: unknown, adv?: unknown, state?: unknown) => {
      const target = typeof pkg === "string" ? pkg : "Finding";
      const advId = typeof adv === "string" ? adv : "Unclassified";
      const st = typeof state === "string" ? state : "unverified";
      return openInspector(
        target,
        advId,
        st,
        "Technical evidence status is separate from severity and review decisions.",
        [`Advisory ID: ${advId}`, `Technical status: ${st}`],
        ["Confirm patch availability and release notes before upgrading."],
      );
    }),
    host.registerCommand("philonRadar.compareScans", async (fromCase?: unknown, toCase?: unknown, cwdOverride?: unknown) => {
      if (typeof fromCase !== "string" || typeof toCase !== "string") {
        if (host.isWorkspaceTrusted && host.workspaceRoot && lastRoot===host.workspaceRoot && current && previous) {
          const a=previous.scan?.lockfileHashes??{},b=current.scan?.lockfileHashes??{};
          const changed=[...new Set([...Object.keys(a),...Object.keys(b)])].filter(file=>a[file]!==b[file]);
          const packages=(scan:ScanPayloadLike)=>new Set(scan.occurrences?.filter(o=>o.relativeLocator)
            .map(o=>[o.ecosystem,o.canonicalName+"@"+(o.version.value??"unresolved"),o.workspace,o.relativeLocator].join(" · ")));
          const before=packages(previous),after=packages(current);
          const added=[...after].filter(key=>!before.has(key));
          const removed=[...before].filter(key=>!after.has(key));
          return openInspector("Compare local inventories","Two most recent workspace scans","Unverified",
            "Local inventory changes cannot establish a vulnerability fix.",
            [changed.length+" changed files",...changed.slice(0,30),added.length+" added occurrences",
              ...added.slice(0,50),removed.length+" removed occurrences",...removed.slice(0,50)],
            ["Lists show up to 30 files and 50 occurrences per direction. Use desktop history for advisory comparison."]);
        }
        host.showInformationMessage("Run two scans in the same trusted folder or use desktop history to compare saved repository scans.");
        return undefined;
      }
      const from = fromCase;
      const to = toCase;
      try {
        const bridge = ensureBridge();
        const env = await bridge.runEnvelope<{ overallOutcome?: string; sourceChanges?: string[]; localDriftNotes?: string[] }>(
          ["demo", "compare", "--from", from, "--to", to, "--format", "json"],
          cwdOverride && typeof cwdOverride === "string" ? { cwd: cwdOverride } : {},
        );
        return openInspector(
          `Compare ${from} → ${to}`,
          "Snapshot comparison",
          env.payload.overallOutcome ?? "unverified",
          env.coverage.complete
            ? "Target lookup coverage complete."
            : "Target coverage is incomplete; prior findings remain Unverified.",
          [...(env.payload.sourceChanges ?? []), ...(env.payload.localDriftNotes ?? [])],
          env.coverage.complete ? [] : ["Missing lookup cannot resolve or clear a finding."],
        );
      } catch (err: unknown) {
        const msg = err instanceof Error ? err.message : "Comparison failed.";
        host.showErrorMessage(msg);
        return undefined;
      }
    }),
    host.registerCommand("philonRadar.openCredits", () =>
      openInspector(
        "Dependency Radar — About & Credits",
        `${CREATOR_NAME} · ${CREATOR_URL}`,
        "Local-only · Free & Open Source",
        "No account, subscription, or AI key is required for ordinary dependency analysis.",
        [`Creator: ${CREATOR_NAME} (${CREATOR_URL})`, `Support voluntarily: ${SUPPORT_URL}`],
        [],
        true,
      ),
    ),
    host.registerCommand("philonRadar.cancelScan", () => {
      activeAbort?.abort();
      activeAbort = null;
      host.showInformationMessage("Canceled active Dependency Radar scan.");
    }),
    host.registerCommand("philonRadar.clearDiagnostics", () => {
      activeAbort?.abort();
      clearAllDiagnostics();
      previous=current=undefined;
      treeProvider.setEmpty("Diagnostics cleared.");
    }),
  ];

  context.subscriptions.push(...subs, { dispose: () => activeAbort?.abort() });

  return {
    treeProvider,
    dispose() {
      activeAbort?.abort();
      for (const s of subs) s.dispose();
    },
  };
}
