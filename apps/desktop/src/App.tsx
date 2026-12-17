import { useEffect } from "react";
import { useStore, View } from "./store";
import { Dashboard } from "./views/Dashboard";
import { Scan } from "./views/Scan";
import { Settings } from "./views/Settings";
import "./styles.css";

const NAV: [View, string][] = [
  ["dashboard", "Panel"],
  ["scan", "Analisis"],
  ["settings", "Configuracion"],
];

export function App() {
  const { view, go, init, update } = useStore();
  useEffect(() => {
    init();
  }, [init]);

  return (
    <div className="shell">
      <nav>
        <h1>Aegis</h1>
        {NAV.map(([v, label]) => (
          <button key={v} className={v === view ? "active" : ""} onClick={() => go(v)}>
            {label}
            {v === "settings" && update ? " •" : ""}
          </button>
        ))}
      </nav>
      <main>{view === "dashboard" ? <Dashboard /> : view === "scan" ? <Scan /> : <Settings />}</main>
    </div>
  );
}
