export type PageId = "home" | "versions" | "instance" | "settings" | "about";

export type SupportLevel = "supported" | "legacy";

export interface RuntimeInfo {
  major: number;
  label: string;
  available: boolean;
  javaVersion: string | null;
  release: string | null;
  vendor: string | null;
  javaExe: string | null;
  dir: string | null;
  license: string | null;
  sourceUrl: string | null;
  sha256: string | null;
  reason: string | null;
}

export interface AppInfo {
  name: string;
  version: string;
  identifier: string;
  dataDir: string;
  runtimesDir: string | null;
  runtimesBundled: boolean;
}

export interface Resolution {
  width: number;
  height: number;
}

export interface CatalogVersion {
  id: string;
  versionType: string;
  releaseTime: string | null;
  javaMajor: number;
  support: SupportLevel;
  installed: boolean;
}

export interface CatalogResponse {
  latestRelease: string;
  latestSnapshot: string;
  versions: CatalogVersion[];
}

export interface InstanceView {
  id: string;
  versionId: string;
  createdAt: number;
  lastPlayed: number | null;
  versionInstalled: boolean;
  running: boolean;
  javaMajor: number;
  support: SupportLevel;
  memoryMinMb: number | null;
  memoryMaxMb: number | null;
  resolution: Resolution | null;
  graphicsBackend: string | null;
  extraJvmArgs: string[];
  supportsGraphicsBackend: boolean;
  gameDir: string;
}

export interface InstanceSettingsInput {
  memoryMinMb: number | null;
  memoryMaxMb: number | null;
  resolution: Resolution | null;
  graphicsBackend: string | null;
  extraJvmArgs: string;
}

export interface RunningGameInfo {
  instanceId: string;
  versionId: string;
  pid: number;
}

export interface LauncherConfig {
  memoryMinMb: number;
  memoryMaxMb: number;
  resolution: Resolution | null;
  lastVersion: string | null;
  lastUsername: string | null;
  javaMajorOverride: number | null;
}

export interface SettingsInput {
  memoryMinMb: number;
  memoryMaxMb: number;
  resolution: Resolution | null;
}

export interface LaunchStarted {
  instanceId: string;
  versionId: string;
  pid: number;
  username: string;
}

export interface InstanceLogs {
  launchLog: string;
  latestLog: string;
}

export interface InstallSummary {
  filesTotal: number;
  filesDownloaded: number;
  filesSkipped: number;
  bytesDownloaded: number;
  totalBytes: number;
  javaMajor: number;
}

export interface InstallStageEvent {
  versionId: string;
  operation: "install" | "launch";
  stage: "version" | "files" | "natives" | "assets";
}

export interface InstallProgressEvent {
  versionId: string;
  operation: "install" | "launch";
  totalFiles: number;
  completedFiles: number;
  downloadedFiles: number;
  skippedFiles: number;
  failedFiles: number;
  totalBytes: number;
  doneBytes: number;
  fraction: number;
  currentLabel: string | null;
}

export interface InstallFinishedEvent {
  versionId: string;
  operation: "install" | "launch";
  ok: boolean;
  error: string | null;
  report: InstallSummary | null;
}

export interface GameStartedEvent {
  instanceId: string;
  versionId: string;
  pid: number;
  username: string;
}

export interface GameLogEvent {
  instanceId: string;
  line: string;
}

export interface GameExitEvent {
  instanceId: string;
  versionId: string;
  code: number;
  stopped: boolean;
  crashed: boolean;
  summary: string | null;
}

/** One entry in the download drawer. */
export interface DownloadTask {
  versionId: string;
  operation: "install" | "launch";
  stage: string | null;
  progress: InstallProgressEvent | null;
  status: "running" | "ok" | "error" | "cancelled";
  error: string | null;
  cancelling: boolean;
}
