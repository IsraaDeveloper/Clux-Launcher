import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { inTauri } from "../lib/ipc";

interface TitleBarProps {
  version: string;
}

export function TitleBar({ version }: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!inTauri()) return;

    const win = getCurrentWindow();
    let disposed = false;
    let unlisten: (() => void) | undefined;

    const sync = async () => {
      try {
        const value = await win.isMaximized();
        if (!disposed) setMaximized(value);
      } catch {
        /* window may be closing */
      }
    };

    void sync();
    void win
      .onResized(() => {
        void sync();
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {
        /* ignore */
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const minimize = () => {
    if (inTauri()) void getCurrentWindow().minimize();
  };

  const toggleMaximize = () => {
    if (inTauri()) void getCurrentWindow().toggleMaximize();
  };

  const close = () => {
    if (inTauri()) void getCurrentWindow().close();
  };

  return (
    <header className="titlebar">
      <div className="titlebar__drag" data-tauri-drag-region onDoubleClick={toggleMaximize}>
        <span className="titlebar__meta" data-tauri-drag-region>
          <b>Clux Launcher</b> &nbsp;·&nbsp; Edisi Windows &nbsp;·&nbsp; v{version}
        </span>
      </div>

      <div className="titlebar__controls">
        <button type="button" className="win-btn" onClick={minimize} aria-label="Perkecil jendela" title="Perkecil">
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M0 5.5h10" fill="none" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button
          type="button"
          className="win-btn"
          onClick={toggleMaximize}
          aria-label={maximized ? "Pulihkan ukuran jendela" : "Perbesar jendela"}
          title={maximized ? "Pulihkan" : "Perbesar"}
        >
          {maximized ? (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <rect x="0.5" y="2.5" width="7" height="7" fill="none" stroke="currentColor" strokeWidth="1" />
              <path d="M2.5 2.5V0.5h7v7h-2" fill="none" stroke="currentColor" strokeWidth="1" />
            </svg>
          ) : (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1" />
            </svg>
          )}
        </button>
        <button type="button" className="win-btn win-btn--close" onClick={close} aria-label="Tutup jendela" title="Tutup">
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M0.5 0.5l9 9M9.5 0.5l-9 9" fill="none" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
      </div>
    </header>
  );
}
