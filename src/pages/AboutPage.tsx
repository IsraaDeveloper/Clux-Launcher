import { PageHeader } from "../components/PageHeader";
import type { AppInfo } from "../lib/types";

interface AboutPageProps {
  appInfo: AppInfo | null;
}

const COMPONENTS: Array<{ name: string; license: string }> = [
  { name: "Tauri 2", license: "Apache-2.0 / MIT" },
  { name: "React · Vite · TypeScript", license: "MIT" },
  { name: "Instrument Serif", license: "SIL OFL 1.1" },
  { name: "Inter Tight", license: "SIL OFL 1.1" },
  { name: "JetBrains Mono", license: "SIL OFL 1.1" },
  { name: "Eclipse Temurin JRE 8 · 17 · 21 · 25", license: "GPLv2 + CPE" },
];

export function AboutPage({ appInfo }: AboutPageProps) {
  const version = appInfo?.version ?? "0.1.0";
  const identifier = appInfo?.identifier ?? "com.israadev.cluxlauncher";

  return (
    <>
      <PageHeader title="Tentang" description="Clux Launcher — launcher Minecraft: Java Edition untuk Windows." />

      <p className="about-copy">
        Launcher kecil yang dibangun dari nol dengan Tauri dan Rust, tanpa fork launcher lain. Runtime Java 8, 17,
        21, dan 25 sudah dibundel; client, library, dan aset diunduh dari server Mojang saat versi dipasang.
      </p>
      <p className="about-copy">
        Untuk saat ini permainan memakai profil offline untuk singleplayer. Dukungan akun Microsoft disiapkan
        sebagai fase terpisah.
      </p>

      <section className="section" aria-label="Informasi aplikasi">
        <dl className="kv">
          <dt>Versi</dt>
          <dd>
            <strong>{version}</strong> · Windows x64
          </dd>
          <dt>Identifier</dt>
          <dd className="kv__mono selectable">{identifier}</dd>
          <dt>Lisensi</dt>
          <dd>
            <strong>GNU GPLv3</strong>
          </dd>
          <dt>Repositori</dt>
          <dd className="selectable">github.com/IsraaDeveloper/Clux-Launcher</dd>
        </dl>
      </section>

      <section className="section" aria-labelledby="about-components-title">
        <div className="section-head">
          <h2 className="section-title" id="about-components-title">
            Komponen pihak ketiga
          </h2>
          <span className="section-meta">Lisensi</span>
        </div>
        <ul className="list">
          {COMPONENTS.map((component) => (
            <li key={component.name} className="list__row list__row--plain">
              <span className="list__label">{component.name}</span>
              <span className="list__aside">{component.license}</span>
            </li>
          ))}
        </ul>
      </section>

      <p className="legal">
        <strong>Tidak ada aset Minecraft yang dibundel</strong> di aplikasi ini. Client jar, library, aset, dan natives
        diunduh saat runtime dari server Mojang atas permintaan pengguna. Minecraft adalah merek dagang Mojang
        Synergies AB; proyek ini tidak berafiliasi dengan Mojang maupun Microsoft.
      </p>
    </>
  );
}
