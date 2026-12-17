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
  analyzer: {
    treemap: "Treemap",
    files: "Files",
    types: "Types",
    folders: "Folders",
    metric: { allocated: "Size on disk", logical: "Logical size", count: "File count" },
    search: "Search names...",
    exts: "Extensions: jpg, png",
    allCategories: "All types",
    category: {
      images: "Images",
      video: "Video",
      audio: "Audio",
      documents: "Documents",
      archives: "Archives",
      code: "Code",
      executables: "Programs",
      system: "System and logs",
      other: "Other",
    },
    minSize: { 0: "Any size", 1048576: "> 1 MB", 104857600: "> 100 MB", 1073741824: "> 1 GB" } as Record<number, string>,
    clear: "Clear filters",
    name: "Name",
    onDisk: "On disk",
    logical: "Logical",
    count: "Files",
    type: "Type",
    prev: "Previous",
    next: "Next",
    range: (a: string, b: string, total: string) => `${a}-${b} of ${total}`,
    empty: "No items.",
    other: "Other items",
    noExt: "(none)",
    details: "Details",
    path: "Path",
    kind: { File: "File", Dir: "Folder", Link: "Link (not followed)" },
    contains: (files: string, dirs: string) => `${files} files · ${dirs} folders`,
    share: (p: string) => `${p} of the scan`,
    modified: "Modified",
    created: "Created",
    readonly: "Read-only",
    yes: "Yes",
    no: "No",
    open: "Open",
    partial: "The scan was cancelled. The results are not complete.",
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
  analyzer: {
    treemap: "Mapa",
    files: "Archivos",
    types: "Tipos",
    folders: "Carpetas",
    metric: { allocated: "Tamaño en disco", logical: "Tamaño lógico", count: "Cantidad de archivos" },
    search: "Buscar nombres...",
    exts: "Extensiones: jpg, png",
    allCategories: "Todos los tipos",
    category: {
      images: "Imágenes",
      video: "Video",
      audio: "Audio",
      documents: "Documentos",
      archives: "Comprimidos",
      code: "Código",
      executables: "Programas",
      system: "Sistema y registros",
      other: "Otros",
    },
    minSize: { 0: "Cualquier tamaño", 1048576: "> 1 MB", 104857600: "> 100 MB", 1073741824: "> 1 GB" },
    clear: "Quitar filtros",
    name: "Nombre",
    onDisk: "En disco",
    logical: "Lógico",
    count: "Archivos",
    type: "Tipo",
    prev: "Anterior",
    next: "Siguiente",
    range: (a, b, total) => `${a}-${b} de ${total}`,
    empty: "Sin elementos.",
    other: "Otros elementos",
    noExt: "(ninguna)",
    details: "Detalles",
    path: "Ruta",
    kind: { File: "Archivo", Dir: "Carpeta", Link: "Enlace (no se sigue)" },
    contains: (files, dirs) => `${files} archivos · ${dirs} carpetas`,
    share: (p) => `${p} del análisis`,
    modified: "Modificado",
    created: "Creado",
    readonly: "Solo lectura",
    yes: "Sí",
    no: "No",
    open: "Abrir",
    partial: "El análisis se canceló. Los resultados no están completos.",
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
