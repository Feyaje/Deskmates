//! Translating incoming payloads (generic, Claude Code hooks, Codex notify,
//! Mudget Studio webhooks) into a single `PetEvent` the UI understands.
//!
//! Messages that start with `@` are translation keys resolved by the UI
//! (see `src/i18n.js`), so the pet speaks the user's language.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Core states first, then the extra animations (characters without them fall back, see pet.js).
pub const STATES: [&str; 19] = [
    "idle", "working", "happy", "waiting", "error", "sleep",
    "reading", "terminal", "celebrate", "wave", "dragged", "sit",
    "look_left", "look_right", "look_up", "yawn", "wake", "insist", "thinking",
];

/// Which "working" animation fits a Claude Code tool: reading for look-ups,
/// terminal for shell commands, typing (working) for edits and everything else.
pub fn state_for_tool(tool: &str) -> &'static str {
    match tool {
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" | "NotebookRead" => "reading",
        "Bash" | "BashOutput" | "KillShell" | "KillBash" | "PowerShell" => "terminal",
        _ => "working",
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PetEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, alias = "msg", skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// How long (ms) the state/bubble should stay before going back to idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<u64>,
}

impl PetEvent {
    fn new(state: &str, message: Option<String>, source: &str) -> Self {
        PetEvent {
            state: Some(state.to_string()),
            message,
            source: Some(source.to_string()),
            url: None,
            duration: None,
        }
    }

    /// Drops unknown states, unsafe urls and over-long text.
    pub fn sanitized(mut self) -> Self {
        if let Some(s) = &self.state {
            let s = s.to_lowercase();
            self.state = if STATES.contains(&s.as_str()) { Some(s) } else { None };
        }
        if let Some(m) = &self.message {
            self.message = Some(truncate(m.trim(), 140));
        }
        if let Some(u) = &self.url {
            if !(u.starts_with("https://") || u.starts_with("http://")) {
                self.url = None;
            }
        }
        self.duration = self.duration.map(|d| d.clamp(500, 120_000));
        self
    }
}

pub fn truncate(s: &str, max: usize) -> String {
    let one_line: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= max {
        one_line
    } else {
        let cut: String = one_line.chars().take(max - 1).collect();
        format!("{cut}…")
    }
}

/// Short, readable tool name for the bubble: MCP tools
/// (`mcp__server__send_message`) become "send message"; long names are cut.
pub fn tool_label(tool: &str) -> String {
    let name = match tool.strip_prefix("mcp__") {
        Some(rest) => rest.rsplit("__").next().unwrap_or(rest).replace('_', " "),
        None => tool.to_string(),
    };
    truncate(&name, 28)
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|x| x.to_string())
}

/// Claude Code hook payload (read from the hook's stdin and POSTed as-is).
pub fn from_claude_code(v: &Value) -> Option<PetEvent> {
    let src = "claude-code";
    let ev = s(v, "hook_event_name")?;
    let e = match ev.as_str() {
        "SessionStart" => {
            let mut e = PetEvent::new("wave", Some("@ready".into()), src);
            e.duration = Some(2500);
            e
        }
        "UserPromptSubmit" => PetEvent::new("thinking", Some("@thinking".into()), src),
        "PreToolUse" => {
            let tool = s(v, "tool_name");
            let state = tool.as_deref().map(state_for_tool).unwrap_or("working");
            PetEvent::new(state, tool.map(|t| format!("@tool:{}", tool_label(&t))), src)
        }
        "PostToolUse" => PetEvent::new("working", None, src),
        "PreCompact" => PetEvent::new("working", Some("@compacting".into()), src),
        "Notification" => PetEvent::new("waiting", s(v, "message").or(Some("@needsYou".into())), src),
        "Stop" => {
            let mut e = PetEvent::new("happy", Some("@done".into()), src);
            e.duration = Some(6000);
            e
        }
        "SubagentStop" => {
            let mut e = PetEvent::new("happy", Some("@subagentDone".into()), src);
            e.duration = Some(2500);
            e
        }
        "SessionEnd" => PetEvent::new("sleep", None, src),
        _ => return None,
    };
    Some(e)
}

/// Codex `notify` payload, e.g. {"type":"agent-turn-complete","last-assistant-message":"..."}.
pub fn from_codex(v: &Value) -> Option<PetEvent> {
    let src = "codex";
    match s(v, "type")?.as_str() {
        "agent-turn-complete" => {
            let msg = s(v, "last-assistant-message")
                .map(|m| truncate(&m, 90))
                .or(Some("@done".into()));
            let mut e = PetEvent::new("happy", msg, src);
            e.duration = Some(7000);
            Some(e)
        }
        "approval-requested" | "user-input-requested" => {
            Some(PetEvent::new("waiting", Some("@needsYou".into()), src))
        }
        other if other.contains("error") || other.contains("fail") => {
            Some(PetEvent::new("error", Some("@failed".into()), src))
        }
        _ => None,
    }
}

/// Mudget Studio webhook. Expected shape:
/// {"event":"task.done","project":"Deskmates","task":{"number":3,"title":"…","url":"…"}}
pub fn from_mudget(v: &Value) -> Option<PetEvent> {
    let src = "mudget";
    let event = s(v, "event")?;
    let task = v.get("task").cloned().unwrap_or(Value::Null);
    let title = s(&task, "title").unwrap_or_default();
    let num = task.get("number").and_then(|n| n.as_i64());
    let label = match num {
        Some(n) => format!("#{n} {title}"),
        None => title,
    };
    let (state, key, dur) = match event.as_str() {
        "task.done" | "task.completed" => ("celebrate", "@taskDone", Some(7000)),
        "task.review" => ("waiting", "@taskReview", None),
        "task.started" | "task.moved" => ("working", "@taskMoved", Some(5000)),
        "task.created" => ("idle", "@taskCreated", Some(5000)),
        "task.assigned_to_me" | "task.user" => ("waiting", "@taskForYou", None),
        "bug.created" => ("error", "@bugCreated", Some(8000)),
        _ => return None,
    };
    let mut e = PetEvent::new(state, Some(format!("{key}|{label}")), src);
    e.duration = dur;
    e.url = s(&task, "url").or_else(|| s(v, "url"));
    Some(e)
}

pub fn from_source(source: &str, v: &Value) -> Option<PetEvent> {
    match source {
        "claude-code" | "claude" => from_claude_code(v),
        "codex" => from_codex(v),
        "mudget" => from_mudget(v),
        _ => serde_json::from_value::<PetEvent>(v.clone()).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_stop_is_happy() {
        let e = from_claude_code(&json!({"hook_event_name":"Stop"})).unwrap();
        assert_eq!(e.state.as_deref(), Some("happy"));
    }

    #[test]
    fn claude_notification_keeps_message() {
        let e = from_claude_code(&json!({"hook_event_name":"Notification","message":"Claude needs your permission to use Bash"})).unwrap();
        assert_eq!(e.state.as_deref(), Some("waiting"));
        assert!(e.message.unwrap().contains("Bash"));
    }

    #[test]
    fn codex_turn_complete() {
        let e = from_codex(&json!({"type":"agent-turn-complete","last-assistant-message":"All tests pass"})).unwrap();
        assert_eq!(e.state.as_deref(), Some("happy"));
        assert_eq!(e.message.as_deref(), Some("All tests pass"));
    }

    #[test]
    fn mudget_done() {
        let e = from_mudget(&json!({"event":"task.done","task":{"number":4,"title":"Login"}})).unwrap();
        assert_eq!(e.message.as_deref(), Some("@taskDone|#4 Login"));
    }

    #[test]
    fn tools_pick_their_animation() {
        let read = from_claude_code(&json!({"hook_event_name":"PreToolUse","tool_name":"Grep"})).unwrap();
        assert_eq!(read.state.as_deref(), Some("reading"));
        let bash = from_claude_code(&json!({"hook_event_name":"PreToolUse","tool_name":"Bash"})).unwrap();
        assert_eq!(bash.state.as_deref(), Some("terminal"));
        let edit = from_claude_code(&json!({"hook_event_name":"PreToolUse","tool_name":"Edit"})).unwrap();
        assert_eq!(edit.state.as_deref(), Some("working"));
        assert_eq!(edit.message.as_deref(), Some("@tool:Edit"));
        let prompt = from_claude_code(&json!({"hook_event_name":"UserPromptSubmit"})).unwrap();
        assert_eq!(prompt.state.as_deref(), Some("thinking"));
        let start = from_claude_code(&json!({"hook_event_name":"SessionStart"})).unwrap();
        assert_eq!(start.state.as_deref(), Some("wave"));
    }

    #[test]
    fn mudget_done_celebrates_and_new_states_pass_sanitizing() {
        let e = from_mudget(&json!({"event":"task.done","task":{"number":1,"title":"x"}})).unwrap();
        assert_eq!(e.state.as_deref(), Some("celebrate"));
        let e = PetEvent { state: Some("Insist".into()), ..Default::default() }.sanitized();
        assert_eq!(e.state.as_deref(), Some("insist"));
    }

    #[test]
    fn long_tool_names_are_shortened() {
        assert_eq!(tool_label("mcp__claude-code-remote__send_message"), "send message");
        assert_eq!(tool_label("Edit"), "Edit");
        assert_eq!(tool_label(&"x".repeat(40)).chars().count(), 28);
        let e = from_claude_code(&json!({"hook_event_name":"PreToolUse","tool_name":"mcp__studio__create_tasks"})).unwrap();
        assert_eq!(e.message.as_deref(), Some("@tool:create tasks"));
    }

    #[test]
    fn sanitizes() {
        let e = PetEvent { state: Some("DANCE".into()), url: Some("file:///etc/passwd".into()), duration: Some(1), ..Default::default() }.sanitized();
        assert_eq!(e.state, None);
        assert_eq!(e.url, None);
        assert_eq!(e.duration, Some(500));
    }
}
