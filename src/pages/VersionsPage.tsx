import { PageHeader } from "../components/PageHeader";
import type { PreviewVersion } from "../lib/types";

const PREVIEW: PreviewVersion[] = [
  { id: "26.4.1", channel: "Release", java: 25, status: "Didukung" },
  { id: "26.4.1-rc-4", channel: "Snapshot", java: 25, status: "Segera" },
  { id: "26.4", channel: "Release", java: 25, status: "Didukung" },
  { id: "1.21.11", channel: "Release", java: 21, status: "Didukung" },
  { id: "1.20.4", channel: "Release", java: 17, status: "Didukung" },
  { id: "1.8.9", channel: "Legacy", java: 8, status: "Legacy" },
];

function statusDot(status: PreviewVersion["status"]): string {
  if (status === "Didukung") return "dot dot--on";
  if (status === "Segera") return "dot";
  return "dot dot--off";
}

export function VersionsPage() {
  return (
    <>
      <PageHeader
        kicker="Katalog"
        kickerTail="API Mojang"
        title={
          <>
            Indeks <em>versi.</em>
          </>
        }
        lede={
          <>
            Seluruh rilis dan snapshot Minecraft: Java Edition — dari yang paling tua sampai <strong>26.4.1</strong> —
            diambil langsung dari <span className="selectable">version_manifest_v2.json</span>. Fokus dukungan: 1.20
            sampai 26.4.x.
          </>
        }
      />

      <div className="preview-note" role="note">
        <span>Pratinjau tata letak · daftar nyata menyusul</span>
        <b>Fase 1</b>
      </div>

      <div className="index" aria-label="Pratinjau indeks versi">
        {PREVIEW.map((item, position) => (
          <div key={item.id} className="index-row index-row--preview" aria-disabled="true">
            <span className="index-row__num">{String(position + 1).padStart(3, "0")}</span>
            <span className="index-row__name">{item.id}</span>
            <span className="index-row__meta">
              <span>{item.channel}</span>
              <i aria-hidden="true" />
              <span className="index-row__java">Java {item.java}</span>
            </span>
            <span className={`index-row__status${item.status === "Didukung" ? " index-row__status--ok" : ""}`}>
              <span className={statusDot(item.status)} aria-hidden="true" />
              {item.status}
            </span>
          </div>
        ))}
      </div>

      <section className="section">
        <div className="section-head">
          <h2 className="section-title">
            Yang menyusul di <em>Fase 1.</em>
          </h2>
          <span className="section-note">Mesin launcher · Rust</span>
        </div>
        <ol className="steps">
          <li>
            <span>01</span>
            <span>Manifest Mojang diambil dan di-cache, lengkap dengan pencarian dan filter Release / Snapshot / Didukung.</span>
          </li>
          <li>
            <span>02</span>
            <span>Resolver rule Windows memilih library dan natives yang tepat untuk tiap versi.</span>
          </li>
          <li>
            <span>03</span>
            <span>Downloader paralel dengan verifikasi SHA-1 — client, libraries, assets, sekali untuk semua instance.</span>
          </li>
        </ol>
      </section>
    </>
  );
}
