import { create } from "zustand";
import { AppInfo, Channel, ipc, Metrics, onEvent, ScanResult, UpdateInfo } from "./ipc";

export type View = "dashboard" | "scan" | "settings";

// El canal por defecto sale de la version instalada (0.2.0-beta.1 -> beta).
const channelOf = (v: string): Channel => (v.includes("alpha") ? "alpha" : v.includes("beta") ? "beta" : "stable");

type State = {
  view: View;
  info: AppInfo | null;
  channel: Channel;
  update: UpdateInfo | null;
  status: string;
  scanning: boolean;
  scanRoot: string;
  progress: Metrics | null;
  result: { status: string; data: ScanResult } | null;
  scan: (root: string) => Promise<void>;
  go: (v: View) => void;
  init: () => Promise<void>;
  setChannel: (c: Channel) => Promise<void>;
  checkUpdate: () => Promise<void>;
  install: () => Promise<void>;
};

export const useStore = create<State>((set, get) => ({
  view: "dashboard",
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
  go: (view) => set({ view }),
  init: async () => {
    const info = await ipc.appInfo();
    const saved = (await ipc.getSetting("update_channel")) as Channel | null;
    set({ info, channel: saved ?? channelOf(info.version) });
    // Cambios de ajustes hechos desde cualquier vista llegan por evento.
    await onEvent("aegis://setting-changed", ([k, v]) => {
      if (k === "update_channel") set({ channel: v as Channel, update: null });
    });
    await onEvent("aegis://scan-progress", (progress) => set({ progress }));
    await onEvent("aegis://scan-done", ([, status, data]) =>
      set({ scanning: false, result: { status, data }, progress: data.metrics ?? get().progress }),
    );
    await get().checkUpdate(); // busqueda automatica al abrir la app
  },
  setChannel: async (c) => {
    await ipc.setSetting("update_channel", c);
    await get().checkUpdate();
  },
  checkUpdate: async () => {
    try {
      set({ update: await ipc.checkUpdate(get().channel), status: "" });
    } catch (e) {
      set({ status: `No se pudo buscar actualizaciones: ${e}` });
    }
  },
  install: async () => {
    set({ status: "Descargando e instalando..." });
    try {
      await ipc.installUpdate(get().channel); // reinicia la app al terminar
    } catch (e) {
      set({ status: `Fallo la actualizacion: ${e}` });
    }
  },
}));
