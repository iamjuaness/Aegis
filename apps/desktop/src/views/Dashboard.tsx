import { fmtBytes } from "../i18n";
import { useStore, useT } from "../store";

const R = 40;
const C = 2 * Math.PI * R;

/** Ring that shows the used share of a volume. The color warns when the volume is almost full. */
function Ring({ pct }: { pct: number }) {
  const color = pct >= 90 ? "var(--bad)" : pct >= 75 ? "var(--warn)" : "var(--accent)";
  return (
    <div className="ring" role="img" aria-label={`${pct}%`}>
      <svg viewBox="0 0 100 100">
        <circle className="bg" cx="50" cy="50" r={R} />
        <circle className="fg" cx="50" cy="50" r={R} stroke={color} strokeDasharray={C} strokeDashoffset={C * (1 - pct / 100)} />
      </svg>
      <b>{pct}%</b>
    </div>
  );
}

export function Dashboard() {
  const { info, scan, scanning } = useStore();
  const { t, lang } = useT();
  const d = t.dashboard;
  return (
    <>
      <div className="hero">
        <h2>{d.title}</h2>
        <p className="muted">{d.hint}</p>
      </div>
      <h3>{d.volumes}</h3>
      <div className="grid">
        {info?.volumes.map((v) => {
          const used = v.total_bytes - v.available_bytes;
          const pct = v.total_bytes ? Math.round((used / v.total_bytes) * 100) : 0;
          return (
            <div className="card volume" key={v.mount_point}>
              <Ring pct={pct} />
              <div>
                <div className="name">
                  {v.mount_point} <span className="muted">{v.fs_type}</span>
                </div>
                <div className="muted">{d.usedOf(fmtBytes(used, lang), fmtBytes(v.total_bytes, lang))}</div>
                <div className="muted">{d.free(fmtBytes(v.available_bytes, lang))}</div>
                <div className="actions">
                  <button className="primary" disabled={scanning} onClick={() => scan(v.mount_point)}>
                    {d.scan}
                  </button>
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </>
  );
}
