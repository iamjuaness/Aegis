import { invoke as raw } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { dict, Lang } from "./i18n";

/** `AppError` of aegis-application. The code selects the text. The detail is technical. */
export type ErrorData = { code: string; detail?: string };
export const errorText = (e: ErrorData) => {
  const t = dict[document.documentElement.lang as Lang] ?? dict.en;
  return t.errors[e.code]?.(e.detail ?? "") ?? e.detail ?? e.code;
};
/** Error of a command. `String(e)` gives the text in the language of the user. */
export class CommandError extends Error {
  constructor(readonly data: ErrorData) {
    super(data.code);
  }
  toString() {
    return errorText(this.data);
  }
}
const invoke = <T>(cmd: string, args?: Record<string, unknown>) =>
  raw<T>(cmd, args).catch((e) => {
    throw e?.code ? new CommandError(e) : e;
  });

export type Channel = "stable" | "beta" | "alpha";
export type UpdateInfo = {
  version: string;
  notes: string | null;
  /** The installer of this version already started once, and it did not end well. */
  tried: boolean;
};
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
  elevated: boolean;
};

export type Metrics = {
  files: number;
  dirs: number;
  skipped: number;
  errors: number;
  logical_bytes: number;
  allocated_bytes: number;
  elapsed_ms: number;
  entries_per_sec: number;
};
export type Kind = "File" | "Dir" | "Link";
export type Category = "images" | "video" | "audio" | "documents" | "archives" | "code" | "executables" | "system" | "other";
export const CATEGORIES: Category[] = ["images", "video", "audio", "documents", "archives", "code", "executables", "system", "other"];
export type Metric = "allocated" | "logical" | "count";
export type SortKey = "name" | "ext" | "logical" | "allocated" | "count" | "modified";
export type Row = {
  id: number;
  name: string;
  kind: Kind;
  ext: string | null;
  logical: number;
  allocated: number;
  files: number;
  dirs: number;
  has_children: boolean;
  /** Unix seconds. 0 when unknown. */
  modified: number;
  rel: string | null;
};
export type Page = { total: number; rows: Row[] };
export type Query = {
  node: number;
  search?: string;
  exts?: string[];
  category?: Category | null;
  min_size?: number;
  /** Unix seconds. 0 or absent: no limit. */
  modified_from?: number;
  modified_to?: number;
  dirs_only?: boolean;
  sort?: SortKey;
  asc?: boolean;
  offset?: number;
  limit: number;
};
export type TreemapNode = { id: number | null; name: string; kind: Kind; category: Category | null; value: number; children: TreemapNode[] };
export type ExtStat = { ext: string; category: Category; files: number; logical: number; allocated: number };
export type CatStat = { category: Category; files: number; logical: number; allocated: number };
export type Stats = { extensions: ExtStat[]; categories: CatStat[] };
export type Details = {
  row: Row;
  path: string;
  ancestors: [number, string][];
  modified: number | null;
  created: number | null;
  readonly: boolean | null;
};
export type Safety = "Safe" | "Conditional" | "Review" | "Protected" | "Forbidden";
export type FindingKind = "protected" | "cache" | "temporary" | "residual";
export type Method = "none" | "quarantine" | "direct_delete" | "provider_managed";
export type Risk = "low" | "medium" | "high";
export type Text = { en: string; es: string };
export type Evidence =
  | { kind: "location"; pattern: string }
  | { kind: "app_installed"; app: string; path: string | null }
  | { kind: "app_not_found"; app: string; checked: string[] }
  | { kind: "app_running"; app: string }
  | { kind: "hard_links"; bytes: number }
  | { kind: "idle"; days: number }
  | { kind: "no_program"; folder: string; programs: number }
  | { kind: "project"; marker: string };
export type Finding = {
  node: number;
  path: string;
  rule: string;
  rule_version: number;
  provider: string;
  kind: FindingKind;
  safety: Safety;
  risk: Risk;
  method: Method;
  confidence: number;
  app: string | null;
  name: Text;
  reason: Text;
  allocated: number;
  files: number;
  reclaimable: number;
  recommended: boolean;
  /** Main folder of the project that owns this build or dependency folder. */
  project: string | null;
  evidence: Evidence[];
};
export type Profile = "careful" | "balanced" | "advanced";
export type AppStatus = { id: string; name: string; installed: boolean; running: boolean; found: string | null; checked: string[] };
export type Report = {
  catalog_version: number;
  apps: AppStatus[];
  findings: Finding[];
  totals: { recommended: number; cleanable: number; review: number; protected: number };
  profile: Profile;
};
export type InstalledApp = {
  id: string;
  name: string;
  version: string;
  publisher: string;
  store: boolean;
  path: string | null;
  node: number | null;
  /** Null when neither the scan nor the installer knows it. */
  size: number | null;
  /** The size comes from the scan. If not, the installer declared it. */
  measured: boolean;
  can_uninstall: boolean;
  /** Other programs can need this one, for example a runtime or a driver. */
  needed: boolean;
  /** Uninstalled in this session. Only its data is still here. */
  gone: boolean;
  data: { node: number; path: string; allocated: number; removable: boolean }[];
};
export type Apps = { scanned: boolean; apps: InstalledApp[] };
export type CleanMethod = "quarantine" | "delete" | "command";
export type DenyReason =
  | "protected"
  | "out_of_scope"
  | "unknown"
  | "identity_changed"
  | "link_in_path"
  | "rule_changed"
  | "not_cleanable"
  | "method_not_allowed"
  | "app_running"
  | "cross_volume"
  | "missing";
export type Size = { files: number; logical: number; allocated: number };
export type PlannedOp = {
  node: number;
  target: string;
  rule: string;
  rule_version: number;
  name: Text;
  safety: Safety;
  /** The plan method, or "command" when the tool of the rule cleans the location itself. */
  method: CleanMethod;
  command: string[];
  size: Size;
  /** What a cleanup really frees: a file with a hard link in another place stays on the disk. */
  frees: number;
  denied: DenyReason | null;
};
export type Plan = { id: number; method: CleanMethod; ops: PlannedOp[] };
export type ItemError = { path: string; message: string };
export type Outcome = { files: number; bytes: number; failed: number; errors: ItemError[] };
export type OpStatus = "Completed" | "PartiallyCompleted" | "Failed" | "Rejected";
export type OpResult = {
  id: number;
  node: number;
  target: string;
  rule: string;
  status: OpStatus;
  reason: DenyReason | null;
  error: string | null;
  outcome: Outcome;
  quarantine: string | null;
  remaining: Size;
};
export type PlanResult = {
  plan: number;
  status: OpStatus;
  ops: OpResult[];
  files: number;
  bytes: number;
  failed: number;
  error: ErrorData | null;
};
export type OperationRow = {
  id: number;
  plan_id: number;
  rule: string;
  rule_version: number;
  target: string;
  method: string;
  status: string;
  reason: string | null;
  files: number;
  bytes: number;
  failed: number;
  errors: string | null;
  quarantine: string | null;
  started_at: string;
  finished_at: string | null;
  restored_at: string | null;
  purged_at: string | null;
  /** Who started it: user, schedule or retention. */
  actor: string;
  /** Work that did not end. */
  phase: "purging" | "restoring" | null;
};
export type TrashInfo = { files: number; bytes: number };
export type DockerStatus = { installed: boolean; build_cache: number | null; error: string | null };
export type ToolsStatus = { trash: TrashInfo | null; trash_error: string | null; docker: DockerStatus };
export type DupGroup = { size: number; paths: string[] };
export type Duplicates = {
  groups: DupGroup[];
  total_groups: number;
  wasted: number;
  read: number;
  errors: number;
  cancelled: boolean;
};
export type ScanResult = { metrics?: Metrics; cancelled?: boolean; errors?: { path: string; message: string }[]; error?: ErrorData; changed?: number | null };

export type SystemItem = {
  id: string;
  path: string;
  en: string;
  es: string;
  info_en: string;
  info_es: string;
  /** A tool of Windows cleans it: the size is not known before. */
  tool: boolean;
  present: boolean;
  files: number;
  bytes: number;
};
export type SystemStatus = { elevated: boolean; items: SystemItem[] };
export type Snapshot = {
  id: number;
  root: string;
  /** Unix seconds. */
  taken_at: number;
  files: number;
  bytes: number;
  volume_total: number;
  volume_free: number;
};
export type Change = { path: string; before: number; after: number; delta: number; is_file: boolean };
export type Diff = { from: Snapshot; to: Snapshot; changes: Change[] };
export type Alert =
  | { kind: "growth"; path: string; delta: number; after: number }
  | { kind: "low_space"; free_pct: number }
  | { kind: "filling_up"; days: number };
export type ScheduleConfig = { enabled: boolean; days: number; rules: string[]; background: boolean };
export type Schedule = { config: ScheduleConfig; candidates: { id: string; name: { en: string; es: string } }[]; last: number | null; can_background: boolean };

// Unica puerta al backend: comandos y eventos tipados.
export const ipc = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSetting: (key: string) => invoke<string | null>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  checkUpdate: (channel: Channel) => invoke<UpdateInfo | null>("check_update", { channel }),
  startScan: (roots: string[], full: boolean) => invoke<number>("start_scan", { roots, full }),
  pauseScan: (on: boolean) => invoke<void>("pause_scan", { on }),
  cancelScan: () => invoke<void>("cancel_scan"),
  installUpdate: (channel: Channel) => invoke<void>("install_update", { channel }),
  roots: () => invoke<Row[]>("analyzer_get_roots"),
  tree: (query: Query) => invoke<Page>("analyzer_get_tree", { query }),
  treemap: (node: number, depth: number, maxItems: number, metric: Metric) =>
    invoke<TreemapNode>("analyzer_get_treemap", { node, depth, maxItems, metric }),
  stats: (node: number) => invoke<Stats>("analyzer_get_extensions", { node }),
  details: (node: number) => invoke<Details>("analyzer_get_details", { node }),
  recommendations: () => invoke<Report>("intelligence_run"),
  apps: () => invoke<Apps>("apps_list"),
  uninstall: (id: string) => invoke<void>("apps_uninstall", { id }),
  uninstallList: () => invoke<void>("apps_settings"),
  appDataPreview: (nodes: number[]) => invoke<Plan>("apps_data_preview", { nodes }),
  cleanupPreview: (nodes: number[], method: CleanMethod) => invoke<Plan>("cleanup_preview", { nodes, method }),
  cleanupExecute: (plan: number, permanent: boolean) => invoke<void>("cleanup_execute", { plan, permanent }),
  quarantines: () => invoke<OperationRow[]>("quarantine_list"),
  history: () => invoke<OperationRow[]>("cleanup_history"),
  restore: (id: number, acceptChanges: boolean) => invoke<Outcome>("quarantine_restore", { id, acceptChanges }),
  purge: (id: number) => invoke<Outcome>("quarantine_purge", { id }),
  purgeProgress: () => invoke<[number, number]>("purge_progress"),
  toolsStatus: () => invoke<ToolsStatus>("tools_status"),
  emptyTrash: () => invoke<Outcome>("trash_empty"),
  dockerPrune: () => invoke<Outcome>("docker_prune"),
  findDuplicates: (min: number) => invoke<Duplicates>("duplicates_find", { min }),
  cancelDuplicates: () => invoke<void>("duplicates_cancel"),
  snapshots: (root: string | null) => invoke<Snapshot[]>("insights_snapshots", { root }),
  compare: (from: number, to: number) => invoke<Diff>("insights_compare", { from, to }),
  dirHistory: (root: string, path: string) => invoke<[number, number][]>("insights_history", { root, path }),
  deleteSnapshot: (id: number) => invoke<void>("insights_delete", { id }),
  alerts: (root: string) => invoke<Alert[]>("insights_alerts", { root }),
  schedule: () => invoke<Schedule>("schedule_get"),
  setSchedule: (config: ScheduleConfig) => invoke<void>("schedule_set", { config }),
  systemStatus: () => invoke<SystemStatus>("system_status"),
  systemClean: (id: string) => invoke<Outcome>("system_clean", { id }),
  restartElevated: () => invoke<void>("restart_elevated"),
  logPath: () => invoke<string | null>("log_path"),
  reveal: (path: string) => invoke<void>("reveal_path", { path }),
};

type Events = {
  "aegis://setting-changed": [string, string];
  "aegis://update-progress": [number, number | null];
  "aegis://scan-progress": Metrics;
  "aegis://scan-analyzing": number;
  "aegis://scan-done": [number, string, ScanResult];
  "aegis://cleanup-operation": OpResult;
  "aegis://cleanup-done": PlanResult;
  "aegis://quarantine-changed": null;
};
export const onEvent = <K extends keyof Events>(name: K, fn: (payload: Events[K]) => void) =>
  listen<Events[K]>(name, (e) => fn(e.payload));
