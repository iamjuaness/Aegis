import { useEffect } from "react";
import { useStore, useT, View } from "./store";
import { Dashboard } from "./views/Dashboard";
import { History } from "./views/History";
import { Insights } from "./views/Insights";
import { Recommendations } from "./views/Recommendations";
import { Scan } from "./views/Scan";
import { Settings } from "./views/Settings";
import { Tools } from "./views/Tools";
import "./styles.css";

const NAV: View[] = ["dashboard", "scan", "recommendations", "tools", "insights", "history", "settings"];

export function App() {
  const { view, go, init, update } = useStore();
  const { t, lang } = useT();
  useEffect(() => {
    init();
  }, [init]);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  return (
    <div className="shell">
      <nav>
        <h1>Aegis</h1>
        {NAV.map((v) => (
          <button key={v} className={v === view ? "active" : ""} onClick={() => go(v)}>
            {t.nav[v]}
            {v === "settings" && update ? " •" : ""}
          </button>
        ))}
      </nav>
      <main>
        {view === "dashboard" ? (
          <Dashboard />
        ) : view === "scan" ? (
          <Scan />
        ) : view === "recommendations" ? (
          <Recommendations />
        ) : view === "tools" ? (
          <Tools />
        ) : view === "insights" ? (
          <Insights />
        ) : view === "history" ? (
          <History />
        ) : (
          <Settings />
        )}
      </main>
    </div>
  );
}
