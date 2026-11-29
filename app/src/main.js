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
let facing = store.get("facing", "front"); // front, left or right (turned versions)

function sheetFor(c) {
  return (facing !== "front" && c?.facingUrls?.[facing]) || c?.sheetUrl;
}

const BADGES = {
  idle: "•", working: "…", happy: "✓", waiting: "?", error: "!", sleep: "z",
  reading: "≡", terminal: ">", celebrate: "★", wave: "~", insist: "?", yawn: "z", wake: "!", thinking: "°",
};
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
      const facingUrls = {};
      for (const [k, file] of Object.entries(manifest.facings || {})) facingUrls[k] = `characters/${id}/${file}`;
      list.push({ manifest, sheetUrl: `characters/${id}/${manifest.sheet || "sheet.png"}`, facingUrls, builtIn: true });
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

// Show as many lines of bubble text as fit above the pet: start from 5 and
// drop lines while the bubble would stick out of the top of the window.
// offsetTop ignores the pop-in transform, so this measures the real layout.
function fitBubble() {
  const root = document.documentElement.style;
  let lines = 5;
  root.setProperty("--max-lines", String(lines));
  while (bubble.offsetTop < 4 && lines > 1) {
    lines -= 1;
    root.setProperty("--max-lines", String(lines));
  }
}
window.addEventListener("resize", fitBubble);

// The window grows with the pet (frame size x scale), keeping its bottom edge.
// The empty rows above the drawing (padTop) are shared with the speech bubble:
// it sits over them, right above the head, and the window does not grow for them.
function fitWindow() {
  const m = pet.character?.manifest;
  const pad = m?.padTop || 0;
  document.documentElement.style.setProperty("--pad-top", `${pad * pet.scale}px`);
  // Built-in sheets centre a 48 px drawing in the frame; the session count sits next to it.
  const side = pad && m.frameWidth > 48 ? (m.frameWidth - 48) / 2 : 0;
  document.documentElement.style.setProperty("--pad-side", `${side * pet.scale}px`);
  const frame = (m?.frameHeight || 48) - pad;
  return invoke("fit_window", { scale: pet.scale, frame }).catch(() => {});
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
  pet.setCharacter(c, sheetFor(c));
  fitWindow();
  fitBubble();
  applyAccent(c);
  syncMenu();
  if (!miniEl.classList.contains("hidden")) mini.setCharacter(c, sheetFor(c));
  if (greet) handleEvent({ state: "wave", message: window.t(lang, "@hello", displayName(c)), duration: 2500 });
}

// The native menus (right-click and tray) are built in Rust from this state.
function syncMenu() {
  invoke("sync_ui", {
    state: {
      lang,
      theme,
      facing,
      sound: soundOn,
      scale: pet.scale,
      current: pet.character?.manifest.id ?? "",
      characters: characters.map((c) => [c.manifest.id, displayName(c)]),
    },
  }).catch(() => {});
}

let bubbleSession = null; // agent session the bubble is about (click: go to its window)

function showBubble(message, source, url, ms, state, project, session = null) {
  clearTimeout(bubbleTimer);
  clearTimeout(restoreTimer);
  if (!message) {
    bubble.classList.add("hidden");
    return;
  }
  hideList();
  const text = window.t(lang, message);
  bubbleText.textContent = text;
  bubble.title = text;
  const name = SOURCE_NAMES[source] ?? source ?? "";
  bubbleSrc.textContent = [name, project, sessionTime(session)].filter(Boolean).join(" · ");
  const s = state || pet.state || "idle";
  bubble.dataset.state = s;
  bubbleBadge.textContent = BADGES[s] ?? BADGES.idle;
  bubbleUrl = url || null;
  bubbleSession = session;
  bubble.classList.toggle("link", !!bubbleUrl);
  bubble.classList.toggle("jump", !bubbleUrl && !!session?.window);
  bubble.classList.remove("hidden");
  fitBubble();
  bubbleTimer = setTimeout(() => bubble.classList.add("hidden"), ms);
}

// ---------------------------------------------------------------- moods
// `mood` is what the agent/event asked for; what is drawn also depends on the
// window: being dragged, sitting on the taskbar, or eyes following the cursor.
const WORK_STATES = new Set(["working", "reading", "terminal", "thinking"]);
const INSIST_AFTER_MS = 60 * 1000;
const LONG_WORK_MS = 3 * 60 * 1000;
let mood = "idle";
let dragging = false;
let onTaskbar = false;
let lookDir = ""; // where the eyes follow the cursor: "", left, ur, ...
let dragDir = ""; // which way the pet is being pulled: "", left, right, up, down
let dragStillTimer = null;
let workStartedAt = 0;
let insistTimer = null;
let lastWave = 0;

function displayState() {
  if (dragging) return dragDir ? `drag_${dragDir}` : "dragged";
  // On the taskbar these moods play sitting down instead of standing up.
  if (onTaskbar && SIT_MOODS.includes(mood)) return `sit_${mood}`;
  if (mood !== "idle") return mood;
  if (onTaskbar) return lookDir ? `sit_${lookDir}` : "sit";
  return lookDir ? `look_${lookDir}` : "idle";
}

// In "sit" the seat is this many sprite pixels above the feet (SEAT_ROW in
// tools/generate_sprites.py); the window goes down by that much so the legs
// hang in front of the taskbar.
const SIT_SINK = 6;
let sittingPose = false;

function render() {
  const state = displayState();
  pet.setState(state);
  const sitting = state === "sit" || state.startsWith("sit_");
  if (onTaskbar && sitting !== sittingPose) {
    sittingPose = sitting;
    invoke("snap_to_taskbar", { sink: sinkPx(), sitting }).catch(() => {});
  }
}

function sinkPx() {
  return SIT_SINK * pet.scale;
}

function armSleep() {
  clearTimeout(sleepTimer);
  sleepTimer = setTimeout(async () => {
    if (mood !== "idle") return;
    setMood("yawn", 0);
    await new Promise((r) => setTimeout(r, 2700));
    if (mood === "yawn") setMood("sleep", 0);
  }, IDLE_TO_SLEEP_MS);
}

function setMood(state, duration) {
  clearTimeout(revertTimer);
  clearTimeout(insistTimer);
  // Remember when a stretch of work began (kept while it waits for you).
  if (WORK_STATES.has(state) && !workStartedAt) workStartedAt = Date.now();
  if (!WORK_STATES.has(state) && !["waiting", "insist", "happy", "celebrate"].includes(state)) workStartedAt = 0;
  mood = state;
  render();
  if (state !== "sleep" && state !== "yawn") armSleep();
  let back = duration;
  if (!back && WORK_STATES.has(state)) back = WORKING_TIMEOUT_MS;
  if (!back && (state === "waiting" || state === "insist")) back = WAITING_TIMEOUT_MS;
  if (!back && ["happy", "error", "celebrate"].includes(state)) back = 5000;
  if (!back && (state === "wave" || state === "wake")) back = 2000;
  if (back && state !== "idle" && state !== "sleep" && state !== "yawn") {
    revertTimer = setTimeout(() => setMood("idle", 0), back);
  }
  if (state === "waiting") {
    insistTimer = setTimeout(() => {
      if (mood !== "waiting") return;
      setMood("insist", WAITING_TIMEOUT_MS - INSIST_AFTER_MS);
      const w = waitingSession();
      showBubble("@stillWaiting", w?.source ?? null, null, 15000, "insist", w?.project, w);
      chime(true);
    }, INSIST_AFTER_MS);
  }
}

function handleEvent(ev) {
  if (!ev) return;
  let state = ev.state;
  const s = trackSession(ev);
  const started = s ? s.startedAt : workStartedAt;
  const turnDone = !!s && state === "happy" && ev.message !== "@subagentDone";
  // A long stretch of work that ends well deserves the big celebration.
  if (state === "happy" && ev.source && started && Date.now() - started >= LONG_WORK_MS) state = "celebrate";
  if (state === "happy" || state === "celebrate") workStartedAt = 0;
  if (turnDone) finishTurn(s);
  if (s && state === "error") addStats({ errors: 1 });
  if (ev.message?.startsWith("@helper") || ev.message?.startsWith("@tool:Task") || ev.message?.startsWith("@tool:Agent")) showMini();
  if (ev.source === "claude-code" && (ev.message === "@subagentDone" || ev.message?.startsWith("@done"))) miniDone();
  renderSessions();

  // Another session is waiting for you: that stays on screen. A finished turn
  // still gets a short bubble, then the request comes back.
  const waiter = waitingSession();
  if (waiter && waiter !== s) {
    if (turnDone && ev.message) {
      showBubble(ev.message, ev.source, null, 4000, "happy", ev.project, s);
      clearTimeout(restoreTimer);
      restoreTimer = setTimeout(() => showWaiting(waiter), 4000);
    }
    return;
  }

  if (state) setMood(state, ev.duration);
  if (state === "waiting" && ev.source) chime();
  if (ev.message) {
    const ms = state === "waiting" ? Math.max(ev.duration || 0, 15000) : ev.duration || BUBBLE_MS;
    showBubble(ev.message, ev.source, ev.url, ms, state, ev.project, s);
  }
}

// ---------------------------------------------------------------- agent sessions
// Every Claude Code / Codex session is followed on its own: what it does, the
// window it runs in, how long it has been at it. Several at once show a count.
const SESSION_STALE_MS = 10 * 60 * 1000;
const ACTIVE_STATES = new Set([...WORK_STATES, "waiting", "insist", "error"]);
const sessions = new Map();
let restoreTimer = null;

function trackSession(ev) {
  if (!ev.session || !ev.source) return null;
  const key = `${ev.source}:${ev.session}`;
  if (ev.state === "sleep") {
    // Session closed.
    sessions.delete(key);
    return null;
  }
  let s = sessions.get(key);
  if (!s) sessions.set(key, (s = { key, source: ev.source, startedAt: 0, tookMs: 0 }));
  const now = Date.now();
  s.lastAt = now;
  if (ev.project) s.project = ev.project;
  if (ev.window) s.window = ev.window;
  if (ev.state) s.state = ev.state;
  if (ev.message) s.message = ev.message;
  if (WORK_STATES.has(ev.state) && !s.startedAt) {
    s.startedAt = now;
    s.tookMs = 0;
  }
  return s;
}

function finishTurn(s) {
  if (s.startedAt) {
    s.tookMs = Date.now() - s.startedAt;
    addStats({ done: 1, workMs: s.tookMs });
  } else {
    addStats({ done: 1 });
  }
  s.startedAt = 0;
}

function activeSessions() {
  const now = Date.now();
  for (const [k, s] of sessions) if (now - s.lastAt > SESSION_STALE_MS) sessions.delete(k);
  return [...sessions.values()].filter((s) => ACTIVE_STATES.has(s.state));
}

function waitingSession() {
  return activeSessions().find((s) => s.state === "waiting" || s.state === "insist") || null;
}

function showWaiting(s) {
  if (waitingSession() !== s) return;
  setMood("waiting", 0);
  showBubble(s.message || "@needsYou", s.source, null, 15000, "waiting", s.project, s);
}

// "3 dk" / "2 sa 5 dk" (en: "3 min" / "2 h 5 min").
function formatDuration(ms) {
  const d = window.DeskmatesI18n[lang] || window.DeskmatesI18n.en;
  const min = Math.max(1, Math.round(ms / 60000));
  if (min < 60) return `${min} ${d.min}`;
  const h = Math.floor(min / 60);
  const m = min % 60;
  return m ? `${h} ${d.hour} ${m} ${d.min}` : `${h} ${d.hour}`;
}

// How long the session has been working (shown from one minute on), or how long the finished turn took.
function sessionTime(s) {
  if (!s) return "";
  if (s.startedAt && Date.now() - s.startedAt >= 60000) return formatDuration(Date.now() - s.startedAt);
  if (!s.startedAt && s.tookMs >= 60000) return window.t(lang, "@took", formatDuration(s.tookMs));
  return "";
}

// Click: bring the agent's window to the front. False when there is none (any more).
async function goToSession(s) {
  if (!s?.window) return false;
  const ok = await invoke("focus_window", { handle: s.window }).catch(() => false);
  if (!ok) s.window = null;
  return !!ok;
}

const countEl = document.getElementById("count");
const listEl = document.getElementById("sessions");
let listTimer = null;

function renderSessions() {
  const list = activeSessions();
  countEl.textContent = String(list.length);
  countEl.classList.toggle("hidden", list.length < 2);
  countEl.classList.toggle("alert", list.some((s) => s.state === "waiting" || s.state === "insist"));
  if (list.length < 2) hideList();
  else if (!listEl.classList.contains("hidden")) fillList(list);
}

function fillList(list) {
  listEl.replaceChildren(
    ...list.map((s) => {
      const row = document.createElement("button");
      row.className = "row";
      row.dataset.state = s.state;
      const badge = document.createElement("span");
      badge.className = "row-badge";
      badge.textContent = BADGES[s.state] ?? BADGES.idle;
      const body = document.createElement("span");
      body.className = "row-body";
      const title = document.createElement("span");
      title.className = "row-title";
      title.textContent = [SOURCE_NAMES[s.source] ?? s.source, s.project, sessionTime(s)].filter(Boolean).join(" · ");
      const text = document.createElement("span");
      text.className = "row-text";
      text.textContent = window.t(lang, s.message || `@${s.state}`);
      body.append(title, text);
      row.append(badge, body);
      row.disabled = !s.window;
      row.addEventListener("click", () => goToSession(s).then(hideList));
      return row;
    }),
  );
}

function showList() {
  clearTimeout(listTimer);
  const list = activeSessions();
  if (list.length < 2) return;
  fillList(list);
  bubble.classList.add("hidden");
  listEl.classList.remove("hidden");
}

function hideList() {
  clearTimeout(listTimer);
  listEl.classList.add("hidden");
}

for (const el of [countEl, listEl]) {
  el.addEventListener("mouseenter", showList);
  el.addEventListener("mouseleave", () => {
    clearTimeout(listTimer);
    listTimer = setTimeout(hideList, 400);
  });
}

// ---------------------------------------------------------------- sound
// A short two-note chime when an agent needs you (menu: Sound alerts).
let soundOn = store.get("sound", true);
let audio = null;
let lastChime = 0;

function chime(urgent = false) {
  if (!soundOn || Date.now() - lastChime < 5000) return;
  lastChime = Date.now();
  try {
    audio = audio || new AudioContext();
    const notes = urgent ? [988, 1319, 988, 1319] : [784, 1175];
    notes.forEach((f, i) => {
      const t = audio.currentTime + i * 0.12;
      const osc = audio.createOscillator();
      const gain = audio.createGain();
      osc.type = "square";
      osc.frequency.value = f;
      gain.gain.setValueAtTime(0.0001, t);
      gain.gain.exponentialRampToValueAtTime(0.06, t + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.11);
      osc.connect(gain).connect(audio.destination);
      osc.start(t);
      osc.stop(t + 0.12);
    });
  } catch {}
}

// ---------------------------------------------------------------- today's summary
// Finished agent turns, agent working time and errors per day; the pet tells
// them in the evening (once, from SUMMARY_HOUR on) or from the menu.
const SUMMARY_HOUR = 18;

function today() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function addStats(delta) {
  const key = `stats.${today()}`;
  const s = store.get(key, { done: 0, workMs: 0, errors: 0 });
  for (const [k, v] of Object.entries(delta)) s[k] = (s[k] || 0) + v;
  store.set(key, s);
}

function summaryMessage() {
  const s = store.get(`stats.${today()}`, { done: 0, workMs: 0, errors: 0 });
  if (!s.done) return window.t(lang, "@summaryNone");
  let text = window.t(lang, "@summary", String(s.done), formatDuration(s.workMs || 0));
  if (s.errors) text += " " + window.t(lang, "@summaryErrors", String(s.errors));
  return text;
}

function showSummary() {
  store.set("summaryShown", today());
  handleEvent({ state: "celebrate", message: summaryMessage(), duration: 12000 });
}

function checkEveningSummary() {
  const s = store.get(`stats.${today()}`, null);
  if (new Date().getHours() >= SUMMARY_HOUR && s?.done && store.get("summaryShown", "") !== today() && mood === "idle" && !dragging) {
    showSummary();
  }
}

async function playDemo() {
  const steps = ["wave", "thinking", "reading", "terminal", "working", "waiting", "insist", "error", "celebrate", "yawn", "sleep", "wake"];
  const words = window.DeskmatesI18n[lang].demo;
  for (let i = 0; i < steps.length; i++) {
    if (steps[i] === "working") showMini();
    if (steps[i] === "waiting") miniDone();
    handleEvent({ state: steps[i], message: words[i], duration: 2200 });
    await new Promise((r) => setTimeout(r, 2200));
  }
  setMood("idle", 0);
}

// ---------------------------------------------------------------- eyes follow the cursor
// 8 directions around the pet; close to it (inside DEAD_ZONE) it looks ahead.
const DIRS8 = ["right", "dr", "down", "dl", "left", "ul", "up", "ur"];
const DEAD_ZONE = 70;

function directionTo(dx, dy) {
  if (Math.hypot(dx, dy) < DEAD_ZONE) return "";
  const sector = Math.round(Math.atan2(dy, dx) / (Math.PI / 4));
  return DIRS8[(sector + 8) % 8];
}

// Whenever the pet is idle (standing or sitting on the taskbar) its eyes follow the cursor.
async function followCursor() {
  if (mood === "idle" && !dragging && !document.hidden) {
    const off = await invoke("cursor_offset").catch(() => null);
    const next = off ? directionTo(off[0], off[1]) : "";
    if (next !== lookDir) {
      lookDir = next;
      render();
    }
  }
  setTimeout(followCursor, 250);
}

// ---------------------------------------------------------------- mini helper (subagents)
const miniEl = document.getElementById("mini");
const mini = new SpritePet(miniEl);
let miniTimer = null;

function miniScale() {
  return Math.max(1, Math.floor(pet.scale / 2));
}

function showMini() {
  if (!pet.character) return;
  clearTimeout(miniTimer);
  mini.setScale(miniScale());
  mini.setCharacter(pet.character, sheetFor(pet.character));
  mini.setState("working");
  miniEl.classList.remove("hidden", "poof");
  miniTimer = setTimeout(miniDone, 5 * 60 * 1000);
}

function miniDone() {
  if (miniEl.classList.contains("hidden")) return;
  clearTimeout(miniTimer);
  mini.setState("happy");
  miniTimer = setTimeout(() => {
    miniEl.classList.add("poof");
    miniTimer = setTimeout(() => miniEl.classList.add("hidden"), 400);
  }, 1200);
}

// ---------------------------------------------------------------- hearts when petted
const heartsEl = document.getElementById("hearts");
const HEART =
  '<svg viewBox="0 0 7 6" width="21" height="18" shape-rendering="crispEdges">' +
  '<path fill="currentColor" d="M1 0h2v1h1V0h2v1h1v2H6v1H5v1H4v1H3V5H2V4H1V3H0V1h1z"/>' +
  '<path fill="#fff" opacity=".7" d="M1 1h1v1H1z"/></svg>';
let petCombo = 0;
let lastPet = 0;

function hearts(n) {
  for (let i = 0; i < n; i++) {
    const h = document.createElement("span");
    h.className = "heart";
    h.innerHTML = HEART;
    h.style.left = 50 + (Math.random() - 0.5) * 60 + "%";
    h.style.animationDelay = i * 90 + "ms";
    heartsEl.append(h);
    setTimeout(() => h.remove(), 1400 + i * 90);
  }
}

function petThePet() {
  const now = Date.now();
  petCombo = now - lastPet < 1200 ? petCombo + 1 : 0;
  lastPet = now;
  hearts(Math.min(1 + petCombo, 6));
  if (petCombo === 0) handleEvent({ state: "happy", message: "@pet", duration: 1500 });
  else if (petCombo === 5) handleEvent({ state: "celebrate", message: "@love", duration: 2500 });
  else setMood("happy", 1500);
}

// ---------------------------------------------------------------- pointer: click = pet / open link, drag = move window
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
    await checkTaskbar(true);
  }, ms);
}

async function checkTaskbar(afterDrag) {
  dragging = false;
  dragDir = "";
  dragTrail = [];
  // Sit down when the pet is idle; otherwise stand on the taskbar.
  const sitting = mood === "idle";
  const res = await invoke("snap_to_taskbar", { sink: sinkPx(), sitting }).catch(() => null);
  onTaskbar = !!res?.on_taskbar;
  sittingPose = onTaskbar && sitting;
  if (res?.moved && afterDrag) land();
  render();
}

// While dragged, the window position tells which way the pet is pulled.
// Windows sends move events a few ms and 1-2 px apart, so a single step is
// noise (dragging left can report "1 px down"). The direction comes from the
// movement over the last DRAG_WINDOW_MS, and only changes when the new
// direction is clear and lasts DRAG_SETTLE_MS: no flicker between poses.
const DRAG_WINDOW_MS = 120;
const DRAG_SETTLE_MS = 100;
const DRAG_MIN_PX = 6;
let dragTrail = [];
let pendingDir = "";
let pendingSince = 0;

function trackDrag(pos) {
  const now = performance.now();
  if (pos) dragTrail.push({ x: pos.x, y: pos.y, t: now });
  while (dragTrail.length > 2 && now - dragTrail[0].t > DRAG_WINDOW_MS) dragTrail.shift();
  if (dragTrail.length >= 2) {
    const first = dragTrail[0];
    const last = dragTrail[dragTrail.length - 1];
    const dx = last.x - first.x;
    const dy = last.y - first.y;
    let want = dragDir;
    if (Math.hypot(dx, dy) >= DRAG_MIN_PX) {
      if (Math.abs(dx) >= Math.abs(dy) * 1.5) want = dx < 0 ? "left" : "right";
      else if (Math.abs(dy) >= Math.abs(dx) * 1.5) want = dy < 0 ? "up" : "down";
    }
    if (want === dragDir) {
      pendingDir = "";
    } else if (want !== pendingDir) {
      pendingDir = want;
      pendingSince = now;
    } else if (now - pendingSince >= DRAG_SETTLE_MS || !dragDir) {
      dragDir = want;
      pendingDir = "";
      render();
    }
  }
  // Held still: hang there again.
  clearTimeout(dragStillTimer);
  dragStillTimer = setTimeout(() => {
    dragTrail = [];
    pendingDir = "";
    if (dragDir) {
      dragDir = "";
      render();
    }
  }, 300);
}

function watchDragEnd() {
  tauri?.window?.getCurrentWindow().onMoved((e) => {
    if (!userDragging) return;
    trackDrag(e.payload);
    scheduleSnap(150);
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
    dragging = true;
    onTaskbar = false;
    sittingPose = false;
    render();
    tauri?.window?.getCurrentWindow().startDragging();
    scheduleSnap(600);
  }
});
window.addEventListener("mouseup", () => {
  if (down && !down.dragging) {
    const bubbleShown = !bubble.classList.contains("hidden");
    const waiter = waitingSession();
    if (mood === "sleep" || mood === "yawn") handleEvent({ state: "wake", message: "@wake", duration: 1400 });
    else if (bubbleUrl && bubbleShown) openLink();
    // Waiting for you: a click takes you to the agent's window.
    else if ((mood === "waiting" || mood === "insist") && waiter?.window) goToSession(waiter);
    else petThePet();
  }
  down = null;
});
petEl.addEventListener("mouseenter", () => {
  if (mood !== "idle" || dragging || Date.now() - lastWave < 30000) return;
  lastWave = Date.now();
  setMood("wave", 1600);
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
bubble.addEventListener("click", () => {
  if (bubbleUrl) openLink();
  else if (bubbleSession?.window) goToSession(bubbleSession).then((ok) => ok && bubble.classList.add("hidden"));
});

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
  setMood("idle", 0);

  if (!store.get("placed", false)) {
    await invoke("place_default");
    store.set("placed", true);
    const hello = window.t(lang, "@hello", displayName(characters[idx]));
    handleEvent({ state: "wave", message: `${hello} ${window.t(lang, "@hint")}`, duration: 12000 });
  }
  await checkTaskbar(false);
  followCursor();
  setInterval(() => {
    renderSessions();
    checkEveningSummary();
  }, 60 * 1000);
  // The taskbar moves itself to the front when clicked; stay in front of it.
  setInterval(() => {
    if (onTaskbar && !dragging) invoke("stay_on_top").catch(() => {});
  }, 1500);

  watchDragEnd();
  await listen("pet-event", (e) => handleEvent(e.payload));
  await listen("tray", async (e) => {
    const id = e.payload;
    if (id === "next") selectCharacter(currentIndex() + 1);
    else if (id === "demo") playDemo();
    else if (id === "summary") showSummary();
    else if (id === "sound") {
      soundOn = !soundOn;
      store.set("sound", soundOn);
      syncMenu();
      if (soundOn) {
        lastChime = 0;
        chime();
      }
    }
    else if (id.startsWith("char:")) {
      const i = characters.findIndex((c) => c.manifest.id === id.slice(5));
      if (i >= 0) selectCharacter(i);
    } else if (id.startsWith("size-")) {
      const s = Number(id.slice(5));
      store.set("scale", s);
      pet.setScale(s);
      await fitWindow();
      fitBubble();
      mini.setScale(miniScale());
      syncMenu();
      if (onTaskbar) checkTaskbar(false);
    } else if (id.startsWith("facing-")) {
      facing = id.slice(7);
      store.set("facing", facing);
      selectCharacter(currentIndex(), false);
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
