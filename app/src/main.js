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
const pet = new SpritePet(petEl);

let characters = [];
let lang = store.get("lang", (navigator.language || "en").toLowerCase().startsWith("tr") ? "tr" : "en");
let revertTimer = null;
let bubbleTimer = null;
let sleepTimer = null;
let bubbleUrl = null;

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
  syncMenu();
  if (greet) handleEvent({ state: "happy", message: window.t(lang, "@hello", displayName(c)), duration: 2500 });
}

// The native menus (right-click and tray) are built in Rust from this state.
function syncMenu() {
  invoke("sync_ui", {
    state: {
      lang,
      scale: pet.scale,
      current: pet.character?.manifest.id ?? "",
      characters: characters.map((c) => [c.manifest.id, displayName(c)]),
    },
  }).catch(() => {});
}

function showBubble(message, source, url, ms) {
  clearTimeout(bubbleTimer);
  if (!message) {
    bubble.classList.add("hidden");
    return;
  }
  bubbleText.textContent = window.t(lang, message);
  bubbleSrc.textContent = SOURCE_NAMES[source] ?? source ?? "";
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
    showBubble(ev.message, ev.source, ev.url, ms);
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
petEl.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  down = { x: e.screenX, y: e.screenY, dragging: false };
});
window.addEventListener("mousemove", (e) => {
  if (!down || down.dragging) return;
  if (Math.abs(e.screenX - down.x) + Math.abs(e.screenY - down.y) > 4) {
    down.dragging = true;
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
