# Changelog

## 0.1.1

- The speech bubble sits right above the pet's head again. In 0.1.0 the
  extra room on top of the sprites pushed it up (64 px at the Large size).
- Dragging is smooth again: the pull direction is read from the last moment of
  movement instead of single 1-2 px steps, so the pose no longer flickers
  between left, up and down while you drag.

## 0.1.0 — first release

A tiny pixel pet for your desktop that shows what your AI agents and projects
are doing.

**Pets**
- Eight original characters: Kıvılcım, Demli, Kartı, Bloki, Mantar, Simit,
  Pati and Çip, each also slightly turned left or right.
- Core moods (idle, working, happy, waiting, error, sleep) plus reading,
  terminal, thinking, celebrate, wave, insist, yawn and wake.
- Sits on the taskbar when dropped near it, with most moods played sitting;
  swings in the direction it is dragged; eyes follow the cursor in eight
  directions; hearts when petted; a mini helper while a subagent works.

**Agents**
- One-click connection to **Claude Code** and **Codex** (right-click →
  Connections). The settings are edited for you and backed up.
- The bubble says what the agent is doing: the command, the file it reads or
  edits, what it searches for, the project, and the start of its last message
  when it finishes.
- Mudget Studio and anything that can send an HTTP request
  (`http://127.0.0.1:47321`, local only, browser requests refused).

**App**
- Right-click menu: character, facing, size, theme (system / light / dark),
  language (English / Türkçe), connections, demo, autostart.
- Speech bubbles in the character's colour with state badges; long messages
  are shortened to what fits, the full text is in the tooltip.

**Known limits**
- Installers are not code-signed yet, so Windows SmartScreen and macOS
  Gatekeeper will warn on first launch.
- The `deskmate` command-line tool is not on npm yet; run it from `cli/`.
