import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
  CatalogResponse,
  InstanceLogs,
  InstanceSettingsInput,
  InstanceView,
  LaunchStarted,
  LauncherConfig,
  RunningGameInfo,
  RuntimeInfo,
  SettingsInput,
} from "./types";

/** True when the UI runs inside the Tauri webview (not a plain browser tab). */
export function inTauri(): boolean {
  try {
    return isTauri();
  } catch {
    return false;
  }
}

function message(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri()) {
    throw new Error("Fitur ini hanya tersedia saat aplikasi dijalankan lewat Tauri.");
  }
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw new Error(message(error));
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

export async function getSettings(): Promise<LauncherConfig> {
  return call<LauncherConfig>("get_settings");
}

export async function saveSettings(settings: SettingsInput): Promise<LauncherConfig> {
  return call<LauncherConfig>("save_settings", { settings });
}

export async function fetchVersions(refresh = false): Promise<CatalogResponse> {
  return call<CatalogResponse>("fetch_versions", { refresh });
}

export async function listInstances(): Promise<InstanceView[]> {
  return call<InstanceView[]>("list_instances");
}

export async function getInstance(instanceId: string): Promise<InstanceView | null> {
  return call<InstanceView | null>("get_instance", { instanceId });
}

export async function getRunningGames(): Promise<RunningGameInfo[]> {
  return call<RunningGameInfo[]>("get_running_games");
}

export async function createInstance(versionId: string, instanceId?: string): Promise<InstanceView> {
  return call<InstanceView>("create_instance", { versionId, instanceId: instanceId ?? null });
}

export async function updateInstance(
  instanceId: string,
  settings: InstanceSettingsInput,
): Promise<InstanceView> {
  return call<InstanceView>("update_instance", { instanceId, settings });
}

export async function deleteInstance(instanceId: string): Promise<void> {
  return call<void>("delete_instance", { instanceId });
}

export async function installVersion(versionId: string): Promise<string> {
  return call<string>("install_version", { versionId });
}

export async function cancelInstall(versionId: string): Promise<void> {
  return call<void>("cancel_install", { versionId });
}

export async function launchInstance(instanceId: string, username: string): Promise<LaunchStarted> {
  return call<LaunchStarted>("launch_instance", { instanceId, username });
}

export async function stopInstance(instanceId: string): Promise<void> {
  return call<void>("stop_instance", { instanceId });
}

export async function getInstanceLogs(instanceId: string): Promise<InstanceLogs> {
  return call<InstanceLogs>("get_instance_logs", { instanceId });
}

export async function openInstanceFolder(instanceId: string): Promise<void> {
  return call<void>("open_instance_folder", { instanceId });
}

export async function openDataFolder(): Promise<void> {
  return call<void>("open_data_folder");
}

/** Subscribes to a backend event; returns null outside Tauri. */
export async function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn | null> {
  if (!inTauri()) return null;
  return listen<T>(name, (event) => handler(event.payload));
}
