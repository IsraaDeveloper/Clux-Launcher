import type { PageId } from "../lib/types";

const NAV: Array<{ id: PageId; label: string }> = [
  { id: "home", label: "Beranda" },
  { id: "versions", label: "Versi" },
  { id: "settings", label: "Pengaturan" },
  { id: "about", label: "Tentang" },
];

interface RailProps {
  page: PageId;
  username: string;
  available: number;
  total: number;
  loading: boolean;
  onNavigate: (page: PageId) => void;
}

export function Rail({ page, username, available, total, loading, onNavigate }: RailProps) {
  const effectiveTotal = total || 4;
  const ready = !loading && total > 0 && available === total;

  return (
    <aside className="rail" aria-label="Bilah samping">
      <button
        type="button"
        className="wordmark"
        onClick={() => onNavigate("home")}
        aria-label="Clux Launcher — kembali ke Beranda"
      >
        <span className="wordmark__name">Clux</span>
      </button>

      <nav className="rail__nav" aria-label="Navigasi utama">
        {NAV.map((item) => (
          <button
            key={item.id}
            type="button"
            className="nav-item"
            aria-current={page === item.id ? "page" : undefined}
            onClick={() => onNavigate(item.id)}
          >
            {item.label}
          </button>
        ))}
      </nav>

      <div className="rail__spacer" />

      <div className="rail__profile">
        <p className="rail__profile-name" title={username}>
          {username}
        </p>
        <p className="rail__status">
          <span className={`dot${loading ? "" : ready ? " dot--on" : " dot--off"}`} aria-hidden="true" />
          {loading ? "Memeriksa runtime" : `${available}/${effectiveTotal} runtime siap`}
        </p>
      </div>
    </aside>
  );
}
