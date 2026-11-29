#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod events;
mod server;

use base64::Engine;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
struct UserCharacter {
    manifest: Value,
    #[serde(rename = "dataUrl")]
    data_url: String,
}

fn user_characters_dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?.join("characters");
    let _ = fs::create_dir_all(&dir);
    Some(dir)
}

/// Characters dropped into <app data>/characters/<id>/ (character.json + sheet png).
#[tauri::command]
fn list_user_characters(app: AppHandle) -> Vec<UserCharacter> {
    let mut out = Vec::new();
    let Some(dir) = user_characters_dir(&app) else { return out };
    let Ok(entries) = fs::read_dir(dir) else { return out };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(text) = fs::read_to_string(path.join("character.json")) else { continue };
        let Ok(mut manifest) = serde_json::from_str::<Value>(&text) else { continue };
        let sheet = manifest.get("sheet").and_then(|s| s.as_str()).unwrap_or("sheet.png").to_string();
        if sheet.contains("..") || sheet.contains('/') || sheet.contains('\\') {
            continue;
        }
        let Ok(bytes) = fs::read(path.join(&sheet)) else { continue };
        if manifest.get("id").is_none() {
            let id = entry.file_name().to_string_lossy().to_string();
            manifest["id"] = Value::String(id);
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        out.push(UserCharacter { manifest, data_url: format!("data:image/png;base64,{b64}") });
    }
    out
}

/// Puts the pet in the bottom-right corner of the primary screen.
#[tauri::command]
fn place_default(app: AppHandle) {
    let Some(win) = app.get_webview_window("main") else { return };
    let Ok(Some(monitor)) = win.primary_monitor() else { return };
    let Ok(size) = win.outer_size() else { return };
    let area = monitor.work_area();
    let x = area.position.x + area.size.width as i32 - size.width as i32 - 16;
    let y = area.position.y + area.size.height as i32 - size.height as i32;
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

#[tauri::command]
fn api_port() -> u16 {
    server::port()
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let next = MenuItem::with_id(app, "next", "Next character", true, None::<&str>)?;
    let demo = MenuItem::with_id(app, "demo", "Play demo", true, None::<&str>)?;
    let size = Submenu::with_items(
        app,
        "Size",
        true,
        &[
            &MenuItem::with_id(app, "size-2", "Small", true, None::<&str>)?,
            &MenuItem::with_id(app, "size-3", "Medium", true, None::<&str>)?,
            &MenuItem::with_id(app, "size-4", "Large", true, None::<&str>)?,
        ],
    )?;
    let lang = Submenu::with_items(
        app,
        "Language",
        true,
        &[
            &MenuItem::with_id(app, "lang-en", "English", true, None::<&str>)?,
            &MenuItem::with_id(app, "lang-tr", "Türkçe", true, None::<&str>)?,
        ],
    )?;
    let autostart = CheckMenuItem::with_id(app, "autostart", "Start with system", true, autostart_on, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "Open my characters folder", true, None::<&str>)?;
    let corner = MenuItem::with_id(app, "corner", "Move to corner", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &next,
            &demo,
            &size,
            &lang,
            &PredefinedMenuItem::separator(app)?,
            &autostart,
            &folder,
            &corner,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let autostart_item = autostart.clone();
    TrayIconBuilder::with_id("deskmates")
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip("Deskmates")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            "corner" => place_default(app.clone()),
            "folder" => {
                if let Some(dir) = user_characters_dir(app) {
                    let _ = app.opener().open_path(dir.to_string_lossy().to_string(), None::<&str>);
                }
            }
            "autostart" => {
                let al = app.autolaunch();
                let on = al.is_enabled().unwrap_or(false);
                let _ = if on { al.disable() } else { al.enable() };
                let _ = autostart_item.set_checked(al.is_enabled().unwrap_or(!on));
            }
            other => {
                let _ = app.emit("tray", other.to_string());
            }
        })
        .build(app)?;
    Ok(())
}

/// Turn autostart on the very first time the app runs (can be switched off from the tray).
fn first_run_autostart(app: &AppHandle) {
    let Ok(dir) = app.path().app_data_dir() else { return };
    let marker = dir.join(".autostart-initialized");
    if marker.exists() {
        return;
    }
    let _ = fs::create_dir_all(&dir);
    let _ = app.autolaunch().enable();
    let _ = fs::write(marker, b"1");
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app.emit("pet-event", events::PetEvent {
                state: Some("happy".into()),
                message: Some("@alreadyRunning".into()),
                duration: Some(2500),
                ..Default::default()
            });
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![list_user_characters, place_default, api_port])
        .setup(|app| {
            let handle = app.handle().clone();
            first_run_autostart(&handle);
            build_tray(&handle)?;
            server::start(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Deskmates");
}
