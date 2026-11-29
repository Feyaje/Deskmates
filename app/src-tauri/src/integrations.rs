//! One-click connections from the pet's menu.
//!
//! Claude Code: adds hooks to `~/.claude/settings.json` that run
//! `deskmates --hook claude-code` (hook JSON arrives on stdin).
//! Codex: sets `notify = ["<deskmates>", "--codex"]` in `~/.codex/config.toml`.
//!
//! The pet's own executable doubles as the hook command (see `cli_mode` in
//! main.rs), so no curl, Node or shell is needed. Before the first change a
//! copy of the original file is kept next to it (`*.deskmates-backup`).

use serde_json::{json, Map, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CLAUDE_EVENTS: [&str; 9] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "Notification",
    "Stop",
    "SubagentStop",
    "SessionEnd",
];

/// Marks commands we wrote, plus the curl lines from the old manual setup.
fn is_ours(command: &str) -> bool {
    command.contains("--hook claude-code") || command.contains("47321/hook/claude-code")
}

fn exe_path() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.to_string_lossy().replace('\\', "/"))
}

fn backup_once(path: &Path) {
    let backup = PathBuf::from(format!("{}.deskmates-backup", path.display()));
    if path.exists() && !backup.exists() {
        let _ = fs::copy(path, backup);
    }
}

// ---------- Claude Code ----------

pub fn claude_settings_path(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}

fn read_json(path: &Path) -> Result<Value, String> {
    match fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(json!({})),
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.to_string()),
    }
}

/// Removes our hook entries; drops groups and events that become empty.
fn strip_claude_hooks(settings: &mut Value) {
    let Some(hooks) = settings.get_mut("hooks").and_then(|h| h.as_object_mut()) else { return };
    for groups in hooks.values_mut() {
        let Some(groups) = groups.as_array_mut() else { continue };
        for group in groups.iter_mut() {
            if let Some(list) = group.get_mut("hooks").and_then(|l| l.as_array_mut()) {
                list.retain(|h| !h.get("command").and_then(|c| c.as_str()).is_some_and(is_ours));
            }
        }
        groups.retain(|g| g.get("hooks").and_then(|l| l.as_array()).is_none_or(|l| !l.is_empty()));
    }
    hooks.retain(|_, groups| groups.as_array().is_none_or(|g| !g.is_empty()));
    if hooks.is_empty() {
        settings.as_object_mut().map(|o| o.remove("hooks"));
    }
}

pub fn claude_connected_in(settings: &Value) -> bool {
    let Some(hooks) = settings.get("hooks").and_then(|h| h.as_object()) else { return false };
    hooks.values().flat_map(|g| g.as_array().into_iter().flatten()).any(|group| {
        group
            .get("hooks")
            .and_then(|l| l.as_array())
            .is_some_and(|l| l.iter().any(|h| h.get("command").and_then(|c| c.as_str()).is_some_and(is_ours)))
    })
}

pub fn add_claude_hooks(settings: &mut Value, command: &str) {
    strip_claude_hooks(settings);
    if !settings.is_object() {
        *settings = json!({});
    }
    let obj = settings.as_object_mut().unwrap();
    let hooks = obj.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    if !hooks.is_object() {
        *hooks = Value::Object(Map::new());
    }
    let hooks = hooks.as_object_mut().unwrap();
    for event in CLAUDE_EVENTS {
        let mut group = json!({ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] });
        if event.contains("ToolUse") {
            group["matcher"] = json!("*");
        }
        let groups = hooks.entry(event).or_insert_with(|| json!([]));
        if let Some(arr) = groups.as_array_mut() {
            arr.push(group);
        }
    }
}

/// Connected, but with an older set of hooks or another exe path (the app was
/// updated or moved): those hooks need rewriting.
pub fn claude_hooks_outdated(settings: &Value, command: &str) -> bool {
    if !claude_connected_in(settings) {
        return false;
    }
    let commands_for = |event: &str| -> Vec<String> {
        settings["hooks"][event]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|g| g["hooks"].as_array().into_iter().flatten())
            .filter_map(|h| h["command"].as_str())
            .filter(|c| is_ours(c))
            .map(str::to_string)
            .collect()
    };
    CLAUDE_EVENTS.iter().any(|e| commands_for(e) != [command.to_string()])
}

/// At start: brings an existing Claude Code connection up to date (new hook
/// events, new exe path). Does nothing when not connected or already current.
pub fn refresh_claude(home: &Path) -> Result<bool, String> {
    let path = claude_settings_path(home);
    let mut settings = read_json(&path)?;
    let command = format!("\"{}\" --hook claude-code", exe_path()?);
    if !claude_hooks_outdated(&settings, &command) {
        return Ok(false);
    }
    add_claude_hooks(&mut settings, &command);
    backup_once(&path);
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(&path, text + "\n").map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn claude_connected(home: &Path) -> bool {
    read_json(&claude_settings_path(home)).map(|v| claude_connected_in(&v)).unwrap_or(false)
}

/// Turns the Claude Code connection on or off. Returns the new state.
pub fn toggle_claude(home: &Path) -> Result<bool, String> {
    let path = claude_settings_path(home);
    let mut settings = read_json(&path)?;
    let on = !claude_connected_in(&settings);
    if on {
        add_claude_hooks(&mut settings, &format!("\"{}\" --hook claude-code", exe_path()?));
    } else {
        strip_claude_hooks(&mut settings);
    }
    backup_once(&path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(&path, text + "\n").map_err(|e| e.to_string())?;
    Ok(on)
}

// ---------- Codex ----------

pub fn codex_config_path(home: &Path) -> PathBuf {
    home.join(".codex").join("config.toml")
}

fn notify_is_ours(doc: &toml_edit::DocumentMut) -> bool {
    doc.get("notify")
        .and_then(|n| n.as_array())
        .is_some_and(|a| a.iter().any(|v| v.as_str().is_some_and(|s| s == "--codex" || s.contains("deskmate"))))
}

pub fn codex_connected(home: &Path) -> bool {
    fs::read_to_string(codex_config_path(home))
        .ok()
        .and_then(|t| t.parse::<toml_edit::DocumentMut>().ok())
        .is_some_and(|d| notify_is_ours(&d))
}

#[derive(Debug, PartialEq)]
pub enum CodexError {
    /// Another program already uses Codex's single `notify` slot.
    OtherNotify,
    Other(String),
}

/// Edits config.toml text; `None` exe means disconnect.
pub fn set_codex_notify(text: &str, exe: Option<&str>) -> Result<String, CodexError> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| CodexError::Other(e.to_string()))?;
    let ours = notify_is_ours(&doc);
    match exe {
        Some(exe) => {
            if doc.contains_key("notify") && !ours {
                return Err(CodexError::OtherNotify);
            }
            let mut arr = toml_edit::Array::new();
            arr.push(exe);
            arr.push("--codex");
            doc.insert("notify", toml_edit::value(arr));
        }
        None => {
            if ours {
                doc.remove("notify");
            }
        }
    }
    Ok(doc.to_string())
}

/// Turns the Codex connection on or off. Returns the new state.
pub fn toggle_codex(home: &Path) -> Result<bool, CodexError> {
    let path = codex_config_path(home);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(CodexError::Other(e.to_string())),
    };
    let on = !codex_connected(home);
    let exe = if on { Some(exe_path().map_err(CodexError::Other)?) } else { None };
    let new_text = set_codex_notify(&text, exe.as_deref())?;
    backup_once(&path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| CodexError::Other(e.to_string()))?;
    }
    fs::write(&path, new_text).map_err(|e| CodexError::Other(e.to_string()))?;
    Ok(on)
}

// ---------- command-line mode ----------

/// Sends a body to the running pet. Never fails loudly: hooks must not break the agent.
pub fn post_local(port: u16, path: &str, body: &str) {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) else { return };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(request.as_bytes());
    let mut sink = [0u8; 256];
    let _ = stream.read(&mut sink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_hooks_added_and_removed_without_touching_others() {
        let mut s = json!({
            "model": "opus",
            "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "echo mine" }] }] }
        });
        add_claude_hooks(&mut s, "\"C:/x/deskmates.exe\" --hook claude-code");
        assert!(claude_connected_in(&s));
        assert_eq!(s["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(s["hooks"]["PreToolUse"][0]["matcher"], "*");

        // Connecting twice does not duplicate.
        add_claude_hooks(&mut s, "\"C:/y/deskmates.exe\" --hook claude-code");
        assert_eq!(s["hooks"]["Stop"].as_array().unwrap().len(), 2);

        strip_claude_hooks(&mut s);
        assert!(!claude_connected_in(&s));
        assert_eq!(s["hooks"]["Stop"][0]["hooks"][0]["command"], "echo mine");
        assert!(s["hooks"].get("SessionStart").is_none());
        assert_eq!(s["model"], "opus");
    }

    #[test]
    fn outdated_hooks_are_noticed() {
        let cmd = "\"C:/x/deskmates.exe\" --hook claude-code";
        let mut s = json!({});
        assert!(!claude_hooks_outdated(&s, cmd), "not connected: leave alone");
        add_claude_hooks(&mut s, cmd);
        assert!(!claude_hooks_outdated(&s, cmd));
        assert_eq!(s["hooks"]["PostToolUseFailure"][0]["matcher"], "*");
        assert!(claude_hooks_outdated(&s, "\"C:/new/deskmates.exe\" --hook claude-code"));
        s["hooks"].as_object_mut().unwrap().remove("PostToolUse");
        assert!(claude_hooks_outdated(&s, cmd));
    }

    #[test]
    fn old_curl_setup_counts_as_connected() {
        let s = json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":"curl -s -X POST --data-binary @- http://127.0.0.1:47321/hook/claude-code"}]}]}});
        assert!(claude_connected_in(&s));
    }

    #[test]
    fn codex_notify_set_and_removed() {
        let text = "model = \"gpt-5\"\n\n[profiles.fast]\nmodel = \"x\"\n";
        let on = set_codex_notify(text, Some("C:/x/deskmates.exe")).unwrap();
        let doc: toml_edit::DocumentMut = on.parse().unwrap();
        assert!(notify_is_ours(&doc));
        // notify must stay a top-level key, before any table.
        assert!(on.find("notify").unwrap() < on.find("[profiles.fast]").unwrap());
        let off = set_codex_notify(&on, None).unwrap();
        assert!(!off.contains("notify"));
        assert!(off.contains("[profiles.fast]"));
    }

    #[test]
    fn toggles_real_files_and_keeps_backup() {
        let home = std::env::temp_dir().join(format!("deskmates-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::write(claude_settings_path(&home), "\u{feff}{\"theme\":\"dark\",\"model\":\"opus\"}").unwrap();

        assert!(toggle_claude(&home).unwrap());
        assert!(claude_connected(&home));
        let text = fs::read_to_string(claude_settings_path(&home)).unwrap();
        assert!(text.find("theme").unwrap() < text.find("model").unwrap(), "key order kept");
        assert!(home.join(".claude/settings.json.deskmates-backup").exists());
        assert!(!toggle_claude(&home).unwrap());
        assert!(!claude_connected(&home));

        assert!(toggle_codex(&home).unwrap());
        assert!(codex_connected(&home));
        assert!(!toggle_codex(&home).unwrap());
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn codex_keeps_someone_elses_notify() {
        let text = "notify = [\"other-tool\"]\n";
        assert_eq!(set_codex_notify(text, Some("C:/x/deskmates.exe")), Err(CodexError::OtherNotify));
    }
}
