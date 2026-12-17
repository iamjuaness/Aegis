import { fmtBytes } from "../i18n";
import { useStore, useT } from "../store";

export function Dashboard() {
  const { info, scan, scanning } = useStore();
  const { t, lang } = useT();
  const d = t.dashboard;
  return (
    <>
      <h2>{d.title}</h2>
      <p className="muted">{d.hint}</p>
      <h3>{d.volumes}</h3>
      <div className="grid">
        {info?.volumes.map((v) => {
          const used = v.total_bytes - v.available_bytes;
          return (
            <div className="card" key={v.mount_point}>
              <strong>{v.mount_point}</strong> <span className="muted">{v.fs_type}</span>
              <progress value={used} max={v.total_bytes || 1} />
              <div className="muted">{d.usedOf(fmtBytes(used, lang), fmtBytes(v.total_bytes, lang))}</div>
              <button disabled={scanning} onClick={() => scan(v.mount_point)}>
                {d.scan}
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}
