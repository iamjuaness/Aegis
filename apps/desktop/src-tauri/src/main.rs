#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aegis_core::JobStatus;
use aegis_platform::{NativePlatform, OsInfo, Platform, VolumeInfo};
use aegis_scanner::{scan, validate_roots, ScanOptions};
use aegis_storage::Storage;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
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
        _ => return Err(format!("canal desconocido: {channel}")),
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

#[tauri::command]
fn start_scan(
    app: AppHandle,
    active: State<ActiveScan>,
    db: State<Mutex<Storage>>,
    roots: Vec<PathBuf>,
) -> Result<i64, String> {
    let roots = validate_roots(&roots).map_err(|e| e.to_string())?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut a = active.0.lock().map_err(|e| e.to_string())?;
        if a.is_some() {
            return Err("ya hay un analisis en curso".into());
        }
        *a = Some(cancel.clone());
    }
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
    // Hilo propio: la UI nunca espera al recorrido.
    std::thread::spawn(move || {
        let res = scan(
            &roots,
            &ScanOptions::default(),
            &cancel,
            |_batch| {}, // Etapa 2 persistira/consultara el arbol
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
        if let Ok(db) = app.state::<Mutex<Storage>>().lock() {
            let _ = db.finish_scan(id, status, &payload.to_string());
        }
        *app.state::<ActiveScan>().0.lock().unwrap() = None;
        let _ = app.emit("aegis://scan-done", (id, format!("{status:?}"), payload));
    });
    Ok(id)
}

#[tauri::command]
fn cancel_scan(active: State<ActiveScan>) {
    if let Some(c) = active.0.lock().unwrap().as_ref() {
        c.store(true, Ordering::Relaxed);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(ActiveScan::default())
        .setup(|app| {
            let dir = NativePlatform.user_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Mutex::new(Storage::open(&dir.join("aegis.db"))?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_update,
            app_info,
            get_setting,
            set_setting,
            start_scan,
            cancel_scan
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar Aegis");
}
