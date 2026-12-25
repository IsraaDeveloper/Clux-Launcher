import { formatBytes, stageLabel } from "../lib/format";
import type { DownloadTask } from "../lib/types";

interface DownloadDrawerProps {
  tasks: DownloadTask[];
  onCancel: (versionId: string) => void;
  onDismiss: (versionId: string) => void;
}

function percent(task: DownloadTask): number {
  const fraction = task.progress?.fraction ?? 0;
  if (!Number.isFinite(fraction)) return 0;
  return Math.max(0, Math.min(100, Math.round(fraction * 100)));
}

function statusText(task: DownloadTask): string {
  switch (task.status) {
    case "ok":
      return task.operation === "launch" ? "Siap dijalankan" : "Selesai";
    case "error":
      return "Gagal";
    case "cancelled":
      return "Dibatalkan";
    default:
      return task.cancelling ? "Membatalkan…" : task.operation === "launch" ? "Menyiapkan" : "Mengunduh";
  }
}

export function DownloadDrawer({ tasks, onCancel, onDismiss }: DownloadDrawerProps) {
  if (tasks.length === 0) return null;

  return (
    <aside className="drawer" aria-label="Unduhan" aria-live="polite">
      {tasks.map((task) => {
        const progress = task.progress;
        const running = task.status === "running";
        const pct = percent(task);
        return (
          <div className="task" key={task.versionId}>
            <div className="task__head">
              <span className="task__title selectable">{task.versionId}</span>
              <span className={`task__status task__status--${task.status}`}>{statusText(task)}</span>
            </div>

            <p className="task__stage">
              {running
                ? stageLabel(task.stage)
                : task.operation === "launch"
                  ? "Peluncuran Minecraft"
                  : "Pemasangan versi"}
            </p>

            {running ? (
              <>
                <div
                  className="bar"
                  role="progressbar"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={pct}
                  aria-label={`Unduhan ${task.versionId}`}
                >
                  <span className="bar__fill" style={{ width: `${pct}%` }} />
                </div>
                <p className="task__meta">
                  {progress && progress.totalFiles > 0 ? (
                    <>
                      {progress.completedFiles}/{progress.totalFiles} file · {formatBytes(progress.doneBytes)} /{" "}
                      {formatBytes(progress.totalBytes)} · {pct}%
                    </>
                  ) : (
                    "Menghubungi server Mojang…"
                  )}
                </p>
                {progress?.currentLabel ? (
                  <p className="task__detail" title={progress.currentLabel}>
                    {progress.currentLabel}
                  </p>
                ) : null}
                <div className="task__actions">
                  <button
                    type="button"
                    className="btn btn--quiet btn--small"
                    disabled={task.cancelling}
                    onClick={() => onCancel(task.versionId)}
                  >
                    Batalkan
                  </button>
                </div>
              </>
            ) : (
              <>
                {task.status === "error" && task.error ? (
                  <p className="task__error selectable">{task.error}</p>
                ) : null}
                {task.status === "ok" && progress && progress.totalFiles > 0 ? (
                  <p className="task__meta">
                    {progress.downloadedFiles} diunduh · {progress.skippedFiles} sudah ada ·{" "}
                    {formatBytes(progress.totalBytes)}
                  </p>
                ) : null}
                <div className="task__actions">
                  <button type="button" className="btn btn--quiet btn--small" onClick={() => onDismiss(task.versionId)}>
                    Tutup
                  </button>
                </div>
              </>
            )}
          </div>
        );
      })}
    </aside>
  );
}
