import React, { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowDownToLine,
  ArrowDown,
  ArrowUp,
  Settings,
  Layers,
  Pause,
  Play,
  CheckCircle,
  AlertCircle,
  Plus,
  FolderOpen,
  Trash2,
  X,
  File,
  Magnet,
  HardDrive,
  Activity,
} from "lucide-react";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/latin-600.css";
import "./style.css";
type Entry = { name: string; size: number; done: number };
type Job = {
  id: string;
  name: string;
  files: Entry[];
  selected: number[];
  dir: string;
  status: string;
  error: string;
  down: number;
  up: number;
  peers: number;
  seen: number;
  checking: boolean;
};
type Net = {
  profile: "low" | "balanced" | "high";
  lan: boolean;
  listen: boolean;
  utp: boolean;
  upnp: boolean;
  port: number;
};
type Config = {
  net: Net;
  dir: string;
  max: number;
  down: number;
  up: number;
  tray: boolean;
  notify: boolean;
  start: boolean;
};
type Report = {
  at: number;
  host: string;
  status: string;
  seeds: number | null;
  leechers: number | null;
  returned: number;
};
type Peer = { label: string; at: number; status: string; retry: number | null };
type Network = {
  peers: Record<string, Peer>;
  failures: Peer[];
  counts: Record<string, number> | null;
  trackers: Record<string, Report>;
  errors: Report[];
};
function phase(j: Job, h?: Health) {
  if (j.status !== "Activa") return j.status;
  if (j.checking) return "Verificando archivos";
  if (h?.phase) return h.phase;
  if (j.down) return "Descargando";
  return j.peers ? "Esperando datos" : "Buscando pares";
}
function diagnostics(n?: Network) {
  const rows = Object.values(n?.trackers ?? {}).sort(
    (a, b) =>
      Number(b.status === "Respondió") - Number(a.status === "Respondió"),
  );
  const counts = rows.flatMap((r) => (r.seeds === null ? [] : [r.seeds]));
  return { rows, seeds: counts.length ? Math.max(...counts) : "—" };
}
function PeerPanel({ n, active }: { n?: Network; active: boolean }) {
  const c = n?.counts;
  const peers = Object.values(n?.peers ?? {}).sort((a, b) => b.at - a.at);
  const date = (s: number) => new Date(s * 1000).toLocaleTimeString();
  const row = (p: Peer, i: number) => (
    <div key={i}>
      <b>
        {p.label} · {p.status}
      </b>
      <small>
        {date(p.at)}
        {p.retry ? " · Reintento previsto " + date(p.retry) : ""}
      </small>
    </div>
  );
  const pending = peers.filter(
    (p) => p.retry && p.retry * 1000 > Date.now(),
  ).length;
  return (
    <>
      {active && (
        <div className="peergrid">
          {[
            ["TCP", c?.live_tcp],
            ["µTP", c?.live_utp],
            ["Semillas conectadas", c?.live_seeders],
            ["Conectando", c?.connecting],
            ["Desconectados", c?.dead],
            ["En reintento", pending],
          ].map(([k, v]) => (
            <div key={k}>
              <span>{v ?? 0}</span>
              {k}
            </div>
          ))}
        </div>
      )}
      <details>
        <summary>Último estado por par · {peers.length}</summary>
        <div className="reports">
          {peers.length ? peers.map(row) : "Sin eventos de pares"}
        </div>
      </details>
      <details>
        <summary>
          Fallos de conexión y negociación · {n?.failures.length ?? 0}
        </summary>
        <div className="reports">
          {n?.failures.length ? n.failures.map(row) : "Sin errores registrados"}
        </div>
      </details>
    </>
  );
}
function NetworkSettings({
  value,
  change,
  actual,
}: {
  value: Net;
  change: (v: Net) => void;
  actual: Snapshot["actual"];
}) {
  const [result, setResult] = useState<string[]>([]),
    [testing, setTesting] = useState(false);
  const pending = (Object.keys(value) as (keyof Net)[]).some(
    (k) => value[k] !== actual.requested[k],
  );
  return (
    <div className="netprefs">
      <strong>Conectividad</strong>
      <label>
        Perfil
        <select
          value={value.profile}
          onChange={(e) =>
            change({ ...value, profile: e.target.value as Net["profile"] })
          }
        >
          <option value="low">Ahorro · 2 descargas</option>
          <option value="balanced">Equilibrado · 3 descargas</option>
          <option value="high">Alto · 5 descargas</option>
        </select>
      </label>
      <small>
        {
          {
            low: "64 por descarga · 150 globales · 5 intentos/s",
            balanced: "128 por descarga · 400 globales · 10 intentos/s",
            high: "256 por descarga · 800 globales · 20 intentos/s",
          }[value.profile]
        }
      </small>
      <label>
        <input
          type="checkbox"
          checked={value.lan}
          onChange={(e) => change({ ...value, lan: e.target.checked })}
        />
        Buscar pares en la red local
      </label>
      <span>
        {actual.port
          ? "TCP" + (actual.utp ? " y µTP" : "") + " · Puerto " + actual.port
          : "Solo TCP saliente"}
      </span>
      {actual.warning && <p>{actual.warning}</p>}
      <label>
        <input
          type="checkbox"
          checked={value.listen}
          onChange={(e) =>
            change({
              ...value,
              listen: e.target.checked,
              utp: e.target.checked,
              upnp: false,
            })
          }
        />
        Aceptar conexiones entrantes
      </label>
      {value.listen && (
        <>
          <label>
            Puerto (0 automático)
            <input
              type="number"
              min={0}
              max={65535}
              value={value.port}
              onChange={(e) =>
                change({ ...value, port: Number(e.target.value) })
              }
            />
          </label>
          <label>
            <input
              type="checkbox"
              checked={value.utp}
              onChange={(e) => change({ ...value, utp: e.target.checked })}
            />
            Usar µTP además de TCP
          </label>
          <label>
            <input
              type="checkbox"
              checked={value.upnp}
              onChange={(e) => change({ ...value, upnp: e.target.checked })}
            />
            Apertura automática de puertos (PCP, NAT-PMP o UPnP)
          </label>
        </>
      )}
      {pending && (
        <small>
          Tras guardar, elige Salir en la bandeja y abre TorrentFlow para
          aplicar los cambios de red.
        </small>
      )}
      <button
        disabled={testing}
        onClick={async () => {
          setTesting(true);
          try {
            setResult(await invoke<string[]>("run_network_diagnostics"));
          } catch (e) {
            setResult([String(e)]);
          } finally {
            setTesting(false);
          }
        }}
      >
        {testing ? "Comprobando…" : "Probar conectividad actual"}
      </button>
      <small>
        Prueba la escucha local y la salida a www.debian.org:443. El acceso
        desde Internet requiere una comprobación externa.
      </small>
      <div aria-live="polite">
        {result.map((r) => (
          <div key={r}>{r}</div>
        ))}
      </div>
    </div>
  );
}
function NetworkPanel({
  job,
  network,
  h,
}: {
  job: Job;
  network?: Network;
  h?: Health;
}) {
  const { rows, seeds } = diagnostics(network);
  const time = (r: Report) => new Date(r.at * 1000).toLocaleTimeString();
  return (
    <section className="network">
      <strong>{phase(job, h)}</strong>
      <div>
        Conectados · {job.status === "Activa" ? job.peers : 0} · {job.seen ?? 0}{" "}
        pares detectados · {seeds} semillas anunciadas
      </div>
      <small>
        Se muestra el mayor conteo comunicado por un tracker. Un guion indica
        que falta el dato.
      </small>
      <details open>
        <summary>
          Trackers · {rows.filter((r) => r.status === "Respondió").length} de{" "}
          {rows.length} respondieron
        </summary>
        <div className="reports">
          {!rows.length && "Sin consultas registradas en esta sesión."}
          {rows.map((r) => (
            <div key={r.host}>
              <b>{r.host}</b>
              <small>
                {time(r)} · {r.status}
              </small>
              {r.status === "Respondió" && (
                <small>
                  {r.seeds ?? "—"} semillas · {r.leechers ?? "—"} descargando ·{" "}
                  {r.returned} direcciones recibidas
                </small>
              )}
            </div>
          ))}
        </div>
      </details>
      <details>
        <summary>Errores de trackers · {network?.errors.length ?? 0}</summary>
        <div className="reports">
          {network?.errors.map((r, i) => (
            <div key={i}>
              {time(r)} · {r.host} · {r.status}
            </div>
          ))}
        </div>
      </details>
    </section>
  );
}
type Snapshot = {
  mapping: string[];
  actual: {
    requested: Net;
    port: number | null;
    utp: boolean;
    warning: string;
  };
  health?: Record<string, Health>;
  dht6: number | null;
  dht: number | null;
  jobs: Job[];
  config: Config;
  free: number;
};
const size = (v: number) => {
  let i = 0;
  while (v >= 1024 && i < 4) {
    v /= 1024;
    i++;
  }
  return +v.toFixed(1) + " " + ["B", "KB", "MB", "GB", "TB"][i];
};
const labels = ["Todas", "Activas", "Pausadas", "Completadas", "Errores"];
const icons = [Layers, Activity, Pause, CheckCircle, AlertCircle];
function App() {
  const [data, set] = useState<Snapshot>(),
    [filter, F] = useState(0),
    [modal, M] = useState(""),
    [err, E] = useState(""),
    [mag, G] = useState(""),
    [busy, B] = useState(false),
    [drag, D] = useState(false);
  const [preview, P] = useState<Job>(),
    [cfg, C] = useState<Config>(),
    [free, S] = useState(0);
  const run = async (fn: () => Promise<unknown>) => {
    E("");
    try {
      await fn();
    } catch (e) {
      E(String(e));
    }
  };
  const inspect = (source: string) =>
    run(async () => {
      M("add");
      P(undefined);
      B(true);
      try {
        const j = await invoke<Job>("inspect", { source });
        S(await invoke<number>("space", { dir: j.dir }));
        P(j);
      } finally {
        B(false);
      }
    });
  useEffect(() => {
    run(async () => set(await invoke<Snapshot>("snapshot")));
    const a = listen<Snapshot>("stats", (e) => set(e.payload)),
      b = getCurrentWindow().onDragDropEvent(({ payload: p }) => {
        D(p.type === "enter" || p.type === "over");
        if (p.type === "drop" && !document.querySelector("dialog[open]"))
          inspect(p.paths[0]);
      });
    return () => {
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);
  const jobs = data?.jobs || [],
    list = (i: number) =>
      jobs.filter(
        (j) =>
          !i ||
          i ===
            ["", "Activa", "Pausada", "Completada", "Error"].indexOf(
              j.status,
            ) ||
          (i === 1 && j.status === "En cola"),
      );
  const action = (j: Job, op: string) =>
    run(async () => {
      await invoke("action", { id: j.id, op });
      M("");
    });
  const add = () => {
    E("");
    G("");
    P(undefined);
    M("add");
  };
  const pick = () =>
    run(async () => {
      const path = await open({
        filters: [{ name: "Torrent", extensions: ["torrent"] }],
      });
      if (path) await inspect(path);
    });
  const folder = (dir: string, change: (dir: string) => void) => (
    <button
      className="path"
      onClick={() =>
        run(async () => {
          const d = await open({ directory: true });
          if (d) {
            S(await invoke<number>("space", { dir: d }));
            change(d);
          }
        })
      }
    >
      <FolderOpen />
      {dir}
    </button>
  );
  const p = preview,
    selected = p?.selected || [],
    total = (files: Entry[]) => files.reduce((s, f) => s + f.size, 0),
    sum = p ? total(p.files.filter((_, i) => selected.includes(i))) : 0;
  const current = jobs.find((j) => j.id === modal.split(":")[1]);
  const group = (prefix: string, indices: number[]) => (
    <label key={prefix}>
      <input
        type="checkbox"
        checked={indices.every((i) => selected.includes(i))}
        onChange={(e) =>
          P({
            ...p!,
            selected: e.target.checked
              ? [...new Set([...selected, ...indices])]
              : selected.filter((i) => !indices.includes(i)),
          })
        }
      />
      {prefix}
      <small>{size(total(indices.map((i) => p!.files[i])))}</small>
    </label>
  );
  const tree = (prefix = ""): React.ReactNode => {
    const dirs = new Map<string, number[]>();
    const rows = p!.files.map((f, i) => {
      if (!f.name.startsWith(prefix)) return null;
      const name = f.name.slice(prefix.length),
        k = name.indexOf("/");
      if (k < 0) return group(name, [i]);
      const path = prefix + name.slice(0, k + 1);
      if (!dirs.has(path)) dirs.set(path, []);
      dirs.get(path)!.push(i);
      return null;
    });
    return (
      <>
        {[...dirs].map(([path, ids]) => (
          <div key={path}>
            {group(path.slice(prefix.length), ids)}
            <section>{tree(path)}</section>
          </div>
        ))}
        {rows}
      </>
    );
  };
  return (
    <>
      <aside>
        <h2>
          <ArrowDownToLine />
          Torrent<span>Flow</span>
        </h2>
        <small> BIBLIOTECA </small>
        {labels.map((l, i) => {
          const Icon = icons[i];
          return (
            <button
              key={l}
              className={filter === i ? "active" : ""}
              onClick={() => F(i)}
            >
              <Icon />
              {l}
              <small>{list(i).length}</small>
            </button>
          );
        })}
        <button
          className="mt-auto"
          disabled={!data}
          onClick={() => {
            C(data!.config);
            M("settings");
          }}
        >
          <Settings />
          Configuración
        </button>
      </aside>
      <main>
        <header>
          <h1>{filter ? labels[filter] : "Mis descargas"}</h1>
          <button className="primary" onClick={add}>
            <Plus />
            Añadir torrent
          </button>
        </header>
        <div className="metrics">
          {(["down", "up"] as const).map((k) => (
            <div key={k}>
              {k === "down" ? <ArrowDown /> : <ArrowUp color="#99acff" />}
              {size(jobs.reduce((s, j) => s + j[k], 0))}/s
            </div>
          ))}
          <div>
            <Activity />
            {list(1).length} {list(1).length === 1 ? "activa" : "activas"} o en
            cola
          </div>
        </div>
        {!modal && err && <p>{err}</p>}
        {!list(filter).length && (
          <div className="empty">
            <ArrowDownToLine />
            <h2>
              {filter
                ? "Sin descargas en esta vista"
                : "Arrastra tu archivo .torrent aquí"}
            </h2>
            <small>
              También puedes elegir un archivo o pegar un enlace magnet.
            </small>
            <div className="flex gap-3">
              <button onClick={pick}>
                <File />
                Elegir archivo
              </button>
              <button onClick={add}>
                <Magnet />
                Pegar magnet
              </button>
            </div>
          </div>
        )}
        {list(filter).map((j) => {
          const h = data?.health?.[j.id],
            fs = j.selected.map((i) => j.files[i]),
            n = total(fs),
            done = fs.reduce((s, f) => s + f.done, 0),
            pct = n ? (100 * done) / n : 0;
          return (
            <article key={j.id}>
              <header>
                <button className="title" onClick={() => M("info:" + j.id)}>
                  <File />
                  <b>{j.name}</b>
                </button>
                <span>{pct.toFixed(1)}%</span>
              </header>
              <progress value={pct} max="100" aria-label={j.name} />
              {j.status === "Activa" && !j.checking && h?.warning && (
                <button className="stall" onClick={() => M("info:" + j.id)}>
                  {h.warning} · Ver diagnóstico
                </button>
              )}
              <header>
                <small>
                  {phase(j, h)} · {size(done)} / {size(n)}{" "}
                  {j.status === "Activa" &&
                    " · ↓ " +
                      size(j.down) +
                      "/s ↑ " +
                      size(j.up) +
                      "/s · " +
                      j.peers +
                      " conectados · " +
                      (h?.useful ?? 0) +
                      " útiles · " +
                      (h?.announced ?? "—") +
                      " semillas anunciadas · " +
                      eta(h?.eta)}
                </small>
                <button
                  title="Detalles de transferencia"
                  onClick={() => M("info:" + j.id)}
                >
                  <Activity />
                </button>
                {j.status !== "Completada" && (
                  <button
                    title={
                      ["Activa", "En cola"].includes(j.status)
                        ? "Pausar"
                        : "Reanudar o reintentar"
                    }
                    onClick={() => action(j, "toggle")}
                  >
                    {["Activa", "En cola"].includes(j.status) ? (
                      <Pause />
                    ) : (
                      <Play />
                    )}
                  </button>
                )}
                <button title="Abrir carpeta" onClick={() => action(j, "open")}>
                  <FolderOpen />
                </button>
                <button title="Quitar" onClick={() => M("remove:" + j.id)}>
                  <Trash2 />
                </button>
              </header>
              {j.error && <p>{j.error}</p>}
            </article>
          );
        })}
        <footer>
          <span>● {data ? "Motor listo" : "Iniciando…"}</span>
          {data && (
            <small title="Nodos de la tabla de enrutamiento global">
              DHT ·{" "}
              {data.dht === null
                ? "Desactivada"
                : data.dht
                  ? data.dht + " IPv4 · " + (data.dht6 ?? 0) + " IPv6"
                  : "Buscando nodos"}
            </small>
          )}
          <HardDrive />
          {size(data?.free || 0)} disponibles
        </footer>
      </main>
      {modal && (
        <dialog
          ref={(el) => {
            if (el && !el.open) el.showModal();
          }}
          onCancel={(e) => {
            e.preventDefault();
            if (!busy) M("");
          }}
        >
          <header>
            <h2>
              {modal === "settings"
                ? "Configuración"
                : modal === "add"
                  ? "Añadir torrent"
                  : current?.name}
            </h2>
            <button
              title="Cerrar"
              disabled={busy}
              onClick={() => {
                M("");
                E("");
              }}
            >
              <X />
            </button>
          </header>
          {modal === "add" &&
            (busy ? (
              "Obteniendo metadatos…"
            ) : p ? (
              <>
                <b>{p.name}</b>
                {folder(p.dir, (dir) => P({ ...p, dir }))}
                <div className="files">
                  {group(
                    "Seleccionar todo",
                    p.files.map((_, i) => i),
                  )}
                  {tree()}
                </div>
                <small>
                  {size(sum)} seleccionados de {size(total(p.files))} ·{" "}
                  {size(free)} libres
                </small>
                {sum > free && <p>Espacio insuficiente</p>}
                <button
                  className="primary"
                  disabled={!selected.length || sum > free}
                  onClick={() =>
                    run(async () => {
                      await invoke("add", { id: p.id, dir: p.dir, selected });
                      F(0);
                      M("");
                    })
                  }
                >
                  Descargar
                </button>
              </>
            ) : (
              <>
                <button onClick={pick}>
                  <File />
                  Abrir archivo .torrent
                </button>
                <input
                  placeholder="magnet:?xt=urn:btih:…"
                  value={mag}
                  onChange={(e) => G(e.target.value)}
                />
                <button
                  className="primary"
                  disabled={!mag.trim()}
                  onClick={() => inspect(mag.trim())}
                >
                  Ver contenido
                </button>
              </>
            ))}
          {modal === "settings" && cfg && (
            <>
              {data && (
                <NetworkSettings
                  value={cfg.net}
                  change={(net) =>
                    C({
                      ...cfg,
                      net,
                      max:
                        net.profile === cfg.net.profile
                          ? cfg.max
                          : { low: 2, balanced: 3, high: 5 }[net.profile],
                    })
                  }
                  actual={data.actual}
                />
              )}
              {data?.mapping?.map((x) => (
                <small key={x}>{x}</small>
              ))}
              Carpeta de descarga{folder(cfg.dir, (dir) => C({ ...cfg, dir }))}
              {(["max", "down", "up"] as const).map((k, i) => (
                <label key={k}>
                  {["Simultáneas", "Bajada en KB/s", "Subida en KB/s"][i]}
                  <input
                    type="number"
                    min={i ? 0 : 1}
                    value={cfg[k]}
                    onChange={(e) => C({ ...cfg, [k]: +e.target.value })}
                  />
                </label>
              ))}
              <small>0 KB/s equivale a velocidad ilimitada.</small>
              {(["tray", "notify", "start"] as const).map((k, i) => (
                <label key={k}>
                  <input
                    type="checkbox"
                    checked={cfg[k]}
                    onChange={(e) => C({ ...cfg, [k]: e.target.checked })}
                  />
                  {
                    [
                      "Continuar en la bandeja al cerrar",
                      "Notificar al completar",
                      "Iniciar con Windows",
                    ][i]
                  }
                </label>
              ))}
              <button
                className="primary"
                onClick={() =>
                  run(async () => {
                    if (
                      !Number.isInteger(cfg.net.port) ||
                      cfg.net.port < 0 ||
                      cfg.net.port > 65535 ||
                      (cfg.net.port > 0 && cfg.net.port < 1024)
                    )
                      throw new Error("Usa 0 o un puerto entre 1024 y 65535");
                    await invoke("save", { config: cfg });
                    M("");
                  })
                }
              >
                Guardar
              </button>
            </>
          )}
          {current &&
            (modal.startsWith("info") ? (
              <Details
                key={current.id}
                j={current}
                h={data?.health?.[current.id]}
              />
            ) : modal.startsWith("remove") ? (
              <>
                <button onClick={() => action(current, "forget")}>
                  Quitar y conservar archivos
                </button>
                <button onClick={() => M("delete:" + current.id)}>
                  Eliminar también los archivos…
                </button>
              </>
            ) : (
              <>
                <p>¿Eliminar definitivamente los archivos descargados?</p>
                <button onClick={() => action(current, "delete")}>
                  Sí, eliminar
                </button>
              </>
            ))}
          {err && <p>{err}</p>}
        </dialog>
      )}
      {drag && <div className="drop">Suelta tu torrent aquí</div>}
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);

type Health = {
  phase: string;
  idle: number;
  received: number;
  verified: number;
  useful: number;
  productive: number;
  pending: number;
  blocked: number;
  eta: number | null;
  warning: string;
  announced: number | null;
};
type Detail = {
  network: Network;
  events: [number, string][] | null;
  live: Array<{
    label: string;
    age: number;
    down: number;
    up: number;
    flow: {
      tcp: boolean;
      ipv6: boolean;
      incoming: boolean;
      seed: boolean;
      choked: boolean;
      interested: boolean;
      wants: boolean;
      useful: boolean | null;
      pending: number;
      requested: number;
      blocks: number;
      received: number;
      sent: number;
      verified: number;
      rejected: number;
    };
  }> | null;
};
type PieceMap = { bins: number[]; count: number[]; stride: number };
type Sample = [number, number, number];
function eta(s?: number | null) {
  return s == null
    ? "Calculando…"
    : s < 60
      ? s + " s"
      : s < 3600
        ? Math.ceil(s / 60) + " min"
        : Math.floor(s / 3600) + " h " + Math.floor((s % 3600) / 60) + " min";
}
function Graph({ rows }: { rows: Sample[] }) {
  const max = rows.reduce((n, r) => Math.max(n, r[1], r[2]), 1);
  const points = (index: number) =>
    rows
      .map((r, i) =>
        [
          (i * 600) / Math.max(1, rows.length - 1),
          98 - (95 * r[index]) / max,
        ].join(","),
      )
      .join(" ");
  return (
    <div className="chart">
      <small>
        Velocidad ·{" "}
        {rows.length
          ? new Date(rows[0][0] * 1000).toLocaleTimeString()
          : "Sin muestras"}{" "}
        · Máx. {size(max)}/s
      </small>
      <svg
        viewBox="0 0 600 100"
        role="img"
        aria-label="Velocidades de descarga y subida de la sesión"
        preserveAspectRatio="none"
      >
        {[25, 50, 75, 98].map((y) => (
          <line key={y} x1={0} x2={600} y1={y} y2={y} stroke="#273346" />
        ))}
        {[2, 1].map((i) => (
          <polyline
            key={i}
            points={points(i)}
            fill="none"
            stroke={i === 1 ? "#2dd4bf" : "#a5b4fc"}
            strokeWidth={2}
            vectorEffect="non-scaling-stroke"
          />
        ))}
      </svg>
    </div>
  );
}
function Details({ j, h }: { j: Job; h?: Health }) {
  const [tab, T] = useState("Resumen"),
    [detail, D] = useState<Detail>(),
    [pieces, P] = useState<PieceMap | null>(),
    [history, H] = useState<Sample[]>([]),
    [msg, M] = useState(""),
    [busy, B] = useState(false),
    [filter, F] = useState("Todos"),
    [sort, S] = useState("Velocidad");
  const id = j.id,
    active = j.status === "Activa" && !j.checking;
  useEffect(() => {
    let disposed = false,
      timer: number;
    async function refresh() {
      try {
        if (tab === "Resumen") {
          const r = await invoke<Sample[] | null>("get_transfer_history", {
            id,
          });
          if (!disposed) H(r ?? []);
        } else if (tab === "Piezas") {
          const p = await invoke<PieceMap | null>("get_piece_map", { id });
          if (!disposed) P(p);
        } else if (tab !== "Archivos") {
          const d = await invoke<Detail>("get_peer_details", { id });
          if (!disposed) D(d);
        }
      } catch (e) {
        if (!disposed) M(String(e));
      }
      if (!disposed && tab !== "Archivos")
        timer = window.setTimeout(refresh, 1500);
    }
    refresh();
    return () => {
      disposed = true;
      clearTimeout(timer);
    };
  }, [id, tab]);
  async function request(recover: boolean) {
    B(true);
    try {
      if (recover) {
        await invoke("recover_download", { id });
        M("Revisión solicitada. Consulta el registro para ver las acciones.");
      } else
        M(
          "Diagnóstico guardado en " +
            (await invoke<string>("export_diagnostics", { id })),
        );
    } catch (e) {
      M(String(e));
    } finally {
      B(false);
    }
  }
  const peers = (active ? (detail?.live ?? []) : [])
    .filter(
      (p) =>
        filter === "Todos" ||
        (filter === "Útiles" && p.flow.useful) ||
        (filter === "Activos" && p.down > 0) ||
        (filter === "Entrantes" && p.flow.incoming) ||
        filter === (p.flow.tcp ? "TCP" : "µTP"),
    )
    .sort((a, b) =>
      sort === "Velocidad"
        ? b.down - a.down
        : sort === "Recibido"
          ? b.flow.received - a.flow.received
          : b.age - a.age,
    );
  const states = ["Excluidas", "Pendientes", "En curso", "Verificadas"];
  return (
    <div className="inspector">
      <nav aria-label="Detalles de descarga">
        {["Resumen", "Pares", "Trackers", "Piezas", "Archivos", "Registro"].map(
          (t) => (
            <button key={t} aria-pressed={tab === t} onClick={() => T(t)}>
              {t}
            </button>
          ),
        )}
      </nav>
      <div className="panelbody">
        {tab === "Resumen" && (
          <>
            <header>
              <strong>{phase(j, h)}</strong>
              <small>{active ? eta(h?.eta) : ""}</small>
            </header>
            {active && h?.warning && <div className="stall">{h.warning}</div>}
            <div className="peergrid">
              <div>
                Conectados<span>{active ? j.peers : 0}</span>
              </div>
              <div>
                Con piezas útiles<span>{active ? (h?.useful ?? "—") : 0}</span>
              </div>
              <div>
                Enviando datos<span>{active ? (h?.productive ?? "—") : 0}</span>
              </div>
              <div>
                Semillas anunciadas<span>{h?.announced ?? "—"}</span>
              </div>
              <div>
                Esperando autorización
                <span>{active ? (h?.blocked ?? "—") : 0}</span>
              </div>
              <div>
                Solicitudes pendientes
                <span>{active ? (h?.pending ?? "—") : 0}</span>
              </div>
            </div>
            <small>
              Las semillas anunciadas son el máximo comunicado por un tracker.
              Solo los pares conectados pueden enviar bloques.
            </small>
            <header>
              <strong>↓ {size(j.down)}/s</strong>
              <span style={{ color: "#a5b4fc" }}>↑ {size(j.up)}/s</span>
              <small>
                Verificado ·{" "}
                {size(j.selected.reduce((s, i) => s + j.files[i].done, 0))}
              </small>
            </header>
            <Graph rows={history} />
          </>
        )}
        {tab === "Pares" && (
          <>
            <header>
              <select
                aria-label="Filtrar pares"
                value={filter}
                onChange={(e) => F(e.target.value)}
              >
                {["Todos", "Útiles", "Activos", "Entrantes", "TCP", "µTP"].map(
                  (x) => (
                    <option key={x}>{x}</option>
                  ),
                )}
              </select>
              <small>
                {peers.length} {peers.length === 1 ? "par" : "pares"}
              </small>
              <select
                aria-label="Ordenar pares"
                value={sort}
                onChange={(e) => S(e.target.value)}
              >
                {["Velocidad", "Recibido", "Inactividad"].map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </select>
            </header>
            <div className="peertable">
              <table>
                <thead>
                  <tr>
                    {[
                      "Par",
                      "Conexión",
                      "Piezas",
                      "Acceso",
                      "Peticiones",
                      "↓ / ↑",
                      "Sin datos",
                    ].map((x) => (
                      <th key={x}>{x}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {peers.map(({ label, flow: f, age, down, up }) => (
                    <tr key={label}>
                      <td>{label}</td>
                      <td>
                        {f.incoming ? "↙" : "↗"} {f.tcp ? "TCP" : "µTP"} v
                        {f.ipv6 ? 6 : 4}
                      </td>
                      <td>
                        {f.seed
                          ? "Semilla"
                          : f.useful == null
                            ? "—"
                            : f.useful
                              ? "Útiles"
                              : "Sin útiles"}
                      </td>
                      <td>
                        {f.choked ? "Espera" : "Abierto"}
                        <br />
                        {f.interested ? "Interés local" : ""}
                      </td>
                      <td title="Pendientes / enviadas">
                        {f.pending} / {f.requested}
                        <br />
                        {f.blocks} bloques
                      </td>
                      <td>
                        {size(down)}/s · {size(up)}/s
                        <br />
                        {size(f.received)} recibidos
                      </td>
                      <td>
                        {age} s{f.rejected > 0 && <p>{f.rejected} fallos</p>}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {!peers.length && <small>Sin pares para este filtro.</small>}
            </div>
            <PeerPanel n={detail?.network} active={active} />
          </>
        )}
        {tab === "Trackers" && (
          <NetworkPanel h={h} job={j} network={detail?.network} />
        )}
        {tab === "Piezas" &&
          (pieces?.bins.length ? (
            <>
              <div className="legend">
                {states.map((s, i) => (
                  <small key={s}>
                    <i data-state={i} />
                    {s} · {pieces.count[i]}
                  </small>
                ))}
              </div>
              <div className="tiles">
                {pieces.bins.map((x, i) => (
                  <i
                    key={i}
                    data-state={x}
                    title={
                      states[x] + " · desde la pieza " + (i * pieces.stride + 1)
                    }
                  />
                ))}
              </div>
              <small>
                Última muestra · hasta {pieces.stride} piezas por celda. Se
                destacan las piezas en curso y después las pendientes.
              </small>
            </>
          ) : (
            <small>Sin mapa de piezas en esta sesión.</small>
          ))}
        {tab === "Archivos" &&
          j.selected.map((i) => {
            const f = j.files[i];
            return (
              <div key={i}>
                {f.name}
                <br />
                <small>
                  {size(f.done)} de {size(f.size)}
                </small>
                <progress
                  aria-label={f.name}
                  max={f.size || 1}
                  value={f.done}
                />
              </div>
            );
          })}
        {tab === "Registro" &&
          (detail?.events?.length ? (
            detail.events.map(([t, msg], i) => (
              <div key={i}>
                <small>{new Date(t * 1000).toLocaleTimeString()} · </small>
                {msg}
              </div>
            ))
          ) : (
            <small>Sin eventos de esta sesión.</small>
          ))}
      </div>
      {msg && <small role="status">{msg}</small>}
      <header>
        <button disabled={!h || busy} onClick={() => request(false)}>
          Exportar diagnóstico anónimo
        </button>
        {active && (
          <button
            className="primary"
            disabled={busy}
            onClick={() => request(true)}
          >
            Reintentar conexión
          </button>
        )}
      </header>
    </div>
  );
}
