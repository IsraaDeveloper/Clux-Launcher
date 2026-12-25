import { invoke, isTauri } from "@tauri-apps/api/core";
import type { AppInfo, RuntimeInfo } from "./types";

/** True when the UI runs inside the Tauri webview (not a plain browser tab). */
export function inTauri(): boolean {
  try {
    return isTauri();
  } catch {
    return false;
  }
}

export async function getRuntimeStatus(): Promise<RuntimeInfo[]> {
  if (!inTauri()) return [];
  try {
    return await invoke<RuntimeInfo[]>("get_runtime_status");
  } catch (error) {
    console.error("get_runtime_status failed", error);
    return [];
  }
}

export async function getAppInfo(): Promise<AppInfo | null> {
  if (!inTauri()) return null;
  try {
    return await invoke<AppInfo>("get_app_info");
  } catch (error) {
    console.error("get_app_info failed", error);
    return null;
  }
}
