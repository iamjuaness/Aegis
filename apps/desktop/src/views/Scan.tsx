import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { ipc, Row } from "../ipc";
import { useStore, useT } from "../store";
import { Analyzer, plain } from "./Analyzer";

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
      <h2>{s.title}</h2>
      <p>
        <button className="primary" disabled={scanning} onClick={pick}>
          {s.pick}
        </button>{" "}
        {scanning && <button onClick={() => ipc.cancelScan()}>{s.cancel}</button>}
      </p>
      {scanRoot && <p className="muted">{scanRoot}</p>}
      {status && <p>{status}</p>}
      {m && (
        <div className="card">
          <div>{s.counts(n(m.files), n(m.dirs), n(m.skipped), n(m.errors))}</div>
          <div>{s.sizes(fmtBytes(m.logical_bytes, lang), fmtBytes(m.allocated_bytes, lang))}</div>
          <div className="muted">{s.speed((m.elapsed_ms / 1000).toLocaleString(lang, { maximumFractionDigits: 1 }), n(m.entries_per_sec))}</div>
        </div>
      )}
      {scanning && <p>{s.running}</p>}
      {result && (
        <p>
          {result.status === "Completed"
            ? s.done
            : result.status === "Cancelled"
              ? s.cancelled
              : s.failed(result.data.error ?? "")}
        </p>
      )}
      {root && <Analyzer key={`${result?.id}-${root.id}`} root={root} partial={result?.status === "Cancelled"} />}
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
