import { isAbsolute, normalize, resolve, sep } from "node:path";
import { randomBytes } from "node:crypto";
import type { ProtocolEnvelopeLike } from "./cli-bridge.js";
import type { DiagnosticLike, SecretStorageLike, TreeDataProviderLike, TreeItemLike } from "./vscode-api.js";

export const CREATOR_NAME = "Phil On";
export const CREATOR_URL = "https://philon.net";
export const SUPPORT_URL = "https://ko-fi.com/philon1988";

export interface ScanFindingLike {
  id?: string;
  advisoryId?: string;
  packageName?: string;
  canonicalName?: string;
  canonicalPackage?: string;
  affectedVersions?: string[];
  version?: string;
  evidenceState?: string;
  severity?: { score?:number; label?: string; level?: string } | string;
  localInstallationState?: string;
  unknowns?: string[];
  affectedPaths?: Array<{ steps?: string[]; directParent?: string }>;
  sourceLocation?: { relativePath?: string; startLine?: number; endLine?: number };
}

export interface ScanPayloadLike {
  scan?: { projectName?: string; isSample?: boolean; mode?: string; lockfileHashes?: Record<string, string> };
  edges?: Array<{parentId:string;target:{kind:string;id?:string};requestedRange:string;kind:string}>;
  occurrences?: Array<{
    workspace?: string;ecosystem?: string;
    id: string; canonicalName: string; relativeLocator: string;
    version: { kind: string; value?: string };
  }>;
  counts?: {
    advisoryGroups?: number | null;
    physicalOccurrences?: number;
    affectedRoutes?: number;
    unknownRoutes?: number;
  };
  findings?: ScanFindingLike[];
}

export function escapeHtml(raw: string): string {
  return raw
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function isSafeRelativeSourcePath(workspaceRoot: string, relPath: string): boolean {
  if (!relPath || isAbsolute(relPath) || relPath.includes("\0")) return false;
  const normalized = normalize(relPath).replaceAll("\\", "/");
  if (normalized.startsWith("../") || normalized === ".." || normalized.startsWith("/")) return false;
  const resolvedRoot = resolve(workspaceRoot);
  const resolvedTarget = resolve(workspaceRoot, relPath);
  return resolvedTarget.startsWith(resolvedRoot + sep) || resolvedTarget === resolvedRoot;
}

export function isAllowedHttpsLink(rawUrl: string): boolean {
  if (!rawUrl.startsWith("https://")) return false;
  if (rawUrl.includes("?") || rawUrl.includes("#") || rawUrl.includes("@")) return false;
  return rawUrl === CREATOR_URL || rawUrl === SUPPORT_URL || rawUrl.startsWith("https://osv.dev/");
}

function formatSeverityLabel(sev: ScanFindingLike["severity"]): string {
  if (!sev) return "Unknown severity";
  if (typeof sev === "string") return sev;
  const score=sev.score;
  if(typeof score==="number" && score>=0 && score<=10) {
    return (score===0?"None":score>=9?"Critical":score>=7?"High":score>=4?"Medium":"Low")+" · "+score.toFixed(1);
  }
  return sev.label ?? sev.level ?? "Unknown severity";
}

export class FindingsTreeProvider implements TreeDataProviderLike<TreeItemLike> {
  private items: TreeItemLike[] = [];

  setEmpty(reason: string): void {
    this.items = [
      {
        id: "status:empty",
        label: reason,
        collapsibleState: "none",
        contextValue: "status",
      },
    ];
  }

  setEnvelope(envelope: ProtocolEnvelopeLike<ScanPayloadLike>): void {
    const cov = envelope.coverage;
    const isComplete = cov.complete;
    const offline = envelope.payload.scan?.mode==="offline_index";
    const covLabel = envelope.payload.scan?.mode==="local_only"
      ? isComplete ? "Local inventory · advisory checks off" : "Partial inventory · advisory checks off"
      : isComplete
      ? `Coverage complete (${cov.checkedCount}/${cov.denominator} checked)`
      : `Partial coverage · Unverified (${cov.checkedCount}/${cov.denominator} checked)`;

    const rootNodes: TreeItemLike[] = [
      {
        id: "coverage:summary",
        label: envelope.payload.scan?.isSample ? `Sample · ${covLabel}` : offline ? `Offline · ${covLabel}` : covLabel,
        collapsibleState: "none",
        contextValue: isComplete ? "coverageComplete" : "coverageIncomplete",
      },
    ];

    if(offline)for(const source of cov.sources??[]){
      rootNodes.push({
        id:"source:"+source.sourceId,label:source.displayName,description:source.freshness,
        tooltip:source.freshness==="fresh" ? source.updatedAt??"Current feed" : "Import a current feed for this ecosystem and scan again.",
        collapsibleState:"none",contextValue:"status",
      });
    }
    for (const [index, issue] of (envelope.issues ?? []).slice(0, 50).entries()) {
      rootNodes.push({
        id: `issue:${index}`, label: issue.message,
        description: issue.location?.file ?? issue.code,
        collapsibleState: "none", contextValue: "status",
      });
    }

    const files = Object.keys(envelope.payload.scan?.lockfileHashes ?? {});
    const locks = new Map<string, TreeItemLike[]>();
    for (const file of files) {
      locks.set(file, []);
    }
    for (const occ of envelope.payload.occurrences ?? []) {
      if (!occ.relativeLocator) continue;
      const [prefix,...parts]=occ.relativeLocator.split("#");
      const scoped=occ.workspace && occ.workspace!=="." ? occ.workspace+"/" : "";
      const npmLock=scoped+"package-lock.json";
      const file=prefix && locks.has(prefix) ? prefix :
        occ.ecosystem==="npm" && locks.has(npmLock) ? npmLock : scoped+"Other locked occurrences";
      const locator=parts.join("#") || occ.relativeLocator;
      if(!locks.has(file))locks.set(file,[]);
      locks.get(file)?.push({
        id: occ.id, label: `${occ.canonicalName}@${occ.version.value ?? "unresolved"}`,
        description: locator, collapsibleState: "none", contextValue: "dependency",
      });
    }
    for (const [file, children] of locks) {
      if (!children.length) continue;
      rootNodes.push({
        id: `lock:${file}`, label: file, children,
        collapsibleState: children.length ? "collapsed" : "none", contextValue: "lockfile",
      });
    }

    const findings = envelope.payload.findings ?? [];
    if (findings.length === 0) {
      rootNodes.push({
        id: "findings:none",
        label: envelope.payload.scan?.mode === "local_only"
          ? "Advisory data has not been checked."
          : isComplete
            ? "No affected versions found in checked scope"
            : "No verified findings (incomplete coverage cannot clear risk)",
        collapsibleState: "none",
        contextValue: "emptyFindings",
      });
    } else {
      for (const f of findings) {
        const pkg = f.canonicalPackage ?? f.canonicalName ?? f.packageName ?? "unknown-package";
        const adv = f.advisoryId ?? f.id ?? "unclassified";
        const state = f.evidenceState ?? "unverified";
        const pathChildren: TreeItemLike[] = (f.affectedPaths ?? []).map((p, idx) => ({
          id: `path:${adv}:${pkg}:${idx}`,
          label: p.steps ? p.steps.join(" → ") : p.directParent ?? "unknown path",
          collapsibleState: "none",
          contextValue: "path",
        }));
        if (f.localInstallationState && f.localInstallationState !== "not_checked") {
          pathChildren.push({
            id: `drift:${adv}:${pkg}`,
            label: `Installed drift: ${f.localInstallationState}`,
            collapsibleState: "none",
            contextValue: "drift",
          });
        }
        rootNodes.push({
          id: `finding:${adv}:${pkg}:${f.version ?? ""}`,
          label: `${pkg}@${f.affectedVersions?.join(", ") ?? f.version ?? "?"}`,
          description: `${adv} · ${state} · ${formatSeverityLabel(f.severity)}`,
          tooltip: `${pkg} (${state})`,
          collapsibleState: pathChildren.length > 0 ? "collapsed" : "none",
          contextValue: "finding",
          children: pathChildren,
        });
      }
    }

    this.items = rootNodes;
  }

  getChildren(element?: TreeItemLike): TreeItemLike[] {
    if (!element) return this.items;
    return element.children ?? [];
  }

  getTreeItem(element: TreeItemLike): TreeItemLike {
    return element;
  }
}

/**
 * Builds source-linked editor diagnostics strictly constrained inside `workspaceRoot`.
 */
export function buildDiagnosticsByFile(
  workspaceRoot: string,
  envelope: ProtocolEnvelopeLike<ScanPayloadLike>,
): Map<string, DiagnosticLike[]> {
  const result = new Map<string, DiagnosticLike[]>();
  for (const issue of envelope.issues ?? []) {
    const loc = issue.location;
    if (!loc || !isSafeRelativeSourcePath(workspaceRoot, loc.file)) continue;
    const file = resolve(workspaceRoot, loc.file);
    const line = Math.max(0, (loc.line ?? 1) - 1);
    const list = result.get(file) ?? [];
    list.push({
      message: issue.message, severity: issue.level === "error" ? "error" : "warning",
      startLine: line, endLine: line, source: "Dependency Radar", code: issue.code,
    });
    result.set(file, list);
  }
  const findings = envelope.payload.findings ?? [];

  for (const f of findings) {
    const loc = f.sourceLocation;
    if (!loc?.relativePath || !isSafeRelativeSourcePath(workspaceRoot, loc.relativePath)) {
      continue;
    }
    const targetPath = resolve(workspaceRoot, loc.relativePath);
    const line = Math.max(0, (loc.startLine ?? 1) - 1);
    const endLine = Math.max(line, (loc.endLine ?? loc.startLine ?? 1) - 1);
    const state = f.evidenceState ?? "unverified";
    const pkg = f.canonicalPackage ?? f.canonicalName ?? f.packageName ?? "unknown";
    const adv = f.advisoryId ?? f.id ?? "unknown";
    const severity: DiagnosticLike["severity"] =
      state === "affected_verified" ? "warning" : state === "unverified" ? "information" : "information";

    const list = result.get(targetPath) ?? [];
    list.push({
      message: `${pkg}@${f.affectedVersions?.join(", ") ?? f.version ?? "?"} (${adv}) — status: ${state}, ${formatSeverityLabel(f.severity)}`,
      severity,
      startLine: line,
      endLine,
      source: "Dependency Radar",
      code: adv,
    });
    result.set(targetPath, list);
  }
  return result;
}

export interface InspectorRenderModel {
  title: string;
  subtitle: string;
  statusLabel: string;
  coverageNote: string;
  details: string[];
  unknowns: string[];
  isCredits?: boolean;
}

/**
 * Renders compact 360px-safe HTML for editor webviews with strict CSP and full HTML escaping.
 * Hostile strings in package names or advisory summaries always render strictly as inert text.
 */
export function renderInspectorHtml(model: InspectorRenderModel, nonce?: string): string {
  const cspNonce = nonce ?? randomBytes(16).toString("hex");
  const detailsHtml = model.details.map((d) => `<li>${escapeHtml(d)}</li>`).join("");
  const unknownsHtml = model.unknowns.length
    ? `<section><h3>Unknowns &amp; limitations</h3><ul>${model.unknowns.map((u) => `<li>${escapeHtml(u)}</li>`).join("")}</ul></section>`
    : "";

  const creditsHtml = model.isCredits
    ? `<section><h3>Attribution</h3><p>Created by <strong>${escapeHtml(CREATOR_NAME)}</strong> — <a href="${escapeHtml(CREATOR_URL)}">${escapeHtml(CREATOR_URL)}</a></p><p><a href="${escapeHtml(SUPPORT_URL)}">Support on Ko-fi</a> (${escapeHtml(SUPPORT_URL)})</p><p class="muted">Proposed Apache-2.0 (provisional pending trademark clearance).</p></section>`
    : "";

  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${escapeHtml(cspNonce)}';" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<style nonce="${escapeHtml(cspNonce)}">
  body { font-family: var(--vscode-font-family, system-ui, sans-serif); font-size: 13px; padding: 12px; max-width: 480px; margin: 0; line-height: 1.45; }
  h1 { font-size: 16px; margin: 0 0 4px; }
  h3 { font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; margin: 14px 0 6px; }
  .badge { display: inline-block; padding: 2px 8px; border: 1px solid currentColor; border-radius: 4px; font-size: 11px; margin-bottom: 8px; }
  .muted { opacity: 0.8; font-size: 12px; }
  ul { padding-left: 18px; margin: 4px 0; }
</style>
</head>
<body>
  <h1>${escapeHtml(model.title)}</h1>
  <div class="muted">${escapeHtml(model.subtitle)}</div>
  <div class="badge">${escapeHtml(model.statusLabel)}</div>
  <p>${escapeHtml(model.coverageNote)}</p>
  ${detailsHtml ? `<section><h3>Evidence</h3><ul>${detailsHtml}</ul></section>` : ""}
  ${unknownsHtml}
  ${creditsHtml}
</body>
</html>`;
}

/**
 * Manages optional AI provider keys inside editor SecretStorage.
 * Keys are never written to CLI argv, workspace settings, or webview HTML.
 */
export class EditorAiSecretAdapter {
  private readonly secrets: SecretStorageLike;

  constructor(secrets: SecretStorageLike) {
    this.secrets = secrets;
  }

  private keyName(profileId: string): string {
    return `philon-radar.ai.${profileId}`;
  }

  async saveKey(profileId: string, rawKey: string): Promise<void> {
    if (!rawKey.trim()) {
      throw new Error("API key cannot be empty.");
    }
    await this.secrets.store(this.keyName(profileId), rawKey.trim());
  }

  async readReviewedKey(profileId:string):Promise<string|undefined>{
    return this.secrets.get(this.keyName(profileId));
  }

  async hasKey(profileId: string): Promise<boolean> {
    const val = await this.secrets.get(this.keyName(profileId));
    return typeof val === "string" && val.length > 0;
  }

  async deleteKey(profileId: string): Promise<void> {
    await this.secrets.delete(this.keyName(profileId));
  }
}
