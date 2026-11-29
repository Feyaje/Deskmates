#!/usr/bin/env node
// deskmate — talk to a running Deskmates pet from any script or tool.
// Zero dependencies, Node 18+.
//
//   deskmate say "Build finished" [--state happy] [--url https://…] [--duration 5000]
//   deskmate state working ["Compiling…"]
//   deskmate hook claude-code        # reads hook JSON from stdin (Claude Code hooks)
//   deskmate codex '<json>'          # Codex `notify` passes JSON as the last argument
//   deskmate ping
//
// Env: DESKMATES_PORT (default 47321)

const PORT = process.env.DESKMATES_PORT || 47321;
const BASE = `http://127.0.0.1:${PORT}`;
const STATES = ["idle", "working", "happy", "waiting", "error", "sleep"];

function usage(code = 0) {
  console.log(`deskmate — control your Deskmates pet

  deskmate say <message> [--state <s>] [--url <u>] [--duration <ms>]
  deskmate state <${STATES.join("|")}> [message]
  deskmate hook <claude-code|codex|mudget>    (JSON on stdin)
  deskmate codex <json>                       (for Codex notify)
  deskmate ping`);
  process.exit(code);
}

function flags(args) {
  const out = { rest: [] };
  for (let i = 0; i < args.length; i++) {
    if (args[i].startsWith("--")) out[args[i].slice(2)] = args[++i];
    else out.rest.push(args[i]);
  }
  return out;
}

async function readStdin() {
  if (process.stdin.isTTY) return "";
  const chunks = [];
  for await (const c of process.stdin) chunks.push(c);
  return Buffer.concat(chunks).toString("utf8");
}

async function post(path, body) {
  try {
    const res = await fetch(BASE + path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: typeof body === "string" ? body : JSON.stringify(body),
      signal: AbortSignal.timeout(1500),
    });
    if (!res.ok) console.error(`deskmate: ${res.status} ${await res.text()}`);
  } catch {
    // The pet is not running: never break the calling tool.
  }
}

const [cmd, ...args] = process.argv.slice(2);
switch (cmd) {
  case "say": {
    const f = flags(args);
    if (!f.rest.length) usage(1);
    await post("/event", {
      message: f.rest.join(" "),
      state: f.state,
      url: f.url,
      duration: f.duration ? Number(f.duration) : undefined,
      source: f.source || "cli",
    });
    break;
  }
  case "state": {
    const [state, ...msg] = args;
    if (!STATES.includes(state)) usage(1);
    await post("/event", { state, message: msg.join(" ") || undefined, source: "cli" });
    break;
  }
  case "hook": {
    const source = args[0] || "claude-code";
    const body = await readStdin();
    if (body.trim()) await post(`/hook/${source}`, body);
    break;
  }
  case "codex": {
    const json = args[args.length - 1];
    if (json) await post("/hook/codex", json);
    break;
  }
  case "ping": {
    try {
      const r = await fetch(BASE + "/health", { signal: AbortSignal.timeout(1500) });
      console.log(r.ok ? "Deskmates is running" : `Unexpected status ${r.status}`);
    } catch {
      console.log("Deskmates is not running");
      process.exit(1);
    }
    break;
  }
  case undefined:
  case "-h":
  case "--help":
    usage(0);
  default:
    usage(1);
}
