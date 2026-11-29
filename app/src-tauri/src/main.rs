#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod events;
mod integrations;
mod server;
mod window;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
struct UserCharacter {
    manifest: Value,
    #[serde(rename = "dataUrl")]
    data_url: String,
}

/// What the menu needs to know about the pet window (sent by the UI).
#[derive(Clone, Debug, Deserialize)]
struct UiState {
    lang: String,
    /// "auto", "light" or "dark".
    #[serde(default = "auto_theme")]
    theme: String,
    /// "front", "left" or "right": which way the characters are turned.
    #[serde(default = "front")]
    facing: String,
    scale: u8,
    /// A short chime when an agent needs you.
    #[serde(default = "yes")]
    sound: bool,
    current: String,
    /// (id, display name) in the UI's order.
    characters: Vec<(String, String)>,
}

fn auto_theme() -> String {
    "auto".into()
}

fn front() -> String {
    "front".into()
}

fn yes() -> bool {
    true
}

impl Default for UiState {
    fn default() -> Self {
        UiState { lang: "en".into(), theme: auto_theme(), facing: front(), scale: 3, sound: true, current: String::new(), characters: Vec::new() }
    }
}

struct AppState(Mutex<UiState>);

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

/// How close (logical px) the pet's bottom must be to the taskbar to snap.
const SNAP_DISTANCE: f64 = 18.0;
/// The page keeps this much (CSS px) under the pet's feet; snapping lets the feet touch the taskbar.
const FEET_GAP: f64 = 4.0;

/// Window tops (physical px) for the two poses on a bottom taskbar: standing
/// with the feet on it, or sitting on its edge with the legs hanging in front
/// of it (`sink` = how far the seat is above the sprite's feet, logical px).
fn pose_targets(win_h: u32, work_bottom: i32, scale: f64, sink: f64) -> (i32, i32) {
    let stand = work_bottom - win_h as i32 + (FEET_GAP * scale).round() as i32;
    (stand, stand + (sink.clamp(0.0, 200.0) * scale).round() as i32)
}

/// The pose target for `sitting` when the window is close to either pose, else `None`.
fn snap_target_y(win_y: i32, win_h: u32, work_bottom: i32, scale: f64, sink: f64, sitting: bool) -> Option<i32> {
    let (stand, sit) = pose_targets(win_h, work_bottom, scale, sink);
    let near = |t: i32| ((win_y - t).abs() as f64) <= SNAP_DISTANCE * scale;
    (near(stand) || near(sit)).then_some(if sitting { sit } else { stand })
}

#[derive(Serialize)]
struct SnapResult {
    /// The pet is on the taskbar now.
    on_taskbar: bool,
    /// It was moved there by this call (play the landing animation).
    moved: bool,
}

/// After a drag (and at start, and when the pet sits down or stands up):
/// puts the pet on the taskbar in the given pose when it is close to it.
#[tauri::command]
fn snap_to_taskbar(app: AppHandle, sink: f64, sitting: bool) -> SnapResult {
    let none = SnapResult { on_taskbar: false, moved: false };
    let Some(win) = app.get_webview_window("main") else { return none };
    let (Ok(pos), Ok(size), Ok(scale)) = (win.outer_position(), win.outer_size(), win.scale_factor()) else { return none };
    let Ok(Some(monitor)) = win.current_monitor() else { return none };
    let area = monitor.work_area();
    let work_bottom = area.position.y + area.size.height as i32;
    match snap_target_y(pos.y, size.height, work_bottom, scale, sink, sitting) {
        Some(y) if y != pos.y => {
            let moved = win.set_position(PhysicalPosition::new(pos.x, y)).is_ok();
            // Stay in front of the taskbar so the hanging legs are visible.
            let _ = win.set_always_on_top(true);
            SnapResult { on_taskbar: moved, moved }
        }
        Some(_) => SnapResult { on_taskbar: true, moved: false },
        None => none,
    }
}

/// Mouse cursor relative to the pet window's centre, in logical pixels
/// (for the eyes that follow it). `None` when it cannot be read.
#[tauri::command]
async fn cursor_offset(app: AppHandle) -> Option<(f64, f64)> {
    let win = app.get_webview_window("main")?;
    let cursor = app.cursor_position().ok()?;
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    let scale = win.scale_factor().ok()?;
    let cx = pos.x as f64 + size.width as f64 / 2.0;
    let cy = pos.y as f64 + size.height as f64 * 0.75;
    Some(((cursor.x - cx) / scale, (cursor.y - cy) / scale))
}

/// Whether the left mouse button is held anywhere on screen. The pet window
/// gets no mouseup after an OS drag, so this tells the UI when a drag has
/// really ended (snapping earlier would fight the drag).
#[tauri::command]
async fn mouse_button_down() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        // SAFETY: GetAsyncKeyState only reads the global key state.
        unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Window height (logical px) for a pet size: room for the pet plus a
/// five-line speech bubble. 2× → 242, 3× → 290 (the default), 4× → 338.
fn window_height_for(scale: u8, frame: f64) -> f64 {
    146.0 + frame.clamp(16.0, 128.0) * scale.clamp(1, 6) as f64
}

/// Resizes the window for the pet size, keeping its bottom edge where it is
/// (so a pet sitting on the taskbar stays there).
#[tauri::command]
fn fit_window(app: AppHandle, scale: u8, frame: Option<f64>) {
    let Some(win) = app.get_webview_window("main") else { return };
    let (Ok(pos), Ok(size), Ok(dpi)) = (win.outer_position(), win.inner_size(), win.scale_factor()) else { return };
    let new_h = (window_height_for(scale, frame.unwrap_or(48.0)) * dpi).round() as u32;
    if new_h == size.height {
        return;
    }
    let bottom = pos.y + size.height as i32;
    let mut top = bottom - new_h as i32;
    // Never grow above the top of the screen (the bubble would be hidden).
    if let Ok(Some(monitor)) = win.current_monitor() {
        top = top.max(monitor.work_area().position.y);
    }
    let _ = win.set_size(tauri::PhysicalSize::new(size.width, new_h));
    let _ = win.set_position(PhysicalPosition::new(pos.x, top));
}

/// Brings the agent's window (terminal, editor) to the front; false if it is gone.
/// Windows may finish activating the clicked pet a moment later and take the
/// foreground back, so it is checked and tried again.
#[tauri::command]
async fn focus_window(handle: u64) -> bool {
    for _ in 0..3 {
        if window::focus(handle) {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if window::is_foreground(handle) {
                return true;
            }
        } else if !window::exists(handle) {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    window::exists(handle)
}

/// While the pet sits on the taskbar the UI calls this every few seconds so
/// the taskbar never ends up in front of the hanging legs.
#[tauri::command]
fn stay_on_top(app: AppHandle) {
    #[cfg(windows)]
    if let Some(Ok(hwnd)) = app.get_webview_window("main").map(|w| w.hwnd()) {
        window::raise_topmost(hwnd.0 as usize as u64);
    }
    #[cfg(not(windows))]
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(true);
    }
}

#[tauri::command]
fn api_port() -> u16 {
    server::port()
}

/// The UI reports language, size and characters; the tray menu follows.
#[tauri::command]
fn sync_ui(app: AppHandle, state: UiState) {
    *app.state::<AppState>().0.lock().unwrap() = state;
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("deskmates"), build_menu(&app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Right-click on the pet: the same menu as the tray, at the cursor.
///
/// Windows only lets a popup menu take the mouse and keyboard when its window
/// is in the foreground; the pet window never takes focus by itself, so the
/// menu could get stuck. It is focused first, and the command is async so the
/// menu is opened on the main thread from there, outside the IPC call.
#[tauri::command]
async fn show_menu(app: AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(win) = handle.get_webview_window("main") else { return };
        let _ = win.set_focus();
        if let Ok(menu) = build_menu(&handle) {
            let _ = win.popup_menu(&menu);
        }
    });
}

// ---------- menu ----------

fn label(lang: &str, key: &str) -> &'static str {
    let tr = lang == "tr";
    match key {
        "characters" => if tr { "Karakter" } else { "Character" },
        "size" => if tr { "Boyut" } else { "Size" },
        "small" => if tr { "Küçük" } else { "Small" },
        "medium" => if tr { "Orta" } else { "Medium" },
        "large" => if tr { "Büyük" } else { "Large" },
        "language" => if tr { "Dil" } else { "Language" },
        "theme" => if tr { "Tema" } else { "Theme" },
        "facing" => if tr { "Yön" } else { "Facing" },
        "front" => if tr { "Önden" } else { "Front" },
        "face_left" => if tr { "Hafif sola dönük" } else { "Turned left" },
        "face_right" => if tr { "Hafif sağa dönük" } else { "Turned right" },
        "auto" => if tr { "Sistemle aynı" } else { "Match system" },
        "light" => if tr { "Açık" } else { "Light" },
        "dark" => if tr { "Koyu" } else { "Dark" },
        "connect" => if tr { "Bağlantılar" } else { "Connections" },
        "claude" => if tr { "Claude Code'a bağlı" } else { "Connected to Claude Code" },
        "codex" => if tr { "Codex'e bağlı" } else { "Connected to Codex" },
        "demo" => if tr { "Demoyu oynat" } else { "Play demo" },
        "summary" => if tr { "Bugünün özeti" } else { "Today's summary" },
        "sound" => if tr { "Sesli uyarı" } else { "Sound alerts" },
        "corner" => if tr { "Köşeye taşı" } else { "Move to corner" },
        "folder" => if tr { "Karakter klasörümü aç" } else { "Open my characters folder" },
        "autostart" => if tr { "Bilgisayarla birlikte başlat" } else { "Start with system" },
        "quit" => if tr { "Çıkış" } else { "Quit" },
        _ => "",
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let ui = app.state::<AppState>().0.lock().unwrap().clone();
    let l = |k| label(&ui.lang, k);
    let home = app.path().home_dir().ok();
    let claude_on = home.as_deref().is_some_and(integrations::claude_connected);
    let codex_on = home.as_deref().is_some_and(integrations::codex_connected);
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);

    let char_items: Vec<CheckMenuItem<R>> = ui
        .characters
        .iter()
        .map(|(id, name)| CheckMenuItem::with_id(app, format!("char:{id}"), name, true, *id == ui.current, None::<&str>))
        .collect::<tauri::Result<_>>()?;
    let char_refs: Vec<&dyn IsMenuItem<R>> = char_items.iter().map(|i| i as &dyn IsMenuItem<R>).collect();
    let characters = Submenu::with_items(app, l("characters"), true, &char_refs)?;

    let size_item = |n: u8, key| CheckMenuItem::with_id(app, format!("size-{n}"), l(key), true, ui.scale == n, None::<&str>);
    let size = Submenu::with_items(app, l("size"), true, &[&size_item(2, "small")?, &size_item(3, "medium")?, &size_item(4, "large")?])?;

    let lang = Submenu::with_items(
        app,
        l("language"),
        true,
        &[
            &CheckMenuItem::with_id(app, "lang-en", "English", true, ui.lang == "en", None::<&str>)?,
            &CheckMenuItem::with_id(app, "lang-tr", "Türkçe", true, ui.lang == "tr", None::<&str>)?,
        ],
    )?;

    let theme_item = |key: &'static str| CheckMenuItem::with_id(app, format!("theme-{key}"), l(key), true, ui.theme == key, None::<&str>);
    let theme = Submenu::with_items(app, l("theme"), true, &[&theme_item("auto")?, &theme_item("light")?, &theme_item("dark")?])?;

    let facing_item = |id: &'static str, key: &'static str| {
        CheckMenuItem::with_id(app, format!("facing-{id}"), l(key), true, ui.facing == id, None::<&str>)
    };
    let facing = Submenu::with_items(
        app,
        l("facing"),
        true,
        &[&facing_item("left", "face_left")?, &facing_item("front", "front")?, &facing_item("right", "face_right")?],
    )?;

    let connect = Submenu::with_items(
        app,
        l("connect"),
        true,
        &[
            &CheckMenuItem::with_id(app, "connect-claude", l("claude"), true, claude_on, None::<&str>)?,
            &CheckMenuItem::with_id(app, "connect-codex", l("codex"), true, codex_on, None::<&str>)?,
        ],
    )?;

    Menu::with_items(
        app,
        &[
            &characters,
            &facing,
            &size,
            &theme,
            &lang,
            &connect,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "summary", l("summary"), true, None::<&str>)?,
            &CheckMenuItem::with_id(app, "sound", l("sound"), true, ui.sound, None::<&str>)?,
            &MenuItem::with_id(app, "demo", l("demo"), true, None::<&str>)?,
            &MenuItem::with_id(app, "corner", l("corner"), true, None::<&str>)?,
            &MenuItem::with_id(app, "folder", l("folder"), true, None::<&str>)?,
            &CheckMenuItem::with_id(app, "autostart", l("autostart"), true, autostart_on, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", l("quit"), true, None::<&str>)?,
        ],
    )
}

fn say(app: &AppHandle, state: &str, message: String) {
    let _ = app.emit(
        "pet-event",
        events::PetEvent { state: Some(state.into()), message: Some(message), duration: Some(6000), ..Default::default() },
    );
}

fn handle_menu(app: &AppHandle, id: &str) {
    let home = app.path().home_dir();
    match id {
        "quit" => app.exit(0),
        "corner" => place_default(app.clone()),
        "folder" => {
            if let Some(dir) = user_characters_dir(app) {
                let _ = app.opener().open_path(dir.to_string_lossy().to_string(), None::<&str>);
            }
        }
        "autostart" => {
            let al = app.autolaunch();
            let _ = if al.is_enabled().unwrap_or(false) { al.disable() } else { al.enable() };
        }
        "connect-claude" => match home.map_err(|e| e.to_string()).and_then(|h| integrations::toggle_claude(&h)) {
            Ok(true) => say(app, "happy", "@claudeOn".into()),
            Ok(false) => say(app, "idle", "@claudeOff".into()),
            Err(e) => say(app, "error", format!("@connectFailed|{e}")),
        },
        "connect-codex" => match home.map_err(|e| integrations::CodexError::Other(e.to_string())).and_then(|h| integrations::toggle_codex(&h)) {
            Ok(true) => say(app, "happy", "@codexOn".into()),
            Ok(false) => say(app, "idle", "@codexOff".into()),
            Err(integrations::CodexError::OtherNotify) => say(app, "error", "@codexBusy".into()),
            Err(integrations::CodexError::Other(e)) => say(app, "error", format!("@connectFailed|{e}")),
        },
        // Character, size, language and demo live in the UI.
        other => {
            let _ = app.emit("tray", other.to_string());
        }
    }
    // Check marks (autostart, connections) may have changed.
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("deskmates"), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn build_tray(app: &AppHandle<Wry>) -> tauri::Result<()> {
    TrayIconBuilder::with_id("deskmates")
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip("Deskmates")
        .menu(&build_menu(app)?)
        .build(app)?;
    Ok(())
}

/// Turn autostart on the very first time the app runs (can be switched off from the menu).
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

/// `deskmates --hook <source>` (JSON on stdin) and `deskmates --codex <json>`:
/// forward to the running pet and exit without opening a window. This is what
/// the Claude Code hooks and the Codex `notify` setting call.
fn cli_mode() -> bool {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--hook") => {
            let source = args.get(2).cloned().unwrap_or_else(|| "claude-code".into());
            let mut body = String::new();
            let _ = std::io::stdin().take(256 * 1024).read_to_string(&mut body);
            if !body.trim().is_empty() {
                let body = window::tag_body(&body, window::agent_window());
                integrations::post_local(server::port(), &format!("/hook/{source}"), &body);
            }
            true
        }
        Some("--codex") => {
            if let Some(json) = args.last().filter(|a| a.trim_start().starts_with('{')) {
                let body = window::tag_body(json, window::agent_window());
                integrations::post_local(server::port(), "/hook/codex", &body);
            }
            true
        }
        _ => false,
    }
}

fn main() {
    if cli_mode() {
        return;
    }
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
        .manage(AppState(Mutex::new(UiState::default())))
        .invoke_handler(tauri::generate_handler![list_user_characters, place_default, api_port, sync_ui, show_menu, snap_to_taskbar, mouse_button_down, cursor_offset, fit_window, focus_window, stay_on_top])
        .on_menu_event(|app, event| handle_menu(app, event.id().as_ref()))
        .setup(|app| {
            let handle = app.handle().clone();
            first_run_autostart(&handle);
            if let Ok(home) = handle.path().home_dir() {
                let _ = integrations::refresh_claude(&home);
            }
            build_tray(&handle)?;
            server::start(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Deskmates");
}

#[cfg(test)]
mod tests {
    use super::snap_target_y;

    #[test]
    fn snaps_only_when_close() {
        // 290 px window, work area ends at 1392 (taskbar below), 100 % scale, no sitting offset.
        let target = 1392 - 290 + 4;
        assert_eq!(snap_target_y(target - 10, 290, 1392, 1.0, 0.0, false), Some(target));
        assert_eq!(snap_target_y(target + 15, 290, 1392, 1.0, 0.0, false), Some(target));
        assert_eq!(snap_target_y(target - 40, 290, 1392, 1.0, 0.0, false), None);
        // 150 % scale: distances grow with it.
        let t2 = 1392 - 435 + 6;
        assert_eq!(snap_target_y(t2 - 25, 435, 1392, 1.5, 0.0, false), Some(t2));
        assert_eq!(snap_target_y(t2 - 30, 435, 1392, 1.5, 0.0, false), None);
    }

    #[test]
    fn window_grows_with_the_pet() {
        assert_eq!(super::window_height_for(3, 48.0), 290.0);
        assert_eq!(super::window_height_for(4, 48.0), 338.0);
        assert_eq!(super::window_height_for(3, 64.0), 338.0);
    }

    #[test]
    fn sitting_sinks_the_window_and_both_poses_count_as_on_taskbar() {
        let stand = 1392 - 290 + 4;
        let sit = stand + 18;
        // Dropped near the standing spot, asked to sit: goes down by the sink.
        assert_eq!(snap_target_y(stand - 5, 290, 1392, 1.0, 18.0, true), Some(sit));
        // Already sitting, stands up again.
        assert_eq!(snap_target_y(sit, 290, 1392, 1.0, 18.0, false), Some(stand));
        // Far below both: not on the taskbar.
        assert_eq!(snap_target_y(sit + 40, 290, 1392, 1.0, 18.0, true), None);
    }
}
