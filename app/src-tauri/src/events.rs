//! Translating incoming payloads (generic, Claude Code hooks, Codex notify,
//! Mudget Studio webhooks) into a single `PetEvent` the UI understands.
//!
//! Messages that start with `@` are translation keys resolved by the UI
//! (see `src/i18n.js`), so the pet speaks the user's language.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};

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
    /// Project (folder) the event is about, shown next to the source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Agent session the event belongs to, so parallel sessions can be told apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Native handle of the window the agent runs in (clicking the pet focuses it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
}

impl PetEvent {
    fn new(state: &str, message: Option<String>, source: &str) -> Self {
        PetEvent {
            state: Some(state.to_string()),
            message,
            source: Some(source.to_string()),
            url: None,
            duration: None,
            project: None,
            session: None,
            window: None,
        }
    }

    /// Drops unknown states, unsafe urls and over-long text.
    pub fn sanitized(mut self) -> Self {
        if let Some(s) = &self.state {
            let s = s.to_lowercase();
            self.state = if STATES.contains(&s.as_str()) { Some(s) } else { None };
        }
        if let Some(m) = &self.message {
            self.message = Some(truncate(m.trim(), 200));
        }
        if let Some(p) = &self.project {
            self.project = Some(truncate(p.trim(), 40)).filter(|p| !p.is_empty());
        }
        if let Some(s) = &self.session {
            self.session = Some(truncate(s.trim(), 64)).filter(|s| !s.is_empty());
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
    v.get(key).and_then(|x| x.as_str()).map(|x| x.to_string()).filter(|x| !x.trim().is_empty())
}

/// Last part of a file path (either slash): "C:\\a\\b\\main.rs" -> "main.rs".
pub fn file_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

fn host(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

/// What a Claude Code tool call is doing, in a few words the user can follow:
/// the command (or its description), the file, the search, the page.
/// Returned as a translation key plus detail, e.g. "@reading|main.rs".
pub fn describe_tool(tool: &str, input: &Value) -> String {
    let get = |k: &str| s(input, k);
    let detail = match tool {
        "Bash" | "PowerShell" => get("description").or_else(|| get("command")).map(|c| ("run", truncate(&c, 120))),
        "Read" | "NotebookRead" => get("file_path").or_else(|| get("notebook_path")).map(|p| ("reading", file_name(&p))),
        "Edit" | "MultiEdit" | "NotebookEdit" => get("file_path").or_else(|| get("notebook_path")).map(|p| ("editing", file_name(&p))),
        "Write" => get("file_path").map(|p| ("writing", file_name(&p))),
        "Grep" => get("pattern").map(|p| ("searching", format!("“{}”", truncate(&p, 60)))),
        "Glob" => get("pattern").map(|p| ("findingFiles", truncate(&p, 60))),
        "LS" => get("path").map(|p| ("reading", file_name(&p))),
        "WebFetch" => get("url").map(|u| ("fetching", host(&u))),
        "WebSearch" => get("query").map(|q| ("webSearch", format!("“{}”", truncate(&q, 80)))),
        "Task" | "Agent" => Some(("helper", get("description").map(|d| truncate(&d, 80)).unwrap_or_default())),
        "TodoWrite" => Some(("planning", String::new())),
        _ => None,
    };
    match detail {
        Some((key, d)) if d.is_empty() => format!("@{key}"),
        Some((key, d)) => format!("@{key}|{d}"),
        None => format!("@tool:{}", tool_label(tool)),
    }
}

/// The last thing Claude wrote in a session, read from the end of its
/// transcript (JSONL), so "done" can say what was done. Only .jsonl files,
/// only the last 512 KB.
pub fn last_assistant_text(path: &str) -> Option<String> {
    if !path.ends_with(".jsonl") {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(512 * 1024);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v.get("type").and_then(|t| t.as_str()) != Some("assistant") {
            continue;
        }
        let Some(content) = v.pointer("/message/content").and_then(|c| c.as_array()) else { continue };
        let joined: Vec<&str> = content
            .iter()
            .filter(|c| c.get("type").and_then(|t| t.as_str()) == Some("text"))
            .filter_map(|c| c.get("text").and_then(|t| t.as_str()))
            .collect();
        let plain = joined.join(" ").replace("**", "").replace('`', "").replace("# ", "");
        if !plain.trim().is_empty() {
            return Some(truncate(&plain, 180));
        }
    }
    None
}

/// "Claude needs your permission to use Bash" -> "@permission|Bash".
fn permission_message(message: Option<String>) -> String {
    let tool = message.as_deref().and_then(|m| m.split("permission to use ").nth(1)).map(|t| tool_label(t.trim()));
    match tool {
        Some(t) if !t.is_empty() => format!("@permission|{t}"),
        _ => "@permission".into(),
    }
}

/// The most telling line of a failed tool's error: a test summary ("3 failed"),
/// else a line saying "error", else the first line that is not just "Exit code N".
/// `None` when there is nothing but an exit code (grep finding nothing, `test -f`):
/// that is normal for agents and not worth an alarm.
pub fn error_line(error: &str) -> Option<String> {
    let lines: Vec<&str> = error
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("Exit code"))
        .collect();
    let has = |l: &str, words: &[&str]| {
        let low = l.to_lowercase();
        words.iter().any(|w| low.contains(w))
    };
    let summary = lines.iter().find(|l| {
        has(l, &[" failed", " failing", "test result: failed", "tests failed"]) && l.chars().any(|c| c.is_ascii_digit())
    });
    let pick = summary
        .or_else(|| lines.iter().find(|l| has(l, &["error", "exception", "fatal", "panicked"])))
        .or_else(|| lines.first())?;
    Some(truncate(&pick.replace('`', ""), 140))
}

/// Claude Code hook payload (read from the hook's stdin and POSTed as-is).
pub fn from_claude_code(v: &Value) -> Option<PetEvent> {
    let src = "claude-code";
    let ev = s(v, "hook_event_name")?;
    let mut e = match ev.as_str() {
        "SessionStart" => {
            let mut e = PetEvent::new("wave", Some("@ready".into()), src);
            e.duration = Some(2500);
            e
        }
        "UserPromptSubmit" => {
            let msg = s(v, "prompt").map(|p| format!("@thinkingAbout|“{}”", truncate(&p, 90)));
            PetEvent::new("thinking", msg.or(Some("@thinking".into())), src)
        }
        "PreToolUse" => {
            let tool = s(v, "tool_name");
            let state = tool.as_deref().map(state_for_tool).unwrap_or("working");
            let input = v.get("tool_input").cloned().unwrap_or(Value::Null);
            PetEvent::new(state, tool.map(|t| describe_tool(&t, &input)), src)
        }
        // A tool finished: keep its animation (and stop waiting after an approval).
        "PostToolUse" => PetEvent::new(s(v, "tool_name").as_deref().map(state_for_tool).unwrap_or("working"), None, src),
        "PostToolUseFailure" => {
            let tool = s(v, "tool_name").unwrap_or_default();
            let line = s(v, "error").and_then(|e| error_line(&e));
            if v.get("is_interrupt").and_then(|i| i.as_bool()) == Some(true) || line.is_none() {
                PetEvent::new(state_for_tool(&tool), None, src)
            } else {
                let mut e = PetEvent::new("error", line.map(|l| format!("@failedWith|{l}")), src);
                e.duration = Some(6000);
                e
            }
        }
        "PreCompact" => PetEvent::new("working", Some("@compacting".into()), src),
        "Notification" => {
            let message = s(v, "message");
            let msg = match s(v, "notification_type").as_deref() {
                Some("permission_prompt") => permission_message(message),
                Some("idle_prompt") => "@needsYou".into(),
                _ if message.as_deref().is_some_and(|m| m.contains("permission to use")) => permission_message(message),
                _ => message.unwrap_or_else(|| "@needsYou".into()),
            };
            PetEvent::new("waiting", Some(msg), src)
        }
        "Stop" => {
            let summary = s(v, "transcript_path").and_then(|p| last_assistant_text(&p));
            let msg = summary.map(|t| format!("@doneWith|{t}")).unwrap_or_else(|| "@done".into());
            let mut e = PetEvent::new("happy", Some(msg), src);
            e.duration = Some(10_000);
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
    e.project = s(v, "cwd").map(|c| file_name(&c));
    e.session = s(v, "session_id");
    e.window = v.get("deskmates_window").and_then(|w| w.as_u64());
    Some(e)
}

/// Codex `notify` payload, e.g. {"type":"agent-turn-complete","last-assistant-message":"..."}.
pub fn from_codex(v: &Value) -> Option<PetEvent> {
    let mut e = codex_event(v, "codex")?;
    e.session = s(v, "thread-id").or_else(|| s(v, "thread_id"));
    e.window = v.get("deskmates_window").and_then(|w| w.as_u64());
    Some(e)
}

fn codex_event(v: &Value, src: &str) -> Option<PetEvent> {
    match s(v, "type")?.as_str() {
        "agent-turn-complete" => {
            let msg = s(v, "last-assistant-message")
                .map(|m| truncate(&m, 180))
                .or(Some("@done".into()));
            let mut e = PetEvent::new("happy", msg, src);
            e.duration = Some(10_000);
            e.project = s(v, "cwd").map(|c| file_name(&c));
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
    fn tool_calls_say_what_they_do() {
        let d = |t: &str, i: Value| describe_tool(t, &i);
        assert_eq!(d("Bash", json!({"command":"npm test","description":"Run the tests"})), "@run|Run the tests");
        assert_eq!(d("Bash", json!({"command":"cargo build"})), "@run|cargo build");
        assert_eq!(d("Read", json!({"file_path":"C:\\x\\src\\main.rs"})), "@reading|main.rs");
        assert_eq!(d("Edit", json!({"file_path":"/a/b/style.css"})), "@editing|style.css");
        assert_eq!(d("Grep", json!({"pattern":"snap_to_taskbar"})), "@searching|“snap_to_taskbar”");
        assert_eq!(d("WebFetch", json!({"url":"https://docs.rs/tauri/latest"})), "@fetching|docs.rs");
        assert_eq!(d("Task", json!({"description":"Check overflow"})), "@helper|Check overflow");
        assert_eq!(d("TodoWrite", json!({})), "@planning");
        assert_eq!(d("mcp__studio__create_tasks", json!({})), "@tool:create tasks");
        assert_eq!(d("Read", json!({})), "@tool:Read");
    }

    #[test]
    fn prompt_project_and_done_summary() {
        let e = from_claude_code(&json!({"hook_event_name":"UserPromptSubmit","prompt":"fix the tail","cwd":"C:\\Users\\me\\Deskmates"})).unwrap();
        assert_eq!(e.message.as_deref(), Some("@thinkingAbout|“fix the tail”"));
        assert_eq!(e.project.as_deref(), Some("Deskmates"));

        let path = std::env::temp_dir().join(format!("deskmates-transcript-{}.jsonl", std::process::id()));
        std::fs::write(&path, concat!(
            "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"Fixed the **tail** in `pati`.\"}]}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\"}]}}\n"
        )).unwrap();
        let stop = from_claude_code(&json!({"hook_event_name":"Stop","transcript_path": path.to_string_lossy()})).unwrap();
        assert_eq!(stop.message.as_deref(), Some("@doneWith|Fixed the tail in pati."));
        let _ = std::fs::remove_file(&path);
        assert_eq!(last_assistant_text("C:/not-a-transcript.txt"), None);
    }

    #[test]
    fn approvals_say_which_tool() {
        let e = from_claude_code(&json!({"hook_event_name":"Notification","notification_type":"permission_prompt",
            "message":"Claude needs your permission to use Bash","session_id":"abc","deskmates_window":77})).unwrap();
        assert_eq!(e.message.as_deref(), Some("@permission|Bash"));
        assert_eq!(e.session.as_deref(), Some("abc"));
        assert_eq!(e.window, Some(77));
        let idle = from_claude_code(&json!({"hook_event_name":"Notification","notification_type":"idle_prompt","message":"Claude is waiting for your input"})).unwrap();
        assert_eq!(idle.message.as_deref(), Some("@needsYou"));
        let after = from_claude_code(&json!({"hook_event_name":"PostToolUse","tool_name":"Bash"})).unwrap();
        assert_eq!(after.state.as_deref(), Some("terminal"));
        assert_eq!(after.message, None);
    }

    #[test]
    fn failures_show_the_telling_line() {
        assert_eq!(error_line("Exit code 1"), None);
        assert_eq!(error_line("Exit code 1\n\n"), None);
        assert_eq!(error_line("Exit code 101\nrunning 3 tests\ntest a ... FAILED\ntest result: FAILED. 2 passed; 1 failed").as_deref(),
            Some("test result: FAILED. 2 passed; 1 failed"));
        assert_eq!(error_line("Exit code 1\nnpm WARN x\nError: Cannot find module 'y'").as_deref(), Some("Error: Cannot find module 'y'"));
        assert_eq!(error_line("File does not exist.").as_deref(), Some("File does not exist."));

        let e = from_claude_code(&json!({"hook_event_name":"PostToolUseFailure","tool_name":"Bash","error":"Exit code 1\nerror[E0425]: cannot find value `x`"})).unwrap();
        assert_eq!(e.state.as_deref(), Some("error"));
        assert_eq!(e.message.as_deref(), Some("@failedWith|error[E0425]: cannot find value x"));
        let quiet = from_claude_code(&json!({"hook_event_name":"PostToolUseFailure","tool_name":"Bash","error":"Exit code 1"})).unwrap();
        assert_eq!(quiet.state.as_deref(), Some("terminal"));
        let stopped = from_claude_code(&json!({"hook_event_name":"PostToolUseFailure","tool_name":"Bash","error":"boom","is_interrupt":true})).unwrap();
        assert_eq!(stopped.message, None);
    }

    #[test]
    fn codex_carries_thread_and_window() {
        let e = from_codex(&json!({"type":"agent-turn-complete","thread-id":"t1","deskmates_window":5})).unwrap();
        assert_eq!(e.session.as_deref(), Some("t1"));
        assert_eq!(e.window, Some(5));
    }

    #[test]
    fn sanitizes() {
        let e = PetEvent { state: Some("DANCE".into()), url: Some("file:///etc/passwd".into()), duration: Some(1), ..Default::default() }.sanitized();
        assert_eq!(e.state, None);
        assert_eq!(e.url, None);
        assert_eq!(e.duration, Some(500));
    }
}
