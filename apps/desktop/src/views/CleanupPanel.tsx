import { useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { ask } from "@tauri-apps/plugin-dialog";
import { ipc, OpResult, Plan } from "../ipc";
import { useStore, useT } from "../store";
import { plain } from "./Analyzer";

/** Plan preview (simulation), explicit confirmation, progress and the real result. */
export function CleanupPanel({ plan, onClose }: { plan: Plan | null; onClose: () => void }) {
  const { t, lang } = useT();
  const c = t.clean;
  const { cleaning, cleanOps, cleanResult, cleanError, clean, clearClean, go } = useStore();
  const [ack, setAck] = useState(false);
  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  const close = () => {
    clearClean();
    onClose();
  };

  if (cleaning || cleanResult || cleanError) {
    const ops = cleanResult?.ops ?? cleanOps;
    const moved = ops.every((o) => o.quarantine || o.status === "Rejected");
    return (
      <div className="recs">
        <h2>{cleaning ? c.running : c.result}</h2>
        {cleanError && <p className="warn">{cleanError}</p>}
        {cleanResult?.error && <p className="warn">{cleanResult.error}</p>}
        {cleanResult && (
          <div className="card">
            <strong>{c.status[cleanResult.status] ?? cleanResult.status}</strong>
            <div>{(moved ? c.moved : c.deleted)(b(cleanResult.bytes), n(cleanResult.files))}</div>
            {cleanResult.failed > 0 && <div className="warn">{c.failed(n(cleanResult.failed))}</div>}
          </div>
        )}
        {ops.map((o) => (
          <OpRow key={o.id} o={o} />
        ))}
        {!cleaning && (
          <p>
            <button onClick={close}>{c.done}</button>{" "}
            {moved && ops.some((o) => o.quarantine) && (
              <>
                <button
                  onClick={async () => {
                    if (!(await ask(t.history.purgeAllAsk, { kind: "warning" }))) return;
                    for (const o of ops) if (o.quarantine) await ipc.purge(o.id).catch(() => {});
                    useStore.getState().refreshInfo();
                    close();
                  }}
                >
                  {c.purgeNow}
                </button>{" "}
              </>
            )}
            <button
              onClick={() => {
                close();
                go("history");
              }}
            >
              {c.toHistory}
            </button>
          </p>
        )}
      </div>
    );
  }

  if (!plan) return null;
  const ready = plan.ops.filter((o) => !o.denied);
  const total = ready.reduce((a, o) => a + o.size.allocated, 0);
  // A deletion or a tool command cannot be undone: the user must say so first.
  const del = ready.some((o) => o.method !== "quarantine");
  const viaCommand = ready.some((o) => o.method === "command");
  return (
    <div className="recs">
      <h2>{c.plan}</h2>
      <p className="muted">{c.simulation}</p>
      <p className={plan.method === "delete" ? "warn" : ""}>
        {plan.method === "delete" ? c.deleteInfo : c.quarantineInfo}
      </p>
      {viaCommand && <p className="warn">{c.commandInfo}</p>}
      <table className="plan">
        <tbody>
          {plan.ops.map((o) => (
            <tr key={o.node} className={o.denied ? "denied" : ""}>
              <td>
                <strong>{o.name[lang]}</strong>
                <div className="muted rel">{plain(o.target)}</div>
                {o.method === "command" && (
                  <div className="muted rel">
                    {c.viaCommand} <code>{o.command.join(" ")}</code>
                  </div>
                )}
              </td>
              <td className="num">{o.denied ? "" : c.willFree(b(o.size.allocated), n(o.size.files))}</td>
              <td>{o.denied ? <span className="warn">{c.deny[o.denied]}</span> : c.ready}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p>
        <strong>{c.total(ready.length, b(total))}</strong>
      </p>
      {del && (
        <p>
          <label>
            <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /> {c.ack}
          </label>
        </p>
      )}
      <p>
        <button disabled={ready.length === 0 || (del && !ack)} onClick={() => clean(plan.id, del && ack)}>
          {c.confirm}
        </button>{" "}
        <button onClick={close}>{c.cancel}</button>
      </p>
    </div>
  );
}

function OpRow({ o }: { o: OpResult }) {
  const moved = !!o.quarantine;
  const { t, lang } = useT();
  const c = t.clean;
  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  return (
    <details className="finding">
      <summary>
        <span className={`badge st-${o.status}`}>{c.status[o.status]}</span>
        <span className="size">
          {o.status === "Rejected" ? "" : (moved ? c.moved : c.deleted)(b(o.outcome.bytes), n(o.outcome.files))}
        </span>
        <span className="muted path">{plain(o.target)}</span>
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
