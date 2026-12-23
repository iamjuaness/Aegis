import { ask, open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { errorText, ipc, Row } from "../ipc";
import { useStore, useT } from "../store";
import { Empty, Head, plain, Stat, useFormat } from "../ui";
import { Analyzer } from "./Analyzer";

/** The scan, its progress, and the map of what is on the disk. */
export function Scan() {
  const { scanning, analyzing, paused, pause, scanRoot, progress: m, result, status, scan, info, go } = useStore();
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const s = t.scan;
  const [root, setRoot] = useState<Row | null>(null);
  const [error, setError] = useState("");
  // Ask the backend: its tree outlives a page reload. No tree gives an error.
  useEffect(() => {
    setRoot(null);
    if (!scanning) ipc.roots().then((r) => setRoot(r[0] ?? null), () => setRoot(null));
  }, [result, scanning]);

  const pick = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") scan(dir);
  };
  const elevate = async () => {
    if (await ask(t.tools.sysRestartAsk, { kind: "warning" })) ipc.restartElevated().catch((e) => setError(String(e)));
  };
  // The used space of the drive is the goal. A folder has no known goal.
  const vol = info?.volumes.find((v) => v.mount_point === scanRoot);
  const goal = vol ? vol.total_bytes - vol.available_bytes : 0;
  const share = goal && m ? Math.min(0.99, m.allocated_bytes / goal) : null;
  const phase = !scanning ? 3 : analyzing ? 2 : m ? 1 : 0;
  const slow = info?.os.os.includes("Windows") && !info.elevated;
  const changed = result?.data.changed;
  const bad = result && result.status !== "Completed";

  return (
    <>
      <Head title={s.title} hint={scanRoot ? plain(scanRoot) : s.hint}>
        {scanning ? (
          <>
            {!analyzing && <button onClick={() => pause(!paused)}>{paused ? s.resume : s.pause}</button>}
            <button onClick={() => ipc.cancelScan()}>{s.cancel}</button>
          </>
        ) : (
          <>
            {scanRoot && <button onClick={() => scan(scanRoot)}>{s.rescan}</button>}
            <button className={root ? "" : "primary"} onClick={pick}>
              {s.pick}
            </button>
            {root && result?.status !== "Cancelled" && (
              <button className="primary" onClick={() => go("cleanup")}>
                {t.dashboard.toCleanup}
              </button>
            )}
          </>
        )}
      </Head>
      {(status || error) && <p className="warn">{error || status}</p>}
      {scanning && (
        <div className="card">
          <ol className="steps">
            {s.phases.map((p, i) => (
              <li key={p} className={i < phase ? "done" : i === phase ? "now" : ""} aria-current={i === phase ? "step" : undefined}>
                {p}
              </li>
            ))}
          </ol>
          {paused && <p className="muted" role="status">{s.paused}</p>}
          <progress max={1} value={analyzing ? 1 : (share ?? undefined)} aria-label={s.running} />
          {m && (
            <div className="stats">
              {share !== null && <Stat label={s.read} value={`${Math.round((analyzing ? 1 : share) * 100)} %`} hint={s.ofUsed(b(m.allocated_bytes), b(goal))} tone="accent" />}
              <Stat label={s.files} value={n(m.files)} hint={s.dirs(n(m.dirs))} />
              <Stat label={s.elapsed} value={`${(m.elapsed_ms / 1000).toLocaleString(lang, { maximumFractionDigits: 0 })} s`} hint={s.rate(n(m.entries_per_sec))} />
            </div>
          )}
        </div>
      )}
      {!scanning && slow && (
        <div className="note">
          <span>{s.elevate}</span>
          <button onClick={elevate}>{t.tools.sysRestart}</button>
        </div>
      )}
      {!scanning && !bad && scanRoot && changed != null && (
        <div className="note">
          <span>{changed ? s.quick(n(changed)) : s.quickNone}</span>
          <button onClick={() => scan(scanRoot, true)}>{s.full}</button>
        </div>
      )}
      {bad && <p className="warn">{result.status === "Cancelled" ? s.cancelled : s.failed(result.data.error ? errorText(result.data.error) : "")}</p>}
      {!scanning && !root && !bad && (
        <Empty title={s.empty}>
          <p>{s.emptyHint}</p>
          <div className="actions">
            {info?.volumes.map((v) => (
              <button key={v.mount_point} onClick={() => scan(v.mount_point)}>
                {t.dashboard.scan(v.mount_point)}
              </button>
            ))}
          </div>
        </Empty>
      )}
      {root && <Analyzer key={`${result?.id}-${root.id}`} root={root} partial={result?.status === "Cancelled"} />}
      {root && m && (
        <p className="muted">
          {s.counts(n(m.files), n(m.dirs), n(m.skipped), n(m.errors))} · {s.sizes(b(m.logical_bytes), b(m.allocated_bytes))}
        </p>
      )}
      {!!result?.data.errors?.length && (
        <details>
          <summary>{s.inaccessible(result.data.errors.length)}</summary>
          <ul>
            {result.data.errors.slice(0, 50).map((e) => (
              <li key={e.path}>
                {plain(e.path)} <span className="muted">{e.message}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
