import { open } from "@tauri-apps/plugin-dialog";
import { ipc } from "../ipc";
import { useStore } from "../store";

const mb = (n: number) => `${(n / 1024 ** 2).toFixed(1)} MB`;

export function Scan() {
  const { scanning, scanRoot, progress: m, result, status, scan } = useStore();

  const pick = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") scan(dir);
  };

  return (
    <>
      <h2>Analisis</h2>
      <p>
        <button disabled={scanning} onClick={pick}>
          Elegir carpeta...
        </button>{" "}
        {scanning && <button onClick={() => ipc.cancelScan()}>Cancelar</button>}
      </p>
      {scanRoot && <p className="muted">{scanRoot}</p>}
      {status && <p>{status}</p>}
      {m && (
        <div className="card">
          <div>
            {m.files.toLocaleString()} archivos · {m.dirs.toLocaleString()} carpetas · {m.skipped} omitidos · {m.errors} errores
          </div>
          <div>
            Tamano logico {mb(m.logical_bytes)} · asignado {mb(m.allocated_bytes)}
          </div>
          <div className="muted">
            {(m.elapsed_ms / 1000).toFixed(1)} s · {m.entries_per_sec.toLocaleString()} entradas/s
          </div>
        </div>
      )}
      {scanning && <p>Analizando...</p>}
      {result && (
        <p>
          {result.status === "Completed" ? "Analisis completo." : result.status === "Cancelled" ? "Analisis cancelado." : `Fallo: ${result.data.error}`}
        </p>
      )}
      {!!result?.data.errors?.length && (
        <details>
          <summary>Rutas inaccesibles ({result.data.errors.length})</summary>
          <ul>
            {result.data.errors.slice(0, 50).map((e) => (
              <li key={e.path}>
                {e.path} <span className="muted">{e.message}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
