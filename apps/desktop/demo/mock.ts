// Fake backend for the README demo. It gives Aegis a believable disk, so the screens can be
// recorded without a real scan. The numbers are an example. Nothing here ships in the app.
const MB = 1 << 20;
const GB = 1 << 30;

type Spec = { name: string; mb?: number; kids?: Spec[] };
const f = (name: string, mb: number): Spec => ({ name, mb });
const d = (name: string, ...kids: Spec[]): Spec => ({ name, kids });

const SPEC: Spec = d(
  "C:\\",
  d(
    "Users",
    d(
      "cardo",
      d(
        "01_Desarrollo",
        d(
          "Proyectos_Personales",
          d(
            "Aegis",
            d("target", d("debug", f("aegis.pdb", 9800), d("deps", f("libaegis_core.rlib", 7200), f("tauri.rlib", 4800), f("webview.rlib", 2100)), f("incremental.bin", 1900))),
            d("apps", d("desktop", d("node_modules", f("esbuild.exe", 94)), f("tauri.conf.json", 1))),
            d("crates", f("sources.rs", 320)),
          ),
          d("forge_arch", d("target", f("debug.bin", 1058))),
          d("StockSync AI", d("node_modules", f("next.bin", 740))),
          d("veoveo", d("node_modules", f("vite.bin", 608))),
          d("BloomDraw", d("node_modules", f("react.bin", 448))),
          d("e.l.e.v.e.n", d("venv", f("torch.pyd", 966))),
        ),
      ),
      d(
        "Downloads",
        d("Vintage-Story-SteamRIP.com", f("vintagestory.exe", 826)),
        d("Elecciones", f("datos.zip", 246)),
        f("ubuntu-24.04.iso", 3300),
        f("setup.exe", 220),
      ),
      d(
        "Escritorio",
        d(
          "Juanes",
          d("Peliculas", f("Interstellar.2014.1080p.mp4", 3342), f("Leyenda del Charro Negro.mkv", 2476), f("Leyenda del Origen.mp4", 1798)),
          d("Fotos_iPhone", f("IMG_2445.MOV", 1039), f("IMG_1991.MOV", 545), f("IMG_2449.MOV", 480), f("IMG_2467.MOV", 473)),
        ),
      ),
      d(
        "AppData",
        d("Local", d("Docker", f("wsl-data.vhdx", 4200)), d("npm-cache", f("_cacache", 2100)), d("Temp", f("installer.tmp", 4100)), d("Google", f("Chrome-Cache", 1800)), d("Avast Software", f("setup.dat", 640)), d("BlueStacks", f("disk.vdi", 310))),
        d("Roaming", f("Code-data", 1900)),
      ),
    ),
  ),
  d(
    "Windows",
    d("System32", f("DriverStore", 8200), f("drivers", 3800), f("catroot", 1500), f("other", 2600)),
    d("WinSxS", f("components", 12000)),
    d("SoftwareDistribution", d("Download", f("updates.cab", 4090))),
    d("Temp", f("cab.tmp", 157)),
  ),
  d("Program Files", d("Microsoft Visual Studio", f("vs.bin", 14000)), d("Adobe", f("suite.bin", 9000)), d("JetBrains", f("ide.bin", 6200)), d("Steam", f("steam.bin", 5200))),
  d("Program Files (x86)", d("Microsoft", f("edge.bin", 5200)), d("Epic Games", f("launcher.bin", 6800))),
  d("ProgramData", f("Package Cache", 14000)),
  d("Games", d("SteamLibrary", f("common", 150000)), d("Epic", f("installed", 63200))),
  f("hiberfil.sys", 12800),
  f("pagefile.sys", 8192),
);

type Node = { id: number; parent: number | null; name: string; dir: boolean; size: number; kids: number[]; files: number; dirs: number };
const nodes: Node[] = [];
const build = (s: Spec, parent: number | null): number => {
  const id = nodes.length;
  const n: Node = { id, parent, name: s.name, dir: !!s.kids, size: (s.mb ?? 0) * MB, kids: [], files: s.kids ? 0 : s.mb! > 10 ? 1 + Math.round(s.mb! / 3) : 1, dirs: 0 };
  nodes.push(n);
  for (const k of s.kids ?? []) {
    const c = build(k, id);
    n.kids.push(c);
    n.size += nodes[c].size;
    n.files += nodes[c].files;
    n.dirs += nodes[c].dirs + (nodes[c].dir ? 1 : 0);
  }
  return id;
};
build(SPEC, null);
// Scale the counts, so the totals match the numbers of the scan screen.
{
  const fs = 3004370 / nodes[0].files;
  const ds = 546249 / Math.max(1, nodes[0].dirs);
  nodes.forEach((n) => {
    n.files = Math.max(n.dir ? 0 : 1, Math.round(n.files * fs));
    n.dirs = Math.round(n.dirs * ds);
  });
}

const extOf = (n: Node) => (n.dir ? null : (n.name.split(".").pop() ?? "").toLowerCase());
const CAT: Record<string, string> = { mp4: "video", mkv: "video", mov: "video", iso: "archives", zip: "archives", cab: "archives", vhdx: "archives", exe: "executables", rlib: "code", pdb: "code", sys: "system", pyd: "executables", tmp: "other" };
const catOf = (n: Node) => CAT[extOf(n) ?? ""] ?? "other";
const row = (n: Node) => ({
  id: n.id,
  name: n.id === 0 ? "\\\\?\\C:\\" : n.name,
  kind: n.dir ? "Dir" : "File",
  ext: extOf(n),
  logical: n.size,
  allocated: n.size,
  files: n.files,
  dirs: n.dirs,
  has_children: n.kids.length > 0,
  modified: now - ((n.id * 37) % 900) * DAY,
  rel: null,
});
const path = (n: Node): string => (n.parent === null ? "C:\\" : `${path(nodes[n.parent]).replace(/\\$/, "")}\\${n.name}`);

const treemap = (id: number, depth: number, max: number): unknown => {
  const n = nodes[id];
  const kids = [...n.kids].sort((a, b) => nodes[b].size - nodes[a].size);
  const shown = depth > 0 ? kids.slice(0, max) : [];
  const rest = kids.slice(max).reduce((s, k) => s + nodes[k].size, 0);
  const children: unknown[] = shown.map((k) => treemap(k, depth - 1, max));
  if (rest > 0 && depth > 0) children.push({ id: null, name: "…", kind: "Dir", category: null, value: rest, children: [] });
  return { id: n.id, name: n.name, kind: n.dir ? "Dir" : "File", category: n.dir ? null : catOf(n), value: n.size, children };
};

const stats = (id: number) => {
  const by = new Map<string, { ext: string; category: string; files: number; logical: number; allocated: number }>();
  const walk = (i: number) => {
    const n = nodes[i];
    if (!n.dir) {
      const e = extOf(n) ?? "";
      const s = by.get(e) ?? { ext: e, category: catOf(n), files: 0, logical: 0, allocated: 0 };
      s.files += n.files;
      s.logical += n.size;
      s.allocated += n.size;
      by.set(e, s);
    }
    n.kids.forEach(walk);
  };
  walk(id);
  const extensions = [...by.values()].sort((a, b) => b.allocated - a.allocated);
  const cats = new Map<string, { category: string; files: number; logical: number; allocated: number }>();
  for (const e of extensions) {
    const c = cats.get(e.category) ?? { category: e.category, files: 0, logical: 0, allocated: 0 };
    c.files += e.files;
    c.logical += e.logical;
    c.allocated += e.allocated;
    cats.set(e.category, c);
  }
  return { extensions, categories: [...cats.values()].sort((a, b) => b.allocated - a.allocated) };
};

/** The folder next to the build folder, or the repository of Aegis. */
const projectOf = (n: Node) => path(n).replace(/(\\Aegis)\\.*$/, "$1").replace(/\\(target|node_modules|venv)$/, "");
const text = (en: string, es: string) => ({ en, es });
const finding = (node: number, rule: string, safety: string, kind: string, name: string, reason: string, alloc: number, files: number, rec: boolean, evidence: unknown[], method = "direct_delete") => ({
  node,
  path: path(nodes[node]),
  rule,
  rule_version: 1,
  provider: rule.startsWith("deep.") ? "deep" : "demo",
  kind,
  safety,
  risk: safety === "Review" ? "medium" : "low",
  method,
  confidence: safety === "Review" ? 70 : 92,
  app: null,
  name: text(name, name),
  reason: text(reason, reason),
  allocated: alloc,
  files,
  reclaimable: alloc,
  recommended: rec,
  project: rule.startsWith("deep.artifact") ? "\\\\?\\" + projectOf(nodes[node]) : null,
  evidence,
});
const find = (name: string, under?: string) => nodes.find((n) => n.name === name && (!under || path(n).includes(under)))!;

const targetAegis = find("target", "Aegis\\target");
const targetForge = find("target", "forge_arch");
const nm = [find("node_modules", "StockSync"), find("node_modules", "veoveo"), find("node_modules", "BloomDraw")];
const venv = find("venv");
const vintage = find("Vintage-Story-SteamRIP.com");
const iso = find("ubuntu-24.04.iso");
const npm = find("npm-cache");
const chrome = find("Google", "Local");
const temp = find("Temp", "AppData");
const movie = find("Interstellar.2014.1080p.mp4");
const BUILD = "The tools of the project create these files again when you build or install the project.";
const proj = (m: string, days: number) => [{ kind: "project", marker: m }, { kind: "idle", days }];

export const report = {
  catalog_version: 1,
  apps: [
    { id: "chrome", name: "Google Chrome", installed: true, running: false, found: "C:\\Program Files\\Google\\Chrome", checked: [] },
    { id: "docker", name: "Docker Desktop", installed: true, running: true, found: "C:\\Program Files\\Docker", checked: [] },
  ],
  findings: [
    finding(targetAegis.id, "deep.artifact.target", "Conditional", "cache", "Rust build output (target)", BUILD, targetAegis.size, targetAegis.files, true, proj("Cargo.toml", 3)),
    finding(find("node_modules", "Aegis").id, "deep.artifact.node-modules", "Conditional", "cache", "Node.js dependencies (node_modules)", BUILD, 94 * MB, 5210, true, proj("package.json", 0)),
    finding(targetForge.id, "deep.artifact.target", "Conditional", "cache", "Rust build output (target)", BUILD, targetForge.size, targetForge.files, true, proj("Cargo.toml", 212)),
    ...nm.map((n, i) => finding(n.id, "deep.artifact.node-modules", "Conditional", "cache", "Node.js dependencies (node_modules)", BUILD, n.size, n.files, true, proj("package.json", [240, 95, 410][i]))),
    finding(venv.id, "deep.artifact.venv-plain", "Conditional", "cache", "Python virtual environment (venv)", BUILD, venv.size, venv.files, true, proj("pyvenv.cfg", 160)),
    finding(vintage.id, "deep.download", "Conditional", "residual", "Old download", "An item in your Downloads folder that nobody changed for a long time. Aegis moves it to quarantine, and you can restore it.", vintage.size, vintage.files, true, [{ kind: "idle", days: 118 }], "quarantine"),
    finding(iso.id, "deep.download", "Conditional", "residual", "Old download", "An item in your Downloads folder that nobody changed for a long time. Aegis moves it to quarantine, and you can restore it.", iso.size, iso.files, true, [{ kind: "idle", days: 74 }], "quarantine"),
    finding(npm.id, "dev.npm-cache.windows", "Safe", "cache", "npm cache", "Packages that npm downloaded. npm downloads them again when a project needs them.", npm.size, npm.files, true, [{ kind: "location", pattern: "{local_app_data}/npm-cache" }]),
    finding(chrome.id, "browser.chrome-cache", "Safe", "cache", "Chrome cache", "Pages and images that Chrome saved. Chrome downloads them again.", chrome.size, chrome.files, true, [{ kind: "location", pattern: "{local_app_data}/Google/Chrome/User Data/*/Cache" }, { kind: "app_installed", app: "Google Chrome", path: "C:\\Program Files\\Google\\Chrome" }]),
    finding(temp.id, "windows.user-temp", "Safe", "temporary", "Temporary files", "Files that programs leave in the temp folder after they finish.", temp.size, temp.files, true, [{ kind: "location", pattern: "{local_app_data}/Temp" }]),
    finding(find("Windows").id, "win.system.windows", "Protected", "protected", "Windows", "Windows needs this folder.", find("Windows").size, find("Windows").files, false, [{ kind: "location", pattern: "{windows}" }], "none"),
    finding(find("Avast Software").id, "deep.leftover", "Review", "residual", "Avast Software: possible data of a removed program", "No program on this computer has this name, and nobody changed these files for a long time.", find("Avast Software").size, 212, false, [{ kind: "no_program", folder: "Avast Software", programs: 133 }, { kind: "idle", days: 311 }], "quarantine"),
    finding(find("BlueStacks").id, "deep.leftover", "Review", "residual", "BlueStacks: possible data of a removed program", "No program on this computer has this name, and nobody changed these files for a long time.", find("BlueStacks").size, 212, false, [{ kind: "no_program", folder: "Avast Software", programs: 133 }, { kind: "idle", days: 311 }], "quarantine"),
    finding(movie.id, "deep.old-file", "Review", "residual", "Large old file", "A large file that nobody changed for a long time. Aegis cannot know if you still need it: review it before you clean it.", movie.size, 1, false, [{ kind: "idle", days: 402 }], "quarantine"),
  ],
  totals: { recommended: 0, cleanable: 0, review: 0, protected: 0 },
  profile: "balanced",
};
const select = (profile: string) => {
  report.profile = profile;
  report.findings.forEach((x) => (x.recommended = x.safety === "Safe" || (x.safety === "Conditional" && profile !== "careful")));
  report.totals.recommended = report.findings.filter((x) => x.recommended).reduce((s, x) => s + x.reclaimable, 0);
};
select("balanced");
report.totals.cleanable = report.findings.filter((x) => x.safety !== "Review" && x.safety !== "Protected").reduce((s, x) => s + x.reclaimable, 0);
report.totals.protected = report.findings.filter((x) => x.safety === "Protected").reduce((s, x) => s + x.allocated, 0);
report.totals.review = report.findings.filter((x) => x.safety === "Review").reduce((s, x) => s + x.reclaimable, 0);

const DAY = 86400;
const now = Math.floor(Date.now() / 1000);
const snap = (id: number, daysAgo: number, bytes: number, free: number) => ({ id, root: "\\\\?\\C:\\", taken_at: now - daysAgo * DAY, files: 2_900_000 + id * 21_000, bytes, volume_total: 475 * GB, volume_free: free });
const snapshots = [snap(4, 0, 351 * GB, 124 * GB), snap(3, 7, 338 * GB, 137 * GB), snap(2, 14, 331 * GB, 144 * GB), snap(1, 21, 326 * GB, 149 * GB)];

let purged = 0;
const op = (id: number, target: string, gb: number, more: object = {}) => ({ id, plan_id: 1, rule: "deep.artifact.target", rule_version: 1, target, method: "quarantine", status: "Completed", reason: null, files: 9000, bytes: gb * GB, failed: 0, errors: "[]", quarantine: `op-${id}`, started_at: "2026-12-20 19:24:32", finished_at: "2026-12-20 19:29:30", restored_at: null, purged_at: null as string | null, actor: "user", phase: null, ...more });
const history = [
  op(7, "\\\\?\\C:\\Users\\cardo\\Projects\\App3\\target", 2.4),
  op(6, "\\\\?\\C:\\Users\\cardo\\Projects\\App2\\target", 1.8, { status: "Interrupted" }),
  op(5, "\\\\?\\C:\\Users\\cardo\\Projects\\App1\\node_modules", 0.6, { actor: "schedule" }),
  op(4, "\\\\?\\C:\\Users\\cardo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache", 0, { status: "Rejected", reason: "app_running", quarantine: null }),
  op(3, "\\\\?\\C:\\Users\\cardo\\AppData\\Local\\npm-cache", 1.1, { method: "command", quarantine: null, failed: 2, errors: JSON.stringify([{ path: "C:\\x\\a.lock", message: "in use" }]), status: "PartiallyCompleted" }),
  op(2, "\\\\?\\C:\\Users\\cardo\\Downloads\\setup.exe", 0.2, { restored_at: "2026-12-21 10:00:00", status: "Restored" }),
  op(1, "\\\\?\\C:\\Users\\cardo\\AppData\\Local\\Temp", 3.2, { purged_at: "2026-12-21 10:00:00" }),
];

const handlers = new Map<string, number[]>();
const cbs = new Map<number, (e: unknown) => void>();
let seq = 0;
export const emit = (event: string, payload: unknown) => (handlers.get(event) ?? []).forEach((h) => cbs.get(h)?.({ event, id: 0, payload }));
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

let uninstalled = "";
let last: ReturnType<typeof plan> | null = null;
const plan = (nodesIn: number[], method: string) => ({
  id: 1,
  method,
  ops: nodesIn.map((n) => {
    const fd = report.findings.find((x) => x.node === n)!;
    return { node: n, target: fd.path, rule: fd.rule, rule_version: 1, name: fd.name, safety: fd.safety, method: method === "delete" && fd.method === "quarantine" ? "quarantine" : method, command: [], size: { files: fd.files, logical: fd.allocated, allocated: fd.allocated }, frees: fd.reclaimable, denied: null };
  }),
});

export function install(opts: { theme: string; lang: string; scanned: boolean; update: string | null }) {
  const w = window as unknown as Record<string, unknown>;
  w.__TAURI_INTERNALS__ = {
    transformCallback: (cb: (e: unknown) => void) => {
      cbs.set(++seq, cb);
      return seq;
    },
    unregisterCallback: () => {},
    convertFileSrc: (p: string) => p,
    invoke: async (cmd: string, a: Record<string, any> = {}) => {
      switch (cmd) {
        case "plugin:event|listen": {
          handlers.set(a.event, [...(handlers.get(a.event) ?? []), a.handler]);
          return seq;
        }
        case "plugin:event|unlisten":
          return null;
        case "app_info":
          return {
            version: "1.0.0",
            model_version: 1,
            os: { os: "Windows", version: "11", arch: "x86_64" },
            volumes: [
              { name: "C", mount_point: "C:\\", fs_type: "NTFS", total_bytes: 475 * GB, available_bytes: 124 * GB, removable: false },
              { name: "D", mount_point: "D:\\", fs_type: "NTFS", total_bytes: 931 * GB, available_bytes: 60 * GB, removable: false },
              { name: "E", mount_point: "E:\\", fs_type: "exFAT", total_bytes: 256 * GB, available_bytes: 190 * GB, removable: true },
            ],
            elevated: false,
          };
        case "get_setting":
          return a.key === "theme" ? opts.theme : a.key === "language" ? opts.lang : null;
        case "set_setting":
          if (a.key === "clean_profile") select(a.value);
          return null;
        case "analyzer_get_roots":
          return [row(nodes[0])];
        case "analyzer_get_tree": {
          const q = a.query;
          let ks = nodes[q.node].kids.map((k) => nodes[k]);
          if (q.dirs_only) ks = ks.filter((k) => k.dir);
          const day = (k: Node) => row(k).modified;
          if (q.modified_from || q.modified_to) {
            const all = (id: number): Node[] => nodes[id].kids.flatMap((k) => [nodes[k], ...all(k)]);
            ks = all(q.node).filter((k) => !k.dir && day(k) >= (q.modified_from ?? 0) && day(k) <= (q.modified_to ?? now));
          }
          ks.sort((x, y) => y.size - x.size);
          return { total: ks.length, rows: ks.slice(q.offset ?? 0, (q.offset ?? 0) + q.limit).map(row) };
        }
        case "analyzer_get_treemap":
          return treemap(a.node, a.depth, a.maxItems);
        case "analyzer_get_extensions":
          return stats(a.node);
        case "analyzer_get_details": {
          const n = nodes[a.node];
          const chain: [number, string][] = [];
          for (let c: Node | undefined = n; c; c = c.parent === null ? undefined : nodes[c.parent]) chain.unshift([c.id, c.id === 0 ? "\\\\?\\C:\\" : c.name]);
          return { row: row(n), path: "\\\\?\\" + path(n), ancestors: chain, modified: now - 40 * DAY, created: now - 400 * DAY, readonly: false };
        }
        case "intelligence_run":
          return report;
        case "apps_uninstall":
          uninstalled = a.id;
          return null;
        case "apps_data_preview":
          return (last = { id: 1, method: "quarantine", ops: (a.nodes as number[]).map((node) => ({ node, target: `C:\\Users\\cardo\\AppData\\folder-${node}`, rule: "deep.app-data", rule_version: 1, name: text("Data", "Datos"), safety: "Review", method: "quarantine", command: [], size: { files: 9120, logical: 1460 * MB, allocated: 1460 * MB }, frees: 1460 * MB, denied: null })) });
        case "apps_list": {
          const app = (name: string, version: string, publisher: string, size: number | null, measured: boolean, folders: [string, number][] = [], more: object = {}) => ({
            id: name, name, version, publisher, can_uninstall: true, needed: false, gone: false, store: false, path: `C:\\Program Files\\${name}`, node: measured ? 1 : null, size: size === null ? null : size * MB, measured,
            data: folders.map(([f, mb], i) => ({ node: i + 1, path: `C:\\Users\\cardo\\AppData\\${f}`, allocated: mb * MB, removable: !f.includes("Packages") })),
            ...more,
          });
          return {
            scanned: opts.scanned,
            apps: [
              app("7-Zip", "26.02", "Igor Pavlov", 6, false),
              app("Adobe Photoshop 2026", "27.1", "Adobe Inc.", 9000, true, [["Roaming\\Adobe\\Adobe Photoshop 2026", 210]]),
              app("Docker Desktop", "4.60.0", "Docker Inc.", 3100, true, [["Local\\Docker", 4300], ["Roaming\\Docker", 38]]),
              app("Google Chrome", "143.0.7499.41", "Google LLC", 780, false, [["Local\\Google\\Chrome", 1460]]),
              app("Obsidian", "1.15.0", "Obsidian", 1092, false, [["Roaming\\obsidian", 410]]),
              app("Shakes", "2.0.0", "shakes", null, false, [], { path: null }),
              app("WhatsApp", "2.2649.103.0", "", null, false, [["Local\\Packages\\5319275A.WhatsAppDesktop_cv1g1gvanyjgm", 1890]], { store: true, path: null }),
              app("Microsoft Visual C++ v14 Redistributable (x64)", "14.51", "Microsoft Corporation", 21, false, [], { needed: true }),
            ].filter((a) => a.id !== uninstalled || a.data.length).map((a) => (a.id === uninstalled ? { ...a, gone: true, can_uninstall: false, size: null, path: null } : a)).map((a) => (opts.scanned ? a : { ...a, data: [], measured: false })),
          };
        }
        case "cleanup_preview":
          return (last = plan(a.nodes, a.method));
        case "cleanup_execute": {
          const p = last!;
          report.findings = report.findings.filter((x) => x.rule !== "deep.leftover" || !p.ops.some((o) => o.node === x.node));
          const ops = p.ops.map((o, i) => ({ id: i + 1, node: o.node, target: o.target, rule: o.rule, status: "Completed", reason: null, error: null, outcome: { files: o.size.files, bytes: o.size.allocated, failed: 0, errors: [] }, quarantine: o.method === "quarantine" ? `C:\\Users\\cardo\\AppData\\Local\\Aegis\\Quarantine\\op-${i + 1}` : null, remaining: { files: 0, logical: 0, allocated: 0 } }));
          void (async () => {
            for (const o of ops) {
              await wait(150);
              emit("aegis://cleanup-operation", o);
            }
            emit("aegis://cleanup-done", { plan: 1, status: "Completed", ops, files: ops.reduce((s, o) => s + o.outcome.files, 0), bytes: ops.reduce((s, o) => s + o.outcome.bytes, 0), failed: 0, error: null });
          })();
          return null;
        }
        case "cleanup_history":
          return history;
        case "quarantine_list":
          return history.filter((r) => r.quarantine && !r.restored_at && !r.purged_at);
        case "quarantine_restore":
          if (!a.acceptChanges && a.id === 6) throw { code: "quarantine_changed" };
          history.find((x) => x.id === a.id)!.restored_at = "2026-12-22 20:00:00";
          return { files: 9000, bytes: GB, failed: 0, errors: [] };
        case "plugin:dialog|ask":
          return true;
        case "plugin:dialog|message":
          return "Yes";
        case "quarantine_purge": {
          const r = history.find((x) => x.id === a.id)!;
          for (purged = 0; purged < 1; purged += 0.1) await wait(200);
          r.purged_at = "2026-12-22 20:00:00";
          return { files: r.files, bytes: r.bytes, failed: 0, errors: [] };
        }
        case "purge_progress":
          return [Math.round(9000 * purged), 2 * GB * purged];
        case "tools_status":
          return { trash: { files: 1204, bytes: 3400 * MB }, trash_error: null, docker: { installed: true, build_cache: 4200 * MB, error: null } };
        case "system_status":
          return {
            elevated: false,
            items: [
              { id: "update-download", path: "C:\\Windows\\SoftwareDistribution\\Download", en: "Windows Update download cache", es: "Caché de descargas de Windows Update", info_en: "Update files that Windows already installed.", info_es: "", tool: false, present: true, files: 309229, bytes: 4090 * MB },
              { id: "windows-temp", path: "C:\\Windows\\Temp", en: "System temporary files", es: "Archivos temporales del sistema", info_en: "Files that Windows and programs left in the temp folder.", info_es: "", tool: false, present: true, files: 157, bytes: 6 * MB },
              { id: "component-logs", path: "C:\\Windows\\Logs\\CBS", en: "Component logs", es: "Registros de componentes", info_en: "Logs of Windows updates and repairs.", info_es: "", tool: false, present: true, files: 5, bytes: 346 * MB },
              { id: "delivery-optimization", path: "C:\\Windows\\ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache", en: "Delivery Optimization cache", es: "Caché de Optimización de entrega", info_en: "Update files that Windows shares with other computers.", info_es: "", tool: false, present: true, files: 812, bytes: 1380 * MB },
              { id: "component-store", path: "C:\\Windows\\WinSxS", en: "Replaced Windows components", es: "Componentes de Windows reemplazados", info_en: "Windows removes the old versions of its components with its own tool (DISM).", info_es: "Windows quita las versiones antiguas de sus componentes con su propia herramienta (DISM).", tool: true, present: true, files: 0, bytes: 0 },
            ],
          };
        case "insights_snapshots":
          return snapshots;
        case "insights_alerts":
          return [{ kind: "growth", path: "C:\\Users\\cardo\\01_Desarrollo\\Proyectos_Personales\\Aegis\\target", delta: 11 * GB, after: 25 * GB }, { kind: "filling_up", days: 19 }];
        case "insights_compare":
          return {
            from: snapshots[3],
            to: snapshots[0],
            changes: [
              { path: "C:\\Users\\cardo\\01_Desarrollo\\Proyectos_Personales\\Aegis\\target", before: 14 * GB, after: 25 * GB, delta: 11 * GB, is_file: false },
              { path: "C:\\Users\\cardo\\AppData\\Local\\Docker\\wsl\\disk\\docker_data.vhdx", before: 1 * GB, after: 4.2 * GB, delta: 3.2 * GB, is_file: true },
              { path: "C:\\Windows\\SoftwareDistribution", before: 0.4 * GB, after: 4.1 * GB, delta: 3.7 * GB, is_file: false },
              { path: "C:\\Users\\cardo\\Downloads", before: 4.8 * GB, after: 5.2 * GB, delta: 0.4 * GB, is_file: false },
              { path: "C:\\Users\\cardo\\AppData\\Local\\Temp", before: 5.9 * GB, after: 4.1 * GB, delta: -1.8 * GB, is_file: false },
            ],
          };
        case "insights_history":
          return [[now - 21 * DAY, 9 * GB], [now - 14 * DAY, 14 * GB], [now - 7 * DAY, 19 * GB], [now, 25 * GB]];
        case "schedule_get":
          return { config: { enabled: true, days: 7, rules: ["dev.npm-cache.windows"], background: false }, candidates: [{ id: "dev.npm-cache.windows", name: text("npm cache", "Caché de npm") }, { id: "browser.chrome-cache", name: text("Chrome cache", "Caché de Chrome") }], last: now - 2 * DAY, can_background: true };
        case "check_update":
          return opts.update ? { version: "1.2.0", notes: null, tried: opts.update === "tried" } : null;
        case "install_update": {
          const total = 5.7 * MB;
          for (let d = 0; d <= 1; d += 0.02) {
            await wait(150);
            emit("aegis://update-progress", [d * total, total]);
          }
          emit("aegis://update-progress", [total, total]);
          await wait(4000);
          throw { code: "update", detail: "demo" };
        }
        default:
          return null;
      }
    },
  };
}
