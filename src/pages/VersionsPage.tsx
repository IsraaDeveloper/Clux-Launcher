import { PageHeader } from "../components/PageHeader";

const RUNTIME_MAPPING: Array<{ label: string; range: string }> = [
  { label: "Java 8", range: "1.16.5 dan sebelumnya" },
  { label: "Java 17", range: "1.17 – 1.20.4" },
  { label: "Java 21", range: "1.20.5 – 1.21.11" },
  { label: "Java 25", range: "26.x" },
];

const COMMANDS: string[] = [
  "clux versions --search 1.21",
  "clux install 1.21.11",
  "clux launch 1.21.x --offline <nama>",
];

export function VersionsPage() {
  return (
    <>
      <PageHeader
        title="Versi"
        description="Daftar versi diambil dari manifest resmi Mojang. Runtime Java dipilih otomatis sesuai versi yang dipasang."
      />

      <section className="section" aria-labelledby="versions-mapping-title">
        <div className="section-head">
          <h2 className="section-title" id="versions-mapping-title">
            Pemetaan runtime
          </h2>
          <span className="section-meta">Java bawaan</span>
        </div>
        <ul className="list">
          {RUNTIME_MAPPING.map((row) => (
            <li key={row.label} className="list__row list__row--plain">
              <span className="list__label">{row.label}</span>
              <span className="list__aside">{row.range}</span>
            </li>
          ))}
        </ul>
      </section>

      <section className="section" aria-labelledby="versions-cli-title">
        <div className="section-head">
          <h2 className="section-title" id="versions-cli-title">
            Baris perintah
          </h2>
          <span className="section-meta">clux</span>
        </div>
        <p className="section-note">
          Katalog di jendela ini belum terhubung ke mesin peluncuran. Untuk sekarang, versi dipasang dan dijalankan
          lewat <span className="kv__mono">clux</span> di terminal.
        </p>
        <div className="cmd-list">
          {COMMANDS.map((command) => (
            <div key={command} className="cmd-row">
              <span className="cmd-row__prompt" aria-hidden="true">
                $
              </span>
              <code>{command}</code>
            </div>
          ))}
        </div>
      </section>
    </>
  );
}
