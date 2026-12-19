import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { ipc, Row } from "../ipc";
import { useStore, useT } from "../store";
import { Analyzer, plain } from "./Analyzer";
import { Recommendations } from "./Recommendations";

export function Scan() {
  const { scanning, scanRoot, progress: m, result, status, scan } = useStore();
  const { t, lang } = useT();
  const s = t.scan;
  const n = (x: number) => fmtNum(x, lang);
  const [root, setRoot] = useState<Row | null>(null);
  // Ask the backend: its tree outlives a page reload. No tree gives an error.
  useEffect(() => {
    setRoot(null);
    if (!scanning) ipc.roots().then((r) => setRoot(r[0] ?? null), () => setRoot(null));
  }, [result, scanning]);

  const pick = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") scan(dir);
  };

  return (
    <>
      <div className="scanbar">
        <button className="primary" disabled={scanning} onClick={pick}>
          {s.pick}
        </button>
        {scanRoot && !scanning && <button onClick={() => scan(scanRoot)}>{s.rescan}</button>}
        {scanning && <button onClick={() => ipc.cancelScan()}>{s.cancel}</button>}
        {scanRoot && <strong>{scanRoot}</strong>}
        {m && (
          <span className="muted">
            {s.counts(n(m.files), n(m.dirs), n(m.skipped), n(m.errors))} · {s.sizes(fmtBytes(m.logical_bytes, lang), fmtBytes(m.allocated_bytes, lang))} ·{" "}
            {s.speed((m.elapsed_ms / 1000).toLocaleString(lang, { maximumFractionDigits: 1 }), n(m.entries_per_sec))}
          </span>
        )}
      </div>
      {status && <p>{status}</p>}
      {scanning && <p>{s.running}</p>}
      {result && result.status !== "Completed" && (
        <p>{result.status === "Cancelled" ? s.cancelled : s.failed(result.data.error ?? "")}</p>
      )}
      {!scanning && !root && !result && <p className="muted">{t.recs.noScan}</p>}
      {root && (
        <Analyzer
          key={`${result?.id}-${root.id}`}
          root={root}
          partial={result?.status === "Cancelled"}
          cleanup={result?.status === "Completed" ? <Recommendations embedded /> : undefined}
        />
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
