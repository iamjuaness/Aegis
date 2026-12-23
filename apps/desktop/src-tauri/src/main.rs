#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aegis_analyzer::{Metric, Page, Query, Row, Stats, Tree, TreemapNode};
use aegis_application::{
    apps,
    cleanup::{self, CleanMethod, Context, OpStatus, Plan},
    error::{AppError, Result},
    insights, intelligence, logging, providers,
    scan::{self, Baseline},
    schedule,
};
use aegis_core::{JobStatus, PlanStatus};
use aegis_platform::{NativePlatform, OsInfo, Platform, VolumeInfo};
use aegis_providers::{apps::Programs, docker, duplicates, system, task, trash};
use aegis_scanner::{validate_roots, Pause, ScanOptions};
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
// The commands with `async` run on another thread: the window must not wait for them.
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_updater::UpdaterExt;

// Repo de GitHub donde se publican las releases.
const REPO: &str = "iamjuaness/aegis";

fn update(e: impl std::fmt::Display) -> AppError {
    AppError::Update(e.to_string())
}

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(e.to_string())
}

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    notes: Option<String>,
    /// Aegis already started the installer of this version, and this version is still not here.
    tried: bool,
}

/// The last version whose installer started.
const UPDATE_TRIED: &str = "update_tried";

/// stable usa la ultima release no-prerelease; alpha/beta usan una release rodante `updates-<canal>`
/// que el workflow de release actualiza con su latest.json.
fn endpoint(channel: &str) -> Result<Url> {
    let url = match channel {
        "stable" => format!("https://github.com/{REPO}/releases/latest/download/latest.json"),
        "beta" | "alpha" => {
            format!("https://github.com/{REPO}/releases/download/updates-{channel}/latest.json")
        }
        _ => return Err(AppError::Update(format!("unknown channel: {channel}"))),
    };
    url.parse().map_err(update)
}

async fn check(app: &AppHandle, channel: &str) -> Result<Option<tauri_plugin_updater::Update>> {
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint(channel)?])
        .map_err(update)?
        // The window waits for an update at the start: a connection that hangs must fail.
        .configure_client(|c| {
            let wait = std::time::Duration::from_secs(20);
            c.connect_timeout(wait).read_timeout(wait)
        })
        .build()
        .map_err(update)?;
    updater.check().await.map_err(update)
}

#[tauri::command]
async fn check_update(app: AppHandle, channel: String) -> Result<Option<UpdateInfo>> {
    let found = check(&app, &channel).await?;
    let tried = app
        .state::<Mutex<Storage>>()
        .lock()?
        .setting(UPDATE_TRIED)?;
    Ok(found.map(|u| UpdateInfo {
        tried: tried.as_ref() == Some(&u.version),
        version: u.version,
        notes: u.body,
    }))
}

/// Installs the update and opens Aegis again. The `update-progress` event gives the bytes that
/// arrived and the total. No scan and no cleanup can start until it ends.
#[tauri::command]
async fn install_update(app: AppHandle, channel: String) -> Result<()> {
    begin_cleaning(&app)?;
    let r = run_update(&app, &channel).await;
    app.state::<Cleaning>().0.store(false, Ordering::SeqCst);
    if let Err(e) = &r {
        logging::error(&format!("update: {e}"));
    }
    r
}

async fn run_update(app: &AppHandle, channel: &str) -> Result<()> {
    let Some(u) = check(app, channel).await? else {
        return Ok(());
    };
    logging::info(&format!("update to {}", u.version));
    let mut done = 0;
    let bytes = u
        .download(
            |n, total| {
                done += n;
                let _ = app.emit("aegis://update-progress", (done, total));
            },
            || {},
        )
        .await
        .map_err(update)?;
    // On Windows, `install` closes Aegis. If the installer fails, the next start must not try
    // the same version again: Aegis would never open.
    app.state::<Mutex<Storage>>()
        .lock()?
        .set_setting(UPDATE_TRIED, &u.version)?;
    u.install(bytes).map_err(update)?;
    app.restart()
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    model_version: u32,
    os: OsInfo,
    volumes: Vec<VolumeInfo>,
    /// Administrator rights: a whole NTFS drive can then be read from its file table.
    elevated: bool,
}

#[tauri::command(async)]
fn app_info(app: AppHandle) -> AppInfo {
    let p = NativePlatform;
    AppInfo {
        version: app.package_info().version.to_string(),
        model_version: aegis_core::MODEL_VERSION,
        os: p.os_info(),
        volumes: p.volumes(),
        elevated: system::is_elevated(),
    }
}

#[tauri::command]
fn get_setting(db: State<Mutex<Storage>>, key: String) -> Result<Option<String>> {
    db.lock()?.setting(&key).map_err(AppError::from)
}

#[tauri::command]
fn set_setting(
    app: AppHandle,
    db: State<Mutex<Storage>>,
    key: String,
    value: String,
) -> Result<()> {
    db.lock()?.set_setting(&key, &value)?;
    // Evento al frontend: todas las vistas ven el cambio sin recargar.
    app.emit("aegis://setting-changed", (key, value))
        .map_err(internal)
}

/// The switches of the scan that runs.
#[derive(Clone, Default)]
struct Control {
    cancel: Arc<AtomicBool>,
    pause: Arc<Pause>,
}

/// Only one scan runs at a time.
#[derive(Default)]
struct ActiveScan(Mutex<Option<Control>>);

/// What the next scan needs to read only the changes. It belongs to the tree in `Analysis`.
#[derive(Default)]
struct LastScan(Mutex<Option<Baseline>>);

/// Tree of the last scan. Kept in memory: navigation does not scan again.
#[derive(Default)]
struct Analysis(RwLock<Option<Tree>>);

/// Runs after a scan ends, on the scan thread. Used by the scheduled cleanup.
type AfterScan = Box<dyn FnOnce(&AppHandle, JobStatus) + Send>;

/// `full` reads everything again. If not, a second scan of a location reads only the changes.
#[tauri::command(async)]
fn start_scan(app: AppHandle, roots: Vec<PathBuf>, full: bool) -> Result<i64> {
    begin_scan(&app, roots, full, None)
}

fn begin_scan(
    app: &AppHandle,
    roots: Vec<PathBuf>,
    full: bool,
    then: Option<AfterScan>,
) -> Result<i64> {
    let (active, analysis, db) = (
        app.state::<ActiveScan>(),
        app.state::<Analysis>(),
        app.state::<Mutex<Storage>>(),
    );
    let roots = validate_roots(&roots)?;
    if app.state::<Cleaning>().0.load(Ordering::SeqCst) {
        return Err(AppError::CleanupRunning);
    }
    let label = roots
        .iter()
        .map(|r| r.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    let control = Control::default();
    let id = {
        let mut a = active.0.lock()?;
        if a.is_some() {
            return Err(AppError::ScanRunning);
        }
        // The log first: after an error here, no scan is active.
        let id = db.lock()?.start_scan(&label)?;
        *a = Some(control.clone());
        id
    };
    // The scan takes the old tree: it changes it, or frees it before a new one needs memory.
    let old = analysis.0.write().unwrap().take();
    let base = app.state::<LastScan>().0.lock().unwrap().take();
    let last = old.zip(base).filter(|_| !full);
    let app = app.clone();
    // Hilo propio: la UI nunca espera al recorrido.
    std::thread::spawn(move || {
        let opts = ScanOptions {
            pause: Some(control.pause.clone()),
            ..ScanOptions::default()
        };
        let res = scan::run(
            &roots,
            last,
            &opts,
            &control.cancel,
            |m| {
                let _ = app.emit("aegis://scan-progress", m);
            },
            || {
                let _ = app.emit("aegis://scan-analyzing", id);
            },
        );
        let (status, payload) = match res {
            Ok(done) => {
                let status = if done.summary.cancelled {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                };
                if let Some(n) = &done.summary.note {
                    logging::info(&format!("scan {id}: {n}"));
                }
                // Only a complete scan is a snapshot: a partial one would look like a shrink.
                if status == JobStatus::Completed {
                    insights::save(&app.state::<Mutex<Storage>>(), id, &label, &done.tree);
                }
                let mut p = serde_json::to_value(&done.summary).unwrap_or_default();
                p["changed"] = done.changed.into();
                // A cancelled scan keeps its partial tree: the user can still look at it.
                *app.state::<Analysis>().0.write().unwrap() = Some(done.tree);
                *app.state::<LastScan>().0.lock().unwrap() = done.next;
                trim_memory();
                (status, p)
            }
            Err(e) => (JobStatus::Failed, serde_json::json!({ "error": e })),
        };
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
        c.cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn pause_scan(active: State<ActiveScan>, on: bool) {
    if let Some(c) = active.0.lock().unwrap().as_ref() {
        c.pause.set(on);
    }
}

fn with_tree<T>(a: &State<Analysis>, f: impl FnOnce(&Tree) -> Option<T>) -> Result<T> {
    let g = a.0.read()?;
    let t = g.as_ref().ok_or(AppError::NoScan)?;
    f(t).ok_or(AppError::Unknown("item"))
}

#[tauri::command(async)]
fn analyzer_get_roots(analysis: State<Analysis>) -> Result<Vec<Row>> {
    with_tree(&analysis, |t| {
        t.roots().iter().map(|&r| t.node(r)).collect()
    })
}

#[tauri::command(async)]
fn analyzer_get_tree(analysis: State<Analysis>, query: Query) -> Result<Page> {
    with_tree(&analysis, |t| t.query(&query))
}

#[tauri::command(async)]
fn analyzer_get_treemap(
    analysis: State<Analysis>,
    node: u32,
    depth: u32,
    max_items: usize,
    metric: Metric,
) -> Result<TreemapNode> {
    // Limits keep the payload small for any tree size.
    with_tree(&analysis, |t| {
        t.treemap(node, depth.min(4), max_items.min(200), metric)
    })
}

#[tauri::command(async)]
fn analyzer_get_extensions(analysis: State<Analysis>, node: u32) -> Result<Stats> {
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

#[tauri::command(async)]
fn analyzer_get_details(analysis: State<Analysis>, node: u32) -> Result<Details> {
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
async fn intelligence_run(app: AppHandle) -> Result<intelligence::Report> {
    // A blocking thread: the process list and the walk must not block the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        let t = g.as_ref().ok_or(AppError::NoScan)?;
        let mut r = intelligence::run(t);
        let saved = app
            .state::<Mutex<Storage>>()
            .lock()?
            .setting("clean_profile")?;
        r.select(intelligence::Profile::parse(saved.as_deref()));
        Ok(r)
    })
    .await
    .map_err(internal)?
}

#[derive(Serialize)]
struct AppList {
    /// False: there is no scan, so no program has a data folder.
    scanned: bool,
    apps: Vec<apps::App>,
}

/// The installed programs, with the sizes of the last scan.
#[tauri::command]
async fn apps_list(app: AppHandle) -> Result<AppList> {
    blocking(move || {
        let programs = Programs::native();
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        Ok(AppList {
            scanned: g.is_some(),
            apps: apps::overview(g.as_ref(), &intelligence::native_env(), &programs),
        })
    })
    .await
}

/// Starts the uninstaller of one program. The UI asks the user first, and the uninstaller asks
/// again in its own window.
#[tauri::command]
async fn apps_uninstall(app: AppHandle, id: String) -> Result<()> {
    if app.state::<Cleaning>().0.load(Ordering::SeqCst) {
        return Err(AppError::CleanupRunning);
    }
    blocking(move || {
        let r = aegis_providers::apps::uninstall(&id);
        let (name, end) = match &r {
            Ok(p) => (p.name.as_str(), "started".to_string()),
            Err(e) => (id.as_str(), format!("failed: {e}")),
        };
        logging::info(&format!("uninstall {name}: {end}"));
        app.state::<Mutex<Storage>>()
            .lock()?
            .audit("user", "uninstall", name, &end)?;
        r.map(|_| ()).map_err(|e| AppError::Tool(e.to_string()))
    })
    .await
}

/// Simulation of a cleanup that moves data folders of programs to quarantine.
#[tauri::command]
async fn apps_data_preview(app: AppHandle, nodes: Vec<u32>) -> Result<Plan> {
    blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        let t = g.as_ref().ok_or(AppError::NoScan)?;
        let env = intelligence::native_env();
        let found = apps::findings(t, &env, &Programs::native(), &nodes);
        if found.is_empty() {
            return Err(AppError::Unknown("data folder"));
        }
        make_plan(&app, t, &found, &nodes, CleanMethod::Quarantine)
    })
    .await
}

/// Opens the list of installed programs of Windows.
#[tauri::command]
fn apps_settings() -> Result<()> {
    #[cfg(windows)]
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:appsfeatures")
        .spawn()?;
    Ok(())
}

/// Plans that the user saw and did not confirm yet. A plan runs once.
#[derive(Default)]
struct Plans(Mutex<HashMap<i64, Plan>>);

/// True while a cleanup runs: no scan and no second cleanup meanwhile.
#[derive(Default)]
struct Cleaning(AtomicBool);

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(internal)?
}

/// Root paths of the tree: the scope of a cleanup.
fn tree_roots(t: &Tree) -> Vec<PathBuf> {
    t.roots().iter().filter_map(|&r| t.path(r)).collect()
}

/// Simulation of a cleanup for the selected findings. Nothing changes on disk.
#[tauri::command]
async fn cleanup_preview(app: AppHandle, nodes: Vec<u32>, method: CleanMethod) -> Result<Plan> {
    blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        let t = g.as_ref().ok_or(AppError::NoScan)?;
        make_plan(&app, t, &intelligence::run(t).findings, &nodes, method)
    })
    .await
}

fn make_plan(
    app: &AppHandle,
    t: &Tree,
    findings: &[intelligence::Finding],
    nodes: &[u32],
    method: CleanMethod,
) -> Result<Plan> {
    let cat = intelligence::catalog();
    let ctx = Context::native(cat, tree_roots(t))?;
    let id = app
        .state::<Mutex<Storage>>()
        .lock()?
        .create_plan(&format!("{method:?}").to_lowercase())?;
    let plan = cleanup::plan(cat, &ctx, findings, nodes, method, id);
    app.state::<Plans>().0.lock()?.insert(id, plan.clone());
    Ok(plan)
}

/// Runs a plan that the user confirmed. Each operation is validated again first. Results come
/// as `cleanup-operation` events and one `cleanup-done` event.
#[tauri::command(async)]
fn cleanup_execute(app: AppHandle, plan: i64, permanent: bool) -> Result<()> {
    if app.state::<ActiveScan>().0.lock()?.is_some() {
        return Err(AppError::ScanRunning);
    }
    let roots = {
        let g = app.state::<Analysis>();
        let g = g.0.read()?;
        tree_roots(g.as_ref().ok_or(AppError::NoScan)?)
    };
    let p = app
        .state::<Plans>()
        .0
        .lock()?
        .remove(&plan)
        .ok_or(AppError::Unknown("plan"))?;
    // A direct deletion or a tool command cannot be undone: the user must say so explicitly.
    let undoable = p
        .ops
        .iter()
        .all(|o| o.denied.is_some() || o.method == CleanMethod::Quarantine);
    if !undoable && !permanent {
        return Err(AppError::NeedsConfirmation);
    }
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return Err(AppError::CleanupRunning);
    }
    std::thread::spawn(move || run_plan(&app, p, roots));
    Ok(())
}

/// Runs a confirmed plan and ends the cleanup state. The caller has set `Cleaning`.
fn run_plan(app: &AppHandle, p: Plan, roots: Vec<PathBuf>) {
    let cat = intelligence::catalog();
    let db = app.state::<Mutex<Storage>>();
    if let Ok(d) = db.lock() {
        let _ = d.set_plan_status(p.id, PlanStatus::Confirmed, false);
    }
    let result = match Context::native(cat, roots) {
        Ok(ctx) => cleanup::execute(cat, &ctx, &db, &p, |op| {
            let _ = app.emit("aegis://cleanup-operation", op);
        }),
        Err(e) => {
            if let Ok(d) = db.lock() {
                let _ = d.set_plan_status(p.id, PlanStatus::Failed, true);
            }
            cleanup::PlanResult {
                plan: p.id,
                status: PlanStatus::Failed,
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
            .as_ref()
            .map_or(String::new(), |e| format!(", error: {e}"))
    ));
    let _ = app.emit("aegis://cleanup-done", &result);
    trim_memory();
}

#[tauri::command(async)]
fn cleanup_history(db: State<Mutex<Storage>>) -> Result<Vec<aegis_storage::OperationRow>> {
    db.lock()?.operations(500).map_err(AppError::from)
}

/// Quarantines on the disk now.
#[tauri::command(async)]
async fn quarantine_list(app: AppHandle) -> Result<Vec<aegis_storage::OperationRow>> {
    blocking(move || cleanup::quarantines(&app.state::<Mutex<Storage>>())).await
}

#[tauri::command]
async fn quarantine_restore(
    app: AppHandle,
    id: i64,
    accept_changes: bool,
) -> Result<aegis_cleaner::Outcome> {
    blocking(move || {
        let ctx = Context::native(intelligence::catalog(), Vec::new())?;
        cleanup::restore(&ctx, &app.state::<Mutex<Storage>>(), id, accept_changes)
    })
    .await
}

#[tauri::command]
async fn quarantine_purge(app: AppHandle, id: i64) -> Result<aegis_cleaner::Outcome> {
    blocking(move || {
        let progress = app.state::<aegis_cleaner::Progress>();
        progress.files.store(0, Ordering::Relaxed);
        progress.bytes.store(0, Ordering::Relaxed);
        let ctx = Context::native(intelligence::catalog(), Vec::new())?;
        cleanup::purge(&ctx, &app.state::<Mutex<Storage>>(), id, "user", &progress)
    })
    .await
}

/// Files and bytes that the purge that runs now removed.
#[tauri::command]
fn purge_progress(p: State<aegis_cleaner::Progress>) -> (u64, u64) {
    (
        p.files.load(Ordering::Relaxed),
        p.bytes.load(Ordering::Relaxed),
    )
}

#[derive(Serialize)]
struct ToolsStatus {
    trash: Option<trash::TrashInfo>,
    trash_error: Option<String>,
    docker: docker::DockerStatus,
}

#[tauri::command]
async fn tools_status() -> Result<ToolsStatus> {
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
fn begin_cleaning(app: &AppHandle) -> Result<()> {
    if app.state::<ActiveScan>().0.lock()?.is_some() {
        return Err(AppError::ScanRunning);
    }
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return Err(AppError::CleanupRunning);
    }
    Ok(())
}

async fn provider_cleanup(
    app: AppHandle,
    f: impl FnOnce(&Mutex<Storage>) -> Result<aegis_cleaner::Outcome> + Send + 'static,
) -> Result<aegis_cleaner::Outcome> {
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
async fn system_status() -> Result<SystemStatus> {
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
async fn system_clean(app: AppHandle, id: String) -> Result<aegis_cleaner::Outcome> {
    provider_cleanup(app, move |db| providers::clean_system(db, &id)).await
}

/// Starts Aegis again with administrator rights, then closes this window.
#[tauri::command]
fn restart_elevated(app: AppHandle) -> Result<()> {
    system::relaunch_elevated()?;
    logging::info("restart with administrator rights");
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn trash_empty(app: AppHandle) -> Result<aegis_cleaner::Outcome> {
    provider_cleanup(app, providers::empty_trash).await
}

#[tauri::command]
async fn docker_prune(app: AppHandle) -> Result<aegis_cleaner::Outcome> {
    provider_cleanup(app, providers::prune_docker).await
}

#[derive(Default)]
struct DupStop(Arc<AtomicBool>);

/// Duplicate files of the last scan with `min` bytes or more. Read only.
#[tauri::command]
async fn duplicates_find(app: AppHandle, min: u64) -> Result<duplicates::Duplicates> {
    let stop = app.state::<DupStop>().0.clone();
    stop.store(false, Ordering::SeqCst);
    blocking(move || {
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        let t = g.as_ref().ok_or(AppError::NoScan)?;
        Ok(duplicates::find(t, min, &stop))
    })
    .await
}

#[tauri::command]
fn duplicates_cancel(stop: State<DupStop>) {
    stop.0.store(true, Ordering::SeqCst);
}

/// Path of the log file, for the Settings view.
#[tauri::command]
fn log_path() -> Option<PathBuf> {
    logging::path()
}

/// Shows a file or a folder in the file manager of the OS.
#[tauri::command]
fn reveal_path(path: PathBuf) -> Result<()> {
    // The item must exist: the file manager gets no other text.
    std::fs::symlink_metadata(&path)?;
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
        .arg(path.parent().unwrap_or(&path))
        .spawn();
    r?;
    Ok(())
}

#[tauri::command(async)]
fn insights_snapshots(db: State<Mutex<Storage>>, root: Option<String>) -> Result<Vec<SnapshotRow>> {
    db.lock()?
        .snapshots(root.as_deref(), 500)
        .map_err(AppError::from)
}

/// What changed between two snapshots, the 200 largest changes.
#[tauri::command(async)]
fn insights_compare(db: State<Mutex<Storage>>, from: i64, to: i64) -> Result<insights::Diff> {
    let d = db.lock()?;
    let all = d.snapshots(None, 1000)?;
    let find = |id| {
        all.iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or(AppError::Unknown("snapshot"))
    };
    let (from, to) = (find(from)?, find(to)?);
    let mut changes = insights::compare(&d.snapshot_dirs(from.id)?, &d.snapshot_dirs(to.id)?);
    changes.truncate(200);
    Ok(insights::Diff { from, to, changes })
}

/// Size of one folder over time, oldest first: `(taken_at, bytes)`.
#[tauri::command(async)]
fn insights_history(
    db: State<Mutex<Storage>>,
    root: String,
    path: String,
) -> Result<Vec<(i64, u64)>> {
    db.lock()?.dir_history(&root, &path).map_err(AppError::from)
}

#[tauri::command(async)]
fn insights_delete(db: State<Mutex<Storage>>, id: i64) -> Result<()> {
    db.lock()?.delete_snapshot(id).map_err(AppError::from)
}

/// Alerts for the newest snapshot of `root`, against the one before it.
#[tauri::command(async)]
fn insights_alerts(db: State<Mutex<Storage>>, root: String) -> Result<Vec<insights::Alert>> {
    let d = db.lock()?;
    let h = d.snapshots(Some(&root), 30)?;
    let changes = match h.as_slice() {
        [new, old, ..] => insights::compare(&d.snapshot_dirs(old.id)?, &d.snapshot_dirs(new.id)?),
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
    /// This system can start a run when no window is open.
    can_background: bool,
}

#[tauri::command(async)]
fn schedule_get(db: State<Mutex<Storage>>) -> Result<Schedule> {
    let last = db
        .lock()?
        .setting("schedule_last")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok());
    Ok(Schedule {
        config: schedule::load(&db),
        candidates: schedule::candidate_list(intelligence::catalog()),
        last,
        can_background: task::SUPPORTED,
    })
}

/// Creates or removes the task of Windows. It exists only while the user wants runs without a
/// window.
fn sync_task(old: &schedule::Config, new: &schedule::Config) -> Result<()> {
    let wants = |c: &schedule::Config| c.enabled && c.background && task::SUPPORTED;
    let done = if wants(new) {
        task::enable(&std::env::current_exe()?)
    } else if wants(old) {
        task::disable()
    } else {
        Ok(())
    };
    done.map_err(|e| AppError::Tool(e.to_string()))
}

#[tauri::command(async)]
fn schedule_set(db: State<Mutex<Storage>>, config: schedule::Config) -> Result<()> {
    sync_task(&schedule::load(&db), &config)?;
    schedule::save(&db, intelligence::catalog(), &config)
}

/// Starts a scheduled run when one is due: a scan of the last scanned location, then a
/// cleanup of the enabled rules. It does nothing while a scan or a cleanup runs.
fn scheduled_tick(app: &AppHandle) {
    let db = app.state::<Mutex<Storage>>();
    let now = aegis_application::now();
    let Some(label) = schedule::next(&db, now) else {
        return;
    };
    let roots = label.split(';').map(PathBuf::from).collect();
    let then: AfterScan = Box::new(move |app, status| {
        let rules = schedule::load(&app.state::<Mutex<Storage>>()).rules;
        if status == JobStatus::Completed && !rules.is_empty() {
            scheduled_cleanup(app, &rules);
        }
    });
    // A failed start (a scan is running) leaves the run due: the next tick tries again.
    if begin_scan(app, roots, false, Some(then)).is_ok() {
        schedule::started(&db, now);
    }
}

/// The run that the task of Windows starts: no window, and only when no Aegis is open.
fn scheduled_run() {
    let Ok(dir) = NativePlatform.user_data_dir() else {
        return;
    };
    logging::init(&dir.join("logs"));
    // Aegis was never open here, or it is open now and has its own clock.
    let lock = std::fs::File::options()
        .write(true)
        .open(dir.join("aegis.lock"));
    if !lock.as_ref().is_ok_and(|f| f.try_lock().is_ok()) {
        return;
    }
    let run = Storage::open(&dir.join("aegis.db"))
        .map_err(AppError::from)
        .and_then(|db| schedule::run_alone(&Mutex::new(db)));
    if let Err(e) = run {
        logging::error(&format!("scheduled run: {e}"));
    }
}

/// Quarantines the findings of the enabled rules on the fresh tree. It never deletes.
fn scheduled_cleanup(app: &AppHandle, rules: &[String]) {
    if app.state::<Cleaning>().0.swap(true, Ordering::SeqCst) {
        return;
    }
    let cat = intelligence::catalog();
    let prepared = (|| -> Result<Option<(Plan, Vec<PathBuf>)>> {
        let a = app.state::<Analysis>();
        let g = a.0.read()?;
        let t = g.as_ref().ok_or(AppError::NoScan)?;
        let roots = tree_roots(t);
        let ctx = Context::native(cat, roots.clone())?;
        let report = intelligence::run(t);
        let db = app.state::<Mutex<Storage>>();
        Ok(schedule::prepare(cat, &ctx, &report, rules, &db)?.map(|p| (p, roots)))
    })();
    match prepared {
        Ok(Some((p, roots))) => {
            let _ = schedule::begin(&app.state::<Mutex<Storage>>(), &p);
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

/// At start: recover interrupted work, then apply the quarantine retention. Only the instance
/// that owns the lock does it: for a second one, the work of the first looks interrupted.
fn maintain(app: AppHandle, lock: std::path::PathBuf) {
    let Ok(f) = std::fs::File::create(lock) else {
        return;
    };
    // After a restart as administrator, the old instance needs a moment to close.
    let mut tries = 0;
    while f.try_lock().is_err() {
        tries += 1;
        if tries > 20 {
            logging::info("another Aegis is open: no recovery in this one");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    // The lock lives as long as the process.
    std::mem::forget(f);
    let db = app.state::<Mutex<Storage>>();
    // The program can be in another folder than the last time.
    let c = schedule::load(&db);
    if let Err(e) = sync_task(&c, &c) {
        logging::error(&format!("task of Windows: {e}"));
    }
    cleanup::recover(&db);
    let days = db
        .lock()
        .ok()
        .and_then(|d| d.setting("quarantine_retention_days").ok().flatten())
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    if let Ok(ctx) = Context::native(intelligence::catalog(), Vec::new()) {
        let n = cleanup::resume(&ctx, &db);
        if n > 0 {
            logging::info(&format!("{n} interrupted quarantine changes completed"));
            let _ = app.emit("aegis://quarantine-changed", ());
        }
        cleanup::apply_retention(&ctx, &db, days);
    }
}

fn main() {
    if std::env::args().any(|a| a == task::ARG) {
        return scheduled_run();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(ActiveScan::default())
        .manage(Analysis::default())
        .manage(LastScan::default())
        .manage(Plans::default())
        .manage(Cleaning::default())
        .manage(DupStop::default())
        .manage(aegis_cleaner::Progress::default())
        .setup(|app| {
            let dir = NativePlatform.user_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            logging::init(&dir.join("logs"));
            logging::info(&format!("start {}", env!("CARGO_PKG_VERSION")));
            app.manage(Mutex::new(Storage::open(&dir.join("aegis.db"))?));
            let h = app.handle().clone();
            let lock = dir.join("aegis.lock");
            std::thread::spawn(move || maintain(h, lock));
            // While Aegis is open, this clock starts the scheduled runs, not the task of Windows.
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
            pause_scan,
            analyzer_get_roots,
            analyzer_get_tree,
            analyzer_get_treemap,
            analyzer_get_extensions,
            analyzer_get_details,
            intelligence_run,
            apps_list,
            apps_uninstall,
            apps_data_preview,
            apps_settings,
            cleanup_preview,
            cleanup_execute,
            cleanup_history,
            quarantine_list,
            quarantine_restore,
            quarantine_purge,
            purge_progress,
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
