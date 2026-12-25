import { PageHeader } from "../components/PageHeader";
import { formatUnix } from "../lib/format";
import type { DownloadTask, InstanceView, PageId } from "../lib/types";

interface HomePageProps {
  username: string;
  instances: InstanceView[];
  loadingInstances: boolean;
  tasks: DownloadTask[];
  pendingLaunch: Record<string, boolean>;
  runtimeReady: number;
  runtimeTotal: number;
  onNavigate: (page: PageId) => void;
  onOpenInstance: (instanceId: string) => void;
  onPlay: (instance: InstanceView) => void;
  onStop: (instanceId: string) => void;
  onCancelLaunch: (instance: InstanceView) => void;
}

export function HomePage({
  username,
  instances,
  loadingInstances,
  tasks,
  pendingLaunch,
  runtimeReady,
  runtimeTotal,
  onNavigate,
  onOpenInstance,
  onPlay,
  onStop,
  onCancelLaunch,
}: HomePageProps) {
  return (
    <>
      <PageHeader title="Beranda" description="Instance Minecraft di mesin ini." />

      <section className="section" aria-labelledby="home-instances-title">
        <div className="section-head">
          <h2 className="section-title" id="home-instances-title">
            Instance
          </h2>
          <button type="button" className="link section-action" onClick={() => onNavigate("versions")}>
            Pilih versi
          </button>
        </div>

        {loadingInstances ? (
          <p className="section-note">Memuat instance…</p>
        ) : instances.length === 0 ? (
          <div className="empty">
            <p className="empty__title">Belum ada instance</p>
            <p className="empty__text">
              Pilih versi Minecraft dari katalog Mojang untuk membuat instance pertama.
            </p>
            <button type="button" className="btn btn--primary" onClick={() => onNavigate("versions")}>
              Buka daftar versi
            </button>
          </div>
        ) : (
          <ul className="instances">
            {instances.map((instance) => {
              const task = tasks.find((entry) => entry.versionId === instance.versionId && entry.status === "running");
              const preparing = Boolean(pendingLaunch[instance.id]);
              const busy = preparing || Boolean(task);
              const status = instance.running
                ? { label: "Berjalan", tone: "running" }
                : preparing
                  ? { label: "Menyiapkan", tone: "busy" }
                  : task
                    ? { label: task.operation === "launch" ? "Menyiapkan" : "Mengunduh", tone: "busy" }
                    : instance.versionInstalled
                      ? { label: "Siap", tone: "ready" }
                      : { label: "Belum diunduh", tone: "idle" };

              return (
                <li className="instance-row" key={instance.id}>
                  <div className="instance-row__main">
                    <button
                      type="button"
                      className="instance-row__name"
                      onClick={() => onOpenInstance(instance.id)}
                      title={`Buka instance ${instance.id}`}
                    >
                      {instance.versionId}
                    </button>
                    <p className="instance-row__meta">
                      <span className="instance-row__id">{instance.id}</span>
                      <span>Java {instance.javaMajor}</span>
                      <span>{instance.support === "supported" ? "Didukung" : "Versi lama"}</span>
                      <span>Terakhir dimainkan {formatUnix(instance.lastPlayed)}</span>
                    </p>
                  </div>
                  <span className={`state state--${status.tone}`}>
                    <span className="dot" aria-hidden="true" />
                    {status.label}
                  </span>
                  <div className="instance-row__actions">
                    {instance.running ? (
                      <button type="button" className="btn btn--quiet" onClick={() => onStop(instance.id)}>
                        Hentikan
                      </button>
                    ) : preparing ? (
                      <button type="button" className="btn btn--quiet" onClick={() => onCancelLaunch(instance)}>
                        Batalkan
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="btn btn--primary"
                        disabled={busy}
                        onClick={() => onPlay(instance)}
                      >
                        {task ? (task.operation === "launch" ? "Menyiapkan…" : "Mengunduh…") : "Mainkan"}
                      </button>
                    )}
                    <button
                      type="button"
                      className="link"
                      onClick={() => onOpenInstance(instance.id)}
                      aria-label={`Pengaturan instance ${instance.id}`}
                    >
                      Detail
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <p className="home-foot">
        Profil <strong>{username}</strong> (offline) · Runtime {runtimeTotal > 0 ? `${runtimeReady}/${runtimeTotal}` : "—"}{" "}
        siap
      </p>
    </>
  );
}
