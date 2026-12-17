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
export type SortKey = "name" | "ext" | "logical" | "allocated" | "count";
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
  rel: string | null;
};
export type Page = { total: number; rows: Row[] };
export type Query = {
  node: number;
  search?: string;
  exts?: string[];
  category?: Category | null;
  min_size?: number;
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
  evidence: Evidence[];
};
export type AppStatus = { id: string; name: string; installed: boolean; running: boolean; found: string | null; checked: string[] };
export type Report = {
  catalog_version: number;
  apps: AppStatus[];
  findings: Finding[];
  totals: { recommended: number; cleanable: number; review: number; protected: number };
};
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
  status: string;
  ops: OpResult[];
  files: number;
  bytes: number;
  failed: number;
  error: string | null;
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
export type ScanResult = { metrics?: Metrics; cancelled?: boolean; errors?: { path: string; message: string }[]; error?: string };

export type SystemItem = {
  id: string;
  path: string;
  en: string;
  es: string;
  info_en: string;
  info_es: string;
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
export type Change = { path: string; before: number; after: number; delta: number };
export type Diff = { from: Snapshot; to: Snapshot; changes: Change[] };
export type Alert =
  | { kind: "growth"; path: string; delta: number; after: number }
  | { kind: "low_space"; free_pct: number }
  | { kind: "filling_up"; days: number };
export type ScheduleConfig = { enabled: boolean; days: number; rules: string[] };
export type Schedule = { config: ScheduleConfig; candidates: { id: string; name: { en: string; es: string } }[]; last: number | null };

// Unica puerta al backend: comandos y eventos tipados.
export const ipc = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSetting: (key: string) => invoke<string | null>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  checkUpdate: (channel: Channel) => invoke<UpdateInfo | null>("check_update", { channel }),
  startScan: (roots: string[]) => invoke<number>("start_scan", { roots }),
  cancelScan: () => invoke<void>("cancel_scan"),
  installUpdate: (channel: Channel) => invoke<void>("install_update", { channel }),
  roots: () => invoke<Row[]>("analyzer_get_roots"),
  tree: (query: Query) => invoke<Page>("analyzer_get_tree", { query }),
  treemap: (node: number, depth: number, maxItems: number, metric: Metric) =>
    invoke<TreemapNode>("analyzer_get_treemap", { node, depth, maxItems, metric }),
  stats: (node: number) => invoke<Stats>("analyzer_get_extensions", { node }),
  details: (node: number) => invoke<Details>("analyzer_get_details", { node }),
  recommendations: () => invoke<Report>("intelligence_run"),
  cleanupPreview: (nodes: number[], method: CleanMethod) => invoke<Plan>("cleanup_preview", { nodes, method }),
  cleanupExecute: (plan: number, permanent: boolean) => invoke<void>("cleanup_execute", { plan, permanent }),
  history: () => invoke<OperationRow[]>("cleanup_history"),
  restore: (id: number) => invoke<Outcome>("quarantine_restore", { id }),
  purge: (id: number) => invoke<Outcome>("quarantine_purge", { id }),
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
  "aegis://scan-progress": Metrics;
  "aegis://scan-done": [number, string, ScanResult];
  "aegis://cleanup-operation": OpResult;
  "aegis://cleanup-done": PlanResult;
};
export const onEvent = <K extends keyof Events>(name: K, fn: (payload: Events[K]) => void) =>
  listen<Events[K]>(name, (e) => fn(e.payload));
