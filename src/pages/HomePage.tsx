import { PageHeader } from "../components/PageHeader";
import type { AppInfo, PageId, RuntimeInfo } from "../lib/types";

interface HomePageProps {
  username: string;
  runtimes: RuntimeInfo[];
  available: number;
  loading: boolean;
  appInfo: AppInfo | null;
  onNavigate: (page: PageId) => void;
}

export function HomePage({ username, runtimes, available, loading, appInfo, onNavigate }: HomePageProps) {
  const total = runtimes.length || 4;
  const dataDir = appInfo?.dataDir ?? "%APPDATA%\\CluxLauncher";
  const version = appInfo?.version ?? "0.1.0";

  return (
    <>
      <PageHeader title="Beranda" description="Ringkasan launcher di mesin ini." />

      <section className="section" aria-labelledby="home-summary-title">
        <div className="section-head">
          <h2 className="section-title" id="home-summary-title">
            Ringkasan
          </h2>
        </div>
        <dl className="kv">
          <dt>Profil</dt>
          <dd>
            <span className="kv__value">
              <strong>{username}</strong>
              <span className="kv__mono">Offline</span>
              <button type="button" className="link" onClick={() => onNavigate("settings")}>
                Ubah
              </button>
            </span>
          </dd>
          <dt>Runtime</dt>
          <dd>{loading ? "Memeriksa…" : `${available} dari ${total} runtime siap`}</dd>
          <dt>Folder data</dt>
          <dd className="kv__mono selectable" title={dataDir}>
            {dataDir}
          </dd>
          <dt>Versi</dt>
          <dd>{version}</dd>
        </dl>
      </section>

      <section className="section" aria-labelledby="home-runtimes-title">
        <div className="section-head">
          <h2 className="section-title" id="home-runtimes-title">
            Runtime Java
          </h2>
          <span className="section-meta">8 · 17 · 21 · 25</span>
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
    </>
  );
}
