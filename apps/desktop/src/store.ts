import { create } from "zustand";
import { AppInfo, Channel, ipc, onEvent, UpdateInfo } from "./ipc";

export type View = "dashboard" | "settings";

// El canal por defecto sale de la version instalada (0.2.0-beta.1 -> beta).
const channelOf = (v: string): Channel => (v.includes("alpha") ? "alpha" : v.includes("beta") ? "beta" : "stable");

type State = {
  view: View;
  info: AppInfo | null;
  channel: Channel;
  update: UpdateInfo | null;
  status: string;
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
  go: (view) => set({ view }),
  init: async () => {
    const info = await ipc.appInfo();
    const saved = (await ipc.getSetting("update_channel")) as Channel | null;
    set({ info, channel: saved ?? channelOf(info.version) });
    // Cambios de ajustes hechos desde cualquier vista llegan por evento.
    await onEvent("aegis://setting-changed", ([k, v]) => {
      if (k === "update_channel") set({ channel: v as Channel, update: null });
    });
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
