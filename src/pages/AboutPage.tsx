import { PageHeader } from "../components/PageHeader";
import type { AppInfo } from "../lib/types";

interface AboutPageProps {
  appInfo: AppInfo | null;
}

const CREDITS: Array<{ name: string; use: string }> = [
  { name: "Tauri 2", use: "Kerangka aplikasi · Apache-2.0 / MIT" },
  { name: "React · Vite · TypeScript", use: "Antarmuka · MIT" },
  { name: "Instrument Serif", use: "Tipografi display · SIL OFL 1.1" },
  { name: "Inter Tight", use: "Tipografi antarmuka · SIL OFL 1.1" },
  { name: "JetBrains Mono", use: "Tipografi metadata · SIL OFL 1.1" },
  { name: "Eclipse Temurin JRE 8 · 17 · 21 · 25", use: "Runtime Minecraft · GPLv2 + CPE" },
];

export function AboutPage({ appInfo }: AboutPageProps) {
  const version = appInfo?.version ?? "0.1.0";
  const identifier = appInfo?.identifier ?? "com.israadev.cluxlauncher";

  return (
    <>
      <PageHeader
        kicker="Tentang"
        kickerTail="Edisi Windows"
        size="md"
        title={
          <>
            Clux <em>Launcher.</em>
          </>
        }
      />

      <div className="about-grid">
        <div>
          <p className="about-manifesto">
            Tipografi dulu,
            <br />
            dekorasi <em>belakangan.</em>
          </p>
          <p className="about-copy">
            Clux Launcher adalah launcher kecil untuk Minecraft: Java Edition di Windows. Dibangun dari nol dengan
            Tauri dan Rust, tanpa fork launcher lain. Runtime Java 8, 17, 21, dan 25 sudah dibundel; semua versi
            diambil dari API resmi Mojang.
          </p>
          <p className="about-copy">
            Untuk saat ini permainan berjalan dengan profil offline untuk singleplayer. Dukungan akun Microsoft
            disiapkan sebagai fase terpisah.
          </p>
        </div>

        <div>
          <dl className="kv">
            <dt>Versi</dt>
            <dd>
              <strong>{version}</strong> · Edisi Windows
            </dd>
            <dt>Identifier</dt>
            <dd className="selectable">{identifier}</dd>
            <dt>Lisensi</dt>
            <dd>
              <strong>GNU GPLv3</strong> — kode sumber terbuka
            </dd>
            <dt>Repositori</dt>
            <dd className="selectable">github.com/IsraaDeveloper/Clux-Launcher</dd>
          </dl>
        </div>
      </div>

      <section className="section" aria-labelledby="about-credits-title">
        <div className="section-head">
          <h2 className="section-title" id="about-credits-title">
            Komponen <em>pihak ketiga.</em>
          </h2>
          <span className="section-note">Semua upstream, bukan fork launcher</span>
        </div>
        <ul className="credit-list">
          {CREDITS.map((credit) => (
            <li key={credit.name} className="credit-row">
              <span className="credit-row__name">{credit.name}</span>
              <span className="credit-row__use">{credit.use}</span>
            </li>
          ))}
        </ul>
      </section>

      <p className="fineprint">
        <strong>Tidak ada aset Minecraft yang dibundel</strong> di aplikasi ini. Client jar, libraries, assets, dan
        natives diunduh saat runtime dari server Mojang atas permintaan pengguna. Minecraft adalah merek dagang Mojang
        Synergies AB; proyek ini tidak berafiliasi dengan Mojang maupun Microsoft.
      </p>
    </>
  );
}
