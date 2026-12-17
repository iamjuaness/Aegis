import { useEffect } from "react";
import { useStore, useT, View } from "./store";
import { Logo, NavIcon } from "./icons";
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
  const { view, go, init, update, info } = useStore();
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
        <div className="brand">
          <Logo />
          <h1>Aegis</h1>
        </div>
        {NAV.map((v) => (
          <button key={v} className={v === view ? "active" : ""} onClick={() => go(v)}>
            <NavIcon view={v} />
            {t.nav[v]}
            {v === "settings" && update ? " •" : ""}
          </button>
        ))}
        <div className="spacer" />
        {info && <div className="ver">v{info.version}</div>}
      </nav>
      <main key={view}>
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
