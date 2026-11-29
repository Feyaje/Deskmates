const tauri = window.__TAURI__;
const invoke = tauri?.core?.invoke ?? (async () => null);
const listen = tauri?.event?.listen ?? (async () => () => {});

const IDLE_TO_SLEEP_MS = 5 * 60 * 1000;
const WORKING_TIMEOUT_MS = 90 * 1000;
const WAITING_TIMEOUT_MS = 10 * 60 * 1000;
const BUBBLE_MS = 6000;

const store = {
  get(key, fallback) {
    try {
      const v = localStorage.getItem(`deskmates.${key}`);
      return v === null ? fallback : JSON.parse(v);
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(`deskmates.${key}`, JSON.stringify(value));
    } catch {}
  },
};

const petEl = document.getElementById("pet");
const bubble = document.getElementById("bubble");
const bubbleText = document.getElementById("bubble-text");
const bubbleSrc = document.getElementById("bubble-src");
const bubbleBadge = document.getElementById("bubble-badge");
const pet = new SpritePet(petEl);

let characters = [];
let lang = store.get("lang", (navigator.language || "en").toLowerCase().startsWith("tr") ? "tr" : "en");
let revertTimer = null;
let bubbleTimer = null;
let sleepTimer = null;
let bubbleUrl = null;
let theme = store.get("theme", "auto");

const BADGES = { idle: "•", working: "…", happy: "✓", waiting: "?", error: "!", sleep: "z" };
const DEFAULT_ACCENT = "#7c6cf0";

function applyTheme() {
  if (theme === "auto") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

function inkFor(hex) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4 ? "#1b1b22" : "#ffffff";
}

// Dominant saturated colour of the idle frame, for characters without "accent".
function accentFromSheet(c) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const m = c.manifest;
        const row = (m.states.idle || Object.values(m.states)[0]).row;
        const cv = document.createElement("canvas");
        cv.width = m.frameWidth;
        cv.height = m.frameHeight;
        const ctx = cv.getContext("2d");
        ctx.drawImage(img, 0, row * m.frameHeight, m.frameWidth, m.frameHeight, 0, 0, m.frameWidth, m.frameHeight);
        const data = ctx.getImageData(0, 0, m.frameWidth, m.frameHeight).data;
        const counts = new Map();
        for (let i = 0; i < data.length; i += 4) {
          const [r, g, b, a] = [data[i], data[i + 1], data[i + 2], data[i + 3]];
          const max = Math.max(r, g, b), min = Math.min(r, g, b);
          if (a < 200 || max < 64 || max - min < 60) continue;
          const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
          counts.set(key, (counts.get(key) || 0) + 1);
        }
        let best = null, n = 0;
        for (const [k, v] of counts) if (v > n) [best, n] = [k, v];
        if (best === null) return resolve(DEFAULT_ACCENT);
        const rgb = [(best >> 10) & 31, (best >> 5) & 31, best & 31].map((v) => (v << 3).toString(16).padStart(2, "0"));
        resolve(`#${rgb.join("")}`);
      } catch {
        resolve(DEFAULT_ACCENT);
      }
    };
    img.onerror = () => resolve(DEFAULT_ACCENT);
    img.src = c.sheetUrl;
  });
}

async function applyAccent(c) {
  let accent = c.manifest.accent;
  if (!/^#[0-9a-f]{6}$/i.test(accent || "")) accent = c.accent || (c.accent = await accentFromSheet(c));
  if (pet.character !== c) return;
  const root = document.documentElement.style;
  root.setProperty("--accent", accent);
  root.setProperty("--accent-ink", inkFor(accent));
}

const SOURCE_NAMES = { "claude-code": "Claude Code", codex: "Codex", mudget: "Mudget Studio", cli: "" };

async function loadCharacters() {
  const list = [];
  try {
    const ids = await (await fetch("characters/index.json")).json();
    for (const id of ids) {
      const manifest = await (await fetch(`characters/${id}/character.json`)).json();
      list.push({ manifest, sheetUrl: `characters/${id}/${manifest.sheet || "sheet.png"}`, builtIn: true });
    }
  } catch (e) {
    console.error("could not load built-in characters", e);
  }
  try {
    const mine = (await invoke("list_user_characters")) || [];
    for (const c of mine) {
      if (!c.manifest?.states || !c.manifest.frameWidth) continue;
      list.push({ manifest: c.manifest, sheetUrl: c.dataUrl, builtIn: false });
    }
  } catch (e) {
    console.warn("no user characters", e);
  }
  return list;
}

function displayName(c) {
  const m = c.manifest;
  return lang === "tr" ? m.name : m.nameEn || m.name;
}

function selectCharacter(index, greet = true) {
  if (!characters.length) return;
  const i = ((index % characters.length) + characters.length) % characters.length;
  const c = characters[i];
  store.set("character", c.manifest.id);
  pet.setCharacter(c);
  applyAccent(c);
  syncMenu();
  if (greet) handleEvent({ state: "happy", message: window.t(lang, "@hello", displayName(c)), duration: 2500 });
}

// The native menus (right-click and tray) are built in Rust from this state.
function syncMenu() {
  invoke("sync_ui", {
    state: {
      lang,
      theme,
      scale: pet.scale,
      current: pet.character?.manifest.id ?? "",
      characters: characters.map((c) => [c.manifest.id, displayName(c)]),
    },
  }).catch(() => {});
}

function showBubble(message, source, url, ms, state) {
  clearTimeout(bubbleTimer);
  if (!message) {
    bubble.classList.add("hidden");
    return;
  }
  bubbleText.textContent = window.t(lang, message);
  bubbleSrc.textContent = SOURCE_NAMES[source] ?? source ?? "";
  const s = state || pet.state || "idle";
  bubble.dataset.state = s;
  bubbleBadge.textContent = BADGES[s] ?? BADGES.idle;
  bubbleUrl = url || null;
  bubble.classList.toggle("link", !!bubbleUrl);
  bubble.classList.remove("hidden");
  bubbleTimer = setTimeout(() => bubble.classList.add("hidden"), ms);
}

function armSleep() {
  clearTimeout(sleepTimer);
  sleepTimer = setTimeout(() => pet.setState("sleep"), IDLE_TO_SLEEP_MS);
}

function setState(state, duration) {
  clearTimeout(revertTimer);
  pet.setState(state);
  armSleep();
  let back = duration;
  if (!back && state === "working") back = WORKING_TIMEOUT_MS;
  if (!back && state === "waiting") back = WAITING_TIMEOUT_MS;
  if (!back && (state === "happy" || state === "error")) back = 5000;
  if (back && state !== "idle" && state !== "sleep") {
    revertTimer = setTimeout(() => pet.setState("idle"), back);
  }
}

function handleEvent(ev) {
  if (!ev) return;
  if (ev.state) setState(ev.state, ev.duration);
  if (ev.message) {
    const ms = ev.state === "waiting" ? Math.max(ev.duration || 0, 15000) : ev.duration || BUBBLE_MS;
    showBubble(ev.message, ev.source, ev.url, ms, ev.state);
  }
}

async function playDemo() {
  const steps = ["happy", "working", "waiting", "error", "sleep", "happy"];
  const words = window.DeskmatesI18n[lang].demo;
  for (let i = 0; i < steps.length; i++) {
    handleEvent({ state: steps[i], message: words[i], duration: 2200 });
    await new Promise((r) => setTimeout(r, 2200));
  }
}

// --- pointer: click = pet / open link, drag = move window
let down = null;
let userDragging = false;
let snapTimer = null;

// After a drag the pet sits on the taskbar if it was dropped near it. The
// snap waits until the window has stopped moving and the mouse button is up,
// so it never fights a drag that is still going on.
function scheduleSnap(ms) {
  clearTimeout(snapTimer);
  snapTimer = setTimeout(async () => {
    if (!userDragging) return;
    if (await invoke("mouse_button_down")) return scheduleSnap(80);
    userDragging = false;
    if (await invoke("snap_to_taskbar")) land();
  }, ms);
}

function watchDragEnd() {
  tauri?.window?.getCurrentWindow().onMoved(() => {
    if (userDragging) scheduleSnap(150);
  });
}

function land() {
  petEl.classList.remove("land");
  void petEl.offsetWidth;
  petEl.classList.add("land");
}
petEl.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  down = { x: e.screenX, y: e.screenY, dragging: false };
});
window.addEventListener("mousemove", (e) => {
  if (!down || down.dragging) return;
  if (Math.abs(e.screenX - down.x) + Math.abs(e.screenY - down.y) > 4) {
    down.dragging = true;
    userDragging = true;
    tauri?.window?.getCurrentWindow().startDragging();
  }
});
window.addEventListener("mouseup", () => {
  if (down && !down.dragging) {
    if (pet.state === "sleep") handleEvent({ state: "happy", message: "@wake", duration: 1800 });
    else if (bubbleUrl && !bubble.classList.contains("hidden")) openLink();
    else handleEvent({ state: "happy", message: "@pet", duration: 1500 });
  }
  down = null;
});
petEl.addEventListener("dblclick", () => selectCharacter(currentIndex() + 1));
// Replace the browser's own right-click menu (Back, Reload, Print…) with ours.
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  down = null;
  invoke("show_menu");
});
// Block browser shortcuts that make no sense in a pet window.
window.addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  if (k === "f5" || ((e.ctrlKey || e.metaKey) && ["r", "p", "f", "g", "u", "s"].includes(k))) e.preventDefault();
});
bubble.addEventListener("click", openLink);

function openLink() {
  if (!bubbleUrl) return;
  tauri?.opener?.openUrl(bubbleUrl);
  bubble.classList.add("hidden");
}

function currentIndex() {
  return Math.max(0, characters.findIndex((c) => c.manifest.id === pet.character?.manifest.id));
}

async function main() {
  applyTheme();
  pet.setScale(store.get("scale", 3));
  characters = await loadCharacters();
  const saved = store.get("character", "kivilcim");
  const idx = Math.max(0, characters.findIndex((c) => c.manifest.id === saved));
  selectCharacter(idx, false);
  setState("idle");

  if (!store.get("placed", false)) {
    await invoke("place_default");
    store.set("placed", true);
    const hello = window.t(lang, "@hello", displayName(characters[idx]));
    handleEvent({ state: "happy", message: `${hello} ${window.t(lang, "@hint")}`, duration: 12000 });
  }

  watchDragEnd();
  await listen("pet-event", (e) => handleEvent(e.payload));
  await listen("tray", (e) => {
    const id = e.payload;
    if (id === "next") selectCharacter(currentIndex() + 1);
    else if (id === "demo") playDemo();
    else if (id.startsWith("char:")) {
      const i = characters.findIndex((c) => c.manifest.id === id.slice(5));
      if (i >= 0) selectCharacter(i);
    } else if (id.startsWith("size-")) {
      const s = Number(id.slice(5));
      store.set("scale", s);
      pet.setScale(s);
      syncMenu();
    } else if (id.startsWith("theme-")) {
      theme = id.slice(6);
      store.set("theme", theme);
      applyTheme();
      syncMenu();
      handleEvent({ state: "happy", message: window.t(lang, "@hello", displayName(pet.character)), duration: 2500 });
    } else if (id.startsWith("lang-")) {
      lang = id.slice(5);
      store.set("lang", lang);
      syncMenu();
      handleEvent({ state: "happy", message: window.t(lang, "@hello", displayName(pet.character)), duration: 2500 });
    }
  });
  syncMenu();
}

main();
