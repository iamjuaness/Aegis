import { useEffect, useState } from "react";
import { ItemError, ipc, OperationRow } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, Empty, Head, plain, Tone, useFormat, when } from "../ui";

type State = "Quarantined" | "Purged" | "Restored" | "Done" | "Partial" | "Rejected" | "Failed" | "Interrupted";
const TONE: Record<State, Tone> = { Quarantined: "info", Purged: "ok", Restored: "ok", Done: "ok", Partial: "warn", Rejected: "off", Failed: "bad", Interrupted: "warn" };

const stateOf = (r: OperationRow): State =>
  r.restored_at
    ? "Restored"
    : r.purged_at
      ? "Purged"
      : r.status === "Interrupted"
        ? "Interrupted"
        : r.status === "Rejected"
          ? "Rejected"
          : r.status === "Failed"
            ? "Failed"
            : r.status === "PartiallyCompleted"
              ? "Partial"
              : r.quarantine
                ? "Quarantined"
                : "Done";

/** The log of every operation: what, when, by whom, with which rule and with what result. */
export function History() {
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const h = t.history;
  const { rev, purged, go } = useStore();
  const [rows, setRows] = useState<OperationRow[] | null>(null);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");
  const [state, setState] = useState<State | "">("");
  useEffect(() => {
    ipc.history().then(setRows, (e) => setError(String(e)));
  }, [rev, purged]);

  const text = search.trim().toLowerCase();
  const list = (rows ?? []).filter((r) => (!state || stateOf(r) === state) && (!text || `${plain(r.target)} ${r.rule}`.toLowerCase().includes(text)));
  const states = [...new Set((rows ?? []).map(stateOf))];

  return (
    <>
      <Head title={h.title} hint={h.hint}>
        <button onClick={() => go("quarantine")}>{t.dashboard.toQuarantine}</button>
      </Head>
      {error && <p className="warn">{error}</p>}
      {rows?.length === 0 && (
        <Empty title={h.empty}>
          <p>{h.emptyHint}</p>
          <button onClick={() => go("cleanup")}>{t.dashboard.toCleanup}</button>
        </Empty>
      )}
      {!!rows?.length && (
        <>
          <div className="filters">
            <input type="search" placeholder={h.search} aria-label={h.search} value={search} onChange={(e) => setSearch(e.target.value)} />
            <select value={state} aria-label={h.status} onChange={(e) => setState(e.target.value as State | "")}>
              <option value="">{h.anyState}</option>
              {states.map((s) => (
                <option key={s} value={s}>
                  {h.state[s]}
                </option>
              ))}
            </select>
            <span className="muted">{h.shown(n(list.length), n(rows.length))}</span>
          </div>
          {list.map((r) => {
            const s = stateOf(r);
            const errors: ItemError[] = r.errors ? JSON.parse(r.errors) : [];
            return (
              <details className="finding" key={r.id}>
                <summary>
                  <Badge tone={TONE[s]}>{h.state[s]}</Badge>
                  <span className="path">{plain(r.target)}</span>
                  <span className="size">{r.status === "Rejected" ? "" : b(r.bytes)}</span>
                  <span className="muted">{when(r.started_at, lang)}</span>
                </summary>
                {r.reason && <p className="warn">{t.clean.deny[r.reason] ?? r.reason}</p>}
                <dl className="meta">
                  <dt>{h.who}</dt>
                  <dd>{h.actor[r.actor] ?? r.actor}</dd>
                  <dt>{h.method}</dt>
                  <dd>{h.method_[r.method] ?? r.method}</dd>
                  <dt>{h.rule}</dt>
                  <dd>
                    {r.rule} v{r.rule_version}
                  </dd>
                  <dt>{t.recs.filesLabel}</dt>
                  <dd>{n(r.files)}</dd>
                  {r.restored_at && (
                    <>
                      <dt>{h.state.Restored}</dt>
                      <dd>{when(r.restored_at, lang)}</dd>
                    </>
                  )}
                  {r.purged_at && (
                    <>
                      <dt>{h.state.Purged}</dt>
                      <dd>{when(r.purged_at, lang)}</dd>
                    </>
                  )}
                </dl>
                {r.failed > 0 && (
                  <>
                    <h4>{t.clean.failed(n(r.failed))}</h4>
                    <ul>
                      {errors.slice(0, 20).map((e, i) => (
                        <li key={i}>
                          {plain(e.path)} <span className="muted">{e.message}</span>
                        </li>
                      ))}
                    </ul>
                  </>
                )}
              </details>
            );
          })}
          {list.length === 0 && <Empty title={h.noMatch} />}
        </>
      )}
    </>
  );
}
