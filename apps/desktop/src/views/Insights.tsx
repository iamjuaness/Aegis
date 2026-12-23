import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { Alert, Change, Diff, ipc, Schedule, Snapshot } from "../ipc";
import { useT } from "../store";
import { LineChart } from "../chart";
import { Head, plain } from "../ui";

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
  const [period, setPeriod] = useState(30);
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
    setTo(snaps[0]?.id ?? 0);
    if (root) ipc.alerts(root).then(setAlerts, (e) => setMsg(String(e)));
  }, [root, snaps]);

  // The period starts at the scan nearest to its first day.
  useEffect(() => {
    if (snaps.length < 2) return setFrom(0);
    const start = period ? snaps[0].taken_at - period * 86400 : 0;
    setFrom(snaps.slice(1).reduce((x, y) => (Math.abs(y.taken_at - start) < Math.abs(x.taken_at - start) ? y : x)).id);
  }, [snaps, period]);
  // Only the newest request may update the list.
  useEffect(() => {
    let live = true;
    setDiff(null);
    setFolder(null);
    if (from && to && from !== to) ipc.compare(from, to).then((d) => live && setDiff(d), (e) => live && setMsg(String(e)));
    return () => {
      live = false;
    };
  }, [from, to]);

  const oldest = useMemo(() => [...snaps].reverse(), [snaps]);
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
      <Head title={s.title} hint={s.hint} />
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
            <h3>{s.grew}</h3>
            {snaps.length < 2 ? (
              <p className="muted">{s.needTwo}</p>
            ) : (
              <>
                <p className="toolbar">
                  <label>
                    {s.period}{" "}
                    <select value={period} onChange={(e) => setPeriod(Number(e.target.value))}>
                      {[7, 30, 90, 0].map((p) => (
                        <option key={p} value={p}>
                          {s.periods[p]}
                        </option>
                      ))}
                    </select>
                  </label>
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
                  {from === to && <span className="muted">{s.pickTwo}</span>}
                </p>
                {diff && <Changes changes={diff.changes} show={show} open={folder?.path} />}
              </>
            )}
            {folder && (
              <>
                <h4>{s.folderHistory(plain(folder.path))}</h4>
                <LineChart label={s.folderHistory(plain(folder.path))} series={[{ name: s.size, color: "var(--c-images)", pts: folder.pts }]} />
              </>
            )}
          </div>

          <div className="card">
            <h3>{s.trend}</h3>
            <LineChart
              label={s.trend}
              series={[
                { name: s.legendScan, color: "var(--c-images)", pts: oldest.map((x) => [x.taken_at, x.bytes]) },
                ...(oldest.some((x) => x.volume_total > 0)
                  ? [{ name: s.legendVolume, color: "var(--c-executables)", pts: oldest.map((x): [number, number] => [x.taken_at, x.volume_total - x.volume_free]) }]
                  : []),
              ]}
            />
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
              {s.every}{" "}
              <input type="number" min={1} max={90} value={cfg.days} onChange={(e) => setCfg({ days: Number(e.target.value) || 7 })} style={{ width: 70 }} />
            </label>
          </p>
          {sched.can_background && (
            <>
              <label>
                <input type="checkbox" disabled={!cfg.enabled} checked={cfg.background} onChange={(e) => setCfg({ background: e.target.checked })} /> {s.background}
              </label>
              <p className="muted">{s.backgroundHint}</p>
            </>
          )}
          <p>{sched.last ? s.lastRun(day(sched.last)) : s.neverRun}</p>
          <h4>{s.rules}</h4>
          <p>
            <button onClick={() => setCfg({ rules: sched.candidates.map((r) => r.id) })}>{s.allRules}</button>{" "}
            <button onClick={() => setCfg({ rules: [] })}>{s.noRules}</button>
          </p>
          {cfg.rules.length === 0 && <p className="muted">{s.scanOnly}</p>}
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

/** What grew and what got smaller, each one with a bar on the same scale. */
function Changes({ changes, show, open }: { changes: Change[]; show: (path: string) => void; open?: string }) {
  const { t, lang } = useT();
  const s = t.insights;
  const b = (n: number) => fmtBytes(n, lang);
  if (!changes.length) return <p>{s.noChanges}</p>;
  const max = Math.max(...changes.map((c) => Math.abs(c.delta)));
  const groups = [
    [s.grown, changes.filter((c) => c.delta > 0)],
    [s.shrunk, changes.filter((c) => c.delta < 0)],
  ] as const;
  return (
    <>
      {groups.map(
        ([title, list]) =>
          list.length > 0 && (
            <div key={title}>
              <h4>{title}</h4>
              <div className="changes">
                {list.map((c) => (
                  <button key={c.path} aria-pressed={c.path === open} onClick={() => show(c.path)} title={plain(c.path)}>
                    <span className="cut">
                      {c.is_file && <span className="chip">{s.file}</span>} {plain(c.path)}
                    </span>
                    <span className="track" aria-hidden>
                      <span className={c.delta > 0 ? "up" : "down"} style={{ width: `${(Math.abs(c.delta) / max) * 100}%` }} />
                    </span>
                    <b>
                      {c.delta > 0 ? "+" : "−"}
                      {b(Math.abs(c.delta))}
                    </b>
                    <span className="muted">
                      {b(c.before)} → {b(c.after)}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          ),
      )}
      <p className="muted">
        {s.grewHint} {s.folderHint}
      </p>
    </>
  );
}
