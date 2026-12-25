import { useEffect, useMemo, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { formatDate, typeLabel } from "../lib/format";
import type { CatalogResponse, InstanceView } from "../lib/types";

type Filter = "all" | "release" | "snapshot" | "supported" | "installed";

const FILTERS: Array<{ id: Filter; label: string }> = [
  { id: "all", label: "Semua" },
  { id: "release", label: "Release" },
  { id: "snapshot", label: "Snapshot" },
  { id: "supported", label: "Didukung" },
  { id: "installed", label: "Terpasang" },
];

const PAGE_SIZE = 60;

interface VersionsPageProps {
  catalog: CatalogResponse | null;
  loading: boolean;
  error: string | null;
  instances: InstanceView[];
  onRefresh: () => void;
  onCreate: (versionId: string) => Promise<void>;
  onOpenInstance: (instanceId: string) => void;
}

export function VersionsPage({
  catalog,
  loading,
  error,
  instances,
  onRefresh,
  onCreate,
  onOpenInstance,
}: VersionsPageProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [limit, setLimit] = useState(PAGE_SIZE);
  const [creatingId, setCreatingId] = useState<string | null>(null);

  useEffect(() => {
    setLimit(PAGE_SIZE);
  }, [query, filter]);

  const instanceByVersion = useMemo(() => {
    const map = new Map<string, InstanceView>();
    for (const instance of instances) {
      if (!map.has(instance.versionId)) map.set(instance.versionId, instance);
    }
    return map;
  }, [instances]);

  const filtered = useMemo(() => {
    const versions = catalog?.versions ?? [];
    const needle = query.trim().toLowerCase();
    return versions.filter((version) => {
      if (needle && !version.id.toLowerCase().includes(needle)) return false;
      switch (filter) {
        case "release":
          return version.versionType === "release";
        case "snapshot":
          return version.versionType === "snapshot";
        case "supported":
          return version.support === "supported";
        case "installed":
          return version.installed || instanceByVersion.has(version.id);
        default:
          return true;
      }
    });
  }, [catalog, query, filter, instanceByVersion]);

  const visible = filtered.slice(0, limit);

  const create = async (versionId: string) => {
    if (creatingId) return;
    setCreatingId(versionId);
    try {
      await onCreate(versionId);
    } catch {
      /* errors surface through the app toast */
    } finally {
      setCreatingId(null);
    }
  };

  const description = catalog
    ? `Katalog resmi Mojang. Terbaru: ${catalog.latestRelease}.`
    : "Katalog versi Minecraft: Java Edition dari manifest resmi Mojang.";

  return (
    <>
      <PageHeader title="Versi" description={description} />

      <div className="toolbar">
        <label className="field field--search" htmlFor="versions-search">
          <span className="label">Cari versi</span>
          <input
            id="versions-search"
            className="input"
            type="search"
            value={query}
            placeholder="Contoh: 1.21 atau 26.4"
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
        <button type="button" className="link toolbar__refresh" disabled={loading} onClick={onRefresh}>
          {loading ? "Memuat…" : "Muat ulang"}
        </button>
      </div>

      <div className="segmented" role="group" aria-label="Filter versi">
        {FILTERS.map((item) => (
          <button
            key={item.id}
            type="button"
            className="segmented__item"
            aria-pressed={filter === item.id}
            onClick={() => setFilter(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>

      <section className="section section--tight" aria-label="Daftar versi">
        <div className="section-head">
          <h2 className="section-title">Daftar versi</h2>
          <span className="section-meta">
            {catalog ? `${filtered.length} dari ${catalog.versions.length} versi` : loading ? "Memuat…" : "—"}
          </span>
        </div>

        {error && catalog ? (
          <p className="notice notice--error selectable" role="alert">
            Gagal memuat ulang katalog: {error}
          </p>
        ) : null}

        {error && !catalog ? (
          <div className="empty">
            <p className="empty__title">Gagal memuat katalog</p>
            <p className="empty__text selectable">{error}</p>
            <button type="button" className="btn btn--primary" disabled={loading} onClick={onRefresh}>
              Coba lagi
            </button>
          </div>
        ) : !catalog && loading ? (
          <p className="section-note">Mengambil daftar versi dari Mojang…</p>
        ) : !catalog ? (
          <p className="section-note">Katalog belum tersedia.</p>
        ) : filtered.length === 0 ? (
          <div className="empty">
            <p className="empty__title">Tidak ada versi yang cocok</p>
            <p className="empty__text">Ubah kata kunci atau filter untuk melihat versi lain.</p>
            <button
              type="button"
              className="btn btn--quiet"
              onClick={() => {
                setQuery("");
                setFilter("all");
              }}
            >
              Reset pencarian
            </button>
          </div>
        ) : (
          <>
            <div className="versions" role="list">
              {visible.map((version) => {
                const instance = instanceByVersion.get(version.id);
                const busy = creatingId !== null;
                return (
                  <div className="version-row" role="listitem" key={version.id}>
                    <span className="version-row__id selectable" title={version.id}>
                      {version.id}
                    </span>
                    <span className="version-row__type">{typeLabel(version.versionType)}</span>
                    <span className="version-row__date">{formatDate(version.releaseTime)}</span>
                    <span className={`badge badge--${version.support}`}>
                      {version.support === "supported" ? "Didukung" : "Lama"}
                    </span>
                    <span className="version-row__java">Java {version.javaMajor}</span>
                    <span className="version-row__action">
                      {instance ? (
                        <button
                          type="button"
                          className="btn btn--quiet btn--small"
                          onClick={() => onOpenInstance(instance.id)}
                        >
                          Buka
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="btn btn--quiet btn--small"
                          disabled={busy}
                          onClick={() => void create(version.id)}
                        >
                          {creatingId === version.id ? "Membuat…" : "Buat instance"}
                        </button>
                      )}
                    </span>
                  </div>
                );
              })}
            </div>
            {filtered.length > visible.length ? (
              <div className="more">
                <button type="button" className="btn btn--quiet" onClick={() => setLimit((value) => value + PAGE_SIZE)}>
                  Tampilkan {Math.min(PAGE_SIZE, filtered.length - visible.length)} versi lagi
                </button>
                <span className="more__meta">
                  {visible.length} dari {filtered.length}
                </span>
              </div>
            ) : null}
          </>
        )}
      </section>
    </>
  );
}
