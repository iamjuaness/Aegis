import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { CommandError, ipc, OperationRow } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, Empty, Head, plain, PurgeStatus, Stat, useFormat, when } from "../ui";

const DAY = 86_400_000;

/** What Aegis can still give back. Each item can be restored or deleted for good. */
export function Quarantine() {
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const q = t.quarantine;
  const { purging, purged, purge, rev, go, refreshInfo } = useStore();
  const [rows, setRows] = useState<OperationRow[] | null>(null);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [days, setDays] = useState(30);
  const [acting, setActing] = useState(false);
  const [msg, setMsg] = useState("");
  const busy = acting || purging !== null;

  const load = useCallback(() => {
    ipc.quarantines().then(setRows, (e) => setMsg(String(e)));
  }, []);
  // Each quarantine that ends leaves the list.
  useEffect(load, [load, rev, purging?.index, purged]);
  useEffect(() => {
    ipc.getSetting("quarantine_retention_days").then((v) => setDays(Number(v) || 30));
  }, []);

  if (!rows) return <Head title={q.title} hint={q.hint} />;
  const chosen = rows.filter((r) => sel.has(r.id));
  const list = chosen.length ? chosen : rows;
  const total = rows.reduce((a, r) => a + r.bytes, 0);
  const left = (r: OperationRow) => Math.max(0, Math.ceil((Date.parse(`${(r.finished_at ?? r.started_at).replace(" ", "T")}Z`) + days * DAY - Date.now()) / DAY));

  const one = async (r: OperationRow): Promise<string> => {
    let o;
    try {
      o = await ipc.restore(r.id, false);
    } catch (e) {
      if (!(e instanceof CommandError && e.data.code === "quarantine_changed")) throw e;
      if (!(await ask(q.changedAsk(plain(r.target)), { kind: "warning" }))) return "";
      o = await ipc.restore(r.id, true);
    }
    return o.failed ? `${q.restored(n(o.files))} ${q.restoredKept(n(o.failed))}` : q.restored(n(o.files));
  };
  const restore = async (items: OperationRow[]) => {
    setActing(true);
    setMsg("");
    const out: string[] = [];
    for (const r of items) {
      try {
        out.push(await one(r));
      } catch (e) {
        out.push(`${plain(r.target)}: ${e}`);
      }
    }
    setMsg(out.filter(Boolean).join("\n"));
    setSel(new Set());
    setActing(false);
    load();
    refreshInfo();
  };
  const remove = async (items: OperationRow[]) => {
    const size = b(items.reduce((a, r) => a + r.bytes, 0));
    if (!(await ask(q.purgeAsk(n(items.length), size), { kind: "warning" }))) return;
    setMsg("");
    setSel(new Set());
    purge(items);
  };
  const toggle = (id: number) =>
    setSel((s) => {
      const x = new Set(s);
      if (!x.delete(id)) x.add(id);
      return x;
    });

  return (
    <>
      <Head title={q.title} hint={q.hint}>
        {rows.length > 0 && (
          <>
            <button disabled={busy || !chosen.length} onClick={() => restore(chosen)}>
              {q.restoreSel}
            </button>
            <button className="danger" disabled={busy} onClick={() => remove(list)}>
              {chosen.length ? q.purgeSel(n(chosen.length)) : q.purgeAll}
            </button>
          </>
        )}
      </Head>
      <PurgeStatus />
      {msg && (
        <p role="status" className="lines">
          {msg}
        </p>
      )}
      {rows.length === 0 ? (
        <Empty title={q.empty}>
          <p>{q.emptyHint}</p>
          <button onClick={() => go("cleanup")}>{t.dashboard.toCleanup}</button>
        </Empty>
      ) : (
        <>
          <div className="stats">
            <Stat label={q.size} value={b(total)} hint={q.sizeHint} tone="accent" />
            <Stat label={q.count} value={n(rows.length)} />
            <Stat label={q.keep} value={t.settings.days(days)} hint={q.keepHint} />
          </div>
          <div className="table-wrap">
            <table style={{ minWidth: 810 }}>
              <thead>
                <tr>
                  <th style={{ width: 40 }}>
                    <input
                      type="checkbox"
                      aria-label={q.all}
                      checked={chosen.length === rows.length}
                      onChange={() => setSel(new Set(chosen.length === rows.length ? [] : rows.map((r) => r.id)))}
                    />
                  </th>
                  <th>{t.history.location}</th>
                  <th style={{ width: 160 }}>{t.history.date}</th>
                  <th className="num" style={{ width: 90 }}>
                    {t.history.size}
                  </th>
                  <th style={{ width: 200 }}>{q.expires}</th>
                  <th style={{ width: 200 }} />
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.id} className={sel.has(r.id) ? "sel" : ""}>
                    <td>
                      <input type="checkbox" aria-label={plain(r.target)} checked={sel.has(r.id)} onChange={() => toggle(r.id)} />
                    </td>
                    <td title={plain(r.target)}>
                      {plain(r.target)}
                      <div className="muted cut">{q.files(n(r.files))}</div>
                    </td>
                    <td>{when(r.started_at, lang)}</td>
                    <td className="num">{b(r.bytes)}</td>
                    <td>
                      {purging?.id === r.id ? (
                        <Badge tone="info">{q.purgeRow}</Badge>
                      ) : r.phase === "purging" ? (
                        <Badge tone="warn" title={q.pendingHint}>
                          {q.pending}
                        </Badge>
                      ) : r.status === "Interrupted" ? (
                        <Badge tone="warn" title={q.interruptedHint}>
                          {t.clean.status.Interrupted}
                        </Badge>
                      ) : (
                        q.inDays(left(r))
                      )}
                    </td>
                    <td className="right">
                      <button disabled={busy || r.phase === "purging"} onClick={() => restore([r])}>
                        {q.restore}
                      </button>{" "}
                      <button className="danger" disabled={busy} onClick={() => remove([r])}>
                        {q.purge}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </>
  );
}
