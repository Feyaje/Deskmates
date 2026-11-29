// Sprite animator: renders one row of a sprite sheet as a looping animation.
// Shared with docs/preview so the README demo and the app look the same.

// Extra animations fall back to the closest core state when a character
// (for example a user-made one) does not have them.
const FALLBACK = {
  reading: "working", terminal: "working", celebrate: "happy", wave: "happy",
  dragged: "waiting", sit: "idle", yawn: "sleep", wake: "happy", insist: "waiting",
  thinking: "working",
};
// Moods that also play sitting on the taskbar; without the row it just sits.
const SIT_MOODS = ["wave", "happy", "waiting", "insist", "error", "reading", "thinking", "yawn", "sleep", "wake"];
for (const m of SIT_MOODS) FALLBACK[`sit_${m}`] = "sit";
for (const d of ["left", "right", "up", "down", "ul", "ur", "dl", "dr"]) {
  FALLBACK[`look_${d}`] = "idle";
  FALLBACK[`sit_${d}`] = "sit";
}
for (const d of ["left", "right", "up", "down"]) FALLBACK[`drag_${d}`] = "dragged";

class SpritePet {
  constructor(el) {
    this.el = el;
    this.character = null;
    this.state = "idle";
    this.frame = 0;
    this.scale = 3;
    this.timer = null;
  }

  // `sheetUrl` picks another sheet of the same character (a turned version).
  setCharacter(character, sheetUrl) {
    this.character = character;
    this.el.style.backgroundImage = `url("${sheetUrl || character.sheetUrl}")`;
    this.applyScale();
    this.setState(this.state, true);
  }

  setScale(scale) {
    this.scale = scale;
    this.applyScale();
    this.draw();
  }

  applyScale() {
    const c = this.character;
    if (!c) return;
    const m = c.manifest;
    const cols = Math.max(...Object.values(m.states).map((s) => s.frames));
    const rows = Math.max(...Object.values(m.states).map((s) => s.row)) + 1;
    this.el.style.width = `${m.frameWidth * this.scale}px`;
    this.el.style.height = `${m.frameHeight * this.scale}px`;
    this.el.style.backgroundSize = `${cols * m.frameWidth * this.scale}px ${rows * m.frameHeight * this.scale}px`;
  }

  stateInfo(state) {
    const states = this.character.manifest.states;
    // Follow the fallback chain (sit_left -> sit -> idle) to the first state the sheet has.
    for (let s = state; s; s = FALLBACK[s]) if (states[s]) return states[s];
    return states.idle;
  }

  setState(state, force = false) {
    if (!this.character) return;
    if (state === this.state && !force) return;
    this.state = state;
    this.frame = 0;
    clearInterval(this.timer);
    const info = this.stateInfo(state);
    this.draw();
    this.timer = setInterval(() => {
      this.frame = (this.frame + 1) % info.frames;
      this.draw();
    }, 1000 / (info.fps || 4));
  }

  draw() {
    if (!this.character) return;
    const m = this.character.manifest;
    const info = this.stateInfo(this.state);
    const x = -this.frame * m.frameWidth * this.scale;
    const y = -info.row * m.frameHeight * this.scale;
    this.el.style.backgroundPosition = `${x}px ${y}px`;
  }
}
window.SpritePet = SpritePet;
