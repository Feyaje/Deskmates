# Deskmates

A tiny pixel pet that lives on your desktop and tells you what your AI agents
and projects are doing: thinking, working, waiting for you, done, or broken.

![Deskmates characters](docs/deskmates.gif)

[Türkçe](README.tr.md)

- Floats above your windows (transparent, always on top, draggable)
- Six moods: `idle`, `working`, `happy`, `waiting`, `error`, `sleep`
- Speech bubbles; click a bubble to open its link
- Works with **Claude Code**, **Codex**, **Mudget Studio**, and anything that can run `curl`
- Eight built-in characters, and you can add your own sprite sheet
- Starts with your system, lives in the tray, ~10 MB (Tauri)
- English and Turkish

## Install

Download the installer for your system from
[Releases](../../releases) and run it. The pet appears in the bottom-right
corner. Right-click the tray icon for options.

| Action | How |
|---|---|
| Move | Drag the pet |
| Pet it | Click |
| Next character | Double-click, or tray → Next character |
| Size, language, autostart | Tray menu |

## Make it react

The pet listens on `http://127.0.0.1:47321` (local only).

```bash
curl "http://127.0.0.1:47321/event?state=happy&message=Deploy%20finished"
curl -X POST http://127.0.0.1:47321/event -d '{"state":"error","message":"Tests failed","url":"https://github.com/you/repo/actions"}'
```

| Field | Meaning |
|---|---|
| `state` | `idle` `working` `happy` `waiting` `error` `sleep` |
| `message` | Text in the bubble (max 140 chars) |
| `url` | Opened when the bubble is clicked (http/https only) |
| `duration` | ms before returning to idle |

Or with the CLI (`npm i -g deskmates`):

```bash
deskmate say "Build finished" --state happy
deskmate state working "Compiling…"
npm test && deskmate state happy "Green!" || deskmate state error "Red!"
```

### Claude Code

Merge [`integrations/claude-code/settings.json`](integrations/claude-code/settings.json)
into `~/.claude/settings.json` (all projects) or `.claude/settings.json` (one project).
The pet works while Claude works, waits when Claude needs permission, and
celebrates when it's done.

### Codex

Add the `notify` line for your system from [`integrations/codex/config.toml`](integrations/codex/config.toml)
to `~/.codex/config.toml`. The pet celebrates each finished turn and shows the
last message.

### Mudget Studio and other tools

See [`integrations/mudget`](integrations/mudget/README.md). Any tool that can
send an HTTP request or run a command can drive the pet.

## Your own character

Drop a folder into your characters folder (tray → *Open my characters folder*):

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
