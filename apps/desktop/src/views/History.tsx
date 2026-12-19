import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { ipc, OperationRow } from "../ipc";
import { useStore, useT } from "../store";
import { plain } from "./Analyzer";

/** SQLite stores UTC as "YYYY-MM-DD HH:MM:SS": show it in local time. */
const when = (s: string, lang: string) => new Date(`${s.replace(" ", "T")}Z`).toLocaleString(lang);

/** Cleanup log from the database, with restore and purge for quarantines. */
export function History() {
  const { t, lang } = useT();
  const h = t.history;
  const c = t.clean;
  const cleanResult = useStore((s) => s.cleanResult);
  const [rows, setRows] = useState<OperationRow[]>([]);
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState<number | null>(null);
  const load = useCallback(() => {
    ipc.history().then(setRows, (e) => setMsg(String(e)));
  }, []);
  useEffect(load, [load, cleanResult]);

  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  const act = async (id: number, f: () => Promise<string>) => {
    setBusy(id);
    try {
      setMsg(await f());
    } catch (e) {
      setMsg(String(e));
    }
    setBusy(null);
    load();
    useStore.getState().refreshInfo();
  };
  const restore = (id: number) =>
    act(id, async () => {
      const o = await ipc.restore(id);
      return o.failed ? `${h.restored(n(o.files))} ${h.restoredKept(n(o.failed))}` : h.restored(n(o.files));
    });
  const purge = async (id: number) => {
    if (!(await ask(h.purgeAsk, { kind: "warning" }))) return;
    act(id, async () => {
      await ipc.purge(id);
      return h.purged;
    });
  };

  const live = rows.filter((r) => r.quarantine && !r.restored_at && !r.purged_at);
  const purgeAll = async () => {
    if (!(await ask(h.purgeAllAsk, { kind: "warning" }))) return;
    act(-1, async () => {
      for (const r of live) await ipc.purge(r.id);
      return h.purged;
    });
  };

  return (
    <>
      <h2>{h.title}</h2>
      <p className="muted">{h.hint}</p>
      {live.length > 0 && (
        <p>
          <strong>{b(live.reduce((a, r) => a + r.bytes, 0))}</strong> · {n(live.length)}{" "}
          <button disabled={busy !== null} onClick={purgeAll}>
            {h.purgeAll}
          </button>
        </p>
      )}
      {msg && <p>{msg}</p>}
      {rows.length === 0 ? (
        <div className="empty">{h.empty}</div>
      ) : (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th style={{ width: 140 }}>{h.date}</th>
                <th>{h.location}</th>
                <th style={{ width: 110 }}>{h.method}</th>
                <th style={{ width: 150 }}>{h.status}</th>
                <th className="num" style={{ width: 90 }}>
                  {h.size}
                </th>
                <th className="num" style={{ width: 70 }}>
                  {h.failedCol}
                </th>
                <th style={{ width: 150 }} />
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => {
                const live = r.quarantine && !r.restored_at && !r.purged_at;
                return (
                  <tr key={r.id} title={`${r.rule} v${r.rule_version}${r.reason ? ` · ${r.reason}` : ""}`}>
                    <td>{when(r.started_at, lang)}</td>
                    <td title={plain(r.target)}>{plain(r.target)}</td>
                    <td>{h.method_[r.method] ?? r.method}</td>
                    <td>
                      {c.status[r.status] ?? r.status}
                      {r.reason && r.status === "Rejected" && <div className="muted rel">{c.deny[r.reason] ?? r.reason}</div>}
                      {r.purged_at && <div className="muted rel">{h.purged}</div>}
                    </td>
                    <td className="num">{b(r.bytes)}</td>
                    <td className="num">{n(r.failed)}</td>
                    <td>
                      {live && (
                        <>
                          <button disabled={busy !== null} onClick={() => restore(r.id)}>
                            {h.restore}
                          </button>{" "}
                          <button disabled={busy !== null} onClick={() => purge(r.id)}>
                            {h.purge}
                          </button>
                        </>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
