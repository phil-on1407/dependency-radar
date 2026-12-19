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
  let lastRoot: string | undefined = host.workspaceRoot;

  const ensureBridge = (): CliBridge => {
    if (bridgeOverride) return bridgeOverride;
    const binPath = resolveBundledCliPath(context.extensionPath);
    return new CliBridge(binPath);
  };

  const clearAllDiagnostics = () => {
    diagnostics.clear();
  };

  const scanWorkspace = async (demoCase?: "A" | "B" | "C" | "D", cwdOverride?: string) => {
    const root = host.workspaceRoot;
    // Root switch clears stale diagnostics before running.
    if (host.workspaceRoot !== lastRoot) {
      clearAllDiagnostics();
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
      const args = demoCase
        ? ["demo", "scan", "--case", demoCase, "--format", "json"]
        : ["scan", "--path", host.workspaceRoot ?? ".", "--mode", "local-only", "--format", "json"];
      const envelope = await bridge.runEnvelope<ScanPayloadLike>(args, {
        ...(cwdOverride !== undefined ? { cwd: cwdOverride } : {}),
        signal: controller.signal,
        requiresTrust: !demoCase,
        workspaceTrusted: host.isWorkspaceTrusted,
      });

      if (controller.signal.aborted || root !== host.workspaceRoot) return;
      if (!envelope.scanId) throw new Error("Scan response is missing its identifier.");
      clearAllDiagnostics();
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
      const msg = err instanceof Error ? err.message : "Dependency Radar scan failed.";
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
    host.registerCommand("philonRadar.scanWorkspace", (demoCase?: unknown, cwdOverride?: unknown) =>
      scanWorkspace(
        demoCase === "A" || demoCase === "B" || demoCase === "C" || demoCase === "D" ? demoCase : undefined,
        typeof cwdOverride === "string" ? cwdOverride : undefined,
      ),
    ),
    host.registerCommand("philonRadar.whyInstalled", (pkg?: unknown, pathSummary?: unknown) => {
      const target = typeof pkg === "string" ? pkg : "Selected dependency";
      const pathText = typeof pathSummary === "string" ? pathSummary : "No logical path selected.";
      return openInspector(
        `Why installed: ${target}`,
        "Deterministic dependency path",
        "Local-only evidence",
        "Path membership comes strictly from lockfile graph data.",
        [pathText],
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
        host.showInformationMessage("Use Compare in Dependency Radar Desktop to compare saved repository scans.");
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
      clearAllDiagnostics();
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
