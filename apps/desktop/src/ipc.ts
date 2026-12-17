import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Channel = "stable" | "beta" | "alpha";
export type UpdateInfo = { version: string; notes: string | null };
export type Volume = {
  name: string;
  mount_point: string;
  fs_type: string;
  total_bytes: number;
  available_bytes: number;
  removable: boolean;
};
export type AppInfo = {
  version: string;
  model_version: number;
  os: { os: string; version: string; arch: string };
  volumes: Volume[];
};

// Unica puerta al backend: comandos y eventos tipados.
export const ipc = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSetting: (key: string) => invoke<string | null>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  checkUpdate: (channel: Channel) => invoke<UpdateInfo | null>("check_update", { channel }),
  installUpdate: (channel: Channel) => invoke<void>("install_update", { channel }),
};

type Events = { "aegis://setting-changed": [string, string] };
export const onEvent = <K extends keyof Events>(name: K, fn: (payload: Events[K]) => void) =>
  listen<Events[K]>(name, (e) => fn(e.payload));
