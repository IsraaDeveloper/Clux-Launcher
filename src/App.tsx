import { useCallback, useEffect, useState } from "react";

import { Rail } from "./components/Rail";
import { TitleBar } from "./components/TitleBar";
import { AboutPage } from "./pages/AboutPage";
import { HomePage } from "./pages/HomePage";
import { Onboarding } from "./pages/Onboarding";
import { SettingsPage } from "./pages/SettingsPage";
import { VersionsPage } from "./pages/VersionsPage";
import { getAppInfo, getRuntimeStatus } from "./lib/ipc";
import type { AppInfo, PageId, RuntimeInfo } from "./lib/types";

const USERNAME_KEY = "clux.offline.username";
const PAGES: PageId[] = ["home", "versions", "settings", "about"];

function readPageFromHash(): PageId {
  const hash = window.location.hash.replace(/^#\/?/, "") as PageId;
  return PAGES.includes(hash) ? hash : "home";
}

function readUsername(): string | null {
  try {
    const value = window.localStorage.getItem(USERNAME_KEY);
    return value && value.trim() ? value : null;
  } catch {
    return null;
  }
}

export default function App() {
  const [page, setPage] = useState<PageId>(readPageFromHash);
  const [username, setUsername] = useState<string | null>(readUsername);
  const [runtimes, setRuntimes] = useState<RuntimeInfo[]>([]);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [loading, setLoading] = useState(true);

  const refreshRuntimes = useCallback(async () => {
    const [runtimeList, info] = await Promise.all([getRuntimeStatus(), getAppInfo()]);
    setRuntimes(runtimeList);
    setAppInfo(info);
    setLoading(false);
  }, []);

  useEffect(() => {
    void refreshRuntimes();
  }, [refreshRuntimes]);

  useEffect(() => {
    if (window.location.hash !== `#/${page}`) {
      window.location.hash = `#/${page}`;
    }
  }, [page]);

  useEffect(() => {
    const onHashChange = () => setPage(readPageFromHash());
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  const navigate = useCallback((next: PageId) => {
    setPage(next);
    document.getElementById("stage")?.scrollTo({ top: 0 });
  }, []);

  const handleOnboard = useCallback((name: string) => {
    try {
      window.localStorage.setItem(USERNAME_KEY, name);
    } catch {
      /* storage may be unavailable; the session still works */
    }
    setUsername(name);
    setPage("home");
  }, []);

  const handleUsernameChange = useCallback((name: string) => {
    try {
      window.localStorage.setItem(USERNAME_KEY, name);
    } catch {
      /* ignore */
    }
    setUsername(name);
  }, []);

  const availableCount = runtimes.filter((runtime) => runtime.available).length;
  const version = appInfo?.version ?? "0.1.0";

  return (
    <div className="app">
      <TitleBar version={version} />

      {username === null ? (
        <Onboarding onDone={handleOnboard} version={version} />
      ) : (
        <div className="app-body">
          <Rail
            page={page}
            version={version}
            username={username}
            available={availableCount}
            total={runtimes.length}
            loading={loading}
            onNavigate={navigate}
          />

          <main className="stage" id="stage">
            <div className="page" key={page}>
              {page === "home" ? (
                <HomePage
                  username={username}
                  runtimes={runtimes}
                  available={availableCount}
                  loading={loading}
                  appInfo={appInfo}
                  onNavigate={navigate}
                />
              ) : null}
              {page === "versions" ? <VersionsPage /> : null}
              {page === "settings" ? (
                <SettingsPage
                  username={username}
                  runtimes={runtimes}
                  appInfo={appInfo}
                  loading={loading}
                  onUsernameChange={handleUsernameChange}
                />
              ) : null}
              {page === "about" ? <AboutPage appInfo={appInfo} /> : null}
            </div>
          </main>
        </div>
      )}
    </div>
  );
}
