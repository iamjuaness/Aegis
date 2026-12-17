import { Channel } from "../ipc";
import { useStore } from "../store";

export function Settings() {
  const { info, channel, update, status, setChannel, install } = useStore();
  return (
    <>
      <h2>Configuracion</h2>
      <p>
        Version {info?.version} · {info?.os.os} {info?.os.version} ({info?.os.arch}) · modelo v{info?.model_version}
      </p>
      <label>
        Canal de actualizaciones{" "}
        <select value={channel} onChange={(e) => setChannel(e.target.value as Channel)}>
          <option value="stable">Estable</option>
          <option value="beta">Beta</option>
          <option value="alpha">Alpha</option>
        </select>
      </label>
      {update && (
        <p>
          Nueva version {update.version} disponible. <button onClick={install}>Instalar y reiniciar</button>
        </p>
      )}
      {status && <p>{status}</p>}
    </>
  );
}
