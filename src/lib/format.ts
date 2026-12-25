export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 MB";
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  if (mb >= 10) return `${mb.toFixed(0)} MB`;
  return `${mb.toFixed(1)} MB`;
}

export function formatDate(iso: string | null): string {
  if (!iso) return "—";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso.slice(0, 10);
  const day = String(date.getDate()).padStart(2, "0");
  const month = String(date.getMonth() + 1).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

export function formatUnix(seconds: number | null): string {
  if (!seconds) return "Belum pernah";
  const date = new Date(seconds * 1000);
  if (Number.isNaN(date.getTime())) return "Belum pernah";
  return date.toLocaleString("id-ID", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function typeLabel(type: string): string {
  switch (type) {
    case "release":
      return "Release";
    case "snapshot":
      return "Snapshot";
    case "old_beta":
      return "Beta";
    case "old_alpha":
      return "Alpha";
    default:
      return type;
  }
}

export function stageLabel(stage: string | null): string {
  switch (stage) {
    case "version":
      return "Mengambil metadata versi";
    case "files":
      return "Mengunduh client & library";
    case "natives":
      return "Mengekstrak natives";
    case "assets":
      return "Mengunduh aset";
    default:
      return "Menyiapkan unduhan";
  }
}

export function rendererLabel(value: string | null, supports: boolean): string {
  if (!supports) return "Tidak tersedia";
  switch (value) {
    case "opengl":
      return "OpenGL";
    case "vulkan":
      return "Vulkan";
    default:
      return "Bawaan versi";
  }
}
