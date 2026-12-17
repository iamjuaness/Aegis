import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { Alert, Diff, ipc, Schedule, Snapshot } from "../ipc";
import { useT } from "../store";
import { plain } from "./Analyzer";

const W = 560;
const H = 140;

/** Lines over time. Each series is a list of [seconds, bytes]. */
function Chart({ series }: { series: { color: string; pts: [number, number][] }[] }) {
  const all = series.flatMap((s) => s.pts);
  if (all.length === 0) return null;
  const t0 = Math.min(...all.map((p) => p[0]));
  const t1 = Math.max(...all.map((p) => p[0]));
  const max = Math.max(...all.map((p) => p[1]), 1);
  const x = (t: number) => 8 + (t1 === t0 ? (W - 16) / 2 : ((t - t0) / (t1 - t0)) * (W - 16));
  const y = (v: number) => H - 8 - (v / max) * (H - 16);
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: "100%", maxWidth: W, border: "1px solid #8884", borderRadius: 8 }}>
      {series.map((s, i) => (
        <g key={i} stroke={s.color} fill={s.color}>
          <polyline fill="none" strokeWidth={2} points={s.pts.map((p) => `${x(p[0])},${y(p[1])}`).join(" ")} />
          {s.pts.map((p, j) => (
            <circle key={j} cx={x(p[0])} cy={y(p[1])} r={3} />
          ))}
        </g>
      ))}
    </svg>
  );
}

/** Stage 6: history of scans, comparison, trends, alerts and the scheduled cleanup. */
export function Insights() {
  const { t, lang } = useT();
  const s = t.insights;
  const b = (n: number) => fmtBytes(n, lang);
  const day = (secs: number) => new Date(secs * 1000).toLocaleString(lang);
  const [all, setAll] = useState<Snapshot[]>([]);
  const [root, setRoot] = useState("");
  const [alerts, setAlerts] = useState<Alert[]>([]);
  const [from, setFrom] = useState(0);
  const [to, setTo] = useState(0);
  const [diff, setDiff] = useState<Diff | null>(null);
  const [folder, setFolder] = useState<{ path: string; pts: [number, number][] } | null>(null);
  const [sched, setSched] = useState<Schedule | null>(null);
  const [growth, setGrowth] = useState("1024");
  const [free, setFree] = useState("10");
  const [msg, setMsg] = useState("");

  const load = useCallback(() => {
    ipc.snapshots(null).then((l) => {
      setAll(l);
      setRoot((r) => r || l[0]?.root || "");
    }, (e) => setMsg(String(e)));
    ipc.schedule().then(setSched, (e) => setMsg(String(e)));
    ipc.getSetting("alert_growth_mb").then((v) => v && setGrowth(v));
    ipc.getSetting("alert_low_free_pct").then((v) => v && setFree(v));
  }, []);
  useEffect(load, [load]);

  const roots = useMemo(() => [...new Set(all.map((x) => x.root))], [all]);
  const snaps = useMemo(() => all.filter((x) => x.root === root), [all, root]);
  useEffect(() => {
    setDiff(null);
    setFolder(null);
    setTo(snaps[0]?.id ?? 0);
    setFrom(snaps[1]?.id ?? 0);
    if (root) ipc.alerts(root).then(setAlerts, (e) => setMsg(String(e)));
  }, [root, snaps]);

  const oldest = useMemo(() => [...snaps].reverse(), [snaps]);
  const run = async () => {
    setMsg("");
    try {
      setDiff(await ipc.compare(from, to));
    } catch (e) {
      setMsg(String(e));
    }
  };
  const show = (path: string) => ipc.dirHistory(root, path).then((pts) => setFolder({ path, pts }));
  const del = async (id: number) => {
    if (await ask(s.delAsk, { kind: "warning" })) {
      await ipc.deleteSnapshot(id);
      load();
    }
  };
  const saveLimits = async () => {
    await ipc.setSetting("alert_growth_mb", String(Math.max(1, Number(growth) || 1024)));
    await ipc.setSetting("alert_low_free_pct", String(Math.min(100, Math.max(1, Number(free) || 10))));
    setMsg(s.saved);
    if (root) ipc.alerts(root).then(setAlerts);
  };
  const saveSched = async () => {
    if (!sched) return;
    try {
      await ipc.setSchedule(sched.config);
      setMsg(s.saved);
    } catch (e) {
      setMsg(String(e));
    }
  };
  const cfg = sched?.config;
  const setCfg = (p: Partial<NonNullable<typeof cfg>>) => sched && cfg && setSched({ ...sched, config: { ...cfg, ...p } });
  const alertText = (a: Alert) =>
    a.kind === "growth" ? s.growth(plain(a.path), b(a.delta), b(a.after)) : a.kind === "low_space" ? s.lowSpace(a.free_pct) : s.fillingUp(a.days);

  return (
    <>
      <h2>{s.title}</h2>
      <p className="muted">{s.hint}</p>
      {msg && <p>{msg}</p>}

      {all.length === 0 ? (
        <div className="empty">{s.empty}</div>
      ) : (
        <>
          <p>
            <label>
              {s.root}{" "}
              <select value={root} onChange={(e) => setRoot(e.target.value)}>
                {roots.map((r) => (
                  <option key={r} value={r}>
                    {plain(r)}
                  </option>
                ))}
              </select>
            </label>
          </p>

          <div className="card">
            <h3>{s.alerts}</h3>
            {alerts.length === 0 ? (
              <p className="muted">{s.noAlerts}</p>
            ) : (
              <ul>
                {alerts.map((a, i) => (
                  <li key={i} className="warn">
                    {alertText(a)}
                  </li>
                ))}
              </ul>
            )}
            <p className="toolbar">
              <strong>{s.limits}</strong>
              <label>
                {s.growthMb} <input type="number" min={1} value={growth} onChange={(e) => setGrowth(e.target.value)} style={{ width: 90 }} />
              </label>
              <label>
                {s.lowFreePct} <input type="number" min={1} max={100} value={free} onChange={(e) => setFree(e.target.value)} style={{ width: 70 }} />
              </label>
              <button onClick={saveLimits}>{s.saveLimits}</button>
            </p>
          </div>

          <div className="card">
            <h3>{s.trend}</h3>
            <Chart
              series={[
                { color: "#4e79a7", pts: oldest.map((x) => [x.taken_at, x.bytes]) },
                ...(oldest.some((x) => x.volume_total > 0)
                  ? [{ color: "#f28e2b", pts: oldest.map((x): [number, number] => [x.taken_at, x.volume_total - x.volume_free]) }]
                  : []),
              ]}
            />
            <p className="muted">
              <span className="swatch" style={{ background: "#4e79a7" }} /> {s.legendScan} · <span className="swatch" style={{ background: "#f28e2b" }} /> {s.legendVolume}
            </p>
          </div>

          <div className="card">
            <h3>{s.snapshots}</h3>
            <div className="table-wrap" style={{ maxHeight: 220 }}>
              <table>
                <thead>
                  <tr>
                    <th>{s.date}</th>
                    <th className="num">{s.files}</th>
                    <th className="num">{s.size}</th>
                    <th className="num">{s.free}</th>
                    <th style={{ width: 90 }} />
                  </tr>
                </thead>
                <tbody>
                  {snaps.map((x) => (
                    <tr key={x.id}>
                      <td>{day(x.taken_at)}</td>
                      <td className="num">{fmtNum(x.files, lang)}</td>
                      <td className="num">{b(x.bytes)}</td>
                      <td className="num">{x.volume_total ? b(x.volume_free) : "-"}</td>
                      <td>
                        <button className="link" onClick={() => del(x.id)}>
                          {s.del}
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="toolbar">
              {(["from", "to"] as const).map((k) => (
                <label key={k}>
                  {s[k]}{" "}
                  <select value={k === "from" ? from : to} onChange={(e) => (k === "from" ? setFrom : setTo)(Number(e.target.value))}>
                    {snaps.map((x) => (
                      <option key={x.id} value={x.id}>
                        {day(x.taken_at)}
                      </option>
                    ))}
                  </select>
                </label>
              ))}
              <button onClick={run} disabled={!from || !to || from === to}>
                {s.compare}
              </button>
              {from === to && <span className="muted">{s.pickTwo}</span>}
            </p>
            {diff && (
              <>
                <h4>{s.changes}</h4>
                {diff.changes.length === 0 ? (
                  <p>{s.noChanges}</p>
                ) : (
                  <div className="table-wrap" style={{ maxHeight: 260 }}>
                    <table>
                      <thead>
                        <tr>
                          <th>{s.folder}</th>
                          <th className="num" style={{ width: 100 }}>
                            {s.before}
                          </th>
                          <th className="num" style={{ width: 100 }}>
                            {s.after}
                          </th>
                          <th className="num" style={{ width: 110 }}>
                            {s.delta}
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        {diff.changes.map((c) => (
                          <tr key={c.path} className="click" onClick={() => show(c.path)} title={plain(c.path)}>
                            <td>{plain(c.path)}</td>
                            <td className="num">{b(c.before)}</td>
                            <td className="num">{b(c.after)}</td>
                            <td className="num" style={{ color: c.delta > 0 ? "#e15759" : "#59a14f" }}>
                              {c.delta > 0 ? "+" : "-"}
                              {b(Math.abs(c.delta))}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
                <p className="muted">{s.folderHint}</p>
              </>
            )}
            {folder && (
              <>
                <h4>{s.folderHistory(plain(folder.path))}</h4>
                <Chart series={[{ color: "#e15759", pts: folder.pts }]} />
              </>
            )}
          </div>
        </>
      )}

      {sched && cfg && (
        <div className="card">
          <h3>{s.schedule}</h3>
          <p className="muted">{s.scheduleHint}</p>
          <p className="toolbar">
            <label>
              <input type="checkbox" checked={cfg.enabled} onChange={(e) => setCfg({ enabled: e.target.checked })} /> {s.scheduleOn}
            </label>
            <label>
              {s.every} <input type="number" min={1} max={90} value={cfg.days} onChange={(e) => setCfg({ days: Number(e.target.value) || 7 })} style={{ width: 70 }} />
            </label>
          </p>
          <p>{sched.last ? s.lastRun(day(sched.last)) : s.neverRun}</p>
          <h4>{s.rules}</h4>
          <div style={{ columns: "2 280px" }}>
            {sched.candidates.map((r) => (
              <label key={r.id} style={{ display: "block" }}>
                <input
                  type="checkbox"
                  checked={cfg.rules.includes(r.id)}
                  onChange={(e) => setCfg({ rules: e.target.checked ? [...cfg.rules, r.id] : cfg.rules.filter((x) => x !== r.id) })}
                />{" "}
                {r.name[lang]}
              </label>
            ))}
          </div>
          <p>
            <button onClick={saveSched}>{s.saveSchedule}</button>
          </p>
        </div>
      )}
    </>
  );
}
