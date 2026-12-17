import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { Duplicates, ipc, ToolsStatus } from "../ipc";
import { useT } from "../store";
import { plain } from "./Analyzer";

const MB = 1024 * 1024;
const MIN_SIZES = [1, 10, 100, 1024];
const WINDOWS = navigator.userAgent.includes("Windows");

/** Stage 5 providers that are not a folder of the scan: trash, Docker and duplicates. */
export function Tools() {
  const { t, lang } = useT();
  const s = t.tools;
  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  const [status, setStatus] = useState<ToolsStatus | null>(null);
  const [busy, setBusy] = useState("");
  const [msg, setMsg] = useState("");
  const load = useCallback(() => {
    ipc.toolsStatus().then(setStatus, (e) => setMsg(String(e)));
  }, []);
  useEffect(load, [load]);

  const act = async (key: string, question: string, f: () => Promise<string>) => {
    if (!(await ask(question, { kind: "warning" }))) return;
    setBusy(key);
    try {
      setMsg(await f());
    } catch (e) {
      setMsg(String(e));
    }
    setBusy("");
    load();
  };
  const trash = status?.trash;
  const docker = status?.docker;

  return (
    <>
      <h2>{s.title}</h2>
      <p className="muted">{s.hint}</p>
      <p>
        <button onClick={load} disabled={busy !== ""}>
          {s.refresh}
        </button>
      </p>
      {msg && <p>{msg}</p>}

      <div className="card">
        <h3>{WINDOWS ? s.trashWin : s.trashLinux}</h3>
        {status?.trash_error && <p className="warn">{status.trash_error}</p>}
        {trash && <p>{s.trashSize(b(trash.bytes), n(trash.files))}</p>}
        <button
          disabled={!trash || trash.files === 0 || busy !== ""}
          onClick={() =>
            act("trash", s.trashAsk, async () => {
              const o = await ipc.emptyTrash();
              return s.trashDone(b(o.bytes), n(o.files));
            })
          }
        >
          {s.trashEmpty}
        </button>
      </div>

      <div className="card">
        <h3>{s.docker}</h3>
        {docker && !docker.installed && <p className="muted">{s.dockerMissing}</p>}
        {docker?.installed && docker.build_cache === null && (
          <>
            <p className="warn">{s.dockerDown}</p>
            {docker.error && <p className="muted rel">{docker.error}</p>}
          </>
        )}
        {docker?.build_cache != null && (
          <>
            <p>{b(docker.build_cache)}</p>
            <p className="muted">{s.dockerInfo}</p>
            <button
              disabled={docker.build_cache === 0 || busy !== ""}
              onClick={() =>
                act("docker", s.dockerAsk, async () => {
                  const o = await ipc.dockerPrune();
                  return s.dockerDone(b(o.bytes));
                })
              }
            >
              {s.dockerPrune}
            </button>
          </>
        )}
      </div>

      <DuplicatesCard />
    </>
  );
}

function DuplicatesCard() {
  const { t, lang } = useT();
  const s = t.tools;
  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  const [min, setMin] = useState(10);
  const [running, setRunning] = useState(false);
  const [res, setRes] = useState<Duplicates | null>(null);
  const [err, setErr] = useState("");

  const find = async () => {
    setRunning(true);
    setErr("");
    setRes(null);
    try {
      setRes(await ipc.findDuplicates(min * MB));
    } catch (e) {
      setErr(String(e).includes("no scan results") ? s.dupsNeedScan : String(e));
    }
    setRunning(false);
  };

  return (
    <div className="card">
      <h3>{s.dups}</h3>
      <p className="muted">{s.dupsInfo}</p>
      <p>
        <label>
          {s.dupsMin}{" "}
          <select value={min} disabled={running} onChange={(e) => setMin(Number(e.target.value))}>
            {MIN_SIZES.map((m) => (
              <option key={m} value={m}>
                {b(m * MB)}
              </option>
            ))}
          </select>
        </label>{" "}
        {running ? (
          <button onClick={() => ipc.cancelDuplicates()}>{s.dupsStop}</button>
        ) : (
          <button onClick={find}>{s.dupsFind}</button>
        )}
      </p>
      {running && <p className="muted">{s.dupsRunning}</p>}
      {err && <p className="warn">{err}</p>}
      {res && (
        <>
          <p>
            <strong>{res.total_groups ? s.dupsSummary(n(res.total_groups), b(res.wasted)) : s.dupsNone}</strong>
          </p>
          {res.cancelled && <p className="warn">{s.dupsCancelled}</p>}
          {res.errors > 0 && <p className="muted">{s.dupsErrors(n(res.errors))}</p>}
          {res.groups.length < res.total_groups && <p className="muted">{s.dupsMore(n(res.groups.length))}</p>}
          {res.groups.map((g, i) => (
            <details key={i} className="finding">
              <summary>
                <span className="size">{b(g.size * (g.paths.length - 1))}</span>
                <span>{s.dupsGroup(g.paths.length, b(g.size))}</span>
                <span className="muted path">{plain(g.paths[0])}</span>
              </summary>
              <ul>
                {g.paths.map((p) => (
                  <li key={p}>
                    <button onClick={() => ipc.reveal(p).catch((e) => setErr(String(e)))}>{s.show}</button>{" "}
                    {plain(p)}
                  </li>
                ))}
              </ul>
            </details>
          ))}
        </>
      )}
    </div>
  );
}
