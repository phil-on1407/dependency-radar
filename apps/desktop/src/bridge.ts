import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  ComparisonReport,
  ProtocolEnvelope,
  ScanReport,
} from "@philon-radar/contracts";

export type DemoCaseId = "A" | "B" | "C" | "D";

export interface DesktopBridge {
  getAppInfo(): Promise<AppInfo>;
  demoScan(caseId: DemoCaseId, retryKey?: string): Promise<ProtocolEnvelope<ScanReport>>;
  demoCompare(
    fromCase: DemoCaseId,
    toCase: DemoCaseId,
  ): Promise<ProtocolEnvelope<ComparisonReport>>;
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
};
