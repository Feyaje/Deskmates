# Contributing

Bug reports, translations and new characters are all welcome.

## Character format

```
my-pet/
  character.json
  sheet.png
```

```json
{
  "id": "my-pet",
  "name": "My Pet",
  "nameEn": "My Pet",
  "author": "your-github-name",
  "license": "CC0-1.0",
  "accent": "#e87828",
  "sheet": "sheet.png",
  "frameWidth": 48,
  "frameHeight": 48,
  "states": {
    "idle":    { "row": 0, "frames": 4, "fps": 3 },
    "working": { "row": 1, "frames": 4, "fps": 8 },
    "happy":   { "row": 2, "frames": 4, "fps": 8 },
    "waiting": { "row": 3, "frames": 4, "fps": 3 },
    "error":   { "row": 4, "frames": 4, "fps": 8 },
    "sleep":   { "row": 5, "frames": 4, "fps": 2 }
  }
}
```

- Transparent PNG, frames left to right, one row per state.
- Any frame size works; 32–64 px pixel art looks best (it is scaled up with
  nearest-neighbour).
- The six states above are the core set. Built-in characters also have
  `reading`, `terminal`, `celebrate`, `wave`, `dragged`, `sit`, `yawn`,
  `wake`, `insist`, eight looking directions while standing (`look_left`,
  `look_right`, `look_up`, `look_down`, `look_ul`, `look_ur`, `look_dl`,
  `look_dr`) and while sitting (`sit_left` ... `sit_dr`), and four drag
  directions (`drag_left`, `drag_right`, `drag_up`, `drag_down`), `thinking`,
  and sitting versions of some moods (`sit_wave`, `sit_happy`, `sit_waiting`,
  `sit_insist`, `sit_error`, `sit_reading`, `sit_thinking`, `sit_yawn`,
  `sit_sleep`, `sit_wake`) so the pet does not stand up for them on the
  taskbar. 6 frames for `celebrate`, 4 for the rest.
- `facings` (optional) points to slightly turned sheets with the same layout,
  e.g. `"facings": {"left": "sheet_left.png", "right": "sheet_right.png"}`;
  users pick one under right-click → Facing. A character without them falls back to the
  closest state they do have (see `FALLBACK` in `app/src/pet.js`: `sit_left` -> `sit` -> `idle`); anything else
  missing falls back to `idle`.
- In `sit` the seat (bottom of the body) is 6 px above the bottom of the frame;
  the app lowers the window by that much so the legs hang in front of the
  taskbar.
- `padTop` (optional) is the number of empty rows above the drawing. The
  built-in characters draw on a 48 px grid inside 64 px frames (8 px on each
  side, 16 px on top) so jumps, tilts, clouds and props never get clipped.
  A frame is clipped when it has pixels on its left, right or top edge.
- `accent` (optional) colours the speech bubble's frame and badge. Without it,
  the most common bright colour of the idle frame is used.

### Rules for the built-in set

- Original art only, released as CC0.
- No characters, mascots or logos owned by other companies or franchises.
- Keep the feet on the bottom ~4 px of the frame so every pet stands on the
  same line.

To add one to the repo, put it in `app/src/characters/<id>/` and add the id to
`app/src/characters/index.json`. Procedurally drawn characters can be added to
`tools/generate_sprites.py` instead.

## Translations

Add a language object to `app/src/i18n.js` with the same keys as `en`, menu
labels to `label()` in `app/src-tauri/src/main.rs`, and a language item to
`build_menu()` there.

## Code

- `app/src-tauri/src/events.rs` — maps Claude Code / Codex / Mudget payloads to pet events (has unit tests: `cargo test`)
- `app/src-tauri/src/server.rs` — local HTTP API
- `app/src-tauri/src/integrations.rs` — one-click Claude Code / Codex connection and the `--hook` / `--codex` command-line mode (unit tests)
- `app/src-tauri/src/main.rs` — window, right-click and tray menu
- `app/src/` — the pet window (plain HTML/JS, no bundler)
- `cli/` — `deskmate` command
