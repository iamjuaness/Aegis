import { useEffect, useRef } from "react";
import { useStore, useT, VIEWS } from "./store";
import { Logo, NavIcon } from "./icons";
import { useFormat } from "./ui";
import { Apps } from "./views/Apps";
import { Dashboard } from "./views/Dashboard";
import { History } from "./views/History";
import { Insights } from "./views/Insights";
import { Quarantine } from "./views/Quarantine";
import { Recommendations } from "./views/Recommendations";
import { Scan } from "./views/Scan";
import { Settings } from "./views/Settings";
import { Tools } from "./views/Tools";
import "./styles.css";

export function App() {
  const { view, go, init, update, updating, info, toast, closeToast, help, rescan } = useStore();
  const { t, lang } = useT();
  useEffect(() => {
    init();
  }, [init]);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  // Ctrl+1 to Ctrl+9 open the views in the order of the menu. `keys` in i18n.ts lists them all.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      // Only the update is on the screen.
      if (useStore.getState().updating) return e.preventDefault();
      const ctrl = e.ctrlKey && !e.altKey && !e.shiftKey;
      const v = ctrl ? VIEWS[Number(e.key) - 1] : undefined;
      const search = ctrl && e.key.toLowerCase() === "f" ? document.querySelector<HTMLInputElement>("main input[type=search]") : null;
      if (v) go(v);
      else if (search) search.focus();
      else if (e.key === "F1") useStore.setState({ help: true });
      // The browser would load the page again and lose the state of a scan or a cleanup.
      else if (e.key === "F5" || (e.ctrlKey && e.key.toLowerCase() === "r")) rescan();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [go, rescan]);

  return (
    <div className="shell">
      <nav aria-label="Aegis">
        <div className="brand">
          <Logo />
          <h1>Aegis</h1>
        </div>
        {VIEWS.map((v, i) => (
          <button
            key={v}
            className={v === view ? "active" : ""}
            aria-current={v === view ? "page" : undefined}
            title={`${t.nav[v]} (Ctrl+${i + 1})`}
            onClick={() => go(v)}
          >
            <NavIcon view={v} />
            <span>{t.nav[v]}</span>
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
        ) : view === "apps" ? (
          <Apps />
        ) : view === "cleanup" ? (
          <Recommendations />
        ) : view === "quarantine" ? (
          <Quarantine />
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
      {help && !updating && <Shortcuts />}
      {updating && <Updating />}
      <div className="toasts" role="status">
        {toast && (
          <div className="toast">
            <span>{toast.text}</span>
            <button onClick={() => go(toast.view)}>{toast.view === "settings" ? t.settings.open : t.toast.open}</button>
            <button onClick={closeToast}>{t.toast.close}</button>
          </div>
        )}
      </div>
    </div>
  );
}

/** The update that installs. It covers the window, because Aegis closes at the end. */
function Updating() {
  const { t } = useT();
  const { b } = useFormat();
  const { update, updating } = useStore();
  const ref = useRef<HTMLDialogElement>(null);
  const show = () => ref.current?.showModal();
  useEffect(show, []);
  if (!updating) return null;
  const { done, total } = updating;
  const ready = total !== null && done >= total;
  return (
    <dialog ref={ref} aria-labelledby="updating" onCancel={(e) => e.preventDefault()} onClose={show}>
      <h3 id="updating">{t.status.updating(update?.version ?? "")}</h3>
      <progress max={total ?? undefined} value={total && !ready ? done : undefined} aria-labelledby="updating" />
      <p role="status">{ready ? t.status.installing : t.status.downloading}</p>
      {total !== null && !ready && (
        <p className="muted">
          {b(done)} / {b(total)}
        </p>
      )}
      <p className="muted">{t.status.reopens}</p>
    </dialog>
  );
}

/** The list of shortcuts. The browser keeps the focus in it and closes it with Esc. */
function Shortcuts() {
  const { t } = useT();
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => ref.current?.showModal(), []);
  return (
    <dialog ref={ref} aria-labelledby="keys" onClose={() => useStore.setState({ help: false })}>
      <h3 id="keys">{t.keys.title}</h3>
      <dl className="meta">
        {t.keys.list.map(([k, what]) => (
          <div key={k}>
            <dt>
              <kbd>{k}</kbd>
            </dt>
            <dd>{what}</dd>
          </div>
        ))}
      </dl>
      <button className="primary" onClick={() => ref.current?.close()}>
        {t.keys.close}
      </button>
    </dialog>
  );
}
