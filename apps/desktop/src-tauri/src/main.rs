#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use tauri::{AppHandle, Url};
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![check_update, install_update])
        .run(tauri::generate_context!())
        .expect("error al iniciar Aegis");
}
