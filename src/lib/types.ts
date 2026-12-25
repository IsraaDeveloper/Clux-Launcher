export type PageId = "home" | "versions" | "settings" | "about";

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

export interface NavItem {
  id: PageId;
  index: string;
  label: string;
}

export interface PreviewVersion {
  id: string;
  channel: "Release" | "Snapshot" | "Legacy";
  java: number;
  status: "Didukung" | "Segera" | "Legacy";
}
