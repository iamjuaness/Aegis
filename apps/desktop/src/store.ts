import { create } from "zustand";
import { detectLang, dict, Lang } from "./i18n";
import { AppInfo, Channel, ipc, Metrics, onEvent, OpResult, PlanResult, ScanResult, UpdateInfo } from "./ipc";

export type Theme = "system" | "light" | "dark";
export const applyTheme = (t: Theme) => {
  if (t === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
};

export type View = "dashboard" | "scan" | "tools" | "insights" | "history" | "settings";

// El canal por defecto sale de la version instalada (0.2.0-beta.1 -> beta).
const channelOf = (v: string): Channel => (v.includes("alpha") ? "alpha" : v.includes("beta") ? "beta" : "stable");

type State = {
  view: View;
  theme: Theme;
  setTheme: (t: Theme) => Promise<void>;
  lang: Lang;
  setLang: (l: Lang) => Promise<void>;
  info: AppInfo | null;
  channel: Channel;
  update: UpdateInfo | null;
  status: string;
  scanning: boolean;
  scanRoot: string;
  progress: Metrics | null;
  result: { id: number; status: string; data: ScanResult } | null;
  scan: (root: string) => Promise<void>;
  /** Cleanup that runs or that just ended. The events fill it. */
  cleaning: boolean;
  cleanOps: OpResult[];
  cleanResult: PlanResult | null;
  cleanError: string;
  /** True when the plan has an operation that cannot be undone (deletion or tool command). */
  cleanDelete: boolean;
  clean: (plan: number, permanent: boolean) => Promise<void>;
  clearClean: () => void;
  go: (v: View) => void;
  /** The map shows this node. The cleanup list sets it. */
  locate: { id: number; n: number } | null;
  locateNode: (id: number) => void;
  /** Counts the cleanups that ended: the map reads the tree again. */
  rev: number;
  /** Reads the volumes again: the free space changes after a scan or a cleanup. */
  refreshInfo: () => Promise<void>;
  init: () => Promise<void>;
  setChannel: (c: Channel) => Promise<void>;
  checkUpdate: () => Promise<void>;
  install: () => Promise<void>;
};

export const useStore = create<State>((set, get) => ({
  view: "dashboard",
  theme: "system",
  setTheme: (t) => ipc.setSetting("theme", t),
  lang: detectLang(),
  setLang: (l) => ipc.setSetting("language", l),
  info: null,
  channel: "stable",
  update: null,
  status: "",
  scanning: false,
  scanRoot: "",
  progress: null,
  result: null,
  scan: async (root) => {
    set({ view: "scan", scanning: true, scanRoot: root, progress: null, result: null, status: "" });
    try {
      await ipc.startScan([root]);
    } catch (e) {
      set({ scanning: false, status: String(e) });
    }
  },
  cleaning: false,
  cleanOps: [],
  cleanResult: null,
  cleanError: "",
  cleanDelete: false,
  clean: async (plan, permanent) => {
    set({ cleaning: true, cleanOps: [], cleanResult: null, cleanError: "", cleanDelete: permanent });
    try {
      await ipc.cleanupExecute(plan, permanent);
    } catch (e) {
      set({ cleaning: false, cleanError: String(e) });
    }
  },
  clearClean: () => set({ cleanOps: [], cleanResult: null, cleanError: "" }),
  go: (view) => set({ view }),
  locate: null,
  locateNode: (id) => set({ locate: { id, n: Date.now() } }),
  rev: 0,
  refreshInfo: async () => set({ info: await ipc.appInfo() }),
  init: async () => {
    const info = await ipc.appInfo();
    const saved = (await ipc.getSetting("update_channel")) as Channel | null;
    const lang = (await ipc.getSetting("language")) as Lang | null;
    const theme = ((await ipc.getSetting("theme")) as Theme | null) ?? "system";
    applyTheme(theme);
    set({ info, theme, channel: saved ?? channelOf(info.version), lang: lang ?? get().lang });
    // Cambios de ajustes hechos desde cualquier vista llegan por evento.
    await onEvent("aegis://setting-changed", ([k, v]) => {
      if (k === "update_channel") set({ channel: v as Channel, update: null });
      if (k === "language") set({ lang: v as Lang });
      if (k === "theme") {
        applyTheme(v as Theme);
        set({ theme: v as Theme });
      }
    });
    await onEvent("aegis://scan-progress", (progress) => set({ progress }));
    await onEvent("aegis://cleanup-operation", (op) => set({ cleanOps: [...get().cleanOps, op] }));
    await onEvent("aegis://cleanup-done", (r) => {
      set({ cleaning: false, cleanResult: r, rev: get().rev + 1 });
      get().refreshInfo();
    });
    await onEvent("aegis://scan-done", ([id, status, data]) => {
      set({ scanning: false, result: { id, status, data }, progress: data.metrics ?? get().progress });
      get().refreshInfo();
    });
    window.addEventListener("focus", () => get().refreshInfo());
    await get().checkUpdate(); // busqueda automatica al abrir la app
    setInterval(() => get().checkUpdate(), 4 * 3600 * 1000);
  },
  setChannel: async (c) => {
    await ipc.setSetting("update_channel", c);
    await get().checkUpdate();
  },
  checkUpdate: async () => {
    try {
      set({ update: await ipc.checkUpdate(get().channel), status: "" });
    } catch (e) {
      set({ status: dict[get().lang].status.checkFailed(String(e)) });
      return;
    }
    // The update installs by itself, but never while a scan or a cleanup runs: the app
    // restarts at the end. The next check (every 4 hours) tries again.
    const s = get();
    if (s.update && !s.scanning && !s.cleaning) await s.install();
  },
  install: async () => {
    const t = dict[get().lang].status;
    set({ status: t.installing });
    try {
      await ipc.installUpdate(get().channel); // reinicia la app al terminar
    } catch (e) {
      set({ status: t.installFailed(String(e)) });
    }
  },
}));

// Text and formatters for the current language.
export const useT = () => {
  const lang = useStore((s) => s.lang);
  return { t: dict[lang], lang };
};
