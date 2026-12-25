import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { openDataFolder, saveSettings } from "../lib/ipc";
import type { AppInfo, LauncherConfig, RuntimeInfo } from "../lib/types";

interface SettingsPageProps {
  username: string;
  runtimes: RuntimeInfo[];
  appInfo: AppInfo | null;
  loading: boolean;
  settings: LauncherConfig | null;
  onUsernameChange: (name: string) => void;
  onSettingsSaved: (settings: LauncherConfig) => void;
}

const USERNAME_PATTERN = /^[A-Za-z0-9_]{3,16}$/;

export function SettingsPage({
  username,
  runtimes,
  appInfo,
  loading,
  settings,
  onUsernameChange,
  onSettingsSaved,
}: SettingsPageProps) {
  const [draft, setDraft] = useState(username);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [ramMin, setRamMin] = useState("512");
  const [ramMax, setRamMax] = useState("2048");
  const [width, setWidth] = useState("");
  const [height, setHeight] = useState("");
  const [gameSaving, setGameSaving] = useState(false);
  const [gameSaved, setGameSaved] = useState(false);
  const [gameError, setGameError] = useState<string | null>(null);
  const [folderError, setFolderError] = useState<string | null>(null);

  useEffect(() => {
    setDraft(username);
  }, [username]);

  useEffect(() => {
    if (!settings) return;
    setRamMin(String(settings.memoryMinMb));
    setRamMax(String(settings.memoryMaxMb));
    setWidth(settings.resolution ? String(settings.resolution.width) : "");
    setHeight(settings.resolution ? String(settings.resolution.height) : "");
  }, [settings]);

  const submitProfile = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const candidate = draft.trim();
    if (!USERNAME_PATTERN.test(candidate)) {
      setError("Nama harus 3–16 karakter dan hanya boleh berisi huruf, angka, atau garis bawah.");
      setSaved(false);
      return;
    }
    setError(null);
    onUsernameChange(candidate);
    setDraft(candidate);
    setSaved(true);
  };

  const submitGame = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (gameSaving) return;
    setGameError(null);
    setGameSaved(false);

    const min = Number(ramMin);
    const max = Number(ramMax);
    if (!Number.isInteger(min) || !Number.isInteger(max) || min < 128 || max > 65536 || min > 65536 || max < 128) {
      setGameError("RAM harus bilangan bulat 128–65536 MB.");
      return;
    }
    if (min > max) {
      setGameError("RAM maksimum harus lebih besar atau sama dengan RAM minimum.");
      return;
    }

    let resolution: { width: number; height: number } | null = null;
    if (width.trim() !== "" || height.trim() !== "") {
      if (width.trim() === "" || height.trim() === "") {
        setGameError("Isi lebar dan tinggi resolusi, atau kosongkan keduanya.");
        return;
      }
      const w = Number(width);
      const h = Number(height);
      if (!Number.isInteger(w) || !Number.isInteger(h) || w < 320 || w > 7680 || h < 240 || h > 4320) {
        setGameError("Resolusi harus 320–7680 × 240–4320.");
        return;
      }
      resolution = { width: w, height: h };
    }

    setGameSaving(true);
    try {
      const updated = await saveSettings({ memoryMinMb: min, memoryMaxMb: max, resolution });
      onSettingsSaved(updated);
      setGameSaved(true);
    } catch (err) {
      setGameError(err instanceof Error ? err.message : String(err));
    } finally {
      setGameSaving(false);
    }
  };

  const available = runtimes.filter((runtime) => runtime.available).length;
  const total = runtimes.length || 4;
  const dataDir = appInfo?.dataDir ?? "%APPDATA%\\CluxLauncher";

  const openFolder = async () => {
    setFolderError(null);
    try {
      await openDataFolder();
    } catch (err) {
      setFolderError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <>
      <PageHeader title="Pengaturan" description="Profil offline, permainan, runtime Java, dan lokasi penyimpanan." />

      <section className="section" aria-labelledby="settings-profile-title">
        <div className="section-head">
          <h2 className="section-title" id="settings-profile-title">
            Profil offline
          </h2>
          <span className="section-meta">Singleplayer</span>
        </div>
        <form onSubmit={submitProfile} noValidate>
          <div className="form-row">
            <label className="field" htmlFor="settings-username">
              <span className="label">Nama</span>
              <input
                id="settings-username"
                className="input"
                name="username"
                type="text"
                value={draft}
                maxLength={16}
                spellCheck={false}
                autoComplete="off"
                placeholder="Steve"
                onChange={(event) => {
                  setDraft(event.target.value);
                  setSaved(false);
                  setError(null);
                }}
              />
            </label>
            <button type="submit" className="btn btn--primary" disabled={draft.trim() === username}>
              Simpan
            </button>
          </div>
          <p className={`hint${saved ? " hint--saved" : ""}`} role="status">
            {saved ? "Nama tersimpan." : "3–16 karakter: huruf, angka, garis bawah."}
          </p>
          {error ? (
            <p className="field__error" role="alert">
              {error}
            </p>
          ) : null}
        </form>
      </section>

      <section className="section" aria-labelledby="settings-game-title">
        <div className="section-head">
          <h2 className="section-title" id="settings-game-title">
            Permainan
          </h2>
          <span className="section-meta">Bawaan</span>
        </div>
        <form onSubmit={(event) => void submitGame(event)} noValidate>
          <div className="form-grid">
            <label className="field" htmlFor="settings-ram-min">
              <span className="label">RAM minimum (MB)</span>
              <input
                id="settings-ram-min"
                className="input input--mono"
                type="number"
                inputMode="numeric"
                min={128}
                max={65536}
                step={64}
                value={ramMin}
                onChange={(event) => {
                  setRamMin(event.target.value);
                  setGameSaved(false);
                  setGameError(null);
                }}
              />
            </label>
            <label className="field" htmlFor="settings-ram-max">
              <span className="label">RAM maksimum (MB)</span>
              <input
                id="settings-ram-max"
                className="input input--mono"
                type="number"
                inputMode="numeric"
                min={128}
                max={65536}
                step={64}
                value={ramMax}
                onChange={(event) => {
                  setRamMax(event.target.value);
                  setGameSaved(false);
                  setGameError(null);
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
                    setGameSaved(false);
                    setGameError(null);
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
                    setGameSaved(false);
                    setGameError(null);
                  }}
                />
              </div>
            </div>
          </div>
          <p className="hint">
            Dipakai oleh instance yang tidak menentukan RAM atau resolusinya sendiri. Resolusi kosong memakai bawaan
            Minecraft.
          </p>
          {gameError ? (
            <p className="field__error" role="alert">
              {gameError}
            </p>
          ) : null}
          <div className="form-actions">
            <button type="submit" className="btn btn--primary" disabled={gameSaving || !settings}>
              {gameSaving ? "Menyimpan…" : "Simpan"}
            </button>
            <span className={`hint hint--inline${gameSaved ? " hint--saved" : ""}`} role="status">
              {gameSaved ? "Pengaturan tersimpan." : ""}
            </span>
          </div>
        </form>
      </section>

      <section className="section" aria-labelledby="settings-runtime-title">
        <div className="section-head">
          <h2 className="section-title" id="settings-runtime-title">
            Runtime Java
          </h2>
          <span className="section-meta">{loading ? "Memeriksa…" : `${available}/${total} siap`}</span>
        </div>
        {loading ? (
          <p className="section-note">Memeriksa runtime…</p>
        ) : runtimes.length === 0 ? (
          <p className="section-note">Runtime hanya bisa dideteksi saat aplikasi dijalankan lewat Tauri.</p>
        ) : (
          <ul className="list">
            {runtimes.map((runtime) => (
              <li key={runtime.major} className="list__row">
                <span className="list__label">Java {runtime.major}</span>
                <span className="list__main">
                  <span className="list__title">
                    {runtime.available ? (runtime.javaVersion ?? "Versi tidak diketahui") : "Belum terpasang"}
                    {runtime.available && runtime.release ? <small>{runtime.release}</small> : null}
                  </span>
                  <span
                    className={`list__detail${runtime.available ? " selectable" : " list__detail--warn"}`}
                    title={runtime.available ? (runtime.dir ?? undefined) : undefined}
                  >
                    {runtime.available
                      ? (runtime.dir ?? runtime.javaExe ?? "—")
                      : (runtime.reason ?? "Runtime belum tersedia.")}
                  </span>
                </span>
                <span className={`status${runtime.available ? " status--ok" : ""}`}>
                  <span className={`dot${runtime.available ? " dot--on" : " dot--off"}`} aria-hidden="true" />
                  {runtime.available ? "Siap" : "Belum ada"}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="section" aria-labelledby="settings-storage-title">
        <div className="section-head">
          <h2 className="section-title" id="settings-storage-title">
            Penyimpanan
          </h2>
          <button type="button" className="link section-action" onClick={() => void openFolder()}>
            Buka folder data
          </button>
        </div>
        <p className="section-note">
          Manifest, versi, library, aset, dan instance disimpan di folder ini. Runtime Java ikut dibundel bersama
          aplikasi.
        </p>
        <p className="path selectable" aria-label="Lokasi data">
          {dataDir}
        </p>
        {folderError ? (
          <p className="field__error" role="alert">
            {folderError}
          </p>
        ) : null}
      </section>
    </>
  );
}
