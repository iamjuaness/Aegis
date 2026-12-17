import { useStore } from "../store";

const gb = (n: number) => `${(n / 1024 ** 3).toFixed(1)} GB`;

export function Dashboard() {
  const { info, scan, scanning } = useStore();
  return (
    <>
      <h2>Panel</h2>
      <p className="muted">Aun no hay analisis. El escaneo llega en la Etapa 1.</p>
      <h3>Volumenes</h3>
      <div className="grid">
        {info?.volumes.map((v) => {
          const used = v.total_bytes - v.available_bytes;
          return (
            <div className="card" key={v.mount_point}>
              <strong>{v.mount_point}</strong> <span className="muted">{v.fs_type}</span>
              <progress value={used} max={v.total_bytes || 1} />
              <div className="muted">
                {gb(used)} usados de {gb(v.total_bytes)}
              </div>
              <button disabled={scanning} onClick={() => scan(v.mount_point)}>
                Analizar
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}
