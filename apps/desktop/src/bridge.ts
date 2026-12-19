import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  ComparisonReport,
  ProtocolEnvelope,
  ScanReport,
} from "@philon-radar/contracts";

export type DemoCaseId = "A" | "B" | "C" | "D";
export type ScanModeKey = "local_only" | "authorized_online";

export interface StoredScanSummaryDto {
  scanId: string;
  projectKey: string;
  status: string;
  mode: string;
  complete: boolean;
  isLatestGood: boolean;
  startedAt: string;
  endedAt: string;
}

export interface ProjectListItem {
  projectKey: string;
  displayName: string;
  rootExists: boolean;
  scanMode: string;
  lastScan: StoredScanSummaryDto | null;
  updatedAt: string;
}

export interface LoadedProjectSnapshot {
  projectKey: string;
  displayName: string;
  rootExists: boolean;
  scanMode: string;
  filtersJson: string;
  snapshot: ProtocolEnvelope<ScanReport> | null;
}

export interface DesktopBridge {
  getAppInfo(): Promise<AppInfo>;
  demoScan(caseId: DemoCaseId, retryKey?: string): Promise<ProtocolEnvelope<ScanReport>>;
  demoCompare(
    fromCase: DemoCaseId,
    toCase: DemoCaseId,
  ): Promise<ProtocolEnvelope<ComparisonReport>>;
  listProjects?(): Promise<ProjectListItem[]>;
  openProject?(
    rootPath: string,
    mode: ScanModeKey,
    checkInstalled: boolean,
    jobId?: string,
  ): Promise<ProtocolEnvelope<ScanReport>>;
  loadProjectSnapshot?(projectKey: string): Promise<LoadedProjectSnapshot>;
  relocateProject?(projectKey: string, newRootPath: string): Promise<unknown>;
  removeProject?(projectKey: string): Promise<boolean>;
  cancelScan?(jobId: string): Promise<boolean>;
  saveProjectFilters?(
    projectKey: string,
    scanMode: ScanModeKey,
    filtersJson: string,
  ): Promise<void>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

async function fetchDevJson<T>(url: string): Promise<T> {
  const res = await fetch(url);
  if (!res.ok) {
    const body = await res.text();
    throw new Error(body || `Dev bridge request failed (${res.status}).`);
  }
  return (await res.json()) as T;
}

export const tauriBridge: DesktopBridge = {
  async getAppInfo(): Promise<AppInfo> {
    if (isTauriRuntime()) {
      return invoke<AppInfo>("get_app_info");
    }
    if (import.meta.env.DEV) {
      return fetchDevJson<AppInfo>("/api/app-info");
    }
    throw new Error(
      "Native Tauri bridge is unavailable in this browser preview. Launch the desktop app to query the Rust backend.",
    );
  },

  async demoScan(caseId: DemoCaseId, retryKey?: string): Promise<ProtocolEnvelope<ScanReport>> {
    if (isTauriRuntime()) {
      return invoke<ProtocolEnvelope<ScanReport>>("demo_scan", {
        caseId,
        retryKey: retryKey ?? null,
      });
    }
    if (import.meta.env.DEV) {
      const qs = new URLSearchParams({ case: caseId });
      if (retryKey) qs.set("retry", retryKey);
      return fetchDevJson<ProtocolEnvelope<ScanReport>>(`/api/demo/scan?${qs.toString()}`);
    }
    throw new Error("Native Tauri bridge is unavailable.");
  },

  async demoCompare(
    fromCase: DemoCaseId,
    toCase: DemoCaseId,
  ): Promise<ProtocolEnvelope<ComparisonReport>> {
    if (isTauriRuntime()) {
      return invoke<ProtocolEnvelope<ComparisonReport>>("demo_compare", {
        fromCase,
        toCase,
      });
    }
    if (import.meta.env.DEV) {
      const qs = new URLSearchParams({ from: fromCase, to: toCase });
      return fetchDevJson<ProtocolEnvelope<ComparisonReport>>(`/api/demo/compare?${qs.toString()}`);
    }
    throw new Error("Native Tauri bridge is unavailable.");
  },

  async listProjects(): Promise<ProjectListItem[]> {
    if (isTauriRuntime()) {
      return invoke<ProjectListItem[]>("list_projects");
    }
    return [];
  },

  async openProject(
    rootPath: string,
    mode: ScanModeKey,
    checkInstalled: boolean,
    jobId?: string,
  ): Promise<ProtocolEnvelope<ScanReport>> {
    if (isTauriRuntime()) {
      return invoke<ProtocolEnvelope<ScanReport>>("open_project", {
        rootPath,
        mode,
        checkInstalled,
        jobId: jobId ?? null,
      });
    }
    throw new Error("Opening a local repository requires the desktop application.");
  },

  async loadProjectSnapshot(projectKey: string): Promise<LoadedProjectSnapshot> {
    if (isTauriRuntime()) {
      return invoke<LoadedProjectSnapshot>("load_project_snapshot", { projectKey });
    }
    throw new Error("Loading saved project snapshots requires the desktop application.");
  },

  async relocateProject(projectKey: string, newRootPath: string): Promise<unknown> {
    if (isTauriRuntime()) {
      return invoke("relocate_project", { projectKey, newRootPath });
    }
    throw new Error("Relocating a project root requires the desktop application.");
  },

  async removeProject(projectKey: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("remove_project", { projectKey });
    }
    return false;
  },

  async cancelScan(jobId: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke<boolean>("cancel_scan", { jobId });
    }
    return false;
  },

  async saveProjectFilters(
    projectKey: string,
    scanMode: ScanModeKey,
    filtersJson: string,
  ): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("save_project_filters", { projectKey, scanMode, filtersJson });
    }
  },
};
