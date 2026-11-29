# Deskmates

A tiny pixel pet that lives on your desktop and tells you what your AI agents
and projects are doing: thinking, working, waiting for you, done, or broken.

![Deskmates characters](docs/deskmates.gif)

[Türkçe](README.tr.md)

- Floats above your windows (transparent, always on top, draggable)
- Six moods (`idle`, `working`, `happy`, `waiting`, `error`, `sleep`) and twelve
  extra animations: it reads or uses a terminal depending on the agent's tool,
  celebrates big wins, waves, dangles while dragged, sits on the taskbar,
  follows your cursor with its eyes, yawns before sleeping, insists when you
  keep it waiting, gets a mini helper for subagents and shows hearts when petted
- Speech bubbles; click a bubble to open its link
- Works with **Claude Code**, **Codex**, **Mudget Studio**, and anything that can run `curl`
- Eight built-in characters, each also slightly turned left or right
  (right-click → Facing), and you can add your own sprite sheet
- One-click connection to Claude Code and Codex from the right-click menu
- Starts with your system, lives in the tray, small download (Tauri)
- English and Turkish

## Install

Download the installer for your system from
[Releases](../../releases) and run it. The pet appears in the bottom-right
corner. Right-click the pet for options.

| Action | How |
|---|---|
| Menu (character, size, language, connections) | Right-click the pet, or the tray icon |
| Move | Drag the pet |
| Pet it | Click |
| Next character | Double-click |

## Make it react

The pet listens on `http://127.0.0.1:47321` (local only).

```bash
curl "http://127.0.0.1:47321/event?state=happy&message=Deploy%20finished"
curl -X POST http://127.0.0.1:47321/event -d '{"state":"error","message":"Tests failed","url":"https://github.com/you/repo/actions"}'
```

| Field | Meaning |
|---|---|
| `state` | `idle` `working` `happy` `waiting` `error` `sleep`, or an extra one: `reading` `terminal` `thinking` `celebrate` `wave` `insist` `yawn` `wake` |
| `message` | Text in the bubble (max 140 chars) |
| `url` | Opened when the bubble is clicked (http/https only) |
| `duration` | ms before returning to idle |

Or with the CLI (not on npm yet: `node cli/deskmate.mjs`, or `npm i -g ./cli` from this repo):

```bash
deskmate say "Build finished" --state happy
deskmate state working "Compiling…"
npm test && deskmate state happy "Green!" || deskmate state error "Red!"
```

### Claude Code and Codex: one click

Right-click the pet → **Connections** → **Connected to Claude Code** and/or
**Connected to Codex**. Deskmates edits the settings for you and keeps a copy
of the original next to it (`*.deskmates-backup`); click again to disconnect.

- **Claude Code** (`~/.claude/settings.json`): the pet works while Claude
  works, waits when Claude needs permission and celebrates when it's done.
  New sessions pick it up.
  The bubble says what Claude is doing (the command, the file it reads or
  edits, what it searches for, which project) and, when it finishes, the
  start of its last message.
- **Codex** (`~/.codex/config.toml`): the pet celebrates each finished turn and
  shows the last message. Restart Codex after connecting. Codex allows only one
  `notify` program; if you already have one, Deskmates leaves it alone.

The hooks call the Deskmates program itself (`deskmates --hook claude-code`,
`deskmates --codex`), so nothing else needs to be installed. Prefer to do it by
hand? See [`integrations/claude-code`](integrations/claude-code/settings.json)
and [`integrations/codex`](integrations/codex/config.toml).

### Mudget Studio and other tools

See [`integrations/mudget`](integrations/mudget/README.md). Any tool that can
send an HTTP request or run a command can drive the pet.

## Your own character

Drop a folder into your characters folder (right-click → *Open my characters folder*):

```
my-pet/
  character.json
  sheet.png
```

`sheet.png` holds one row per state and one column per frame. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the exact format and how to submit a
character to the built-in set.

## Develop

```bash
cd app
npm install
npm run dev          # needs Rust + Tauri prerequisites
npm run sprites      # regenerate built-in sprites (Python + Pillow)
```

## Privacy and safety

The server only binds to `127.0.0.1` and rejects requests sent from web
pages (any request with an `Origin` header). Nothing leaves your computer.

## License

Code: MIT. Built-in character art: CC0. Deskmates is an independent project
and is not affiliated with Anthropic or OpenAI.
