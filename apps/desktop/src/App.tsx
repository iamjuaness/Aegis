import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";

type Channel = "stable" | "beta" | "alpha";
type UpdateInfo = { version: string; notes: string | null };

// El canal por defecto sale de la version instalada (0.2.0-beta.1 -> beta).
const channelOf = (v: string): Channel => (v.includes("alpha") ? "alpha" : v.includes("beta") ? "beta" : "stable");

export function App() {
  const [version, setVersion] = useState("");
  const [channel, setChannel] = useState<Channel>("stable");
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [status, setStatus] = useState("");

  const check = async (ch: Channel) => {
    try {
      setUpdate(await invoke<UpdateInfo | null>("check_update", { channel: ch }));
    } catch (e) {
      setStatus(`No se pudo buscar actualizaciones: ${e}`);
    }
  };

  useEffect(() => {
    getVersion().then((v) => {
      const ch = (localStorage.getItem("channel") as Channel) ?? channelOf(v);
      setVersion(v);
      setChannel(ch);
      check(ch); // busqueda automatica al abrir la app
    });
  }, []);

  const install = async () => {
    setStatus("Descargando e instalando...");
    try {
      await invoke("install_update", { channel }); // reinicia la app al terminar
    } catch (e) {
      setStatus(`Fallo la actualizacion: ${e}`);
    }
  };

  return (
    <main style={{ fontFamily: "system-ui", padding: 24 }}>
      <h1>Aegis</h1>
      <p>Version {version}</p>
      <label>
        Canal de actualizaciones{" "}
        <select
          value={channel}
          onChange={(e) => {
            const ch = e.target.value as Channel;
            localStorage.setItem("channel", ch);
            setChannel(ch);
            setUpdate(null);
            check(ch);
          }}
        >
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
    </main>
  );
}
