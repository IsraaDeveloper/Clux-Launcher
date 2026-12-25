import { useEffect, useMemo, useRef, useState } from "react";
import { formatUnix, rendererLabel, stageLabel } from "../lib/format";
import type {
  DownloadTask,
  GameExitEvent,
  InstanceLogs,
  InstanceSettingsInput,
  InstanceView,
  LauncherConfig,
} from "../lib/types";

interface InstancePageProps {
  instance: InstanceView;
  username: string;
  defaultSettings: LauncherConfig | null;
  task: DownloadTask | undefined;
  pending: boolean;
  logs: InstanceLogs | null;
  liveLines: string[];
  exit: GameExitEvent | null;
  onBack: () => void;
  onPlay: () => void;
  onStop: () => void;
  onCancelLaunch: () => void;
  onInstall: () => void;
  onSaveSettings: (input: InstanceSettingsInput) => Promise<void>;
  onDelete: () => Promise<void>;
  onOpenFolder: () => void;
  onNotify: (message: string) => void;
}

function joinArgs(args: string[]): string {
  return args.map((arg) => (/\s/.test(arg) ? `"${arg.replace(/"/g, '\\"')}"` : arg)).join(" ");
}

export function InstancePage({
  instance,
  username,
  defaultSettings,
  task,
  pending,
  logs,
  liveLines,
  exit,
  onBack,
  onPlay,
  onStop,
  onCancelLaunch,
  onInstall,
  onSaveSettings,
  onDelete,
  onOpenFolder,
  onNotify,
}: InstancePageProps) {
  const [ramMax, setRamMax] = useState("");
  const [width, setWidth] = useState("");
  const [height, setHeight] = useState("");
  const [renderer, setRenderer] = useState("");
  const [jvmArgs, setJvmArgs] = useState("");
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [tab, setTab] = useState<"launch" | "latest">("launch");
  const [copied, setCopied] = useState<"idle" | "ok" | "failed">("idle");
  const logRef = useRef<HTMLPreElement | null>(null);

  useEffect(() => {
    setRamMax(instance.memoryMaxMb != null ? String(instance.memoryMaxMb) : "");
    setWidth(instance.resolution != null ? String(instance.resolution.width) : "");
    setHeight(instance.resolution != null ? String(instance.resolution.height) : "");
    setRenderer(instance.graphicsBackend ?? "");
    setJvmArgs(joinArgs(instance.extraJvmArgs));
  }, [instance.id, instance.memoryMaxMb, instance.resolution, instance.graphicsBackend, instance.extraJvmArgs]);

  useEffect(() => {
    setConfirmDelete(false);
    setCopied("idle");
    setTab("launch");
  }, [instance.id]);

  useEffect(() => {
    setCopied("idle");
  }, [exit]);

  const running = instance.running;
  const taskRunning = task?.status === "running";
  const preparing = pending || (taskRunning && task?.operation === "launch");
  const installing = taskRunning && task?.operation === "install";
  const busy = taskRunning || preparing;

  const sessionLog = liveLines.length > 0 ? liveLines.join("\n") : null;
  const launchText = sessionLog ?? logs?.launchLog ?? "";
  const latestText = logs?.latestLog ?? "";
  const logText = tab === "launch" ? launchText : latestText;

  useEffect(() => {
    if (tab !== "launch") return;
    const node = logRef.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [tab, logText]);

  const supportText = useMemo(
    () => (instance.support === "supported" ? "Didukung" : "Versi lama"),
    [instance.support],
  );

  const submitSettings = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (saving) return;
    setFormError(null);
    setSaved(false);

    let memoryMaxMb: number | null = null;
    if (ramMax.trim() !== "") {
      const value = Number(ramMax);
      if (!Number.isInteger(value) || value < 128 || value > 65536) {
        setFormError("RAM maksimum harus bilangan bulat 128–65536 MB.");
        return;
      }
      memoryMaxMb = value;
    }

    let resolution: { width: number; height: number } | null = null;
    if (width.trim() !== "" || height.trim() !== "") {
      if (width.trim() === "" || height.trim() === "") {
        setFormError("Isi lebar dan tinggi resolusi, atau kosongkan keduanya.");
        return;
      }
      const w = Number(width);
      const h = Number(height);
      if (!Number.isInteger(w) || !Number.isInteger(h) || w < 320 || w > 7680 || h < 240 || h > 4320) {
        setFormError("Resolusi harus 320–7680 × 240–4320.");
        return;
      }
      resolution = { width: w, height: h };
    }

    setSaving(true);
    try {
      await onSaveSettings({
        memoryMinMb: instance.memoryMinMb,
        memoryMaxMb,
        resolution,
        graphicsBackend: instance.supportsGraphicsBackend ? renderer || null : null,
        extraJvmArgs: jvmArgs,
      });
      setSaved(true);
      onNotify("Pengaturan instance tersimpan.");
    } catch (error) {
      setFormError(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const copySummary = async () => {
    if (!exit?.summary) return;
    const text = `${exit.summary} (kode ${exit.code})`;
    try {
      await navigator.clipboard.writeText(text);
      setCopied("ok");
    } catch {
      setCopied("failed");
    }
  };

  const remove = async () => {
    if (deleting) return;
    setDeleting(true);
    try {
      await onDelete();
    } catch (error) {
      onNotify(error instanceof Error ? error.message : String(error));
      setDeleting(false);
    }
  };

  const defaultRam = defaultSettings?.memoryMaxMb ?? 2048;
  const defaultResolution =
    defaultSettings?.resolution != null
      ? `${defaultSettings.resolution.width}×${defaultSettings.resolution.height}`
      : "bawaan Minecraft";

  return (
    <>
      <button type="button" className="link back-link" onClick={onBack}>
        Kembali
      </button>

      <header className="instance-head">
        <h1 className="instance-title selectable">{instance.versionId}</h1>
        <div className="instance-badges">
          <span className={`badge badge--${instance.support}`}>{supportText}</span>
          <span className="badge badge--plain">Java {instance.javaMajor}</span>
          {instance.supportsGraphicsBackend ? (
            <span className="badge badge--plain">{rendererLabel(instance.graphicsBackend, true)}</span>
          ) : null}
          {instance.id !== instance.versionId ? (
            <span className="instance-id selectable">Instance {instance.id}</span>
          ) : null}
        </div>
        <p className="instance-meta">
          Dibuat {formatUnix(instance.createdAt)} · Terakhir dimainkan {formatUnix(instance.lastPlayed)}
        </p>
      </header>

      <section className="play-panel" aria-label="Kontrol peluncuran">
        <div className="play-panel__actions">
          {running ? (
            <button type="button" className="btn btn--danger btn--large" onClick={onStop}>
              Hentikan
            </button>
          ) : preparing ? (
            <button type="button" className="btn btn--quiet btn--large" onClick={onCancelLaunch}>
              Batalkan
            </button>
          ) : (
            <button type="button" className="btn btn--primary btn--large" disabled={busy} onClick={onPlay}>
              {installing ? "Mengunduh…" : taskRunning ? "Menyiapkan…" : "Mainkan"}
            </button>
          )}
          {!running && !busy && !instance.versionInstalled ? (
            <button type="button" className="btn btn--quiet btn--large" onClick={onInstall}>
              Unduh saja
            </button>
          ) : null}
          {!running ? (
            <button type="button" className="btn btn--quiet btn--large" onClick={onOpenFolder}>
              Buka folder game
            </button>
          ) : null}
        </div>

        <p className="play-panel__status" role="status">
          {running ? (
            <>
              Sedang berjalan sebagai <strong>{username}</strong>. Minecraft terbuka di jendelanya sendiri.
            </>
          ) : preparing ? (
            <>
              {taskRunning ? stageLabel(task?.stage ?? null) : "Menyiapkan Minecraft…"}
              {task?.progress && task.progress.totalFiles > 0
                ? ` · ${Math.round(task.progress.fraction * 100)}%`
                : ""}
              . Minecraft akan terbuka otomatis setelah siap.
            </>
          ) : installing ? (
            <>
              {stageLabel(task?.stage ?? null)}
              {task?.progress && task.progress.totalFiles > 0
                ? ` · ${task.progress.completedFiles}/${task.progress.totalFiles} file · ${Math.round(
                    task.progress.fraction * 100,
                  )}%`
                : "…"}
            </>
          ) : instance.versionInstalled ? (
            "File game sudah terpasang dan siap dimainkan."
          ) : (
            "Belum diunduh. File game diunduh dari server Mojang saat pertama kali dimainkan."
          )}
        </p>
      </section>

      {exit && !running && !busy ? (
        <div className={`banner${exit.crashed ? " banner--error" : ""}`} role="status">
          <div className="banner__body">
            <p className="banner__title">
              {exit.crashed
                ? `Minecraft berhenti tidak normal (kode ${exit.code})`
                : exit.stopped
                  ? "Minecraft dihentikan"
                  : "Minecraft ditutup"}
            </p>
            {exit.crashed && exit.summary ? (
              <p className="banner__text selectable">{exit.summary}</p>
            ) : exit.crashed ? (
              <p className="banner__text">Lihat log peluncuran di bawah untuk detailnya.</p>
            ) : null}
          </div>
          {exit.crashed && exit.summary ? (
            <button type="button" className="link" onClick={() => void copySummary()}>
              {copied === "ok" ? "Tersalin" : copied === "failed" ? "Gagal menyalin" : "Salin ringkasan"}
            </button>
          ) : null}
        </div>
      ) : null}

      <section className="section" aria-labelledby="instance-settings-title">
        <div className="section-head">
          <h2 className="section-title" id="instance-settings-title">
            Pengaturan instance
          </h2>
          <span className="section-meta">Opsional</span>
        </div>

        <form className="settings-form" onSubmit={submitSettings} noValidate>
          <div className="form-grid">
            <label className="field" htmlFor="instance-ram">
              <span className="label">RAM maksimum (MB)</span>
              <input
                id="instance-ram"
                className="input input--mono"
                type="number"
                inputMode="numeric"
                min={128}
                max={65536}
                step={64}
                value={ramMax}
                placeholder={`Bawaan ${defaultRam}`}
                onChange={(event) => {
                  setRamMax(event.target.value);
                  setSaved(false);
                  setFormError(null);
                }}
              />
            </label>

            <div className="field">
              <span className="label">Resolusi jendela</span>
              <div className="resolution-inputs">
                <input
                  className="input input--mono"
                  type="number"
                  inputMode="numeric"
                  min={320}
                  max={7680}
                  step={10}
                  value={width}
                  placeholder="Lebar"
                  aria-label="Lebar resolusi"
                  onChange={(event) => {
                    setWidth(event.target.value);
                    setSaved(false);
                    setFormError(null);
                  }}
                />
                <span className="resolution-inputs__x" aria-hidden="true">
                  ×
                </span>
                <input
                  className="input input--mono"
                  type="number"
                  inputMode="numeric"
                  min={240}
                  max={4320}
                  step={10}
                  value={height}
                  placeholder="Tinggi"
                  aria-label="Tinggi resolusi"
                  onChange={(event) => {
                    setHeight(event.target.value);
                    setSaved(false);
                    setFormError(null);
                  }}
                />
              </div>
            </div>

            {instance.supportsGraphicsBackend ? (
              <label className="field" htmlFor="instance-renderer">
                <span className="label">Renderer</span>
                <select
                  id="instance-renderer"
                  className="input select"
                  value={renderer}
                  onChange={(event) => {
                    setRenderer(event.target.value);
                    setSaved(false);
                    setFormError(null);
                  }}
                >
                  <option value="">Bawaan versi</option>
                  <option value="opengl">OpenGL</option>
                  <option value="vulkan">Vulkan</option>
                </select>
              </label>
            ) : null}

            <label className="field field--wide" htmlFor="instance-jvm">
              <span className="label">Argumen JVM tambahan</span>
              <input
                id="instance-jvm"
                className="input input--mono"
                type="text"
                value={jvmArgs}
                placeholder="-XX:+UseG1GC"
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => {
                  setJvmArgs(event.target.value);
                  setSaved(false);
                  setFormError(null);
                }}
              />
            </label>
          </div>

          <p className="hint">
            Kosongkan RAM untuk memakai bawaan {defaultRam} MB; resolusi kosong memakai {defaultResolution}. Argumen
            JVM dibaca saat instance dijalankan ulang.
          </p>
          {formError ? (
            <p className="field__error" role="alert">
              {formError}
            </p>
          ) : null}
          <div className="form-actions">
            <button type="submit" className="btn btn--primary" disabled={saving}>
              {saving ? "Menyimpan…" : "Simpan pengaturan"}
            </button>
            <span className={`hint hint--inline${saved ? " hint--saved" : ""}`} role="status">
              {saved ? "Tersimpan." : ""}
            </span>
          </div>
        </form>
      </section>

      <section className="section" aria-labelledby="instance-log-title">
        <div className="section-head">
          <h2 className="section-title" id="instance-log-title">
            Log
          </h2>
          <div className="tabs" role="tablist" aria-label="Berkas log">
            <button
              type="button"
              role="tab"
              className="tabs__item"
              aria-selected={tab === "launch"}
              onClick={() => setTab("launch")}
            >
              Peluncuran
            </button>
            <button
              type="button"
              role="tab"
              className="tabs__item"
              aria-selected={tab === "latest"}
              onClick={() => setTab("latest")}
            >
              latest.log
            </button>
          </div>
        </div>
        <pre className="log selectable" ref={logRef} tabIndex={0} aria-label="Isi log">
          {logText || (running ? "Menunggu output Minecraft…" : "Belum ada log.")}
        </pre>
      </section>

      <section className="section" aria-labelledby="instance-danger-title">
        <div className="section-head">
          <h2 className="section-title" id="instance-danger-title">
            Hapus instance
          </h2>
        </div>
        {confirmDelete ? (
          <div className="danger-confirm">
            <p className="danger-confirm__text">
              Hapus instance <strong>{instance.id}</strong>? Dunia, pengaturan, dan log instance ini ikut terhapus.
              Versi, library, dan aset bersama tidak dihapus.
            </p>
            <div className="danger-confirm__actions">
              <button type="button" className="btn btn--danger-solid" disabled={deleting} onClick={() => void remove()}>
                {deleting ? "Menghapus…" : "Ya, hapus"}
              </button>
              <button type="button" className="link" disabled={deleting} onClick={() => setConfirmDelete(false)}>
                Batal
              </button>
            </div>
          </div>
        ) : (
          <div className="danger-row">
            <p className="section-note section-note--flush">
              Menghapus instance akan menghapus folder game, dunia, dan log milik instance ini.
            </p>
            <button
              type="button"
              className="btn btn--danger"
              disabled={running || busy}
              title={running || busy ? "Hentikan Minecraft terlebih dahulu." : undefined}
              onClick={() => setConfirmDelete(true)}
            >
              Hapus instance
            </button>
          </div>
        )}
      </section>
    </>
  );
}
