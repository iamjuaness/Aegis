// UI text. English is the base language. Each other language must have all the English keys.
export type Lang = "en" | "es";

const en = {
  nav: { dashboard: "Dashboard", scan: "Scan", settings: "Settings" },
  dashboard: {
    title: "Dashboard",
    hint: "Select a volume or a folder to scan.",
    volumes: "Volumes",
    usedOf: (used: string, total: string) => `${used} used of ${total}`,
    scan: "Scan",
  },
  scan: {
    title: "Scan",
    pick: "Select folder...",
    cancel: "Cancel",
    counts: (files: string, dirs: string, skipped: string, errors: string) =>
      `${files} files · ${dirs} folders · ${skipped} skipped · ${errors} errors`,
    sizes: (logical: string, allocated: string) => `Logical size ${logical} · on disk ${allocated}`,
    speed: (secs: string, rate: string) => `${secs} s · ${rate} entries/s`,
    running: "Scanning...",
    done: "Scan complete.",
    cancelled: "Scan cancelled.",
    failed: (e: string) => `Scan failed: ${e}`,
    inaccessible: (n: number) => `Inaccessible paths (${n})`,
  },
  settings: {
    title: "Settings",
    about: (v: string, os: string, model: number) => `Version ${v} · ${os} · model v${model}`,
    language: "Language",
    channel: "Update channel",
    stable: "Stable",
    newVersion: (v: string) => `Version ${v} is available.`,
    install: "Install and restart",
  },
  status: {
    checkFailed: (e: string) => `Could not check for updates: ${e}`,
    installing: "Downloading and installing...",
    installFailed: (e: string) => `Update failed: ${e}`,
  },
};

const es: typeof en = {
  nav: { dashboard: "Panel", scan: "Análisis", settings: "Configuración" },
  dashboard: {
    title: "Panel",
    hint: "Elige un volumen o una carpeta para analizar.",
    volumes: "Volúmenes",
    usedOf: (used, total) => `${used} usados de ${total}`,
    scan: "Analizar",
  },
  scan: {
    title: "Análisis",
    pick: "Elegir carpeta...",
    cancel: "Cancelar",
    counts: (files, dirs, skipped, errors) =>
      `${files} archivos · ${dirs} carpetas · ${skipped} omitidos · ${errors} errores`,
    sizes: (logical, allocated) => `Tamaño lógico ${logical} · en disco ${allocated}`,
    speed: (secs, rate) => `${secs} s · ${rate} entradas/s`,
    running: "Analizando...",
    done: "Análisis completo.",
    cancelled: "Análisis cancelado.",
    failed: (e) => `Falló el análisis: ${e}`,
    inaccessible: (n) => `Rutas inaccesibles (${n})`,
  },
  settings: {
    title: "Configuración",
    about: (v, os, model) => `Versión ${v} · ${os} · modelo v${model}`,
    language: "Idioma",
    channel: "Canal de actualizaciones",
    stable: "Estable",
    newVersion: (v) => `La versión ${v} está disponible.`,
    install: "Instalar y reiniciar",
  },
  status: {
    checkFailed: (e) => `No se pudo buscar actualizaciones: ${e}`,
    installing: "Descargando e instalando...",
    installFailed: (e) => `Falló la actualización: ${e}`,
  },
};

export const dict = { en, es };
export const LANGS: [Lang, string][] = [
  ["en", "English"],
  ["es", "Español"],
];

// Use the system language when the user did not select a language.
export const detectLang = (): Lang => (navigator.language.toLowerCase().startsWith("es") ? "es" : "en");

const UNITS = ["B", "KB", "MB", "GB", "TB"];
export const fmtBytes = (n: number, lang: Lang) => {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toLocaleString(lang, { maximumFractionDigits: i ? 1 : 0 })} ${UNITS[i]}`;
};
export const fmtNum = (n: number, lang: Lang) => n.toLocaleString(lang);
