import type { NavItem, PageId } from "../lib/types";

const NAV: NavItem[] = [
  { id: "home", index: "01", label: "Beranda" },
  { id: "versions", index: "02", label: "Versi" },
  { id: "settings", index: "03", label: "Pengaturan" },
  { id: "about", index: "04", label: "Tentang" },
];

interface RailProps {
  page: PageId;
  version: string;
  username: string;
  available: number;
  total: number;
  loading: boolean;
  onNavigate: (page: PageId) => void;
}

export function Rail({ page, version, username, available, total, loading, onNavigate }: RailProps) {
  const effectiveTotal = total || 4;
  const ready = !loading && total > 0 && available === total;

  return (
    <aside className="rail" aria-label="Bilah samping">
      <button type="button" className="wordmark" onClick={() => onNavigate("home")} aria-label="Clux Launcher — kembali ke Beranda">
        <span className="wordmark__name">Clux</span>
        <span className="wordmark__sub">Launcher</span>
      </button>

      <p className="rail__edition">Edisi Windows · v{version}</p>

      <div className="rail__rule" />
      <p className="rail__label">Navigasi</p>

      <nav className="rail__nav" aria-label="Navigasi utama">
        {NAV.map((item) => (
          <button
            key={item.id}
            type="button"
            className="nav-item"
            aria-current={page === item.id ? "page" : undefined}
            onClick={() => onNavigate(item.id)}
          >
            <span className="nav-item__idx">{item.index}</span>
            <span>{item.label}</span>
            <span className="nav-item__arrow" aria-hidden="true">
              →
            </span>
          </button>
        ))}
      </nav>

      <div className="rail__spacer" />

      <div className="rail__profile">
        <p className="rail__profile-label">Profil offline</p>
        <p className="rail__profile-name" title={username}>
          {username}
        </p>
        <p className={`rail__runtime${ready ? " is-ready" : ""}`}>
          <span className={`dot${loading ? "" : ready ? " dot--on" : " dot--off"}`} aria-hidden="true" />
          {loading ? "Memeriksa runtime…" : `${available}/${effectiveTotal} runtime siap`}
        </p>
      </div>
    </aside>
  );
}
