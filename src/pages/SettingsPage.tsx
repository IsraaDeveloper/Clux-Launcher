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

const USERNAME_PATTERN = /^[A-Za-z0-9_]{1,16}$/;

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
      setError("Nama harus 1–16 karakter dan hanya boleh berisi huruf, angka, atau garis bawah.");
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
      <PageHeader
        kicker="Pengaturan"
        kickerTail="Edisi Windows"
        size="md"
        title={
          <>
            Setelan<em>.</em>
          </>
        }
        lede="Profil offline, runtime Java yang dibundel, dan lokasi penyimpanan. Pengaturan peluncuran seperti RAM, resolusi, dan renderer menyusul bersama mesin launch."
      />

      <section className="block" aria-labelledby="settings-profile-title">
        <div className="block__head">
          <h2 className="block__title" id="settings-profile-title">
            Profil <em>offline.</em>
          </h2>
          <span className="section-note">Dipakai untuk singleplayer</span>
        </div>
        <form onSubmit={submitProfile} noValidate>
          <div className="field-row">
            <label className="field" htmlFor="settings-username">
              <input
                id="settings-username"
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
            <button type="submit" className="btn btn--primary btn--small" disabled={draft.trim() === username}>
              Simpan nama
            </button>
          </div>
          <p className="field__hint">
            {saved ? "Tersimpan · " : ""}Maks. 16 karakter · A–Z, 0–9, garis bawah
          </p>
          {error ? (
            <p className="field__error" role="alert">
              {error}
            </p>
          ) : null}
        </form>
      </section>

      <section className="block" aria-labelledby="settings-runtime-title">
        <div className="block__head">
          <h2 className="block__title" id="settings-runtime-title">
            Runtime <em>built-in.</em>
          </h2>
          <span className="section-note">{loading ? "Memeriksa…" : `${available}/${total} siap`}</span>
        </div>
        {loading ? (
          <p className="block__note">Memeriksa runtime Java yang terpasang…</p>
        ) : runtimes.length === 0 ? (
          <p className="block__note">
            Runtime hanya bisa dideteksi saat aplikasi dijalankan lewat Tauri. Di browser pratinjau ini daftar runtime
            sengaja dikosongkan.
          </p>
        ) : (
          <div className="rt-list">
            {runtimes.map((runtime) => (
              <div key={runtime.major} className="rt-row">
                <p className="rt-row__major">
                  {runtime.major}
                  <span>Java</span>
                </p>
                <div className="rt-row__main">
                  <p className="rt-row__title">
                    {runtime.available ? (runtime.javaVersion ?? "Versi tidak diketahui") : "Belum terpasang"}
                    {runtime.release ? <small>{runtime.release}</small> : null}
                  </p>
                  <p
                    className={`rt-row__path${runtime.available ? " selectable" : " rt-row__path--warn"}`}
                    title={runtime.available ? (runtime.dir ?? undefined) : undefined}
                  >
                    {runtime.available ? (runtime.dir ?? runtime.javaExe ?? "—") : (runtime.reason ?? "Runtime belum tersedia.")}
                  </p>
                </div>
                <span className={`rt-row__status${runtime.available ? " rt-row__status--ok" : ""}`}>
                  <span className={`dot${runtime.available ? " dot--on" : " dot--off"}`} aria-hidden="true" />
                  {runtime.available ? "Siap" : "Belum ada"}
                </span>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="block" aria-labelledby="settings-storage-title">
        <div className="block__head">
          <h2 className="block__title" id="settings-storage-title">
            Penyimpanan<em>.</em>
          </h2>
          <span className="section-note">Folder data pengguna</span>
        </div>
        <p className="block__note">
          Manifest, versi, library, asset, natives, dan instance akan disimpan di folder ini. Runtime Java sendiri
          ikut dibundel bersama aplikasi, jadi tidak perlu diunduh.
        </p>
        <p className="path-box selectable" aria-label="Lokasi data">
          {dataDir}
        </p>
      </section>
    </>
  );
}
