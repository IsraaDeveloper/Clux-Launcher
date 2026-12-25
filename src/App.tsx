import { useCallback, useEffect, useRef, useState } from "react";
import type { UnlistenFn } from "@tauri-apps/api/event";

import { DownloadDrawer } from "./components/DownloadDrawer";
import { Rail } from "./components/Rail";
import { TitleBar } from "./components/TitleBar";
import {
  cancelInstall,
  createInstance,
  deleteInstance,
  fetchVersions,
  getAppInfo,
  getInstanceLogs,
  getRuntimeStatus,
  getSettings,
  inTauri,
  installVersion,
  launchInstance,
  listInstances,
  onEvent,
  openInstanceFolder,
  stopInstance,
  updateInstance,
} from "./lib/ipc";
import type {
  AppInfo,
  CatalogResponse,
  DownloadTask,
  GameExitEvent,
  GameLogEvent,
  GameStartedEvent,
  InstallFinishedEvent,
  InstallProgressEvent,
  InstallStageEvent,
  InstanceLogs,
  InstanceSettingsInput,
  InstanceView,
  LauncherConfig,
  PageId,
  RuntimeInfo,
} from "./lib/types";
import { AboutPage } from "./pages/AboutPage";
import { HomePage } from "./pages/HomePage";
import { InstancePage } from "./pages/InstancePage";
import { Onboarding } from "./pages/Onboarding";
import { SettingsPage } from "./pages/SettingsPage";
import { VersionsPage } from "./pages/VersionsPage";

const USERNAME_KEY = "clux.offline.username";
const PAGES: PageId[] = ["home", "versions", "instance", "settings", "about"];
const CANCELLED_MSG = "dihentikan oleh pengguna";
const LIVE_LOG_LIMIT = 600;

interface Route {
  page: PageId;
  instanceId: string | null;
}

function readRouteFromHash(): Route {
  const raw = window.location.hash.replace(/^#\/?/, "");
  const [first, second] = raw.split("/");
  const page = PAGES.includes(first as PageId) ? (first as PageId) : "home";
  if (page === "instance") {
    if (!second) return { page: "home", instanceId: null };
    try {
      return { page, instanceId: decodeURIComponent(second) };
    } catch {
      return { page, instanceId: second };
    }
  }
  return { page, instanceId: null };
}

function hashFor(route: Route): string {
  if (route.page === "instance" && route.instanceId) {
    return `#/instance/${encodeURIComponent(route.instanceId)}`;
  }
  return `#/${route.page}`;
}

function readUsername(): string | null {
  try {
    const value = window.localStorage.getItem(USERNAME_KEY);
    return value && value.trim() ? value : null;
  } catch {
    return null;
  }
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function omitKey<T>(record: Record<string, T>, key: string): Record<string, T> {
  if (!(key in record)) return record;
  const next = { ...record };
  delete next[key];
  return next;
}

function upsertTask(
  tasks: DownloadTask[],
  versionId: string,
  patch: Partial<DownloadTask> & Pick<DownloadTask, "operation">,
): DownloadTask[] {
  const index = tasks.findIndex((task) => task.versionId === versionId);
  const base: DownloadTask =
    index >= 0
      ? tasks[index]
      : {
          versionId,
          operation: patch.operation,
          stage: null,
          progress: null,
          status: "running",
          error: null,
          cancelling: false,
        };
  const next: DownloadTask = { ...base, ...patch };
  if (index >= 0) {
    const copy = tasks.slice();
    copy[index] = next;
    return copy;
  }
  return [...tasks, next];
}

export default function App() {
  const [route, setRoute] = useState<Route>(readRouteFromHash);
  const [username, setUsername] = useState<string | null>(readUsername);
  const [runtimes, setRuntimes] = useState<RuntimeInfo[]>([]);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [loading, setLoading] = useState(true);

  const [settings, setSettings] = useState<LauncherConfig | null>(null);
  const [catalog, setCatalog] = useState<CatalogResponse | null>(null);
  const [catalogLoading, setCatalogLoading] = useState<boolean>(() => inTauri());
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [instances, setInstances] = useState<InstanceView[]>([]);
  const [loadingInstances, setLoadingInstances] = useState<boolean>(() => inTauri());

  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [pendingLaunch, setPendingLaunch] = useState<Record<string, boolean>>({});
  const [liveLogs, setLiveLogs] = useState<Record<string, string[]>>({});
  const [logsById, setLogsById] = useState<Record<string, InstanceLogs>>({});
  const [exits, setExits] = useState<Record<string, GameExitEvent>>({});

  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
    if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 7000);
  }, []);

  useEffect(
    () => () => {
      if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
    },
    [],
  );

  const refreshRuntimes = useCallback(async () => {
    const [runtimeList, info] = await Promise.all([getRuntimeStatus(), getAppInfo()]);
    setRuntimes(runtimeList);
    setAppInfo(info);
    setLoading(false);
  }, []);

  const refreshInstances = useCallback(async () => {
    if (!inTauri()) return;
    try {
      const list = await listInstances();
      setInstances(list);
    } catch (error) {
      console.error("list_instances failed", error);
    } finally {
      setLoadingInstances(false);
    }
  }, []);

  const refreshCatalog = useCallback(async (refresh = false, quiet = false) => {
    if (!inTauri()) return;
    if (!quiet) {
      setCatalogLoading(true);
      setCatalogError(null);
    }
    try {
      const data = await fetchVersions(refresh);
      setCatalog(data);
      setCatalogError(null);
    } catch (error) {
      if (!quiet) setCatalogError(errorText(error));
    } finally {
      if (!quiet) setCatalogLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshRuntimes();
    if (!inTauri()) return;
    void refreshInstances();
    void refreshCatalog(false);
    void (async () => {
      try {
        setSettings(await getSettings());
      } catch (error) {
        console.error("get_settings failed", error);
      }
    })();
  }, [refreshRuntimes, refreshInstances, refreshCatalog]);

  useEffect(() => {
    const desired = hashFor(route);
    if (window.location.hash !== desired) {
      window.location.hash = desired;
    }
  }, [route]);

  useEffect(() => {
    const onHashChange = () => setRoute(readRouteFromHash());
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  const navigate = useCallback((page: PageId, instanceId: string | null = null) => {
    setRoute({ page, instanceId });
    window.requestAnimationFrame(() => document.getElementById("stage")?.scrollTo({ top: 0 }));
  }, []);

  const openInstance = useCallback(
    (instanceId: string) => {
      navigate("instance", instanceId);
    },
    [navigate],
  );

  // ---- Backend events -----------------------------------------------------

  useEffect(() => {
    if (!inTauri()) return;
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];

    const add = async <T,>(name: string, handler: (payload: T) => void) => {
      try {
        const un = await onEvent<T>(name, handler);
        if (!un) return;
        if (disposed) un();
        else unlisteners.push(un);
      } catch (error) {
        console.error(`listen ${name} failed`, error);
      }
    };

    void (async () => {
      await add<InstallStageEvent>("install-stage", (payload) => {
        setTasks((prev) =>
          upsertTask(prev, payload.versionId, {
            operation: payload.operation,
            stage: payload.stage,
            status: "running",
            error: null,
            cancelling: false,
          }),
        );
      });

      await add<InstallProgressEvent>("install-progress", (payload) => {
        setTasks((prev) => {
          const existing = prev.find((task) => task.versionId === payload.versionId);
          return upsertTask(prev, payload.versionId, {
            operation: payload.operation,
            stage: existing?.stage ?? null,
            progress: payload,
            status: "running",
          });
        });
      });

      await add<InstallFinishedEvent>("install-finished", (payload) => {
        const cancelled = !payload.ok && payload.error === CANCELLED_MSG;
        setTasks((prev) =>
          upsertTask(prev, payload.versionId, {
            operation: payload.operation,
            status: payload.ok ? "ok" : cancelled ? "cancelled" : "error",
            error: payload.ok || cancelled ? null : (payload.error ?? "Unduhan gagal."),
            cancelling: false,
          }),
        );
        if (payload.ok) {
          window.setTimeout(() => {
            setTasks((prev) =>
              prev.filter(
                (task) =>
                  !(task.versionId === payload.versionId && task.operation === payload.operation && task.status === "ok"),
              ),
            );
          }, 5000);
        } else if (!cancelled) {
          showToast(payload.error ?? `Gagal menyiapkan ${payload.versionId}.`);
        }
        void refreshInstances();
        void refreshCatalog(false, true);
      });

      await add<GameStartedEvent>("game-started", (payload) => {
        setPendingLaunch((prev) => omitKey(prev, payload.instanceId));
        setExits((prev) => omitKey(prev, payload.instanceId));
        setInstances((prev) =>
          prev.map((instance) => (instance.id === payload.instanceId ? { ...instance, running: true } : instance)),
        );
        void refreshInstances();
      });

      await add<GameLogEvent>("game-log", (payload) => {
        setLiveLogs((prev) => {
          const current = prev[payload.instanceId] ?? [];
          const next =
            current.length >= LIVE_LOG_LIMIT
              ? [...current.slice(current.length - LIVE_LOG_LIMIT + 1), payload.line]
              : [...current, payload.line];
          return { ...prev, [payload.instanceId]: next };
        });
      });

      await add<GameExitEvent>("game-exit", (payload) => {
        setExits((prev) => ({ ...prev, [payload.instanceId]: payload }));
        setPendingLaunch((prev) => omitKey(prev, payload.instanceId));
        setTasks((prev) =>
          prev.filter(
            (task) => !(task.versionId === payload.versionId && task.operation === "launch" && task.status === "ok"),
          ),
        );
        setInstances((prev) =>
          prev.map((instance) => (instance.id === payload.instanceId ? { ...instance, running: false } : instance)),
        );
        void refreshInstances();
        void getInstanceLogs(payload.instanceId)
          .then((logs) => setLogsById((prev) => ({ ...prev, [payload.instanceId]: logs })))
          .catch(() => undefined);
      });

      await add<null>("instances-changed", () => {
        void refreshInstances();
      });
    })();

    return () => {
      disposed = true;
      unlisteners.forEach((un) => un());
    };
  }, [refreshInstances, refreshCatalog, showToast]);

  // ---- Actions ------------------------------------------------------------

  const handleOnboard = useCallback((name: string) => {
    try {
      window.localStorage.setItem(USERNAME_KEY, name);
    } catch {
      /* storage may be unavailable; the session still works */
    }
    setUsername(name);
    navigate("home");
  }, [navigate]);

  const handleUsernameChange = useCallback((name: string) => {
    try {
      window.localStorage.setItem(USERNAME_KEY, name);
    } catch {
      /* ignore */
    }
    setUsername(name);
  }, []);

  const install = useCallback(
    async (versionId: string) => {
      if (!inTauri()) {
        showToast("Jalankan aplikasi lewat Tauri untuk mengunduh versi.");
        return;
      }
      setTasks((prev) => {
        const existing = prev.find((task) => task.versionId === versionId);
        if (existing && existing.status === "running") return prev;
        return upsertTask(prev, versionId, {
          operation: "install",
          stage: "version",
          progress: null,
          status: "running",
          error: null,
          cancelling: false,
        });
      });
      try {
        await installVersion(versionId);
      } catch (error) {
        const msg = errorText(error);
        setTasks((prev) =>
          prev.map((task) =>
            task.versionId === versionId && task.status === "running"
              ? { ...task, status: "error", error: msg, cancelling: false }
              : task,
          ),
        );
        showToast(msg);
      }
    },
    [showToast],
  );

  const play = useCallback(
    async (instance: InstanceView) => {
      if (!inTauri() || username === null) {
        showToast("Jalankan aplikasi lewat Tauri untuk memainkan Minecraft.");
        return;
      }
      setLiveLogs((prev) => ({ ...prev, [instance.id]: [] }));
      setExits((prev) => omitKey(prev, instance.id));
      setPendingLaunch((prev) => ({ ...prev, [instance.id]: true }));
      setTasks((prev) =>
        upsertTask(prev, instance.versionId, {
          operation: "launch",
          stage: "version",
          progress: null,
          status: "running",
          error: null,
          cancelling: false,
        }),
      );
      try {
        await launchInstance(instance.id, username);
        setInstances((prev) =>
          prev.map((item) => (item.id === instance.id ? { ...item, running: true } : item)),
        );
      } catch (error) {
        const msg = errorText(error);
        setTasks((prev) =>
          prev.map((task) =>
            task.versionId === instance.versionId && task.operation === "launch" && task.status === "running"
              ? {
                  ...task,
                  status: msg === CANCELLED_MSG ? "cancelled" : "error",
                  error: msg === CANCELLED_MSG ? null : msg,
                  cancelling: false,
                }
              : task,
          ),
        );
        if (msg !== CANCELLED_MSG) showToast(msg);
      } finally {
        setPendingLaunch((prev) => omitKey(prev, instance.id));
      }
    },
    [username, showToast],
  );

  const stop = useCallback(
    async (instanceId: string) => {
      try {
        await stopInstance(instanceId);
      } catch (error) {
        showToast(errorText(error));
      }
    },
    [showToast],
  );

  const cancel = useCallback(
    async (versionId: string) => {
      setTasks((prev) =>
        prev.map((task) =>
          task.versionId === versionId && task.status === "running" ? { ...task, cancelling: true } : task,
        ),
      );
      try {
        await cancelInstall(versionId);
      } catch (error) {
        showToast(errorText(error));
      }
    },
    [showToast],
  );

  const dismissTask = useCallback((versionId: string) => {
    setTasks((prev) => prev.filter((task) => !(task.versionId === versionId && task.status !== "running")));
  }, []);

  const createAndOpen = useCallback(
    async (versionId: string) => {
      try {
        const instance = await createInstance(versionId);
        await refreshInstances();
        openInstance(instance.id);
      } catch (error) {
        showToast(errorText(error));
        throw error;
      }
    },
    [openInstance, refreshInstances, showToast],
  );

  const saveInstanceSettings = useCallback(async (instanceId: string, input: InstanceSettingsInput) => {
    const updated = await updateInstance(instanceId, input);
    setInstances((prev) => prev.map((item) => (item.id === updated.id ? updated : item)));
  }, []);

  const removeInstance = useCallback(
    async (instanceId: string) => {
      await deleteInstance(instanceId);
      setInstances((prev) => prev.filter((item) => item.id !== instanceId));
      setExits((prev) => omitKey(prev, instanceId));
      setLiveLogs((prev) => omitKey(prev, instanceId));
      setLogsById((prev) => omitKey(prev, instanceId));
      navigate("home");
    },
    [navigate],
  );

  const openFolder = useCallback(
    async (instanceId: string) => {
      try {
        await openInstanceFolder(instanceId);
      } catch (error) {
        showToast(errorText(error));
      }
    },
    [showToast],
  );

  // When entering an instance page, load its saved logs once.
  const selectedInstance = route.page === "instance" && route.instanceId
    ? (instances.find((item) => item.id === route.instanceId) ?? null)
    : null;
  const selectedInstanceId = selectedInstance?.id ?? null;

  useEffect(() => {
    if (!selectedInstanceId || !inTauri()) return;
    let cancelled = false;
    void getInstanceLogs(selectedInstanceId)
      .then((logs) => {
        if (!cancelled) setLogsById((prev) => ({ ...prev, [selectedInstanceId]: logs }));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [selectedInstanceId]);

  const availableCount = runtimes.filter((runtime) => runtime.available).length;
  const runningCount = instances.filter((instance) => instance.running).length;
  const pageKey = route.page === "instance" ? `instance:${route.instanceId ?? ""}` : route.page;

  return (
    <div className="app">
      <TitleBar />

      {username === null ? (
        <Onboarding onDone={handleOnboard} />
      ) : (
        <div className="app-body">
          <Rail
            page={route.page}
            username={username}
            available={availableCount}
            total={runtimes.length}
            loading={loading}
            runningCount={runningCount}
            onNavigate={(page) => navigate(page)}
          />

          <main className="stage" id="stage">
            <div className="page" key={pageKey}>
              {route.page === "home" ? (
                <HomePage
                  username={username}
                  instances={instances}
                  loadingInstances={loadingInstances}
                  tasks={tasks}
                  pendingLaunch={pendingLaunch}
                  runtimeReady={availableCount}
                  runtimeTotal={runtimes.length}
                  onNavigate={(page) => navigate(page)}
                  onOpenInstance={openInstance}
                  onPlay={(instance) => void play(instance)}
                  onStop={(instanceId) => void stop(instanceId)}
                  onCancelLaunch={(instance) => void cancel(instance.versionId)}
                />
              ) : null}

              {route.page === "versions" ? (
                <VersionsPage
                  catalog={catalog}
                  loading={catalogLoading}
                  error={catalogError}
                  instances={instances}
                  onRefresh={() => void refreshCatalog(true)}
                  onCreate={createAndOpen}
                  onOpenInstance={openInstance}
                />
              ) : null}

              {route.page === "instance" ? (
                selectedInstance ? (
                  <InstancePage
                    instance={selectedInstance}
                    username={username}
                    defaultSettings={settings}
                    task={tasks.find((task) => task.versionId === selectedInstance.versionId)}
                    pending={Boolean(pendingLaunch[selectedInstance.id])}
                    logs={logsById[selectedInstance.id] ?? null}
                    liveLines={liveLogs[selectedInstance.id] ?? []}
                    exit={exits[selectedInstance.id] ?? null}
                    onBack={() => navigate("home")}
                    onPlay={() => void play(selectedInstance)}
                    onStop={() => void stop(selectedInstance.id)}
                    onCancelLaunch={() => void cancel(selectedInstance.versionId)}
                    onInstall={() => void install(selectedInstance.versionId)}
                    onSaveSettings={(input) => saveInstanceSettings(selectedInstance.id, input)}
                    onDelete={() => removeInstance(selectedInstance.id)}
                    onOpenFolder={() => void openFolder(selectedInstance.id)}
                    onNotify={showToast}
                  />
                ) : (
                  <div className="empty empty--page">
                    <p className="empty__title">
                      {loadingInstances ? "Memuat instance…" : "Instance tidak ditemukan"}
                    </p>
                    {loadingInstances ? null : (
                      <>
                        <p className="empty__text">Instance mungkin sudah dihapus atau belum dibuat.</p>
                        <button type="button" className="btn btn--primary" onClick={() => navigate("home")}>
                          Kembali ke Beranda
                        </button>
                      </>
                    )}
                  </div>
                )
              ) : null}

              {route.page === "settings" ? (
                <SettingsPage
                  username={username}
                  runtimes={runtimes}
                  appInfo={appInfo}
                  loading={loading}
                  settings={settings}
                  onUsernameChange={handleUsernameChange}
                  onSettingsSaved={setSettings}
                />
              ) : null}

              {route.page === "about" ? <AboutPage appInfo={appInfo} /> : null}
            </div>
          </main>
        </div>
      )}

      {toast !== null ? (
        <div className="toast" role="alert">
          <span className="toast__text selectable">{toast}</span>
          <button type="button" className="link" onClick={() => setToast(null)}>
            Tutup
          </button>
        </div>
      ) : null}

      <DownloadDrawer tasks={tasks} onCancel={(versionId) => void cancel(versionId)} onDismiss={dismissTask} />
    </div>
  );
}
