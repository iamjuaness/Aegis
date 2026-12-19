#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aegis_analyzer::{Metric, Page, Query, Row, Stats, Tree, TreeBuilder, TreemapNode};
use aegis_application::{
    cleanup::{self, CleanMethod, Context, OpStatus, Plan},
    insights, intelligence, logging, providers, schedule,
};
use aegis_core::JobStatus;
use aegis_platform::{NativePlatform, OsInfo, Platform, VolumeInfo};
use aegis_providers::{docker, duplicates, system, trash};
use aegis_scanner::{scan, validate_roots, ScanOptions};
use aegis_storage::{SnapshotRow, Storage};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, RwLock,
    },
};
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_updater::UpdaterExt;

// Repo de GitHub donde se publican las releases.
const REPO: &str = "iamjuaness/aegis";

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

/// stable usa la ultima release no-prerelease; alpha/beta usan una release rodante `updates-<canal>`
/// que el workflow de release actualiza con su latest.json.
fn endpoint(channel: &str) -> Result<Url, String> {
    let url = match channel {
        "stable" => format!("https://github.com/{REPO}/releases/latest/download/latest.json"),
        "beta" | "alpha" => {
            format!("https://github.com/{REPO}/releases/download/updates-{channel}/latest.json")
        }
        _ => return Err(format!("unknown channel: {channel}")),
    };
    url.parse().map_err(|e| format!("{e}"))
}

async fn check(
    app: &AppHandle,
    channel: &str,
) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint(channel)?])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_update(app: AppHandle, channel: String) -> Result<Option<UpdateInfo>, String> {
    Ok(check(&app, &channel).await?.map(|u| UpdateInfo {
        version: u.version,
        notes: u.body,
    }))
}

#[tauri::command]
async fn install_update(app: AppHandle, channel: String) -> Result<(), String> {
    if let Some(update) = check(&app, &channel).await? {
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    model_version: u32,
    os: OsInfo,
    volumes: Vec<VolumeInfo>,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let p = NativePlatform;
    AppInfo {
        version: app.package_info().version.to_string(),
        model_version: aegis_core::MODEL_VERSION,
        os: p.os_info(),
        volumes: p.volumes(),
    }
}

#[tauri::command]
fn get_setting(db: State<Mutex<Storage>>, key: String) -> Result<Option<String>, String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .setting(&key)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_setting(
    app: AppHandle,
    db: State<Mutex<Storage>>,
    key: String,
    value: String,
) -> Result<(), String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .set_setting(&key, &value)
        .map_err(|e| e.to_string())?;
    // Evento al frontend: todas las vistas ven el cambio sin recargar.
    app.emit("aegis://setting-changed", (key, value))
        .map_err(|e| e.to_string())
}

/// Un solo analisis activo a la vez; guarda su bandera de cancelacion.
#[derive(Default)]
struct ActiveScan(Mutex<Option<Arc<AtomicBool>>>);

/// Tree of the last scan. Kept in memory: navigation does not scan again.
#[derive(Default)]
struct Analysis(RwLock<Option<Tree>>);

/// Runs after a scan ends, on the scan thread. Used by the scheduled cleanup.
type AfterScan = Box<dyn FnOnce(&AppHandle, JobStatus) + Send>;

#[tauri::command]
fn start_scan(app: AppHandle, roots: Vec<PathBuf>) -> Result<i64, String> {
    begin_scan(&app, roots, None)
}

fn begin_scan(
    app: &AppHandle,
    roots: Vec<PathBuf>,
    then: Option<AfterScan>,
) -> Result<i64, String> {
    let (active, analysis, db) = (
        app.state::<ActiveScan>(),
        app.state::<Analysis>(),
        app.state::<Mutex<Storage>>(),
    );
    let roots = validate_roots(&roots).map_err(|e| e.to_string())?;
    if app.state::<Cleaning>().0.load(Ordering::SeqCst) {
        return Err("a cleanup is running".into());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut a = active.0.lock().map_err(|e| e.to_string())?;
        if a.is_some() {
            return Err("a scan is already running".into());
        }
        *a = Some(cancel.clone());
    }
    // Free the old tree before the new scan fills memory again.
    *analysis.0.write().map_err(|e| e.to_string())? = None;
    let label = roots
        .iter()
        .map(|r| r.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    let id = db
        .lock()
        .map_err(|e| e.to_string())?
        .start_scan(&label)
        .map_err(|e| e.to_string())?;
    let app = app.clone();
    // Hilo propio: la UI nunca espera al recorrido.
    std::thread::spawn(move || {
        let mut tree = TreeBuilder::default();
        let res = scan(
            &roots,
            &ScanOptions::default(),
            &cancel,
            |batch| batch.iter().for_each(|e| tree.push(e)),
            |m| {
                let _ = app.emit("aegis://scan-progress", m);
            },
        );
        let (status, payload) = match res {
            Ok(s) if s.cancelled => (JobStatus::Cancelled, serde_json::to_value(&s)),
            Ok(s) => (JobStatus::Completed, serde_json::to_value(&s)),
            Err(e) => (
                JobStatus::Failed,
                Ok(serde_json::json!({ "error": e.to_string() })),
            ),
        };
        let payload = payload.unwrap_or_default();
        if let Some(n) = payload.get("note").and_then(|n| n.as_str()) {
            logging::info(&format!("scan {id}: {n}"));
        }
        // A cancelled scan keeps its partial tree: the user can still look at it.
        if status != JobStatus::Failed {
            let tree = tree.finish();
            // Only a complete scan is a snapshot: a partial one would look like a shrink.
            if status == JobStatus::Completed {
                save_snapshot(&app, id, &label, &roots[0], &tree);
            }
            *app.state::<Analysis>().0.write().unwrap() = Some(tree);
            trim_memory();
        }
        if let Ok(db) = app.state::<Mutex<Storage>>().lock() {
            let _ = db.finish_scan(id, status, &payload.to_string());
        }
        *app.state::<ActiveScan>().0.lock().unwrap() = None;
        logging::info(&format!("scan {id} {status:?}: {label}"));
        let _ = app.emit("aegis://scan-done", (id, format!("{status:?}"), payload));
        if let Some(f) = then {
            f(&app, status);
        }
    });
    Ok(id)
}

/// Gives the memory that Aegis freed back to Windows. A scan builds a big tree and a cleanup
/// drops one: without this the task manager keeps showing the peak.
fn trim_memory() {
    #[cfg(windows)]
    // SAFETY: both calls take the pseudo handle of this process and have no other input.
    unsafe {
        use windows_sys::Win32::System::{
            ProcessStatus::EmptyWorkingSet, Threading::GetCurrentProcess,
        };
        EmptyWorkingSet(GetCurrentProcess());
    }
}

#[tauri::command]
fn cancel_scan(active: State<ActiveScan>) {
    if let Some(c) = active.0.lock().unwrap().as_ref() {
        c.store(true, Ordering::Relaxed);
    }
}

fn with_tree<T>(a: &State<Analysis>, f: impl FnOnce(&Tree) -> Option<T>) -> Result<T, String> {
    let g = a.0.read().map_err(|e| e.to_string())?;
    let t = g.as_ref().ok_or("no scan results")?;
    f(t).ok_or_else(|| "unknown node".into())
}

#[tauri::command]
fn analyzer_get_roots(analysis: State<Analysis>) -> Result<Vec<Row>, String> {
    with_tree(&analysis, |t| {
        t.roots().iter().map(|&r| t.node(r)).collect()
    })
}

#[tauri::command]
fn analyzer_get_tree(analysis: State<Analysis>, query: Query) -> Result<Page, String> {
    with_tree(&analysis, |t| t.query(&query))
}

#[tauri::command]
fn analyzer_get_treemap(
    analysis: State<Analysis>,
    node: u32,
    depth: u32,
    max_items: usize,
    metric: Metric,
) -> Result<TreemapNode, String> {
    // Limits keep the payload small for any tree size.
    with_tree(&analysis, |t| {
        t.treemap(node, depth.min(4), max_items.min(200), metric)
    })
}

#[tauri::command]
fn analyzer_get_extensions(analysis: State<Analysis>, node: u32) -> Result<Stats, String> {
    with_tree(&analysis, |t| t.stats(node, 500))
}

#[derive(Serialize)]
struct Details {
    row: Row,
    path: PathBuf,
    ancestors: Vec<(u32, String)>,
    /// Seconds since the Unix epoch. None if the file system does not give it.
    modified: Option<u64>,
    created: Option<u64>,
    readonly: Option<bool>,
}

#[tauri::command]
fn analyzer_get_details(analysis: State<Analysis>, node: u32) -> Result<Details, String> {
    let (row, path, ancestors) = with_tree(&analysis, |t| {
        Some((t.node(node)?, t.path(node)?, t.ancestors(node)?))
    })?;
    // Read-only metadata, read now: the file can have changed after the scan.
    let md = std::fs::symlink_metadata(&path).ok();
    let secs = |t: std::io::Result<std::time::SystemTime>| {
        t.ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs())
    };
    Ok(Details {
        row,
        modified: md.as_ref().and_then(|m| secs(m.modified())),
        created: md.as_ref().and_then(|m| secs(m.created())),
        readonly: md.as_ref().map(|m| m.permissions().readonly()),
        path,
        ancestors,
    })
}

/// Recommendations for the last scan. It reads the application state again on each call, so
/// the result follows installs, removals and running apps.
#[tauri::command]
async fn intelligence_run(
    app: AppHandle,
) -> Result<aegis_application::intelligence::Report, String> {
    // A blocking thread: the process list and the walk must not block the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read().map_err(|e| e.to_string())?;
        let t = g.as_ref().ok_or("no scan results")?;
        Ok(aegis_application::intelligence::run(t))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Plans that the user saw and did not confirm yet. A plan runs once.
#[derive(Default)]
struct Plans(Mutex<HashMap<i64, Plan>>);

/// True while a cleanup runs: no scan and no second cleanup meanwhile.
#[derive(Default)]
struct Cleaning(AtomicBool);

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// Root paths of the tree: the scope of a cleanup.
fn tree_roots(t: &Tree) -> Vec<PathBuf> {
    t.roots().iter().filter_map(|&r| t.path(r)).collect()
}

/// Simulation of a cleanup for the selected findings. Nothing changes on disk.
#[tauri::command]
async fn cleanup_preview(
    app: AppHandle,
    nodes: Vec<u32>,
    method: CleanMethod,
) -> Result<Plan, String> {
    blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read().map_err(|e| e.to_string())?;
        let t = g.as_ref().ok_or("no scan results")?;
        let cat = intelligence::catalog();
        let ctx = Context::native(cat, tree_roots(t))?;
        let report = intelligence::run(t);
        let id = app
            .state::<Mutex<Storage>>()
            .lock()
            .map_err(|e| e.to_string())?
            .create_plan(&format!("{method:?}").to_lowercase())
            .map_err(|e| e.to_string())?;
        let plan = cleanup::plan(cat, &ctx, &report, &nodes, method, id);
        app.state::<Plans>()
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .insert(id, plan.clone());
        Ok(plan)
    })
    .await
}

/// Runs a plan that the user confirmed. Each operation is validated again first. Results come
/// as `cleanup-operation` events and one `cleanup-done` event.
#[tauri::command]
fn cleanup_execute(app: AppHandle, plan: i64, permanent: bool) -> Result<(), String> {
    if app
        .state::<ActiveScan>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Err("a scan is running".into());
    }
    let roots = {
        let g = app.state::<Analysis>();
        let g = g.0.read().map_err(|e| e.to_string())?;
        tree_roots(g.as_ref().ok_or("no scan results")?)
    };
    let p = app
        .state::<Plans>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&plan)
        .ok_or("unknown plan")?;
    // A direct deletion or a tool command cannot be undone: the user must say so explicitly.
    let undoable = p
        .ops
        .iter()
        .all(|o| o.denied.is_some() || o.method == CleanMethod::Quarantine);
    if !undoable && !permanent {
        return Err("a cleanup that cannot be undone needs an explicit confirmation".into());
    }
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return Err("a cleanup is running".into());
    }
    std::thread::spawn(move || run_plan(&app, p, roots));
    Ok(())
}

/// Runs a confirmed plan and ends the cleanup state. The caller has set `Cleaning`.
fn run_plan(app: &AppHandle, p: Plan, roots: Vec<PathBuf>) {
    let cat = intelligence::catalog();
    let db = app.state::<Mutex<Storage>>();
    if let Ok(d) = db.lock() {
        let _ = d.set_plan_status(p.id, "Confirmed", false);
    }
    let result = match Context::native(cat, roots) {
        Ok(ctx) => cleanup::execute(cat, &ctx, &db, &p, |op| {
            let _ = app.emit("aegis://cleanup-operation", op);
        }),
        Err(e) => {
            if let Ok(d) = db.lock() {
                let _ = d.set_plan_status(p.id, "Failed", true);
            }
            cleanup::PlanResult {
                plan: p.id,
                status: "Failed".into(),
                ops: Vec::new(),
                files: 0,
                bytes: 0,
                failed: 0,
                error: Some(e),
            }
        }
    };
    // The tree shows what is still on disk, so the analyzer and the recommendations agree.
    if let Ok(mut g) = app.state::<Analysis>().0.write() {
        if let Some(t) = g.as_mut() {
            for op in &result.ops {
                if matches!(
                    op.status,
                    OpStatus::Completed | OpStatus::PartiallyCompleted
                ) {
                    let r = op.remaining;
                    t.mark_cleaned(op.node, r.files as u32, r.logical, r.allocated);
                }
            }
        }
    }
    app.state::<Cleaning>().0.store(false, Ordering::SeqCst);
    logging::info(&format!(
        "cleanup plan {}: {} files, {} bytes, {} failed{}",
        result.plan,
        result.files,
        result.bytes,
        result.failed,
        result
            .error
            .as_deref()
            .map_or(String::new(), |e| format!(", error: {e}"))
    ));
    let _ = app.emit("aegis://cleanup-done", &result);
    trim_memory();
}

#[tauri::command]
fn cleanup_history(db: State<Mutex<Storage>>) -> Result<Vec<aegis_storage::OperationRow>, String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .operations(500)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn quarantine_restore(app: AppHandle, id: i64) -> Result<aegis_cleaner::Outcome, String> {
    blocking(move || {
        let ctx = Context::native(intelligence::catalog(), Vec::new())?;
        cleanup::restore(&ctx, &app.state::<Mutex<Storage>>(), id)
    })
    .await
}

#[tauri::command]
async fn quarantine_purge(app: AppHandle, id: i64) -> Result<aegis_cleaner::Outcome, String> {
    blocking(move || {
        let ctx = Context::native(intelligence::catalog(), Vec::new())?;
        cleanup::purge(&ctx, &app.state::<Mutex<Storage>>(), id)
    })
    .await
}

#[derive(Serialize)]
struct ToolsStatus {
    trash: Option<trash::TrashInfo>,
    trash_error: Option<String>,
    docker: docker::DockerStatus,
}

#[tauri::command]
async fn tools_status() -> Result<ToolsStatus, String> {
    blocking(|| {
        let t = trash::query();
        Ok(ToolsStatus {
            trash_error: t.as_ref().err().map(|e| e.to_string()),
            trash: t.ok(),
            docker: docker::status(),
        })
    })
    .await
}

/// Refuses a provider cleanup while a scan or another cleanup runs.
fn begin_cleaning(app: &AppHandle) -> Result<(), String> {
    if app
        .state::<ActiveScan>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Err("a scan is running".into());
    }
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return Err("a cleanup is running".into());
    }
    Ok(())
}

async fn provider_cleanup(
    app: AppHandle,
    f: impl FnOnce(&Mutex<Storage>) -> Result<aegis_cleaner::Outcome, String> + Send + 'static,
) -> Result<aegis_cleaner::Outcome, String> {
    begin_cleaning(&app)?;
    let h = app.clone();
    let r = blocking(move || f(&h.state::<Mutex<Storage>>())).await;
    app.state::<Cleaning>().0.store(false, Ordering::SeqCst);
    r
}

/// Empties the trash of the OS. The UI asks the user first.
#[derive(Serialize)]
struct SystemStatus {
    elevated: bool,
    items: Vec<system::Item>,
}

/// The system folders of the deep clean, with their sizes.
#[tauri::command]
async fn system_status() -> Result<SystemStatus, String> {
    blocking(|| {
        Ok(SystemStatus {
            elevated: system::is_elevated(),
            items: system::query(),
        })
    })
    .await
}

/// Deletes the contents of one system folder. The UI asks the user first.
#[tauri::command]
async fn system_clean(app: AppHandle, id: String) -> Result<aegis_cleaner::Outcome, String> {
    provider_cleanup(app, move |db| providers::clean_system(db, &id)).await
}

/// Starts Aegis again with administrator rights, then closes this window.
#[tauri::command]
fn restart_elevated(app: AppHandle) -> Result<(), String> {
    system::relaunch_elevated().map_err(|e| e.to_string())?;
    logging::info("restart with administrator rights");
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn trash_empty(app: AppHandle) -> Result<aegis_cleaner::Outcome, String> {
    provider_cleanup(app, providers::empty_trash).await
}

#[tauri::command]
async fn docker_prune(app: AppHandle) -> Result<aegis_cleaner::Outcome, String> {
    provider_cleanup(app, providers::prune_docker).await
}

#[derive(Default)]
struct DupStop(Arc<AtomicBool>);

/// Duplicate files of the last scan with `min` bytes or more. Read only.
#[tauri::command]
async fn duplicates_find(app: AppHandle, min: u64) -> Result<duplicates::Duplicates, String> {
    let stop = app.state::<DupStop>().0.clone();
    stop.store(false, Ordering::SeqCst);
    blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read().map_err(|e| e.to_string())?;
        let t = g.as_ref().ok_or("no scan results")?;
        Ok(duplicates::find(t, min, &stop))
    })
    .await
}

#[tauri::command]
fn duplicates_cancel(stop: State<DupStop>) {
    stop.0.store(true, Ordering::SeqCst);
}

/// Shows a file in the file manager of the OS. Only for a file that exists.
/// Path of the log file, for the Settings view.
#[tauri::command]
fn log_path() -> Option<PathBuf> {
    logging::path()
}

#[tauri::command]
fn reveal_path(path: PathBuf) -> Result<(), String> {
    let md = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !md.is_file() {
        return Err("not a file".into());
    }
    #[cfg(windows)]
    let r = {
        use std::os::windows::process::CommandExt;
        // explorer.exe needs `/select,"path"` as is, without the verbatim prefix. A Windows
        // path cannot contain `"`.
        let s = path.to_string_lossy();
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{s}\""))
            .spawn()
    };
    #[cfg(unix)]
    let r = std::process::Command::new("xdg-open")
        .arg(path.parent().ok_or("no folder")?)
        .spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Saves the totals and the large folders of a complete scan for the history.
fn save_snapshot(app: &AppHandle, scan: i64, label: &str, root: &std::path::Path, tree: &Tree) {
    let (files, bytes, dirs) = insights::capture(tree, insights::MIN_DIR_BYTES);
    let (volume_total, volume_free) = insights::volume_of(root);
    let row = SnapshotRow {
        id: 0,
        root: label.into(),
        taken_at: now_secs(),
        files,
        bytes,
        volume_total,
        volume_free,
    };
    if let Ok(mut d) = app.state::<Mutex<Storage>>().lock() {
        let _ = d.add_snapshot(Some(scan), &row, &dirs);
        let _ = d.prune_snapshots(200);
    }
}

#[tauri::command]
fn insights_snapshots(
    db: State<Mutex<Storage>>,
    root: Option<String>,
) -> Result<Vec<SnapshotRow>, String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .snapshots(root.as_deref(), 500)
        .map_err(|e| e.to_string())
}

/// What changed between two snapshots, the 200 largest changes.
#[tauri::command]
fn insights_compare(
    db: State<Mutex<Storage>>,
    from: i64,
    to: i64,
) -> Result<insights::Diff, String> {
    let d = db.lock().map_err(|e| e.to_string())?;
    let all = d.snapshots(None, 1000).map_err(|e| e.to_string())?;
    let find = |id| {
        all.iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or("unknown snapshot")
    };
    let (from, to) = (find(from)?, find(to)?);
    let mut changes = insights::compare(
        &d.snapshot_dirs(from.id).map_err(|e| e.to_string())?,
        &d.snapshot_dirs(to.id).map_err(|e| e.to_string())?,
    );
    changes.truncate(200);
    Ok(insights::Diff { from, to, changes })
}

/// Size of one folder over time, oldest first: `(taken_at, bytes)`.
#[tauri::command]
fn insights_history(
    db: State<Mutex<Storage>>,
    root: String,
    path: String,
) -> Result<Vec<(i64, u64)>, String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .dir_history(&root, &path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn insights_delete(db: State<Mutex<Storage>>, id: i64) -> Result<(), String> {
    db.lock()
        .map_err(|e| e.to_string())?
        .delete_snapshot(id)
        .map_err(|e| e.to_string())
}

/// Alerts for the newest snapshot of `root`, against the one before it.
#[tauri::command]
fn insights_alerts(
    db: State<Mutex<Storage>>,
    root: String,
) -> Result<Vec<insights::Alert>, String> {
    let d = db.lock().map_err(|e| e.to_string())?;
    let h = d.snapshots(Some(&root), 30).map_err(|e| e.to_string())?;
    let changes = match h.as_slice() {
        [new, old, ..] => insights::compare(
            &d.snapshot_dirs(old.id).map_err(|e| e.to_string())?,
            &d.snapshot_dirs(new.id).map_err(|e| e.to_string())?,
        ),
        _ => Vec::new(),
    };
    let num = |k: &str| {
        d.setting(k)
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u64>().ok())
    };
    let def = insights::Limits::default();
    let lim = insights::Limits {
        growth_bytes: num("alert_growth_mb").map_or(def.growth_bytes, |m| m << 20),
        low_free_pct: num("alert_low_free_pct").map_or(def.low_free_pct, |p| p.min(100) as u8),
    };
    Ok(insights::alerts(&h, &changes, &lim))
}

#[derive(Serialize)]
struct Schedule {
    config: schedule::Config,
    candidates: Vec<schedule::Candidate>,
    /// Unix seconds of the last run.
    last: Option<i64>,
}

#[tauri::command]
fn schedule_get(db: State<Mutex<Storage>>) -> Result<Schedule, String> {
    let last = db
        .lock()
        .map_err(|e| e.to_string())?
        .setting("schedule_last")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok());
    Ok(Schedule {
        config: schedule::load(&db),
        candidates: schedule::candidate_list(intelligence::catalog()),
        last,
    })
}

#[tauri::command]
fn schedule_set(db: State<Mutex<Storage>>, config: schedule::Config) -> Result<(), String> {
    schedule::save(&db, intelligence::catalog(), &config)
}

/// Starts a scheduled run when one is due: a scan of the last scanned location, then a
/// cleanup of the enabled rules. It does nothing while a scan or a cleanup runs.
fn scheduled_tick(app: &AppHandle) {
    let db = app.state::<Mutex<Storage>>();
    let cfg = schedule::load(&db);
    if !cfg.enabled || cfg.rules.is_empty() {
        return;
    }
    let (last, label) = match db.lock() {
        Ok(d) => (
            d.setting("schedule_last")
                .ok()
                .flatten()
                .and_then(|v| v.parse().ok()),
            d.last_scan_root().ok().flatten(),
        ),
        Err(_) => return,
    };
    let Some(label) = label else { return };
    if !schedule::due(last, now_secs() as u64, cfg.days) {
        return;
    }
    let roots = label.split(';').map(PathBuf::from).collect();
    let rules = cfg.rules;
    let then: AfterScan = Box::new(move |app, status| {
        if status == JobStatus::Completed {
            scheduled_cleanup(app, &rules);
        }
    });
    logging::info("scheduled cleanup is due");
    // A failed start (a scan is running) leaves the run due: the next tick tries again.
    if begin_scan(app, roots, Some(then)).is_ok() {
        if let Ok(d) = db.lock() {
            let _ = d.set_setting("schedule_last", &now_secs().to_string());
        }
    }
}

/// Quarantines the findings of the enabled rules on the fresh tree. It never deletes.
fn scheduled_cleanup(app: &AppHandle, rules: &[String]) {
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return;
    }
    let cat = intelligence::catalog();
    let prepared = (|| -> Result<Option<(Plan, Vec<PathBuf>)>, String> {
        let a = app.state::<Analysis>();
        let g = a.0.read().map_err(|e| e.to_string())?;
        let t = g.as_ref().ok_or("no scan results")?;
        let roots = tree_roots(t);
        let ctx = Context::native(cat, roots.clone())?;
        let report = intelligence::run(t);
        let db = app.state::<Mutex<Storage>>();
        Ok(schedule::prepare(cat, &ctx, &report, rules, &db)?.map(|p| (p, roots)))
    })();
    match prepared {
        Ok(Some((p, roots))) => {
            if let Ok(d) = app.state::<Mutex<Storage>>().lock() {
                let _ = d.audit("scheduled_cleanup", &format!("plan {}", p.id), "started");
            }
            run_plan(app, p, roots);
        }
        Ok(None) => {
            logging::info("scheduled cleanup: nothing to clean");
            app.state::<Cleaning>().0.store(false, Ordering::SeqCst);
        }
        Err(e) => {
            logging::error(&format!("scheduled cleanup: {e}"));
            app.state::<Cleaning>().0.store(false, Ordering::SeqCst);
        }
    }
}

/// At start: recover interrupted cleanups, then apply the quarantine retention.
fn maintain(app: AppHandle) {
    let db = app.state::<Mutex<Storage>>();
    cleanup::recover(&db);
    let days = db
        .lock()
        .ok()
        .and_then(|d| d.setting("quarantine_retention_days").ok().flatten())
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    if let Ok(ctx) = Context::native(intelligence::catalog(), Vec::new()) {
        cleanup::apply_retention(&ctx, &db, days);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(ActiveScan::default())
        .manage(Analysis::default())
        .manage(Plans::default())
        .manage(Cleaning::default())
        .manage(DupStop::default())
        .setup(|app| {
            let dir = NativePlatform.user_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            logging::init(&dir.join("logs"));
            logging::info(&format!("start {}", env!("CARGO_PKG_VERSION")));
            app.manage(Mutex::new(Storage::open(&dir.join("aegis.db"))?));
            let h = app.handle().clone();
            std::thread::spawn(move || maintain(h));
            // The schedule runs only while Aegis is open.
            let h = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(300));
                scheduled_tick(&h);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_update,
            app_info,
            get_setting,
            set_setting,
            start_scan,
            cancel_scan,
            analyzer_get_roots,
            analyzer_get_tree,
            analyzer_get_treemap,
            analyzer_get_extensions,
            analyzer_get_details,
            intelligence_run,
            cleanup_preview,
            cleanup_execute,
            cleanup_history,
            quarantine_restore,
            quarantine_purge,
            tools_status,
            trash_empty,
            docker_prune,
            duplicates_find,
            duplicates_cancel,
            insights_snapshots,
            insights_compare,
            insights_history,
            insights_delete,
            insights_alerts,
            schedule_get,
            schedule_set,
            system_status,
            system_clean,
            restart_elevated,
            log_path,
            reveal_path
        ])
        .run(tauri::generate_context!())
        .expect("Aegis could not start");
}
