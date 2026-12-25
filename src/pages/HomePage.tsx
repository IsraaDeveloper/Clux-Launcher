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
      <header>
        <p className="kicker">
          <span className="kicker__dot" aria-hidden="true" />
          <span>Edisi 001</span>
          <span className="kicker__sep" aria-hidden="true">
            /
          </span>
          <span className="kicker__strong">Pustaka pribadi · Windows x64</span>
        </p>
        <h1 className="display display-home">
          Pilih dunia.
          <br />
          Tekan <em>mulai.</em>
        </h1>
        <p className="lede">
          Clux Launcher menjalankan <strong>Minecraft: Java Edition</strong> langsung di Windows dengan runtime Java
          built-in. Semua versi diambil dari API Mojang — untuk sekarang, cukup profil offline untuk singleplayer.
        </p>
        <div className="actions">
          <button type="button" className="btn btn--primary" onClick={() => onNavigate("versions")}>
            Lihat semua versi
            <span className="btn__arrow" aria-hidden="true">
              →
            </span>
          </button>
          <button type="button" className="btn btn--text" onClick={() => onNavigate("settings")}>
            Buka pengaturan
          </button>
        </div>
      </header>

      <div className="meta-strip" role="group" aria-label="Ringkasan status">
        <div className="meta-cell">
          <p className="meta-cell__label">Runtime</p>
          <p className="meta-cell__value">
            {loading ? "…" : available}
            <em>/{total}</em>
          </p>
          <p className="meta-cell__hint">Java 8 · 17 · 21 · 25</p>
        </div>
        <div className="meta-cell">
          <p className="meta-cell__label">Lokasi data</p>
          <p className="meta-cell__value meta-cell__value--mono selectable" title={dataDir}>
            {dataDir}
          </p>
          <p className="meta-cell__hint">Bisa diubah di Pengaturan</p>
        </div>
        <div className="meta-cell">
          <p className="meta-cell__label">Instance</p>
          <p className="meta-cell__value">00</p>
          <p className="meta-cell__hint">Rak masih kosong</p>
        </div>
        <div className="meta-cell">
          <p className="meta-cell__label">Versi</p>
          <p className="meta-cell__value">{version}</p>
          <p className="meta-cell__hint">GPLv3</p>
        </div>
      </div>

      <section className="section" aria-labelledby="home-instance-title">
        <div className="section-head">
          <h2 className="section-title" id="home-instance-title">
            Instance <em>— {username}</em>
          </h2>
          <span className="section-note">Rak kosong · 00</span>
        </div>
        <div className="empty">
          <div>
            <p className="empty__quote">
              Belum ada dunia
              <br />
              yang <em>menunggu.</em>
            </p>
            <p className="empty__body">
              Katalog versi, unduhan, dan tombol Mainkan akan hidup di fase berikutnya. Sampai di situ, kenali dulu
              ruang kerjanya.
            </p>
          </div>
          <ol className="steps">
            <li>
              <span>01</span>
              <span>Pilih versi dari katalog yang diambil langsung dari API Mojang.</span>
            </li>
            <li>
              <span>02</span>
              <span>Client, library, dan aset diunduh sekali, lalu dipakai bersama semua instance.</span>
            </li>
            <li>
              <span>03</span>
              <span>Tekan Mainkan — runtime Java yang tepat dipilih otomatis.</span>
            </li>
          </ol>
        </div>
      </section>

      <section className="section" aria-labelledby="home-runtime-title">
        <div className="section-head">
          <h2 className="section-title" id="home-runtime-title">
            Runtime <em>built-in.</em>
          </h2>
          <span className="section-note">Terdeteksi di mesin ini</span>
        </div>
        <div className="runtime-strip">
          {loading ? (
            <span className="chip chip--dim">
              <span className="dot" aria-hidden="true" />
              Memeriksa runtime…
            </span>
          ) : runtimes.length === 0 ? (
            <span className="chip chip--dim">
              <span className="dot" aria-hidden="true" />
              Jalankan lewat Tauri untuk melihat runtime
            </span>
          ) : (
            runtimes.map((runtime) => (
              <span key={runtime.major} className={`chip${runtime.available ? "" : " chip--dim"}`}>
                <span className={`dot${runtime.available ? " dot--on" : " dot--off"}`} aria-hidden="true" />
                <b>Java {runtime.major}</b>
                <span className="chip__ver">{runtime.available ? (runtime.javaVersion ?? "siap") : "belum ada"}</span>
              </span>
            ))
          )}
        </div>
      </section>
    </>
  );
}
