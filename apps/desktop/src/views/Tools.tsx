import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { fmtBytes, fmtNum } from "../i18n";
import { Duplicates, ipc, SystemStatus, ToolsStatus } from "../ipc";
import { useStore, useT } from "../store";
import { Head, plain } from "../ui";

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
    useStore.getState().refreshInfo();
  };
  const trash = status?.trash;
  const docker = status?.docker;

  return (
    <>
      <Head title={s.title} hint={s.hint} />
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

      {WINDOWS && <SystemCard disabled={busy !== ""} />}

      <DuplicatesCard />
    </>
  );
}

/** Deep clean: fixed Windows system folders. Cleaning needs administrator rights. */
function SystemCard({ disabled }: { disabled: boolean }) {
  const { t, lang } = useT();
  const s = t.tools;
  const b = (n: number) => fmtBytes(n, lang);
  const n = (x: number) => fmtNum(x, lang);
  const [st, setSt] = useState<SystemStatus | null>(null);
  const [busy, setBusy] = useState("");
  const [msg, setMsg] = useState("");
  const load = useCallback(() => {
    ipc.systemStatus().then(setSt, (e) => setMsg(String(e)));
  }, []);
  useEffect(load, [load]);

  const restart = async () => {
    if (!(await ask(s.sysRestartAsk, { kind: "warning" }))) return;
    ipc.restartElevated().catch((e) => setMsg(String(e)));
  };
  const clean = async (id: string, name: string, tool: boolean) => {
    if (!(await ask(tool ? s.sysToolAsk : s.sysAsk(name), { kind: "warning" }))) return;
    setBusy(id);
    setMsg(tool ? s.sysToolRunning : "");
    try {
      const o = await ipc.systemClean(id);
      setMsg(tool ? s.sysToolDone(b(o.bytes)) : s.sysDone(b(o.bytes), n(o.files), n(o.failed)));
    } catch (e) {
      setMsg(String(e));
    }
    setBusy("");
    load();
    useStore.getState().refreshInfo();
  };

  return (
    <div className="card">
      <h3>{s.sys}</h3>
      <p className="muted">{s.sysInfo}</p>
      {st &&
        (st.elevated ? (
          <p>{s.sysElevated}</p>
        ) : (
          <p>
            <span className="warn">{s.sysNeedAdmin}</span> <button onClick={restart}>{s.sysRestart}</button>
          </p>
        ))}
      {msg && <p>{msg}</p>}
      {st?.items.map((it) => (
        <div key={it.id} className="finding" style={{ display: "flex", gap: 12, alignItems: "center" }}>
          <div style={{ flex: 1, minWidth: 0 }}>
            <strong>{lang === "es" ? it.es : it.en}</strong>{" "}
            <span className="muted">
              {!it.present ? s.sysMissing : it.tool ? s.sysToolSize : `${b(it.bytes)} · ${n(it.files)}`}
            </span>
            <div className="muted">{lang === "es" ? it.info_es : it.info_en}</div>
            <div className="muted rel">{plain(it.path)}</div>
          </div>
          <button
            disabled={!st.elevated || !it.present || (it.files === 0 && !it.tool) || disabled || busy !== ""}
            onClick={() => clean(it.id, lang === "es" ? it.es : it.en, it.tool)}
          >
            {s.sysClean}
          </button>
        </div>
      ))}
    </div>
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
      setErr(String(e));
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
