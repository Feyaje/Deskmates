//! Local HTTP API on 127.0.0.1. Anything on this machine can make the pet react:
//!
//!   GET  /health
//!   GET  /event?state=happy&message=Done
//!   POST /event                 {"state":"happy","message":"Done","url":"https://…","duration":5000}
//!   POST /hook/claude-code      raw Claude Code hook JSON (pipe stdin with curl --data-binary @-)
//!   POST /hook/codex            raw Codex notify JSON
//!   POST /hook/mudget           Mudget Studio webhook JSON
//!
//! Requests carrying an `Origin` header (i.e. coming from a web page in a
//! browser) are rejected, so websites cannot drive the pet.

use crate::events::{from_source, PetEvent};
use serde_json::Value;
use std::io::Read;
use tauri::{AppHandle, Emitter};
use tiny_http::{Header, Method, Response, Server};

pub const DEFAULT_PORT: u16 = 47321;

pub fn port() -> u16 {
    std::env::var("DESKMATES_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

fn json_response(code: u16, body: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    Response::from_string(body).with_status_code(code).with_header(header)
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let addr = format!("127.0.0.1:{}", port());
        let server = match Server::http(&addr) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("deskmates: could not listen on {addr}: {e}");
                return;
            }
        };
        for mut req in server.incoming_requests() {
            if req.headers().iter().any(|h| h.field.equiv("Origin")) {
                let _ = req.respond(json_response(403, r#"{"ok":false,"error":"browser requests are not allowed"}"#));
                continue;
            }
            let url = req.url().to_string();
            let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
            let path = path.trim_end_matches('/').to_string();
            let query = query.to_string();

            let method = req.method().clone();
            let mut body = String::new();
            if method == Method::Post {
                let _ = req.as_reader().take(256 * 1024).read_to_string(&mut body);
                // Windows tools (PowerShell Set-Content/Out-File) often prepend a UTF-8 BOM.
                if let Some(rest) = body.strip_prefix('\u{feff}') {
                    body = rest.to_string();
                }
            }

            let result: Result<Option<PetEvent>, String> = match (&method, path.as_str()) {
                (Method::Get, "/health") | (Method::Get, "") => {
                    let _ = req.respond(json_response(200, r#"{"ok":true,"app":"deskmates"}"#));
                    continue;
                }
                (Method::Get, "/event") => {
                    let mut e = PetEvent::default();
                    for (k, v) in form_urlencoded::parse(query.as_bytes()) {
                        match k.as_ref() {
                            "state" => e.state = Some(v.into_owned()),
                            "message" | "msg" => e.message = Some(v.into_owned()),
                            "url" => e.url = Some(v.into_owned()),
                            "source" => e.source = Some(v.into_owned()),
                            "duration" => e.duration = v.parse().ok(),
                            _ => {}
                        }
                    }
                    Ok(Some(e))
                }
                (Method::Post, "/event") => serde_json::from_str::<PetEvent>(&body)
                    .map(Some)
                    .map_err(|e| e.to_string()),
                (Method::Post, p) if p.starts_with("/hook/") => {
                    let source = &p["/hook/".len()..];
                    serde_json::from_str::<Value>(&body)
                        .map(|v| from_source(source, &v))
                        .map_err(|e| e.to_string())
                }
                _ => {
                    let _ = req.respond(json_response(404, r#"{"ok":false,"error":"not found"}"#));
                    continue;
                }
            };

            match result {
                Ok(Some(ev)) => {
                    let ev = ev.sanitized();
                    let _ = app.emit("pet-event", &ev);
                    let _ = req.respond(json_response(200, r#"{"ok":true}"#));
                }
                Ok(None) => {
                    let _ = req.respond(json_response(200, r#"{"ok":true,"ignored":true}"#));
                }
                Err(err) => {
                    let msg = serde_json::json!({"ok": false, "error": err}).to_string();
                    let _ = req.respond(json_response(400, &msg));
                }
            }
        }
    });
}
