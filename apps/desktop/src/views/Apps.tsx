import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Apps as Data, errorText, Finding, InstalledApp, ipc, Plan } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, Empty, Head, plain, PurgeStatus, Stat, useFormat } from "../ui";

const WINDOWS = navigator.userAgent.includes("Windows");
// Same rules as in aegis-application: the general one and the ones of the catalog.
const isLeftover = (f: Finding) => f.rule === "deep.leftover" || f.evidence.some((e) => e.kind === "app_not_found");
const dataOf = (a: InstalledApp) => a.data.reduce((s, d) => s + d.allocated, 0);
const total = (a: InstalledApp) => (a.size ?? 0) + dataOf(a);
type Sort = "total" | "data" | "name";

/** Installed programs, the space that they use, and what removed programs left. */
export function Apps() {
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const s = t.apps;
  const { go, rev, result, scanning, direct } = useStore();
  const [data, setData] = useState<Data | null>(null);
  const [left, setLeft] = useState<Finding[]>([]);
  const [msg, setMsg] = useState("");
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<Sort>("total");
  // The program whose uninstaller has its own window now, or whose package Windows removes.
  const [started, setStarted] = useState<InstalledApp | null>(null);
  const [busy, setBusy] = useState("");

  const load = useCallback(() => {
    if (!WINDOWS || scanning) return;
    ipc.apps().then(setData, (e) => setMsg(String(e)));
    // Without a scan there is no report, and that is not an error here.
    ipc.recommendations().then((r) => setLeft(r.findings.filter(isLeftover)), () => setLeft([]));
  }, [scanning]);
  useEffect(load, [load, rev, result]);
  // The user comes back from the window of the uninstaller.
  useEffect(() => {
    if (!started) return;
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [started, load]);

  const uninstall = async (a: InstalledApp) => {
    setMsg("");
    const text = [s.uninstallAsk(a.name), a.store ? s.uninstallStore : s.uninstallWindow, a.needed ? s.needed : ""].filter(Boolean).join("\n\n");
    if (!(await ask(text, { kind: "warning" }))) return;
    setBusy(a.id);
    try {
      await ipc.uninstall(a.id);
      setStarted(a);
    } catch (e) {
      setMsg(s.uninstallFailed(a.name, String(e)));
    }
    setBusy("");
    load();
  };

  const list = useMemo(() => {
    const text = search.trim().toLowerCase();
    return (data?.apps ?? [])
      .filter((a) => !text || `${a.name} ${a.publisher}`.toLowerCase().includes(text))
      .sort((x, y) => Number(y.gone) - Number(x.gone) || (sort === "name" ? 0 : sort === "data" ? dataOf(y) - dataOf(x) : total(y) - total(x)) || x.name.localeCompare(y.name, lang));
  }, [data, search, sort, lang]);

  if (!WINDOWS)
    return (
      <>
        <Head title={s.title} hint={s.hint} />
        <Empty title={s.onlyWindows}>
          <p>{s.onlyWindowsHint}</p>
        </Empty>
      </>
    );
  const all = data?.apps.filter((a) => !a.gone) ?? [];
  const ended = started && data && !all.some((a) => a.id === started.id);
  const sum = (f: (a: InstalledApp) => number) => all.reduce((x, a) => x + f(a), 0);
  return (
    <>
      <Head title={s.title} hint={s.hint}>
        <button onClick={load}>{t.recs.refresh}</button>
        <button title={s.uninstallHint} onClick={() => ipc.uninstallList().catch((e) => setMsg(String(e)))}>
          {s.uninstall}
        </button>
      </Head>
      {msg && <p className="warn">{msg}</p>}
      {started && (
        <p className="note" role="status">
          {ended ? s.uninstalled(started.name) : s.uninstalling(started.name)}
        </p>
      )}
      {!data ? (
        !msg && <div className="skeleton" role="status" aria-label={s.title} />
      ) : (
        <>
          <div className="stats">
            <Stat label={s.count} value={n(all.length)} />
            <Stat label={s.size} value={b(sum((a) => a.size ?? 0))} hint={s.sizeHint} />
            {data.scanned && <Stat label={s.data} value={b(sum(dataOf))} hint={s.dataHint} />}
          </div>
          {data.scanned ? (
            <div className="card">
              <h3>{s.left}</h3>
              {left.length === 0 ? (
                <p className="muted">{s.leftNone}</p>
              ) : (
                <>
                  <p>{s.leftHint(n(left.length), b(left.reduce((x, f) => x + f.reclaimable, 0)))}</p>
                  <Folders at="left" list={left.map((f) => ({ node: f.node, path: f.path, size: f.reclaimable, removable: true }))} preview={(nodes) => ipc.cleanupPreview(nodes, "quarantine")} />
                </>
              )}
              {/* The program of the result can leave the list with its last folder. */}
              {direct && !data.apps.some((a) => a.id === direct.at) && <DirectStatus />}
            </div>
          ) : (
            <div className="note">
              <span>{s.noScan}</span>
              <button onClick={() => go("scan")}>{s.toScan}</button>
            </div>
          )}
          <section className="group">
            <h3>{s.list}</h3>
            <div className="filters">
              <input type="search" placeholder={s.search} aria-label={s.search} value={search} onChange={(e) => setSearch(e.target.value)} />
              <select value={sort} aria-label={s.sort} onChange={(e) => setSort(e.target.value as Sort)}>
                {(Object.keys(s.sorts) as Sort[]).map((k) => (
                  <option key={k} value={k}>
                    {s.sorts[k]}
                  </option>
                ))}
              </select>
            </div>
            {list.length === 0 && <p className="muted">{s.none}</p>}
            {list.map((a) => (
              <Item key={a.id} a={a} scanned={data.scanned} busy={busy} onUninstall={uninstall} />
            ))}
          </section>
        </>
      )}
    </>
  );
}

type Folder = { node: number; path: string; size: number; removable: boolean };
type FoldersProps = {
  /** Name of the list: its result stays in it. */
  at: string;
  list: Folder[];
  /** What the user loses, for the confirmation. */
  caution?: string;
  preview: (nodes: number[]) => Promise<Plan>;
};

/** Data folders. The user deletes one or many here, without a plan page. */
function Folders({ at, list, caution, preview }: FoldersProps) {
  const { t } = useT();
  const { b, n } = useFormat();
  const s = t.apps;
  const { cleaning, purging, cleanDirect, locateNode } = useStore();
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [msg, setMsg] = useState("");
  const [asking, setAsking] = useState(false);
  const off = asking || cleaning || purging !== null;
  const size = (l: Folder[]) => b(l.reduce((x, f) => x + f.size, 0));
  const can = list.filter((f) => f.removable);
  const chosen = can.filter((f) => sel.has(f.node));
  const set = (nodes: number[], on: boolean) =>
    setSel((old) => {
      const x = new Set(old);
      nodes.forEach((k) => (on ? x.add(k) : x.delete(k)));
      return x;
    });

  const run = async (l: Folder[], forGood: boolean) => {
    setMsg("");
    setAsking(true);
    try {
      const names = l.slice(0, 8).map((f) => plain(f.path)).join("\n") + (l.length > 8 ? `\n+ ${n(l.length - 8)}` : "");
      const text = [s.leftAsk(l.length, size(l)), names, caution].filter(Boolean).join("\n\n");
      if (forGood && !(await ask(text, { kind: "warning" }))) return;
      const plan = await preview(l.map((f) => f.node));
      await cleanDirect(plan.id, at, forGood);
      setSel(new Set());
    } catch (e) {
      setMsg(String(e));
    } finally {
      setAsking(false);
    }
  };
  return (
    <>
      <ul className="folders pick">
        {list.map((f) => (
          <li key={f.node}>
            <label>
              <input type="checkbox" disabled={off || !f.removable} checked={sel.has(f.node)} onChange={(e) => set([f.node], e.target.checked)} /> <b>{b(f.size)}</b> {plain(f.path)}
            </label>{" "}
            <button onClick={() => locateNode(f.node)}>{t.recs.locate}</button> <button onClick={() => ipc.reveal(f.path).catch(() => {})}>{t.recs.reveal}</button>{" "}
            {f.removable && (
              <button className="danger" disabled={off} onClick={() => run([f], true)}>
                {t.quarantine.purge}
              </button>
            )}
          </li>
        ))}
      </ul>
      {can.length > 0 && (
        <p>
          <button disabled={off} onClick={() => set(can.map((f) => f.node), chosen.length < can.length)}>
            {chosen.length < can.length ? s.selectAll : t.recs.selectNone}
          </button>{" "}
          <button className="danger" disabled={off || !chosen.length} onClick={() => run(chosen, true)}>
            {s.leftDelete(n(chosen.length), size(chosen))}
          </button>{" "}
          <button disabled={off || !chosen.length} onClick={() => run(chosen, false)}>
            {s.leftMove}
          </button>
        </p>
      )}
      {msg && <p className="warn">{msg}</p>}
    </>
  );
}

/** Progress and real result of the last direct cleanup. */
function DirectStatus() {
  const { t } = useT();
  const { b, n } = useFormat();
  const { direct, cleaning, cleanError } = useStore();
  if (!direct) return null;
  if (cleaning) return <p role="status">{t.clean.running}</p>;
  const { result: r, forGood } = direct;
  const bad = r?.ops.filter((o) => o.reason || o.error || o.outcome.failed > 0) ?? [];
  return (
    <>
      {cleanError && <p className="warn">{cleanError}</p>}
      {r?.error && <p className="warn">{errorText(r.error)}</p>}
      {forGood ? <PurgeStatus /> : r && r.files > 0 && <p role="status">{t.clean.moved(b(r.bytes), n(r.files))}</p>}
      {bad.map((o) => (
        <p className="warn" key={o.id}>
          {plain(o.target)}: {o.reason ? t.clean.deny[o.reason] : (o.error ?? t.clean.failed(n(o.outcome.failed)))}
        </p>
      ))}
    </>
  );
}

type ItemProps = { a: InstalledApp; scanned: boolean; busy: string; onUninstall: (a: InstalledApp) => void };
function Item({ a, scanned, busy, onUninstall }: ItemProps) {
  const { t } = useT();
  const { b } = useFormat();
  const s = t.apps;
  const here = useStore((x) => x.direct?.at === a.id);
  const show = (path: string) => <button onClick={() => ipc.reveal(path).catch(() => {})}>{t.recs.reveal}</button>;
  const inMap = (node: number) => <button onClick={() => useStore.getState().locateNode(node)}>{t.recs.locate}</button>;
  const data = dataOf(a);
  const size = a.size === null ? s.unknown : `${a.measured ? "" : "≈ "}${b(a.size)}`;
  return (
    <details className="finding" open={a.gone || undefined}>
      <summary>
        {a.gone && <Badge tone="off">{s.gone}</Badge>}
        <span className="path">
          <strong>{a.name}</strong> <span className="muted">{[a.version, a.store ? s.store : a.publisher].filter(Boolean).join(" · ")}</span>
        </span>
        {data > 0 && (
          <span className="muted">
            {s.data}: {b(data)}
          </span>
        )}
        <span className="size">{a.size === null && data > 0 ? b(data) : a.size === null ? s.unknown : b(total(a))}</span>
      </summary>
      {a.can_uninstall && (
        <p>
          <button className="danger" disabled={!!busy} onClick={() => onUninstall(a)}>
            {busy === a.id ? s.working : s.uninstallOne}
          </button>
        </p>
      )}
      {!a.can_uninstall && !a.gone && <p className="muted">{s.noUninstaller}</p>}
      {!a.gone && (
        <dl className="meta">
          <dt>{s.program}</dt>
          <dd>
            {size}
            {a.size !== null && !a.measured && <div className="muted">{s.declared}</div>}
          </dd>
          {a.path && (
            <>
              <dt>{s.folder}</dt>
              <dd>
                {plain(a.path)} {show(a.path)} {a.node !== null && inMap(a.node)}
              </dd>
            </>
          )}
        </dl>
      )}
      {scanned && a.data.length === 0 && <p className="muted">{s.noData}</p>}
      {a.data.length > 0 && (
        <>
          <h4>{s.dataList}</h4>
          <Folders
            at={a.id}
            list={a.data.map((d) => ({ node: d.node, path: d.path, size: d.allocated, removable: d.removable }))}
            caution={a.gone ? undefined : s.dataAsk}
            preview={ipc.appDataPreview}
          />
          {a.data.some((d) => d.removable) && <p className="muted">{s.dataNote}</p>}
          {a.data.some((d) => !d.removable) && <p className="muted">{a.store ? s.keptStore : s.kept}</p>}
        </>
      )}
      {here && <DirectStatus />}
    </details>
  );
}
