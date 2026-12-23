import { create } from "zustand";
import { detectLang, dict, Lang } from "./i18n";
import { AppInfo, Channel, ipc, Metrics, onEvent, OpResult, PlanResult, ScanResult, UpdateInfo } from "./ipc";

export type Theme = "system" | "light" | "dark";
export const applyTheme = (t: Theme) => {
  if (t === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
};

export const VIEWS = ["dashboard", "scan", "apps", "cleanup", "quarantine", "history", "insights", "tools", "settings"] as const;
export type View = (typeof VIEWS)[number];

// El canal por defecto sale de la version instalada (0.2.0-beta.1 -> beta).
const channelOf = (v: string): Channel => (v.includes("alpha") ? "alpha" : v.includes("beta") ? "beta" : "stable");

export type PurgeItem = { id: number; target: string; files: number; bytes: number };
type Purging = { id: number; target: string; index: number; count: number; files: number; bytes: number; totalFiles: number; totalBytes: number };

type State = {
  view: View;
  theme: Theme;
  setTheme: (t: Theme) => Promise<void>;
  lang: Lang;
  setLang: (l: Lang) => Promise<void>;
  info: AppInfo | null;
  channel: Channel;
  update: UpdateInfo | null;
  /** The update that downloads or installs now. The window shows nothing else. */
  updating: { done: number; total: number | null } | null;
  status: string;
  scanning: boolean;
  /** The disk is read, and the backend makes the tree and the totals. */
  analyzing: boolean;
  scanRoot: string;
  progress: Metrics | null;
  result: { id: number; status: string; data: ScanResult } | null;
  /** The user stopped the scan for now. */
  paused: boolean;
  pause: (on: boolean) => Promise<void>;
  /** `full` reads all again. If not, a second scan of a location reads only the changes. */
  scan: (root: string, full?: boolean) => Promise<void>;
  /** The end of a long job that the user did not see, because another view was open. */
  toast: { text: string; view: View } | null;
  closeToast: () => void;
  /** The list of shortcuts is open. */
  help: boolean;
  /** Scans the last location again, or opens the view where the user selects one. */
  rescan: () => void;
  /** Cleanup that runs or that just ended. The events fill it. */
  cleaning: boolean;
  cleanOps: OpResult[];
  cleanResult: PlanResult | null;
  cleanError: string;
  /** True when the plan has an operation that cannot be undone (deletion or tool command). */
  cleanDelete: boolean;
  clean: (plan: number, permanent: boolean) => Promise<void>;
  /** A cleanup that stays in Applications, without the pages of the plan. With `forGood`, Aegis
   * also deletes what it moved to quarantine. `at` is the list that started it. */
  direct: { at: string; forGood: boolean; result: PlanResult | null } | null;
  cleanDirect: (plan: number, at: string, forGood: boolean) => Promise<void>;
  clearClean: () => void;
  go: (v: View) => void;
  /** The map shows this node. The cleanup list sets it. */
  locate: { id: number; n: number } | null;
  locateNode: (id: number) => void;
  /** Counts the cleanups that ended: the map reads the tree again. */
  rev: number;
  /** The deletion of quarantines that runs now. It stays here when the user changes the view. */
  purging: Purging | null;
  /** Real result of the last deletion of quarantines. */
  purged: { files: number; bytes: number; failed: number; error: string } | null;
  purge: (items: PurgeItem[]) => Promise<void>;
  /** Reads the volumes again: the free space changes after a scan or a cleanup. */
  refreshInfo: () => Promise<void>;
  init: () => Promise<void>;
  setChannel: (c: Channel) => Promise<void>;
  /** With `auto`, an update that it finds installs at once. */
  checkUpdate: (auto?: boolean) => Promise<void>;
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
  updating: null,
  status: "",
  scanning: false,
  analyzing: false,
  scanRoot: "",
  progress: null,
  result: null,
  paused: false,
  pause: async (on) => {
    await ipc.pauseScan(on);
    set({ paused: on });
  },
  toast: null,
  closeToast: () => set({ toast: null }),
  help: false,
  rescan: () => {
    const { scanning, cleaning, purging, updating, scanRoot, scan, go } = get();
    if (scanning || cleaning || purging || updating) return;
    if (scanRoot) scan(scanRoot);
    else go("scan");
  },
  scan: async (root, full = false) => {
    set({ view: "scan", scanning: true, paused: false, analyzing: false, scanRoot: root, progress: null, result: null, status: "" });
    try {
      await ipc.startScan([root], full);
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
    set({ cleaning: true, direct: null, cleanOps: [], cleanResult: null, cleanError: "", cleanDelete: permanent });
    try {
      await ipc.cleanupExecute(plan, permanent);
    } catch (e) {
      set({ cleaning: false, cleanError: String(e) });
    }
  },
  direct: null,
  cleanDirect: async (plan, at, forGood) => {
    const run = get().clean(plan, forGood);
    set({ direct: { at, forGood, result: null }, purged: null });
    await run;
  },
  clearClean: () => set({ cleanOps: [], cleanResult: null, cleanError: "" }),
  go: (view) => set({ view, toast: get().toast?.view === view ? null : get().toast }),
  locate: null,
  locateNode: (id) => set({ view: "scan", locate: { id, n: Date.now() } }),
  rev: 0,
  purging: null,
  purged: null,
  purge: async (items) => {
    if (get().purging) return;
    // A deletion from another view is not a part of the last direct cleanup.
    if (get().view === "quarantine") set({ direct: null });
    const sum = (k: "files" | "bytes") => items.reduce((a, i) => a + i[k], 0);
    const total = { count: items.length, totalFiles: sum("files"), totalBytes: sum("bytes") };
    const done = { files: 0, bytes: 0, failed: 0, error: "" };
    const show = (index: number, files = 0, bytes = 0) =>
      set({ purging: { ...total, id: items[index].id, target: items[index].target, index, files: done.files + files, bytes: Math.min(total.totalBytes, done.bytes + bytes) } });
    set({ purged: null });
    for (let i = 0; i < items.length; i++) {
      show(i);
      let running = true;
      const timer = setInterval(async () => {
        const [files, bytes] = await ipc.purgeProgress();
        if (running) show(i, files, bytes);
      }, 500);
      try {
        const o = await ipc.purge(items[i].id);
        done.files += o.files;
        // A file with another hard link stays on the disk: `items` has the space that is really free.
        done.bytes += Math.min(o.bytes, items[i].bytes);
        done.failed += o.failed;
      } catch (e) {
        done.error = String(e);
      }
      running = false;
      clearInterval(timer);
    }
    set({ purging: null, purged: done });
    tell(get().direct ? "apps" : "quarantine", "purge");
    get().refreshInfo();
  },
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
    await onEvent("aegis://update-progress", ([done, total]) => set({ updating: { done, total } }));
    // It does not wait: the rest of the app must work without a network.
    void get().checkUpdate(true);
    // Later, Aegis only shows that there is an update: a restart would lose the scan.
    setInterval(() => get().checkUpdate(), 4 * 3600 * 1000);
    await onEvent("aegis://scan-progress", (progress) => set({ progress }));
    await onEvent("aegis://scan-analyzing", () => set({ analyzing: true }));
    await onEvent("aegis://quarantine-changed", () => set({ rev: get().rev + 1 }));
    await onEvent("aegis://cleanup-operation", (op) => set({ cleanOps: [...get().cleanOps, op] }));
    await onEvent("aegis://cleanup-done", (r) => {
      const { direct, rev, purge, refreshInfo } = get();
      set({ cleaning: false, rev: rev + 1, ...(direct ? { cleanOps: [], direct: { ...direct, result: r } } : { cleanResult: r }) });
      const moved = r.ops.filter((o) => o.quarantine).map((o) => ({ id: o.id, target: o.target, files: o.outcome.files, bytes: o.outcome.bytes }));
      if (direct?.forGood && moved.length) return purge(moved);
      tell(direct ? "apps" : "cleanup", "cleanup");
      refreshInfo();
    });
    await onEvent("aegis://scan-done", ([id, status, data]) => {
      if (status !== "Cancelled") tell("scan", status === "Completed" ? "scan" : "scanFailed");
      set({ scanning: false, paused: false, result: { id, status, data }, progress: data.metrics ?? get().progress });
      get().refreshInfo();
    });
    window.addEventListener("focus", () => get().refreshInfo());
  },
  setChannel: async (c) => {
    await ipc.setSetting("update_channel", c);
    await get().checkUpdate(true);
  },
  checkUpdate: async (auto = false) => {
    try {
      set({ update: await ipc.checkUpdate(get().channel), status: "" });
    } catch (e) {
      set({ status: dict[get().lang].status.checkFailed(String(e)) });
      return;
    }
    // Never while a scan, a cleanup or a purge runs: the app restarts at the end.
    const s = get();
    if (!auto || !s.update || s.updating || s.scanning || s.cleaning || s.purging) return;
    if (s.update.tried) set({ toast: { view: "settings", text: dict[s.lang].status.tried(s.update.version) } });
    else await s.install();
  },
  install: async () => {
    set({ status: "", updating: { done: 0, total: null } });
    try {
      await ipc.installUpdate(get().channel); // reinicia la app al terminar
    } catch (e) {
      const text = dict[get().lang].status.installFailed(String(e));
      set({ status: text, toast: { view: "settings", text } });
    }
    set({ updating: null });
  },
}));

/** Shows a toast, but not when the user already looks at the result. */
const tell = (view: View, what: keyof (typeof dict)["en"]["toast"]) => {
  const s = useStore.getState();
  if (s.view !== view) useStore.setState({ toast: { view, text: dict[s.lang].toast[what] } });
};

// Text and formatters for the current language.
export const useT = () => {
  const lang = useStore((s) => s.lang);
  return { t: dict[lang], lang };
};
