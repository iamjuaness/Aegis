#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aegis_platform::{NativePlatform, OsInfo, Platform, VolumeInfo};
use aegis_storage::Storage;
use serde::Serialize;
use std::sync::Mutex;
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            set_setting
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar Aegis");
}
