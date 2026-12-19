import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "@philon-radar/contracts";

export interface DesktopBridge {
  getAppInfo(): Promise<AppInfo>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export const tauriBridge: DesktopBridge = {
  async getAppInfo(): Promise<AppInfo> {
    if (!isTauriRuntime()) {
      throw new Error(
        "Native Tauri bridge is unavailable in this browser preview. Launch the desktop app to query the Rust backend.",
      );
    }
    return invoke<AppInfo>("get_app_info");
  },
};
