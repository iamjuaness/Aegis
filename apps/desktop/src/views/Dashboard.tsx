import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { LineChart } from "../chart";
import { CatStat, Finding, ipc, OperationRow, Report, Snapshot, Volume } from "../ipc";
import { useStore, useT } from "../store";
import { Badge, CAT_ORDER, catColor, Head, plain, PurgeStatus, SAFETY_TONE, Stat, useFormat } from "../ui";

const same = (a: string, b: string) => plain(a).toLowerCase() === plain(b).toLowerCase();

/** Capacity, what fills the disk, what can go, and how it changes. */
export function Dashboard() {
  const { info, scan, scanning, result, rev, purged, go } = useStore();
  const { t, lang } = useT();
  const { b, n } = useFormat();
  const d = t.dashboard;
  const [mount, setMount] = useState("");
  const [cats, setCats] = useState<CatStat[] | null>(null);
  const [scanned, setScanned] = useState("");
  const [report, setReport] = useState<Report | null>(null);
  const [snaps, setSnaps] = useState<Snapshot[]>([]);
  const [held, setHeld] = useState<OperationRow[]>([]);

  useEffect(() => {
    ipc.snapshots(null).then(setSnaps, () => {});
  }, [result]);
  useEffect(() => {
    ipc.quarantines().then(setHeld, () => {});
  }, [rev, purged]);
  // The backend keeps the tree of the last scan. No tree gives an error: then nothing shows.
  useEffect(() => {
    setCats(null);
    setReport(null);
    if (scanning) return;
    ipc.roots().then(
      ([r]) => {
        if (!r) return;
        setScanned(r.name);
        ipc.stats(r.id).then((s) => setCats(s.categories), () => {});
        ipc.recommendations().then(setReport, () => {});
      },
      () => {},
    );
  }, [scanning, result, rev]);

  const volumes = info?.volumes ?? [];
  // The volume of the last scan first: the other cards are about it.
  const home = volumes.find((v) => scanned && plain(scanned).toLowerCase().startsWith(v.mount_point.toLowerCase())) ?? volumes.find((v) => snaps[0] && same(v.mount_point, snaps[0].root)) ?? volumes[0];
  const vol = volumes.find((v) => v.mount_point === mount) ?? home;
  if (!vol) return <Head title={d.title} hint={d.hint} />;
  const mine = vol === home;
  const used = vol.total_bytes - vol.available_bytes;
  const free = mine && report ? Math.min(report.totals.recommended, used) : null;
  const pct = (x: number) => (vol.total_bytes ? (x / vol.total_bytes) * 100 : 0);
  const heldBytes = held.reduce((a, r) => a + r.bytes, 0);
  const top: Finding[] = [...(report?.findings ?? [])].filter((f) => f.recommended).sort((x, y) => y.reclaimable - x.reclaimable).slice(0, 5);
  const trend = snaps.filter((s) => same(s.root, vol.mount_point) && s.volume_total > 0).slice(0, 30).reverse();
  const shown = (cats ?? []).filter((c) => c.allocated > 0);
  const total = shown.reduce((a, c) => a + c.allocated, 0) || 1;
  const pick = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") scan(dir);
  };
  const low = pct(vol.available_bytes) < 10;

  return (
    <>
      <Head title={d.title} hint={d.hint}>
        <button disabled={scanning} onClick={pick}>
          {t.scan.pick}
        </button>
        <button className="primary" disabled={scanning} onClick={() => scan(vol.mount_point)}>
          {d.scan(vol.mount_point)}
        </button>
      </Head>
      <PurgeStatus />

      <section className="card">
        {volumes.length > 1 && (
          <div className="tabs" role="group" aria-label={d.volumes}>
            {volumes.map((v: Volume) => (
              <button key={v.mount_point} className={v === vol ? "active" : ""} aria-pressed={v === vol} onClick={() => setMount(v.mount_point)}>
                {v.mount_point}
              </button>
            ))}
          </div>
        )}
        <div className="stats">
          <Stat label={d.free} value={b(vol.available_bytes)} hint={d.pct(pct(vol.available_bytes).toFixed(0))} />
          <Stat label={d.used} value={b(used)} hint={d.pct(pct(used).toFixed(0))} />
          <Stat label={d.total} value={b(vol.total_bytes)} hint={vol.fs_type} />
          <Stat label={d.reclaimable} value={free === null ? "–" : b(free)} hint={free === null ? d.reclaimableUnknown : d.reclaimableHint} tone="accent" />
        </div>
        <div className="meter" role="img" aria-label={d.usedOf(b(used), b(vol.total_bytes))}>
          <span style={{ width: `${pct(used - (free ?? 0))}%`, background: low ? "var(--bad)" : "var(--fill)" }} />
          {!!free && <span className="hatch" style={{ width: `${pct(free)}%` }} />}
        </div>
        <div className="legend">
          <span>
            <i style={{ background: low ? "var(--bad)" : "var(--fill)" }} /> {d.used}
          </span>
          {!!free && (
            <span>
              <i className="hatch" /> {d.reclaimable}
            </span>
          )}
          <span>
            <i className="track" /> {d.free}
          </span>
        </div>
        {low && (
          <p>
            <Badge tone="bad">{d.low}</Badge>
          </p>
        )}
      </section>

      <div className="cols">
        <section className="card">
          <h3>{d.categories}</h3>
          {shown.length === 0 || !mine ? (
            <p className="muted">{scanning ? t.scan.running : d.needScan}</p>
          ) : (
            <>
              <div className="segments" aria-hidden>
                {CAT_ORDER.map((k) => shown.find((c) => c.category === k)).map(
                  (c) => c && <span key={c.category} style={{ flexGrow: c.allocated / total, background: catColor(c.category) }} title={`${t.analyzer.category[c.category]} · ${b(c.allocated)}`} />,
                )}
              </div>
              <ul className="rows">
                {[...shown]
                  .sort((x, y) => y.allocated - x.allocated)
                  .map((c) => (
                    <li key={c.category}>
                      <i className="swatch" style={{ background: catColor(c.category) }} />
                      <span>{t.analyzer.category[c.category]}</span>
                      <span className="muted num">{((c.allocated / total) * 100).toLocaleString(lang, { maximumFractionDigits: 1 })} %</span>
                      <b className="num">{b(c.allocated)}</b>
                    </li>
                  ))}
              </ul>
              <button onClick={() => go("scan")}>{d.toStorage}</button>
            </>
          )}
        </section>

        <section className="card">
          <h3>{d.top}</h3>
          {top.length === 0 || !mine ? (
            <p className="muted">{report && mine ? d.nothing : d.needScan}</p>
          ) : (
            <>
              <ul className="rows top">
                {top.map((f) => (
                  <li key={f.node}>
                    <Badge tone={SAFETY_TONE[f.safety]}>{t.recs.safety[f.safety]}</Badge>
                    <span className="cut" title={plain(f.path)}>
                      {f.name[lang]}
                      <small className="muted cut">{plain(f.path)}</small>
                    </span>
                    <b className="num">{b(f.reclaimable)}</b>
                  </li>
                ))}
              </ul>
              <button className="primary" onClick={() => go("cleanup")}>
                {d.toCleanup}
              </button>
            </>
          )}
        </section>

        <section className="card">
          <h3>{d.trend(vol.mount_point)}</h3>
          {trend.length < 2 ? (
            <p className="muted">{d.trendEmpty}</p>
          ) : (
            <>
              <LineChart label={d.trend(vol.mount_point)} series={[{ name: d.used, color: "var(--c-images)", pts: trend.map((s) => [s.taken_at, s.volume_total - s.volume_free]) }]} />
              <button onClick={() => go("insights")}>{d.toInsights}</button>
            </>
          )}
        </section>

        <section className="card">
          <h3>{d.last}</h3>
          {snaps.length === 0 ? (
            <p className="muted">{d.lastEmpty}</p>
          ) : (
            <ul className="rows">
              {snaps.slice(0, 5).map((s) => (
                <li key={s.id}>
                  <span className="cut" title={plain(s.root)}>
                    {plain(s.root)}
                    <small className="muted">{new Date(s.taken_at * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" })}</small>
                  </span>
                  <span className="muted num">{d.files(n(s.files))}</span>
                  <b className="num">{b(s.bytes)}</b>
                </li>
              ))}
            </ul>
          )}
          {held.length > 0 && (
            <div className="note">
              <span>{d.held(b(heldBytes), n(held.length))}</span>
              <button onClick={() => go("quarantine")}>{d.toQuarantine}</button>
            </div>
          )}
        </section>
      </div>
    </>
  );
}
