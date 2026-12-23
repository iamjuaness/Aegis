import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { errorText, OpResult, OpStatus, Plan } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, Head, plain, SAFETY_TONE, Stat, Tone, useFormat } from "../ui";

const TONE: Record<OpStatus, Tone> = { Completed: "ok", PartiallyCompleted: "warn", Failed: "bad", Rejected: "off" };

/** Where the user is in the cleanup: select, review, clean, result. */
function Steps({ at }: { at: number }) {
  const { t } = useT();
  return (
    <ol className="steps">
      {t.clean.steps.map((s, i) => (
        <li key={s} className={i < at ? "done" : i === at ? "now" : ""} aria-current={i === at ? "step" : undefined}>
          {s}
        </li>
      ))}
    </ol>
  );
}

/** Plan preview (simulation), explicit confirmation, progress and the real result. */
export function CleanupPanel({ plan, onClose }: { plan: Plan | null; onClose: () => void }) {
  const { t, lang } = useT();
  const c = t.clean;
  const { cleaning, cleanOps, cleanResult, cleanError, clean, clearClean, go } = useStore();
  const [ack, setAck] = useState(false);
  const { b, n } = useFormat();
  const close = () => {
    clearClean();
    onClose();
  };

  // Esc leaves the plan. It does not stop a cleanup that runs.
  const reviewing = !cleaning && !cleanResult && !cleanError;
  useEffect(() => {
    if (!reviewing) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && !useStore.getState().help && close();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  if (!reviewing) {
    const ops = cleanResult?.ops ?? cleanOps;
    // One plan can hold both: some locations go to quarantine and the rest is deleted.
    const kept = ops.filter((o) => o.quarantine);
    const keptBytes = kept.reduce((a, o) => a + o.outcome.bytes, 0);
    const keptFiles = kept.reduce((a, o) => a + o.outcome.files, 0);
    const moved = ops.every((o) => o.quarantine || o.status === "Rejected");
    const both = kept.length > 0 && !moved;
    return (
      <>
        <Head title={cleaning ? c.running : c.result} />
        <Steps at={cleaning ? 2 : 3} />
        {cleaning && <progress max={plan?.ops.length || undefined} value={plan ? ops.length : undefined} aria-label={c.running} />}
        {cleanError && <p className="warn">{cleanError}</p>}
        {cleanResult?.error && <p className="warn">{errorText(cleanResult.error)}</p>}
        {cleanResult && (
          <div className="stats" role="status">
            <Stat label={c.status[cleanResult.status] ?? cleanResult.status} value={b(cleanResult.bytes - (both ? keptBytes : 0))} hint={(moved ? c.movedHint : c.deletedHint)(n(cleanResult.files - (both ? keptFiles : 0)))} tone="accent" />
            {both && <Stat label={t.nav.quarantine} value={b(keptBytes)} hint={c.movedHint(n(keptFiles))} />}
            <Stat label={c.stayed} value={n(cleanResult.failed)} hint={cleanResult.failed ? c.stayedHint : undefined} />
            <Stat label={c.rejected} value={n(ops.filter((o) => o.status === "Rejected").length)} />
          </div>
        )}
        {cleanResult && keptBytes > 0 && <p className="note">{c.spaceLater(b(keptBytes))}</p>}
        {ops.map((o) => (
          <OpRow key={o.id} o={o} />
        ))}
        {!cleaning && (
          <p>
            <button className="primary" onClick={close}>
              {c.done}
            </button>{" "}
            {kept.length > 0 && (
              <>
                <button
                  onClick={async () => {
                    if (!(await ask(t.quarantine.purgeAsk(n(kept.length), b(keptBytes)), { kind: "warning" }))) return;
                    const items = kept.map((o) => ({ id: o.id, target: o.target, files: o.outcome.files, bytes: o.outcome.bytes }));
                    useStore.getState().purge(items);
                    close();
                    // The quarantine view shows the progress.
                    go("quarantine");
                  }}
                >
                  {c.purgeNow}
                </button>{" "}
              </>
            )}
            <button
              onClick={() => {
                close();
                go(moved || both ? "quarantine" : "history");
              }}
            >
              {moved || both ? c.toQuarantine : c.toHistory}
            </button>
          </p>
        )}
      </>
    );
  }

  if (!plan) return null;
  const ready = plan.ops.filter((o) => !o.denied);
  const total = ready.reduce((a, o) => a + o.frees, 0);
  // A deletion or a tool command cannot be undone: the user must say so first.
  const del = ready.some((o) => o.method !== "quarantine");
  const viaCommand = ready.some((o) => o.method === "command");
  const deletes = ready.some((o) => o.method === "delete");
  const keep = plan.method === "delete" ? ready.filter((o) => o.method === "quarantine").length : 0;
  const files = ready.reduce((a, o) => a + o.size.files, 0);
  const denied = plan.ops.filter((o) => o.denied);
  const gone = ready.filter((o) => o.method !== "quarantine").reduce((a, o) => a + o.frees, 0);
  const shared = ready.reduce((a, o) => a + o.size.allocated - o.frees, 0);
  return (
    <>
      <Head title={c.plan} hint={c.simulation} />
      <Steps at={1} />
      <div className="stats">
        <Stat label={c.recover} value={b(total)} hint={c.locations(n(ready.length), n(files))} tone="accent" />
        <Stat label={c.toQ} value={b(total - gone)} hint={c.toQHint} />
        <Stat label={c.gone} value={b(gone)} hint={gone ? c.goneHint : undefined} />
        <Stat label={c.blocked} value={n(denied.length)} hint={denied.length ? c.blockedHint : undefined} />
      </div>
      <p className={deletes ? "note warn" : "note"}>{deletes ? c.deleteInfo : c.quarantineInfo}</p>
      {deletes && keep > 0 && <p className="note">{c.keepInfo(keep)}</p>}
      {shared > 0 && <p className="note">{c.shared(b(shared))}</p>}
      {viaCommand && <p className="note warn">{c.commandInfo}</p>}
      <div className="table-wrap">
        <table className="plan" style={{ minWidth: 760 }}>
          <thead>
            <tr>
              <th style={{ width: 130 }}>{t.recs.riskLabel}</th>
              <th>{t.history.location}</th>
              <th className="num" style={{ width: 140 }}>
                {t.history.size}
              </th>
              <th style={{ width: 210 }}>{c.what}</th>
            </tr>
          </thead>
          <tbody>
            {[...ready].sort((x, y) => y.frees - x.frees).concat(denied).map((o) => (
              <tr key={o.node} className={o.denied ? "denied" : ""}>
                <td>
                  <Badge tone={SAFETY_TONE[o.safety]} title={t.recs.safetyHint[o.safety]}>
                    {t.recs.safety[o.safety]}
                  </Badge>
                </td>
                <td>
                  <strong>{o.name[lang]}</strong>
                  <div className="muted rel">{plain(o.target)}</div>
                </td>
                <td className="num">
                  {!o.denied && (
                    <>
                      {b(o.frees)}
                      <div className="muted">{t.quarantine.files(n(o.size.files))}</div>
                    </>
                  )}
                </td>
                <td>
                  {o.denied ? (
                    <Badge tone="off">{c.deny[o.denied]}</Badge>
                  ) : o.method === "quarantine" ? (
                    <Badge tone="ok">{c.toQ}</Badge>
                  ) : (
                    <Badge tone="warn">{o.method === "command" ? o.command.join(" ") : c.gone}</Badge>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {del && (
        <p>
          <label>
            <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /> {c.ack}
          </label>
        </p>
      )}
      <div className="actionbar">
        <strong>{c.total(ready.length, b(total))}</strong>
        <button onClick={close}>{c.cancel}</button>
        <button className={del ? "danger" : "primary"} disabled={ready.length === 0 || (del && !ack)} onClick={() => clean(plan.id, del && ack)}>
          {c.confirm}
        </button>
      </div>
    </>
  );
}

function OpRow({ o }: { o: OpResult }) {
  const moved = !!o.quarantine;
  const { t } = useT();
  const c = t.clean;
  const { b, n } = useFormat();
  return (
    <details className="finding">
      <summary>
        <Badge tone={TONE[o.status]}>{c.status[o.status]}</Badge>
        <span className="path">{plain(o.target)}</span>
        <span className="size">
          {o.status === "Rejected" ? "" : (moved ? c.moved : c.deleted)(b(o.outcome.bytes), n(o.outcome.files))}
        </span>
      </summary>
      {o.reason && <p className="warn">{c.deny[o.reason]}</p>}
      {o.error && <p className="warn">{o.error}</p>}
      {o.outcome.failed > 0 && (
        <>
          <p>{c.failed(n(o.outcome.failed))}</p>
          <h4>{c.errors}</h4>
          <ul>
            {o.outcome.errors.map((e, i) => (
              <li key={i}>
                {plain(e.path)} <span className="muted">{e.message}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </details>
  );
}
