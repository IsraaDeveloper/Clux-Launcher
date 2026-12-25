import { useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import type { AppInfo, RuntimeInfo } from "../lib/types";

interface SettingsPageProps {
  username: string;
  runtimes: RuntimeInfo[];
  appInfo: AppInfo | null;
  loading: boolean;
  onUsernameChange: (name: string) => void;
}

const USERNAME_PATTERN = /^[A-Za-z0-9_]{3,16}$/;

export function SettingsPage({ username, runtimes, appInfo, loading, onUsernameChange }: SettingsPageProps) {
  const [draft, setDraft] = useState(username);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setDraft(username);
  }, [username]);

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

  const available = runtimes.filter((runtime) => runtime.available).length;
  const total = runtimes.length || 4;
  const dataDir = appInfo?.dataDir ?? "%APPDATA%\\CluxLauncher";

  return (
    <>
      <PageHeader title="Pengaturan" description="Profil offline, runtime Java bawaan, dan lokasi penyimpanan." />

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
        </div>
        <p className="section-note">
          Manifest, versi, library, aset, dan instance disimpan di folder ini. Runtime Java ikut dibundel bersama
          aplikasi.
        </p>
        <p className="path selectable" aria-label="Lokasi data">
          {dataDir}
        </p>
      </section>
    </>
  );
}
